//! The core's workers (D-AHGQ7ATNXARUGNTS): a fixed set of threads started at init, fed through one
//! mutex-and-condvar queue by the API thread. Each does the task it takes in the session record
//! the task names, building a chunk, finding a chunk column's tops, or lighting and meshing a
//! chunk, and reports it through a completion queue the pump drains: a worker never publishes
//! anything to the client itself.
//!
//! The queue is one lock on purpose: at realistic job costs it scaled near-linearly on rob1 (see
//! the decision), and it cannot lose a wake-up. Everything here lives in the process block, so a
//! request allocates nothing.

// The session is reached through a pointer, valid while jobs are in flight.
#![allow(unsafe_code)]

use std::sync::atomic::{
    AtomicBool, AtomicPtr, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};
use std::sync::{Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::clock;
use crate::content::MAX_SLOTS;
use crate::fifo::Fifo;
use crate::inbox::{Inbox, Parcel};
use crate::metrics::{Distribution, Histogram, MorkSummary};
use crate::session::{ColumnMode, JobKind, NO_SLOT, Outcome, PAGE_QUADS, Session, Task, TopsChanged, WorkerSide};
use crate::world::chunk::{Blocks, air};
use crate::world::codec;
use crate::world::coords::VOLUME;
use crate::world::hash::chunk_hash;
use crate::world::light::LightVolume;
use crate::world::mesh::{MAX_QUADS, Mesher, Quad};
use crate::world::sky::SEEDED;
use crate::world::worldgen::Generator;

/// The most tasks a session has at once: one per chunk slot, mesh slot and column record, each of
/// which is at most `MAX_SLOTS`.
const MAX_TASKS: usize = 3 * MAX_SLOTS as usize;

type TaskQueue = Mutex<Fifo<u32, MAX_TASKS>>;

/// What the workers have done, cumulative since init. Counters, read for reporting, not synchronisation.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkWorkerStats {
    pub generated: u64,
    pub installed: u64,
    pub edited: u64,
    /// Jobs whose chunk came out with a hash other than the server's.
    pub mismatched: u64,
    /// Jobs whose input was not a chunk of the announced blocks.
    pub failed: u64,
    pub cancelled: u64,
    /// Chunks lit and meshed.
    pub meshed: u64,
    /// Meshes that found too few free pages, and were not stored.
    pub out_of_pages: u64,
    /// Chunk columns whose tops were found.
    pub columns: u64,
}

#[derive(Default)]
struct Counters {
    generated: AtomicU64,
    installed: AtomicU64,
    edited: AtomicU64,
    mismatched: AtomicU64,
    failed: AtomicU64,
    cancelled: AtomicU64,
    meshed: AtomicU64,
    out_of_pages: AtomicU64,
    columns: AtomicU64,
}

pub struct Pool {
    jobs: TaskQueue,
    wake: Condvar,
    done: TaskQueue,
    /// Jobs requested and not yet finished: while nonzero the session block may not be returned.
    in_flight: AtomicU32,
    stop: AtomicBool,
    /// The session the queued jobs belong to; null between sessions.
    session: AtomicPtr<Session>,
    counters: Counters,
    /// How long jobs ran, and how long they took from request to done.
    service: Histogram,
    latency: Histogram,
    /// How long mesh jobs ran: what a chunk costs to light and mesh.
    meshing: Histogram,
    /// How long column jobs ran: what finding a column's tops costs, as an edit's relight begins.
    topping: Histogram,
}

impl Default for Pool {
    fn default() -> Self {
        Self::new()
    }
}

impl Pool {
    pub fn new() -> Self {
        Self {
            jobs: Mutex::new(Fifo::new(0)),
            wake: Condvar::new(),
            done: Mutex::new(Fifo::new(0)),
            in_flight: AtomicU32::new(0),
            stop: AtomicBool::new(false),
            session: AtomicPtr::new(std::ptr::null_mut()),
            counters: Counters::default(),
            service: Histogram::default(),
            latency: Histogram::default(),
            meshing: Histogram::default(),
            topping: Histogram::default(),
        }
    }

    /// Makes `session` the one the workers serve.
    pub fn attach(&self, session: &Session) {
        self.session.store(std::ptr::from_ref(session).cast_mut(), Release);
    }

    pub fn detach(&self) {
        self.session.store(std::ptr::null_mut(), Release);
    }

    /// True once every requested job has finished and so no worker holds the session.
    pub fn is_quiet(&self) -> bool {
        self.in_flight.load(Acquire) == 0
    }

    /// API thread: queues a task of the attached session; false when the queue is full.
    pub fn submit(&self, task: Task) -> bool {
        let mut jobs = self.jobs.lock().expect("a panic aborts, so the lock is never poisoned");
        if !jobs.push(task.encode()) {
            return false;
        }
        // Counted under the lock, before any worker can take the job.
        self.in_flight.fetch_add(1, Relaxed);
        drop(jobs);
        self.wake.notify_one();
        true
    }

