//! What the sim thread and one client's network task share: fixed queues and fixed answer slots,
//! each with one writer at a time (D-NQZOY45L24TQMRQ7). Nothing here allocates after `new`, and
//! neither side ever waits for the other: a full queue is a policy, never a block.

use std::pin::pin;
use std::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed, Release};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64};
use std::sync::{Mutex, MutexGuard};

use crate::stats::Carried;

use mork_core::content::ServerCapacityContent;
use mork_core::net::server::{Input, Ticker, Traffic};
use mork_core::net::trust::Fingerprint;
use mork_core::protocol::{
    ActorWire, ActorsHeader, BuildOutcome, ChunkDigest, ColumnDigest, DamageWord, Departure, EditsEncoder,
    MAX_DATAGRAM_BYTES, Message, Part, Refusal, encode_actors, encode_actors_part, encode_builds,
    encode_column_digests, encode_cracks, encode_digests,
};
use mork_core::ring::Spsc;
use mork_core::world::chunk::{Blocks, air};
use mork_core::world::codec::MAX_ENCODED_BYTES;
use mork_core::world::sky::MAX_COLUMN_PAYLOAD_BYTES;
use mork_core::world::store::ChunkState;
use mork_core::world::{ChunkPos, ColumnPos};
use tokio::sync::Notify;

/// What a client asks of the world, as a fixed record: the network task decodes the control stream
/// into these and the sim applies them at a tick boundary, in the order the client made them,
/// which is the order of its ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Want {
    Chunk {
        pos: ChunkPos,
        full: bool,
    },
    Column(ColumnPos),
    /// The client has let the chunk go.
    NoChunk(ChunkPos),
    /// The client has let the column's heights go.
    NoColumn(ColumnPos),
}

/// What a message is written into: a slice that shortens as it is written.
type Cursor<'a> = &'a mut [u8];

/// One datagram, encoded by the sim into a fixed buffer for the network task to send.
#[derive(Clone, Copy)]
pub(crate) struct Datagram {
    len: usize,
    bytes: [u8; MAX_DATAGRAM_BYTES],
}

impl Datagram {
    fn encoded(write: impl FnOnce(&mut Cursor)) -> Self {
        let mut datagram = Self { len: 0, bytes: [0; MAX_DATAGRAM_BYTES] };
        let mut out: &mut [u8] = &mut datagram.bytes;
        write(&mut out);
        let left = out.len();
        datagram.len = MAX_DATAGRAM_BYTES - left;
        datagram
    }

    pub(crate) fn of(message: &Message) -> Self {
        Self::encoded(|out| message.encode_into(out))
    }

    /// A `Digests` message of at most `MAX_DIGESTS` digests.
    pub(crate) fn of_digests(digests: &[ChunkDigest]) -> Self {
        Self::encoded(|out| encode_digests(out, digests))
    }

    /// A `ColumnDigests` message of at most `MAX_DIGESTS` digests.
    pub(crate) fn of_column_digests(digests: &[ColumnDigest]) -> Self {
        Self::encoded(|out| encode_column_digests(out, digests))
    }

    /// The `Edits` laid in `encoder`, which starts over.
    pub(crate) fn of_edits(encoder: &mut EditsEncoder) -> Self {
        Self::encoded(|out| encoder.finish(out))
    }

    /// An `Actors` message, a tick's part 0, of at most `MAX_ACTORS` actors and the departures that fit beside them.
    pub(crate) fn of_actors(header: &ActorsHeader, actors: &[ActorWire], departures: &[Departure]) -> Self {
        Self::encoded(|out| encode_actors(out, header, actors, departures))
    }

    /// An `ActorsPart` message, a later part of the tick `tick`, with the actors and departures that fit its datagram.
    pub(crate) fn of_actors_part(tick: u64, part: Part, actors: &[ActorWire], departures: &[Departure]) -> Self {
        Self::encoded(|out| encode_actors_part(out, tick, part, actors, departures))
    }

