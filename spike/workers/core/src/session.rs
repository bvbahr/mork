//! A session's slots, living in the block the client lends. Layout, each region 64-byte aligned:
//! the `Session` header, one `SlotHeader` per slot, one completion ring per worker, then the
//! chunk payloads and the mesh payloads, each slot's payload a fixed capacity.
//!
//! Who touches what, which is the whole synchronisation story:
//! - A slot is owned by the API thread while Free, Ready, TooLarge or Cancelled, and by one worker
//!   from Queued until it publishes a terminal state with a release store.
//! - The payload is plain memory: the worker writes it before that store, the client reads it only
//!   after the pump that delivered the completion (the ring's release/acquire orders the two).
//! - Everything else a worker and the API thread both reach is an atomic, so the core never forms
//!   a mutable borrow over memory a worker can reach (D-WAITJHUJJGGWCIPM).
//! - The thread roles are types: `ApiSide` for the one API thread, `WorkerSide` for one worker.
//!
//! The completion rings are not ordinary single-producer rings: the producer never looks at the
//! consumer's `head` to see whether there is room (`head` is read only by a debug assertion).
//! Room is guaranteed by construction. A slot has at most one undelivered completion, because
//! it is requested again only after its completion was delivered and it was released, so a
//! ring of one entry per slot cannot fill. And the producer's overwrite of an old entry is
//! ordered after the consumer's read of it: the consumer reads an entry, then stores `head`,
//! then (program order, one API thread) releases and requests slots, and the request reaches
//! the worker through the queue's mutex. Every entry below the `head` of the request that
//! started the current job is therefore read before the job runs, and by the argument above at
//! most `slots - 1` entries lie above that `head` when the job finishes, so the entry the
//! job overwrites is one of the already read.

use std::mem::size_of;
use std::ptr::NonNull;
use std::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use crate::cache_line::CacheLine;
use crate::payload::{CHUNK_DENSE_BYTES, MorkKind};
use crate::state::{BLOCK_ALIGNMENT, MorkFootprint, align_up};

pub const MAX_SLOTS: u32 = 8192;
pub const CHUNK_CAPACITY: usize = CHUNK_DENSE_BYTES;
pub const MESH_CAPACITY: usize = 64 * 1024;

/// What the client asks of a session: how many slots of each kind, and the synthetic compute
/// each 512-byte block of output costs, standing in for real worldgen and meshing.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MorkSessionSpec {
    pub chunk_slots: u32,
    pub mesh_slots: u32,
    pub work_rounds: u32,
    /// Nonzero: write a fixed block in place of generated words, and no digest. A baseline for
    /// measuring the pattern without the generator; the output's size is still the key's.
    pub constant_fill: u32,
}

impl MorkSessionSpec {
    fn total_slots(&self) -> u32 {
        self.chunk_slots + self.mesh_slots
    }

    pub fn is_acceptable(&self) -> bool {
        self.chunk_slots.checked_add(self.mesh_slots).is_some_and(|total| (1..=MAX_SLOTS).contains(&total))
    }
}

#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MorkSlotState {
    /// The client's: nothing requested.
    Free = 0,
    /// Requested, waiting for a worker.
    Queued = 1,
    /// A worker is writing the payload; the client must not read it.
    Writing = 2,
    /// The payload holds `len` valid bytes.
    Ready = 3,
    /// The output needs more than the slot's capacity; `needed` says how much.
    TooLarge = 4,
    /// Cancelled before it finished; the payload is garbage.
    Cancelled = 5,
}

impl MorkSlotState {
    fn from_raw(raw: u32) -> Self {
        match raw {
            0 => Self::Free,
            1 => Self::Queued,
            2 => Self::Writing,
            3 => Self::Ready,
            4 => Self::TooLarge,
            5 => Self::Cancelled,
            _ => panic!("slot state {raw} is not a state"),
        }
    }
}