    /// API thread: the next finished task, if any. Never waits for a worker, only for the moment
    /// a worker holds the lock to queue one.
    pub fn next_done(&self) -> Option<Task> {
        self.done.lock().expect("a panic aborts, so the lock is never poisoned").pop().map(Task::decode)
    }

    /// API thread: ends the workers once the queue has drained.
    pub fn stop(&self) {
        let jobs = self.jobs.lock().expect("a panic aborts, so the lock is never poisoned");
        self.stop.store(true, Relaxed);
        drop(jobs);
        self.wake.notify_all();
    }

    pub fn stats(&self) -> MorkWorkerStats {
        let counters = &self.counters;
        MorkWorkerStats {
            generated: counters.generated.load(Relaxed),
            installed: counters.installed.load(Relaxed),
            edited: counters.edited.load(Relaxed),
            mismatched: counters.mismatched.load(Relaxed),
            failed: counters.failed.load(Relaxed),
            cancelled: counters.cancelled.load(Relaxed),
            meshed: counters.meshed.load(Relaxed),
            out_of_pages: counters.out_of_pages.load(Relaxed),
            columns: counters.columns.load(Relaxed),
        }
    }

    /// How long jobs ran, and how long each took from its request to its completion.
    pub fn timings(&self) -> (Distribution, Distribution) {
        (self.service.snapshot(), self.latency.snapshot())
    }

    /// The same, summed up in place, without allocating.
    pub fn summaries(&self) -> (MorkSummary, MorkSummary) {
        (self.service.summary(), self.latency.summary())
    }

    /// How long mesh jobs ran, summed up in place.
    pub fn meshing(&self) -> MorkSummary {
        self.meshing.summary()
    }

    /// How long column jobs ran, summed up in place.
    pub fn topping(&self) -> MorkSummary {
        self.topping.summary()
    }

    fn next_job(&self) -> Option<Task> {
        let mut jobs = self.jobs.lock().expect("a panic aborts, so the lock is never poisoned");
        loop {
            if let Some(task) = jobs.pop() {
                return Some(Task::decode(task));
            }
            if self.stop.load(Relaxed) {
                return None;
            }
            jobs = self.wake.wait(jobs).expect("a panic aborts, so the lock is never poisoned");
        }
    }
}

/// What a worker keeps between jobs, made before the core freezes so that no job allocates.
struct Scratch {
    generator: Generator,
    blocks: Box<Blocks>,
    volume: LightVolume,
    mesher: Mesher,
    quads: Vec<Quad>,
    pages: Vec<u32>,
}

/// What a task came to, for the counters.
#[derive(Clone, Copy)]
enum Work {
    Chunk(JobKind),
    Mesh,
    Column,
}

/// A worker thread's whole life.
fn work(pool: &Pool, inbox: &Inbox) {
    let mut scratch = Scratch {
        generator: Generator::new(),
        blocks: air(),
        volume: LightVolume::new(),
        mesher: Mesher::new(),
        quads: Vec::with_capacity(MAX_QUADS),
        pages: Vec::with_capacity(MAX_QUADS.div_ceil(PAGE_QUADS)),
    };
    while let Some(task) = pool.next_job() {
        // SAFETY: a job exists only while `in_flight` counts it, and the client gets the session
        // block back only after that count reaches zero, so the pointer is live.
        let session = unsafe { &*pool.session.load(Acquire) };
        // SAFETY: this worker holds the task's job, and the side lives only for it.
        let side = unsafe { session.worker_side() };
        let started = clock::now_ns();
        side.mark_writing(task);
        let (work, outcome) = if side.is_cancelled() {
            (None, Outcome::Cancelled)
        } else {
            match task {
                Task::Chunk(slot) => {
                    let kind = session.job(slot).kind;
                    (Some(Work::Chunk(kind)), build_chunk(&side, session, slot, inbox, &mut scratch))
                }
                Task::Mesh(mesh) => (Some(Work::Mesh), mesh_chunk(&side, session, mesh, &mut scratch)),
                Task::Column(column) => (Some(Work::Column), find_tops(&side, session, column, &mut scratch)),
            }
        };
        let finished = clock::now_ns();
        let took = Duration::from_nanos(finished - started);
        pool.service.record(took);
        match work {
            Some(Work::Mesh) => pool.meshing.record(took),
            Some(Work::Column) => pool.topping.record(took),
            Some(Work::Chunk(_)) | None => {}
        }
        pool.latency.record(Duration::from_nanos(finished.saturating_sub(session.requested_ns(task))));
        // Counted first, so a client that sees the completion also sees it in the stats.
        count(&pool.counters, work, outcome);
        side.finish(task, outcome);
        assert!(
            pool.done.lock().expect("a panic aborts, so the lock is never poisoned").push(task.encode()),
            "a task has one undelivered completion, so the queue has room"
        );
        // The last word about the session: after this the client may take the block back.
        pool.in_flight.fetch_sub(1, Release);
    }
}

