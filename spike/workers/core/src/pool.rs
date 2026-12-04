//! The worker pool: a fixed set of threads started at init, and the one queue the API thread
//! feeds them through. Everything here lives in the process block, so a request allocates nothing.
//!
//! The queue is a mutex-guarded ring with a condition variable, on purpose: it is the simplest
//! thing that cannot lose a wake-up, and the stats measure whether it contends. To keep that
//! measurement honest the shared state is laid out by who writes it: the queue, the condvar,
//! the in-flight count and the read-mostly controls each sit on their own cache line, and every
//! thread counts into counters of its own, summed only when read.

use std::sync::atomic::{
    AtomicBool, AtomicPtr, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};
use std::sync::{Condvar, Mutex, TryLockError};

use crate::cache_line::CacheLine;
use crate::clock;
use crate::payload;
use crate::session::{MAX_SLOTS, Outcome, Session, WorkerSide};

pub const MAX_WORKERS: usize = 8;

const QUEUE_CAPACITY: usize = MAX_SLOTS as usize;

/// The workers and, last, the API thread: each owns one set of counters.
const COUNTER_OWNERS: usize = MAX_WORKERS + 1;
const API_THREAD: usize = MAX_WORKERS;

/// The lock word, the cursor and the length come first, so they share the mutex's line.
#[repr(C)]
struct Queue {
    head: usize,
    len: usize,
    jobs: [u32; QUEUE_CAPACITY],
}

/// What the core measures about itself, cumulative since init. Relaxed atomics: these are
/// counters read for reporting, not synchronisation.
#[repr(C)]
#[derive(Default)]
pub struct MorkStats {
    pub jobs_ready: u64,
    pub jobs_too_large: u64,
    pub jobs_cancelled: u64,
    /// Of the cancelled, those stopped after the first block was written.
    pub cancelled_mid_write: u64,
    pub payload_bytes: u64,
    /// Queue lock acquisitions that found the lock held, and the time spent waiting for it.
    pub lock_contended: u64,
    pub lock_wait_ns: u64,
    pub lock_acquired: u64,
    /// Times a worker went to sleep on an empty queue.
    pub worker_sleeps: u64,
    /// Time the workers spent on jobs, from taking one to finishing it; against the workers'
    /// wall time it says how often they had work.
    pub worker_busy_ns: u64,
}

/// One thread's counters. A single writer each, so an update is a load and a store.
#[derive(Default)]
struct Counters {
    jobs_ready: AtomicU64,
    jobs_too_large: AtomicU64,
    jobs_cancelled: AtomicU64,
    cancelled_mid_write: AtomicU64,
    payload_bytes: AtomicU64,
    lock_contended: AtomicU64,
    lock_wait_ns: AtomicU64,
    lock_acquired: AtomicU64,
    worker_sleeps: AtomicU64,
    worker_busy_ns: AtomicU64,
}

fn bump(counter: &AtomicU64, by: u64) {
    counter.store(counter.load(Relaxed) + by, Relaxed);
}

/// Written rarely and read by every worker for every job.
struct Controls {
    /// The session the queued jobs belong to; null between sessions.
    session: AtomicPtr<Session>,
    stop: AtomicBool,
}

pub struct Shared {
    queue: CacheLine<Mutex<Queue>>,
    wake: CacheLine<Condvar>,
    /// Jobs requested and not yet finished: while nonzero the session block may not be returned.
    in_flight: CacheLine<AtomicU32>,
    controls: CacheLine<Controls>,
    counters: [CacheLine<Counters>; COUNTER_OWNERS],
}

impl Shared {
    pub fn new() -> Self {
        Self {
            queue: CacheLine(Mutex::new(Queue { head: 0, len: 0, jobs: [0; QUEUE_CAPACITY] })),
            wake: CacheLine(Condvar::new()),
            in_flight: CacheLine(AtomicU32::new(0)),
            controls: CacheLine(Controls { session: AtomicPtr::new(std::ptr::null_mut()), stop: AtomicBool::new(false) }),
            counters: std::array::from_fn(|_| CacheLine(Counters::default())),
        }
    }

    pub fn stats(&self) -> MorkStats {
        let total = |field: fn(&Counters) -> &AtomicU64| -> u64 {
            self.counters.iter().map(|owner| field(&owner.0).load(Relaxed)).sum()
        };
        MorkStats {
            jobs_ready: total(|c| &c.jobs_ready),
            jobs_too_large: total(|c| &c.jobs_too_large),
            jobs_cancelled: total(|c| &c.jobs_cancelled),
            cancelled_mid_write: total(|c| &c.cancelled_mid_write),
            payload_bytes: total(|c| &c.payload_bytes),
            lock_contended: total(|c| &c.lock_contended),
            lock_wait_ns: total(|c| &c.lock_wait_ns),
            lock_acquired: total(|c| &c.lock_acquired),
            worker_sleeps: total(|c| &c.worker_sleeps),
            worker_busy_ns: total(|c| &c.worker_busy_ns),
        }
    }

