//! The wire protocol (D-X64KZJS6PXJEYSZI). A session is one QUIC connection:
//!
//! - the control stream (reliable, ordered): the client's `Hello`, `Join` or its own `Declined`,
//!   `Want`s and `Bye`; the server's `Announce`, `Welcome` or `Declined`, and the `ChunkState` that
//!   answers each `Want`, as `ColumnState` answers each `WantColumn`: the heights sky light starts
//!   from, which a roof above everything a client holds still changes. A join runs
//!   `Hello`, `Announce` (or `Declined`), `Join` (or the client's own `Declined`), `Welcome`: the
//!   client judges what the server is before it asks for a place, so a server allocates nothing
//!   for a client that will not stay and can count why each one left; a server with no place left
//!   answers the `Join` with `Declined` where it would have sent `Welcome`;
//! - datagrams (unreliable), server to client: a `Tick` per server tick, an `Edit` per edit of a
//!   chunk the client wants, and `Digests` of the chunks it wants; likewise a `ColumnEdit` per
//!   change of a height in a column it wants, and `ColumnDigests` of the columns it wants whose
//!   heights an edit has changed.
//!
//! Versioned state is the truth and datagrams are hints: a client that misses an `Edit` learns of
//! it from a digest and asks for the chunk again. A message is a tag byte and a body whose length
//! the tag fixes, except `ChunkState` and `ColumnState`, whose payload length is in their body and
//! bounded.
//!
//! The protocol version travels in `Hello` and `Announce`, not in the TLS handshake: a peer of
//! another version is answered with `Declined`, a reason it can show, where a refused ALPN could
//! only fail its connection attempt, which a player cannot tell from an unreachable server. The
//! ALPN names the layout of `Hello`, `Declined` and the start of `Announce` (its build id and
//! protocol version), what a peer needs in common to be told no or to say which version it meets.

use bytes::BufMut;

use crate::announcement::{MORK_MAX_PACKS, MORK_PACK_NAME_BYTES, MorkAnnouncement};
use crate::identity::{MORK_BUILD_ID_BYTES, MorkContentIdentity};
use crate::world::block::BlockId;
use crate::world::codec::MAX_ENCODED_BYTES;
use crate::world::coords::{ChunkPos, ColumnPos, MAX_Y};
use crate::world::light::NO_TOP;
use crate::world::sky::{ColumnEdit, ColumnState, MAX_HEIGHTS_BYTES};
use crate::world::store::{ChunkState, EditEvent};

pub const PROTOCOL_VERSION: u32 = 6;
pub const ALPN: &[u8] = b"mork/handshake1";

/// An announcement on the wire: the build id, three versions and counts, the two identities, the
/// pack count, and every pack's field.
const ANNOUNCEMENT_BYTES: usize = MORK_BUILD_ID_BYTES + 4 * 3 + 8 * 2 + 1 + MORK_MAX_PACKS * MORK_PACK_NAME_BYTES;

/// The most digests one datagram carries, so it fits a QUIC datagram with room to spare.
pub const MAX_DIGESTS: usize = 40;
const CHUNK_POS_BYTES: usize = 12;
const COLUMN_POS_BYTES: usize = 8;
const STATE_BYTES: usize = 12;
const DIGEST_BYTES: usize = CHUNK_POS_BYTES + STATE_BYTES;
const COLUMN_DIGEST_BYTES: usize = COLUMN_POS_BYTES + STATE_BYTES;
/// A column state's payload length: the heights are far fewer bytes than a chunk, so sixteen bits.
const HEIGHTS_LEN_BYTES: usize = 2;
const _: () = assert!(COLUMN_DIGEST_BYTES <= DIGEST_BYTES, "a datagram of column digests fits the buffer of digests");
const _: () = assert!(MAX_HEIGHTS_BYTES <= u16::MAX as usize);

/// The most bytes a datagram the server sends takes: a full `Digests`, which the tick and an edit
/// are both smaller than, so a fixed buffer of this size holds any of them.
pub const MAX_DATAGRAM_BYTES: usize = 2 + MAX_DIGESTS * DIGEST_BYTES;

/// Why a connection was closed, as the closer says it: the code travels in the QUIC close frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum CloseCode {
    /// The session is over in an orderly way: a goodbye was answered, or the server is stopping.
    Done = 0,
    /// The peer broke the protocol.
    Violation = 1,
}

impl CloseCode {
    #[must_use]
    pub fn from_code(code: u64) -> Option<Self> {
        [Self::Done, Self::Violation].into_iter().find(|known| u64::from(*known as u32) == code)
    }
}

