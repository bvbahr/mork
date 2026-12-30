//! The squares of the map the server makes (task/square-table): the table the sim owns (`table`), the
//! slots of fixed room they are written in whole, and the [`MAKERS`] threads that write them. Every new (faceted)
//! ground has all of it, a map without places too, whose squares are bare; main's ground has none. The sim's
//! thread reads them through the chunk store, which is told which are there, and the generation threads by the
//! slot a client's answer names; who comes back waits at the gate until theirs are. Before the first tick the
//! starting thread makes the first of them.

mod table;

use std::collections::VecDeque;
use std::io;
#[cfg(test)]
use std::sync::OnceLock;
#[cfg(test)]
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;
#[allow(clippy::disallowed_types, reason = "the clock is read for the counts alone")]
use std::time::Instant;

use mork_core::content::ServerConfig;
use mork_core::world::ground::{Room, SquareMaker, SquareSlots, SquareView};
use mork_core::world::map::{Map, Square};
use mork_core::world::sim_thread;

use crate::block::Shared;
#[cfg(test)]
use crate::handover::Building;
use crate::handover::{Cargo, Handover};
use crate::stages::{SquareTick, TakenSquare};
use crate::stats::Counters;
use crate::threads;

pub(crate) use table::{
    Asker, FAR_READ_M, IN_FLIGHT, MAKERS, MOB_ASK_M, PLAYER_MARGIN_M, Table, check, mob_squares, slots_of,
    spawn_squares,
};
#[cfg(test)]
pub(crate) use table::{Held, K};

/// What the squares' threads make squares with, one each.
pub(crate) type Makers = [Box<SquareMaker<'static>>; MAKERS];

/// What a square's slot carries.
#[allow(clippy::disallowed_types, reason = "the clock is read for the counts alone")]
pub(crate) struct Listed {
    square: Square,
    /// When the square was handed out, and when a worker took it up and was done with it: read for
    /// the counts alone.
    handed: Option<Instant>,
    began: Option<Instant>,
    done: Option<Instant>,
    /// How long the worker waited for whoever still read what the slot held, for the counts alone.
    reader_wait_ns: u64,
}

impl Cargo for Listed {
    const HEAP_BYTES: usize = 0;

    fn empty() -> Self {
        Self { square: [0; 2], handed: None, began: None, done: None, reader_wait_ns: 0 }
    }
}

/// The squares' part of the shared block: a slot for each square the table can hold, with what is handed
/// over beside it, and the slots handed to the workers that none has taken up.
pub(crate) struct Squares {
    lists: Handover<Listed>,
    /// By the table's slot. Only the worker that took a slot up writes it.
    slots: Arc<SquareSlots<'static>>,
    queue: Mutex<VecDeque<usize>>,
    handed: Condvar,
    /// The allocations `take_in`, `ask` and `build` have made, on whichever thread ran them.
    #[cfg(test)]
    pub(crate) allocated: AtomicU64,
    #[cfg(test)]
    probe: Probe,
}

/// Where a test sees the workers, and holds them.
#[cfg(test)]
#[derive(Default)]
struct Probe {
    /// Called by a worker with the square it has taken up, before it makes it.
    taken_up: OnceLock<Box<dyn Fn(Square) + Send + Sync>>,
    /// The workers that wait for a square, written under the queue's lock, and told of under it.
    idle: AtomicUsize,
    idled: Condvar,
}

/// Adds to `into` what its thread allocates while it lives.
#[cfg(test)]
struct Counted<'a> {
    into: &'a AtomicU64,
    before: u64,
}

#[cfg(test)]
impl<'a> Counted<'a> {
    fn on(into: &'a AtomicU64) -> Self {
        Self { into, before: mork_test_support::thread_allocations() }
    }
}

#[cfg(test)]
impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.into.fetch_add(mork_test_support::thread_allocations() - self.before, Relaxed);
    }
}

