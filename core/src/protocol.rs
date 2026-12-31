//! The wire protocol (D-X64KZJS6PXJEYSZI). A session is one QUIC connection:
//!
//! - the control stream (reliable, ordered): the client's `Hello`, `ContentWant`, `Join` or its own
//!   `Declined`, its wants and unwants of chunks and columns, and `Bye`; the server's `Announce`,
//!   `SharedContent`, `Welcome` or `Declined`, and the `ChunkState` or `Refused` that answers each
//!   `Want`, as `ColumnState` or
//!   `ColumnRefused` answers each `WantColumn`: the heights sky light starts from, which a roof
//!   above everything a client holds still changes. An `Unwant` or an
//!   `UnwantColumn` ends what a want began and has no answer: the stream is ordered, so a want
//!   that follows it begins anew. A join runs
//!   `Hello`, `Announce` (or `Declined`: for another protocol, or by a server whose every seat
//!   another player holds), the content stage, `Join` (or the client's own
//!   `Declined`), `Welcome`: the client judges the server's protocol and worldgen, then holds the
//!   server's shared content, from its cache or asked for once with `ContentWant` and answered with
//!   one `SharedContent`, before it asks for a place, so a server allocates nothing for a client
//!   that will not stay and can count why each one left; a server with no place left answers the
//!   `Hello`, or the `Join`, with `Declined` where it would have sent `Announce` or `Welcome`. A
//!   second `ContentWant` on one connection breaks the protocol;
//! - the input stream (reliable, ordered), client to server, which the client opens once it is
//!   welcomed: its `Input`s, nothing else. A server holds the control stream back while a client
//!   asks for chunks faster than it answers, and a step must not wait behind those asks. An input
//!   may ask for a movement mode, which the `Welcome` said the server admits or why not: one it
//!   does not admit is denied and the session goes on, while a mode the wire does not name is
//!   malformed and ends it;
//! - datagrams (unreliable), server to client: a `Tick` per server tick, `Builds` carrying the
//!   client's recent build outcomes (repeated for `BUILD_OUTCOME_REPEATS` ticks), the actors of
//!   the client's told set each tick in up to `MAX_PARTS` parts (an `Actors`, which is part 0 and
//!   carries the client's own state, then an `ActorsPart` each), `Edits` in the ticks that edit
//!   something it wants, `Digests` of the chunks it wants, and `ColumnDigests` of the columns it
//!   wants whose heights an edit has changed. An `Edits` holds the tick's edits of the client's
//!   chunks and the changes of height of its columns, each run of one chunk or column as a section
//!   (`edits`): the voxels or tops, the version the run reaches and the hash of the state there
//!   folded to 32 bits (`fold_check`). A tick's edits take one datagram unless the room or the
//!   offset its places are told by runs out. A client acts on a section once it has the whole of
//!   it, skips what it already holds of it and checks the hash once, at its end. A `Cracks`
//!   (`cracks`) holds how far damaged blocks of the client's chunks are cracked, each with the
//!   version of its chunk it was read at, at most one datagram a tick. The server says it again and
//!   again while the damage lasts and never says that it is gone: a client drops a crack it has not
//!   heard of for a while, and one whose block it hears edited.
//!
//! Versioned state is the truth and datagrams are hints: a client that misses an `Edits` learns of
//! it from the next section that does not follow what it holds, or from a digest, whose hashes are
//! whole, and asks for the chunk or the column again, and one that misses a part of a tick's actors
//! has the actor's next word, which is the actor's whole state again, never a change of it, its
//! last deed among it, a build or a mob's swing at a block: which and how many ticks ago it took
//! effect or began, so that a later word makes good a lost one, unless a later deed has replaced
//! it. An actor leaves the told set by a departure stamped with its own tick, or by expiry
//! (`told`), never by silence in a part. Inputs are reliable and ordered as well: they are few
//! and small, and one that arrived out of order or not at all would be a different walk. A
//! message is a tag byte
//! and a body whose length the tag fixes, followed by trailing bytes whose length some bodies
//! state and the tag bounds (`Tag::trailing_len`).
//!
//! The protocol digest travels in `Hello` and `Announce`, not in the TLS handshake: a peer of
//! another protocol is answered with `Declined`, a reason it can show and the two digests it can
//! log, where a refused ALPN could only fail its connection attempt, which a player cannot tell
//! from an unreachable server. Every `Declined`, whichever side sends it, carries what differed as
//! the sender saw it (`MorkDeclineDetail`), so that both sides log it. A detail sent carries nothing
//! of the sender's computer, so the sender's own log may say more (D-4SQBHPR4NLSROU5T). The
//! ALPN names the layout of `Hello`, `Declined` and the start of `Announce` (its build id and
//! protocol digest), what a peer needs in common to be told no or to say which protocol it meets.

use std::fmt;

use bytes::BufMut;

use crate::actors::position::MorkPosition;
use crate::announcement::MorkAnnouncement;
use crate::build::{Build, BuildKind, Denied, Look};
use crate::content::{
    MAX_CHANGE_TICKS_LEFT, MAX_SERVER_ACTORS, MAX_SHARED_CONTENT_BYTES, MAX_STALE_AFTER_TICKS, MAX_TICK_HZ,
};
use crate::identity::{MORK_BUILD_ID_BYTES, MorkContentIdentity};
use crate::movement::{
    Action, ActorState, MAX_PITCH, MOVEMENT_MODES, MorkModeAdmission, MorkMovementMode, MoveInput, pitch_is_valid,
};
use crate::told;
use crate::world::block::{Facing, MORK_SHAPE_LADDER_LAST};
use crate::world::codec::MAX_ENCODED_BYTES;
use crate::world::coords::{ChunkPos, ColumnPos, VoxelPos};
use crate::world::hash::source_digest;
use crate::world::sky::{ColumnState, MAX_COLUMN_PAYLOAD_BYTES};
use crate::world::slope::MAX_RUN;
use crate::world::store::ChunkState;

mod chunk_versions;
mod cracks;
mod edits;

pub use chunk_versions::{ChunkVersions, MAX_OTHER_CHUNKS};
pub use cracks::{
    CRACK_STAGES, CRACKS_A_MESSAGE, CrackWord, DamageWord, MAX_CRACKS_BYTES, PLANT_SIDES, PlantWord, cracks_in,
    digests_given_way, encode_cracks,
};
pub use edits::{
    ChunkEntry, ChunkSection, ColumnEntry, ColumnSection, EditsEncoder, EditsRecord, MAX_SECTION_EDITS,
    PLANT_SECTION_BYTES, PlantSection, chunk_section_bytes, column_section_bytes, edits_in, fold_check,
};

/// Which protocol this core speaks: a digest of the source that lays its messages out, derived by
/// the compiler, so that nobody assigns it and no two branches can pick the same one
/// (D-MCHY5XMDLE43RFHO did the same for the C API). Two peers whose digests differ decline each
/// other at the hello. Every byte of these files counts, comments too: what a session means is
/// written here, in the module's doc, so a change to the session, wherever its code lives, is
/// written here too. A change to the layout made elsewhere, a type's width or a bound, fails
/// `every_message_is_pinned_so_that_a_change_to_the_wire_moves_its_digest`, whose re-pin, in this
/// file, moves the digest.
pub const PROTOCOL_DIGEST: u64 = source_digest(&PROTOCOL_SOURCES);

/// The source that lays the messages out: the messages, the chunk and heights payloads, the word a
/// voxel is in them and the hashes their digests compare; and the shared content, which is a payload too: its one load, how
/// it is identified, and each shared file's schema, so that two builds that read it otherwise
/// decline each other at the hello rather than on what it holds.
const PROTOCOL_SOURCES: [&[u8]; 19] = [
    include_bytes!("protocol.rs"),
    include_bytes!("protocol/chunk_versions.rs"),
    include_bytes!("protocol/cracks.rs"),
    include_bytes!("protocol/edits.rs"),
    include_bytes!("told.rs"),
    include_bytes!("world/codec.rs"),
    include_bytes!("world/hash.rs"),
    include_bytes!("world/sky.rs"),
    include_bytes!("world/voxel.rs"),
    include_bytes!("content/shared.rs"),
    include_bytes!("identity.rs"),
    include_bytes!("content/actors.rs"),
    include_bytes!("content/assets.rs"),
    include_bytes!("content/blocks.rs"),
    include_bytes!("content/buildings.rs"),
    include_bytes!("content/dolls.rs"),
    include_bytes!("content/items.rs"),
    include_bytes!("content/time.rs"),
    include_bytes!("content/worldgen.rs"),
];

/// Which layout of `Hello`, `Declined` and the start of `Announce` this core speaks (the module's
/// doc says why it is not the digest). A hand counter, as it must stay put while the rest of the
/// protocol changes: raise it with every change of that layout, and so with the value
/// `the_layout_a_peer_of_another_protocol_must_read_is_pinned_by_the_alpn` pins beside it.
pub const ALPN: &[u8] = b"mork/handshake3";

/// An announcement on the wire: the build id, the protocol digest, the worldgen version, the
/// content's two identities, the server's actor slots and its view distance.
const ANNOUNCEMENT_BYTES: usize = MORK_BUILD_ID_BYTES + 8 + 4 + 8 * 2 + 4 + 4 * 2;

/// A shared content payload's length, before the payload: 32 bits, as the bound is past sixteen.
const SHARED_CONTENT_LEN_BYTES: usize = 4;
const _: () = assert!(MAX_SHARED_CONTENT_BYTES <= u32::MAX as usize);

/// The smallest UDP payload every QUIC path carries (RFC 9000, section 14), which is quinn's
/// initial MTU and the floor its path MTU discovery never goes below.
const QUIC_MIN_UDP_PAYLOAD_BYTES: usize = 1200;
/// A 1-RTT packet's short header and tag, at their most: the flags byte, the destination connection
/// id at the longest QUIC allows (20 bytes; the client chooses the id the server sends to, and
/// quinn's own are 8), the packet number at its longest (4, which quinn reserves for any packet
/// number) and the AEAD tag (16 in every QUIC cipher suite).
const QUIC_SHORT_HEADER_OVERHEAD_BYTES: usize = 1 + 20 + 4 + 16;
/// A DATAGRAM frame's bytes besides its payload, as quinn bounds them: the frame type and the
/// payload's length as a variable-length integer of at most 8 bytes.
const QUIC_DATAGRAM_FRAME_OVERHEAD_BYTES: usize = 1 + 8;

/// The most bytes a datagram the server sends takes: what quinn lets one datagram carry
/// (`Connection::max_datagram_size`, quinn-proto 0.11) on any path, whatever connection id the
/// client chose, 1150, as long as the client takes DATAGRAM frames of this many bytes and the
/// frame's overhead (its `max_datagram_frame_size`, 1159; this core's client takes 65535). Quinn
/// refuses a larger one, which the server cannot tell from a connection that is gone. Every
/// datagram message is bounded by it, so a fixed buffer of this size holds any of them.
pub const MAX_DATAGRAM_BYTES: usize =
    QUIC_MIN_UDP_PAYLOAD_BYTES - QUIC_SHORT_HEADER_OVERHEAD_BYTES - QUIC_DATAGRAM_FRAME_OVERHEAD_BYTES;

/// What one datagram takes of the link beyond its payload, at the most: the transport's envelope, which a byte
/// budget on what a client is sent charges each datagram.
pub const DATAGRAM_ENVELOPE_BYTES: usize = QUIC_SHORT_HEADER_OVERHEAD_BYTES + QUIC_DATAGRAM_FRAME_OVERHEAD_BYTES;

/// The bytes of a `Digests` or a `ColumnDigests` before its digests: the tag and the count.
const DIGESTS_HEADER_BYTES: usize = 1 + 1;

const CHUNK_POS_BYTES: usize = 12;
const COLUMN_POS_BYTES: usize = 8;
const STATE_BYTES: usize = 12;
const DIGEST_BYTES: usize = CHUNK_POS_BYTES + STATE_BYTES;
const COLUMN_DIGEST_BYTES: usize = COLUMN_POS_BYTES + STATE_BYTES;
/// A column state's payload length: the heights are far fewer bytes than a chunk, so sixteen bits.
const HEIGHTS_LEN_BYTES: usize = 2;
const _: () = assert!(MAX_COLUMN_PAYLOAD_BYTES <= u16::MAX as usize);

/// The most digests one `Digests` carries: what fits a datagram. A `ColumnDigests` carries as many,
/// its digests being no larger.
pub const MAX_DIGESTS: usize = (MAX_DATAGRAM_BYTES - DIGESTS_HEADER_BYTES) / DIGEST_BYTES;
const _: () = assert!(COLUMN_DIGEST_BYTES <= DIGEST_BYTES, "a full ColumnDigests fits a datagram");
const _: () = assert!(MAX_DIGESTS <= u8::MAX as usize, "a digest count is a byte");

/// The bytes of an `Actors` (a tick's part 0) before its records: the tag, the tick, what the client's
/// inputs came to (the last applied and the tick it took, the last refused), the placement and the held intent
/// and the newest input a stall dropped the actions and builds of, the placement, the held intent, the climb byte and
/// the own body's exact offset and velocity (`ActorsHeader`), the part byte, the told flags, the actor count and the
/// departure count.
pub const ACTORS_HEADER_BYTES: usize =
    1 + 8 + 4 + 8 + 4 + 4 + PLACEMENT_BYTES + HELD_BYTES + CLIMB_BYTES + EXACT_BODY_BYTES + PART_BYTES + 1 + 1 + 1;

/// The bytes of an `ActorsPart` (a tick's later part) before its records: the tag, the tick, the part byte,
/// the actor count and the departure count.
pub const ACTORS_PART_HEADER_BYTES: usize = 1 + 8 + PART_BYTES + 1 + 1;

/// A part's place among its tick's: one byte, this part's index in the low nibble and the tick's last in the high.
const PART_BYTES: usize = 1;
const PART_NIBBLE_BITS: u32 = 4;
const PART_NIBBLE_MASK: u8 = (1 << PART_NIBBLE_BITS) - 1;

/// The most parts a tick has: what a nibble counts.
pub const MAX_PARTS: usize = 1 << PART_NIBBLE_BITS;

/// The bits of the told flags byte that are named.
const TOLD_UNTOLD_BIT: u8 = 1;
const TOLD_OVERLOADED_BIT: u8 = 1 << 1;

/// A departure record: the slot and the departure's age in ticks, which the part's tick less gives its own tick.
pub const DEPARTURE_BYTES: usize = 2 + 1;

/// A placement generation: a `u32`.
const PLACEMENT_BYTES: usize = 4;

/// A held intent: its two axes, and a `u16` of its jump, its descend, its grabbing and the steps it has left.
const HELD_BYTES: usize = 1 + 1 + 2;
/// The bits of that `u16`: the jump, the descend, the grabbing, then the steps left, in as many bits as they need.
const HELD_JUMP_BIT: u16 = 1;
const HELD_DESCEND_BIT: u16 = 1 << 1;
const HELD_GRABBING_BIT: u16 = 1 << 2;
const HELD_REMAINING_SHIFT: u32 = 3;
const HELD_REMAINING_BITS: u32 = 9;
const HELD_REMAINING_MASK: u16 = (1 << HELD_REMAINING_BITS) - 1;
const _: () = assert!(
    MAX_STALE_AFTER_TICKS < 1 << HELD_REMAINING_BITS,
    "the steps a held intent has left fit the bits the wire gives them"
);
const _: () = assert!(HELD_REMAINING_SHIFT + HELD_REMAINING_BITS <= u16::BITS, "and the held `u16` holds them");

/// The own actor's climb, a byte of the header alone: whether a grab is pending in the low bit, above it the held
/// ladder's shape (`Facing::shape`) or 0 for none. The mode itself is the actor's own record's.
const CLIMB_BYTES: usize = 1;
const CLIMB_PENDING_BIT: u8 = 1;
const CLIMB_FACING_SHIFT: u32 = 1;
const CLIMB_FACING_BITS: u32 = 3;
const _: () =
    assert!(MORK_SHAPE_LADDER_LAST < 1 << CLIMB_FACING_BITS, "a ladder's shape fits the bits the climb byte gives it");

/// The own body's exact offset and velocity, as the server holds them: six `f32`s. A replay starts from them and not
/// from the actor's record, whose grid rounds a body to just inside a face it stood clear of, where a step decides
/// otherwise than the server's did.
const EXACT_BODY_BYTES: usize = 3 * 4 + 3 * 4;

/// An input's keys, one byte: the jump, the descend and the grabbing, then the action in three bits.
const KEYS_BYTES: usize = 1;
const KEYS_JUMP_BIT: u8 = 1;
const KEYS_DESCEND_BIT: u8 = 1 << 1;
const KEYS_GRABBING_BIT: u8 = 1 << 2;
const KEYS_ACTION_SHIFT: u32 = 3;
const KEYS_ACTION_MASK: u8 = 0b111;
const KEYS_NAMED: u8 = KEYS_JUMP_BIT | KEYS_DESCEND_BIT | KEYS_GRABBING_BIT | KEYS_ACTION_MASK << KEYS_ACTION_SHIFT;
/// What the action's three bits say; 3 is kept for a push off whatever holds the body, and no other value past
/// `ACTION_GET_UP` is named either.
const ACTION_NONE: u8 = 0;
const ACTION_GRAB: u8 = 1;
const ACTION_LET_GO: u8 = 2;
const ACTION_LIE_DOWN: u8 = 4;
const ACTION_GET_UP: u8 = 5;

/// One actor in an `Actors`: its id, kind and flags, its chunk, its offset and velocity in
/// fixed point, its facing and its pitch, its last deed's kind (with its chase bit) and age, and the item it wields.
pub const ACTOR_BYTES: usize = 2 + 1 + 1 + CHUNK_POS_BYTES + 3 * 2 + 3 * 2 + 2 + 2 + 1 + 2 + 1;

/// The most actors one `Actors` (a tick's part 0) carries: what fits a datagram beside its header.
pub const MAX_ACTORS: usize = (MAX_DATAGRAM_BYTES - ACTORS_HEADER_BYTES) / ACTOR_BYTES;
const _: () = assert!(MAX_ACTORS >= 30, "the own actor and 29 others ride part 0");
const _: () = assert!(MAX_ACTORS <= u8::MAX as usize, "an actor count is a byte");

/// The most actors one `ActorsPart` (a tick's later part) carries.
pub const MAX_PART_ACTORS: usize = (MAX_DATAGRAM_BYTES - ACTORS_PART_HEADER_BYTES) / ACTOR_BYTES;
const _: () = assert!(MAX_PART_ACTORS <= u8::MAX as usize, "an actor count is a byte");

/// The bytes of a `Builds` before its outcomes: the tag and the count.
const BUILDS_HEADER_BYTES: usize = 1 + 1;
/// The least bytes of one build outcome in a `Builds`: its sequence number (or span start) as a `u32`, its outcome
/// byte, and its value as a `u32` (chunk version when landed, span end for a dropped or refused span, column version
/// when felled, stage, side and tick when struck, 0 otherwise).
///
/// The outcome byte holds the outcome code in its low six bits, and in its top two how many other chunks a landed
/// build changed, 0 for every other outcome. The step code and `u32` version of each of them follow the value.
const MIN_BUILD_OUTCOME_BYTES: usize = 4 + 1 + 4;
/// The bytes of each other chunk a landed outcome names.
const OTHER_CHUNK_BYTES: usize = 1 + 4;
/// The most bytes of one build outcome, which the bounds of a `Builds` are reckoned by.
const MAX_BUILD_OUTCOME_BYTES: usize = MIN_BUILD_OUTCOME_BYTES + MAX_OTHER_CHUNKS * OTHER_CHUNK_BYTES;

/// Where the outcome byte holds the count of other chunks, above the code.
const OUTCOME_OTHERS_SHIFT: u32 = 6;
const OUTCOME_CODE_MASK: u8 = (1 << OUTCOME_OTHERS_SHIFT) - 1;
const _: () = assert!(MAX_OTHER_CHUNKS <= (u8::MAX >> OUTCOME_OTHERS_SHIFT) as usize, "the count has its bits");

/// How many ticks' `Builds` datagrams carry each build outcome: the tick it was made and the next
/// `R - 1` ticks'. Both ends agree on it so a client knows when a silent outcome was missed.
pub const BUILD_OUTCOME_REPEATS: u32 = 4;

/// The per-seat ring of recent build outcomes: an honest client makes at most two entries a tick
/// (one judged build or dropped span from the step, and one refused span from receipt), kept for
/// `BUILD_OUTCOME_REPEATS` ticks.
pub const BUILD_OUTCOME_RING: usize = 2 * BUILD_OUTCOME_REPEATS as usize;

/// The most build outcomes one `Builds` datagram carries: what fits a datagram.
pub const MAX_BUILD_OUTCOMES: usize = (MAX_DATAGRAM_BYTES - BUILDS_HEADER_BYTES) / MAX_BUILD_OUTCOME_BYTES;
const _: () = assert!(MAX_BUILD_OUTCOMES <= u8::MAX as usize, "a build outcome count is a byte");
const _: () = assert!(BUILD_OUTCOME_REPEATS >= 1, "each build outcome rides at least its own tick");
const _: () = assert!(BUILD_OUTCOME_RING <= MAX_BUILD_OUTCOMES, "a seat's outcome ring fits one Builds datagram");

/// An offset in a chunk is sent in this many steps a metre, a velocity in steps of its own:
/// finer than a client can show, so a snapshot places an actor within a tenth of a millimetre.
const OFFSET_STEPS_PER_METRE: f32 = 8192.0;
/// The finest distance a snapshot tells apart, which a prediction's differences are measured in.
pub const OFFSET_QUANTUM_METRES: f32 = 1.0 / OFFSET_STEPS_PER_METRE;
const VELOCITY_STEPS_PER_METRE: f32 = 256.0;
/// The fastest a body moves along an axis in metres a second, which the record's velocity field can tell and so what
/// every body on the wire has been held to. A speed past it is no body's, and a sweep at one would cross thousands of
/// layers a step.
pub const MAX_BODY_SPEED_METRES: f32 = i16::MAX as f32 / VELOCITY_STEPS_PER_METRE;

