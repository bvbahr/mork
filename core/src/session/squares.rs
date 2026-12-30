//! The room a session on new ground has for the map's squares (task/client-squares): the slots, the one maker,
//! what a square is made from, and each slot's making as a task. It lies last in the core's part of the block,
//! past the grounds, and a session on old ground has none of it.

use std::sync::atomic::{AtomicI64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use super::{ApiSide, Handoff, MorkSessionSpec, Outcome, Session, Task, Ticket, WorkerSide};
use crate::actors::arena::{Arena, Full};
use crate::world::buildings::trim::TrimLibrary;
use crate::world::ground::{Room, SquareMaker, SquareSlots};
use crate::world::map::{Map, Square};

/// The slots of a session on new ground: a view touches two squares a side at most, and no two of those share
/// the parity `square_slot` goes by.
pub const SQUARE_SLOTS: u32 = 4;

/// The slot `square` is held in.
#[must_use]
pub fn square_slot(square: Square) -> usize {
    usize::from(square[0].rem_euclid(2) == 1) + 2 * usize::from(square[1].rem_euclid(2) == 1)
}

impl MorkSessionSpec {
    /// The spec with room for the squares of `map`, which new ground has; with none for `None`, old ground.
    #[must_use]
    pub fn with_squares_of(self, map: Option<&Map>) -> Self {
        let (squares, room) = map.map_or((0, Room { buildings: 0, doors: 0 }), |map| (SQUARE_SLOTS, Room::of(map)));
        let count = |of: usize| u32::try_from(of).unwrap_or(u32::MAX);
        Self { squares, square_buildings: count(room.buildings), square_doors: count(room.doors), ..self }
    }
}

/// What the squares of a session are made from, and what the buildings in them wear.
#[derive(Clone)]
pub struct SquareSource {
    pub map: Arc<Map>,
    /// Compiled of `map`'s own buildings, or empty.
    pub trim: Arc<TrimLibrary>,
    pub seed: u64,
}

#[repr(C, align(64))]
pub(super) struct SquareHeader {
    pub(super) ticket: Ticket,
    at: [AtomicI64; 2],
}

impl SquareHeader {
    fn square(&self) -> Square {
        self.at.each_ref().map(|axis| axis.load(Relaxed))
    }
}

pub(super) struct SquareRoom<'a> {
    slots: SquareSlots<'a>,
    /// Held for the whole of a making. `request_square` keeps one out at a time, so nobody waits for it.
    maker: Mutex<&'a mut SquareMaker<'a>>,
    source: Mutex<Option<SquareSource>>,
    pub(super) jobs: [SquareHeader; SQUARE_SLOTS as usize],
    /// The makings a worker has begun, for tests that hold one.
    #[cfg(test)]
    begun: std::sync::atomic::AtomicU32,
}

impl<'a> SquareRoom<'a> {
    /// The room of `spec` in `arena`; nothing for a spec with no squares.
    fn lay(arena: &Arena<'a>, spec: &MorkSessionSpec) -> Result<(), Full> {
        if spec.squares == 0 {
            return Ok(());
        }
        let room = Room { buildings: spec.square_buildings as usize, doors: spec.square_doors as usize };
        // The record itself first, so that it is found at the region's start; its parts follow it.
        arena.slice_with(1, || {
            Ok(SquareRoom {
                slots: SquareSlots::lay(arena, spec.squares as usize, room)?,
                maker: Mutex::new(SquareMaker::lay(arena)?),
                source: Mutex::new(None),
                jobs: std::array::from_fn(|_| SquareHeader {
                    ticket: Ticket::free(),
                    at: [AtomicI64::new(0), AtomicI64::new(0)],
                }),
                #[cfg(test)]
                begun: std::sync::atomic::AtomicU32::new(0),
            })
        })?;
        Ok(())
    }

    /// The bytes `lay` takes of a block, at the block alignment; `None` where `spec`'s cannot be sized.
    pub(super) fn bytes(spec: &MorkSessionSpec) -> Option<usize> {
        Arena::measure(|arena| SquareRoom::lay(arena, spec)).ok()
    }
}

impl SquareRoom<'static> {
    /// Lays the room of `spec` in the `len` bytes at `at`.
    ///
    /// # Safety
    /// The bytes are the session block's own, at the block alignment, and stay so while the session lives.
    pub(super) unsafe fn fill(at: *mut u8, len: usize, spec: &MorkSessionSpec) {
        // SAFETY: from the caller.
        let arena = unsafe { Arena::fill(at, len) }.expect("a region at the block alignment");
        SquareRoom::lay(&arena, spec).expect("the layout measured the squares");
    }
}

