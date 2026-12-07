//! What the sim thread and one client's network task share: fixed queues and fixed answer slots,
//! each with one writer at a time (D-NQZOY45L24TQMRQ7). Nothing here allocates after `new`, and
//! neither side ever waits for the other: a full queue is a policy, never a block.

use std::pin::pin;
use std::sync::atomic::Ordering::{AcqRel, Acquire, Release};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64};
use std::sync::{Mutex, MutexGuard};

use mork_core::build::Build;
use mork_core::content::ServerCapacityContent;
use mork_core::movement::MoveInput;
use mork_core::net::server::{Ticker, Traffic};
use mork_core::protocol::{
    ActorWire, ActorsHeader, ChunkDigest, ColumnDigest, MAX_DATAGRAM_BYTES, Message, Refusal, encode_actors,
    encode_column_digests, encode_digests,
};
use mork_core::ring::Spsc;
use mork_core::world::chunk::{Blocks, air};
use mork_core::world::codec::MAX_ENCODED_BYTES;
use mork_core::world::sky::MAX_HEIGHTS_BYTES;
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

/// What a client's player wants for a tick, as the client stamped it. These come on a stream of
/// their own into a ring of their own, so that chunk asks waiting for an answer slot never hold a
/// step back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Move {
    /// Counts the client's inputs from 1; the sim applies them in this order.
    pub(crate) seq: u32,
    /// The tick the input was made for.
    pub(crate) tick: u64,
    pub(crate) input: MoveInput,
    /// The block the player breaks or places as that tick begins.
    pub(crate) build: Option<Build>,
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

    /// An `Actors` message of at most `MAX_ACTORS` actors.
    pub(crate) fn of_actors(header: &ActorsHeader, actors: &[ActorWire]) -> Self {
        Self::encoded(|out| encode_actors(out, header, actors))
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
    /// An unedited chunk: generate it and hash it, and encode it when asked for whole.
    Generate { full: bool },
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
                heights: Vec::with_capacity(MAX_HEIGHTS_BYTES),
                chunk: None,
            }),
        }
    }

    const fn bytes() -> usize {
        size_of::<Self>() + MAX_HEIGHTS_BYTES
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
    /// Network task to sim: what the client's player wants.
    pub(crate) moves: Spsc<Move>,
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
    pub(crate) move_room: Notify,
    /// The client is gone: set by its network task once it has let go of the lane, and read by
    /// the sim first, ahead of the ring, which may be full of asks no one will ever answer.
    left: AtomicBool,
    /// The seat's player has joined again: set by the sim, which wakes the network side to end
    /// the session, so that the character is free for the join that waits for it.
    superseded: AtomicBool,
    superseding: Notify,
    /// The seat's client's connection while it holds the seat, for the stats to read what it has carried.
    ticker: Mutex<Option<Ticker>>,
}

impl Lane {
    pub(crate) fn new(capacity: &ServerCapacityContent) -> Self {
        Self {
            wants: Spsc::new(capacity.input_ring as usize),
            moves: Spsc::new(capacity.input_ring as usize),
            outbox: Spsc::new(capacity.outbox as usize),
            answers: (0..capacity.answers_in_flight).map(|_| AnswerSlot::new()).collect(),
            chunks: (0..capacity.chunk_answers_in_flight).map(|_| Mutex::new(ChunkBuffer::new())).collect(),
            wake: Notify::new(),
            want_room: Notify::new(),
            move_room: Notify::new(),
            left: AtomicBool::new(false),
            superseded: AtomicBool::new(false),
            superseding: Notify::new(),
            ticker: Mutex::new(None),
        }
    }

    /// The bytes one lane allocates, itself and its queues and slots.
    pub(crate) fn bytes(capacity: &ServerCapacityContent) -> usize {
        size_of::<Self>()
            + Spsc::<Want>::bytes(capacity.input_ring as usize)
            + Spsc::<Move>::bytes(capacity.input_ring as usize)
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

    /// Network side: makes the connection of the seat's client known to the stats.
    pub(crate) fn attach(&self, ticker: Ticker) {
        *self.ticker() = Some(ticker);
    }

    /// Network side: the client is gone and its connection let go of, the last thing its task
    /// does with the lane. Dropping the connection's handle stays on the network runtime.
    pub(crate) fn leave(&self) {
        *self.ticker() = None;
        self.left.store(true, Release);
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

    /// What the seat's client's connection has carried, while it holds the seat.
    pub(crate) fn traffic(&self) -> Option<Traffic> {
        self.ticker().as_ref().map(Ticker::traffic)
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
