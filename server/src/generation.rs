//! The generation pool: a fixed set of threads that build the chunk answers the sim dispatches,
//! each into the answer slot its job names (the pattern of the core's workers). A thread
//! generates and hashes in its own chunk, encodes into the chunk buffer an answer that carries
//! blocks has borrowed, and hands the slot to the client's network task; it
//! never touches the sim's state. The sim does not wait for an answer; it waits for a load, at
//! the tick the load is due, if the thread has not built it by then (`residency`).

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};

use mork_core::protocol::Refusal;
use mork_core::thread_cpu;
use mork_core::world::ChunkPos;
use mork_core::world::chunk::{Blocks, air};
use mork_core::world::codec;
use mork_core::world::codec::chunk_hash;
use mork_core::world::ground::{SquareView, generate_map_chunk};
use mork_core::world::map::square_of;
use mork_core::world::store::ChunkState;
use mork_core::world::worldgen::Generator;

use crate::block::Shared;
use crate::lane::{Answer, AnswerKind, AnswerSlot, Lane, Phase};

/// A slot to build.
#[derive(Clone, Copy)]
pub(crate) enum Job {
    /// An answer for a client: which lane, and which of its slots.
    Answer { lane: u32, answer: u32 },
    /// A chunk for the sim's pool: which load slot.
    Load { slot: u32 },
}

/// What waits for a generation thread. Every answer slot and load slot holds at most one job, so
/// a queue with a place for each slot cannot be full.
pub(crate) struct Jobs {
    queue: Mutex<Queue>,
    available: Condvar,
}

/// The jobs in the order they are taken: the loads, each behind the loads sent before it, then
/// the answers in the order they were sent.
struct Queue {
    jobs: VecDeque<Job>,
    /// How many of the first `jobs` are loads.
    loads: usize,
}

impl Queue {
    fn push(&mut self, job: Job) {
        match job {
            Job::Answer { .. } => self.jobs.push_back(job),
            Job::Load { .. } => {
                self.jobs.insert(self.loads, job);
                self.loads += 1;
            }
        }
    }

    fn pop(&mut self) -> Option<Job> {
        let job = self.jobs.pop_front()?;
        if matches!(job, Job::Load { .. }) {
            self.loads -= 1;
        }
        Some(job)
    }
}

impl Jobs {
    pub(crate) fn new(places: usize) -> Self {
        let queue = Queue { jobs: VecDeque::with_capacity(places), loads: 0 };
        Self { queue: Mutex::new(queue), available: Condvar::new() }
    }

    pub(crate) const fn bytes(places: usize) -> usize {
        places * size_of::<Job>()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Queue> {
        self.queue.lock().expect("a panic aborts the process, so no lock is ever poisoned")
    }

    /// Queues the job. A load goes ahead of the answers, since a player waits on it to take its
    /// next step, and behind the loads sent before it, which fall due first.
    pub(crate) fn push(&self, job: Job) {
        let mut queue = self.lock();
        assert!(queue.jobs.len() < queue.jobs.capacity(), "a slot has one job, so the queue has room for it");
        queue.push(job);
        drop(queue);
        self.available.notify_one();
    }

    /// The next job, if one waits.
    #[cfg(any(test, feature = "test-hooks"))]
    pub(crate) fn take(&self) -> Option<Job> {
        self.lock().pop()
    }

    /// Ends the wait of every thread that has nothing to build, once the server is stopping.
    pub(crate) fn wake_all(&self) {
        drop(self.lock());
        self.available.notify_all();
    }

    fn next(&self, shared: &Shared) -> Option<Job> {
        let mut queue = self.lock();
        loop {
            if let Some(job) = queue.pop() {
                return Some(job);
            }
            if shared.is_stopping() {
                return None;
            }
            queue = self.available.wait(queue).expect("a panic aborts the process, so no lock is ever poisoned");
        }
    }
}

/// What a generation thread works with, made with the block: its generator, and the chunk it
/// generates in to hash, which most answers carry only the hash of.
pub(crate) struct Workshop {
    generator: Generator,
    blocks: Box<Blocks>,
}

impl Workshop {
    pub(crate) fn new() -> Self {
        Self { generator: Generator::new(), blocks: air() }
    }

