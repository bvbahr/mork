//! The core's workers (D-AHGQ7ATNXARUGNTS): a fixed set of threads started at init, fed through one
//! mutex-and-condvar queue by the API thread. Each builds the chunk a slot's job names into the
//! slot's payload and reports it through a completion queue the pump drains: a worker never
//! publishes anything to the client itself.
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
use crate::session::{Job, JobKind, Outcome, Session, WorkerSide};
use crate::world::chunk::{Blocks, air};
use crate::world::codec;
use crate::world::coords::VOLUME;
use crate::world::hash::chunk_hash;
use crate::world::worldgen::Generator;

type SlotQueue = Mutex<Fifo<u32, { MAX_SLOTS as usize }>>;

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
}

#[derive(Default)]
struct Counters {
    generated: AtomicU64,
    installed: AtomicU64,
    edited: AtomicU64,
    mismatched: AtomicU64,
    failed: AtomicU64,
    cancelled: AtomicU64,
}

pub struct Pool {
    jobs: SlotQueue,
    wake: Condvar,
    done: SlotQueue,
    /// Jobs requested and not yet finished: while nonzero the session block may not be returned.
    in_flight: AtomicU32,
    stop: AtomicBool,
    /// The session the queued jobs belong to; null between sessions.
    session: AtomicPtr<Session>,
    counters: Counters,
    /// How long jobs ran, and how long they took from request to done.
    service: Histogram,
    latency: Histogram,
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

    /// API thread: queues a job for the attached session; false when the queue is full.
    pub fn submit(&self, slot: u32) -> bool {
        let mut jobs = self.jobs.lock().expect("a panic aborts, so the lock is never poisoned");
        if !jobs.push(slot) {
            return false;
        }
        // Counted under the lock, before any worker can take the job.
        self.in_flight.fetch_add(1, Relaxed);
        drop(jobs);
        self.wake.notify_one();
        true
    }

    /// API thread: the next finished slot, if any. Never waits for a worker, only for the moment
    /// a worker holds the lock to queue a slot.
    pub fn next_done(&self) -> Option<u32> {
        self.done.lock().expect("a panic aborts, so the lock is never poisoned").pop()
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

    fn next_job(&self) -> Option<u32> {
        let mut jobs = self.jobs.lock().expect("a panic aborts, so the lock is never poisoned");
        loop {
            if let Some(slot) = jobs.pop() {
                return Some(slot);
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
}

/// A worker thread's whole life.
fn work(pool: &Pool, inbox: &Inbox) {
    let mut scratch = Scratch { generator: Generator::new(), blocks: air() };
    while let Some(slot) = pool.next_job() {
        // SAFETY: a job exists only while `in_flight` counts it, and the client gets the session
        // block back only after that count reaches zero, so the pointer is live.
        let session = unsafe { &*pool.session.load(Acquire) };
        // SAFETY: this worker holds the slot's job, and the side lives only for it.
        let side = unsafe { session.worker_side() };
        let started = clock::now_ns();
        let job = session.job(slot);
        let outcome = run(&side, session, slot, &job, inbox, &mut scratch);
        let finished = clock::now_ns();
        pool.service.record(Duration::from_nanos(finished - started));
        pool.latency.record(Duration::from_nanos(finished.saturating_sub(session.requested_ns(slot))));
        // Counted first, so a client that sees the completion also sees it in the stats.
        count(&pool.counters, &job, outcome);
        side.finish(slot, outcome);
        assert!(
            pool.done.lock().expect("a panic aborts, so the lock is never poisoned").push(slot),
            "a slot has one undelivered completion, so the queue has room"
        );
        // The last word about the session: after this the client may take the block back.
        pool.in_flight.fetch_sub(1, Release);
    }
}

fn run(side: &WorkerSide, session: &Session, slot: u32, job: &Job, inbox: &Inbox, scratch: &mut Scratch) -> Outcome {
    side.mark_writing(slot);
    if side.is_cancelled() {
        return Outcome::Cancelled;
    }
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

fn count(counters: &Counters, job: &Job, outcome: Outcome) {
    let counter = match outcome {
        Outcome::Ready { .. } => match job.kind {
            JobKind::Generate => &counters.generated,
            JobKind::Install => &counters.installed,
            JobKind::Edit => &counters.edited,
        },
        Outcome::Mismatch { .. } => &counters.mismatched,
        Outcome::Failed => &counters.failed,
        Outcome::Cancelled => &counters.cancelled,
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