/// The API thread's own bookkeeping per slot, so a slot is never reused before its completion
/// has been delivered: that bounds each completion ring by the slot count.
#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Handoff {
    Free = 0,
    Requested = 1,
    Delivered = 2,
}

/// One cache line per slot, so neighbouring slots' state never share a line.
#[repr(C, align(64))]
pub struct SlotHeader {
    state: AtomicU32,
    cancel: AtomicU32,
    len: AtomicU32,
    needed: AtomicU32,
    handoff: AtomicU32,
    key: AtomicU64,
    digest: AtomicU64,
    requested_ns: AtomicU64,
    started_ns: AtomicU64,
    finished_ns: AtomicU64,
}

const _: () = assert!(size_of::<SlotHeader>() == 64);

/// Single producer (a worker), single consumer (the API thread); entries follow the header.
#[repr(C)]
struct RingHeader {
    head: CacheLine<AtomicU64>,
    tail: CacheLine<AtomicU64>,
}

#[repr(C, align(64))]
pub struct Session {
    /// Raised by disconnect: every slot in flight finishes as cancelled.
    cancel_all: CacheLine<AtomicU32>,
    base: *mut u8,
    spec: MorkSessionSpec,
    workers: u32,
    layout: Layout,
}

// SAFETY: `base` is shared by design; every access through it follows the rules in the module doc.
unsafe impl Sync for Session {}
unsafe impl Send for Session {}

const _: () = assert!(std::mem::align_of::<Session>() == BLOCK_ALIGNMENT);

#[derive(Clone, Copy)]
struct Layout {
    slots_offset: usize,
    rings_offset: usize,
    ring_stride: usize,
    chunk_payloads_offset: usize,
    mesh_payloads_offset: usize,
    total: usize,
}

fn layout(spec: &MorkSessionSpec, workers: u32) -> Layout {
    let slots = spec.total_slots() as usize;
    let slots_offset = align_up(size_of::<Session>(), BLOCK_ALIGNMENT);
    let rings_offset = align_up(slots_offset + slots * size_of::<SlotHeader>(), BLOCK_ALIGNMENT);
    let ring_stride = align_up(size_of::<RingHeader>() + slots * size_of::<u32>(), BLOCK_ALIGNMENT);
    let chunk_payloads_offset = align_up(rings_offset + workers as usize * ring_stride, BLOCK_ALIGNMENT);
    let mesh_payloads_offset = chunk_payloads_offset + spec.chunk_slots as usize * CHUNK_CAPACITY;
    let total = mesh_payloads_offset + spec.mesh_slots as usize * MESH_CAPACITY;
    Layout { slots_offset, rings_offset, ring_stride, chunk_payloads_offset, mesh_payloads_offset, total }
}

/// What the block must be like for `spec`; zeroed when the spec is refused.
pub fn footprint(spec: &MorkSessionSpec, workers: u32) -> MorkFootprint {
    if !spec.is_acceptable() {
        return MorkFootprint { bytes: 0, alignment: 0 };
    }
    MorkFootprint { bytes: layout(spec, workers).total, alignment: BLOCK_ALIGNMENT }
}

/// What a worker reports for a slot it is done with.
#[derive(Clone, Copy)]
pub enum Outcome {
    Ready { len: u32, digest: u64 },
    TooLarge { needed: u32 },
    Cancelled,
}

/// The slot as the client may see it. Only `state` and `key` are live; the rest is zero or null
/// until a pump has delivered the slot's completion.
#[repr(C)]
pub struct MorkSlotView {
    pub state: MorkSlotState,
    /// Valid bytes of `data`; zero unless Ready and delivered.
    pub len: u32,
    /// The size the output wants; set when TooLarge and delivered.
    pub needed: u32,
    pub key: u64,
    pub digest: u64,
    /// Borrowed from the session block: null unless Ready and delivered. Valid until the slot is
    /// released or the session is disconnected, whichever comes first: after a disconnect the
    /// client hands the whole block back.
    pub data: *const u8,
    /// Request to a worker taking it, and the worker's time on it, by the core's clock.
    pub queued_ns: u64,
    pub service_ns: u64,
}

