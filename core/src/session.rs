//! A session's chunk slots, living in the block the client lends (D-AHGQ7ATNXARUGNTS). Layout, each
//! region 64-byte aligned: the `Session` header, one `SlotHeader` per slot, then one chunk payload
//! per slot, each `VoxelWidth::chunk_bytes()` long.
//!
//! Who touches what, which is the whole synchronisation story:
//! - A slot is the API thread's while Free or delivered, and one worker's from Queued until it
//!   publishes a terminal state with a release store.
//! - The payload is plain memory: a worker writes it before that store; the client reads it only
//!   after the pump that delivered the completion, which took it from the completion queue's lock.
//! - A job's inputs are the slot's own header, written before the job is queued (the queue's lock
//!   orders them for the worker), and the payload of the slot it names as its source, which the
//!   API thread leaves untouched until the job completes.
//! - The thread roles are types: `ApiSide` for the one API thread, `WorkerSide` for the workers.

// Slot payloads are raw memory in the client's block, shared with the workers.
#![allow(unsafe_code)]

use std::mem::size_of;
use std::ptr::NonNull;
use std::sync::atomic::{
    AtomicI32, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use crate::content::MAX_SLOTS;
use crate::world::block::BlockId;
use crate::world::{ChunkPos, VoxelWidth};

/// Block alignment the client must provide; the cache-line size covers every field.
pub const BLOCK_ALIGNMENT: usize = 64;

/// What the client asks of a session: how many chunks it holds resident, the spare slots in which
/// a chunk's next version is built while its current one is in use, and how many actors it draws.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkSessionSpec {
    pub resident_chunks: u32,
    pub spare_slots: u32,
    /// The actor table follows the world in the same block, which the C API lays out; 0 for none.
    pub actors: u32,
}

impl MorkSessionSpec {
    /// The slots the block holds; `None` for a spec that cannot work. An edit is built in a spare
    /// slot while the chunk's current version stays readable, so without one no edit can land.
    pub fn slots(&self) -> Option<u32> {
        (self.resident_chunks >= 1 && self.spare_slots >= 1)
            .then(|| self.resident_chunks.checked_add(self.spare_slots))
            .flatten()
            .filter(|slots| *slots <= MAX_SLOTS)
    }
}

/// Why a session block was not set up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitError {
    /// The spec or the announcement cannot work.
    BadSpec,
    /// The block is too small or not aligned.
    BadBlock,
}

/// What the server tells a client about its world before it streams it, and the session block is
/// sized from. Until slice 5's handshake announces it, the stub says what worldgen's palette needs.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkAnnouncement {
    /// How many block ids the world uses: the ids are `0..block_kinds`.
    pub block_kinds: u32,
}

impl MorkAnnouncement {
    /// The announcement until the handshake brings the real one.
    pub fn stub() -> Self {
        Self { block_kinds: crate::world::block::KINDS }
    }

    pub fn voxel_width(&self) -> Option<VoxelWidth> {
        VoxelWidth::for_kinds(self.block_kinds)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum JobKind {
    /// The terrain seed's chunk.
    Generate = 1,
    /// A chunk the server sent whole, which the client's inbox holds.
    Install = 2,
    /// Another slot's chunk with one voxel set.
    Edit = 3,
}

impl JobKind {
    fn from_raw(raw: u32) -> Self {
        [Self::Generate, Self::Install, Self::Edit]
            .into_iter()
            .find(|kind| *kind as u32 == raw)
            .expect("a slot header holds a kind a job was given")
    }
}

/// What a worker is asked to build in a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Job {
    pub kind: JobKind,
    pub pos: ChunkPos,
    /// The terrain seed, for `Generate`.
    pub seed: u64,
    /// The version the chunk is when the job is done.
    pub version: u32,
    /// The hash the server says that chunk has; the job reports whether it came out so.
    pub expected_hash: u64,
    /// `Install`: the inbox buffer holding the chunk. `Edit`: the slot whose chunk is edited.
    pub source: u32,
    /// `Install`: how many bytes of the inbox buffer are the chunk.
    pub input_len: u32,
    pub edit_index: u16,
    pub edit_block: BlockId,
}

#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SlotState {
    /// The client's: nothing requested.
    Free = 0,
    /// Requested, waiting for a worker.
    Queued = 1,
    /// A worker is writing the payload; the client must not read it.
    Writing = 2,
    /// The payload holds the chunk the job asked for.
    Ready = 3,
    /// The job built a chunk whose hash is not the one the server named.
    Mismatch = 4,
    /// The job's input was not a chunk.
    Failed = 5,
    /// Stopped before it finished; the payload is garbage.
    Cancelled = 6,
}