    /// A `Cracks` message of `cracks` as of `tick`, their chunks told from `origin`.
    pub(crate) fn of_cracks(tick: u64, origin: ChunkPos, cracks: &[DamageWord]) -> Self {
        Self::encoded(|out| encode_cracks(out, tick, origin, cracks))
    }

    /// A `Builds` message of at most `MAX_BUILD_OUTCOMES` build outcomes.
    pub(crate) fn of_builds(outcomes: &[BuildOutcome]) -> Self {
        Self::encoded(|out| encode_builds(out, outcomes))
    }

    pub(crate) fn as_slice(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// Where an answer slot is in its life; the slot's owner changes with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Phase {
    /// The sim's, to fill.
    Free,
    /// A generation thread's, to build.
    Queued,
    /// The network task's, to put on the wire.
    Deliver,
    /// Delivered, and the sim's again to learn from before it fills the slot anew.
    Done,
}

impl Phase {
    fn from_byte(byte: u8) -> Self {
        match byte {
            0 => Self::Free,
            1 => Self::Queued,
            2 => Self::Deliver,
            _ => Self::Done,
        }
    }
}

/// The phase of a slot that threads pass between them: whoever holds the phase owns the slot.
pub(crate) struct Handoff(AtomicU8);

impl Handoff {
    pub(crate) fn new() -> Self {
        Self(AtomicU8::new(Phase::Free as u8))
    }

    pub(crate) fn phase(&self) -> Phase {
        Phase::from_byte(self.0.load(Acquire))
    }

    /// Hands the slot on; what its previous owner wrote is the next one's to read.
    pub(crate) fn pass_to(&self, phase: Phase) {
        self.0.store(phase as u8, Release);
    }
}

/// What an answer is to say, and so what to do to make it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AnswerKind {
    /// An unedited chunk: generate it and hash it, and encode it when asked for whole. On new ground, from
    /// the square held in `slot` of the table's when the want was taken.
    Generate { full: bool, slot: Option<u16> },
    /// An edited chunk, copied from the store at this state, to encode.
    Edited,
    /// The want was refused; nothing to build, and it is delivered at once.
    Refused(Refusal),
    /// A column's heights, already encoded by the sim, which holds them: delivered at once.
    Column,
    /// The want of a column was refused.
    ColumnRefused(Refusal),
}

/// The contents of an answer slot: what the answer says, and the bytes it carries. Most answers
/// carry no blocks, so those that do borrow one of the lane's chunk buffers.
pub(crate) struct Answer {
    /// What the answer is of; for a column's, the chunk at the column's key.
    pub(crate) pos: ChunkPos,
    pub(crate) kind: AnswerKind,
    pub(crate) state: ChunkState,
    /// A column's heights, encoded by the sim.
    pub(crate) heights: Vec<u8>,
    /// The chunk buffer the answer is built in, for a kind that carries blocks.
    pub(crate) chunk: Option<u32>,
}

/// A chunk's blocks and their encoding, lent to one answer at a time: whoever holds the answer
/// holds the buffer.
pub(crate) struct ChunkBuffer {
    pub(crate) blocks: Box<Blocks>,
    pub(crate) encoded: Vec<u8>,
}

impl ChunkBuffer {
    fn new() -> Self {
        Self { blocks: air(), encoded: Vec::with_capacity(MAX_ENCODED_BYTES) }
    }

    const fn bytes() -> usize {
        size_of::<Mutex<Self>>() + size_of::<Blocks>() + MAX_ENCODED_BYTES
    }
}

/// One chunk answer in flight. The phase says whose it is, so the lock around its contents is
/// never contended: it is taken only by the owner of the moment.
pub(crate) struct AnswerSlot {
    handoff: Handoff,
    /// When the sim dispatched it, so that of the answers ready to send the earliest asked goes
    /// first; one still being built is overtaken.
    order: AtomicU64,
    /// The client let go of what the answer is of while it was on its way: whoever holds the slot
    /// next passes it on without doing its part, so the paced stream carries only what is wanted.
    /// Set by the sim, which reads it again only once the slot is its own.
    dropped: AtomicBool,
    data: Mutex<Answer>,
}