/// Why the server will not serve a chunk or a column the client asked for. The client is told, so
/// it can stop waiting for it, and is not disconnected: a refusal is an answer, not a violation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Refusal {
    /// What was asked for lies outside the world.
    OutOfWorld = 1,
    /// The client already follows as many chunks, or as many columns, as the server allows one client.
    TooManyChunks = 2,
}

impl Refusal {
    fn from_byte(byte: u8) -> Option<Self> {
        [Self::OutOfWorld, Self::TooManyChunks].into_iter().find(|reason| *reason as u8 == byte)
    }
}

/// Why a join is refused, by the server in a `Declined` or by the client on reading the
/// `Announce`. A code travels, and the words the player reads come from content
/// (`content::RefusalContent`): codes are appended, never renumbered, as the client compiles them in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum JoinRefusal {
    /// The peers speak different versions of this protocol.
    ProtocolVersion = 1,
    /// Their terrain would differ chunk for chunk.
    WorldgenVersion = 2,
    /// Their blocks, packs or schemas differ: a world of one could not be read by the other.
    StructuralContent = 3,
    /// Their values differ.
    FullContent = 4,
    /// The server has no place left for another player.
    ServerFull = 5,
}

impl JoinRefusal {
    /// Every reason, a function and not a constant because the C header would export the constant.
    pub const fn all() -> [Self; 5] {
        [Self::ProtocolVersion, Self::WorldgenVersion, Self::StructuralContent, Self::FullContent, Self::ServerFull]
    }

    /// Where this reason sits among `all()`, for a table with one entry for each.
    pub const fn index(self) -> usize {
        self as usize - 1
    }

    pub fn from_byte(byte: u8) -> Option<Self> {
        Self::all().into_iter().find(|reason| *reason as u8 == byte)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ChunkDigest {
    pub pos: ChunkPos,
    pub state: ChunkState,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ColumnDigest {
    pub column: ColumnPos,
    pub state: ColumnState,
}

// An `Announce` is built once per join and the other messages are small and short-lived, so boxing
// the announcement would allocate to save a stack copy nobody makes often.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Message {
    /// The client's first message: the protocol version it speaks, which the server judges before
    /// it says anything else a client of another version could not read.
    Hello {
        protocol_version: u32,
    },
    Bye,
    /// Asks for the state of a chunk, and for its edits and digests from then on. Without `full`,
    /// an unedited chunk is answered with its hash alone, as the client generates it itself.
    Want {
        pos: ChunkPos,
        full: bool,
    },
    /// The answer to a `Hello` of the server's own protocol version: what the server is, for the
    /// client to judge and to size its session for. The server has admitted no one yet.
    Announce {
        announcement: MorkAnnouncement,
    },
    /// The client's answer to an `Announce` it accepts: it asks for a place.
    Join,
    /// The answer to a `Join` the server admits.
    Welcome {
        tick_hz: u32,
        tick: u64,
        terrain_seed: u64,
    },
    /// A refusal of the join, by the server to a `Hello` it cannot serve or by the client to an
    /// `Announce` it cannot play on; whoever sends it ends the connection after it.
    Declined {
        reason: JoinRefusal,
    },
    /// The answer to a `Want`: the state, and the whole chunk (`world::codec`) unless it is unedited
    /// and was not asked for in full.
    ChunkState {
        pos: ChunkPos,
        state: ChunkState,
        payload: Vec<u8>,
    },
    /// The answer to a `Want` the server will not serve.
    Refused {
        pos: ChunkPos,
        reason: Refusal,
    },
    /// Asks for the heights of a chunk column, and for their changes and digests from then on.
    WantColumn {
        column: ColumnPos,
    },
    /// The answer to a `WantColumn`: the state, and the heights the edits made unless they are the seed's.
    ColumnState {
        column: ColumnPos,
        state: ColumnState,
        payload: Vec<u8>,
    },
    /// The answer to a `WantColumn` the server will not serve.
    ColumnRefused {
        column: ColumnPos,
        reason: Refusal,
    },
    Tick {
        tick: u64,
    },
    Edit(EditEvent),
    ColumnEdit(ColumnEdit),
    Digests(Vec<ChunkDigest>),
    ColumnDigests(Vec<ColumnDigest>),
}

/// A `ChunkState` read in place, so that a reader holding the bytes need not copy the payload.
#[derive(Clone, Copy, Debug)]
pub struct ChunkAnswer<'a> {
    pub pos: ChunkPos,
    pub state: ChunkState,
    pub payload: &'a [u8],
}

/// A `ColumnState` read in place.
#[derive(Clone, Copy, Debug)]
pub struct ColumnAnswer<'a> {
    pub column: ColumnPos,
    pub state: ColumnState,
    pub payload: &'a [u8],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Tag {
    Hello = 1,
    Bye = 2,
    Want = 3,
    Welcome = 4,
    ChunkState = 5,
    Tick = 6,
    Edit = 7,
    Digests = 8,
    Refused = 9,
    Declined = 10,
    Announce = 11,
    Join = 12,
    WantColumn = 13,
    ColumnState = 14,
    ColumnRefused = 15,
    ColumnEdit = 16,
    ColumnDigests = 17,
}

