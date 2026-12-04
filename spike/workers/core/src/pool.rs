//! The worker pool: a fixed set of threads started at init, and the one queue the API thread
//! feeds them through. Everything here lives in the process block, so a request allocates nothing.
//!
//! The queue is a mutex-guarded ring with a condition variable, on purpose: it is the simplest
//! thing that cannot lose a wake-up, and `Stats` measures whether it contends.

use std::sync::atomic::{
    AtomicBool, AtomicPtr, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};
use std::sync::{Condvar, Mutex, TryLockError};

use crate::clock;
use crate::payload;
use crate::session::{MAX_SLOTS, Outcome, Session, WorkerSide};

const QUEUE_CAPACITY: usize = MAX_SLOTS as usize;

struct Queue {
    jobs: [u32; QUEUE_CAPACITY],
    head: usize,
    len: usize,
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
}

#[derive(Default)]
struct Stats {
    jobs_ready: AtomicU64,
    jobs_too_large: AtomicU64,
    jobs_cancelled: AtomicU64,
    cancelled_mid_write: AtomicU64,
    payload_bytes: AtomicU64,
    lock_contended: AtomicU64,
    lock_wait_ns: AtomicU64,
    lock_acquired: AtomicU64,
    worker_sleeps: AtomicU64,
}

pub struct Shared {
    queue: Mutex<Queue>,
    wake: Condvar,
    /// The session the queued jobs belong to; null between sessions.
    session: AtomicPtr<Session>,
    /// Jobs requested and not yet finished: while nonzero the session block may not be returned.
    in_flight: AtomicU32,
    stop: AtomicBool,
    stats: Stats,
}

impl Shared {
    pub fn new() -> Self {
        Self {
            queue: Mutex::new(Queue { jobs: [0; QUEUE_CAPACITY], head: 0, len: 0 }),
            wake: Condvar::new(),
            session: AtomicPtr::new(std::ptr::null_mut()),
            in_flight: AtomicU32::new(0),
            stop: AtomicBool::new(false),
            stats: Stats::default(),
        }
    }

    pub fn stats(&self) -> MorkStats {
        let s = &self.stats;
        MorkStats {
            jobs_ready: s.jobs_ready.load(Relaxed),
            jobs_too_large: s.jobs_too_large.load(Relaxed),
            jobs_cancelled: s.jobs_cancelled.load(Relaxed),
            cancelled_mid_write: s.cancelled_mid_write.load(Relaxed),
            payload_bytes: s.payload_bytes.load(Relaxed),
            lock_contended: s.lock_contended.load(Relaxed),
            lock_wait_ns: s.lock_wait_ns.load(Relaxed),
            lock_acquired: s.lock_acquired.load(Relaxed),
            worker_sleeps: s.worker_sleeps.load(Relaxed),
        }
    }

    /// Locks the queue, counting the acquisitions that had to wait.
    fn lock_queue(&self) -> std::sync::MutexGuard<'_, Queue> {
        self.stats.lock_acquired.fetch_add(1, Relaxed);
        match self.queue.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::WouldBlock) => {
                let waited_from = clock::now_ns();
                let guard = self.queue.lock().expect("a panic aborts, so the queue lock is never poisoned");
                self.stats.lock_contended.fetch_add(1, Relaxed);
                self.stats.lock_wait_ns.fetch_add(clock::now_ns() - waited_from, Relaxed);
                guard
            }
            Err(TryLockError::Poisoned(_)) => unreachable!("a panic aborts, so the queue lock is never poisoned"),
        }
    }

    /// Makes `session` the one workers serve.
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
        let mut queue = self.lock_queue();
        if queue.len == QUEUE_CAPACITY {
            return false;
        }
        let tail = (queue.head + queue.len) % QUEUE_CAPACITY;
        queue.jobs[tail] = slot;
        queue.len += 1;
        // Counted under the lock, before any worker can take the job.
        self.in_flight.fetch_add(1, Relaxed);
        drop(queue);
        self.wake.notify_one();
        true
    }

    /// API thread: ends the workers once the queue has drained (their jobs finish cancelled).
    pub fn stop(&self) {
        let queue = self.lock_queue();
        self.stop.store(true, Relaxed);
        drop(queue);
        self.wake.notify_all();
    }

    fn next_job(&self) -> Option<u32> {
        let mut queue = self.lock_queue();
        loop {
            if queue.len > 0 {
                let slot = queue.jobs[queue.head];
                queue.head = (queue.head + 1) % QUEUE_CAPACITY;
                queue.len -= 1;
                return Some(slot);
            }
            if self.stop.load(Relaxed) {
                return None;
            }
            self.stats.worker_sleeps.fetch_add(1, Relaxed);
            queue = self.wake.wait(queue).expect("a panic aborts, so the queue lock is never poisoned");
        }
    }

    /// A worker thread's whole life.
    pub fn work(&self, worker: u32) {
        while let Some(slot) = self.next_job() {
            // SAFETY: a job exists only while `in_flight` counts it, and the client gets the
            // session block back only after that count reaches zero, so the pointer is live.
            let session = unsafe { &*self.session.load(Acquire) };
            // SAFETY: this thread is worker `worker`, and the side lives only for this job.
            let mut side = unsafe { session.worker_side(worker) };
            let outcome = self.execute(&side, slot);
            // Counted first, so a client that sees the completion also sees it in the stats.
            self.account(outcome);
            side.finish(slot, outcome.0, clock::now_ns());
            // The last word about the session: after this the client may take the block back.
            self.in_flight.fetch_sub(1, Release);
        }
    }

    /// Writes the slot's output block by block, looking for cancellation before each block.
    fn execute(&self, session: &WorkerSide, slot: u32) -> (Outcome, bool) {
        session.mark_writing(slot, clock::now_ns());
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
        let (digest, completed) = payload::generate(kind, key, wanted, |words| {
            if session.is_cancelled(slot) {
                return false;
            }
            // SAFETY: the slot is Writing and ours, and generate yields exactly `wanted` bytes.
            unsafe { session.write_words(slot, offset, words) };
            offset += words.len() * 8;
            payload::spin(work_rounds);
            true
        });
        if completed {
            (Outcome::Ready { len: wanted as u32, digest }, false)
        } else {
            (Outcome::Cancelled, offset > 0)
        }
    }

    fn account(&self, (outcome, mid_write): (Outcome, bool)) {
        let stats = &self.stats;
        match outcome {
            Outcome::Ready { len, .. } => {
                stats.jobs_ready.fetch_add(1, Relaxed);
                stats.payload_bytes.fetch_add(u64::from(len), Relaxed);
            }
            Outcome::TooLarge { .. } => {
                stats.jobs_too_large.fetch_add(1, Relaxed);
            }
            Outcome::Cancelled => {
                stats.jobs_cancelled.fetch_add(1, Relaxed);
                stats.cancelled_mid_write.fetch_add(u64::from(mid_write), Relaxed);
            }
        }
    }
}