    /// Locks the queue for `owner`, counting the acquisitions that had to wait.
    fn lock_queue(&self, owner: usize) -> std::sync::MutexGuard<'_, Queue> {
        let counters = &self.counters[owner].0;
        bump(&counters.lock_acquired, 1);
        match self.queue.0.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::WouldBlock) => {
                let waited_from = clock::now_ns();
                let guard = self.queue.0.lock().expect("a panic aborts, so the queue lock is never poisoned");
                bump(&counters.lock_contended, 1);
                bump(&counters.lock_wait_ns, clock::now_ns() - waited_from);
                guard
            }
            Err(TryLockError::Poisoned(_)) => unreachable!("a panic aborts, so the queue lock is never poisoned"),
        }
    }

    /// Makes `session` the one workers serve.
    pub fn attach(&self, session: &Session) {
        self.controls.0.session.store(std::ptr::from_ref(session).cast_mut(), Release);
    }

    pub fn detach(&self) {
        self.controls.0.session.store(std::ptr::null_mut(), Release);
    }

    /// True once every requested job has finished and so no worker holds the session.
    pub fn is_quiet(&self) -> bool {
        self.in_flight.0.load(Acquire) == 0
    }

    /// API thread: queues a job for the attached session; false when the queue is full.
    pub fn submit(&self, slot: u32) -> bool {
        let mut queue = self.lock_queue(API_THREAD);
        if queue.len == QUEUE_CAPACITY {
            return false;
        }
        let tail = (queue.head + queue.len) % QUEUE_CAPACITY;
        queue.jobs[tail] = slot;
        queue.len += 1;
        // Counted under the lock, before any worker can take the job.
        self.in_flight.0.fetch_add(1, Relaxed);
        drop(queue);
        self.wake.0.notify_one();
        true
    }

    /// API thread: ends the workers once the queue has drained (their jobs finish cancelled).
    pub fn stop(&self) {
        let queue = self.lock_queue(API_THREAD);
        self.controls.0.stop.store(true, Relaxed);
        drop(queue);
        self.wake.0.notify_all();
    }

    fn next_job(&self, worker: usize) -> Option<u32> {
        let mut queue = self.lock_queue(worker);
        loop {
            if queue.len > 0 {
                let slot = queue.jobs[queue.head];
                queue.head = (queue.head + 1) % QUEUE_CAPACITY;
                queue.len -= 1;
                return Some(slot);
            }
            if self.controls.0.stop.load(Relaxed) {
                return None;
            }
            bump(&self.counters[worker].0.worker_sleeps, 1);
            queue = self.wake.0.wait(queue).expect("a panic aborts, so the queue lock is never poisoned");
        }
    }

    /// A worker thread's whole life.
    pub fn work(&self, worker: u32) {
        while let Some(slot) = self.next_job(worker as usize) {
            // SAFETY: a job exists only while `in_flight` counts it, and the client gets the
            // session block back only after that count reaches zero, so the pointer is live.
            let session = unsafe { &*self.controls.0.session.load(Acquire) };
            // SAFETY: this thread is worker `worker`, and the side lives only for this job.
            let mut side = unsafe { session.worker_side(worker) };
            let started = clock::now_ns();
            let outcome = self.execute(&side, slot, started);
            let finished = clock::now_ns();
            // Counted first, so a client that sees the completion also sees it in the stats.
            self.account(worker as usize, outcome, finished - started);
            side.finish(slot, outcome.0, finished);
            // The last word about the session: after this the client may take the block back.
            self.in_flight.0.fetch_sub(1, Release);
        }
    }

    /// Writes the slot's output block by block, looking for cancellation before each block.
    fn execute(&self, session: &WorkerSide, slot: u32, started_ns: u64) -> (Outcome, bool) {
        session.mark_writing(slot, started_ns);
        if session.is_cancelled(slot) {
            return (Outcome::Cancelled, false);
        }
        let (kind, key) = session.key_of(slot);
        let wanted = payload::size_of_output(kind, key);
        if wanted > session.capacity_of(slot) {
            return (Outcome::TooLarge { needed: wanted as u32 }, false);
        }
        let work_rounds = session.spec().work_rounds;
        let mut offset = 0;
        let mut write_block = |words: &[u64]| {
            if session.is_cancelled(slot) {
                return false;
            }
            // SAFETY: the slot is Writing and ours, and the producers yield exactly `wanted` bytes.
            unsafe { session.write_words(slot, offset, words) };
            offset += words.len() * 8;
            payload::spin(work_rounds);
            true
        };
        let (digest, completed) = if session.spec().constant_fill != 0 {
            (0, payload::constant(wanted, &mut write_block))
        } else {
            payload::generate(kind, key, wanted, &mut write_block)
        };
        if completed {
            (Outcome::Ready { len: wanted as u32, digest }, false)
        } else {
            (Outcome::Cancelled, offset > 0)
        }
    }

    fn account(&self, worker: usize, (outcome, mid_write): (Outcome, bool), busy_ns: u64) {
        let counters = &self.counters[worker].0;
        bump(&counters.worker_busy_ns, busy_ns);
        match outcome {
            Outcome::Ready { len, .. } => {
                bump(&counters.jobs_ready, 1);
                bump(&counters.payload_bytes, u64::from(len));
            }
            Outcome::TooLarge { .. } => bump(&counters.jobs_too_large, 1),
            Outcome::Cancelled => {
                bump(&counters.jobs_cancelled, 1);
                bump(&counters.cancelled_mid_write, u64::from(mid_write));
            }
        }
    }
}