impl Tag {
    pub fn from_byte(byte: u8) -> Option<Self> {
        [
            Self::Hello,
            Self::Bye,
            Self::Want,
            Self::Welcome,
            Self::ChunkState,
            Self::Tick,
            Self::Edit,
            Self::Digests,
            Self::Refused,
            Self::Declined,
            Self::Announce,
            Self::Join,
            Self::WantColumn,
            Self::ColumnState,
            Self::ColumnRefused,
            Self::ColumnEdit,
            Self::ColumnDigests,
        ]
        .into_iter()
        .find(|tag| *tag as u8 == byte)
    }

    /// The bytes of the body that follow the tag, before any payload.
    pub const fn fixed_body_len(self) -> usize {
        match self {
            Self::Bye | Self::Join => 0,
            Self::Hello => 4,
            Self::Declined | Self::Digests | Self::ColumnDigests => 1,
            Self::Want | Self::Refused => CHUNK_POS_BYTES + 1,
            Self::WantColumn => COLUMN_POS_BYTES,
            Self::ColumnRefused => COLUMN_POS_BYTES + 1,
            Self::ColumnState => COLUMN_POS_BYTES + STATE_BYTES + HEIGHTS_LEN_BYTES,
            Self::ColumnEdit => COLUMN_POS_BYTES + 4 + 1 + 2 + 8,
            Self::Welcome => 4 + 8 + 8,
            Self::Announce => ANNOUNCEMENT_BYTES,
            Self::ChunkState => CHUNK_POS_BYTES + STATE_BYTES + 4,
            Self::Tick => 8,
            Self::Edit => CHUNK_POS_BYTES + 4 + 2 + 2 + 8,
        }
    }

    /// How many bytes follow the fixed body, as that body says; `None` when it says too many.
    pub fn trailing_len(self, body: &[u8]) -> Option<usize> {
        match self {
            Self::ChunkState => {
                let at = Self::ChunkState.fixed_body_len() - 4;
                let len = usize::try_from(u32::from_le_bytes(body.get(at..at + 4)?.try_into().ok()?)).ok()?;
                (len <= MAX_ENCODED_BYTES).then_some(len)
            }
            Self::ColumnState => {
                let at = Self::ColumnState.fixed_body_len() - HEIGHTS_LEN_BYTES;
                let len = usize::from(u16::from_le_bytes(body.get(at..at + HEIGHTS_LEN_BYTES)?.try_into().ok()?));
                (len <= MAX_HEIGHTS_BYTES).then_some(len)
            }
            Self::Digests => {
                let count = usize::from(*body.first()?);
                (count <= MAX_DIGESTS).then_some(count * DIGEST_BYTES)
            }
            Self::ColumnDigests => {
                let count = usize::from(*body.first()?);
                (count <= MAX_DIGESTS).then_some(count * COLUMN_DIGEST_BYTES)
            }
            _ => Some(0),
        }
    }
}

/// A cursor over a message's bytes.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(len)?;
        self.0 = rest;
        Some(head)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    fn u8(&mut self) -> Option<u8> {
        self.array::<1>().map(|[byte]| byte)
    }

    fn u16(&mut self) -> Option<u16> {
        self.array().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.array().map(u32::from_le_bytes)
    }

    fn i32(&mut self) -> Option<i32> {
        self.array().map(i32::from_le_bytes)
    }

    fn u64(&mut self) -> Option<u64> {
        self.array().map(u64::from_le_bytes)
    }

    fn i16(&mut self) -> Option<i16> {
        self.array().map(i16::from_le_bytes)
    }

    fn pos(&mut self) -> Option<ChunkPos> {
        Some(ChunkPos::new(self.i32()?, self.i32()?, self.i32()?))
    }

    fn column(&mut self) -> Option<ColumnPos> {
        Some(ColumnPos::new(self.i32()?, self.i32()?))
    }

    fn state(&mut self) -> Option<ChunkState> {
        Some(ChunkState { version: self.u32()?, hash: self.u64()? })
    }

    /// An announcement a peer may send: `None` for one that is cut short or not well formed.
    fn announcement(&mut self) -> Option<MorkAnnouncement> {
        let build_id = self.array()?;
        let (protocol_version, worldgen_version, block_kinds) = (self.u32()?, self.u32()?, self.u32()?);
        let content = MorkContentIdentity { structural: self.u64()?, full: self.u64()? };
        let pack_count = u32::from(self.u8()?);
        let mut packs = [[0; MORK_PACK_NAME_BYTES]; MORK_MAX_PACKS];
        for pack in &mut packs {
            *pack = self.array()?;
        }
        let announcement =
            MorkAnnouncement { build_id, protocol_version, worldgen_version, block_kinds, pack_count, content, packs };
        announcement.is_well_formed().then_some(announcement)
    }
}