impl Session {
    /// # Safety
    /// `block` must be valid for writes of `len` bytes and stay untouched by the caller until
    /// the core reports the session closed.
    pub unsafe fn init(block: *mut u8, len: usize, spec: &MorkSessionSpec, workers: u32) -> Option<NonNull<Session>> {
        if !spec.is_acceptable() {
            return None;
        }
        let layout = layout(spec, workers);
        if len < layout.total || !(block as usize).is_multiple_of(BLOCK_ALIGNMENT) {
            return None;
        }
        let session = NonNull::new(block)?.cast::<Session>();
        // SAFETY: the block is large enough and aligned, checked above. Zero is a valid state of
        // every slot header and ring (all atomics), so zeroing the headers and rings sets them up.
        unsafe {
            block.write_bytes(0, layout.chunk_payloads_offset);
            session.write(Session {
                cancel_all: CacheLine(AtomicU32::new(0)),
                base: block,
                spec: *spec,
                workers,
                layout,
            });
        }
        Some(session)
    }

    pub fn spec(&self) -> &MorkSessionSpec {
        &self.spec
    }

    pub fn slot_count(&self) -> u32 {
        self.spec.total_slots()
    }

    fn kind_of(&self, slot: u32) -> MorkKind {
        if slot < self.spec.chunk_slots { MorkKind::Chunk } else { MorkKind::Mesh }
    }

    pub fn capacity_of(&self, slot: u32) -> usize {
        match self.kind_of(slot) {
            MorkKind::Chunk => CHUNK_CAPACITY,
            MorkKind::Mesh => MESH_CAPACITY,
        }
    }

    fn header(&self, slot: u32) -> &SlotHeader {
        assert!(slot < self.slot_count(), "slot {slot} is outside the session");
        // SAFETY: init reserved a header per slot, aligned, inside the block.
        unsafe { &*self.base.add(self.layout.slots_offset).cast::<SlotHeader>().add(slot as usize) }
    }

    fn payload(&self, slot: u32) -> *mut u8 {
        let offset = match self.kind_of(slot) {
            MorkKind::Chunk => self.layout.chunk_payloads_offset + slot as usize * CHUNK_CAPACITY,
            MorkKind::Mesh => self.layout.mesh_payloads_offset + (slot - self.spec.chunk_slots) as usize * MESH_CAPACITY,
        };
        // SAFETY: init reserved this slot's capacity inside the block.
        unsafe { self.base.add(offset) }
    }

    fn ring(&self, worker: u32) -> (&RingHeader, *mut u32) {
        assert!(worker < self.workers, "worker {worker} has no ring");
        // SAFETY: init reserved a ring per worker: its header, then one u32 per slot.
        unsafe {
            let ring = self.base.add(self.layout.rings_offset + worker as usize * self.layout.ring_stride);
            (&*ring.cast::<RingHeader>(), ring.add(size_of::<RingHeader>()).cast::<u32>())
        }
    }

    /// The slot's payload whatever its state, and the first byte past the block, for the
    /// negative controls that prove the sanitizers see the core's accesses.
    #[cfg(feature = "debug-api")]
    pub fn debug_payload(&self, slot: u32) -> *const u8 {
        self.payload(slot).cast_const()
    }

    #[cfg(feature = "debug-api")]
    pub fn debug_past_the_end(&self) -> *mut u8 {
        // SAFETY: one past the block's end, only ever a pointer value, never dereferenced here.
        unsafe { self.base.add(self.layout.total) }
    }

    /// The worker side for worker `worker`, one of the session's workers.
    ///
    /// # Safety
    /// At most one `WorkerSide` per worker index may be alive at a time, and only on the thread
    /// of that worker: its completion ring has a single producer.
    pub unsafe fn worker_side(&self, worker: u32) -> WorkerSide<'_> {
        assert!(worker < self.workers, "worker {worker} has no ring");
        WorkerSide { session: self, worker }
    }
}