/// Why a connection was closed, as the closer says it: the code travels in the QUIC close frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum CloseCode {
    /// The session is over in an orderly way: a goodbye was answered, or the server is stopping.
    Done = 0,
    /// The peer broke the protocol.
    Violation = 1,
    /// The player joined the server again, from another client, which plays their character now.
    Replaced = 2,
}

impl CloseCode {
    #[must_use]
    pub fn from_code(code: u64) -> Option<Self> {
        [Self::Done, Self::Violation, Self::Replaced].into_iter().find(|known| u64::from(*known as u32) == code)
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
    TooManyFollowed = 2,
    /// On new ground: the chunk's square of the map is not among those the client's own player asks for, from
    /// where the server has that player stand.
    FarFromPlayer = 3,
}

impl Refusal {
    fn from_byte(byte: u8) -> Option<Self> {
        [Self::OutOfWorld, Self::TooManyFollowed, Self::FarFromPlayer].into_iter().find(|reason| *reason as u8 == byte)
    }
}

/// Why a join is declined, by the server in a `Declined` or by the client on reading the
/// `Announce` or in the content stage. A code travels, and the words the player reads come from
/// content (`content::DeclineContent`): codes are appended, never renumbered, as the client
/// compiles them in. Codes 3 and 4 are retired and stay unused: they declined content that
/// differed, which a client now takes from the server instead.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Decline {
    /// The peers speak different protocols: their protocol digests differ.
    ProtocolDigest = 1,
    /// Their terrain would differ chunk for chunk.
    WorldgenVersion = 2,
    /// The server has no place left for another player.
    ServerFull = 5,
    /// The client's asset folder lacks an asset pack the content wants, or holds it, or the
    /// release's manifest, at another digest: it cannot draw the content's actor kinds.
    AssetPackMissing = 6,
    /// The client cannot run the content: its own content names what the content lacks, or the
    /// content's block is past the client's budget for it.
    ContentUnusable = 7,
    /// The server sent shared content of another identity than it announced.
    ContentMismatch = 8,
    /// The server announces more actor slots than the client draws (`world.remote_actors`), which would leave actors
    /// the server tells of undrawn.
    TooManyActors = 9,
    /// Not even the shortest view distance the content offers fits what the server lets a client see and the client's
    /// memory and GPU hold.
    NoViewDistanceFits = 10,
}

impl Decline {
    /// Every reason, a function and not a constant because the C header would export the constant.
    pub const fn all() -> [Self; 8] {
        [
            Self::ProtocolDigest,
            Self::WorldgenVersion,
            Self::ServerFull,
            Self::AssetPackMissing,
            Self::ContentUnusable,
            Self::ContentMismatch,
            Self::TooManyActors,
            Self::NoViewDistanceFits,
        ]
    }

    /// The highest code a reason has: a table indexed by code has one entry more.
    pub const fn highest_code() -> u8 {
        let all = Self::all();
        let (mut at, mut highest) = (0, 0);
        while at < all.len() {
            if all[at] as u8 > highest {
                highest = all[at] as u8;
            }
            at += 1;
        }
        highest
    }

    /// Where this reason sits among `all()`, for a table with one entry for each: the codes have
    /// gaps where reasons were retired, so it is not the code.
    pub const fn index(self) -> usize {
        let all = Self::all();
        let mut at = 0;
        while all[at] as u8 != self as u8 {
            at += 1;
        }
        at
    }

    /// The reason in a log line: the field of `declines.json` that names its text, which an
    /// operator or a modder already knows it by.
    pub const fn name(self) -> &'static str {
        match self {
            Self::ProtocolDigest => "protocol_digest",
            Self::WorldgenVersion => "worldgen_version",
            Self::ServerFull => "server_full",
            Self::AssetPackMissing => "asset_pack_missing",
            Self::ContentUnusable => "content_unusable",
            Self::ContentMismatch => "content_mismatch",
            Self::TooManyActors => "too_many_actors",
            Self::NoViewDistanceFits => "no_view_distance_fits",
        }
    }

    pub fn from_byte(byte: u8) -> Option<Self> {
        Self::all().into_iter().find(|reason| *reason as u8 == byte)
    }
}

/// The field a decline's detail sits in: its text, at most 191 bytes, and at least one NUL.
pub const MORK_DECLINE_DETAIL_BYTES: usize = 192;

/// What differed when a join was declined, as the side that declined it saw it: both peers'
/// values where the reason compares them, the cause where it does not (D-WKXBE4UQWRSC7MZS). It
/// travels with the code in `Declined`, so that both sides log it, while the player is shown only
/// the plain words for the code; what is sent carries nothing of the sender's computer (the module's
/// doc). A peer's text is written to a log, so it is printable ASCII,
/// NUL-padded, and bounded; it crosses the C API as plain data in the view.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct MorkDeclineDetail {
    pub text: [u8; MORK_DECLINE_DETAIL_BYTES],
}

/// A byte a detail's text may hold: printable ASCII, the space included, so that the text is one
/// line of a log whatever a peer sent.
const fn is_detail_text(byte: u8) -> bool {
    matches!(byte, b' '..=b'~')
}

impl MorkDeclineDetail {
    /// No detail: what a view holds before a join is declined.
    pub const NONE: Self = Self { text: [0; MORK_DECLINE_DETAIL_BYTES] };

    /// `said`, written into the field: a character outside printable ASCII is written as `?`, and
    /// what does not fit is cut, so any formatting makes a detail without allocating.
    pub fn of(said: fmt::Arguments<'_>) -> Self {
        let mut writer = DetailWriter { detail: Self::NONE, len: 0 };
        fmt::write(&mut writer, said).expect("the writer takes every character");
        writer.detail
    }

    /// The text, up to its padding.
    pub fn text(&self) -> &str {
        let end = self.text.iter().position(|byte| !is_detail_text(*byte)).unwrap_or(self.text.len());
        std::str::from_utf8(&self.text[..end]).expect("printable ASCII is UTF-8")
    }

    /// Whether the field holds what a peer may send: printable text, then nothing but NULs, at
    /// least one. The wire accepts nothing else.
    fn is_well_formed(&self) -> bool {
        let end = self.text.iter().position(|byte| *byte == 0);
        end.is_some_and(|end| {
            self.text[..end].iter().all(|byte| is_detail_text(*byte)) && self.text[end..].iter().all(|byte| *byte == 0)
        })
    }
}

impl Default for MorkDeclineDetail {
    fn default() -> Self {
        Self::NONE
    }
}

impl fmt::Display for MorkDeclineDetail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.text())
    }
}

impl fmt::Debug for MorkDeclineDetail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MorkDeclineDetail({:?})", self.text())
    }
}

/// Writes a detail's text into its field, leaving the last byte its NUL.
struct DetailWriter {
    detail: MorkDeclineDetail,
    len: usize,
}

impl fmt::Write for DetailWriter {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for char in text.chars() {
            if self.len == MORK_DECLINE_DETAIL_BYTES - 1 {
                break;
            }
            let byte = u8::try_from(char).ok().filter(|byte| is_detail_text(*byte)).unwrap_or(b'?');
            self.detail.text[self.len] = byte;
            self.len += 1;
        }
        Ok(())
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

/// What became of a client's build (or a span of them) on the server, as `Builds` tells the client
/// privately (D-X64KZJS6PXJEYSZI). Each variant's wire code is written explicitly in this module,
/// which `PROTOCOL_DIGEST` covers (unlike `build.rs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BuildOutcome {
    /// The build changed the world; the chunk of its `Build::at` is at `version` after it, and each other chunk it
    /// changed at its version in `others`.
    Landed { seq: u32, version: u32, others: ChunkVersions },
    /// The build rules denied the build.
    Denied { seq: u32, reason: Denied },
    /// The build rules allowed the build, but the chunk store refused the edit.
    Unstored { seq: u32 },
    /// Every build of seq `first..=last` that the pilot held was dropped by a stalled step and is
    /// not built.
    Dropped { first: u32, last: u32 },
    /// Every build of seq `first..=last` that the pilot held was refused on receipt and is not
    /// built.
    Refused { first: u32, last: u32 },
    /// An unarmed strike damaged a standing plant without felling it: the stage and the side it now
    /// shows, as a `Cracks` tells everyone, and the tick of the blow (`struck_tick`), as this and the
    /// `Cracks` overtake each other. Carries no chunk version and no predicted removal.
    Struck { seq: u32, stage: u8, side: u8, tick: u32 },
    /// An unarmed strike felled a standing plant; its column is at `column_version` after it.
    Felled { seq: u32, column_version: u32 },
}

/// One actor as the server tells it.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct ActorWire {
    /// Which actor, among those the server holds; the client's own is in its `Welcome`.
    pub id: u16,
    /// Which actor has held the id: a count of its spawns that wraps within `INCARNATIONS`, so that
    /// a client that missed an actor's leaving still sees the next one to take the id as another.
    pub incarnation: u8,
    /// Its kind, a number among the actors content's.
    pub kind: u8,
    pub state: ActorState,
    /// The last thing it did that others see done, `None` until it has done one.
    pub last_deed: Option<LastDeed>,
    /// Whether it is chasing a target, a mob's stance which a client cannot infer from the state; it rides in the
    /// last deed's kind byte (D-WVI7RZ4E2DOVIKAN).
    pub chasing: bool,
    /// The item it wields, a number among the items content's, 0 for an empty hand: state, told
    /// every frame, so that every client sees what each actor carries.
    pub wielded: u8,
}

/// What an actor did that others see it do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Deed {
    Build(BuildKind),
    /// A mob's swing at a block that stops it, aged from its start: whether it hits is not known yet.
    Bash,
}

/// An actor's last deed as the wire tells it: state, not an event (D-X64KZJS6PXJEYSZI), so that a client that
/// missed the snapshot of the tick it took effect or began on learns of it from the next, as far into it as it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LastDeed {
    pub deed: Deed,
    /// Ticks since a build took effect or a swing began, 0 on its own tick; from `u16::MAX` on it stays there
    /// (`ticks`).
    pub age: u16,
}

/// The longest a deed's clip may play, in seconds, for its age to be told to its end at the fastest tick rate a
/// server runs: a saturated age says only that the deed is long past, so no clip that plays may outlast it. A doll
/// whose action clip is longer is refused at load (`actors::doll`), and a mob whose attack clip is
/// (`actors::rigs`).
#[allow(clippy::cast_precision_loss)] // small whole numbers
pub const LONGEST_DEED_CLIP_SECONDS: f64 = u16::MAX as f64 / MAX_TICK_HZ as f64;

impl LastDeed {
    /// `deed`, `ticks` old, its age saturating.
    pub fn aged(deed: Deed, ticks: u64) -> Self {
        Self { deed, age: u16::try_from(ticks).unwrap_or(u16::MAX) }
    }

    /// Its age in ticks; `None` once it has saturated, which says only that it is long past: past the end of any clip
    /// that may play for it (`LONGEST_DEED_CLIP_SECONDS`).
    pub const fn ticks(self) -> Option<u16> {
        if self.age < u16::MAX { Some(self.age) } else { None }
    }
}

/// What an `Actors` says before the actors: when, and what became of the client's inputs. An
/// input that was never applied nor refused is not in it, which tells the client it is yet to be.
/// The header and the client's own actor in the same datagram are one sample of the player's state
/// after the tick's step: a client never pairs the one with an older other.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ActorsHeader {
    /// The tick the actors are as of: the state after the tick's step.
    pub tick: u64,
    /// The sequence number of the last input of the client's the sim applied, 0 before any.
    pub applied_seq: u32,
    /// The tick that input took effect at, which is later than the one it was stamped for when it
    /// arrived late.
    pub applied_tick: u64,
    /// The sequence number of the last input the sim refused, 0 before any.
    pub refused_seq: u32,
    /// The newest input of any stall's due prefix in this placement, 0 before any: a stall drops the build and the
    /// ladder action of every input it takes, so every input not yet applied at or below it lost both.
    pub stalled_seq: u32,
    /// Which placement of the client's actor this is: a count the server advances whenever it
    /// puts the actor somewhere or faces it, which the client echoes in each input so that an
    /// input made for an earlier placement is not applied to this one. The same, whatever
    /// datagram is lost.
    pub placement: u32,
    /// What the player's actor goes on doing with no input to apply.
    pub held: HeldIntent,
    /// Whether the player's actor has a grab that has not attached yet.
    pub grab_pending: bool,
    /// The ladder the player's actor holds, which it does exactly while its record says Climb.
    pub ladder: Option<Facing>,
    /// The player's actor as the server holds it.
    pub exact: ExactBody,
    /// The index of the tick's last part, which this part 0 names for the tick it opens.
    pub last_part: u8,
    /// What the sender says of the client's told set as of this tick.
    pub flags: ToldFlags,
}

/// A body's offset in its chunk (the record's) and its velocity, exactly as the server holds them. Both are finite
/// and in range on the wire, which is what lets them be `Eq`.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct ExactBody {
    pub offset: [f32; 3],
    pub velocity: [f32; 3],
}

impl Eq for ExactBody {}

impl ExactBody {
    /// `state`'s offset and velocity, as the server holds them.
    pub const fn of(state: &ActorState) -> Self {
        Self { offset: state.position.offset, velocity: state.velocity }
    }
}

/// What part 0 says of the client's told set (D-PLHL4VJV6T22U665): the client trusts the set as complete only
/// when no part 0 it relies on says otherwise.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ToldFlags {
    /// The client's interest holds actors that are not in its told set: candidates not yet admitted, or shed.
    pub untold: bool,
    /// Overload has shed actors from the told set that are still in interest.
    pub overloaded: bool,
}

/// A part's place among its tick's parts: the tick has parts `0..=last`, and this is `index`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Part {
    pub index: u8,
    pub last: u8,
}

/// A slot's departure from a client's told set, as of the tick it is stamped with: a later repeat of it keeps that
/// tick, so that it removes neither the same actor told again nor a new occupant of the slot.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Departure {
    pub slot: u16,
    pub tick: u64,
}

/// The intent a player's actor keeps while no input applies, as the sim holds it after a tick's
/// step: the keys, and how many more steps with no input it lasts before it turns neutral, so that
/// a client that continues the step goes on as the server will. Yaw and pitch are the actor's own.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct HeldIntent {
    pub forward: i8,
    pub strafe: i8,
    pub jump: bool,
    pub descend: bool,
    /// The level of the key that grabs, which a grab that found no ladder waits on.
    pub grabbing: bool,
    /// The steps with no input the intent survives; 0 means the next of them turns it neutral.
    pub remaining_ticks: u16,
}

// An `Announce` is built once per join and the other messages are small and short-lived, so boxing
// the announcement would allocate to save a stack copy nobody makes often.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, PartialEq, Debug)]
pub enum Message {
    /// The client's first message: the digest of the protocol it speaks, which the server judges
    /// before it says anything else a client of another protocol could not read.
    Hello {
        protocol_digest: u64,
    },
    Bye,
    /// Asks for the state of a chunk, and for its edits and digests from then on. Without `full`,
    /// an unedited chunk is answered with its hash alone, as the client generates it itself.
    Want {
        pos: ChunkPos,
        full: bool,
    },
    /// The answer to a `Hello` of the server's own protocol digest: what the server is, for the
    /// client to judge and to size its session for. The server has admitted no one yet.
    Announce {
        announcement: MorkAnnouncement,
    },
    /// The client's answer to an `Announce` it accepts, once it holds the server's content: it asks
    /// for a place.
    Join,
    /// The client asks for the server's shared content, which its cache does not hold: at most once
    /// a connection, after `Announce` and before `Join`.
    ContentWant,
    /// The answer to a `ContentWant`: the server's shared content, the one load's payload
    /// (`content::SharedContent::payload`), at most `MAX_SHARED_CONTENT_BYTES`. A reader that holds
    /// the bytes reads it in place (`shared_content_in`); the server writes the payload from its
    /// block after the header (`encode_shared_content_header`).
    SharedContent {
        payload: Vec<u8>,
    },
    /// The answer to a `Join` the server admits.
    Welcome {
        tick_hz: u32,
        /// The longest run a ramp is drawn with, at most `MAX_RUN`: what the server's actor kinds leave at
        /// that tick rate (`ActorsContent::ramp_cap`). Told, so that a client never works it out, and
        /// builds that would work it out differently still draw one surface.
        ramp_cap: u8,
        tick: u64,
        terrain_seed: u64,
        /// The actor the player is.
        actor: u16,
        /// How many ticks past the server's an input may be stamped.
        input_lead_ticks: u32,
        /// How many steps with no input an intent lasts before it turns neutral, at most
        /// `MAX_STALE_AFTER_TICKS`: what a client needs to continue a held intent (`ActorsHeader::held`).
        stale_after_ticks: u32,
        /// The ticks a told actor may go unheard before the client expires it (`told::check` bounds it by the tick
        /// rate): what the server's covered loss trace derives (`told::expiry_ticks`).
        expiry_ticks: u8,
        /// The game time at the sim's tick 0, in game milliseconds since the world began: with the
        /// shared content's day (`world::day`), the time and the sky of every tick.
        game_time_at_start_ms: u64,
        /// Whether the server admits each movement mode for the player, by the mode's value, and why
        /// not when it does not: the client offers what it may ask for, so it need not ask to learn.
        admissions: [MorkModeAdmission; MOVEMENT_MODES],
    },
    /// What the player wants for one tick: `seq` counts the client's inputs from 1, and `tick` is
    /// the server tick it is made for. The sim applies it at that tick's start, or at the next
    /// if that has passed, or refuses it when it is too far ahead. `hand` is the kit slot the
    /// player takes into the hand as that tick begins, sent only when the player chooses, so that
    /// the hand a character keeps is the server's and no client has to know it; which slots there
    /// are is the content's to say. A sender holds it below `u8::MAX`, the one slot the wire has no
    /// byte for, which no kit comes near (`content::MAX_KIT_SLOTS`). `build` is the block the player breaks or places as that tick
    /// begins, which the server makes of the world or ignores. `mode` is the movement mode the
    /// player asks to move in from that tick on, sent only when the player chooses, as the hand is
    /// (D-TKTNTXRXZDPJEZTA); the sim, not the session's reader, takes it or denies it, and a mode
    /// the wire does not name is malformed. `placement` is the placement of the player's actor
    /// (`ActorsHeader::placement`) the input was made for: one made for another is dropped by
    /// the sim whole, so that an input in flight when the server moved the actor does not move it
    /// from where it was.
    Input {
        seq: u32,
        placement: u32,
        tick: u64,
        input: MoveInput,
        hand: Option<u8>,
        build: Option<Build>,
        mode: Option<MorkMovementMode>,
    },
    /// The join declined: by the server to a `Hello` it cannot serve or a `Join` it has no seat for,
    /// or by the client to an `Announce` it cannot play on; whoever sends it ends the connection
    /// after it.
    Declined {
        reason: Decline,
        /// What differed, as the side that declined saw it.
        detail: MorkDeclineDetail,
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
    /// Ends a `Want`: the client has let the chunk go, and hears no more of it. An answer the
    /// server had not sent yet may still come, or not.
    Unwant {
        pos: ChunkPos,
    },
    /// Ends a `WantColumn`, as `Unwant` ends a `Want`.
    UnwantColumn {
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
    /// A tick's edits (`edits`), as `edits_in` reads them.
    Edits(Vec<EditsRecord>),
    /// How far some damaged blocks and plants are cracked as of `tick` (`cracks`), as `cracks_in` reads them,
    /// their chunks told from `origin`.
    Cracks {
        tick: u64,
        origin: ChunkPos,
        cracks: Vec<DamageWord>,
    },
    Digests(Vec<ChunkDigest>),
    ColumnDigests(Vec<ColumnDigest>),
    /// Part 0 of a tick's actors, with the client's own state: every record in it is the actor's whole
    /// state as of `header.tick`, and a slot it lists no more is told by a departure, never by silence.
    Actors {
        header: ActorsHeader,
        actors: Vec<ActorWire>,
        departures: Vec<Departure>,
    },
    /// A later part of a tick's actors (D-PLHL4VJV6T22U665): applicable alone, as of `tick`.
    ActorsPart {
        tick: u64,
        part: Part,
        actors: Vec<ActorWire>,
        departures: Vec<Departure>,
    },
    /// The client's recent build outcomes, repeated for `BUILD_OUTCOME_REPEATS` ticks.
    Builds(Vec<BuildOutcome>),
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
    Digests = 8,
    Refused = 9,
    Declined = 10,
    Announce = 11,
    Join = 12,
    Input = 13,
    Actors = 14,
    WantColumn = 15,
    ColumnState = 16,
    ColumnRefused = 17,
    ColumnDigests = 19,
    Unwant = 20,
    UnwantColumn = 21,
    ContentWant = 22,
    SharedContent = 23,
    Builds = 24,
    ActorsPart = 25,
    Edits = 26,
    Cracks = 27,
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
            Self::Digests,
            Self::Refused,
            Self::Declined,
            Self::Announce,
            Self::Join,
            Self::Input,
            Self::Actors,
            Self::WantColumn,
            Self::ColumnState,
            Self::ColumnRefused,
            Self::ColumnDigests,
            Self::Unwant,
            Self::UnwantColumn,
            Self::ContentWant,
            Self::SharedContent,
            Self::Builds,
            Self::ActorsPart,
            Self::Edits,
            Self::Cracks,
        ]
        .into_iter()
        .find(|tag| *tag as u8 == byte)
    }

