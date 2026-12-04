//! The server's block: everything its content's capacities size, allocated once before the server
//! starts and never grown (D-PSG42SGCEEZ762OS). Running out of any table is a refusal. What the
//! block leaves out is named: the async runtime's and the transport's own heap, which the network
//! tasks live on, and the stacks of the threads.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::{Acquire, Release};

use mork_core::content::{ServerContent, ServerWorldContent};
use mork_core::world::worldgen::Generator;
use tokio::sync::Notify;

use crate::desk::Desk;
use crate::gate::Gate;
use crate::generation::Jobs;
use crate::lane::Lane;
use crate::server::ServerOptions;
use crate::sim::Sim;
use crate::stats::Counters;

/// What the sim, the generation threads and the network tasks share, each part with the rule for
/// who may touch it.
pub(crate) struct Shared {
    pub(crate) options: ServerOptions,
    /// A lane for each seat a client may hold.
    pub(crate) lanes: Box<[Lane]>,
    /// One for each join that may be waiting for the sim's answer at once.
    pub(crate) gates: Box<[Gate]>,
    /// Where edits and reads of the edited chunks wait for the sim.
    pub(crate) desk: Desk,
    pub(crate) jobs: Jobs,
    pub(crate) stats: Counters,
    stopping: AtomicBool,
    stopped: Notify,
}

impl Shared {
    fn new(options: &ServerOptions) -> Self {
        let capacity = &options.content.capacity;
        let answers = capacity.players as usize * capacity.answers_in_flight as usize;
        Self {
            options: *options,
            lanes: (0..capacity.players).map(|_| Lane::new(capacity)).collect(),
            gates: (0..capacity.pending_joins).map(|_| Gate::new()).collect(),
            desk: Desk::new(capacity.operator_requests as usize),
            jobs: Jobs::new(answers),
            stats: Counters::default(),
            stopping: AtomicBool::new(false),
            stopped: Notify::new(),
        }
    }

    /// The heap of a `Shared` made for `content`, and the `Arc` around it.
    fn bytes(content: &ServerContent) -> usize {
        let capacity = &content.capacity;
        let answers = capacity.players as usize * capacity.answers_in_flight as usize;
        2 * size_of::<usize>()
            + size_of::<Self>()
            + capacity.players as usize * Lane::bytes(capacity)
            + capacity.pending_joins as usize * size_of::<Gate>()
            + Desk::bytes(capacity.operator_requests as usize)
            + Jobs::bytes(answers)
    }

    pub(crate) fn is_stopping(&self) -> bool {
        self.stopping.load(Acquire)
    }

    /// Asks every thread and task to end.
    pub(crate) fn stop(&self) {
        self.stopping.store(true, Release);
        self.stopped.notify_waiters();
        self.jobs.wake_all();
    }

    /// Resolves once the server has been asked to stop.
    pub(crate) async fn stopped(&self) {
        loop {
            let notified = self.stopped.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.is_stopping() {
                return;
            }
            notified.await;
        }
    }
}

/// What the capacities allocate, before the threads that use it exist.
pub(crate) struct Block {
    pub(crate) shared: Arc<Shared>,
    pub(crate) sim: Sim,
    pub(crate) generators: Vec<Generator>,
}

impl Block {
    pub(crate) fn allocate(options: &ServerOptions) -> Self {
        let content = &options.content;
        Self {
            shared: Arc::new(Shared::new(options)),
            sim: Sim::new(content),
            generators: (0..content.world.generation_threads).map(|_| Generator::new()).collect(),
        }
    }

    /// The bytes `allocate` takes from the heap for `content`: a function of its capacities alone.
    pub(crate) fn bytes(content: &ServerContent) -> usize {
        Shared::bytes(content) + Sim::heap_bytes(content) + generators_bytes(&content.world)
    }
}

fn generators_bytes(world: &ServerWorldContent) -> usize {
    world.generation_threads as usize * (size_of::<Generator>() + Generator::heap_bytes())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use mork_core::announcement::MorkAnnouncement;
    use mork_core::content::Content;
    use mork_test_support::{CountingAllocator, thread_live_bytes};

    use super::*;

    #[global_allocator]
    static COUNTING: CountingAllocator = CountingAllocator;

    fn options(change: impl FnOnce(&mut ServerContent)) -> ServerOptions {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../content");
        let mut content = ServerContent::load(&folder).expect("the shipped content loads");
        change(&mut content);
        ServerOptions {
            listen: ([127, 0, 0, 1], 0).into(),
            content,
            link: None,
            stop_after_sessions: None,
            secret_seed: 0,
            announcement: MorkAnnouncement::of_this_build(&folder).expect("the shipped content announces"),
        }
    }

    /// What allocating the block takes from this thread's heap, which nothing else touches.
    fn allocated(options: &ServerOptions) -> usize {
        let before = thread_live_bytes();
        let block = Block::allocate(options);
        let taken = thread_live_bytes() - before;
        drop(block);
        usize::try_from(taken).expect("allocating takes bytes")
    }

    #[test]
    fn the_block_takes_exactly_the_bytes_its_capacities_declare() {
        let shipped = options(|_| {});
        assert_eq!(allocated(&shipped), Block::bytes(&shipped.content));
    }

    #[test]
    fn every_capacity_is_part_of_the_declared_bytes() {
        let small = options(|content| {
            content.capacity.players = 2;
            content.capacity.pending_joins = 3;
            content.capacity.input_ring = 5;
            content.capacity.outbox = 7;
            content.capacity.answers_in_flight = 4;
            content.capacity.operator_requests = 6;
            content.world.max_edited_chunks = 9;
            content.world.max_subscriptions = 11;
            content.world.generation_threads = 3;
        });
        assert_eq!(allocated(&small), Block::bytes(&small.content));
        assert!(Block::bytes(&small.content) < Block::bytes(&options(|_| {}).content));
    }
}