/// The API thread's side of a session: what only one thread may do. Holding it is the proof of
/// being that thread, so the functions that touch API-thread-only state need no further check.
pub struct ApiSide {
    // A raw pointer, so the handle can live in the core next to the block it points into; it
    // also keeps the handle on the API thread, being neither Send nor Sync.
    session: NonNull<Session>,
}

impl std::ops::Deref for ApiSide {
    type Target = Session;

    fn deref(&self) -> &Session {
        // SAFETY: `new` requires the session to outlive the handle.
        unsafe { self.session.as_ref() }
    }
}

impl ApiSide {
    /// # Safety
    /// The session must outlive the handle, and the handle must be the only one for it: it is
    /// the API thread's, and the completion rings have a single consumer.
    pub unsafe fn new(session: NonNull<Session>) -> Self {
        Self { session }
    }

    /// Claims a Free slot for a request; false when it is not the client's to request.
    pub fn request(&self, slot: u32, key: u64, now_ns: u64) -> bool {
        let header = self.header(slot);
        if header.handoff.load(Relaxed) != Handoff::Free as u32 {
            return false;
        }
        header.key.store(key, Relaxed);
        header.cancel.store(0, Relaxed);
        header.len.store(0, Relaxed);
        header.needed.store(0, Relaxed);
        header.started_ns.store(0, Relaxed);
        header.finished_ns.store(0, Relaxed);
        header.requested_ns.store(now_ns, Relaxed);
        header.handoff.store(Handoff::Requested as u32, Relaxed);
        // The queue's mutex orders the fields above for the worker; the release makes the state
        // what a reader of the view sees.
        header.state.store(MorkSlotState::Queued as u32, Release);
        true
    }

    /// Undoes `request` for a job the queue refused.
    pub fn unrequest(&self, slot: u32) {
        let header = self.header(slot);
        header.handoff.store(Handoff::Free as u32, Relaxed);
        header.state.store(MorkSlotState::Free as u32, Release);
    }

    /// Asks the worker to stop with a slot in flight; it may still finish first.
    pub fn cancel(&self, slot: u32) -> bool {
        let header = self.header(slot);
        if header.handoff.load(Relaxed) != Handoff::Requested as u32 {
            return false;
        }
        header.cancel.store(1, Release);
        true
    }

    /// Cancels every slot in flight, for a disconnect.
    pub fn cancel_all(&self) {
        self.cancel_all.0.store(1, Release);
    }

    /// Hands the slot back to the client for new requests, once its completion was delivered.
    pub fn release(&self, slot: u32) -> bool {
        let header = self.header(slot);
        if header.handoff.load(Relaxed) != Handoff::Delivered as u32 {
            return false;
        }
        header.handoff.store(Handoff::Free as u32, Relaxed);
        header.state.store(MorkSlotState::Free as u32, Release);
        true
    }

    /// Takes the next completion a worker published, marking the slot delivered.
    pub fn pop_completion(&mut self, worker: u32) -> Option<u32> {
        let (ring, entries) = self.ring(worker);
        let head = ring.head.0.load(Relaxed);
        if head == ring.tail.0.load(Acquire) {
            return None;
        }
        // SAFETY: the entry was published by the worker's release store of the tail.
        let slot = unsafe { *entries.add((head % u64::from(self.slot_count())) as usize) };
        ring.head.0.store(head + 1, Relaxed);
        self.header(slot).handoff.store(Handoff::Delivered as u32, Relaxed);
        Some(slot)
    }

    pub fn worker_count(&self) -> u32 {
        self.workers
    }

    pub fn state(&self, slot: u32) -> MorkSlotState {
        MorkSlotState::from_raw(self.header(slot).state.load(Acquire))
    }