fn build_chunk(side: &WorkerSide, session: &Session, slot: u32, inbox: &Inbox, scratch: &mut Scratch) -> Outcome {
    let job = session.job(slot);
    let width = session.width();
    match job.kind {
        JobKind::Generate => scratch.generator.generate_chunk(job.seed, job.pos, &mut scratch.blocks),
        JobKind::Install => {
            let parcel = Parcel { buffer: job.source, len: job.input_len };
            // SAFETY: the API thread handed the parcel over with this job and frees it only after
            // the completion is delivered.
            let bytes = unsafe { inbox.read(parcel) };
            if codec::decode(bytes, session.kinds(), &mut scratch.blocks).is_err() {
                return Outcome::Failed;
            }
        }
        JobKind::Edit => {
            // SAFETY: the API thread keeps the source slot as it is until this job's completion.
            width.load(unsafe { side.payload(job.source) }, &mut scratch.blocks);
            let Some(block) = scratch.blocks.get_mut(usize::from(job.edit_index)) else {
                return Outcome::Failed;
            };
            *block = job.edit_block;
        }
    }
    // Ids the announcement does not name would not fit the slot's width, or mean anything to the client.
    if scratch.blocks.iter().any(|&id| u32::from(id) >= session.kinds()) {
        return Outcome::Failed;
    }
    let hash = chunk_hash(scratch.blocks.iter().copied());
    // SAFETY: the slot is Writing and this worker's alone.
    width.store(&scratch.blocks, unsafe { side.payload_mut(slot) });
    if hash == job.expected_hash { Outcome::Ready { hash } } else { Outcome::Mismatch { hash } }
}

fn mesh_chunk(side: &WorkerSide, session: &Session, mesh: u32, scratch: &mut Scratch) -> Outcome {
    let job = session.mesh_job(mesh);
    let table = session.table();
    // SAFETY: the API thread keeps the job's column records and chunk slots as they are until
    // its completion.
    let tops = job.columns.map(|column| unsafe { side.tops(column) });
    scratch.volume.begin(job.pos, tops);
    for (n, source) in job.sources.into_iter().enumerate().filter(|(_, source)| *source != NO_SLOT) {
        // SAFETY: as above.
        scratch.volume.lay(n, session.width().blocks(unsafe { side.payload(source) }), table);
    }
    scratch.quads.clear();
    if Mesher::has_faces(&scratch.volume) {
        scratch.volume.flood(table);
        scratch.mesher.mesh(&scratch.volume, &mut scratch.quads);
    }
    if side.store_mesh(mesh, job.pos, &scratch.quads, &mut scratch.pages) { Outcome::Built } else { Outcome::Failed }
}

fn find_tops(side: &WorkerSide, session: &Session, column: u32, scratch: &mut Scratch) -> Outcome {
    let job = session.column_job(column);
    // SAFETY: the record is Writing and this worker's alone, and its job's heights were written
    // when it was requested.
    let (held, heights) = unsafe { (side.tops_mut(column), side.column_input(column)) };
    let found = match job.mode {
        ColumnMode::Edit => *held,
        ColumnMode::Fresh | ColumnMode::Reseed => {
            scratch.generator.column_tops(job.seed, job.x, job.z, session.table(), &mut scratch.blocks)
        }
    };
    // A column with no tops held has none to compare: light may change at any height.
    let fresh = job.mode == ColumnMode::Fresh;
    let mut changed = if fresh { TopsChanged::EVERYTHING } else { TopsChanged::NONE };
    for ((top, found), &height) in held.iter_mut().zip(found).zip(heights) {
        let new = if height == SEEDED { found } else { height };
        if !fresh && *top != new {
            changed.moved(*top, new);
        }
        *top = new;
    }
    side.set_changed(column, changed);
    Outcome::Built
}

fn count(counters: &Counters, work: Option<Work>, outcome: Outcome) {
    let counter = match (outcome, work) {
        (Outcome::Cancelled, _) | (_, None) => &counters.cancelled,
        (Outcome::Ready { .. } | Outcome::Built, Some(Work::Chunk(JobKind::Generate))) => &counters.generated,
        (Outcome::Ready { .. } | Outcome::Built, Some(Work::Chunk(JobKind::Install))) => &counters.installed,
        (Outcome::Ready { .. } | Outcome::Built, Some(Work::Chunk(JobKind::Edit))) => &counters.edited,
        (Outcome::Ready { .. } | Outcome::Built, Some(Work::Mesh)) => &counters.meshed,
        (Outcome::Ready { .. } | Outcome::Built, Some(Work::Column)) => &counters.columns,
        (Outcome::Mismatch { .. }, _) => &counters.mismatched,
        (Outcome::Failed, Some(Work::Mesh)) => &counters.out_of_pages,
        (Outcome::Failed, _) => &counters.failed,
    };
    counter.fetch_add(1, Relaxed);
}

/// Starts worker `index`, which runs until `pool.stop()` and its queue is empty.
pub fn spawn(index: u32, pool: &'static Pool, inbox: &'static Inbox) -> JoinHandle<()> {
    std::thread::Builder::new()
        .name(format!("mork-worker-{index}"))
        .spawn(move || work(pool, inbox))
        .expect("a worker thread can start")
}

const _: () = assert!(VOLUME <= u16::MAX as usize + 1, "an edit's voxel index fits a u16");