impl SlotState {
    fn from_raw(raw: u32) -> Self {
        [Self::Free, Self::Queued, Self::Writing, Self::Ready, Self::Mismatch, Self::Failed, Self::Cancelled]
            .into_iter()
            .find(|state| *state as u32 == raw)
            .expect("a slot header holds a state the core wrote")
    }
}

/// What a worker reports for a slot it is done with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The chunk came out with the expected hash.
    Ready {
        hash: u64,
    },
    Mismatch {
        hash: u64,
    },
    Failed,
    Cancelled,
}

/// The API thread's own bookkeeping per slot, so a slot is never requested again before its
/// completion was delivered: that bounds the completion queue by the slot count.
#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Handoff {
    Free = 0,
    Requested = 1,
    Delivered = 2,
}

/// Two cache lines per slot, so neighbouring slots' state never share a line.
#[repr(C, align(64))]
struct SlotHeader {
    state: AtomicU32,
    handoff: AtomicU32,
    kind: AtomicU32,
    version: AtomicU32,
    source: AtomicU32,
    input_len: AtomicU32,
    edit: AtomicU32,
    pos: [AtomicI32; 3],
    seed: AtomicU64,
    expected_hash: AtomicU64,
    hash: AtomicU64,
    requested_ns: AtomicU64,
}

const _: () = assert!(size_of::<SlotHeader>() == 2 * BLOCK_ALIGNMENT);

#[repr(C, align(64))]
pub struct Session {
    /// Raised when the session ends: every slot in flight finishes as cancelled.
    cancel_all: AtomicU32,
    base: *mut u8,
    slots: u32,
    width: VoxelWidth,
    kinds: u32,
    layout: Layout,
}

// SAFETY: `base` is shared by design; every access through it follows the rules in the module doc.
unsafe impl Sync for Session {}
// SAFETY: as above; the session is handed to the workers by pointer and outlives their use of it.
unsafe impl Send for Session {}

#[derive(Clone, Copy)]
struct Layout {
    slots_offset: usize,
    payloads_offset: usize,
    total: usize,
}

fn layout(slots: u32, width: VoxelWidth) -> Layout {
    let slots_offset = size_of::<Session>().next_multiple_of(BLOCK_ALIGNMENT);
    let payloads_offset = slots_offset + slots as usize * size_of::<SlotHeader>();
    let stride = width.chunk_bytes().next_multiple_of(BLOCK_ALIGNMENT);
    Layout { slots_offset, payloads_offset, total: payloads_offset + slots as usize * stride }
}

/// What the block must hold for `spec` and `announcement`; `None` when either is refused.
pub fn footprint(spec: &MorkSessionSpec, announcement: &MorkAnnouncement) -> Option<usize> {
    Some(layout(spec.slots()?, announcement.voxel_width()?).total)
}

impl Session {
    /// # Safety
    /// `block` must be valid for writes of `len` bytes and stay untouched by the caller until the
    /// core reports the session closed.
    pub unsafe fn init(
        block: *mut u8,
        len: usize,
        spec: &MorkSessionSpec,
        announcement: &MorkAnnouncement,
    ) -> Result<NonNull<Session>, InitError> {
        let (Some(slots), Some(width)) = (spec.slots(), announcement.voxel_width()) else {
            return Err(InitError::BadSpec);
        };
        let layout = layout(slots, width);
        if len < layout.total || !(block as usize).is_multiple_of(BLOCK_ALIGNMENT) {
            return Err(InitError::BadBlock);
        }
        let session = NonNull::new(block).ok_or(InitError::BadBlock)?.cast::<Session>();
        // SAFETY: the block is large enough and aligned, checked above. Zero is a valid state of
        // every slot header (all atomics), so zeroing the headers sets them up.
        unsafe {
            block.write_bytes(0, layout.payloads_offset);
            session.write(Session {
                cancel_all: AtomicU32::new(0),
                base: block,
                slots,
                width,
                kinds: announcement.block_kinds,
                layout,
            });
        }
        Ok(session)
    }

    pub fn slot_count(&self) -> u32 {
        self.slots
    }

    pub fn width(&self) -> VoxelWidth {
        self.width
    }

    /// How many block ids the world uses.
    pub fn kinds(&self) -> u32 {
        self.kinds
    }

    #[allow(clippy::cast_ptr_alignment)] // the block is 64-byte aligned and the offset keeps headers aligned
    fn header(&self, slot: u32) -> &SlotHeader {
        assert!(slot < self.slots, "slot {slot} is outside the session");
        // SAFETY: init reserved a header per slot, aligned, inside the block.
        unsafe { &*self.base.add(self.layout.slots_offset).cast::<SlotHeader>().add(slot as usize) }
    }