#[allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the clock is read for the counts alone: nothing the sim does depends on it"
)]
impl Squares {
    pub(crate) fn new(content: &ServerConfig, map: &Map) -> Self {
        let slots = table::slots_of(content);
        Self {
            lists: Handover::new(slots),
            slots: Arc::new(SquareSlots::new(slots, Room::of(map))),
            queue: Mutex::new(VecDeque::with_capacity(IN_FLIGHT)),
            handed: Condvar::new(),
            #[cfg(test)]
            allocated: AtomicU64::new(0),
            #[cfg(test)]
            probe: Probe::default(),
        }
    }

    /// The bytes `new` takes from the heap for `content` and `map`.
    pub(crate) fn bytes(content: &ServerConfig, map: &Map) -> usize {
        let slots = table::slots_of(content);
        // The slots are shared with the chunk store that reads them, behind an `Arc`'s two counts.
        let shared = 2 * size_of::<usize>() + size_of::<SquareSlots>();
        Handover::<Listed>::bytes(slots)
            + shared
            + SquareSlots::bytes(slots, Room::of(map))
            + IN_FLIGHT * size_of::<usize>()
    }

    /// The slots, for the chunk store that reads them.
    pub(crate) fn slots(&self) -> Arc<SquareSlots<'static>> {
        Arc::clone(&self.slots)
    }

    /// A thread that answers a client: `f` of `square` as `slot` holds it (`SquareSlots::read`).
    pub(crate) fn read<R>(&self, slot: usize, square: Square, f: impl FnOnce(SquareView<'_>) -> R) -> Option<R> {
        self.slots.read(slot, square, f)
    }

    /// The starting thread, before the squares' own thread runs: makes `square` in `slot`.
    pub(crate) fn make_at_start(
        &self,
        slot: usize,
        square: Square,
        maker: &mut SquareMaker<'static>,
        map: &Map,
        seed: u64,
    ) {
        self.slots.make(slot, square, maker, map, seed);
    }

    fn queue(&self) -> MutexGuard<'_, VecDeque<usize>> {
        self.queue.lock().expect("a panic aborts the process, so no lock is ever poisoned")
    }

    /// Sim: takes in the squares that are due at `tick`, waiting for a worker where it is not done.
    pub(crate) fn take_in(&self, table: &mut Table, tick: u64, stats: &Counters, record: &mut SquareTick) {
        #[cfg(test)]
        let _counted = Counted::on(&self.allocated);
        for taken in &mut record.taken {
            let Some(due) = table.take_due(tick) else { break };
            let before = Instant::now();
            let waited = self.lists.wait(due.slot);
            if waited {
                stats.square_overrun(before.elapsed());
            }
            let listed = self.lists.lock(due.slot);
            let since = |then: Option<Instant>| {
                listed.done.zip(then).map_or(Duration::ZERO, |(done, then)| done.saturating_duration_since(then))
            };
            let (done_after, took) = (since(listed.handed), since(listed.began));
            *taken = Some(TakenSquare { square: due.square, done_after, took, waited, wanted: due.wanted });
            stats.square_reader_waited(listed.reader_wait_ns);
            drop(listed);
            self.lists.free(due.slot);
            stats.square_made(due.wanted, due.player_waited);
        }
    }

    /// Sim: settles who asks at `tick`, then hands the workers one square where the pace allows it.
    pub(crate) fn ask(
        &self,
        table: &mut Table,
        tick: u64,
        askers: impl Iterator<Item = Asker>,
        stats: &Counters,
        record: &mut SquareTick,
    ) {
        #[cfg(test)]
        let _counted = Counted::on(&self.allocated);
        table.settle(tick, askers);
        if let Some((slot, square)) = table.hand_out(tick) {
            self.hand(slot, square);
            record.handed = Some(square);
        }
        record.waiting = table.waiting();
        record.wanted = table.wanted();
        stats.squares_held(table.waiting(), table.there());
    }

    /// Sim: hands `square`, to be made in `slot`, to whichever worker takes it up first. One that waits is
    /// woken, and one that is busy looks at the queue before it waits.
    fn hand(&self, slot: usize, square: Square) {
        let mut listed = self.lists.lock(slot);
        (listed.square, listed.handed) = (square, Some(Instant::now()));
        drop(listed);
        self.lists.hand(slot);
        // What the slot held is given up: whoever still reads it is the last the worker waits for.
        self.slots.close(slot);
        let mut queue = self.queue();
        assert!(queue.len() < IN_FLIGHT, "the pace bounds what is being built");
        queue.push_back(slot);
        drop(queue);
        self.handed.notify_one();
    }

    /// Worker: makes the square of the slot and gives the slot back.
    fn build(&self, slot: usize, maker: &mut SquareMaker<'static>, map: &Map, seed: u64) {
        sim_thread::check_maker();
        #[cfg(test)]
        let _counted = Counted::on(&self.allocated);
        self.lists.work(slot, |listed| {
            listed.began = Some(Instant::now());
            #[cfg(test)]
            if let Some(taken_up) = self.probe.taken_up.get() {
                taken_up(listed.square);
            }
            listed.reader_wait_ns = self.slots.make(slot, listed.square, maker, map, seed);
            listed.done = Some(Instant::now());
        });
    }

    /// The next slot to make, waiting for one until the server stops.
    fn next(&self, shared: &Shared) -> Option<usize> {
        let mut queue = self.queue();
        loop {
            // What was handed out is made even while stopping: the sim may be waiting for it.
            if let Some(slot) = queue.pop_front() {
                return Some(slot);
            }
            if shared.is_stopping() {
                return None;
            }
            #[cfg(test)]
            {
                self.probe.idle.fetch_add(1, Relaxed);
                self.probe.idled.notify_all();
            }
            queue = self.handed.wait(queue).expect("a panic aborts the process, so no lock is ever poisoned");
            #[cfg(test)]
            self.probe.idle.fetch_sub(1, Relaxed);
        }
    }

    /// Makes what was handed out on the caller's thread, for a rig that runs the sim without the squares'
    /// threads.
    #[cfg(any(test, feature = "test-hooks"))]
    pub(crate) fn make_handed(&self, map: &Map, seed: u64) {
        while let Some(slot) = self.pop() {
            self.build(slot, &mut SquareMaker::new(), map, seed);
        }
    }

    /// The next slot handed out and not taken up, without waiting. The queue is free again on return.
    #[cfg(any(test, feature = "test-hooks"))]
    fn pop(&self) -> Option<usize> {
        self.queue().pop_front()
    }

    /// Ends every worker's wait, once the server is stopping.
    pub(crate) fn wake(&self) {
        drop(self.queue());
        self.handed.notify_all();
    }

    /// Runs `run` with squares made as `building` says (`Handover::with_worker`): `run` calls what it is
    /// given after each tick, which under `Building::Promptly` makes what that tick handed out.
    #[cfg(test)]
    pub(crate) fn with_builder<R>(
        &self,
        building: Building,
        map: &Map,
        seed: u64,
        run: impl FnOnce(&mut dyn FnMut()) -> R,
    ) -> R {
        let worker = || {
            let mut maker = SquareMaker::new();
            move |slot| self.build(slot, &mut maker, map, seed)
        };
        self.lists.with_worker(building, worker, |work| {
            let mut after_tick = || {
                while let Some(slot) = self.pop() {
                    work(slot);
                }
            };
            run(&mut after_tick)
        })
    }
}

/// Starts a squares' thread for each of `makers`, numbered as the generation's are, and adds them to `running`.
pub(crate) fn start(shared: &Arc<Shared>, makers: Makers, running: &mut Vec<JoinHandle<()>>) -> io::Result<()> {
    for (at, maker) in makers.into_iter().enumerate() {
        let shared = shared.clone();
        let thread = thread::Builder::new().name(format!("{}-{at}", threads::SQUARES));
        running.push(thread.spawn(move || work(&shared, maker))?);
    }
    Ok(())
}

/// A squares' thread's whole life, with what it makes squares with, made for it with the block.
fn work(shared: &Shared, mut maker: Box<SquareMaker<'static>>) {
    let (Some(squares), Some(map)) = (&shared.square_table, &shared.options.map) else { return };
    let seed = shared.options.content.world.terrain_seed;
    while let Some(slot) = squares.next(shared) {
        squares.build(slot, &mut maker, map, seed);
    }
}

#[cfg(test)]
mod tests;