fn put_announcement(out: &mut impl BufMut, announcement: &MorkAnnouncement) {
    out.put_slice(&announcement.build_id);
    for version in [announcement.protocol_version, announcement.worldgen_version, announcement.block_kinds] {
        out.put_u32_le(version);
    }
    out.put_u64_le(announcement.content.structural);
    out.put_u64_le(announcement.content.full);
    out.put_u8(u8::try_from(announcement.pack_count).expect("an announcement counts at most MORK_MAX_PACKS"));
    for pack in &announcement.packs {
        out.put_slice(pack);
    }
}

fn put_pos(out: &mut impl BufMut, pos: ChunkPos) {
    for axis in [pos.x, pos.y, pos.z] {
        out.put_i32_le(axis);
    }
}

fn put_column(out: &mut impl BufMut, column: ColumnPos) {
    out.put_i32_le(column.x);
    out.put_i32_le(column.z);
}

fn put_state(out: &mut impl BufMut, state: ChunkState) {
    out.put_u32_le(state.version);
    out.put_u64_le(state.hash);
}

/// Writes a `ColumnDigests` message of `digests`, which must not be more than `MAX_DIGESTS`.
pub fn encode_column_digests(out: &mut impl BufMut, digests: &[ColumnDigest]) {
    out.put_u8(Tag::ColumnDigests as u8);
    out.put_u8(u8::try_from(digests.len()).expect("a datagram carries at most MAX_DIGESTS"));
    for digest in digests {
        put_column(out, digest.column);
        put_state(out, digest.state);
    }
}

/// The digests of a `ColumnDigests` message, read in place; `None` unless `bytes` is exactly one.
pub fn column_digests_in(bytes: &[u8]) -> Option<impl Iterator<Item = ColumnDigest> + '_> {
    let mut reader = Reader(bytes);
    (Tag::from_byte(reader.u8()?)? == Tag::ColumnDigests).then_some(())?;
    let count = usize::from(reader.u8()?);
    (count <= MAX_DIGESTS && reader.0.len() == count * COLUMN_DIGEST_BYTES).then_some(())?;
    Some((0..count).map(move |_| ColumnDigest {
        column: reader.column().expect("the length was checked"),
        state: reader.state().expect("the length was checked"),
    }))
}

/// A `ColumnState` message read in place; `None` unless `bytes` is exactly one.
pub fn column_answer_in(bytes: &[u8]) -> Option<ColumnAnswer<'_>> {
    let mut reader = Reader(bytes);
    (Tag::from_byte(reader.u8()?)? == Tag::ColumnState).then_some(())?;
    let (column, state) = (reader.column()?, reader.state()?);
    let len = usize::from(reader.u16()?);
    (len <= MAX_HEIGHTS_BYTES).then_some(())?;
    let payload = reader.take(len)?;
    reader.0.is_empty().then_some(ColumnAnswer { column, state, payload })
}

/// Writes a `Digests` message of `digests`, which must not be more than `MAX_DIGESTS`.
pub fn encode_digests(out: &mut impl BufMut, digests: &[ChunkDigest]) {
    out.put_u8(Tag::Digests as u8);
    out.put_u8(u8::try_from(digests.len()).expect("a datagram carries at most MAX_DIGESTS"));
    for digest in digests {
        put_pos(out, digest.pos);
        put_state(out, digest.state);
    }
}

/// The digests of a `Digests` message, read in place; `None` unless `bytes` is exactly one.
pub fn digests_in(bytes: &[u8]) -> Option<impl Iterator<Item = ChunkDigest> + '_> {
    let mut reader = Reader(bytes);
    (Tag::from_byte(reader.u8()?)? == Tag::Digests).then_some(())?;
    let count = usize::from(reader.u8()?);
    (count <= MAX_DIGESTS && reader.0.len() == count * DIGEST_BYTES).then_some(())?;
    Some((0..count).map(move |_| ChunkDigest {
        pos: reader.pos().expect("the length was checked"),
        state: reader.state().expect("the length was checked"),
    }))
}