    /// The bytes of the body that follow the tag, before any payload.
    pub const fn fixed_body_len(self) -> usize {
        match self {
            Self::Bye | Self::Join | Self::ContentWant => 0,
            Self::SharedContent => SHARED_CONTENT_LEN_BYTES,
            Self::Hello | Self::Tick => 8,
            Self::Digests | Self::ColumnDigests | Self::Builds => 1,
            Self::Declined => 1 + MORK_DECLINE_DETAIL_BYTES,
            Self::Want | Self::Refused => CHUNK_POS_BYTES + 1,
            Self::Unwant => CHUNK_POS_BYTES,
            Self::WantColumn | Self::UnwantColumn => COLUMN_POS_BYTES,
            Self::ColumnRefused => COLUMN_POS_BYTES + 1,
            Self::ColumnState => COLUMN_POS_BYTES + STATE_BYTES + HEIGHTS_LEN_BYTES,
            Self::Welcome => 4 + 1 + 8 + 8 + 2 + 4 + 4 + 1 + 8 + MOVEMENT_MODES,
            Self::Input => 4 + PLACEMENT_BYTES + 8 + 1 + 1 + 2 + 2 + KEYS_BYTES + MODE_BYTES + HAND_BYTES + BUILD_BYTES,
            Self::Actors => ACTORS_HEADER_BYTES - 1,
            Self::ActorsPart => ACTORS_PART_HEADER_BYTES - 1,
            Self::Announce => ANNOUNCEMENT_BYTES,
            Self::ChunkState => CHUNK_POS_BYTES + STATE_BYTES + 4,
            // The origin and the two section counts; what follows them is a datagram's to bound.
            Self::Edits => CHUNK_POS_BYTES + 2,
            // The tick, the origin and the counts; the runs after them end with the datagram.
            Self::Cracks => 8 + CHUNK_POS_BYTES + 1,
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
                (len <= MAX_COLUMN_PAYLOAD_BYTES).then_some(len)
            }
            Self::Digests => {
                let count = usize::from(*body.first()?);
                (count <= MAX_DIGESTS).then_some(count * DIGEST_BYTES)
            }
            Self::ColumnDigests => {
                let count = usize::from(*body.first()?);
                (count <= MAX_DIGESTS).then_some(count * COLUMN_DIGEST_BYTES)
            }
            Self::Actors | Self::ActorsPart => {
                // The two counts end the fixed body: the actors' and the departures'.
                let at = self.fixed_body_len() - 2;
                let (actors, departures) = (usize::from(*body.get(at)?), usize::from(*body.get(at + 1)?));
                let len = actors * ACTOR_BYTES + departures * DEPARTURE_BYTES;
                (1 + self.fixed_body_len() + len <= MAX_DATAGRAM_BYTES).then_some(len)
            }
            // Only a datagram carries any of them (`builds_in`, `edits_in`, `cracks_in`), so no stream can say
            // what follows.
            Self::Builds | Self::Edits | Self::Cracks => None,
            Self::SharedContent => {
                let len = u32::from_le_bytes(body.get(..SHARED_CONTENT_LEN_BYTES)?.try_into().ok()?);
                usize::try_from(len).ok().filter(|len| *len <= MAX_SHARED_CONTENT_BYTES)
            }
            _ => Some(0),
        }
    }
}

/// How many actor records and departure records a part's header says follow it.
#[derive(Clone, Copy)]
struct PartCounts {
    actors: u8,
    departures: u8,
}

/// A cursor over a message's bytes.
#[derive(Clone, Copy)]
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

    fn i16(&mut self) -> Option<i16> {
        self.array().map(i16::from_le_bytes)
    }

    fn i8(&mut self) -> Option<i8> {
        self.array().map(i8::from_le_bytes)
    }

    /// A decline's reason, which is malformed unless it is one of the codes.
    fn decline(&mut self) -> Option<Decline> {
        Decline::from_byte(self.u8()?)
    }

    /// A decline's detail, which is malformed unless it is printable text and its padding.
    fn decline_detail(&mut self) -> Option<MorkDeclineDetail> {
        Some(MorkDeclineDetail { text: self.array()? }).filter(MorkDeclineDetail::is_well_formed)
    }

    /// A pitch, which past straight up or down is malformed.
    fn pitch(&mut self) -> Option<i16> {
        self.i16().filter(|&pitch| pitch_is_valid(pitch))
    }

    /// An actor's pitch and the ticks left of its change of stance, as its `mode` says the two bytes hold them
    /// (`pitch_word`): a change with no ticks left is malformed, and so is a short pitch past a quarter turn.
    fn pitch_and_changing(&mut self, mode: MorkMovementMode) -> Option<(i16, u8)> {
        if !mode.changes() {
            return Some((self.pitch()?, 0));
        }
        let word = self.u16()?;
        let ticks = u8::try_from(word >> SHORT_PITCH_BITS).expect("seven bits");
        // The short pitch's sign bit carried up to the `i16`'s.
        let unused = u16::BITS - SHORT_PITCH_BITS;
        let short = (word << unused).cast_signed() >> unused;
        (ticks != 0 && i32::from(short) >= -SHORT_PITCH_STEPS).then(|| (of_short_pitch(short), ticks))
    }

    /// An input's mode, `None` within when it chooses none; a mode the wire does not name is malformed.
    // The outer `None` is the reader's malformed, as every read's is.
    #[allow(clippy::option_option)]
    fn mode(&mut self) -> Option<Option<MorkMovementMode>> {
        match self.u8()?.checked_sub(1) {
            None => Some(None),
            Some(value) => MorkMovementMode::of(value.into()).map(Some),
        }
    }

    /// A welcome's admissions, one a mode; an admission the wire does not name is malformed.
    fn admissions(&mut self) -> Option<[MorkModeAdmission; MOVEMENT_MODES]> {
        let mut admissions = [MorkModeAdmission::Admitted; MOVEMENT_MODES];
        for admission in &mut admissions {
            *admission = MorkModeAdmission::of(self.u8()?.into())?;
        }
        Some(admissions)
    }

    /// An input's build, `None` within when it has none; what it does not name must be zeroed.
    // The outer `None` is the reader's malformed, as every read's is.
    #[allow(clippy::option_option)]
    fn build(&mut self) -> Option<Option<Build>> {
        let (kind, at, block) = (self.u8()?, VoxelPos::new(self.i32()?, self.i32()?, self.i32()?), self.u16()?);
        let parts = [self.i16()?, self.i16()?, self.i16()?];
        if kind == NO_BUILD {
            return (at == VoxelPos::new(0, 0, 0) && block == 0 && parts == [0; 3]).then_some(None);
        }
        let look = Look::new(parts)?;
        match kind {
            BREAK if block == 0 => Some(Some(Build::Break { at, look })),
            PLACE => Some(Some(Build::Place { at, block, look })),
            STRIKE_PLANT if block == 0 => {
                let cell =
                    u8::try_from(at.y).ok().filter(|&c| usize::from(c) < crate::world::plants::CELLS_PER_COLUMN)?;
                let plant = crate::world::plants::PlantId { column: ColumnPos::new(at.x, at.z), cell };
                Some(Some(Build::StrikePlant { plant, look }))
            }
            _ => None,
        }
    }

    /// An actor's last deed, `None` within when it has none, and whether it is chasing; with no deed, its age must
    /// be zeroed, and a bit of the kind byte that is neither the chase's nor the deed's is malformed.
    fn last_deed(&mut self) -> Option<(Option<LastDeed>, bool)> {
        let (byte, age) = (self.u8()?, self.u16()?);
        let chasing = byte & CHASE_FLAG != 0;
        let deed = match byte & !CHASE_FLAG {
            NO_BUILD => (age == 0).then_some(None)?,
            BREAK => Some(Deed::Build(BuildKind::Break)),
            PLACE => Some(Deed::Build(BuildKind::Place)),
            BASH => Some(Deed::Bash),
            _ => return None,
        };
        Some((deed.map(|deed| LastDeed { deed, age }), chasing))
    }

    /// A held intent: what the bits that are not its keys and its steps left hold is zero, and the steps left are
    /// no more than the content lets an intent last.
    fn held(&mut self) -> Option<HeldIntent> {
        let (forward, strafe, bits) = (self.i8()?, self.i8()?, self.u16()?);
        let remaining = (bits >> HELD_REMAINING_SHIFT) & HELD_REMAINING_MASK;
        let named = HELD_JUMP_BIT | HELD_DESCEND_BIT | HELD_GRABBING_BIT | HELD_REMAINING_MASK << HELD_REMAINING_SHIFT;
        (bits & !named == 0 && u32::from(remaining) <= MAX_STALE_AFTER_TICKS).then_some(HeldIntent {
            forward,
            strafe,
            jump: bits & HELD_JUMP_BIT != 0,
            descend: bits & HELD_DESCEND_BIT != 0,
            grabbing: bits & HELD_GRABBING_BIT != 0,
            remaining_ticks: remaining,
        })
    }

    /// The climb byte: above its pending bit, the shape is none or a ladder's, so that no other bit is set.
    fn climb(&mut self) -> Option<(bool, Option<Facing>)> {
        let byte = self.u8()?;
        let ladder = match byte >> CLIMB_FACING_SHIFT {
            0 => None,
            shape => Some(Facing::of_shape(shape)?),
        };
        Some((byte & CLIMB_PENDING_BIT != 0, ladder))
    }

    /// An input's keys and its action: what its bits that are not named hold is zero, and so is no action value the
    /// wire names.
    fn keys(&mut self) -> Option<(bool, bool, bool, Action)> {
        let byte = self.u8()?;
        let action = match (byte >> KEYS_ACTION_SHIFT) & KEYS_ACTION_MASK {
            ACTION_NONE => Action::None,
            ACTION_GRAB => Action::Grab,
            ACTION_LET_GO => Action::LetGo,
            ACTION_LIE_DOWN => Action::LieDown,
            ACTION_GET_UP => Action::GetUp,
            _ => return None,
        };
        (byte & !KEYS_NAMED == 0).then_some((
            byte & KEYS_JUMP_BIT != 0,
            byte & KEYS_DESCEND_BIT != 0,
            byte & KEYS_GRABBING_BIT != 0,
            action,
        ))
    }

    /// A part byte, which is malformed when its index is past the tick's last.
    fn part(&mut self) -> Option<Part> {
        let byte = self.u8()?;
        let (index, last) = (byte & PART_NIBBLE_MASK, byte >> PART_NIBBLE_BITS);
        (index <= last).then_some(Part { index, last })
    }

    /// The told flags, which are malformed when a bit that is not named is set.
    fn told_flags(&mut self) -> Option<ToldFlags> {
        let bits = self.u8()?;
        (bits & !(TOLD_UNTOLD_BIT | TOLD_OVERLOADED_BIT) == 0)
            .then_some(ToldFlags { untold: bits & TOLD_UNTOLD_BIT != 0, overloaded: bits & TOLD_OVERLOADED_BIT != 0 })
    }

    /// An `Actors`'s header and the two counts that end it; part 0 has index 0, and its `last_part` is the tick's.
    fn actors_header(&mut self) -> Option<(ActorsHeader, PartCounts)> {
        let mut header = ActorsHeader {
            tick: self.u64()?,
            applied_seq: self.u32()?,
            applied_tick: self.u64()?,
            refused_seq: self.u32()?,
            stalled_seq: self.u32()?,
            placement: self.u32()?,
            held: self.held()?,
            ..ActorsHeader::default()
        };
        (header.grab_pending, header.ladder) = self.climb()?;
        header.exact = self.exact_body()?;
        let part = self.part().filter(|part| part.index == 0)?;
        header.last_part = part.last;
        header.flags = self.told_flags()?;
        Some((header, self.part_counts()?))
    }

    /// An `ActorsPart`'s tick and part, which is never part 0, and the two counts that end its header.
    fn actors_part_header(&mut self) -> Option<(u64, Part, PartCounts)> {
        let tick = self.u64()?;
        let part = self.part().filter(|part| part.index != 0)?;
        Some((tick, part, self.part_counts()?))
    }

    fn part_counts(&mut self) -> Option<PartCounts> {
        Some(PartCounts { actors: self.u8()?, departures: self.u8()? })
    }

    /// A departure of a part stamped `tick`, which cannot have been before the first tick.
    fn departure(&mut self, tick: u64) -> Option<Departure> {
        let (slot, age) = (self.slot()?, self.u8()?);
        Some(Departure { slot, tick: tick.checked_sub(u64::from(age))? })
    }

    /// A slot, which is malformed when it is past the most a server may declare.
    fn slot(&mut self) -> Option<u16> {
        self.u16().filter(|slot| u32::from(*slot) < MAX_SERVER_ACTORS)
    }

    fn actor(&mut self) -> Option<ActorWire> {
        let (id, kind, flags) = (self.slot()?, self.u8()?, self.u8()?);
        let chunk = [self.i32()?, self.i32()?, self.i32()?];
        let mut offset = [0.0; 3];
        for value in &mut offset {
            *value = offset_of_steps(self.u16()?);
        }
        let mut velocity = [0.0; 3];
        for value in &mut velocity {
            *value = velocity_of_steps(self.i16()?);
        }
        let mode = MorkMovementMode::of(((flags & MODE_MASK) >> MODE_SHIFT).into())?;
        let (yaw, (pitch, changing)) = (self.u16()?, self.pitch_and_changing(mode)?);
        let ((last_deed, chasing), wielded) = (self.last_deed()?, self.u8()?);
        let position = MorkPosition { chunk, offset };
        let grounded = flags & GROUNDED_FLAG != 0;
        let incarnation = flags >> INCARNATION_SHIFT;
        let state = ActorState { position, velocity, grounded, yaw, pitch, mode, changing, ..ActorState::default() };
        Some(ActorWire { id, incarnation, kind, state, last_deed, chasing, wielded })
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

    /// The own body's exact offset and velocity: the offset inside a chunk, as a position's is, and a speed on each
    /// axis within what the record's field could tell, which no body moves past. A value outside either is no body's.
    fn exact_body(&mut self) -> Option<ExactBody> {
        let mut triple = || {
            Some([
                self.array().map(f32::from_le_bytes)?,
                self.array().map(f32::from_le_bytes)?,
                self.array().map(f32::from_le_bytes)?,
            ])
        };
        let (offset, velocity) = (triple()?, triple()?);
        let placed = MorkPosition { chunk: [0; 3], offset }.is_valid();
        let moving = velocity.iter().all(|speed| speed.abs() <= MAX_BODY_SPEED_METRES);
        (placed && moving).then_some(ExactBody { offset, velocity })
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

    /// One build outcome entry: `seq` counts from 1, a landed `version` is non-zero, only a landed one names other
    /// chunks, unused `value` bytes are zero, and a span's end is at least its start.
    fn build_outcome(&mut self) -> Option<BuildOutcome> {
        let (seq, byte, value) = (self.u32()?, self.u8()?, self.u32()?);
        let (code, named) = (byte & OUTCOME_CODE_MASK, byte >> OUTCOME_OTHERS_SHIFT);
        let mut others = ChunkVersions::NONE;
        for _ in 0..named {
            others.push_wire(self.u8()?, self.u32()?).then_some(())?;
        }
        if seq == 0 || (code != OUTCOME_LANDED && named != 0) {
            return None;
        }
        match code {
            OUTCOME_LANDED => (value != 0).then_some(BuildOutcome::Landed { seq, version: value, others }),
            OUTCOME_UNSTORED => (value == 0).then_some(BuildOutcome::Unstored { seq }),
            OUTCOME_DROPPED => (value >= seq).then_some(BuildOutcome::Dropped { first: seq, last: value }),
            OUTCOME_REFUSED => (value >= seq).then_some(BuildOutcome::Refused { first: seq, last: value }),
            OUTCOME_STRUCK => {
                let below_tick = u8::try_from(value & ((1 << STRUCK_TICK_SHIFT) - 1)).expect("five bits");
                let (stage, side) = (below_tick & STRUCK_STAGE_MASK, below_tick >> STRUCK_SIDE_SHIFT);
                (stage != 0).then_some(BuildOutcome::Struck { seq, stage, side, tick: value >> STRUCK_TICK_SHIFT })
            }
            OUTCOME_FELLED => (value != 0).then_some(BuildOutcome::Felled { seq, column_version: value }),
            other => {
                let reason = denied_of_code(other)?;
                (value == 0).then_some(BuildOutcome::Denied { seq, reason })
            }
        }
    }

    /// An announcement a peer may send: `None` for one that is cut short or not well formed.
    fn announcement(&mut self) -> Option<MorkAnnouncement> {
        let build_id = self.array()?;
        let protocol_digest = self.u64()?;
        let worldgen_version = self.u32()?;
        let content = MorkContentIdentity { structural: self.u64()?, full: self.u64()? };
        let actors = self.u32()?;
        let (view_horizontal_m, view_vertical_m) = (self.u32()?, self.u32()?);
        let announcement = MorkAnnouncement {
            build_id,
            worldgen_version,
            protocol_digest,
            content,
            actors,
            view_horizontal_m,
            view_vertical_m,
        };
        announcement.is_well_formed().then_some(announcement)
    }
}

fn put_announcement(out: &mut impl BufMut, announcement: &MorkAnnouncement) {
    out.put_slice(&announcement.build_id);
    out.put_u64_le(announcement.protocol_digest);
    out.put_u32_le(announcement.worldgen_version);
    out.put_u64_le(announcement.content.structural);
    out.put_u64_le(announcement.content.full);
    out.put_u32_le(announcement.actors);
    out.put_u32_le(announcement.view_horizontal_m);
    out.put_u32_le(announcement.view_vertical_m);
}

/// Writes a `SharedContent` message's tag and length, which `len` bytes of payload must follow on
/// the stream: the server writes them from its block, not from a copy for the connection. `len`
/// is at most `MAX_SHARED_CONTENT_BYTES`.
pub fn encode_shared_content_header(out: &mut impl BufMut, len: usize) {
    out.put_u8(Tag::SharedContent as u8);
    out.put_u32_le(u32::try_from(len).expect("a payload is at most MAX_SHARED_CONTENT_BYTES"));
}

/// The payload of a `SharedContent` message, read in place; `None` unless `bytes` is exactly one.
pub fn shared_content_in(bytes: &[u8]) -> Option<&[u8]> {
    let mut reader = Reader(bytes);
    (Tag::from_byte(reader.u8()?)? == Tag::SharedContent).then_some(())?;
    let len = usize::try_from(reader.u32()?).ok().filter(|len| *len <= MAX_SHARED_CONTENT_BYTES)?;
    let payload = reader.take(len)?;
    reader.0.is_empty().then_some(payload)
}

/// An input's hand: 0 when it chooses none, else the kit slot it chooses plus one, as an actor's
/// wielded item is 0 for an empty hand. Every byte decodes: whether a slot is in the kit is the
/// content's to judge.
const HAND_BYTES: usize = 1;
const NO_HAND: u8 = 0;

/// An input's mode: 0 when it chooses none, else the mode's value plus one, as its hand is.
const MODE_BYTES: usize = 1;
const NO_MODE: u8 = 0;

/// A movement mode's value in the byte the wire carries it in.
fn mode_byte(mode: MorkMovementMode) -> u8 {
    u8::try_from(mode as u32).expect("a mode's value is below MOVEMENT_MODES")
}

/// An input's build: what it does, its voxel, the block it places and the look it was aimed along.
/// What a build does not name is carried zeroed, so that an input's length is the tag's.
const BUILD_BYTES: usize = 1 + 3 * 4 + 2 + 3 * 2;
/// What a build does, as an input's build and an actor's last deed both code it.
const NO_BUILD: u8 = 0;
const BREAK: u8 = 1;
const PLACE: u8 = 2;
/// A swing at a block, which an actor's last deed alone may be: an input asks for builds only.
const BASH: u8 = 3;
/// An unarmed strike against a standing plant in `Input::build`; broadcast as `BREAK` on `ActorWire`.
const STRIKE_PLANT: u8 = 4;
/// The top bit of an actor's last deed kind byte: the actor is chasing (D-WVI7RZ4E2DOVIKAN). Its other five idle
/// bits stay zero.
const CHASE_FLAG: u8 = 1 << 7;
const _: () = assert!(BASH < CHASE_FLAG, "a deed's tag leaves the chase bit idle");

const fn build_tag(kind: BuildKind) -> u8 {
    match kind {
        BuildKind::Break => BREAK,
        BuildKind::Place => PLACE,
    }
}

const fn deed_tag(deed: Deed) -> u8 {
    match deed {
        Deed::Build(kind) => build_tag(kind),
        Deed::Bash => BASH,
    }
}

/// An input's keys byte.
fn keys_byte(input: &MoveInput) -> u8 {
    let action = match input.action {
        Action::None => ACTION_NONE,
        Action::Grab => ACTION_GRAB,
        Action::LetGo => ACTION_LET_GO,
        Action::LieDown => ACTION_LIE_DOWN,
        Action::GetUp => ACTION_GET_UP,
    };
    (u8::from(input.jump) * KEYS_JUMP_BIT)
        | (u8::from(input.descend) * KEYS_DESCEND_BIT)
        | (u8::from(input.grabbing) * KEYS_GRABBING_BIT)
        | (action << KEYS_ACTION_SHIFT)
}

/// An input's keys, facing, mode and hand: what an input says besides when it was made and its build.
fn put_move_input(out: &mut impl BufMut, input: MoveInput, hand: Option<u8>, mode: Option<MorkMovementMode>) {
    out.put_i8(input.forward);
    out.put_i8(input.strafe);
    out.put_u16_le(input.yaw);
    out.put_i16_le(input.pitch);
    out.put_u8(keys_byte(&input));
    out.put_u8(mode.map_or(NO_MODE, |mode| mode_byte(mode) + 1));
    // The C API refuses a slot past the content's kit before an input is made, and no
    // kit has u8::MAX slots: a slot the wire cannot carry is a sender's bug.
    let byte = |slot: u8| slot.checked_add(1).expect("a sent hand is a kit slot, below MAX_KIT_SLOTS");
    out.put_u8(hand.map_or(NO_HAND, byte));
}

fn put_build(out: &mut impl BufMut, build: Option<Build>) {
    let (kind, at, block, look) = match build {
        None => (NO_BUILD, VoxelPos::new(0, 0, 0), 0, [0; 3]),
        Some(Build::Break { at, look }) => (BREAK, at, 0, look.parts()),
        Some(Build::Place { at, block, look }) => (PLACE, at, block, look.parts()),
        Some(Build::StrikePlant { plant, look }) => {
            (STRIKE_PLANT, VoxelPos::new(plant.column.x, i32::from(plant.cell), plant.column.z), 0, look.parts())
        }
    };
    out.put_u8(kind);
    for axis in [at.x, at.y, at.z] {
        out.put_i32_le(axis);
    }
    out.put_u16_le(block);
    for part in look {
        out.put_i16_le(part);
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
    (len <= MAX_COLUMN_PAYLOAD_BYTES).then_some(())?;
    let payload = reader.take(len)?;
    reader.0.is_empty().then_some(ColumnAnswer { column, state, payload })
}

/// An actor's flags byte: whether it stands on something, above that bit its movement mode, and
/// above those its incarnation. The mode shares the byte, as a byte more of an actor would take an
/// actor from the most a datagram carries (L-LV4XWVD3MPHJB3NI), and the incarnation gives it the
/// bits (D-WVI7RZ4E2DOVIKAN); a mode value the bits hold that no mode has is malformed.
const GROUNDED_FLAG: u8 = 1;
const MODE_SHIFT: u32 = 1;
const MODE_BITS: u32 = 3;
const MODE_MASK: u8 = ((1 << MODE_BITS) - 1) << MODE_SHIFT;
const _: () = assert!(MOVEMENT_MODES <= 1 << MODE_BITS, "every mode fits an actor's mode bits");
const INCARNATION_SHIFT: u32 = MODE_SHIFT + MODE_BITS;
/// How many incarnations of an id the wire tells apart.
pub const INCARNATIONS: u8 = 1 << (8 - INCARNATION_SHIFT);

/// In a change of stance alone (`MorkMovementMode::changes`), the two bytes of an actor's pitch hold the ticks left
/// of it above a short pitch, so that a record stays as long as it was. The short pitch counts
/// `SHORT_PITCH_STEPS` either way for a quarter turn, in two's complement.
const SHORT_PITCH_BITS: u32 = 9;
const SHORT_PITCH_STEPS: i32 = (1 << (SHORT_PITCH_BITS - 1)) - 1;
const SHORT_PITCH_MASK: u16 = (1 << SHORT_PITCH_BITS) - 1;
const _: () =
    assert!(MAX_CHANGE_TICKS_LEFT < 1 << (u16::BITS - SHORT_PITCH_BITS), "a change's ticks fit above the pitch");

/// `value * to / from`, to the nearest.
fn rescaled(value: i16, from: i32, to: i32) -> i16 {
    let value = i32::from(value);
    let rounded = (value.abs() * to + from / 2) / from;
    i16::try_from(rounded * value.signum()).expect("a pitch, long or short, fits i16")
}

fn to_short_pitch(pitch: i16) -> i16 {
    rescaled(pitch, i32::from(MAX_PITCH), SHORT_PITCH_STEPS)
}

fn of_short_pitch(short: i16) -> i16 {
    rescaled(short, SHORT_PITCH_STEPS, i32::from(MAX_PITCH))
}

/// `pitch` as an `Actors` record tells it in a change of stance, on a coarser grid. A client that holds what it
/// shows against what it was told in one compares it on this.
pub fn on_short_pitch(pitch: i16) -> i16 {
    of_short_pitch(to_short_pitch(pitch))
}

/// An actor's pitch bytes: the pitch, or in a change of stance the ticks left and the short pitch.
fn pitch_word(state: &ActorState) -> u16 {
    if !state.mode.changes() {
        return state.pitch.cast_unsigned();
    }
    // A change that has nothing left has ended, so the step leaves none; one that did would be told as its last tick.
    let ticks = u16::from(state.changing).clamp(1, u16::try_from(MAX_CHANGE_TICKS_LEFT).expect("127"));
    ticks << SHORT_PITCH_BITS | to_short_pitch(state.pitch).cast_unsigned() & SHORT_PITCH_MASK
}

/// An offset in steps, rounded to the nearest and held to what the field can say.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped to the field first
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
fn to_offset_steps(metres: f32) -> u16 {
    (metres * OFFSET_STEPS_PER_METRE).round().clamp(0.0, f32::from(u16::MAX)) as u16
}

#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
fn offset_of_steps(steps: u16) -> f32 {
    f32::from(steps) / OFFSET_STEPS_PER_METRE
}

/// Where an `Actors` message tells a client an actor at `position` is: its offset in whole steps.
/// A client aims from where it is told its player stands, so the server judges its builds from there.
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
pub fn told_position(position: &MorkPosition) -> MorkPosition {
    MorkPosition {
        chunk: position.chunk,
        offset: position.offset.map(|offset| offset_of_steps(to_offset_steps(offset))),
    }
}

#[allow(clippy::cast_possible_truncation)] // clamped to the field first
fn to_steps_i16(metres_per_second: f32) -> i16 {
    (metres_per_second * VELOCITY_STEPS_PER_METRE).round().clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16
}

fn velocity_of_steps(steps: i16) -> f32 {
    f32::from(steps) / VELOCITY_STEPS_PER_METRE
}

fn put_actor(out: &mut impl BufMut, actor: &ActorWire) {
    out.put_u16_le(actor.id);
    out.put_u8(actor.kind);
    let grounded = if actor.state.grounded { GROUNDED_FLAG } else { 0 };
    let mode = mode_byte(actor.state.mode) << MODE_SHIFT;
    out.put_u8(grounded | mode | (actor.incarnation % INCARNATIONS) << INCARNATION_SHIFT);
    put_pos(
        out,
        ChunkPos::new(actor.state.position.chunk[0], actor.state.position.chunk[1], actor.state.position.chunk[2]),
    );
    for offset in actor.state.position.offset {
        out.put_u16_le(to_offset_steps(offset));
    }
    for velocity in actor.state.velocity {
        out.put_i16_le(to_steps_i16(velocity));
    }
    out.put_u16_le(actor.state.yaw);
    out.put_u16_le(pitch_word(&actor.state));
    let (kind, age) = actor.last_deed.map_or((NO_BUILD, 0), |last| (deed_tag(last.deed), last.age));
    out.put_u8(kind | if actor.chasing { CHASE_FLAG } else { 0 });
    out.put_u16_le(age);
    out.put_u8(actor.wielded);
}

fn put_part(out: &mut impl BufMut, part: Part) {
    assert!(part.index <= part.last && usize::from(part.last) < MAX_PARTS, "a tick has at most MAX_PARTS parts");
    out.put_u8(part.last << PART_NIBBLE_BITS | part.index);
}

/// Writes a part's two counts, then its actors, then its departures, each as old as the part's `tick` lets it be.
fn put_records(out: &mut impl BufMut, tick: u64, actors: &[ActorWire], departures: &[Departure]) {
    out.put_u8(u8::try_from(actors.len()).expect("a part carries at most a datagram's actors"));
    out.put_u8(u8::try_from(departures.len()).expect("a part carries at most a datagram's departures"));
    for actor in actors {
        put_actor(out, actor);
    }
    for departure in departures {
        let age = tick.checked_sub(departure.tick).and_then(|age| u8::try_from(age).ok());
        out.put_u16_le(departure.slot);
        out.put_u8(age.expect("a departure is sent no later than a byte of ticks after it"));
    }
}

/// Writes an `Actors` message, a tick's part 0, of `actors` and `departures`, which must fit a datagram
/// (`MAX_ACTORS` actors at most).
pub fn encode_actors(out: &mut impl BufMut, header: &ActorsHeader, actors: &[ActorWire], departures: &[Departure]) {
    out.put_u8(Tag::Actors as u8);
    out.put_u64_le(header.tick);
    out.put_u32_le(header.applied_seq);
    out.put_u64_le(header.applied_tick);
    out.put_u32_le(header.refused_seq);
    out.put_u32_le(header.stalled_seq);
    out.put_u32_le(header.placement);
    let held = &header.held;
    assert!(u32::from(held.remaining_ticks) <= MAX_STALE_AFTER_TICKS, "an intent lasts at most MAX_STALE_AFTER_TICKS");
    out.put_i8(held.forward);
    out.put_i8(held.strafe);
    let keys = (u16::from(held.jump) * HELD_JUMP_BIT)
        | (u16::from(held.descend) * HELD_DESCEND_BIT)
        | (u16::from(held.grabbing) * HELD_GRABBING_BIT);
    out.put_u16_le(keys | (held.remaining_ticks << HELD_REMAINING_SHIFT));
    out.put_u8(
        (u8::from(header.grab_pending) * CLIMB_PENDING_BIT)
            | (header.ladder.map_or(0, Facing::shape) << CLIMB_FACING_SHIFT),
    );
    for value in header.exact.offset.into_iter().chain(header.exact.velocity) {
        out.put_f32_le(value);
    }
    put_part(out, Part { index: 0, last: header.last_part });
    let told = if header.flags.untold { TOLD_UNTOLD_BIT } else { 0 }
        | if header.flags.overloaded { TOLD_OVERLOADED_BIT } else { 0 };
    out.put_u8(told);
    put_records(out, header.tick, actors, departures);
}

/// Writes an `ActorsPart` message, a tick's later part, of `actors` and `departures`, which must fit a datagram.
pub fn encode_actors_part(
    out: &mut impl BufMut,
    tick: u64,
    part: Part,
    actors: &[ActorWire],
    departures: &[Departure],
) {
    assert!(part.index != 0, "part 0 is an `Actors`");
    out.put_u8(Tag::ActorsPart as u8);
    out.put_u64_le(tick);
    put_part(out, part);
    put_records(out, tick, actors, departures);
}

/// The records of a part read in place, all checked: the actors, then the departures.
#[derive(Clone, Copy, Debug)]
pub struct PartRecords<'a> {
    tick: u64,
    actors: &'a [u8],
    departures: &'a [u8],
}

impl<'a> PartRecords<'a> {
    /// The part's actors, each the actor's whole state as of the part's tick.
    pub fn actors(&self) -> impl ExactSizeIterator<Item = ActorWire> + use<'a> {
        let mut reader = Reader(self.actors);
        (0..self.actors.len() / ACTOR_BYTES).map(move |_| reader.actor().expect("the actors were checked"))
    }

    /// The part's departures, each with the tick it departed at.
    pub fn departures(&self) -> impl ExactSizeIterator<Item = Departure> + use<'a> {
        let (mut reader, tick) = (Reader(self.departures), self.tick);
        (0..self.departures.len() / DEPARTURE_BYTES)
            .map(move |_| reader.departure(tick).expect("the departures were checked"))
    }
}