    fn payload(&self, slot: u32) -> *mut u8 {
        assert!(slot < self.slots, "slot {slot} is outside the session");
        let stride = self.width.chunk_bytes().next_multiple_of(BLOCK_ALIGNMENT);
        // SAFETY: init reserved this slot's payload inside the block.
        unsafe { self.base.add(self.layout.payloads_offset + slot as usize * stride) }
    }

    /// The job a slot was given.
    pub fn job(&self, slot: u32) -> Job {
        let header = self.header(slot);
        let edit = header.edit.load(Relaxed);
        Job {
            kind: JobKind::from_raw(header.kind.load(Relaxed)),
            pos: ChunkPos::new(header.pos[0].load(Relaxed), header.pos[1].load(Relaxed), header.pos[2].load(Relaxed)),
            seed: header.seed.load(Relaxed),
            version: header.version.load(Relaxed),
            expected_hash: header.expected_hash.load(Relaxed),
            source: header.source.load(Relaxed),
            input_len: header.input_len.load(Relaxed),
            edit_index: (edit >> 16) as u16,
            edit_block: (edit & 0xffff) as u16,
        }
    }

    /// When the API thread requested the slot, by the core's clock.
    pub fn requested_ns(&self, slot: u32) -> u64 {
        self.header(slot).requested_ns.load(Relaxed)
    }

    /// The worker side, for a slot a worker has taken from the queue.
    ///
    /// # Safety
    /// Only a worker holding the slot's job may use it, and the session must outlive it.
    pub unsafe fn worker_side(&self) -> WorkerSide<'_> {
        WorkerSide { session: self }
    }
}

/// The API thread's side of a session: what only one thread may do.
pub struct ApiSide {
    // A raw pointer, so the handle can live in the core next to the block it points into; it also
    // keeps the handle on the API thread, being neither Send nor Sync.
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
    /// The session must outlive the handle, and the handle must be the only one for it.
    pub unsafe fn new(session: NonNull<Session>) -> Self {
        Self { session }
    }

    /// Claims a Free slot for `job`; false when the slot is not free to be requested.
    pub fn request(&self, slot: u32, job: &Job, now_ns: u64) -> bool {
        let header = self.header(slot);
        if header.handoff.load(Relaxed) != Handoff::Free as u32 {
            return false;
        }
        header.kind.store(job.kind as u32, Relaxed);
        for (cell, axis) in header.pos.iter().zip([job.pos.x, job.pos.y, job.pos.z]) {
            cell.store(axis, Relaxed);
        }
        header.seed.store(job.seed, Relaxed);
        header.version.store(job.version, Relaxed);
        header.expected_hash.store(job.expected_hash, Relaxed);
        header.source.store(job.source, Relaxed);
        header.input_len.store(job.input_len, Relaxed);
        header.edit.store(u32::from(job.edit_index) << 16 | u32::from(job.edit_block), Relaxed);
        header.hash.store(0, Relaxed);
        header.requested_ns.store(now_ns, Relaxed);
        header.handoff.store(Handoff::Requested as u32, Relaxed);
        // The queue's lock orders the fields above for the worker; the release makes the state
        // what a reader of the view sees.
        header.state.store(SlotState::Queued as u32, Release);
        true
    }

    /// Undoes `request` for a job the queue refused.
    pub fn unrequest(&self, slot: u32) {
        let header = self.header(slot);
        header.handoff.store(Handoff::Free as u32, Relaxed);
        header.state.store(SlotState::Free as u32, Release);
    }

    /// Cancels every slot in flight, for the end of the session.
    pub fn cancel_all(&self) {
        self.cancel_all.store(1, Release);
    }

    /// Marks the slot's completion as taken from the queue: from here its result may be read.
    pub fn delivered(&self, slot: u32) {
        self.header(slot).handoff.store(Handoff::Delivered as u32, Relaxed);
    }

    /// Hands the slot back to the client for new requests, once its completion was delivered.
    pub fn release(&self, slot: u32) -> bool {
        let header = self.header(slot);
        if header.handoff.load(Relaxed) != Handoff::Delivered as u32 {
            return false;
        }
        header.handoff.store(Handoff::Free as u32, Relaxed);
        header.state.store(SlotState::Free as u32, Release);
        true
    }

    pub fn state(&self, slot: u32) -> SlotState {
        SlotState::from_raw(self.header(slot).state.load(Acquire))
    }

    /// The hash of the chunk a delivered slot holds.
    pub fn hash(&self, slot: u32) -> u64 {
        self.header(slot).hash.load(Relaxed)
    }

    /// The slot's chunk, for the client to read. Only a delivered Ready slot holds one, and it is
    /// untouched until the slot is released.
    pub fn chunk_bytes(&self, slot: u32) -> *const u8 {
        self.payload(slot).cast_const()
    }
}