impl AnswerSlot {
    fn new() -> Self {
        Self {
            handoff: Handoff::new(),
            order: AtomicU64::new(0),
            dropped: AtomicBool::new(false),
            data: Mutex::new(Answer {
                pos: ChunkPos::new(0, 0, 0),
                kind: AnswerKind::Edited,
                state: ChunkState { version: 0, hash: 0 },
                heights: Vec::with_capacity(MAX_COLUMN_PAYLOAD_BYTES),
                chunk: None,
            }),
        }
    }

    const fn bytes() -> usize {
        size_of::<Self>() + MAX_COLUMN_PAYLOAD_BYTES
    }

    pub(crate) fn phase(&self) -> Phase {
        self.handoff.phase()
    }

    pub(crate) fn pass_to(&self, phase: Phase) {
        self.handoff.pass_to(phase);
    }

    pub(crate) fn order(&self) -> u64 {
        self.order.load(Acquire)
    }

    pub(crate) fn set_order(&self, order: u64) {
        self.order.store(order, Release);
    }

    /// Sim side: the answer is no longer wanted, or, for a slot it fills anew, is wanted again.
    pub(crate) fn set_dropped(&self, dropped: bool) {
        self.dropped.store(dropped, Release);
    }

    pub(crate) fn is_dropped(&self) -> bool {
        self.dropped.load(Acquire)
    }

    pub(crate) fn answer(&self) -> MutexGuard<'_, Answer> {
        self.data.lock().expect("a panic aborts the process, so no lock is ever poisoned")
    }
}

/// A client slot's side of the world that both threads see.
pub(crate) struct Lane {
    /// Network task to sim: the chunks the client asks for.
    pub(crate) wants: Spsc<Want>,
    /// Network task to sim: the client's inputs, what its player wants for each tick. These come
    /// on a stream of their own into a ring of their own, so that chunk asks waiting for an answer
    /// slot never hold an input back.
    pub(crate) inputs: Spsc<Input>,
    /// Sim to network task. Datagrams only: what a lost one costs digests repair.
    pub(crate) outbox: Spsc<Datagram>,
    pub(crate) answers: Box<[AnswerSlot]>,
    /// The buffers the answers that carry blocks are built in, which the sim lends.
    pub(crate) chunks: Box<[Mutex<ChunkBuffer>]>,
    /// There is something for the network task: datagrams or a deliverable answer.
    pub(crate) wake: Notify,
    /// The sim has taken from a ring, so a network task holding one of its asks back may try
    /// again. One each, as each has a waiter of its own and a notification wakes only one.
    pub(crate) want_room: Notify,
    pub(crate) input_room: Notify,
    /// The client is gone: set by its network task once it has let go of the lane, and read by
    /// the sim first, ahead of the ring, which may be full of asks no one will ever answer.
    left: AtomicBool,
    /// The seat's player has joined again: set by the sim, which wakes the network side to end
    /// the session, so that the character is free for the join that waits for it.
    superseded: AtomicBool,
    superseding: Notify,
    /// The seat's client's connection while it has the seat, for the stats to read what it has carried.
    ticker: Mutex<Option<Ticker>>,
    /// The player whose session has the seat, for as long as its task holds the lane: a client
    /// whose link died is still the holder until the sim supersedes its session.
    holder: Mutex<Option<Fingerprint>>,
    /// The payload bytes of the datagrams queued to this seat's clients, by what they carry.
    pub(crate) datagram_bytes: [AtomicU64; Carried::ALL.len()],
}

