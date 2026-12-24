//! The squares of the map the server makes (task/square-table): the table the sim owns (`table`), the
//! slots their lists are written in, and the one thread that writes them. Only a content whose map has
//! places has any of it. Nobody reads a list yet.

mod table;

use std::collections::VecDeque;
#[cfg(test)]
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Duration;
#[allow(clippy::disallowed_types, reason = "the clock is read for the counts alone")]
use std::time::Instant;

use mork_core::content::ServerConfig;
use mork_core::world::map::{Builder, List, Map, Square};

use crate::block::Shared;
#[cfg(test)]
use crate::handover::Building;
use crate::handover::{Cargo, Handover};
use crate::stages::{SquareTick, TakenSquare};
use crate::stats::Counters;

#[cfg(test)]
pub(crate) use table::Held;
pub(crate) use table::{Asker, IN_FLIGHT, Table, check};

/// What a square's slot carries.
#[allow(clippy::disallowed_types, reason = "the clock is read for the counts alone")]
pub(crate) struct Listed {
    square: Square,
    list: List,
    /// When the square was handed out, and when the worker took it up and was done with it: read for
    /// the counts alone.
    handed: Option<Instant>,
    began: Option<Instant>,
    done: Option<Instant>,
}

impl Cargo for Listed {
    const HEAP_BYTES: usize = 0;

    fn empty() -> Self {
        Self { square: [0; 2], list: List::new(), handed: None, began: None, done: None }
    }
}

/// The squares' part of the shared block: a slot for each square the table can hold, and the slots
/// handed to the worker that it has not taken up.
pub(crate) struct Squares {
    lists: Handover<Listed>,
    queue: Mutex<VecDeque<usize>>,
    handed: Condvar,
    /// The allocations `take_in`, `ask` and `build` have made, on whichever thread ran them.
    #[cfg(test)]
    pub(crate) allocated: AtomicU64,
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

/// Whether `map` is one the server makes squares of: one without places has no square to ask for.
pub(crate) fn mapped(map: Option<&Map>) -> bool {
    map.is_some_and(|map| map.places.is_some())
}

#[allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the clock is read for the counts alone: nothing the sim does depends on it"
)]
impl Squares {
    pub(crate) fn new(content: &ServerConfig) -> Self {
        Self {
            lists: Handover::new(table::slots(content.capacity.actors as usize)),
            queue: Mutex::new(VecDeque::with_capacity(IN_FLIGHT)),
            handed: Condvar::new(),
            #[cfg(test)]
            allocated: AtomicU64::new(0),
        }
    }

    /// The bytes `new` takes from the heap for `content`.
    pub(crate) const fn bytes(content: &ServerConfig) -> usize {
        Handover::<Listed>::bytes(table::slots(content.capacity.actors as usize)) + IN_FLIGHT * size_of::<usize>()
    }

    fn queue(&self) -> MutexGuard<'_, VecDeque<usize>> {
        self.queue.lock().expect("a panic aborts the process, so no lock is ever poisoned")
    }

    /// Sim: takes in the squares that are due at `tick`, waiting for the worker where it is not done.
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
            drop(listed);
            self.lists.free(due.slot);
            stats.square_made(due.wanted, due.player_waited);
        }
    }

    /// Sim: settles who asks at `tick`, then hands the worker one square where the pace allows it.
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
            let mut listed = self.lists.lock(slot);
            (listed.square, listed.handed) = (square, Some(Instant::now()));
            drop(listed);
            self.lists.hand(slot);
            let mut queue = self.queue();
            assert!(queue.len() < IN_FLIGHT, "the pace bounds what is being built");
            queue.push_back(slot);
            drop(queue);
            self.handed.notify_one();
            record.handed = Some(square);
        }
        record.waiting = table.waiting();
        record.wanted = table.wanted();
        stats.squares_held(table.waiting(), table.there());
    }

    /// Worker: makes the square of the slot and gives the slot back.
    fn build(&self, slot: usize, builder: &mut Builder, map: &Map, seed: u64) {
        #[cfg(test)]
        let _counted = Counted::on(&self.allocated);
        self.lists.work(slot, |listed| {
            listed.began = Some(Instant::now());
            builder.build(map, seed, listed.square, &mut listed.list);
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
            queue = self.handed.wait(queue).expect("a panic aborts the process, so no lock is ever poisoned");
        }
    }

    /// Makes what was handed out on the caller's thread, for a rig that runs the sim without the squares'
    /// thread.
    #[cfg(test)]
    pub(crate) fn make_handed(&self, map: &Map, seed: u64) {
        while let Some(slot) = self.pop() {
            self.build(slot, &mut Box::new(Builder::new()), map, seed);
        }
    }

    /// The next slot handed out and not taken up, without waiting. The queue is free again on return.
    #[cfg(test)]
    fn pop(&self) -> Option<usize> {
        self.queue().pop_front()
    }

    /// Ends the worker's wait, once the server is stopping.
    pub(crate) fn wake(&self) {
        drop(self.queue());
        self.handed.notify_all();
    }

    /// The square and the list in `slot`, which the worker is not writing.
    #[cfg(test)]
    pub(crate) fn listed(&self, slot: usize) -> (Square, List) {
        let listed = self.lists.lock(slot);
        (listed.square, listed.list)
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
            let mut builder = Box::new(Builder::new());
            move |slot| self.build(slot, &mut builder, map, seed)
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

/// The squares' thread's whole life, with the builder made for it with the block.
pub(crate) fn work(shared: &Shared, mut builder: Box<Builder>) {
    let (Some(squares), Some(map)) = (&shared.squares, &shared.options.map) else { return };
    let seed = shared.options.content.world.terrain_seed;
    while let Some(slot) = squares.next(shared) {
        squares.build(slot, &mut builder, map, seed);
    }
}
