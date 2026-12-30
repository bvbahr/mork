//! Squares of the map in fixed room (task/square-table): every slot is taken whole at load, for the most a
//! square of the content can hold, so no house and no door is ever left out, and a square is made into a
//! slot without allocating. The room is the heap's, or a piece of a client's block (task/client-squares).

use std::sync::RwLock;
use std::sync::atomic::{
    AtomicBool,
    Ordering::{Acquire, Release},
};

use super::{BuiltBuilding, FOOT_CACHE_SIZE, FootSlot, OutsideDoor, SquareView, place_buildings};
use crate::actors::arena::{Arena, Full};
use crate::world::buildings::CompiledPlan;
use crate::world::lent::{Filling, Lent};
use crate::world::map::{Builder, LinkRoad, List, MAX_LONE, Map, PAST_ROADS, Past, PastRoads, Square};
use crate::world::sim_thread;
use crate::world::square_tally::{self, Part};

/// The most of everything a square of a map's content can hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    pub buildings: usize,
    pub doors: usize,
}

impl Room {
    /// The room for `map`'s content: the settlement that may hold most, and a lone building on every plot, each
    /// with the plan of its kind that has most outside doors.
    #[must_use]
    pub fn of(map: &Map) -> Self {
        let plans = &map.buildings.plans;
        if plans.is_empty() {
            return Self { buildings: 0, doors: 0 };
        }
        let most_doors = |of: &mut dyn Iterator<Item = usize>| {
            of.filter_map(|plan| plans.get(plan)).map(CompiledPlan::most_entrances).max().unwrap_or(0)
        };
        let settlements = map.places.iter().flat_map(|places| &places.kinds).filter_map(|kind| kind.buildings.as_ref());
        let (mut buildings, mut doors) = (0, 0);
        for cfg in settlements {
            let drawn = &mut cfg.along_road.iter().chain(&cfg.plans).map(|&(plan, _)| plan);
            buildings = buildings.max(cfg.max_buildings);
            doors = doors.max(cfg.max_buildings * most_doors(drawn));
        }
        if let Some(lone) = map.lone.as_ref().filter(|lone| !lone.plans.is_empty()) {
            buildings += MAX_LONE;
            doors += MAX_LONE * most_doors(&mut lone.plans.iter().copied());
        }
        Self { buildings, doors }
    }

    /// The room a square with this room takes beside its slot.
    const fn piece_bytes(self) -> usize {
        Past::bytes(PAST_ROADS) + self.buildings * size_of::<BuiltBuilding>() + self.doors * size_of::<OutsideDoor>()
    }
}

/// What a thread makes squares with, one after another: the scratch of their lists and of their ground.
pub struct SquareMaker<'a> {
    builder: Builder,
    feet: Lent<'a, FootSlot>,
}

impl SquareMaker<'static> {
    /// One on the heap.
    #[must_use]
    pub fn new() -> Box<Self> {
        Box::new(Self { builder: Builder::new(), feet: Lent::heap(FOOT_CACHE_SIZE, None) })
    }
}

impl<'a> SquareMaker<'a> {
    /// The bytes [`SquareMaker::new`] takes from the heap.
    #[must_use]
    pub const fn bytes() -> usize {
        size_of::<Self>() + FOOT_CACHE_SIZE * size_of::<FootSlot>()
    }

    /// One in `arena`'s block.
    ///
    /// # Errors
    ///
    /// Where the block has no room for it.
    pub fn lay(arena: &Arena<'a>) -> Result<&'a mut Self, Full> {
        let one = arena.slice_with(1, || {
            let feet = Lent::Block(arena.slice(FOOT_CACHE_SIZE, None)?);
            Ok(Self { builder: Builder::new(), feet })
        })?;
        Ok(&mut one[0])
    }
}

/// A square in its room: the list, and of each of the other three rooms as much as counts.
struct Slot<'a> {
    /// The square that is whole here, where one is.
    of: Option<Square>,
    list: List,
    past: Lent<'a, LinkRoad>,
    past_len: usize,
    buildings: Lent<'a, BuiltBuilding>,
    building_len: usize,
    doors: Lent<'a, OutsideDoor>,
    door_len: usize,
}

impl<'a> Slot<'a> {
    fn empty(past: Lent<'a, LinkRoad>, buildings: Lent<'a, BuiltBuilding>, doors: Lent<'a, OutsideDoor>) -> Self {
        Self { of: None, list: List::new(), past, past_len: 0, buildings, building_len: 0, doors, door_len: 0 }
    }

    fn build(&mut self, square: Square, maker: &mut SquareMaker<'_>, map: &Map, seed: u64) {
        let mut past = Filling::new(&mut self.past, "no room left for a road past a square");
        maker.builder.build_with_past_into(map, seed, square, &mut self.list, &mut past);
        self.past_len = past.len();
        square_tally::part(Some(Part::Buildings));
        let mut buildings = Filling::new(&mut self.buildings, "no room left for a building of a square");
        let mut doors = Filling::new(&mut self.doors, "no room left for a door of a square");
        place_buildings(map, seed, &self.list, square, &mut maker.feet, &mut buildings, &mut doors);
        (self.building_len, self.door_len) = (buildings.len(), doors.len());
        square_tally::part(None);
    }

