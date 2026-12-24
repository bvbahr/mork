//! Slots the sim hands work to a worker thread in and takes it back from at the tick it is due
//! (D-NQZOY45L24TQMRQ7). The sim waits for one that is not done then, and says that it did, so that
//! what it sees at a tick never follows from how fast the worker is. The chunks' loads and the
//! squares of the map go this way, each with its own queue.

use std::sync::{Condvar, Mutex, MutexGuard};

use crate::lane::{Handoff, Phase};

/// What a slot carries, made with the slot and written over for each piece of work.
pub(crate) trait Cargo {
    /// The bytes `empty` takes from the heap.
    const HEAP_BYTES: usize;

    fn empty() -> Self;
}

struct Slot<T> {
    handoff: Handoff,
    cargo: Mutex<T>,
    /// Told, under `cargo`, when the worker is done, for a sim that waits on it.
    done: Condvar,
}

/// The phase says whose a slot is, so the lock around its cargo is taken by one side at a time, but
/// for the sim that waits on a worker that has not finished, which sleeps on it.
pub(crate) struct Handover<T> {
    slots: Box<[Slot<T>]>,
    #[cfg(test)]
    waiter: Waiter,
}

/// How the work a test hands over gets done.
#[cfg(test)]
#[derive(Clone, Copy)]
pub(crate) enum Building {
    /// On the test's thread, as soon as the test sees it handed over, so long before it is due.
    Promptly,
    /// On a worker thread only once the sim is already waiting for the slot, so all work due
    /// during the run is late, without relying on sleeps.
    Behind,
}

#[cfg(test)]
struct StopWaiting<'a>(&'a Waiter);

#[cfg(test)]
impl Drop for StopWaiting<'_> {
    fn drop(&mut self) {
        self.0.lock().stopped = true;
        self.0.changed.notify_all();
    }
}

#[cfg(test)]
struct Waiter {
    state: Mutex<WaitState>,
    changed: Condvar,
}

#[cfg(test)]
struct WaitState {
    waiting: Option<usize>,
    stopped: bool,
}

#[cfg(test)]
impl Waiter {
    fn lock(&self) -> MutexGuard<'_, WaitState> {
        self.state.lock().expect("a panic aborts the process, so no lock is ever poisoned")
    }
}

impl<T: Cargo> Handover<T> {
    pub(crate) fn new(slots: usize) -> Self {
        let slot = || Slot { handoff: Handoff::new(), cargo: Mutex::new(T::empty()), done: Condvar::new() };
        Self {
            slots: (0..slots).map(|_| slot()).collect(),
            #[cfg(test)]
            waiter: Waiter { state: Mutex::new(WaitState { waiting: None, stopped: false }), changed: Condvar::new() },
        }
    }

    /// The bytes `slots` slots allocate.
    pub(crate) const fn bytes(slots: usize) -> usize {
        slots * (size_of::<Slot<T>>() + T::HEAP_BYTES)
    }

    /// The cargo of `slot`, for the side whose the slot is.
    pub(crate) fn lock(&self, slot: usize) -> MutexGuard<'_, T> {
        self.slots[slot].cargo.lock().expect("a panic aborts the process, so no lock is ever poisoned")
    }

    /// Sim: gives the slot to the worker, which its queue is told of next.
    pub(crate) fn hand(&self, slot: usize) {
        self.slots[slot].handoff.pass_to(Phase::Queued);
    }

    /// Worker: does the slot's work and gives the slot back.
    pub(crate) fn work(&self, slot: usize, work: impl FnOnce(&mut T)) {
        let mut cargo = self.lock(slot);
        work(&mut cargo);
        // Under the lock the sim waits on, so that it is either not yet checking or already asleep.
        self.slots[slot].handoff.pass_to(Phase::Done);
        self.slots[slot].done.notify_all();
    }

    /// Sim: blocks until the worker is done with the slot, and returns whether it had to wait.
    pub(crate) fn wait(&self, slot: usize) -> bool {
        let handoff = &self.slots[slot].handoff;
        if handoff.phase() == Phase::Done {
            return false;
        }
        let mut cargo = self.lock(slot);
        #[cfg(test)]
        self.note_waiting(slot);
        while handoff.phase() != Phase::Done {
            cargo = self.slots[slot].done.wait(cargo).expect("a panic aborts the process, so no lock is ever poisoned");
        }
        true
    }

    /// Sim: the slot is free for other work.
    pub(crate) fn free(&self, slot: usize) {
        self.slots[slot].handoff.pass_to(Phase::Free);
    }

    #[cfg(test)]
    fn note_waiting(&self, slot: usize) {
        self.waiter.lock().waiting = Some(slot);
        self.waiter.changed.notify_all();
    }

    /// Test worker: waits for the sim to block in `wait`, returning the slot it waits on, or `None`
    /// once the test ends.
    #[cfg(test)]
    fn next_waited(&self) -> Option<usize> {
        let mut state = self.waiter.lock();
        loop {
            if let Some(slot) = state.waiting.take() {
                return Some(slot);
            }
            if state.stopped {
                return None;
            }
            state = self.waiter.changed.wait(state).expect("a panic aborts the process, so no lock is ever poisoned");
        }
    }

    /// Runs `run` with slots worked as `building` says, by a worker that `worker` makes:
    /// `Building::Behind` spawns a scoped thread that works each slot the sim waits on (stopped on
    /// scope exit), while `Building::Promptly` works a slot on the caller's thread when `run`
    /// invokes its callback with it.
    #[cfg(test)]
    pub(crate) fn with_worker<R, W: FnMut(usize)>(
        &self,
        building: Building,
        worker: impl Fn() -> W + Sync,
        run: impl FnOnce(&mut dyn FnMut(usize)) -> R,
    ) -> R
    where
        T: Send,
    {
        std::thread::scope(|scope| {
            if matches!(building, Building::Behind) {
                scope.spawn(|| {
                    let mut work = worker();
                    while let Some(slot) = self.next_waited() {
                        work(slot);
                    }
                });
            }
            let _stop = StopWaiting(&self.waiter);
            let mut work = worker();
            let mut on_handed = |slot: usize| {
                if matches!(building, Building::Promptly) {
                    work(slot);
                }
            };
            run(&mut on_handed)
        })
    }
}