    /// The heap a workshop holds besides itself.
    pub(crate) const fn heap_bytes() -> usize {
        Generator::heap_bytes() + size_of::<Blocks>()
    }
}

/// A generation thread's whole life. Each job it builds is timed on its CPU (`thread_cpu::since`,
/// D-NBONQOCRU2UWE2FN), which leaves out its waits for a CPU and for the locks of the slot and
/// the buffer it builds into, and is left uncounted when the system will not tell it. No wall
/// reading is kept beside it: the one deadline a job has, a load's, is held where it falls due,
/// by the sim counting the loads it had to wait for (`load_overruns`).
#[allow(clippy::disallowed_methods, reason = "worker CPU time feeds stats only, never generation")]
pub(crate) fn work(shared: &Arc<Shared>, mut workshop: Workshop) {
    let (worldgen, seed) = (&shared.options.worldgen, shared.options.content.world.terrain_seed);
    while let Some(job) = shared.jobs.next(shared) {
        let started = thread_cpu::used();
        match job {
            Job::Answer { lane, answer } => {
                let lane = &shared.lanes[lane as usize];
                let slot = &lane.answers[answer as usize];
                // One the client let go of while it waited is passed on unbuilt.
                if !slot.is_dropped() {
                    build_answer(&mut workshop, shared, lane, slot);
                    shared.stats.record_work(thread_cpu::since(started));
                }
                pass_on(lane, slot);
            }
            Job::Load { slot } => {
                shared.loads.build(slot as usize, &mut workshop.generator, worldgen, seed, &shared.options.blocks);
                shared.stats.record_work(thread_cpu::since(started));
            }
        }
    }
}

/// Builds the answer in `slot`, one of `lane`'s. With `pass_on`, all a thread does for an answer: apart, so that a
/// test can do it when it wants to.
pub(crate) fn build_answer(workshop: &mut Workshop, shared: &Shared, lane: &Lane, slot: &AnswerSlot) {
    build(workshop, shared, &mut slot.answer(), lane);
}

/// Hands an answer on to the wire; the sim learns what it needs when the slot comes back to it.
pub(crate) fn pass_on(lane: &Lane, slot: &AnswerSlot) {
    slot.pass_to(Phase::Deliver);
    lane.wake.notify_one();
}

/// Generates the chunk at `pos` of the new ground into the workshop's blocks, from its square in the table's
/// `slot`; whether the square is still held there.
fn build_faceted(workshop: &mut Workshop, shared: &Shared, pos: ChunkPos, slot: Option<u16>) -> bool {
    let (Some(squares), Some(map), Some(slot)) = (&shared.square_table, &shared.options.map, slot) else {
        return false;
    };
    let (worldgen, seed) = (&shared.options.worldgen, shared.options.content.world.terrain_seed);
    let generate = |built: SquareView<'_>| {
        let blocks = &shared.options.blocks;
        let _ = generate_map_chunk(worldgen, blocks, map, built, seed, pos, &mut workshop.blocks);
    };
    squares.read(slot.into(), square_of(pos), generate).is_some()
}

/// Makes the answer's state, and the encoding of the blocks it carries, as its kind says.
fn build(workshop: &mut Workshop, shared: &Shared, answer: &mut Answer, lane: &Lane) {
    match answer.kind {
        AnswerKind::Generate { full, slot } => {
            if shared.options.worldgen.is_faceted() {
                // The square may have been given up since the want was taken: the thread neither makes it nor
                // waits for it.
                if !build_faceted(workshop, shared, answer.pos, slot) {
                    answer.kind = AnswerKind::Refused(Refusal::FarFromPlayer);
                    return;
                }
            } else {
                let (worldgen, seed) = (&shared.options.worldgen, shared.options.content.world.terrain_seed);
                workshop.generator.generate_chunk(worldgen, seed, answer.pos, &mut workshop.blocks);
            }
            answer.state = ChunkState { version: 0, hash: chunk_hash(workshop.blocks.iter().copied()) };
            if full {
                let mut chunk = lane.chunk(answer.chunk.expect("an answer that carries blocks has a buffer"));
                chunk.encoded.clear();
                codec::encode(&workshop.blocks, &mut chunk.encoded);
            }
        }
        AnswerKind::Edited => {
            let chunk = &mut *lane.chunk(answer.chunk.expect("an answer that carries blocks has a buffer"));
            chunk.encoded.clear();
            codec::encode(&chunk.blocks, &mut chunk.encoded);
        }
        // The sim has these in hand and delivers them where they were asked for; none is queued.
        AnswerKind::Refused(_) | AnswerKind::Column | AnswerKind::ColumnRefused(_) => {
            unreachable!("the sim answers a refusal and a column itself")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taken(jobs: &Jobs) -> Vec<(char, u32)> {
        std::iter::from_fn(|| jobs.take())
            .map(|job| match job {
                Job::Answer { answer, .. } => ('a', answer),
                Job::Load { slot } => ('l', slot),
            })
            .collect()
    }

    #[test]
    fn loads_go_in_the_order_they_were_sent_ahead_of_the_answers() {
        let jobs = Jobs::new(8);
        jobs.push(Job::Answer { lane: 0, answer: 0 });
        jobs.push(Job::Load { slot: 5 });
        jobs.push(Job::Answer { lane: 0, answer: 1 });
        jobs.push(Job::Load { slot: 2 });
        jobs.push(Job::Load { slot: 7 });
        assert_eq!(taken(&jobs), [('l', 5), ('l', 2), ('l', 7), ('a', 0), ('a', 1)]);
        jobs.push(Job::Load { slot: 1 });
        jobs.push(Job::Answer { lane: 0, answer: 3 });
        jobs.push(Job::Load { slot: 4 });
        assert_eq!(taken(&jobs), [('l', 1), ('l', 4), ('a', 3)], "the count of loads follows the pops");
    }
}