impl Lane {
    pub(crate) fn new(capacity: &ServerCapacityContent) -> Self {
        Self {
            wants: Spsc::new(capacity.input_ring as usize),
            inputs: Spsc::new(capacity.input_ring as usize),
            outbox: Spsc::new(capacity.outbox as usize),
            answers: (0..capacity.answers_in_flight).map(|_| AnswerSlot::new()).collect(),
            chunks: (0..capacity.chunk_answers_in_flight).map(|_| Mutex::new(ChunkBuffer::new())).collect(),
            wake: Notify::new(),
            want_room: Notify::new(),
            input_room: Notify::new(),
            left: AtomicBool::new(false),
            superseded: AtomicBool::new(false),
            superseding: Notify::new(),
            ticker: Mutex::new(None),
            holder: Mutex::new(None),
            datagram_bytes: Default::default(),
        }
    }

    /// The seat's player and `datagram_bytes`, while the seat has a connection.
    pub(crate) fn carried(&self) -> Option<(Fingerprint, [u64; Carried::ALL.len()])> {
        let (holder, _) = self.traffic()?;
        Some((holder, std::array::from_fn(|at| self.datagram_bytes[at].load(Relaxed))))
    }

    /// The bytes one lane allocates, itself and its queues and slots.
    pub(crate) fn bytes(capacity: &ServerCapacityContent) -> usize {
        size_of::<Self>()
            + Spsc::<Want>::bytes(capacity.input_ring as usize)
            + Spsc::<Input>::bytes(capacity.input_ring as usize)
            + Spsc::<Datagram>::bytes(capacity.outbox as usize)
            + capacity.answers_in_flight as usize * AnswerSlot::bytes()
            + capacity.chunk_answers_in_flight as usize * ChunkBuffer::bytes()
    }

    /// The chunk buffer `at`, for whoever holds the answer it is lent to.
    pub(crate) fn chunk(&self, at: u32) -> MutexGuard<'_, ChunkBuffer> {
        self.chunks[at as usize].lock().expect("a panic aborts the process, so no lock is ever poisoned")
    }

    fn ticker(&self) -> MutexGuard<'_, Option<Ticker>> {
        self.ticker.lock().expect("a panic aborts the process, so no lock is ever poisoned")
    }

    fn holder(&self) -> MutexGuard<'_, Option<Fingerprint>> {
        self.holder.lock().expect("a panic aborts the process, so no lock is ever poisoned")
    }

    /// Network side: makes the connection of the seat's client known to the stats, and the client
    /// the seat's holder.
    pub(crate) fn attach(&self, ticker: Ticker, player: Fingerprint) {
        // The holder first: a connection the stats can read has its holder (`traffic`).
        *self.holder() = Some(player);
        *self.ticker() = Some(ticker);
    }

    /// Network side: the client is gone and its connection let go of, the last thing its task
    /// does with the lane. Dropping the connection's handle stays on the network runtime.
    pub(crate) fn leave(&self) {
        *self.ticker() = None;
        *self.holder() = None;
        self.left.store(true, Release);
    }

    /// Network side: whether a session that has not left holds the seat for a player other than
    /// `player`. A seat that is vacant, left, or not yet attached is not held, and neither is one
    /// held by `player`: its session is the one a join of `player` takes over.
    pub(crate) fn held_by_another(&self, player: Fingerprint) -> bool {
        self.holder().is_some_and(|holder| holder != player)
    }

    /// Sim side: whether the client's task has let go of the lane.
    pub(crate) fn has_left(&self) -> bool {
        self.left.load(Acquire)
    }

    /// Sim side: the seat is free again.
    pub(crate) fn forget_leaving(&self) {
        self.superseded.store(false, Release);
        self.left.store(false, Release);
    }

    /// Sim side: asks the seat's session to end, for a later one of the same player.
    pub(crate) fn supersede(&self) {
        if !self.superseded.swap(true, AcqRel) {
            // Only a waiter is woken: a permit stored for nobody would end the seat's next session.
            self.superseding.notify_waiters();
        }
    }

    fn is_superseded(&self) -> bool {
        self.superseded.load(Acquire)
    }

    /// Network side: waits until the session is to end for a later one of the same player.
    pub(crate) async fn superseded(&self) {
        loop {
            let woken = self.superseding.notified();
            let mut woken = pin!(woken);
            // Waiting before the flag is read, so that a supersede between the two is not missed.
            woken.as_mut().enable();
            if self.is_superseded() {
                return;
            }
            woken.await;
        }
    }

    /// The seat's client and what its connection has carried, while it has the seat.
    pub(crate) fn traffic(&self) -> Option<(Fingerprint, Traffic)> {
        // Held while the holder is read, so that a client leaving cannot clear it in between.
        let ticker = self.ticker();
        let traffic = ticker.as_ref()?.traffic();
        let holder = self.holder().expect("attached with its holder, and let go of the ticker first");
        Some((holder, traffic))
    }

    /// An answer slot the sim may fill.
    pub(crate) fn free_answer(&self) -> Option<usize> {
        self.answers.iter().position(|slot| slot.phase() == Phase::Free)
    }

    /// The deliverable answer that was asked for first.
    pub(crate) fn next_deliverable(&self) -> Option<usize> {
        let deliverable = self.answers.iter().enumerate().filter(|(_, slot)| slot.phase() == Phase::Deliver);
        deliverable.min_by_key(|(_, slot)| slot.order()).map(|(at, _)| at)
    }
}

