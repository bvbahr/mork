//! The generation pool: a fixed set of threads that build the chunk answers the sim dispatches,
//! each into the answer slot its job names (the pattern of the core's workers). A thread
//! generates, hashes and encodes in place and hands the slot to the client's network task; it
//! never touches the sim's state, and the sim never waits for it.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

use mork_core::world::codec;
use mork_core::world::hash::chunk_hash;
use mork_core::world::store::ChunkState;
use mork_core::world::worldgen::Generator;

use crate::block::Shared;
use crate::lane::{Answer, AnswerKind, Phase};

/// An answer slot to build: which lane, and which of its slots.
#[derive(Clone, Copy)]
pub(crate) struct Job {
    pub(crate) lane: u32,
    pub(crate) answer: u32,
}

/// What waits for a generation thread. Every answer slot holds at most one job, so a queue with
/// a place for each slot cannot be full.
pub(crate) struct Jobs {
    queue: Mutex<VecDeque<Job>>,
    available: Condvar,
}

impl Jobs {
    pub(crate) fn new(places: usize) -> Self {
        Self { queue: Mutex::new(VecDeque::with_capacity(places)), available: Condvar::new() }
    }

    pub(crate) const fn bytes(places: usize) -> usize {
        places * size_of::<Job>()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, VecDeque<Job>> {
        self.queue.lock().expect("a panic aborts the process, so no lock is ever poisoned")
    }

    pub(crate) fn push(&self, job: Job) {
        let mut queue = self.lock();
        assert!(queue.len() < queue.capacity(), "an answer slot has one job, so the queue has room for it");
        queue.push_back(job);
        drop(queue);
        self.available.notify_one();
    }

    /// Ends the wait of every thread that has nothing to build, once the server is stopping.
    pub(crate) fn wake_all(&self) {
        drop(self.lock());
        self.available.notify_all();
    }

    fn next(&self, shared: &Shared) -> Option<Job> {
        let mut queue = self.lock();
        loop {
            if let Some(job) = queue.pop_front() {
                return Some(job);
            }
            if shared.is_stopping() {
                return None;
            }
            queue = self.available.wait(queue).expect("a panic aborts the process, so no lock is ever poisoned");
        }
    }
}

/// A generation thread's whole life: `generator` was made with the block.
pub(crate) fn work(shared: &Arc<Shared>, mut generator: Generator) {
    let seed = shared.options.content.world.terrain_seed;
    while let Some(job) = shared.jobs.next(shared) {
        let started = Instant::now();
        let lane = &shared.lanes[job.lane as usize];
        let slot = &lane.answers[job.answer as usize];
        build(&mut generator, seed, &mut slot.answer());
        shared.stats.record_work(started.elapsed());
        // On to the wire at once; the sim learns what it needs when the slot comes back to it.
        slot.pass_to(Phase::Deliver);
        lane.wake.notify_one();
    }
}

/// Makes the answer's blocks, state and encoding, as its kind says.
fn build(generator: &mut Generator, seed: u64, answer: &mut Answer) {
    answer.payload.clear();
    match answer.kind {
        AnswerKind::Generate { full } => {
            generator.generate_chunk(seed, answer.pos, &mut answer.blocks);
            answer.state = ChunkState { version: 0, hash: chunk_hash(answer.blocks.iter().copied()) };
            if full {
                codec::encode(&answer.blocks, &mut answer.payload);
            }
        }
        AnswerKind::Edited => codec::encode(&answer.blocks, &mut answer.payload),
        // The sim built these where they were asked for and delivered them; none is queued.
        AnswerKind::Refused(_) | AnswerKind::Column | AnswerKind::ColumnRefused(_) => {}
    }
}