/// One worker's side of a session: reads the slot it was given, writes its output, and finishes it.
pub struct WorkerSide<'s> {
    session: &'s Session,
}

impl WorkerSide<'_> {
    pub fn is_cancelled(&self) -> bool {
        self.session.cancel_all.load(Acquire) != 0
    }

    pub fn mark_writing(&self, slot: u32) {
        self.session.header(slot).state.store(SlotState::Writing as u32, Release);
    }

    /// The slot's payload, for the worker that owns the slot to write.
    ///
    /// # Safety
    /// The slot is Writing and owned by the calling worker, and nothing else reads or writes it.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn payload_mut(&self, slot: u32) -> &mut [u8] {
        // SAFETY: from the caller; the payload is `chunk_bytes` long inside the block.
        unsafe { std::slice::from_raw_parts_mut(self.session.payload(slot), self.session.width.chunk_bytes()) }
    }

    /// Another slot's payload, for a job that builds on it.
    ///
    /// # Safety
    /// The slot is delivered and Ready, and the API thread leaves it alone until the job finishes.
    pub unsafe fn payload(&self, slot: u32) -> &[u8] {
        // SAFETY: from the caller; the payload is `chunk_bytes` long inside the block.
        unsafe { std::slice::from_raw_parts(self.session.payload(slot), self.session.width.chunk_bytes()) }
    }

    /// Publishes the slot's final state. Nothing of the session may be touched afterwards: the
    /// client may get the block back once the job is accounted.
    pub fn finish(&self, slot: u32, outcome: Outcome) {
        let header = self.session.header(slot);
        let state = match outcome {
            Outcome::Ready { hash } => {
                header.hash.store(hash, Relaxed);
                SlotState::Ready
            }
            Outcome::Mismatch { hash } => {
                header.hash.store(hash, Relaxed);
                SlotState::Mismatch
            }
            Outcome::Failed => SlotState::Failed,
            Outcome::Cancelled => SlotState::Cancelled,
        };
        header.state.store(state as u32, Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::alloc::{Layout as AllocLayout, alloc_zeroed, dealloc};

    #[test]
    fn the_footprint_follows_the_width_and_the_slot_count() {
        let spec = MorkSessionSpec { resident_chunks: 4, spare_slots: 1, actors: 0 };
        let narrow = footprint(&spec, &MorkAnnouncement { block_kinds: 256 }).expect("accepted");
        let wide = footprint(&spec, &MorkAnnouncement { block_kinds: 257 }).expect("accepted");
        assert_eq!(wide - narrow, 5 * 4096, "five slots, each one byte a voxel wider");
        assert_eq!(
            footprint(&MorkSessionSpec { resident_chunks: 0, spare_slots: 0, actors: 0 }, &MorkAnnouncement::stub()),
            None
        );
        assert_eq!(
            footprint(&MorkSessionSpec { resident_chunks: 4, spare_slots: 0, actors: 0 }, &MorkAnnouncement::stub()),
            None
        );
        assert_eq!(
            footprint(&MorkSessionSpec { resident_chunks: 0, spare_slots: 1, actors: 0 }, &MorkAnnouncement::stub()),
            None
        );
        assert_eq!(footprint(&spec, &MorkAnnouncement { block_kinds: 0 }), None);
    }

    #[test]
    fn a_job_survives_its_trip_through_the_header() {
        let spec = MorkSessionSpec { resident_chunks: 2, spare_slots: 1, actors: 0 };
        let announcement = MorkAnnouncement::stub();
        let size = footprint(&spec, &announcement).expect("accepted");
        let memory = AllocLayout::from_size_align(size, BLOCK_ALIGNMENT).expect("a layout");
        // SAFETY: a non-zero size.
        let block = unsafe { alloc_zeroed(memory) };
        // SAFETY: the block is `size` bytes, aligned, and freed only below.
        let session = unsafe { Session::init(block, size, &spec, &announcement) }.expect("fits");
        // SAFETY: the one handle, and the block outlives it.
        let api = unsafe { ApiSide::new(session) };
        let job = Job {
            kind: JobKind::Edit,
            pos: ChunkPos::new(-1, 2, -3),
            seed: 7,
            version: 5,
            expected_hash: 9,
            source: 1,
            input_len: 0,
            edit_index: 4095,
            edit_block: 8,
        };
        assert!(api.request(0, &job, 11));
        assert!(!api.request(0, &job, 11), "a requested slot cannot be requested again");
        assert_eq!((api.job(0), api.state(0), api.requested_ns(0)), (job, SlotState::Queued, 11));
        assert!(!api.release(0), "only a delivered slot can be released");
        // SAFETY: allocated above with this layout.
        unsafe { dealloc(block, memory) };
    }
}