/// A `ChunkState` message read in place; `None` unless `bytes` is exactly one.
pub fn chunk_answer_in(bytes: &[u8]) -> Option<ChunkAnswer<'_>> {
    let mut reader = Reader(bytes);
    (Tag::from_byte(reader.u8()?)? == Tag::ChunkState).then_some(())?;
    let (pos, state) = (reader.pos()?, reader.state()?);
    let len = usize::try_from(reader.u32()?).ok().filter(|len| *len <= MAX_ENCODED_BYTES)?;
    let payload = reader.take(len)?;
    reader.0.is_empty().then_some(ChunkAnswer { pos, state, payload })
}

impl Message {
    pub fn tag(&self) -> Tag {
        match self {
            Self::Hello { .. } => Tag::Hello,
            Self::Bye => Tag::Bye,
            Self::Want { .. } => Tag::Want,
            Self::Welcome { .. } => Tag::Welcome,
            Self::Announce { .. } => Tag::Announce,
            Self::Join => Tag::Join,
            Self::Declined { .. } => Tag::Declined,
            Self::ChunkState { .. } => Tag::ChunkState,
            Self::Tick { .. } => Tag::Tick,
            Self::Edit(_) => Tag::Edit,
            Self::Digests(_) => Tag::Digests,
            Self::Refused { .. } => Tag::Refused,
            Self::WantColumn { .. } => Tag::WantColumn,
            Self::ColumnState { .. } => Tag::ColumnState,
            Self::ColumnRefused { .. } => Tag::ColumnRefused,
            Self::ColumnEdit(_) => Tag::ColumnEdit,
            Self::ColumnDigests(_) => Tag::ColumnDigests,
        }
    }

    /// Appends the message to `out`, which a sender keeps and reuses.
    pub fn encode_into(&self, out: &mut impl BufMut) {
        match self {
            Self::Digests(digests) => return encode_digests(out, digests),
            Self::ColumnDigests(digests) => return encode_column_digests(out, digests),
            _ => {}
        }
        out.put_u8(self.tag() as u8);
        match self {
            Self::Bye | Self::Join | Self::Digests(_) | Self::ColumnDigests(_) => {}
            Self::WantColumn { column } => put_column(out, *column),
            Self::ColumnState { column, state, payload } => {
                put_column(out, *column);
                put_state(out, *state);
                out.put_u16_le(u16::try_from(payload.len()).expect("heights are fewer bytes than a word counts"));
                out.put_slice(payload);
            }
            Self::ColumnRefused { column, reason } => {
                put_column(out, *column);
                out.put_u8(*reason as u8);
            }
            Self::ColumnEdit(edit) => {
                put_column(out, edit.column);
                out.put_u32_le(edit.version);
                out.put_u8(edit.index);
                out.put_i16_le(i16::try_from(edit.top).expect("a height is inside the world"));
                out.put_u64_le(edit.hash);
            }
            Self::Announce { announcement } => put_announcement(out, announcement),
            Self::Hello { protocol_version } => out.put_u32_le(*protocol_version),
            Self::Declined { reason } => out.put_u8(*reason as u8),
            Self::Want { pos, full } => {
                put_pos(out, *pos);
                out.put_u8(u8::from(*full));
            }
            Self::Welcome { tick_hz, tick, terrain_seed } => {
                out.put_u32_le(*tick_hz);
                out.put_u64_le(*tick);
                out.put_u64_le(*terrain_seed);
            }
            Self::ChunkState { pos, state, payload } => {
                put_pos(out, *pos);
                put_state(out, *state);
                out.put_u32_le(u32::try_from(payload.len()).expect("a payload is a chunk at most"));
                out.put_slice(payload);
            }
            Self::Refused { pos, reason } => {
                put_pos(out, *pos);
                out.put_u8(*reason as u8);
            }
            Self::Tick { tick } => out.put_u64_le(*tick),
            Self::Edit(edit) => {
                put_pos(out, edit.pos);
                out.put_u32_le(edit.version);
                out.put_u16_le(edit.index);
                out.put_u16_le(edit.block);
                out.put_u64_le(edit.hash);
            }
        }
    }