impl Session {
    #[allow(clippy::cast_ptr_alignment)] // the grounds end where a region at the block alignment may begin
    pub(super) fn square_room(&self) -> Option<&SquareRoom<'static>> {
        let start = self.layout.grounds_offset + self.slots as usize * self.layout.ground_stride;
        // SAFETY: where the block reaches past its grounds, init laid a `SquareRoom` there.
        (self.layout.total > start).then(|| unsafe { &*self.base.add(start).cast::<SquareRoom<'static>>() })
    }

    /// The session's squares; `None` on old ground.
    #[must_use]
    pub fn squares(&self) -> Option<&SquareSlots<'static>> {
        Some(&self.square_room()?.slots)
    }

    /// What the squares are made from, once `ApiSide::attach_squares` has said it.
    #[must_use]
    pub fn square_source(&self) -> Option<SquareSource> {
        self.square_room()?.source.lock().expect("a panic aborts, so the lock is never poisoned").clone()
    }

    /// The square the slot's making was last asked for.
    #[must_use]
    pub fn square_job(&self, slot: u32) -> Square {
        self.square_room().expect("a making has room").jobs[slot as usize].square()
    }
}

impl Ticket {
    /// Whether no task has claimed it.
    fn is_free(&self) -> bool {
        self.handoff.load(Relaxed) == Handoff::Free as u32
    }
}

impl ApiSide {
    /// Says what the session's squares are made from, before the first is asked for.
    pub fn attach_squares(&self, source: SquareSource) {
        if let Some(room) = self.square_room() {
            *room.source.lock().expect("a panic aborts, so the lock is never poisoned") = Some(source);
        }
    }

    /// Lets the source go, once no worker holds the session.
    pub fn detach_squares(&self) {
        if let Some(room) = self.square_room() {
            *room.source.lock().expect("a panic aborts, so the lock is never poisoned") = None;
        }
    }

    /// Claims the slot's making of `square`; false while any slot's is out, as there is one maker.
    pub fn request_square(&self, slot: u32, square: Square, now_ns: u64) -> bool {
        let Some(room) = self.square_room() else { return false };
        if !room.jobs.iter().all(|job| job.ticket.is_free()) {
            return false;
        }
        self.request(Task::Square(slot), now_ns, || {
            for (cell, axis) in room.jobs[slot as usize].at.iter().zip(square) {
                cell.store(axis, Relaxed);
            }
        })
    }
}

impl WorkerSide<'_> {
    /// Makes the square the task's slot is asked for, with the session's one maker.
    ///
    /// # Panics
    /// If the task is no `Task::Square`.
    #[must_use]
    pub fn make_square(&self) -> Outcome {
        let Task::Square(slot) = self.task else { unreachable!("only a square's task makes one") };
        let Some(room) = self.session.square_room() else { return Outcome::Failed };
        #[cfg(test)]
        room.begun.fetch_add(1, Relaxed);
        let Some(source) = self.session.square_source() else { return Outcome::Failed };
        let square = room.jobs[slot as usize].square();
        // `lock`, not `try_lock`: a task submitted twice must not report a failure while the other still writes.
        let mut maker = room.maker.lock().expect("a panic aborts, so the lock is never poisoned");
        room.slots.make(slot as usize, square, &mut maker, &source.map, source.seed);
        Outcome::Built
    }
}

#[cfg(test)]
impl ApiSide {
    pub(crate) fn makers_begun(&self) -> u32 {
        self.square_room().map_or(0, |room| room.begun.load(Relaxed))
    }

    /// Holds a worker that has begun a square where it asks what to make it from, until the guard is let go.
    ///
    /// # Safety
    /// The session's block outlives the guard.
    #[allow(unsafe_code)]
    pub(crate) unsafe fn hold_the_makers(&self) -> std::sync::MutexGuard<'static, Option<SquareSource>> {
        // SAFETY: from the caller.
        let room = unsafe { self.session.as_ref() }.square_room().expect("new ground");
        room.source.lock().expect("a panic aborts, so the lock is never poisoned")
    }

    /// Makes `square` in its slot on this thread, as a worker would.
    #[allow(unsafe_code)]
    pub(crate) fn make_square_here(&self, square: Square) {
        use super::SlotState;

        let slot = u32::try_from(square_slot(square)).expect("four slots");
        self.squares().expect("new ground").close(slot as usize);
        assert!(self.request_square(slot, square, 0), "no making is out");
        let task = Task::Square(slot);
        // SAFETY: claimed just now and submitted to no pool, so it is this thread's.
        let side = unsafe { self.worker_side(task) };
        let outcome = side.make_square();
        side.finish(outcome);
        self.delivered(task);
        assert_eq!(self.state(task), SlotState::Ready, "the square is made");
        assert!(self.release(task));
    }
}