/// The records after a part's header, which must be exactly the counts it said, and each well formed.
fn records_in<'a>(reader: &Reader<'a>, tick: u64, counts: PartCounts) -> Option<PartRecords<'a>> {
    let (actors, departures) =
        (usize::from(counts.actors) * ACTOR_BYTES, usize::from(counts.departures) * DEPARTURE_BYTES);
    (reader.0.len() == actors + departures).then_some(())?;
    let (actors, departures) = reader.0.split_at(actors);
    // Checked whole before any is read, so that what is returned never ends in the middle.
    let mut check = Reader(actors);
    (0..counts.actors).try_for_each(|_| check.actor().map(drop))?;
    let mut check = Reader(departures);
    (0..counts.departures).try_for_each(|_| check.departure(tick).map(drop))?;
    Some(PartRecords { tick, actors, departures })
}

/// An `Actors` message read in place: its header and its records; `None` unless `bytes` is exactly one.
pub fn actors_in(bytes: &[u8]) -> Option<(ActorsHeader, PartRecords<'_>)> {
    let mut reader = Reader(bytes);
    (Tag::from_byte(reader.u8()?)? == Tag::Actors).then_some(())?;
    let (header, counts) = reader.actors_header()?;
    (bytes.len() <= MAX_DATAGRAM_BYTES).then_some(())?;
    Some((header, records_in(&reader, header.tick, counts)?))
}

/// An `ActorsPart` message read in place: its tick, its place among the tick's parts and its records; `None`
/// unless `bytes` is exactly one.
pub fn actors_part_in(bytes: &[u8]) -> Option<(u64, Part, PartRecords<'_>)> {
    let mut reader = Reader(bytes);
    (Tag::from_byte(reader.u8()?)? == Tag::ActorsPart).then_some(())?;
    let (tick, part, counts) = reader.actors_part_header()?;
    (bytes.len() <= MAX_DATAGRAM_BYTES).then_some(())?;
    Some((tick, part, records_in(&reader, tick, counts)?))
}

/// Wire codes for `BuildOutcome`, written explicitly in this module because `build.rs` is not in
/// `PROTOCOL_SOURCES`: adding a `Denied` variant refuses to compile here until it is given a code,
/// moving `PROTOCOL_DIGEST`.
const OUTCOME_LANDED: u8 = 1;
const OUTCOME_UNSTORED: u8 = 2;
const OUTCOME_DROPPED: u8 = 3;
const OUTCOME_REFUSED: u8 = 4;
const OUTCOME_DENIED_UNPLACEABLE: u8 = 5;
const OUTCOME_DENIED_OUT_OF_REACH: u8 = 6;
const OUTCOME_DENIED_NOT_HELD: u8 = 7;
const OUTCOME_DENIED_EMPTY: u8 = 8;
const OUTCOME_DENIED_TAKEN: u8 = 9;
const OUTCOME_DENIED_OCCUPIED: u8 = 10;
const OUTCOME_DENIED_FLOATING: u8 = 11;
const OUTCOME_DENIED_UNSEEN: u8 = 12;
const OUTCOME_STRUCK: u8 = 13;
const OUTCOME_FELLED: u8 = 14;
const OUTCOME_DENIED_STANCE: u8 = 15;
const _: () = assert!(OUTCOME_DENIED_STANCE <= OUTCOME_CODE_MASK, "the highest code leaves the count's bits free");

const fn denied_code(reason: Denied) -> u8 {
    match reason {
        Denied::Unplaceable => OUTCOME_DENIED_UNPLACEABLE,
        Denied::OutOfReach => OUTCOME_DENIED_OUT_OF_REACH,
        Denied::NotHeld => OUTCOME_DENIED_NOT_HELD,
        Denied::Empty => OUTCOME_DENIED_EMPTY,
        Denied::Taken => OUTCOME_DENIED_TAKEN,
        Denied::Occupied => OUTCOME_DENIED_OCCUPIED,
        Denied::Floating => OUTCOME_DENIED_FLOATING,
        Denied::Unseen => OUTCOME_DENIED_UNSEEN,
        Denied::Stance => OUTCOME_DENIED_STANCE,
    }
}

const fn denied_of_code(code: u8) -> Option<Denied> {
    match code {
        OUTCOME_DENIED_UNPLACEABLE => Some(Denied::Unplaceable),
        OUTCOME_DENIED_OUT_OF_REACH => Some(Denied::OutOfReach),
        OUTCOME_DENIED_NOT_HELD => Some(Denied::NotHeld),
        OUTCOME_DENIED_EMPTY => Some(Denied::Empty),
        OUTCOME_DENIED_TAKEN => Some(Denied::Taken),
        OUTCOME_DENIED_OCCUPIED => Some(Denied::Occupied),
        OUTCOME_DENIED_FLOATING => Some(Denied::Floating),
        OUTCOME_DENIED_UNSEEN => Some(Denied::Unseen),
        OUTCOME_DENIED_STANCE => Some(Denied::Stance),
        _ => None,
    }
}

/// Where a `Struck` outcome's value has the side; the stage is below it.
const STRUCK_SIDE_SHIFT: u32 = 2;
const STRUCK_STAGE_MASK: u8 = (1 << STRUCK_SIDE_SHIFT) - 1;
const _: () = assert!(CRACK_STAGES <= STRUCK_STAGE_MASK);
/// A struck outcome's tick takes the bits over the side, all of the word that is left.
const STRUCK_TICK_SHIFT: u32 = STRUCK_SIDE_SHIFT + PLANT_SIDES.trailing_zeros();
const _: () = assert!(PLANT_SIDES.is_power_of_two());
const STRUCK_TICKS: u64 = 1 << (u32::BITS - STRUCK_TICK_SHIFT);

/// What a struck outcome says of the server tick `tick`: its low bits.
pub fn struck_tick(tick: u64) -> u32 {
    u32::try_from(tick % STRUCK_TICKS).expect("fewer bits than a word")
}

/// How far past the newest server tick heard a struck outcome's may be: it can overtake the datagrams that
/// say the ticks, and some of those can be lost. About a second. A blow further ahead is read as one long
/// past, which costs little, as the next `Cracks` tell of it; and none that is made up can lie so far ahead
/// that it holds off what is said after it for longer than this.
const STRUCK_TICKS_AHEAD: u64 = 32;

/// The server tick a struck outcome says as `said`, to who has heard of the server's tick `newest`: of all
/// it can mean, the latest that is at most `STRUCK_TICKS_AHEAD` past that. `None` when all of those would
/// be before the server's first.
pub const fn struck_tick_said(said: u32, newest: u64) -> Option<u64> {
    let latest = newest.saturating_add(STRUCK_TICKS_AHEAD);
    latest.checked_sub(latest.wrapping_sub(said as u64) % STRUCK_TICKS)
}

fn put_build_outcome(out: &mut impl BufMut, outcome: BuildOutcome) {
    let mut chunks = ChunkVersions::NONE;
    let (seq, code, value) = match outcome {
        BuildOutcome::Landed { seq, version, others } => {
            chunks = others;
            (seq, OUTCOME_LANDED, version)
        }
        BuildOutcome::Denied { seq, reason } => (seq, denied_code(reason), 0),
        BuildOutcome::Unstored { seq } => (seq, OUTCOME_UNSTORED, 0),
        BuildOutcome::Dropped { first, last } => (first, OUTCOME_DROPPED, last),
        BuildOutcome::Refused { first, last } => (first, OUTCOME_REFUSED, last),
        BuildOutcome::Struck { seq, stage, side, tick } => {
            debug_assert!(u64::from(tick) < STRUCK_TICKS, "tick {tick} is not of struck_tick");
            (seq, OUTCOME_STRUCK, u32::from(stage | side << STRUCK_SIDE_SHIFT) | tick << STRUCK_TICK_SHIFT)
        }
        BuildOutcome::Felled { seq, column_version } => (seq, OUTCOME_FELLED, column_version),
    };
    let named = u8::try_from(chunks.wire().count()).expect("MAX_OTHER_CHUNKS at most");
    out.put_u32_le(seq);
    out.put_u8(code | named << OUTCOME_OTHERS_SHIFT);
    out.put_u32_le(value);
    for (step, version) in chunks.wire() {
        out.put_u8(step);
        out.put_u32_le(version);
    }
}

/// Writes a `Builds` message of `outcomes`, which must not be more than `MAX_BUILD_OUTCOMES`.
pub fn encode_builds(out: &mut impl BufMut, outcomes: &[BuildOutcome]) {
    out.put_u8(Tag::Builds as u8);
    out.put_u8(u8::try_from(outcomes.len()).expect("a datagram carries at most MAX_BUILD_OUTCOMES"));
    for &outcome in outcomes {
        put_build_outcome(out, outcome);
    }
}