/// Whether every seat is held by a session of a player other than `player`: the server is full
/// for `player`, and none of those sessions is `player`'s, which a join of `player` would take
/// over. The seat check stays
/// the authority, so a seat that is not held, or only about to be, never counts: the answer errs
/// toward letting a join go on.
pub(crate) fn every_seat_held_by_another(lanes: &[Lane], player: Fingerprint) -> bool {
    lanes.iter().all(|lane| lane.held_by_another(player))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::test_options;

    /// A session's `attach` makes its player the holder, which takes a connection the tests have
    /// none of, so the holder is set as `attach` does; the handshake scenario's stranger, declined
    /// at its hello, proves `attach` itself.
    #[test]
    fn a_seat_is_held_by_another_player_only_from_attach_until_leave() {
        let lane = Lane::new(&test_options(|_| {}).content.capacity);
        let (holder, other) = (Fingerprint([1; 32]), Fingerprint([2; 32]));
        assert!(!lane.held_by_another(other), "a vacant seat is held by no one");

        *lane.holder() = Some(holder);
        assert!(lane.held_by_another(other));
        assert!(!lane.held_by_another(holder), "the holder's own join takes the seat over");

        lane.leave();
        assert!(!lane.held_by_another(other), "a seat whose session has left is not held");
        assert!(!lane.held_by_another(holder));
    }

    #[test]
    fn every_seat_held_by_another_is_full_and_one_held_by_the_joiner_or_left_or_vacant_is_not() {
        let capacity = test_options(|content| content.capacity.players = 3).content.capacity;
        let lanes: Vec<Lane> = (0..3).map(|_| Lane::new(&capacity)).collect();
        let [one, two, joiner] = [1, 2, 3].map(|byte| Fingerprint([byte; 32]));
        let hold = |at: usize, player: Fingerprint| *lanes[at].holder() = Some(player);

        assert!(!every_seat_held_by_another(&lanes, joiner), "every seat vacant");
        hold(0, one);
        hold(1, two);
        assert!(!every_seat_held_by_another(&lanes, joiner), "a seat still vacant");
        hold(2, one);
        assert!(every_seat_held_by_another(&lanes, joiner), "every seat held by another");
        hold(2, joiner);
        assert!(!every_seat_held_by_another(&lanes, joiner), "one seat is the joiner's, to take over");
        hold(2, one);
        lanes[2].leave();
        assert!(!every_seat_held_by_another(&lanes, joiner), "one seat has left, though not yet vacant");
    }
}