    /// The slot as the client may see it. The state is live, so a client can watch a slot work;
    /// everything a worker produced (the bytes, their length and digest, the size a too-large
    /// output wants, the timings) is shown only after the pump that delivered the completion:
    /// that pump is the one publication point (the ring's release/acquire orders the worker's
    /// writes before it).
    pub fn view(&self, slot: u32) -> MorkSlotView {
        let header = self.header(slot);
        let state = self.state(slot);
        let mut view = MorkSlotView {
            state,
            len: 0,
            needed: 0,
            key: header.key.load(Relaxed),
            digest: 0,
            data: std::ptr::null(),
            queued_ns: 0,
            service_ns: 0,
        };
        if header.handoff.load(Relaxed) != Handoff::Delivered as u32 {
            return view;
        }
        let started = header.started_ns.load(Relaxed);
        view.queued_ns = started.saturating_sub(header.requested_ns.load(Relaxed));
        view.needed = header.needed.load(Relaxed);
        view.service_ns = header.finished_ns.load(Relaxed).saturating_sub(started);
        if state == MorkSlotState::Ready {
            view.len = header.len.load(Relaxed);
            view.digest = header.digest.load(Relaxed);
            view.data = self.payload(slot).cast_const();
        }
        view
    }

}

/// One worker's side of a session: reads the slot it was given, writes its output, and
/// completes it into the worker's own ring.
pub struct WorkerSide<'s> {
    session: &'s Session,
    worker: u32,
}

impl std::ops::Deref for WorkerSide<'_> {
    type Target = Session;

    fn deref(&self) -> &Session {
        self.session
    }
}

impl WorkerSide<'_> {
    pub fn key_of(&self, slot: u32) -> (MorkKind, u64) {
        (self.kind_of(slot), self.header(slot).key.load(Relaxed))
    }

    pub fn is_cancelled(&self, slot: u32) -> bool {
        self.cancel_all.0.load(Acquire) != 0 || self.header(slot).cancel.load(Acquire) != 0
    }

    pub fn mark_writing(&self, slot: u32, now_ns: u64) {
        let header = self.header(slot);
        header.started_ns.store(now_ns, Relaxed);
        header.state.store(MorkSlotState::Writing as u32, Release);
    }

    /// Appends `words` to the slot's payload at byte `offset`.
    ///
    /// # Safety
    /// The slot is Writing and owned by the calling worker, and `offset + 8 * words.len()` fits
    /// the slot's capacity.
    pub unsafe fn write_words(&self, slot: u32, offset: usize, words: &[u64]) {
        debug_assert!(offset + words.len() * 8 <= self.capacity_of(slot));
        // SAFETY: from the caller. Payloads are 64-byte aligned and offsets are word multiples.
        unsafe {
            std::ptr::copy_nonoverlapping(words.as_ptr(), self.payload(slot).add(offset).cast::<u64>(), words.len())
        };
    }

    /// Publishes the slot's final state and queues its completion. Nothing of the session may
    /// be touched afterwards: the client may get the block back once the job is accounted.
    pub fn finish(&mut self, slot: u32, outcome: Outcome, now_ns: u64) {
        let header = self.header(slot);
        header.finished_ns.store(now_ns, Relaxed);
        let state = match outcome {
            Outcome::Ready { len, digest } => {
                header.len.store(len, Relaxed);
                header.digest.store(digest, Relaxed);
                MorkSlotState::Ready
            }
            Outcome::TooLarge { needed } => {
                header.needed.store(needed, Relaxed);
                MorkSlotState::TooLarge
            }
            Outcome::Cancelled => MorkSlotState::Cancelled,
        };
        header.state.store(state as u32, Release);
        let (ring, entries) = self.ring(self.worker);
        let tail = ring.tail.0.load(Relaxed);
        // The overwritten entry is long consumed, see the ring's ordering argument above.
        debug_assert!(tail - ring.head.0.load(Relaxed) < u64::from(self.slot_count()));
        // SAFETY: the ring's ordering argument (module doc) makes the entry about to be
        // overwritten consumed, and this worker is the ring's only producer.
        unsafe { *entries.add((tail % u64::from(self.slot_count())) as usize) = slot };
        ring.tail.0.store(tail + 1, Release);
    }
}