/// The outcomes of a `Builds` message, read in place; `None` unless `bytes` is exactly one.
pub fn builds_in(bytes: &[u8]) -> Option<impl ExactSizeIterator<Item = BuildOutcome> + '_> {
    let mut reader = Reader(bytes);
    (Tag::from_byte(reader.u8()?)? == Tag::Builds).then_some(())?;
    let count = usize::from(reader.u8()?);
    (count <= MAX_BUILD_OUTCOMES).then_some(())?;
    // Checked whole before any is read, so that what is returned never ends in the middle.
    let mut check = reader;
    (0..count).try_for_each(|_| check.build_outcome().map(drop))?;
    check.0.is_empty().then_some(())?;
    Some((0..count).map(move |_| reader.build_outcome().expect("the outcomes were checked")))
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
            Self::ContentWant => Tag::ContentWant,
            Self::SharedContent { .. } => Tag::SharedContent,
            Self::Declined { .. } => Tag::Declined,
            Self::ChunkState { .. } => Tag::ChunkState,
            Self::Tick { .. } => Tag::Tick,
            Self::Edits(_) => Tag::Edits,
            Self::Cracks { .. } => Tag::Cracks,
            Self::Digests(_) => Tag::Digests,
            Self::Refused { .. } => Tag::Refused,
            Self::WantColumn { .. } => Tag::WantColumn,
            Self::Unwant { .. } => Tag::Unwant,
            Self::UnwantColumn { .. } => Tag::UnwantColumn,
            Self::ColumnState { .. } => Tag::ColumnState,
            Self::ColumnRefused { .. } => Tag::ColumnRefused,
            Self::ColumnDigests(_) => Tag::ColumnDigests,
            Self::Input { .. } => Tag::Input,
            Self::Actors { .. } => Tag::Actors,
            Self::ActorsPart { .. } => Tag::ActorsPart,
            Self::Builds(_) => Tag::Builds,
        }
    }

    /// Appends the message to `out`, which a sender keeps and reuses.
    #[allow(clippy::too_many_lines)] // one arm a tag
    pub fn encode_into(&self, out: &mut impl BufMut) {
        match self {
            Self::Digests(digests) => return encode_digests(out, digests),
            Self::ColumnDigests(digests) => return encode_column_digests(out, digests),
            Self::Actors { header, actors, departures } => return encode_actors(out, header, actors, departures),
            Self::ActorsPart { tick, part, actors, departures } => {
                return encode_actors_part(out, *tick, *part, actors, departures);
            }
            Self::Builds(outcomes) => return encode_builds(out, outcomes),
            Self::Edits(records) => return edits::encode_records(out, records),
            Self::Cracks { tick, origin, cracks } => return encode_cracks(out, *tick, *origin, cracks),
            Self::SharedContent { payload } => {
                encode_shared_content_header(out, payload.len());
                return out.put_slice(payload);
            }
            _ => {}
        }
        out.put_u8(self.tag() as u8);
        match self {
            Self::Bye
            | Self::Join
            | Self::ContentWant
            | Self::SharedContent { .. }
            | Self::Digests(_)
            | Self::ColumnDigests(_)
            | Self::Actors { .. }
            | Self::ActorsPart { .. }
            | Self::Builds(_)
            | Self::Edits(_)
            | Self::Cracks { .. } => {}
            Self::WantColumn { column } | Self::UnwantColumn { column } => put_column(out, *column),
            Self::Unwant { pos } => put_pos(out, *pos),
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
            Self::Input { seq, placement, tick, input, hand, build, mode } => {
                out.put_u32_le(*seq);
                out.put_u32_le(*placement);
                out.put_u64_le(*tick);
                put_move_input(out, *input, *hand, *mode);
                put_build(out, *build);
            }
            Self::Announce { announcement } => put_announcement(out, announcement),
            Self::Hello { protocol_digest } => out.put_u64_le(*protocol_digest),
            Self::Declined { reason, detail } => {
                out.put_u8(*reason as u8);
                out.put_slice(&detail.text);
            }
            Self::Want { pos, full } => {
                put_pos(out, *pos);
                out.put_u8(u8::from(*full));
            }
            Self::Welcome {
                tick_hz,
                ramp_cap,
                tick,
                terrain_seed,
                actor,
                input_lead_ticks,
                stale_after_ticks,
                expiry_ticks,
                game_time_at_start_ms,
                admissions,
            } => {
                out.put_u32_le(*tick_hz);
                out.put_u8(*ramp_cap);
                out.put_u64_le(*tick);
                out.put_u64_le(*terrain_seed);
                out.put_u16_le(*actor);
                out.put_u32_le(*input_lead_ticks);
                out.put_u32_le(*stale_after_ticks);
                out.put_u8(*expiry_ticks);
                out.put_u64_le(*game_time_at_start_ms);
                for admission in admissions {
                    out.put_u8(u8::try_from(*admission as u32).expect("an admission's value is a byte"));
                }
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
        }
    }

    /// The message in a vector of its own; for tests and one-off messages.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.encode_into(&mut out);
        out
    }

    /// `None` for an unknown tag, a wrong length, or a value the message cannot hold.
    #[allow(clippy::too_many_lines)] // one arm a tag
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader(bytes);
        let tag = Tag::from_byte(reader.u8()?)?;
        let body = reader.0;
        let fixed = body.get(..tag.fixed_body_len())?;
        let message = match tag {
            Tag::Hello => Self::Hello { protocol_digest: reader.u64()? },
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
            Tag::Welcome => {
                let tick_hz = reader.u32()?;
                Self::Welcome {
                    tick_hz,
                    ramp_cap: Some(reader.u8()?).filter(|cap| *cap <= MAX_RUN)?,
                    tick: reader.u64()?,
                    terrain_seed: reader.u64()?,
                    actor: reader.u16()?,
                    input_lead_ticks: reader.u32()?,
                    stale_after_ticks: Some(reader.u32()?).filter(|ticks| *ticks <= MAX_STALE_AFTER_TICKS)?,
                    expiry_ticks: Some(reader.u8()?).filter(|ticks| told::check(tick_hz, *ticks).is_ok())?,
                    game_time_at_start_ms: reader.u64()?,
                    admissions: reader.admissions()?,
                }
            }
            Tag::Input => {
                let (seq, placement, tick) = (reader.u32()?, reader.u32()?, reader.u64()?);
                let input = MoveInput {
                    forward: reader.i8()?,
                    strafe: reader.i8()?,
                    yaw: reader.u16()?,
                    pitch: reader.pitch()?,
                    ..MoveInput::default()
                };
                let (jump, descend, grabbing, action) = reader.keys()?;
                let input = MoveInput { jump, descend, action, grabbing, ..input };
                let mode = reader.mode()?;
                Self::Input {
                    seq,
                    placement,
                    tick,
                    input,
                    hand: reader.u8()?.checked_sub(1),
                    build: reader.build()?,
                    mode,
                }
            }
            Tag::Actors => {
                let (header, records) = actors_in(bytes)?;
                return Some(Self::Actors {
                    header,
                    actors: records.actors().collect(),
                    departures: records.departures().collect(),
                });
            }
            Tag::ActorsPart => {
                let (tick, part, records) = actors_part_in(bytes)?;
                return Some(Self::ActorsPart {
                    tick,
                    part,
                    actors: records.actors().collect(),
                    departures: records.departures().collect(),
                });
            }
            Tag::Builds => return Some(Self::Builds(builds_in(bytes)?.collect())),
            Tag::Announce => Self::Announce { announcement: reader.announcement()? },
            Tag::Join => Self::Join,
            Tag::ContentWant => Self::ContentWant,
            Tag::SharedContent => return Some(Self::SharedContent { payload: shared_content_in(bytes)?.to_vec() }),
            Tag::Declined => Self::Declined { reason: reader.decline()?, detail: reader.decline_detail()? },
            Tag::ChunkState => {
                let (pos, state) = (reader.pos()?, reader.state()?);
                let len = usize::try_from(reader.u32()?).ok().filter(|_| tag.trailing_len(fixed).is_some())?;
                Self::ChunkState { pos, state, payload: reader.take(len)?.to_vec() }
            }
            Tag::Refused => Self::Refused { pos: reader.pos()?, reason: Refusal::from_byte(reader.u8()?)? },
            Tag::Tick => Self::Tick { tick: reader.u64()? },
            Tag::Edits => return Some(Self::Edits(edits_in(bytes)?.collect())),
            Tag::Cracks => {
                let (tick, origin, cracks) = cracks_in(bytes)?;
                return Some(Self::Cracks { tick, origin, cracks: cracks.collect() });
            }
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
            Tag::Unwant => Self::Unwant { pos: reader.pos()? },
            Tag::UnwantColumn => Self::UnwantColumn { column: reader.column()? },
            Tag::ColumnState => {
                let (column, state) = (reader.column()?, reader.state()?);
                let len = usize::from(reader.u16()?);
                (tag.trailing_len(fixed)? == len).then_some(())?;
                Self::ColumnState { column, state, payload: reader.take(len)?.to_vec() }
            }
            Tag::ColumnRefused => {
                Self::ColumnRefused { column: reader.column()?, reason: Refusal::from_byte(reader.u8()?)? }
            }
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
    use crate::movement::MAX_PITCH;
    use crate::world::block::MorkBlockId;
    use crate::world::chunk::air;
    use crate::world::codec;
    use crate::world::coords::AREA;
    use crate::world::coords::MAX_Y;
    use crate::world::hash::{OFFSET_BASIS, fnv1a_step};
    use crate::world::light::NO_TOP;
    use crate::world::sky::{SEEDED, encode_heights};
    use crate::world::voxel::RampMode;
    use crate::world::voxel::Voxel;

    fn pos() -> ChunkPos {
        ChunkPos::new(-3, 7, i32::MAX)
    }

    fn announcement() -> MorkAnnouncement {
        let mut build_id = [b'a'; MORK_BUILD_ID_BYTES];
        build_id[MORK_BUILD_ID_BYTES - 1] = 0;
        MorkAnnouncement {
            build_id,
            protocol_digest: PROTOCOL_DIGEST,
            worldgen_version: 2,
            content: MorkContentIdentity { structural: u64::MAX, full: 5 },
            actors: 4096,
            view_horizontal_m: 184,
            view_vertical_m: 96,
        }
    }

    fn announce(announcement: &MorkAnnouncement) -> Message {
        Message::Announce { announcement: *announcement }
    }

    /// A detail that fills its field with every printable byte, so that each place is pinned.
    fn full_detail() -> MorkDeclineDetail {
        let mut detail = MorkDeclineDetail::NONE;
        let printable = (b' '..=b'~').cycle();
        for (byte, text) in detail.text[..MORK_DECLINE_DETAIL_BYTES - 1].iter_mut().zip(printable) {
            *byte = text;
        }
        detail
    }

    fn actors_header() -> ActorsHeader {
        ActorsHeader {
            tick: u64::MAX,
            applied_seq: 7,
            applied_tick: 99,
            refused_seq: u32::MAX,
            stalled_seq: u32::MAX - 1,
            placement: u32::MAX,
            held: HeldIntent {
                forward: -128,
                strafe: 127,
                jump: true,
                descend: true,
                grabbing: true,
                remaining_ticks: u16::try_from(MAX_STALE_AFTER_TICKS).expect("a few hundred"),
            },
            grab_pending: true,
            ladder: Facing::of_shape(MORK_SHAPE_LADDER_LAST),
            exact: ExactBody {
                offset: [1.0 / 3.0, 7.999_999, 1.0e-7],
                velocity: [f32::MIN_POSITIVE, -0.0, -MAX_BODY_SPEED_METRES],
            },
            last_part: 15,
            flags: ToldFlags { untold: true, overloaded: true },
        }
    }

    /// An `Actors` message of `actors` alone, as a sender with nothing to depart from sends it.
    fn actors_of(header: ActorsHeader, actors: Vec<ActorWire>) -> Message {
        Message::Actors { header, actors, departures: Vec::new() }
    }

    /// The departures a part of `tick` carries at their oldest and youngest: a byte of ticks ago, and now.
    fn departures(tick: u64) -> Vec<Departure> {
        vec![Departure { slot: HIGHEST_SLOT, tick: tick - 255 }, Departure { slot: 0, tick }]
    }

    /// The highest slot a server may declare.
    const HIGHEST_SLOT: u16 = {
        assert!(MAX_SERVER_ACTORS <= 1 << 16, "a server's slots fit the wire's");
        #[allow(clippy::cast_possible_truncation, reason = "asserted just above")]
        {
            (MAX_SERVER_ACTORS - 1) as u16
        }
    };

    /// An actor whose every number is one the wire holds exactly; its last deed is none, a placing, a break or a
    /// swing, by id.
    fn actor(id: u16) -> ActorWire {
        let last_deed = match id % 4 {
            0 => None,
            1 => Some(LastDeed { deed: Deed::Build(BuildKind::Place), age: u16::MAX }),
            2 => Some(LastDeed { deed: Deed::Build(BuildKind::Break), age: 0 }),
            _ => Some(LastDeed { deed: Deed::Bash, age: 3 }),
        };
        let position = MorkPosition { chunk: [-3, 7, i32::MAX], offset: [0.0, 3.5, 65535.0 / 8192.0] };
        ActorWire {
            id,
            incarnation: INCARNATIONS - 1,
            kind: 2,
            state: ActorState {
                position,
                velocity: [-1.5, 0.0, 49.996_094],
                grounded: true,
                yaw: 40000,
                pitch: -MAX_PITCH,
                mode: MorkMovementMode::Fly,
                ..ActorState::default()
            },
            last_deed,
            chasing: id % 2 == 1,
            wielded: u8::MAX,
        }
    }

    #[allow(clippy::too_many_lines)] // one sample a message and a bound
    fn samples() -> Vec<Message> {
        let state = ChunkState { version: 4, hash: u64::MAX };
        vec![
            Message::Hello { protocol_digest: u64::MAX },
            Message::Bye,
            Message::Want { pos: pos(), full: true },
            Message::Want { pos: pos(), full: false },
            announce(&announcement()),
            announce(&MorkAnnouncement { build_id: [0; MORK_BUILD_ID_BYTES], ..MorkAnnouncement::default() }),
            Message::ContentWant,
            Message::SharedContent { payload: (0..=u8::MAX).collect() },
            Message::SharedContent { payload: Vec::new() },
            Message::Join,
            Message::Welcome {
                tick_hz: 30,
                ramp_cap: MAX_RUN,
                tick: u64::MAX,
                terrain_seed: 7,
                actor: 3,
                input_lead_ticks: 15,
                stale_after_ticks: MAX_STALE_AFTER_TICKS,
                expiry_ticks: 48,
                game_time_at_start_ms: u64::MAX,
                admissions: [
                    MorkModeAdmission::Admitted,
                    MorkModeAdmission::KindCannot,
                    MorkModeAdmission::NotGranted,
                    MorkModeAdmission::ByMovement,
                    MorkModeAdmission::ByMovement,
                    MorkModeAdmission::ByMovement,
                    MorkModeAdmission::ByMovement,
                ],
            },
            Message::Input {
                seq: u32::MAX,
                placement: u32::MAX,
                tick: u64::MAX,
                input: MoveInput {
                    forward: -128,
                    strafe: 127,
                    yaw: u16::MAX,
                    pitch: MAX_PITCH,
                    jump: true,
                    descend: true,
                    grabbing: true,
                    action: Action::LetGo,
                },
                hand: Some(u8::MAX - 1),
                build: Some(Build::Place {
                    at: VoxelPos::new(i32::MIN, -1, i32::MAX),
                    block: MorkBlockId::MAX,
                    look: Look::new([i16::MIN, 0, i16::MAX]).expect("a look"),
                }),
                mode: Some(MorkMovementMode::FlyThrough),
            },
            Message::Input {
                seq: 2,
                placement: 0,
                tick: 3,
                input: MoveInput { grabbing: true, action: Action::Grab, ..MoveInput::default() },
                hand: None,
                build: None,
                mode: None,
            },
            Message::Input {
                seq: 1,
                placement: 0,
                tick: 2,
                input: MoveInput::default(),
                hand: None,
                build: None,
                mode: None,
            },
            Message::Input {
                seq: 3,
                placement: 5,
                tick: 4,
                input: MoveInput::default(),
                hand: Some(0),
                build: Some(Build::Break {
                    at: VoxelPos::new(5, i32::MIN, -6),
                    look: Look::new([0, -1, 0]).expect("a look"),
                }),
                mode: Some(MorkMovementMode::Walk),
            },
            Message::Input {
                seq: 4,
                placement: 5,
                tick: 5,
                input: MoveInput::default(),
                hand: Some(0),
                build: Some(Build::StrikePlant {
                    plant: crate::world::plants::PlantId::new(ColumnPos::new(-3, 7), 2),
                    look: Look::new([1, 0, 0]).expect("a look"),
                }),
                mode: None,
            },
            actors_of(actors_header(), vec![actor(1); MAX_ACTORS]),
            actors_of(ActorsHeader::default(), Vec::new()),
            Message::Actors {
                header: actors_header(),
                actors: vec![actor(2), actor(3), actor(2)],
                departures: departures(u64::MAX),
            },
            Message::ActorsPart {
                tick: u64::MAX,
                part: Part { index: 15, last: 15 },
                actors: vec![actor(1); MAX_PART_ACTORS],
                departures: Vec::new(),
            },
            Message::ActorsPart {
                tick: 255,
                part: Part { index: 1, last: 1 },
                actors: Vec::new(),
                departures: departures(255),
            },
            Message::Declined { reason: Decline::ContentMismatch, detail: full_detail() },
            Message::Declined { reason: Decline::ServerFull, detail: MorkDeclineDetail::NONE },
            Message::ChunkState { pos: pos(), state, payload: vec![1, 2, 3] },
            Message::ChunkState { pos: pos(), state, payload: Vec::new() },
            Message::Refused { pos: pos(), reason: Refusal::OutOfWorld },
            Message::Refused { pos: pos(), reason: Refusal::TooManyFollowed },
            Message::Refused { pos: pos(), reason: Refusal::FarFromPlayer },
            Message::Tick { tick: 7 },
            Message::Edits(edits_of_both_kinds()),
            Message::Cracks { tick: u64::MAX, origin: ChunkPos::new(0, 0, 0), cracks: cracks_apart() },
            Message::Digests(vec![ChunkDigest { pos: pos(), state }; MAX_DIGESTS]),
            Message::Digests(Vec::new()),
            Message::WantColumn { column: column() },
            Message::Unwant { pos: pos() },
            Message::UnwantColumn { column: column() },
            Message::ColumnState { column: column(), state, payload: vec![0; MAX_COLUMN_PAYLOAD_BYTES] },
            Message::ColumnState { column: column(), state, payload: Vec::new() },
            Message::ColumnRefused { column: column(), reason: Refusal::TooManyFollowed },
            Message::ColumnDigests(vec![ColumnDigest { column: column(), state }; MAX_DIGESTS]),
            Message::ColumnDigests(Vec::new()),
            Message::Builds(all_build_outcomes().into_iter().cycle().take(MAX_BUILD_OUTCOMES).collect()),
            Message::Builds(Vec::new()),
        ]
    }

    /// As many other chunks as an outcome tells of, round the origin's.
    fn three_others() -> ChunkVersions {
        let mut others = ChunkVersions::NONE;
        let told = [(ChunkPos::new(-1, 0, 0), 1), (ChunkPos::new(0, 1, 1), 2), (ChunkPos::new(1, -1, 1), u32::MAX)];
        for (chunk, version) in told {
            assert!(others.note(ChunkPos::new(0, 0, 0), chunk, version));
        }
        others
    }

    /// The other chunks of a landed outcome are told as they are, and a malformed list of them is refused.
    #[test]
    fn a_landed_builds_other_chunks_go_there_and_back_and_malformed_ones_are_refused() {
        let of = ChunkPos::new(7, -3, 0);
        let mut others = ChunkVersions::NONE;
        assert!(others.note(of, ChunkPos::new(8, -3, 0), 4) && others.note(of, ChunkPos::new(6, -4, -1), 9));
        assert!(others.note(of, ChunkPos::new(8, -3, 0), 3), "an older version of one held");
        assert!(!others.note(of, of, 1), "the chunk of the build is no other");
        assert!(!others.note(of, ChunkPos::new(9, -3, 0), 1), "two chunks away");
        let landed = BuildOutcome::Landed { seq: 1, version: 2, others };
        let bytes = Message::Builds(vec![landed]).encode();
        let decoded: Vec<_> = builds_in(&bytes).expect("valid").collect();
        assert_eq!(decoded, [landed]);
        let told: Vec<_> = others.iter(of).collect();
        assert_eq!(told, [(ChunkPos::new(8, -3, 0), 4), (ChunkPos::new(6, -4, -1), 9)]);
        assert_eq!(others.version(of, ChunkPos::new(6, -4, -1)), Some(9));
        assert_eq!(others.version(of, ChunkPos::new(7, -2, 0)), None);
        assert!(others.note(of, ChunkPos::new(7, -2, 0), 1));
        assert!(!others.note(of, ChunkPos::new(7, -4, 0), 1), "a fourth chunk");

        // A step code and a version of each, after the tag, the count and the nine bytes of the outcome.
        let slot = |at: usize| 11 + 5 * at;
        let refused = |edit: &dyn Fn(&mut Vec<u8>), why: &str| {
            let mut bad = bytes.clone();
            edit(&mut bad);
            assert!(builds_in(&bad).is_none(), "{why}");
        };
        refused(&|bad| bad[slot(0)] = 14, "the step to the build's own chunk");
        refused(&|bad| bad[slot(0)] = 28, "a step code past the last");
        refused(&|bad| bad[slot(1)] = bad[slot(0)], "a chunk twice");
        refused(&|bad| bad[slot(1) + 1..slot(2)].fill(0), "a chunk with no version");
        refused(&|bad| bad[slot(0)] = 0, "a step code of no chunk");
        refused(&|bad| bad[6] -= 1 << OUTCOME_OTHERS_SHIFT, "fewer chunks named than told");
        refused(&|bad| bad[6] += 1 << OUTCOME_OTHERS_SHIFT, "more chunks named than told");
        refused(&|bad| bad.truncate(bad.len() - 1), "cut short in the last chunk");
        refused(&|bad| bad.push(0), "a byte past the last chunk");
    }

    /// Only a landed outcome may name other chunks, though what follows is a sound one.
    #[test]
    fn a_count_of_other_chunks_is_refused_on_every_outcome_but_a_landed_one() {
        for outcome in all_build_outcomes() {
            let mut bytes = Message::Builds(vec![outcome]).encode();
            if matches!(outcome, BuildOutcome::Landed { .. }) {
                continue;
            }
            assert!(builds_in(&bytes).is_some(), "{outcome:?}");
            bytes[6] |= 1 << OUTCOME_OTHERS_SHIFT;
            bytes.extend_from_slice(&[13, 1, 0, 0, 0]);
            assert!(builds_in(&bytes).is_none(), "{outcome:?} names another chunk");
        }
    }

    #[test]
    fn an_outcome_takes_room_only_for_the_other_chunks_it_names() {
        let mut one = ChunkVersions::NONE;
        assert!(one.note(ChunkPos::new(0, 0, 0), ChunkPos::new(1, 0, 0), 0x0d0e_0f10));
        let landed = |others| BuildOutcome::Landed { seq: 0x0102_0304, version: 0x0506_0708, others };
        let head = [24, 1, 4, 3, 2, 1];
        let version = [8, 7, 6, 5];
        let none = [head.as_slice(), &[OUTCOME_LANDED], &version].concat();
        assert_eq!(Message::Builds(vec![landed(ChunkVersions::NONE)]).encode(), none);
        let of_one = [head.as_slice(), &[0x41], &version, &[15, 0x10, 0x0f, 0x0e, 0x0d]].concat();
        assert_eq!(Message::Builds(vec![landed(one)]).encode(), of_one);
        let of_three =
            [head.as_slice(), &[0xc1], &version, &[13, 1, 0, 0, 0], &[26, 2, 0, 0, 0], &[21, 0xff, 0xff, 0xff, 0xff]];
        assert_eq!(Message::Builds(vec![landed(three_others())]).encode(), of_three.concat());

        let plain = [landed(ChunkVersions::NONE), BuildOutcome::Unstored { seq: 1 }];
        for count in 0..=MAX_BUILD_OUTCOMES {
            let outcomes: Vec<_> = plain.into_iter().cycle().take(count).collect();
            let bytes = Message::Builds(outcomes.clone()).encode();
            assert_eq!(bytes.len(), 2 + 9 * count, "{count} outcomes");
            let read = builds_in(&bytes).expect("valid");
            assert_eq!(read.len(), count);
            assert_eq!(read.collect::<Vec<_>>(), outcomes);
        }
    }

    /// One encoding for each value: whatever one changed byte, or another length, makes of a message is refused or is
    /// read as what encodes back to exactly those bytes.
    #[test]
    fn a_changed_builds_message_is_refused_or_is_the_one_encoding_of_what_it_reads_as() {
        let mut one = ChunkVersions::NONE;
        assert!(one.note(ChunkPos::new(0, 0, 0), ChunkPos::new(1, 0, 0), 1));
        let bytes = Message::Builds(vec![
            BuildOutcome::Landed { seq: 1, version: 2, others: three_others() },
            BuildOutcome::Landed { seq: 2, version: 3, others: one },
            BuildOutcome::Struck { seq: 3, stage: 1, side: 1, tick: 7 },
            BuildOutcome::Dropped { first: 4, last: 5 },
        ])
        .encode();
        let one_encoding = |bad: &[u8]| {
            if let Some(read) = builds_in(bad) {
                assert_eq!(Message::Builds(read.collect()).encode(), bad);
            }
        };
        for at in 0..bytes.len() {
            let mut bad = bytes.clone();
            for byte in 0..=u8::MAX {
                bad[at] = byte;
                one_encoding(&bad);
            }
            assert!(builds_in(&bytes[..at]).is_none(), "cut to {at} bytes");
        }
        for byte in 0..=u8::MAX {
            assert!(builds_in(&[bytes.as_slice(), &[byte]].concat()).is_none(), "{byte} past the end");
        }
    }

    /// One sample of every `BuildOutcome` variant, including every `Denied` reason, so the wire
    /// digest pin covers each explicit code.
    fn all_build_outcomes() -> Vec<BuildOutcome> {
        let mut outcomes = vec![
            BuildOutcome::Landed { seq: 1, version: u32::MAX, others: three_others() },
            BuildOutcome::Landed { seq: 9, version: 1, others: ChunkVersions::NONE },
            BuildOutcome::Unstored { seq: 2 },
            BuildOutcome::Dropped { first: 3, last: 5 },
            BuildOutcome::Refused { first: 6, last: u32::MAX },
            BuildOutcome::Struck { seq: 7, stage: 2, side: 5, tick: struck_tick(u64::MAX) },
            BuildOutcome::Felled { seq: 8, column_version: 9 },
        ];
        for (at, reason) in Denied::all().into_iter().enumerate() {
            let seq = u32::try_from(at).expect("few reasons") + 9;
            outcomes.push(BuildOutcome::Denied { seq, reason });
        }
        outcomes
    }

    fn column() -> ColumnPos {
        ColumnPos::new(-3, i32::MAX)
    }

    /// The most cracks a message carries, each of a chunk or a column of its own, up to the offsets'
    /// ends.
    fn cracks_apart() -> Vec<DamageWord> {
        let block = |x| {
            let at = ChunkPos::new(x, 0, 0).voxel(4095);
            DamageWord::Block(CrackWord { at, stage: CRACK_STAGES, version: u32::MAX })
        };
        let plant = |z| {
            let plant = crate::world::plants::PlantId::new(ColumnPos::new(127, z), 3);
            DamageWord::Plant(PlantWord { plant, stage: CRACK_STAGES, side: PLANT_SIDES - 1 })
        };
        [-128, -1, 0, 1, 127].map(block).into_iter().chain([-128, 0, 127].map(plant)).collect()
    }

    /// A chunk section of two edits and a column section of two changes, each at its bounds.
    fn edits_of_both_kinds() -> Vec<EditsRecord> {
        let (at, column) = (ChunkPos::new(-3, -64, 1000), ColumnPos::new(124, 873));
        let ramp = Voxel::new(3, RampMode::On(15)).expect("it fits");
        let (last, check) = (u32::MAX, 0x0102_0304);
        let voxel = |version, index, voxel| EditsRecord::Voxel(ChunkEntry { pos: at, version, index, voxel });
        let top = |version, index, top| EditsRecord::Top(ColumnEntry { column, version, index, top });
        vec![
            EditsRecord::Chunk(ChunkSection { pos: at, count: 2, last, check }),
            voxel(last - 1, 0, Voxel::default()),
            voxel(last, 4095, ramp),
            EditsRecord::Column(ColumnSection { column, count: 2, last: 2, check }),
            top(1, 0, NO_TOP),
            top(2, 255, MAX_Y - 1),
        ]
    }

    /// `count` edits, each of a chunk of its own that also moves its column's top: a datagram's
    /// worst, the chunk sections first as a decoder yields them.
    fn lone_edits(count: i32) -> Vec<EditsRecord> {
        let chunks = (0..count).flat_map(|n| {
            let (pos, voxel) = (ChunkPos::new(n, 0, -n), Voxel::bare(3).expect("it fits"));
            [
                EditsRecord::Chunk(ChunkSection { pos, count: 1, last: 9, check: 5 }),
                EditsRecord::Voxel(ChunkEntry { pos, version: 9, index: 4095, voxel }),
            ]
        });
        let columns = (0..count).flat_map(|n| {
            let column = ColumnPos::new(n, -n);
            [
                EditsRecord::Column(ColumnSection { column, count: 1, last: 9, check: 5 }),
                EditsRecord::Top(ColumnEntry { column, version: 9, index: 255, top: NO_TOP }),
            ]
        });
        chunks.chain(columns).collect()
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
            // Only a datagram carries `Builds`, `Edits` or `Cracks`, so no stream asks their tags how much
            // follows.
            if matches!(tag, Tag::Builds | Tag::Edits | Tag::Cracks) {
                assert_eq!(tag.trailing_len(body), None);
                continue;
            }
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
    fn shared_content_reads_in_place_and_a_payload_past_the_bound_is_refused() {
        let payload = vec![7; MAX_SHARED_CONTENT_BYTES];
        let bytes = Message::SharedContent { payload: payload.clone() }.encode();
        assert_eq!(shared_content_in(&bytes), Some(payload.as_slice()));
        assert_eq!(Tag::SharedContent.trailing_len(&bytes[1..]), Some(MAX_SHARED_CONTENT_BYTES));
        assert!(shared_content_in(&bytes[..bytes.len() - 1]).is_none());
        assert!(shared_content_in(&[bytes.as_slice(), &[0]].concat()).is_none());
        assert!(shared_content_in(&Message::ContentWant.encode()).is_none());
        let mut header = Vec::new();
        encode_shared_content_header(&mut header, payload.len());
        assert_eq!(header, bytes[..=SHARED_CONTENT_LEN_BYTES], "the header the server writes before its block's bytes");

        let past = u32::try_from(MAX_SHARED_CONTENT_BYTES + 1).expect("the bound fits the field");
        let mut long = Message::SharedContent { payload: vec![0] }.encode();
        long[1..=SHARED_CONTENT_LEN_BYTES].copy_from_slice(&past.to_le_bytes());
        assert_eq!(Tag::SharedContent.trailing_len(&long[1..]), None);
        assert!(shared_content_in(&long).is_none());
        assert_eq!(Message::decode(&long), None);
    }

    /// Which shared payloads load is the protocol's, and this rule is judged outside its sources.
    #[test]
    fn a_shared_payload_with_named_fields_as_a_list_is_refused() {
        let payload = crate::content::tests_support::test_shared().payload();
        // The blocks come first, after their length.
        let (length, rest) = payload.split_first_chunk().expect("the blocks' length");
        let (blocks, others) = rest.split_at(u32::from_le_bytes(*length) as usize);
        let load = |toughness: serde_json::Value| {
            let mut blocks: serde_json::Value = serde_json::from_slice(blocks).expect("JSON");
            blocks["mork.test:brick"]["toughness"] = toughness;
            let blocks = blocks.to_string();
            let length = u32::try_from(blocks.len()).expect("a short text").to_le_bytes();
            let payload = [&length, blocks.as_bytes(), others].concat();
            let bytes = Message::SharedContent { payload }.encode();
            crate::content::SharedContent::from_payload(shared_content_in(&bytes).expect("one message"))
        };
        load(serde_json::json!({"threshold": 80, "durability": 4})).expect("named fields load");
        let why = load(serde_json::json!([80, 4])).expect_err("a list for named fields").to_string();
        let refusal = "blocks.json: blocks.mork.test:brick.toughness: expected named fields, found a list at line ";
        assert!(why.starts_with(refusal), "{why}");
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
    fn actors_read_in_place_as_they_decode() {
        let actors: Vec<_> = (0..3).map(actor).collect();
        let departures = departures(actors_header().tick);
        let bytes = Message::Actors { header: actors_header(), actors: actors.clone(), departures: departures.clone() }
            .encode();
        let (header, read) = actors_in(&bytes).expect("an actors message");
        assert_eq!(header, actors_header());
        assert_eq!((read.actors().collect::<Vec<_>>(), read.departures().collect::<Vec<_>>()), (actors, departures));
        assert!(actors_in(&bytes[..bytes.len() - 1]).is_none());
        assert!(actors_in(&Message::Tick { tick: 1 }.encode()).is_none());
    }

    #[test]
    fn a_later_part_reads_in_place_as_it_decodes_and_is_not_part_zero() {
        let part = Part { index: 2, last: 5 };
        let actors: Vec<_> = (0..3).map(actor).collect();
        let departures = departures(900);
        let bytes =
            Message::ActorsPart { tick: 900, part, actors: actors.clone(), departures: departures.clone() }.encode();
        let (tick, heard, read) = actors_part_in(&bytes).expect("an actors part");
        assert_eq!((tick, heard), (900, part));
        assert_eq!((read.actors().collect::<Vec<_>>(), read.departures().collect::<Vec<_>>()), (actors, departures));
        assert!(actors_part_in(&bytes[..bytes.len() - 1]).is_none());
        assert!(actors_in(&bytes).is_none(), "a part is no part 0");
        let part_zero = actors_of(actors_header(), Vec::new()).encode();
        assert!(actors_part_in(&part_zero).is_none(), "part 0 is no later part");
    }

    /// Where in an `Actors` its part byte is, and in an `ActorsPart`.
    const PART_AT: usize = CLIMB_AT + CLIMB_BYTES + EXACT_BODY_BYTES;
    const LATER_PART_AT: usize = 1 + 8;

    #[test]
    fn the_exact_base_of_the_own_body_round_trips_to_the_bit() {
        let exact = ExactBody {
            offset: [f32::from_bits(0x3EAA_AAAB), CHUNK_EDGE.next_down(), f32::from_bits(0x3400_0000)],
            velocity: [f32::MIN_POSITIVE, -0.0, MAX_BODY_SPEED_METRES],
        };
        let header = ActorsHeader { exact, ..ActorsHeader::default() };
        let bytes = Message::Actors { header, actors: Vec::new(), departures: Vec::new() }.encode();
        let Some(Message::Actors { header: back, .. }) = Message::decode(&bytes) else { panic!("an `Actors`") };
        let bits = |body: ExactBody| body.offset.into_iter().chain(body.velocity).map(f32::to_bits).collect::<Vec<_>>();
        assert_eq!(bits(back.exact), bits(exact));
    }

    /// The edge of a chunk in metres, which no offset reaches.
    #[allow(clippy::cast_precision_loss, reason = "8, exact in f32")]
    const CHUNK_EDGE: f32 = crate::world::coords::CHUNK_EDGE_METRES as f32;

    #[test]
    fn an_exact_base_that_is_no_body_s_is_refused_whichever_field_it_is_in() {
        let bytes =
            Message::Actors { header: ActorsHeader::default(), actors: Vec::new(), departures: Vec::new() }.encode();
        let exact_at = PART_AT - EXACT_BODY_BYTES;
        for (what, value) in [
            ("not a number", f32::NAN),
            ("infinite", f32::INFINITY),
            ("past any number", f32::MAX),
            ("below the chunk", -f32::MIN_POSITIVE),
            ("on the chunk's far edge", CHUNK_EDGE),
            ("past it", CHUNK_EDGE + 1.0),
            ("a speed past the field's", MAX_BODY_SPEED_METRES.next_up()),
            ("a speed backwards past it", -MAX_BODY_SPEED_METRES.next_up()),
        ] {
            for field in 0..6 {
                let mut bad = bytes.clone();
                bad[exact_at + 4 * field..][..4].copy_from_slice(&value.to_le_bytes());
                let offset_field = field < 3;
                let ok = if offset_field {
                    (0.0..CHUNK_EDGE).contains(&value)
                } else {
                    value.abs() <= MAX_BODY_SPEED_METRES
                };
                assert_eq!(Message::decode(&bad).is_some(), ok, "{what} in field {field}");
            }
        }
    }

    #[test]
    fn a_part_byte_names_the_part_in_its_low_nibble_and_the_last_in_its_high_and_nothing_past_the_last() {
        let header = ActorsHeader { last_part: 0xA, ..ActorsHeader::default() };
        let bytes = Message::Actors { header, actors: Vec::new(), departures: Vec::new() }.encode();
        assert_eq!(bytes[PART_AT], 0xA0, "part 0 of 0xA: the last in the high nibble");
        let later = Message::ActorsPart {
            tick: 1,
            part: Part { index: 3, last: 0xF },
            actors: Vec::new(),
            departures: Vec::new(),
        }
        .encode();
        assert_eq!(later[LATER_PART_AT], 0xF3);
        let mut past_last = later.clone();
        past_last[LATER_PART_AT] = 0x23;
        assert_eq!(Message::decode(&past_last), None, "part 3 of a tick that ends at 2");
        let mut zero = later;
        zero[LATER_PART_AT] = 0x50;
        assert_eq!(Message::decode(&zero), None, "a later part is never part 0");
        let mut not_zero = bytes;
        not_zero[PART_AT] = 0xA1;
        assert_eq!(Message::decode(&not_zero), None, "an `Actors` is always part 0");
    }

    #[test]
    fn the_told_flags_name_two_bits_and_refuse_the_rest() {
        let flags =
            |untold, overloaded| ActorsHeader { flags: ToldFlags { untold, overloaded }, ..ActorsHeader::default() };
        let encoded = |header| Message::Actors { header, actors: Vec::new(), departures: Vec::new() }.encode();
        let flags_at = PART_AT + PART_BYTES;
        assert_eq!(encoded(flags(true, false))[flags_at], 1);
        assert_eq!(encoded(flags(false, true))[flags_at], 2);
        assert_eq!(encoded(flags(false, false))[flags_at], 0);
        for bit in 2..8 {
            let mut bytes = encoded(flags(true, true));
            bytes[flags_at] |= 1 << bit;
            assert_eq!(Message::decode(&bytes), None, "bit {bit} is not named");
        }
    }

    #[test]
    fn a_departure_is_its_slot_and_an_age_in_ticks_and_cannot_be_older_than_the_first_tick() {
        let header = ActorsHeader { tick: 300, ..ActorsHeader::default() };
        let departures = vec![Departure { slot: 0x0102, tick: 300 - 255 }];
        let bytes = Message::Actors { header, actors: Vec::new(), departures }.encode();
        assert_eq!(bytes[bytes.len() - DEPARTURE_BYTES..], [0x02, 0x01, 255], "the slot, then the age in a byte");
        let young = ActorsHeader { tick: 254, ..ActorsHeader::default() };
        let mut before_the_first = Message::Actors { header: young, actors: Vec::new(), departures: vec![] }.encode();
        let count_at = before_the_first.len() - 1;
        before_the_first[count_at] = 1;
        before_the_first.extend_from_slice(&[0, 0, 255]);
        assert_eq!(Message::decode(&before_the_first), None, "255 ticks before tick 254");
    }

    #[test]
    fn a_slot_past_the_most_a_server_may_declare_is_refused_in_an_actor_and_in_a_departure() {
        let header = ActorsHeader { tick: 300, ..ActorsHeader::default() };
        let at = |actors: Vec<ActorWire>, departures: Vec<Departure>| {
            Message::Actors { header, actors, departures }.encode()
        };
        let highest = at(vec![actor(HIGHEST_SLOT)], vec![Departure { slot: HIGHEST_SLOT, tick: 300 }]);
        assert!(Message::decode(&highest).is_some(), "the highest slot is admitted");
        let past = HIGHEST_SLOT + 1;
        assert_eq!(Message::decode(&at(vec![actor(past)], vec![])), None, "an actor past the slots");
        assert_eq!(
            Message::decode(&at(vec![], vec![Departure { slot: past, tick: 300 }])),
            None,
            "a departure past them"
        );
        let later = |actors: Vec<ActorWire>, departures: Vec<Departure>| {
            Message::ActorsPart { tick: 300, part: Part { index: 1, last: 1 }, actors, departures }.encode()
        };
        assert_eq!(Message::decode(&later(vec![actor(past)], vec![])), None, "a later part's actor past the slots");
        assert_eq!(
            Message::decode(&later(vec![], vec![Departure { slot: past, tick: 300 }])),
            None,
            "a later part's departure past them"
        );
        assert!(
            Message::decode(&later(vec![actor(HIGHEST_SLOT)], vec![])).is_some(),
            "a later part admits the highest"
        );
    }

    #[test]
    fn counts_that_say_more_than_the_bytes_hold_or_than_a_datagram_does_are_refused() {
        let bytes = Message::ActorsPart {
            tick: 300,
            part: Part { index: 1, last: 1 },
            actors: vec![actor(0); 2],
            departures: departures(300),
        }
        .encode();
        let actors_at = LATER_PART_AT + PART_BYTES;
        assert_eq!(bytes[actors_at..actors_at + 2], [2, 2]);
        for index in [actors_at, actors_at + 1] {
            let mut lying = bytes.clone();
            lying[index] = 3;
            assert_eq!(Message::decode(&lying), None, "a count past the bytes at {index}");
        }
        let mut full = bytes;
        full[actors_at] = u8::MAX;
        assert_eq!(Tag::ActorsPart.trailing_len(&full[1..]), None, "255 actors are past a datagram");
    }

    #[test]
    fn every_datagram_message_at_its_fullest_fits_a_datagram() {
        let state = ChunkState { version: 4, hash: 9 };
        let fullest = [
            Message::Tick { tick: u64::MAX },
            actors_of(actors_header(), vec![actor(0); MAX_ACTORS]),
            Message::ActorsPart {
                tick: u64::MAX,
                part: Part { index: 15, last: 15 },
                actors: vec![actor(0); MAX_PART_ACTORS],
                departures: Vec::new(),
            },
            Message::Edits(lone_edits(32)),
            Message::Digests(vec![ChunkDigest { pos: pos(), state }; MAX_DIGESTS]),
            Message::ColumnDigests(vec![ColumnDigest { column: column(), state }; MAX_DIGESTS]),
            Message::Builds(vec![
                BuildOutcome::Landed { seq: 1, version: 2, others: three_others() };
                MAX_BUILD_OUTCOMES
            ]),
        ];
        for message in fullest {
            let bytes = message.encode();
            assert!(bytes.len() <= MAX_DATAGRAM_BYTES, "{message:?} takes {} bytes", bytes.len());
        }
        let one_more = [
            actors_of(actors_header(), vec![actor(0); MAX_ACTORS + 1]),
            Message::ActorsPart {
                tick: u64::MAX,
                part: Part { index: 15, last: 15 },
                actors: vec![actor(0); MAX_PART_ACTORS + 1],
                departures: Vec::new(),
            },
            Message::Digests(vec![ChunkDigest { pos: pos(), state }; MAX_DIGESTS + 1]),
            Message::Builds(vec![
                BuildOutcome::Landed { seq: 1, version: 2, others: three_others() };
                MAX_BUILD_OUTCOMES + 1
            ]),
        ];
        for message in one_more {
            assert!(message.encode().len() > MAX_DATAGRAM_BYTES, "a datagram would carry one more: {message:?}");
        }
    }

    #[test]
    fn builds_read_in_place_pin_their_layout_and_refuse_what_is_malformed() {
        let all = all_build_outcomes();
        let bytes = Message::Builds(all.clone()).encode();
        assert_eq!(bytes[0], 24, "Builds tag");
        assert_eq!(usize::from(bytes[1]), all.len());
        // Nine bytes each, and fifteen more of the one that names three other chunks.
        assert_eq!(bytes.len(), 2 + all.len() * 9 + 15);
        assert_eq!(builds_in(&bytes).expect("valid builds").collect::<Vec<_>>(), all);
        assert!(builds_in(&bytes[..bytes.len() - 1]).is_none(), "truncated");
        assert!(builds_in(&[bytes.as_slice(), &[0]].concat()).is_none(), "trailing byte");
        assert!(builds_in(&Message::Tick { tick: 1 }.encode()).is_none(), "wrong tag");

        // Pin exact wire bytes for a landed entry, a denied entry, and a dropped span.
        let pin = Message::Builds(vec![
            BuildOutcome::Landed { seq: 0x0102_0304, version: 0x0506_0708, others: ChunkVersions::NONE },
            BuildOutcome::Denied { seq: 9, reason: Denied::Taken },
            BuildOutcome::Dropped { first: 10, last: 12 },
        ])
        .encode();
        // Tag 24, count 3; then {seq u32 LE, code u8, value u32 LE} for Landed, Denied::Taken, and Dropped 10..=12.
        let mut expected = vec![24, 3];
        expected.extend_from_slice(&[4, 3, 2, 1, OUTCOME_LANDED, 8, 7, 6, 5]);
        expected.extend_from_slice(&[9, 0, 0, 0, OUTCOME_DENIED_TAKEN, 0, 0, 0, 0]);
        expected.extend_from_slice(&[10, 0, 0, 0, OUTCOME_DROPPED, 12, 0, 0, 0]);
        assert_eq!(pin, expected);

        // Full datagram and malformed count pins.
        let largest = BuildOutcome::Landed { seq: 1, version: 2, others: three_others() };
        let full = Message::Builds(vec![largest; MAX_BUILD_OUTCOMES]).encode();
        assert_eq!((MAX_BUILD_OUTCOMES, full.len()), (47, 2 + 47 * 24));
        assert!(full.len() <= MAX_DATAGRAM_BYTES);
        assert!(builds_in(&full).is_some());
        // One more is refused for its count, however small its outcomes are.
        let too_many = Message::Builds(vec![BuildOutcome::Unstored { seq: 1 }; MAX_BUILD_OUTCOMES + 1]).encode();
        assert!(too_many.len() <= MAX_DATAGRAM_BYTES);
        assert!(builds_in(&too_many).is_none());
        assert_eq!(Message::decode(&too_many), None);

        // Every unknown outcome code (0 and 16..=63) is refused, and so is a byte that tells of other chunks (64 and
        // up) where none follow.
        let valid_codes = OUTCOME_LANDED..=OUTCOME_DENIED_STANCE;
        for byte in 0..=u8::MAX {
            let value = u32::from(matches!(
                byte,
                OUTCOME_LANDED | OUTCOME_DROPPED | OUTCOME_REFUSED | OUTCOME_STRUCK | OUTCOME_FELLED
            ));
            let mut raw = vec![24, 1];
            raw.extend_from_slice(&1u32.to_le_bytes());
            raw.push(byte);
            raw.extend_from_slice(&value.to_le_bytes());
            assert_eq!(builds_in(&raw).is_some(), valid_codes.contains(&byte), "outcome code {byte}");
        }

        // Struck with no stage is refused, whatever its side and tick; Felled with column_version 0 is refused.
        for bad in [0u32, 4, 32, !3] {
            let mut raw = vec![24, 1];
            raw.extend_from_slice(&1u32.to_le_bytes());
            raw.push(OUTCOME_STRUCK);
            raw.extend_from_slice(&bad.to_le_bytes());
            assert!(builds_in(&raw).is_none(), "struck value {bad} is refused");
        }
        let mut zero_felled = Message::Builds(vec![BuildOutcome::Felled { seq: 1, column_version: 1 }]).encode();
        zero_felled[7..11].fill(0);
        assert!(builds_in(&zero_felled).is_none(), "felled column_version 0 is refused");

        // seq == 0 is refused.
        let mut zero_seq =
            Message::Builds(vec![BuildOutcome::Landed { seq: 1, version: 1, others: ChunkVersions::NONE }]).encode();
        zero_seq[2..6].fill(0);
        assert!(builds_in(&zero_seq).is_none(), "seq 0 is refused");

        // Landed with version == 0 is refused (version 0 is reserved for untouched seed terrain).
        let mut zero_version =
            Message::Builds(vec![BuildOutcome::Landed { seq: 1, version: 1, others: ChunkVersions::NONE }]).encode();
        zero_version[7..11].fill(0);
        assert!(builds_in(&zero_version).is_none(), "landed version 0 is refused");

        // Non-zero value on Denied or Unstored is refused.
        for outcome in [BuildOutcome::Unstored { seq: 1 }, BuildOutcome::Denied { seq: 1, reason: Denied::Empty }] {
            let mut nonzero = Message::Builds(vec![outcome]).encode();
            nonzero[7] = 1;
            assert!(builds_in(&nonzero).is_none(), "non-zero value on {outcome:?}");
        }

        // Inverted span (last < first) on Dropped or Refused is refused.
        for code in [OUTCOME_DROPPED, OUTCOME_REFUSED] {
            let mut inverted = vec![24, 1];
            inverted.extend_from_slice(&5u32.to_le_bytes());
            inverted.push(code);
            inverted.extend_from_slice(&4u32.to_le_bytes());
            assert!(builds_in(&inverted).is_none(), "inverted span for code {code}");
        }
    }

    #[test]
    fn the_most_actors_a_part_carries_leave_less_than_an_actor_of_a_datagram() {
        let part_zero = actors_of(actors_header(), vec![actor(0); MAX_ACTORS]).encode();
        assert_eq!((MAX_ACTORS, ACTORS_HEADER_BYTES, part_zero.len()), (30, 66, 66 + 30 * ACTOR_BYTES));
        assert!(MAX_DATAGRAM_BYTES - part_zero.len() < ACTOR_BYTES, "an actor more would not fit");
        let part = Message::ActorsPart {
            tick: 1,
            part: Part { index: 1, last: 1 },
            actors: vec![actor(0); MAX_PART_ACTORS],
            departures: Vec::new(),
        }
        .encode();
        assert_eq!((MAX_PART_ACTORS, ACTORS_PART_HEADER_BYTES), (31, 12));
        assert_eq!(part.len(), MAX_DATAGRAM_BYTES - (MAX_DATAGRAM_BYTES - 12) % ACTOR_BYTES);
    }

    /// Where in an `Actors` its stall's sequence number is, the placement after it, then the held intent: its two
    /// axes and the u16 of keys and steps left, and the climb byte.
    const STALLED_AT: usize = 1 + 8 + 4 + 8 + 4;
    const PLACEMENT_AT: usize = STALLED_AT + 4;
    const HELD_AT: usize = PLACEMENT_AT + PLACEMENT_BYTES;
    const CLIMB_AT: usize = HELD_AT + HELD_BYTES;

    #[test]
    fn a_header_s_stall_placement_and_held_intent_sit_where_the_layout_says_and_its_unnamed_bits_are_zero() {
        let held =
            HeldIntent { forward: -3, strafe: 4, jump: true, descend: false, grabbing: true, remaining_ticks: 200 };
        let header = ActorsHeader { stalled_seq: 0x0A0B_0C0D, placement: 0x0102_0304, held, ..ActorsHeader::default() };
        let bytes = actors_of(header, Vec::new()).encode();
        assert_eq!(bytes[STALLED_AT..STALLED_AT + 4], [0x0D, 0x0C, 0x0B, 0x0A]);
        assert_eq!(bytes[PLACEMENT_AT..PLACEMENT_AT + 4], [4, 3, 2, 1]);
        assert_eq!(bytes[HELD_AT..HELD_AT + 2], [253, 4]);
        assert_eq!(
            bytes[HELD_AT + 2..HELD_AT + 4],
            [0x45, 0x06],
            "bit 0 the jump, bit 1 the descend, bit 2 the grabbing, then 200 in nine bits"
        );
        assert_eq!(actors_in(&bytes).expect("a header").0, header);
        for bit in 12..16 {
            let mut unnamed = bytes.clone();
            unnamed[HELD_AT + 3] |= 1 << (bit - 8);
            assert!(actors_in(&unnamed).is_none(), "bit {bit}, past the steps left, is zero");
        }
        let mut too_long = bytes;
        too_long[HELD_AT + 2..HELD_AT + 4].copy_from_slice(
            &(u16::try_from(MAX_STALE_AFTER_TICKS + 1).expect("small") << HELD_REMAINING_SHIFT).to_le_bytes(),
        );
        assert!(actors_in(&too_long).is_none(), "no intent lasts longer than a server lets one");
    }

    #[test]
    fn a_header_s_climb_byte_tells_a_pending_grab_and_the_ladder_held_and_refuses_the_rest() {
        let climb = |grab_pending, ladder| ActorsHeader { grab_pending, ladder, ..ActorsHeader::default() };
        let byte = |header| actors_of(header, Vec::new()).encode()[CLIMB_AT];
        assert_eq!(byte(climb(false, None)), 0);
        assert_eq!(byte(climb(true, None)), 1);
        for shape in crate::world::block::MORK_SHAPE_LADDER_FIRST..=MORK_SHAPE_LADDER_LAST {
            let ladder = Facing::of_shape(shape);
            let header = climb(shape % 2 == 0, ladder);
            let bytes = actors_of(header, Vec::new()).encode();
            assert_eq!(bytes[CLIMB_AT], u8::from(shape % 2 == 0) | shape << 1, "shape {shape}");
            assert_eq!(actors_in(&bytes).expect("a header").0, header);
        }
        let plain = actors_of(ActorsHeader::default(), Vec::new()).encode();
        for value in 0..=u8::MAX {
            let mut bytes = plain.clone();
            bytes[CLIMB_AT] = value;
            let shape = value >> 1;
            let named = shape <= MORK_SHAPE_LADDER_LAST;
            assert_eq!(actors_in(&bytes).is_some(), named, "climb byte {value:#010b}");
        }
    }

    #[test]
    fn a_welcome_that_says_a_cap_past_what_a_mesh_holds_is_refused() {
        let welcome = |ramp_cap| {
            Message::Welcome {
                tick_hz: 30,
                ramp_cap,
                tick: 0,
                terrain_seed: 0,
                actor: 0,
                input_lead_ticks: 0,
                stale_after_ticks: 0,
                expiry_ticks: 48,
                game_time_at_start_ms: 0,
                admissions: [MorkModeAdmission::Admitted; MOVEMENT_MODES],
            }
            .encode()
        };
        assert!(Message::decode(&welcome(0)).is_some(), "no ramps at all");
        assert!(Message::decode(&welcome(15)).is_some());
        assert_eq!(Message::decode(&welcome(16)), None);
    }

    #[test]
    fn a_welcome_that_says_an_intent_outlasts_what_a_server_allows_is_refused() {
        let welcome = |stale_after_ticks| {
            Message::Welcome {
                tick_hz: 30,
                ramp_cap: 0,
                tick: 0,
                terrain_seed: 0,
                actor: 0,
                input_lead_ticks: 0,
                stale_after_ticks,
                expiry_ticks: 48,
                game_time_at_start_ms: 0,
                admissions: [MorkModeAdmission::Admitted; MOVEMENT_MODES],
            }
            .encode()
        };
        assert!(Message::decode(&welcome(MAX_STALE_AFTER_TICKS)).is_some());
        assert!(Message::decode(&welcome(MAX_STALE_AFTER_TICKS + 1)).is_none());
    }

    #[test]
    fn a_welcome_that_says_an_expiry_not_past_the_floor_interval_is_refused() {
        let welcome = |tick_hz, expiry_ticks| {
            Message::Welcome {
                tick_hz,
                ramp_cap: 0,
                tick: 0,
                terrain_seed: 0,
                actor: 0,
                input_lead_ticks: 0,
                stale_after_ticks: 0,
                expiry_ticks,
                game_time_at_start_ms: 0,
                admissions: [MorkModeAdmission::Admitted; MOVEMENT_MODES],
            }
            .encode()
        };
        assert!(Message::decode(&welcome(30, 48)).is_some(), "the defaults");
        assert!(Message::decode(&welcome(30, 16)).is_some(), "one past the floor interval of 15");
        assert!(Message::decode(&welcome(30, 15)).is_none(), "the floor interval itself");
        assert!(Message::decode(&welcome(30, 0)).is_none());
        assert!(Message::decode(&welcome(1, 1)).is_none(), "no floor interval at 1 Hz");
        assert!(
            Message::decode(&welcome(508, 255)).is_some(),
            "a floor interval of 254 leaves the last tick of a byte"
        );
        assert!(Message::decode(&welcome(510, 255)).is_none(), "a floor interval of 255 leaves none");
    }

    #[test]
    fn an_actor_is_placed_within_a_tenth_of_a_millimetre_and_never_past_its_chunk() {
        let wire = |offset: f32, velocity: f32| {
            let mut one = actor(0);
            one.state.position.offset = [offset, 0.0, 8.0 - 1e-6];
            one.state.velocity = [velocity, 1000.0, -1000.0];
            let bytes = actors_of(ActorsHeader::default(), vec![one]).encode();
            actors_in(&bytes).expect("one").1.actors().next().expect("an actor").state
        };
        let state = wire(1.234_567, 3.3);
        assert!((state.position.offset[0] - 1.234_567).abs() < 1.0 / 8192.0);
        assert!((state.velocity[0] - 3.3).abs() < 1.0 / 256.0);
        assert!(state.position.is_valid(), "the top of a chunk rounds down into it");
        assert_eq!(state.velocity[1..], [127.996_09, -128.0], "a speed no actor has is held to the field");
    }

    #[test]
    fn a_client_hears_an_actor_at_its_told_position_to_the_bit() {
        for offset in [[0.044_194_162, 0.0, 0.366_873_03], [1.234_567, 7.999_9, 8.0 - 1e-6], [3.0, 0.5, 0.000_06]] {
            let mut one = actor(0);
            one.state.position.offset = offset;
            let bytes = actors_of(ActorsHeader::default(), vec![one]).encode();
            let heard = actors_in(&bytes).expect("one").1.actors().next().expect("an actor").state.position;
            let told = told_position(&one.state.position);
            assert_eq!(heard.offset.map(f32::to_bits), told.offset.map(f32::to_bits), "{offset:?}");
            assert_eq!(heard.chunk, told.chunk);
        }
    }

    /// An input that chooses nothing.
    fn plain_input() -> Vec<u8> {
        let input = MoveInput::default();
        Message::Input { seq: 1, placement: 0, tick: 1, input, hand: None, build: None, mode: None }.encode()
    }

    /// Where in an input its mode is: the byte before its hand.
    fn mode_at(input: &[u8]) -> usize {
        input.len() - BUILD_BYTES - HAND_BYTES - MODE_BYTES
    }

    /// Where in an input its keys byte is: the byte before its mode.
    fn keys_at(input: &[u8]) -> usize {
        mode_at(input) - KEYS_BYTES
    }

    /// The input a keys byte decodes to, if it does.
    fn keyed(input: &[u8], byte: u8) -> Option<MoveInput> {
        let mut bytes = input.to_vec();
        bytes[keys_at(input)] = byte;
        match Message::decode(&bytes)? {
            Message::Input { input, .. } => Some(input),
            other => panic!("an input decoded as {other:?}"),
        }
    }

    #[test]
    fn an_input_s_keys_byte_names_its_levels_and_its_action_and_refuses_the_rest() {
        let input = plain_input();
        let key =
            |jump, descend, grabbing, action| MoveInput { jump, descend, action, grabbing, ..MoveInput::default() };
        for (byte, want) in [
            (0, key(false, false, false, Action::None)),
            (1, key(true, false, false, Action::None)),
            (2, key(false, true, false, Action::None)),
            (4, key(false, false, true, Action::None)),
            (1 << 3, key(false, false, false, Action::Grab)),
            (2 << 3, key(false, false, false, Action::LetGo)),
            (7 | 2 << 3, key(true, true, true, Action::LetGo)),
            (4 << 3, key(false, false, false, Action::LieDown)),
            (5 << 3, key(false, false, false, Action::GetUp)),
        ] {
            assert_eq!(keyed(&input, byte), Some(want), "keys byte {byte:#010b}");
        }
        for byte in 0..=u8::MAX {
            // Action 3 is kept for a push-off, 6 and 7 are free.
            let action = (byte >> KEYS_ACTION_SHIFT) & KEYS_ACTION_MASK;
            let named = byte & !KEYS_NAMED == 0 && matches!(action, 0 | 1 | 2 | 4 | 5);
            assert_eq!(keyed(&input, byte).is_some(), named, "keys byte {byte:#010b}");
        }
    }

    #[test]
    fn an_input_s_keys_survive_the_wire_each_way_and_a_build_that_is_not_one_is_refused() {
        for action in [Action::None, Action::Grab, Action::LetGo, Action::LieDown, Action::GetUp] {
            for (jump, descend, grabbing) in
                [(false, false, false), (true, false, true), (false, true, false), (true, true, true)]
            {
                let input = MoveInput { jump, descend, grabbing, action, forward: 5, ..MoveInput::default() };
                let message =
                    Message::Input { seq: 3, placement: 1, tick: 9, input, hand: None, build: None, mode: None };
                assert_eq!(Message::decode(&message.encode()), Some(message));
            }
        }
        let mut bytes = plain_input();
        let build = bytes.len() - BUILD_BYTES;
        bytes[build] = PLACE + 1;
        assert_eq!(Message::decode(&bytes), None);
    }

    #[test]
    fn an_input_is_a_byte_shorter_for_the_one_keys_byte_in_place_of_its_two_flags() {
        assert_eq!(
            plain_input().len(),
            1 + 4 + PLACEMENT_BYTES + 8 + 1 + 1 + 2 + 2 + 1 + MODE_BYTES + HAND_BYTES + BUILD_BYTES
        );
    }

    /// A mode the wire does not name is malformed and refused, so a session that sends one ends rather
    /// than be denied: a denial is for a mode the server knows and does not admit (D-WBK5FRXWG7ZVCJJW's
    /// verbs).
    #[test]
    fn an_input_s_mode_is_none_or_one_the_wire_names() {
        let input = plain_input();
        let at = mode_at(&input);
        let heard: Vec<_> = (0..=u8::MAX)
            .map(|byte| {
                let mut bytes = input.clone();
                bytes[at] = byte;
                match Message::decode(&bytes) {
                    Some(Message::Input { mode, .. }) => Some(mode),
                    _ => None,
                }
            })
            .collect();
        let (named, past) = heard.split_at(1 + MOVEMENT_MODES);
        assert_eq!(
            named,
            [
                Some(None),
                Some(Some(MorkMovementMode::Walk)),
                Some(Some(MorkMovementMode::Fly)),
                Some(Some(MorkMovementMode::FlyThrough)),
                Some(Some(MorkMovementMode::Climb)),
                Some(Some(MorkMovementMode::LyingDown)),
                Some(Some(MorkMovementMode::Prone)),
                Some(Some(MorkMovementMode::GettingUp))
            ]
        );
        assert!(past.iter().all(Option::is_none), "every byte past the last mode is refused");
    }

    /// An actor's mode shares its flags byte with its grounding and incarnation, each told apart. The one value of
    /// its three bits that names no mode is refused.
    #[test]
    fn an_actor_s_mode_is_told_beside_its_grounding_and_incarnation() {
        for mode in MorkMovementMode::all() {
            for (grounded, incarnation) in [(false, 0), (true, INCARNATIONS - 1), (true, 5)] {
                let mut one = actor(0);
                one.state.mode = mode;
                one.state.grounded = grounded;
                one.incarnation = incarnation;
                let bytes = actors_of(ActorsHeader::default(), vec![one]).encode();
                let heard = actors_in(&bytes).expect("one").1.actors().next().expect("an actor");
                assert_eq!((heard.state.mode, heard.state.grounded, heard.incarnation), (mode, grounded, incarnation));
            }
        }
        // Where the flags are: the one byte that an actor in the air is told apart by.
        let told = |grounded| {
            let mut one = actor(0);
            one.state.grounded = grounded;
            actors_of(ActorsHeader::default(), vec![one]).encode()
        };
        let mut bytes = told(false);
        let at = bytes.iter().zip(told(true)).position(|(&air, ground)| air != ground).expect("the flags");
        bytes[at] |= MODE_MASK;
        assert_eq!(Message::decode(&bytes), None, "mode 7 is no mode");
    }

    /// In a change of stance the pitch's two bytes hold the ticks left above a short pitch: every count of ticks with
    /// every short pitch there and back, no ticks and the one short pitch past the quarter turn refused. Every other
    /// mode's pitch is as it was.
    #[test]
    fn a_change_of_stance_tells_its_ticks_left_above_a_short_pitch() {
        let frame = |mode, changing, pitch| {
            let mut one = actor(0);
            (one.state.mode, one.state.changing, one.state.pitch) = (mode, changing, pitch);
            actors_of(ActorsHeader::default(), vec![one]).encode()
        };
        let heard =
            |bytes: &[u8]| actors_in(bytes).map(|(_, records)| records.actors().next().expect("an actor").state);
        let longest = u8::try_from(MAX_CHANGE_TICKS_LEFT).expect("127");
        let still = [MorkMovementMode::Walk, MorkMovementMode::Fly, MorkMovementMode::Prone];
        for mode in [MorkMovementMode::LyingDown, MorkMovementMode::GettingUp] {
            for ticks in 1..=longest {
                for short in -255..=255 {
                    let pitch = of_short_pitch(short);
                    let state = heard(&frame(mode, ticks, pitch)).expect("a change");
                    assert_eq!((state.mode, state.changing, state.pitch), (mode, ticks, pitch), "{short}");
                }
            }
            for pitch in -MAX_PITCH..=MAX_PITCH {
                let state = heard(&frame(mode, 1, pitch)).expect("a change");
                assert!(state.pitch.abs_diff(pitch) <= 33, "{pitch} told as {}: over 0.18 degrees", state.pitch);
            }
            for end in [-MAX_PITCH, MAX_PITCH] {
                assert_eq!(heard(&frame(mode, 1, end)).expect("a change").pitch, end, "straight up and down");
            }
            // Where the two bytes are: what a change tells that differs in its ticks and pitch alone.
            let mut bytes = frame(mode, 1, 0);
            let other = frame(mode, 3, MAX_PITCH);
            let at = bytes.iter().zip(&other).position(|(a, b)| a != b).expect("the pitch");
            let word = |ticks: u16, short: i16| ticks << SHORT_PITCH_BITS | short.cast_unsigned() & SHORT_PITCH_MASK;
            for (ticks, short, what) in [(0, 0, "no ticks left"), (5, -256, "a pitch past straight down")] {
                bytes[at..at + 2].copy_from_slice(&word(ticks, short).to_le_bytes());
                assert_eq!(heard(&bytes), None, "{what}");
            }
        }
        for mode in still {
            for pitch in -MAX_PITCH..=MAX_PITCH {
                let state = heard(&frame(mode, 0, pitch)).expect("no change");
                assert_eq!((state.pitch, state.changing), (pitch, 0), "{mode:?}");
            }
        }
        assert_eq!(ACTOR_BYTES, 36, "a record stays as long as it was");
        const { assert!(MAX_ACTORS >= 30, "part 0 carries as many as before") };
    }

    /// The admissions are `MorkModeAdmission`'s (core/src/movement.rs), named here by value: it judges
    /// which bytes decode from outside the protocol's source, so a reason appended to it fails here,
    /// and the fix, in this file, moves `PROTOCOL_DIGEST`.
    #[test]
    fn a_welcome_s_admission_the_wire_does_not_name_is_refused() {
        let welcome = Message::Welcome {
            tick_hz: 30,
            ramp_cap: 0,
            tick: 0,
            terrain_seed: 0,
            actor: 0,
            input_lead_ticks: 0,
            stale_after_ticks: 0,
            expiry_ticks: 48,
            game_time_at_start_ms: 0,
            admissions: [MorkModeAdmission::Admitted; MOVEMENT_MODES],
        }
        .encode();
        let first = welcome.len() - MOVEMENT_MODES;
        let told = |mode: usize, byte: u8| {
            let mut bytes = welcome.clone();
            bytes[first + mode] = byte;
            match Message::decode(&bytes) {
                Some(Message::Welcome { admissions, .. }) => Some(admissions[mode]),
                _ => None,
            }
        };
        for mode in 0..MOVEMENT_MODES {
            assert_eq!(told(mode, 0), Some(MorkModeAdmission::Admitted));
            assert_eq!(told(mode, 1), Some(MorkModeAdmission::NotGranted));
            assert_eq!(told(mode, 2), Some(MorkModeAdmission::KindCannot));
            assert_eq!(told(mode, 3), Some(MorkModeAdmission::ByMovement));
            assert_eq!(told(mode, 4), None, "no admission has the value 4");
        }
    }

    /// The bound is `pitch_is_valid`'s (core/src/movement.rs), named here by value: it judges which
    /// pitches decode from outside the protocol's source, so a change to it fails here, and the
    /// fix, in this file, moves `PROTOCOL_DIGEST`.
    #[test]
    fn a_pitch_past_straight_up_or_down_is_refused() {
        let input = plain_input();
        // The pitch is the two bytes before the jump.
        let pitch = keys_at(&input) - 2;
        let actors = actors_of(ActorsHeader::default(), vec![actor(1)]).encode();
        // The pitch is the two bytes before an actor's last deed and the item it wields.
        let last = actors.len() - 6;
        for (mut bytes, at) in [(input, pitch), (actors, last)] {
            // A quarter turn, straight up or down, of the 65536 steps of a turn.
            for (beyond, decodes) in
                [(16_384, true), (-16_384, true), (16_385, false), (-16_385, false), (i16::MIN, false)]
            {
                bytes[at..at + 2].copy_from_slice(&beyond.to_le_bytes());
                assert_eq!(Message::decode(&bytes).is_some(), decodes, "pitch {beyond}");
            }
        }
    }

    /// An actor's last deed is none, a break, a placing or a bash, and none has no age: its three bytes, kind and age,
    /// before the item it wields, named here by value. Every byte value 0..=255 is checked: only the four deed
    /// tags, with or without the top chase bit, decode, and a missing deed accepts only age 0.
    #[test]
    fn an_actor_s_last_deed_that_is_not_one_is_refused() {
        let base = actors_of(ActorsHeader::default(), vec![actor(0)]).encode();
        let at = base.len() - 4;
        let check = |byte: u8, age: u16| {
            let mut bytes = base.clone();
            let [low, high] = u16::to_le_bytes(age);
            bytes[at..at + 3].copy_from_slice(&[byte, low, high]);
            let decoded = actors_in(&bytes).map(|(_, records)| {
                let heard = records.actors().next().expect("one");
                (heard.last_deed, heard.chasing)
            });
            let told = |deed| Some((Some(LastDeed { deed, age }), byte & 0x80 != 0));
            let expected = match byte {
                0x00 | 0x80 => (age == 0).then_some((None, byte & 0x80 != 0)),
                0x01 | 0x81 => told(Deed::Build(BuildKind::Break)),
                0x02 | 0x82 => told(Deed::Build(BuildKind::Place)),
                0x03 | 0x83 => told(Deed::Bash),
                _ => None,
            };
            assert_eq!(decoded, expected, "byte {byte:#04x} age {age}");
        };
        for byte in 0..=u8::MAX {
            check(byte, 0);
            check(byte, 1);
        }
        for byte in [0x00, 0x01, 0x02, 0x03, 0x80, 0x81, 0x82, 0x83] {
            check(byte, 65_534);
            check(byte, u16::MAX);
        }
    }

    /// The chase stance is the top bit of the last deed's kind byte, beside any deed or none, and the bit alone
    /// tells it: the same record told chasing and not differs in that one byte and in the bit. No deed, a swing
    /// among them, makes the record any longer.
    #[test]
    fn an_actor_s_chase_stance_rides_the_top_bit_of_its_last_deed_s_kind_byte() {
        let mut length = None;
        for last_deed in [
            None,
            Some(LastDeed { deed: Deed::Build(BuildKind::Break), age: 7 }),
            Some(LastDeed::aged(Deed::Build(BuildKind::Place), u64::MAX)),
            Some(LastDeed { deed: Deed::Bash, age: 13 }),
        ] {
            let told = |chasing| {
                let one = ActorWire { last_deed, chasing, ..actor(0) };
                actors_of(ActorsHeader::default(), vec![one]).encode()
            };
            let (calm, chasing) = (told(false), told(true));
            assert_eq!(calm.len(), *length.get_or_insert(calm.len()), "{last_deed:?}: the record's length");
            let differing: Vec<usize> = (0..calm.len()).filter(|&at| calm[at] != chasing[at]).collect();
            assert_eq!(differing, [calm.len() - 4], "{last_deed:?}: one byte");
            assert_eq!(chasing[calm.len() - 4], calm[calm.len() - 4] | 0x80, "{last_deed:?}: the top bit");
            for (bytes, expected) in [(&calm, false), (&chasing, true)] {
                let (_, records) = actors_in(bytes).expect("decodes");
                let heard = records.actors().next().expect("one");
                assert_eq!((heard.last_deed, heard.chasing), (last_deed, expected), "{last_deed:?}");
            }
        }
    }

    /// The item an actor wields is its last byte, and every byte is one: an item's number or 0, an empty hand.
    /// Which numbers name an item is the content's to say, as for an actor's kind.
    #[test]
    fn an_actor_s_wielded_item_is_its_last_byte_and_any_byte_decodes() {
        let bytes = actors_of(ActorsHeader::default(), vec![actor(0)]).encode();
        for wielded in [0, 1, 2, u8::MAX] {
            let mut bytes = bytes.clone();
            *bytes.last_mut().expect("an actor") = wielded;
            let decoded = actors_in(&bytes).map(|(_, records)| records.actors().next().expect("one").wielded);
            assert_eq!(decoded, Some(wielded));
        }
    }

    /// An input's hand is the byte before its build, and every byte is one: no choice, or a slot one below it.
    #[test]
    fn an_input_s_hand_is_the_byte_before_its_build_and_any_byte_decodes() {
        let bytes = plain_input();
        let at = bytes.len() - BUILD_BYTES - HAND_BYTES;
        for (byte, hand) in [(0, None), (1, Some(0)), (2, Some(1)), (u8::MAX, Some(u8::MAX - 1))] {
            let mut bytes = bytes.clone();
            bytes[at] = byte;
            let decoded = match Message::decode(&bytes) {
                Some(Message::Input { hand, .. }) => Some(hand),
                _ => None,
            };
            assert_eq!(decoded, Some(hand), "byte {byte}");
        }
    }

    #[test]
    fn a_last_deed_s_age_saturates() {
        let broke = Deed::Build(BuildKind::Break);
        for (ticks, age) in
            [(0, 0), (1, 1), (255, 255), (256, 256), (65_535, 65_535), (65_536, 65_535), (u64::MAX, 65_535)]
        {
            assert_eq!(LastDeed::aged(broke, ticks), LastDeed { deed: broke, age }, "{ticks}");
        }
        assert_eq!(LastDeed::aged(Deed::Bash, 65_534).ticks(), Some(65_534), "told to the last tick before it");
        assert_eq!(LastDeed::aged(Deed::Bash, 65_535).ticks(), None, "a saturated age says only long past");
        // At the fastest rate a server ticks, the last age told is within a tick of the longest clip a deed may play.
        let last_told = f64::from(u16::MAX - 1) / f64::from(MAX_TICK_HZ);
        assert!(LONGEST_DEED_CLIP_SECONDS - last_told <= 1.0 / f64::from(MAX_TICK_HZ) + 1e-12);
    }

    #[test]
    fn an_input_that_names_what_its_build_does_not_is_refused() {
        let input = |build| {
            let input = MoveInput::default();
            Message::Input { seq: 1, placement: 0, tick: 1, input, hand: None, build, mode: None }.encode()
        };
        let breaking = Some(Build::Break { at: VoxelPos::new(0, 0, 0), look: Look::new([0, 0, 1]).expect("a look") });
        let striking = Some(Build::StrikePlant {
            plant: crate::world::plants::PlantId::new(ColumnPos::new(0, 0), 3),
            look: Look::new([0, 0, 1]).expect("a look"),
        });
        // The last six bytes are the look, the two before them the block, and the four before
        // those the voxel's z.
        for (what, mut bytes, from_end) in [
            ("a voxel without a build", input(None), 9),
            ("a block without a build", input(None), 7),
            ("a look without a build", input(None), 1),
            ("a block that a break places", input(breaking), 7),
            ("a block that a plant strike places", input(striking), 7),
        ] {
            let at = bytes.len() - from_end;
            bytes[at] = 1;
            assert_eq!(Message::decode(&bytes), None, "{what}");
        }
        // Cell coordinate (`at.y`, bytes `end - 16..end - 12`) must be in `0..PLANTS_PER_COLUMN`.
        for (what, cell_bytes) in [("cell >= 4", [4, 0, 0, 4]), ("negative cell", [0xFF; 4])] {
            let mut bad_cell = input(striking);
            let end = bad_cell.len();
            bad_cell[end - 16..end - 12].copy_from_slice(&cell_bytes);
            assert_eq!(Message::decode(&bad_cell), None, "plant strike with {what}");
        }
        let mut nowhere = input(breaking);
        let end = nowhere.len();
        nowhere[end - 6..].fill(0);
        assert_eq!(Message::decode(&nowhere), None, "a build that looks nowhere");
        let mut swinging = input(breaking);
        swinging[end - BUILD_BYTES] = BASH;
        assert_eq!(Message::decode(&swinging), None, "an input asks for builds only");
    }

    #[test]
    fn more_actors_than_a_datagram_carries_are_refused() {
        let mut bytes = actors_of(ActorsHeader::default(), Vec::new()).encode();
        bytes[ACTORS_HEADER_BYTES - 2] = u8::try_from(MAX_ACTORS + 1).expect("small");
        assert_eq!(Message::decode(&bytes), None);
        assert_eq!(Tag::Actors.trailing_len(&bytes[1..]), None);
    }

    #[test]
    fn a_refusal_with_an_unknown_reason_is_refused() {
        let mut bytes = Message::Refused { pos: pos(), reason: Refusal::OutOfWorld }.encode();
        *bytes.last_mut().expect("not empty") = 0;
        assert_eq!(Message::decode(&bytes), None);
    }

    #[test]
    fn close_codes_round_trip_and_unknown_ones_are_none() {
        for code in [CloseCode::Done, CloseCode::Violation, CloseCode::Replaced] {
            assert_eq!(CloseCode::from_code(u64::from(code as u32)), Some(code));
        }
        assert_eq!(CloseCode::from_code(99), None);
    }

    #[test]
    fn a_decline_of_an_unknown_reason_is_refused() {
        let mut bytes = Message::Declined { reason: Decline::ProtocolDigest, detail: MorkDeclineDetail::NONE }.encode();
        let past_the_last = Decline::highest_code() + 1;
        // Codes 3 and 4 are retired: no peer of this protocol sends them.
        for unknown in [0, 3, 4, past_the_last] {
            bytes[1] = unknown;
            assert_eq!(Message::decode(&bytes), None);
        }
    }

    /// The codes have gaps where reasons were retired, so a reason's place in a table is its place
    /// in `all()`, and a table indexed by code has the highest code's entry.
    #[test]
    fn a_reason_s_index_is_its_place_among_all_whatever_its_code() {
        for (at, reason) in Decline::all().into_iter().enumerate() {
            assert_eq!(reason.index(), at, "{reason:?}");
            assert_eq!(Decline::from_byte(reason as u8), Some(reason));
        }
        assert_eq!(Decline::highest_code(), Decline::NoViewDistanceFits as u8);
        assert_eq!(Decline::NoViewDistanceFits.index(), Decline::all().len() - 1);
    }

    /// A detail is a line of a log whatever a peer sends: printable text, its padding and its NUL.
    #[test]
    fn a_decline_whose_detail_is_not_one_line_of_text_is_refused() {
        let detail = MorkDeclineDetail::of(format_args!("worldgen version: client 1, server 2"));
        let bytes = Message::Declined { reason: Decline::WorldgenVersion, detail }.encode();
        assert!(Message::decode(&bytes).is_some());
        let broken = |at: usize, byte: u8| {
            let mut bytes = bytes.clone();
            bytes[2 + at] = byte;
            Message::decode(&bytes)
        };
        assert_eq!(broken(0, b'\n'), None, "a line break");
        assert_eq!(broken(0, 0xc3), None, "a byte past ASCII");
        assert_eq!(broken(MORK_DECLINE_DETAIL_BYTES - 1, b'x'), None, "text with no end");
        assert_eq!(broken(MORK_DECLINE_DETAIL_BYTES - 2, b'x'), None, "text after padding");
        assert!(broken(0, b'~').is_some(), "printable text");
    }

    /// Formatting writes printable ASCII alone, and cuts what does not fit before the NUL.
    #[test]
    fn a_detail_is_made_of_any_formatting_within_its_field() {
        let detail = MorkDeclineDetail::of(format_args!("pack {}: line\nbreak", "skelly.körper"));
        assert_eq!(detail.text(), "pack skelly.k?rper: line?break");
        assert!(detail.is_well_formed());
        let long = MorkDeclineDetail::of(format_args!("{}", "x".repeat(MORK_DECLINE_DETAIL_BYTES * 2)));
        assert_eq!(long.text().len(), MORK_DECLINE_DETAIL_BYTES - 1);
        assert!(long.is_well_formed());
        assert_eq!(MorkDeclineDetail::NONE.text(), "");
        assert!(MorkDeclineDetail::NONE.is_well_formed());
    }

    #[test]
    fn an_announce_with_an_announcement_no_build_makes_is_refused() {
        let broken = |change: fn(&mut MorkAnnouncement)| {
            let mut announcement = announcement();
            change(&mut announcement);
            Message::decode(&announce(&announcement).encode())
        };
        assert!(broken(|_| {}).is_some());
        assert_eq!(broken(|a| a.build_id[0] = 0xff), None, "text that is not printable");
        assert_eq!(broken(|a| a.build_id[MORK_BUILD_ID_BYTES - 1] = b'a'), None, "text with no end");
    }

    /// The bounds of `is_well_formed` (core/src/announcement.rs), named here by value: they judge
    /// which announcements decode from outside the protocol's source, so a change to them fails here,
    /// and the fix, in this file, moves `PROTOCOL_DIGEST`.
    #[test]
    fn an_announcement_decodes_within_bounds_named_by_value() {
        fn decodes(change: impl FnOnce(&mut MorkAnnouncement)) -> bool {
            let mut announcement = announcement();
            change(&mut announcement);
            Message::decode(&announce(&announcement).encode()).is_some()
        }
        // Text is printable ASCII, '!' to '~': not a space, nor DEL.
        for (byte, printable) in [(b' ', false), (b'!', true), (b'~', true), (0x7f, false)] {
            assert_eq!(decodes(|a| a.build_id[0] = byte), printable, "a build id's byte {byte:#04x}");
        }
        assert!(decodes(|a| a.build_id.fill(0)), "an empty build id");
        assert!(!decodes(|a| a.build_id[5] = 0), "a build id after padding");
        assert!(decodes(|a| a.content = MorkContentIdentity::default()), "any identity");
        assert!(decodes(|a| a.worldgen_version = u32::MAX), "any worldgen version");
        let highest = MAX_SERVER_ACTORS;
        assert!(
            decodes(|a| a.actors = 0) && decodes(|a| a.actors = highest),
            "no slots, and the most a server declares"
        );
        assert!(!decodes(|a| a.actors = highest + 1), "more slots than a server may declare");
        // The view distance: each way within the world's height, 1024 m, and its chunks, with the ring kept
        // around them on the ground, within the 65,536 one client may follow.
        let seeing = |horizontal_m, vertical_m| {
            decodes(|a| (a.view_horizontal_m, a.view_vertical_m) = (horizontal_m, vertical_m))
        };
        assert!(seeing(0, 0) && seeing(0, 1024), "none, and the world's height");
        assert!(!seeing(1025, 0) && !seeing(0, 1025), "past the world's height");
        assert!(seeing(192, 96), "51 by 51 by 25 chunks");
        assert!(!seeing(193, 96), "53 by 53 by 25 chunks");
    }

    /// What a peer of any protocol must still read, so that it can be told no or say which protocol
    /// it meets, folded into one value pinned on one line with `ALPN`, as
    /// `worldgen_is_pinned_across_builds` pins `WORLDGEN_VERSION`. A change to that layout, wherever
    /// it is made, fails here until the ALPN moves with the value. Two branches that move the ALPN
    /// to the same name for different layouts both edit that line, so they meet in a git conflict
    /// rather than a clean merge (L-QX5IJODVWULNBLJC); the merged layout is one neither branch had,
    /// so it takes a name past both.
    #[test]
    fn the_layout_a_peer_of_another_protocol_must_read_is_pinned_by_the_alpn() {
        // A digest whose every byte differs, so that the order of its bytes is pinned too; the
        // build's own digest moves with every edit of this file, which is not what this pins.
        let protocol_digest = 0x0807_0605_0403_0201;
        let hello = Message::Hello { protocol_digest }.encode();
        // The one decline a peer of another protocol is sent, before any announcement, with a detail
        // whose every place differs.
        let declined = Message::Declined { reason: Decline::ProtocolDigest, detail: full_detail() }.encode();
        // The start of an announcement: its tag, its build id and its protocol digest.
        let start = 1 + MORK_BUILD_ID_BYTES + 8;
        let announced = announce(&MorkAnnouncement { protocol_digest, ..announcement() }).encode();
        // Each part's length before its bytes, so that no part can shift into the next alike.
        let parts = [&hello[..], &declined[..], &announced[..start]];
        let bytes = parts.into_iter().flat_map(|part| {
            let len = u64::try_from(part.len()).expect("a message's length").to_le_bytes();
            len.into_iter().chain(part.iter().copied())
        });
        let pinned = bytes.fold(OFFSET_BASIS, fnv1a_step);
        assert_eq!(
            (ALPN, pinned),
            (&b"mork/handshake3"[..], 6_930_815_799_930_760_999),
            "the handshake changed: move the ALPN with the pin"
        );
    }

    /// Every byte of every sample, folded into one pinned value. The samples hold every tag, at its
    /// fullest and at its emptiest, and the payloads they carry as opaque bytes are pinned as their
    /// encoders write them: a chunk in each of its forms and a column's heights. So a change to how
    /// any message is laid out fails this test, wherever the change was made: a type's width, a
    /// bound, a chunk's volume, an encoder. Re-pinning the value
    /// edits this file, which moves `PROTOCOL_DIGEST`, so the change cannot reach a peer unseen.
    #[test]
    fn every_message_is_pinned_so_that_a_change_to_the_wire_moves_its_digest() {
        let tags: Vec<_> = samples().iter().map(Message::tag).collect();
        let every_tag = (0..=u8::MAX).filter_map(Tag::from_byte);
        for tag in every_tag {
            assert!(tags.contains(&tag), "no sample of {tag:?}");
        }
        // The announcements carry the digest itself, which is not what this pins.
        let unannounced = samples().into_iter().map(|message| match message {
            Message::Announce { announcement } => {
                Message::Announce { announcement: MorkAnnouncement { protocol_digest: 0, ..announcement } }
            }
            other => other,
        });
        let mut bytes: Vec<u8> = unannounced.flat_map(|message| message.encode()).collect();
        // A chunk of runs, and one whose blocks all differ from their neighbours, which goes raw.
        let mut blocks = air();
        // 2047 is the largest id a word holds.
        blocks[..3].fill(Voxel::bare(2047).expect("it fits"));
        codec::encode(&blocks, &mut bytes);
        for (index, block) in blocks.iter_mut().enumerate() {
            *block = Voxel::bare(u16::try_from(index % 2).expect("0 or 1")).expect("it fits");
        }
        codec::encode(&blocks, &mut bytes);
        let mut heights = [SEEDED; AREA];
        heights[0] = NO_TOP;
        heights[AREA - 1] = MAX_Y - 1;
        encode_heights(&heights, &mut bytes);
        let pinned = bytes.into_iter().fold(OFFSET_BASIS, fnv1a_step);
        assert_eq!(pinned, 4_976_624_367_905_935_102, "the wire changed: re-pin, which moves PROTOCOL_DIGEST");
    }

    #[test]
    fn a_struck_outcomes_tick_is_the_latest_that_can_have_been() {
        let (wrap, ahead, last) = (STRUCK_TICKS, STRUCK_TICKS_AHEAD, u64::MAX);
        for (tick, newest) in [
            (0, 0),
            (7, 7),
            (7, 9),
            (9, 7),
            // About a wrap of the bits said.
            (wrap - 1, wrap + 2),
            (wrap + 2, wrap - 1),
            (5 * wrap, 5 * wrap),
            // As far ahead as it may be, and as far back as can be told.
            (ahead, 0),
            (wrap + ahead, wrap),
            (3 * wrap + ahead + 1, 4 * wrap),
            // At the last tick there can be.
            (last - 1, last),
            (last, last),
            (last, last - 1),
            (last - ahead - 1, last - 1),
        ] {
            assert_eq!(struck_tick_said(struck_tick(tick), newest), Some(tick), "{tick} heard at {newest}");
        }
        assert_eq!(
            struck_tick_said(struck_tick(2 * wrap + ahead + 1), 2 * wrap),
            Some(wrap + ahead + 1),
            "too far ahead"
        );
        for (tick, newest) in [(ahead + 1, 0), (wrap - 1, 0), (wrap - 1, wrap - 2 - ahead)] {
            assert_eq!(
                struck_tick_said(struck_tick(tick), newest),
                None,
                "{tick} at {newest}: none is before the first"
            );
        }
    }

    /// A message defined otherwise in the protocol's source is another digest, while how a
    /// checkout ends its lines is not.
    #[test]
    fn a_changed_message_definition_changes_the_protocol_digest() {
        let mut texts = PROTOCOL_SOURCES;
        let protocol = std::str::from_utf8(texts[0]).expect("the source is text");
        // The hello's decoder, which comes before this test's own quotation of it.
        let hello = "protocol_digest: reader.u64()?";
        let these_tests = protocol.find("mod tests").expect("this module");
        assert!(protocol.find(hello).is_some_and(|at| at < these_tests), "the hello's decoder");
        let changed = protocol.replacen(hello, "protocol_digest: u64::from(reader.u32()?)", 1);
        texts[0] = changed.as_bytes();
        assert_ne!(source_digest(&texts), PROTOCOL_DIGEST);

        let crlf = protocol.replace('\n', "\r\n");
        texts[0] = crlf.as_bytes();
        assert_eq!(source_digest(&texts), PROTOCOL_DIGEST);
    }

    /// A shared file's schema, or how it is identified, read otherwise by two builds is content one
    /// of them misreads; so the protocol sources are the layout's own files, the one load, the
    /// identity, and every file that declares a shared file's schema or how it is identified (`impl
    /// Identified`, `impl Structural`), and no other.
    #[test]
    fn the_protocol_sources_are_the_layout_the_one_load_and_every_shared_files_schema() {
        use mork_test_support::sources::{agree, rust_files};
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let layout = [
            "protocol.rs",
            "protocol/chunk_versions.rs",
            "protocol/cracks.rs",
            "protocol/edits.rs",
            "told.rs",
            "world/codec.rs",
            "world/hash.rs",
            "world/sky.rs",
            "world/voxel.rs",
            "content/shared.rs",
            "identity.rs",
        ];
        assert_eq!(agree(&PROTOCOL_SOURCES, &rust_files(&src), &layout, &["Identified", "Structural"]), Ok(()));
    }
}
