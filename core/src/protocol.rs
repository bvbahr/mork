//! The wire protocol (D-X64KZJS6PXJEYSZI). A session is one QUIC connection:
//!
//! - the control stream (reliable, ordered): the client's `Hello`, `Want`s and `Bye`; the server's
//!   `Welcome` and the `ChunkState` that answers each `Want`;
//! - datagrams (unreliable), server to client: a `Tick` per server tick, an `Edit` per edit of a
//!   chunk the client wants, and `Digests` of the chunks it wants.
//!
//! Versioned state is the truth and datagrams are hints: a client that misses an `Edit` learns of
//! it from a digest and asks for the chunk again. A message is a tag byte and a body whose length
//! the tag fixes, except `ChunkState`, whose payload length is in its body and bounded. The
//! protocol version rides in the TLS handshake's ALPN, so a peer of another version never gets as
//! far as a message: its connection attempt fails, and the client reports it as a connect failure.

use crate::world::block::BlockId;
use crate::world::codec::MAX_ENCODED_BYTES;
use crate::world::coords::ChunkPos;
use crate::world::store::{ChunkState, EditEvent};

pub const PROTOCOL_VERSION: u32 = 2;
pub const ALPN: &[u8] = b"mork/2";

/// The most digests one datagram carries, so it fits a QUIC datagram with room to spare.
pub const MAX_DIGESTS: usize = 40;
const CHUNK_POS_BYTES: usize = 12;
const STATE_BYTES: usize = 12;
const DIGEST_BYTES: usize = CHUNK_POS_BYTES + STATE_BYTES;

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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ChunkDigest {
    pub pos: ChunkPos,
    pub state: ChunkState,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Message {
    Hello,
    Bye,
    /// Asks for the state of a chunk, and for its edits and digests from then on. Without `full`,
    /// an unedited chunk is answered with its hash alone, as the client generates it itself.
    Want { pos: ChunkPos, full: bool },
    Welcome { tick_hz: u32, tick: u64, terrain_seed: u64 },
    /// The answer to a `Want`: the state, and the whole chunk (`world::codec`) unless it is unedited
    /// and was not asked for in full.
    ChunkState { pos: ChunkPos, state: ChunkState, payload: Vec<u8> },
    Tick { tick: u64 },
    Edit(EditEvent),
    Digests(Vec<ChunkDigest>),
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
        ]
        .into_iter()
        .find(|tag| *tag as u8 == byte)
    }

    /// The bytes of the body that follow the tag, before any payload.
    pub const fn fixed_body_len(self) -> usize {
        match self {
            Self::Hello | Self::Bye => 0,
            Self::Want => CHUNK_POS_BYTES + 1,
            Self::Welcome => 4 + 8 + 8,
            Self::ChunkState => CHUNK_POS_BYTES + STATE_BYTES + 4,
            Self::Tick => 8,
            Self::Edit => CHUNK_POS_BYTES + 4 + 2 + 2 + 8,
            Self::Digests => 1,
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
            Self::Digests => {
                let count = usize::from(*body.first()?);
                (count <= MAX_DIGESTS).then_some(count * DIGEST_BYTES)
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

    fn pos(&mut self) -> Option<ChunkPos> {
        Some(ChunkPos::new(self.i32()?, self.i32()?, self.i32()?))
    }

    fn state(&mut self) -> Option<ChunkState> {
        Some(ChunkState { version: self.u32()?, hash: self.u64()? })
    }
}

fn put_pos(out: &mut Vec<u8>, pos: ChunkPos) {
    for axis in [pos.x, pos.y, pos.z] {
        out.extend_from_slice(&axis.to_le_bytes());
    }
}

fn put_state(out: &mut Vec<u8>, state: ChunkState) {
    out.extend_from_slice(&state.version.to_le_bytes());
    out.extend_from_slice(&state.hash.to_le_bytes());
}

impl Message {
    pub fn tag(&self) -> Tag {
        match self {
            Self::Hello => Tag::Hello,
            Self::Bye => Tag::Bye,
            Self::Want { .. } => Tag::Want,
            Self::Welcome { .. } => Tag::Welcome,
            Self::ChunkState { .. } => Tag::ChunkState,
            Self::Tick { .. } => Tag::Tick,
            Self::Edit(_) => Tag::Edit,
            Self::Digests(_) => Tag::Digests,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![self.tag() as u8];
        match self {
            Self::Hello | Self::Bye => {}
            Self::Want { pos, full } => {
                put_pos(&mut out, *pos);
                out.push(u8::from(*full));
            }
            Self::Welcome { tick_hz, tick, terrain_seed } => {
                out.extend_from_slice(&tick_hz.to_le_bytes());
                out.extend_from_slice(&tick.to_le_bytes());
                out.extend_from_slice(&terrain_seed.to_le_bytes());
            }
            Self::ChunkState { pos, state, payload } => {
                put_pos(&mut out, *pos);
                put_state(&mut out, *state);
                let len = u32::try_from(payload.len()).expect("a payload is a chunk at most");
                out.extend_from_slice(&len.to_le_bytes());
                out.extend_from_slice(payload);
            }
            Self::Tick { tick } => out.extend_from_slice(&tick.to_le_bytes()),
            Self::Edit(edit) => {
                put_pos(&mut out, edit.pos);
                out.extend_from_slice(&edit.version.to_le_bytes());
                out.extend_from_slice(&edit.index.to_le_bytes());
                out.extend_from_slice(&edit.block.to_le_bytes());
                out.extend_from_slice(&edit.hash.to_le_bytes());
            }
            Self::Digests(digests) => {
                out.push(u8::try_from(digests.len()).expect("a datagram carries at most MAX_DIGESTS"));
                for digest in digests {
                    put_pos(&mut out, digest.pos);
                    put_state(&mut out, digest.state);
                }
            }
        }
        out
    }

    /// `None` for an unknown tag, a wrong length, or a value the message cannot hold.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader(bytes);
        let tag = Tag::from_byte(reader.u8()?)?;
        let body = reader.0;
        let fixed = body.get(..tag.fixed_body_len())?;
        let message = match tag {
            Tag::Hello => Self::Hello,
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
            Tag::ChunkState => {
                let (pos, state) = (reader.pos()?, reader.state()?);
                let len = usize::try_from(reader.u32()?).ok().filter(|_| tag.trailing_len(fixed).is_some())?;
                Self::ChunkState { pos, state, payload: reader.take(len)?.to_vec() }
            }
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

    fn samples() -> Vec<Message> {
        let state = ChunkState { version: 4, hash: u64::MAX };
        vec![
            Message::Hello,
            Message::Bye,
            Message::Want { pos: pos(), full: true },
            Message::Want { pos: pos(), full: false },
            Message::Welcome { tick_hz: 30, tick: u64::MAX, terrain_seed: 7 },
            Message::ChunkState { pos: pos(), state, payload: vec![1, 2, 3] },
            Message::ChunkState { pos: pos(), state, payload: Vec::new() },
            Message::Tick { tick: 7 },
            Message::Edit(EditEvent { pos: pos(), version: 9, index: 4095, block: 3, hash: 5 }),
            Message::Digests(vec![ChunkDigest { pos: pos(), state }; MAX_DIGESTS]),
            Message::Digests(Vec::new()),
        ]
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
        let mut bytes = Message::ChunkState { pos: pos(), state: ChunkState { version: 1, hash: 1 }, payload: vec![0] }
            .encode();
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
    fn close_codes_round_trip_and_unknown_ones_are_none() {
        for code in [CloseCode::Done, CloseCode::Violation] {
            assert_eq!(CloseCode::from_code(u64::from(code as u32)), Some(code));
        }
        assert_eq!(CloseCode::from_code(99), None);
    }

    #[test]
    fn alpn_names_the_protocol_version() {
        assert_eq!(ALPN, format!("mork/{PROTOCOL_VERSION}").as_bytes());
    }
}