    /// The message in a vector of its own; for tests and one-off messages.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.encode_into(&mut out);
        out
    }

    /// `None` for an unknown tag, a wrong length, or a value the message cannot hold.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader(bytes);
        let tag = Tag::from_byte(reader.u8()?)?;
        let body = reader.0;
        let fixed = body.get(..tag.fixed_body_len())?;
        let message = match tag {
            Tag::Hello => Self::Hello { protocol_version: reader.u32()? },
            Tag::Bye => Self::Bye,
            Tag::Want => {
                let pos = reader.pos()?;
                let full = match reader.u8()? {
                    0 => false,
                    1 => true,
                    _ => return None,
                };
                Self::Want { pos, full }
            }
            Tag::Welcome => Self::Welcome { tick_hz: reader.u32()?, tick: reader.u64()?, terrain_seed: reader.u64()? },
            Tag::Announce => Self::Announce { announcement: reader.announcement()? },
            Tag::Join => Self::Join,
            Tag::Declined => Self::Declined { reason: JoinRefusal::from_byte(reader.u8()?)? },
            Tag::ChunkState => {
                let (pos, state) = (reader.pos()?, reader.state()?);
                let len = usize::try_from(reader.u32()?).ok().filter(|_| tag.trailing_len(fixed).is_some())?;
                Self::ChunkState { pos, state, payload: reader.take(len)?.to_vec() }
            }
            Tag::Refused => Self::Refused { pos: reader.pos()?, reason: Refusal::from_byte(reader.u8()?)? },
            Tag::Tick => Self::Tick { tick: reader.u64()? },
            Tag::Edit => Self::Edit(EditEvent {
                pos: reader.pos()?,
                version: reader.u32()?,
                index: reader.u16()?,
                block: BlockId::from_le_bytes(reader.array()?),
                hash: reader.u64()?,
            }),
            Tag::Digests => {
                let count = usize::from(reader.u8()?);
                if count > MAX_DIGESTS {
                    return None;
                }
                let mut digests = Vec::with_capacity(count);
                for _ in 0..count {
                    digests.push(ChunkDigest { pos: reader.pos()?, state: reader.state()? });
                }
                Self::Digests(digests)
            }
            Tag::WantColumn => Self::WantColumn { column: reader.column()? },
            Tag::ColumnState => {
                let (column, state) = (reader.column()?, reader.state()?);
                let len = usize::from(reader.u16()?);
                (tag.trailing_len(fixed)? == len).then_some(())?;
                Self::ColumnState { column, state, payload: reader.take(len)?.to_vec() }
            }
            Tag::ColumnRefused => {
                Self::ColumnRefused { column: reader.column()?, reason: Refusal::from_byte(reader.u8()?)? }
            }
            Tag::ColumnEdit => Self::ColumnEdit(ColumnEdit {
                column: reader.column()?,
                version: reader.u32()?,
                index: reader.u8()?,
                top: Some(i32::from(reader.i16()?)).filter(|top| (NO_TOP..MAX_Y).contains(top))?,
                hash: reader.u64()?,
            }),
            Tag::ColumnDigests => {
                let count = usize::from(reader.u8()?);
                if count > MAX_DIGESTS {
                    return None;
                }
                let mut digests = Vec::with_capacity(count);
                for _ in 0..count {
                    digests.push(ColumnDigest { column: reader.column()?, state: reader.state()? });
                }
                Self::ColumnDigests(digests)
            }
        };
        reader.0.is_empty().then_some(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos() -> ChunkPos {
        ChunkPos::new(-3, 7, i32::MAX)
    }

    fn announcement() -> MorkAnnouncement {
        let mut build_id = [b'a'; MORK_BUILD_ID_BYTES];
        build_id[MORK_BUILD_ID_BYTES - 1] = 0;
        let mut announcement = MorkAnnouncement {
            build_id,
            protocol_version: PROTOCOL_VERSION,
            worldgen_version: 2,
            block_kinds: 300,
            pack_count: 2,
            content: MorkContentIdentity { structural: u64::MAX, full: 5 },
            ..MorkAnnouncement::default()
        };
        announcement.packs[0][..4].copy_from_slice(b"base");
        announcement.packs[1] = [b'z'; MORK_PACK_NAME_BYTES];
        announcement.packs[1][MORK_PACK_NAME_BYTES - 1] = 0;
        announcement
    }

    fn announce(announcement: &MorkAnnouncement) -> Message {
        Message::Announce { announcement: *announcement }
    }

    fn samples() -> Vec<Message> {
        let state = ChunkState { version: 4, hash: u64::MAX };
        vec![
            Message::Hello { protocol_version: u32::MAX },
            Message::Bye,
            Message::Want { pos: pos(), full: true },
            Message::Want { pos: pos(), full: false },
            announce(&announcement()),
            announce(&MorkAnnouncement {
                pack_count: 0,
                packs: [[0; MORK_PACK_NAME_BYTES]; MORK_MAX_PACKS],
                ..announcement()
            }),
            Message::Join,
            Message::Welcome { tick_hz: 30, tick: u64::MAX, terrain_seed: 7 },
            Message::Declined { reason: JoinRefusal::FullContent },
            Message::ChunkState { pos: pos(), state, payload: vec![1, 2, 3] },
            Message::ChunkState { pos: pos(), state, payload: Vec::new() },
            Message::Refused { pos: pos(), reason: Refusal::OutOfWorld },
            Message::Refused { pos: pos(), reason: Refusal::TooManyChunks },
            Message::Tick { tick: 7 },
            Message::Edit(EditEvent { pos: pos(), version: 9, index: 4095, block: 3, hash: 5 }),
            Message::Digests(vec![ChunkDigest { pos: pos(), state }; MAX_DIGESTS]),
            Message::Digests(Vec::new()),
            Message::WantColumn { column: column() },
            Message::ColumnState { column: column(), state, payload: vec![0; MAX_HEIGHTS_BYTES] },
            Message::ColumnState { column: column(), state, payload: Vec::new() },
            Message::ColumnRefused { column: column(), reason: Refusal::TooManyChunks },
            Message::ColumnEdit(ColumnEdit { column: column(), version: 9, index: 255, top: NO_TOP, hash: 5 }),
            Message::ColumnDigests(vec![ColumnDigest { column: column(), state }; MAX_DIGESTS]),
            Message::ColumnDigests(Vec::new()),
        ]
    }

    fn column() -> ColumnPos {
        ColumnPos::new(-3, i32::MAX)
    }

    #[test]
    fn column_messages_read_in_place_and_refuse_what_is_malformed() {
        let state = ChunkState { version: 4, hash: 9 };
        let digests = vec![ColumnDigest { column: column(), state }; 3];
        let bytes = Message::ColumnDigests(digests.clone()).encode();
        assert_eq!(column_digests_in(&bytes).expect("a digests message").collect::<Vec<_>>(), digests);
        assert!(column_digests_in(&bytes[..bytes.len() - 1]).is_none());
        assert!(column_digests_in(&Message::Digests(Vec::new()).encode()).is_none());

        let bytes = Message::ColumnState { column: column(), state, payload: vec![5, 6] }.encode();
        let answer = column_answer_in(&bytes).expect("an answer");
        assert_eq!((answer.column, answer.state, answer.payload), (column(), state, [5, 6].as_slice()));
        assert!(column_answer_in(&bytes[..bytes.len() - 1]).is_none());

        let mut long = bytes;
        let at = 1 + Tag::ColumnState.fixed_body_len() - HEIGHTS_LEN_BYTES;
        long[at..at + HEIGHTS_LEN_BYTES].copy_from_slice(&u16::MAX.to_le_bytes());
        assert_eq!(Tag::ColumnState.trailing_len(&long[1..]), None);
        assert!(column_answer_in(&long).is_none());

        let mut edit =
            Message::ColumnEdit(ColumnEdit { column: column(), version: 1, index: 0, top: 0, hash: 0 }).encode();
        let top = 1 + COLUMN_POS_BYTES + 4 + 1;
        edit[top..top + 2].copy_from_slice(&i16::MAX.to_le_bytes());
        assert_eq!(Message::decode(&edit), None, "a height above the world");
    }

    #[test]
    fn messages_round_trip() {
        for message in samples() {
            assert_eq!(Message::decode(&message.encode()), Some(message));
        }
    }

    #[test]
    fn the_fixed_part_of_every_message_is_what_its_tag_says() {
        for message in samples() {
            let bytes = message.encode();
            let tag = Tag::from_byte(bytes[0]).expect("a known tag");
            let body = &bytes[1..];
            let trailing = tag.trailing_len(body).expect("a bounded payload");
            assert_eq!(body.len(), tag.fixed_body_len() + trailing, "{message:?}");
        }
    }

    #[test]
    fn unknown_tags_truncations_and_trailing_bytes_are_refused() {
        let bytes = Message::Tick { tick: 1 }.encode();
        assert_eq!(Message::decode(&[]), None);
        assert_eq!(Message::decode(&[99, 0, 0, 0, 0, 0, 0, 0, 0]), None);
        assert_eq!(Message::decode(&bytes[..bytes.len() - 1]), None);
        assert_eq!(Message::decode(&[bytes.as_slice(), &[0]].concat()), None);
        let mut want = Message::Want { pos: pos(), full: false }.encode();
        *want.last_mut().expect("not empty") = 2;
        assert_eq!(Message::decode(&want), None, "a flag that is neither 0 nor 1");
    }

    #[test]
    fn a_payload_longer_than_a_chunk_can_be_is_refused() {
        let mut bytes =
            Message::ChunkState { pos: pos(), state: ChunkState { version: 1, hash: 1 }, payload: vec![0] }.encode();
        let at = 1 + Tag::ChunkState.fixed_body_len() - 4;
        bytes[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(Tag::ChunkState.trailing_len(&bytes[1..]), None);
    }

    #[test]
    fn more_digests_than_a_datagram_carries_are_refused() {
        let mut bytes = Message::Digests(Vec::new()).encode();
        bytes[1] = u8::try_from(MAX_DIGESTS + 1).expect("small");
        assert_eq!(Message::decode(&bytes), None);
        assert_eq!(Tag::Digests.trailing_len(&bytes[1..]), None);
    }

    #[test]
    fn digests_and_answers_read_in_place_as_they_decode() {
        let state = ChunkState { version: 4, hash: 9 };
        let digests = vec![ChunkDigest { pos: pos(), state }; 3];
        let bytes = Message::Digests(digests.clone()).encode();
        assert_eq!(digests_in(&bytes).expect("a digests message").collect::<Vec<_>>(), digests);
        assert!(digests_in(&bytes[..bytes.len() - 1]).is_none());
        assert!(digests_in(&Message::Tick { tick: 1 }.encode()).is_none());

        let bytes = Message::ChunkState { pos: pos(), state, payload: vec![5, 6] }.encode();
        let answer = chunk_answer_in(&bytes).expect("an answer");
        assert_eq!((answer.pos, answer.state, answer.payload), (pos(), state, [5, 6].as_slice()));
        assert!(chunk_answer_in(&bytes[..bytes.len() - 1]).is_none());
        assert!(chunk_answer_in(&Message::Bye.encode()).is_none());
    }

    #[test]
    fn a_refusal_with_an_unknown_reason_is_refused() {
        let mut bytes = Message::Refused { pos: pos(), reason: Refusal::OutOfWorld }.encode();
        *bytes.last_mut().expect("not empty") = 0;
        assert_eq!(Message::decode(&bytes), None);
    }

    #[test]
    fn close_codes_round_trip_and_unknown_ones_are_none() {
        for code in [CloseCode::Done, CloseCode::Violation] {
            assert_eq!(CloseCode::from_code(u64::from(code as u32)), Some(code));
        }
        assert_eq!(CloseCode::from_code(99), None);
    }

    #[test]
    fn a_decline_of_an_unknown_reason_is_refused() {
        let mut bytes = Message::Declined { reason: JoinRefusal::ProtocolVersion }.encode();
        for unknown in [0, 6] {
            *bytes.last_mut().expect("not empty") = unknown;
            assert_eq!(Message::decode(&bytes), None);
        }
    }

    #[test]
    fn an_announce_with_an_announcement_no_build_makes_is_refused() {
        let broken = |change: fn(&mut MorkAnnouncement)| {
            let mut announcement = announcement();
            change(&mut announcement);
            Message::decode(&announce(&announcement).encode())
        };
        assert!(broken(|_| {}).is_some());
        assert_eq!(broken(|a| a.pack_count = 3), None, "a counted pack without a name");
        assert_eq!(broken(|a| a.packs[5][0] = b'x'), None, "a name past the count");
        assert_eq!(broken(|a| a.block_kinds = 0), None, "a palette no chunk can hold");
        assert_eq!(broken(|a| a.build_id[0] = 0xff), None, "text that is not printable");
        assert_eq!(broken(|a| a.build_id[MORK_BUILD_ID_BYTES - 1] = b'a'), None, "text with no end");
    }

    /// What a peer of any version must still read, so that it can be told no or say which version
    /// it meets: a change here is a change to the ALPN, in this test and in `ALPN`.
    #[test]
    fn the_layout_a_peer_of_another_version_must_read_is_pinned_by_the_alpn() {
        assert_eq!(ALPN, b"mork/handshake1");
        // The widths of the fields the announcement is made of: a change moves every byte after it.
        assert_eq!((MORK_BUILD_ID_BYTES, MORK_PACK_NAME_BYTES, MORK_MAX_PACKS), (20, 33, 8));
        assert_eq!(Message::Hello { protocol_version: 0x0403_0201 }.encode(), [1, 1, 2, 3, 4]);
        assert_eq!(Message::Declined { reason: JoinRefusal::StructuralContent }.encode(), [10, 3]);
        let announce = announce(&announcement()).encode();
        let mut prefix = vec![11];
        prefix.extend_from_slice(&announcement().build_id);
        prefix.extend_from_slice(&PROTOCOL_VERSION.to_le_bytes());
        assert_eq!(announce[..prefix.len()], prefix[..]);
    }
}
