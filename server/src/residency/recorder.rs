//! What residency sent for and what each player's step found, tick by tick, for the bench of fast players
//! (`server/tests/world/driver_halts.rs`). Compiled only under `test-hooks`, as are its calls, so shipped server
//! binaries carry none of it, and nothing is kept until [`start`] asks, so a test that counts the sim's
//! allocations sees none. It is process-wide: one bench runs at a time, with one server.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard};

use mork_core::actors::position::MorkPosition;
use mork_core::world::ChunkPos;
use mork_core::world::map::square_of;
use mork_core::world::store::ChunkStore;

use super::{LoadTarget, Residency, STEP_REACH, around};

/// Why a chunk a player's step waits for is not held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The square of the map it is made of is not there.
    NoSquare,
    /// It is with the generation threads, held from tick `due`.
    Sent { due: u64 },
    /// Nothing has been sent for: the tick's loads went to others, or there was no slot for it.
    Unsent,
}

#[derive(Clone, Copy, Debug)]
pub enum Event {
    /// Residency sent for the chunk, or for the column whose key `pos` is, on behalf of the player of `seat`.
    Sent { tick: u64, seat: usize, pos: ChunkPos, column: bool },
    /// The player of `seat` was to step from `position`, and `waited` where the server did not step it.
    Step { tick: u64, seat: usize, position: MorkPosition, waited: bool },
    /// A chunk of those round that player that was not held, whether or not the step waited for it.
    Missing { tick: u64, seat: usize, pos: ChunkPos, why: Why },
}

/// What was kept since [`start`].
#[derive(Default)]
pub struct Record {
    pub events: Vec<Event>,
    /// The events there was no room for. Who judges the record has to see none.
    pub dropped: u64,
}

static ON: AtomicBool = AtomicBool::new(false);
static RECORD: Mutex<Record> = Mutex::new(Record { events: Vec::new(), dropped: 0 });

fn record() -> MutexGuard<'static, Record> {
    RECORD.lock().expect("a panic aborts the process, so no lock is ever poisoned")
}

/// Keeps what happens from now on, with room for `events`, all allocated here.
pub fn start(events: usize) {
    *record() = Record { events: Vec::with_capacity(events), dropped: 0 };
    ON.store(true, Relaxed);
}

/// Ends the keeping and gives what was kept.
pub fn take() -> Record {
    ON.store(false, Relaxed);
    std::mem::take(&mut record())
}

fn keep(event: Event) {
    let mut record = record();
    if record.events.len() < record.events.capacity() {
        record.events.push(event);
    } else {
        record.dropped += 1;
    }
}

pub(super) fn sent(tick: u64, seat: usize, pos: ChunkPos, column: bool) {
    if ON.load(Relaxed) {
        keep(Event::Sent { tick, seat, pos, column });
    }
}

impl Residency {
    /// Notes the step the player of `seat` is to take at `tick` from `position`, whether it `waited`, and which of the
    /// chunks round it are not held.
    pub(crate) fn record_step(
        &self,
        tick: u64,
        seat: usize,
        position: &MorkPosition,
        waited: bool,
        store: &ChunkStore,
    ) {
        if !ON.load(Relaxed) {
            return;
        }
        let [x, y, z] = position.chunk;
        let centre = ChunkPos::new(x, y, z);
        keep(Event::Step { tick, seat, position: *position, waited });
        for pos in around(centre, (STEP_REACH, STEP_REACH)) {
            if !pos.in_world() || self.index.get(pos).is_some() {
                continue;
            }
            let pending =
                self.pending.iter().flatten().find(|load| !load.void && load.target == LoadTarget::Chunk(pos));
            let why = match pending {
                _ if !store.square_there(square_of(pos)) => Why::NoSquare,
                Some(load) => Why::Sent { due: load.due },
                None => Why::Unsent,
            };
            keep(Event::Missing { tick, seat, pos, why });
        }
    }
}