    fn view(&self) -> SquareView<'_> {
        SquareView {
            list: &self.list,
            past: PastRoads::new(&self.past[..self.past_len]),
            buildings: &self.buildings[..self.building_len],
            doors: &self.doors[..self.door_len],
        }
    }
}

struct Cell<'a> {
    /// The slot is to be written: no reader comes in, so the writer waits for those inside alone.
    closed: AtomicBool,
    slot: RwLock<Slot<'a>>,
}

impl<'a> Cell<'a> {
    fn new(slot: Slot<'a>) -> Self {
        Self { closed: AtomicBool::new(false), slot: RwLock::new(slot) }
    }
}

/// A fixed array of squares.
pub struct SquareSlots<'a> {
    slots: Lent<'a, Cell<'a>>,
}

impl SquareSlots<'static> {
    /// `slots` of them on the heap.
    #[must_use]
    pub fn new(slots: usize, room: Room) -> Self {
        let cell = || {
            Cell::new(Slot::empty(
                Lent::heap(PAST_ROADS, LinkRoad::NONE),
                Lent::heap(room.buildings, BuiltBuilding::empty()),
                Lent::heap(room.doors, OutsideDoor::EMPTY),
            ))
        };
        Self { slots: Lent::Heap((0..slots).map(|_| cell()).collect()) }
    }
}

impl<'a> SquareSlots<'a> {
    /// `slots` of them in `arena`'s block, their locks too.
    ///
    /// # Errors
    ///
    /// Where the block has no room for them.
    pub fn lay(arena: &Arena<'a>, slots: usize, room: Room) -> Result<Self, Full> {
        let cells = arena.slice_with(slots, || {
            Ok(Cell::new(Slot::empty(
                Lent::Block(arena.slice(PAST_ROADS, LinkRoad::NONE)?),
                Lent::Block(arena.slice(room.buildings, BuiltBuilding::empty())?),
                Lent::Block(arena.slice(room.doors, OutsideDoor::EMPTY)?),
            )))
        })?;
        Ok(Self { slots: Lent::Block(cells) })
    }

    /// The bytes [`SquareSlots::new`] takes from the heap.
    #[must_use]
    pub const fn bytes(slots: usize, room: Room) -> usize {
        slots * (size_of::<Cell<'a>>() + room.piece_bytes())
    }

    /// Gives up the square in `slot`, before whoever is to make the next one in it is told: from here no reader
    /// comes in, until that one is whole.
    pub fn close(&self, slot: usize) {
        self.slots[slot].closed.store(true, Release);
    }

    /// Takes a `close` back where no square is to be made after all: what the slot holds is still whole.
    pub fn open(&self, slot: usize) {
        self.slots[slot].closed.store(false, Release);
    }

    /// `f` of `square` as `slot` holds it. `None`, without waiting, where the slot holds another square or
    /// none, is closed or is being written.
    pub fn read<R>(&self, slot: usize, square: Square, f: impl FnOnce(SquareView<'_>) -> R) -> Option<R> {
        let cell = &self.slots[slot];
        let open = || !cell.closed.load(Acquire);
        if !open() {
            return None;
        }
        let held = cell.slot.try_read().ok()?;
        // Asked again with the lock held: a reader that found it open before the close does not go in.
        (open() && held.of == Some(square)).then(|| f(held.view()))
    }

    /// Makes `square` of `map` in `slot`, in place of what it held, waiting for whoever still reads that. Returns
    /// the nanoseconds it waited for them: 0, with no clock read, where nobody did.
    #[allow(
        clippy::disallowed_methods,
        clippy::disallowed_types,
        reason = "the clock is read for a count alone, and only where there is a wait"
    )]
    pub fn make(&self, slot: usize, square: Square, maker: &mut SquareMaker<'_>, map: &Map, seed: u64) -> u64 {
        sim_thread::check_maker();
        let cell = &self.slots[slot];
        let poisoned = "a panic aborts the process, so no lock is ever poisoned";
        let (mut held, waited_ns) = if let Ok(held) = cell.slot.try_write() {
            (held, 0)
        } else {
            // Not `clock`'s: a server does not start it.
            let begun = std::time::Instant::now();
            let held = cell.slot.write().expect(poisoned);
            (held, u64::try_from(begun.elapsed().as_nanos()).unwrap_or(u64::MAX))
        };
        held.of = None;
        held.build(square, maker, map, seed);
        held.of = Some(square);
        cell.closed.store(false, Release);
        waited_ns
    }
}

#[cfg(test)]
mod tests;
