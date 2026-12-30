use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use mork_test_support::thread_allocations;

use super::*;
use crate::actors::arena::OwnedBlock;
use crate::content::tests_support::base_shared;
use crate::session::BLOCK_ALIGNMENT;
use crate::world::buildings::{CompiledLibrary, CompiledPlan, CompiledStretch};
use crate::world::ground::BuiltSquare;
use crate::world::hash::{OFFSET_BASIS, fnv1a_step};
use crate::world::map::costliest::Content;
use crate::world::map::{Crossroads, LoneKinds, MAX_LONE_DENSITY};

const SEED: u64 = 1;

/// `square` of `map` made whole on the heap, apart from any slot.
fn fresh(map: &Map, square: Square) -> BuiltSquare {
    let mut list = Box::new(List::new());
    let past = Builder::new().build_with_past(map, SEED, square, &mut list);
    let (buildings, doors, _) = super::super::build_buildings_with_stats(map, SEED, &list, square);
    BuiltSquare { list: *list, past, buildings, doors }
}

fn assert_holds(slots: &SquareSlots, slot: usize, square: Square, map: &Map) {
    let want = fresh(map, square);
    slots
        .read(slot, square, |held| {
            assert!(held.list.same_live(&want.list), "{square:?}: the list");
            assert_eq!(held.past, want.past.roads(), "{square:?}: the roads past it");
            assert_eq!(held.buildings, &want.buildings[..], "{square:?}: the buildings");
            assert_eq!(held.doors, &want.doors[..], "{square:?}: the doors");
        })
        .expect("the slot holds the square");
}

/// A map of one flat country without places, its lone plots all asking for a building of `plan`.
fn lone_only(plan: (&str, i32, i32)) -> Map {
    let mut map = Content { countries: &[0], relief: 0, ..Content::PLAIN }.map();
    // Lone plots are kept off places' level ground and roads: no place asks for a road, and each is a point.
    let places = map.places.as_mut().expect("the plain map has places");
    places.centre = None;
    places.crossroads = Crossroads { level_radius: 0, asks: None };
    for kind in &mut places.kinds {
        (kind.level_radius, kind.asks) = (0, None);
    }
    map.start = None;
    map.solid_blocks = [!0; 4];
    map.buildings = Arc::new(CompiledLibrary::from_box_plans(&[plan]));
    map.lone = Some(LoneKinds { density: MAX_LONE_DENSITY, plans: vec![0] });
    map
}

/// Makes the box plan's ground storey have a door a voxel wide at every fourth voxel of each side, `on_a_side`
/// of them on each.
fn doors_round(plan: &mut CompiledPlan, on_a_side: i32) {
    let (w, d) = (plan.base_w, plan.base_d);
    let grid = &mut plan.storeys[0];
    for z in 0..d {
        for x in 0..w {
            if x == 0 || x == w - 1 || z == 0 || z == d - 1 {
                grid[(z * w + x) as usize] = 0;
            }
        }
    }
    for door in 0..on_a_side {
        let at = 2 + 4 * door;
        for (x, z) in [(at, 0), (at, d - 1), (0, at), (w - 1, at)] {
            grid[(z * w + x) as usize] = 2;
        }
    }
}

/// Fails if the room for the base game is not the design's, or a variant of a plan has more outside doors than
/// the plan is said to, or if the said most is more than any variant has.
#[test]
fn the_room_is_for_the_most_doors_a_variant_of_a_plan_has() {
    let shared = base_shared();
    let map = shared.map().expect("the base game has a map");
    assert_eq!(Room::of(&map), Room { buildings: 36 + 256, doors: 2 * (36 + 256) });

    let mut stretched = CompiledLibrary::from_box_plans(&[("t:row", 8, 8)]);
    let mut plan = stretched.plans.remove(0);
    // The front wall's columns 3 and 4 are its door: with them in a stretch, each copy brings another door
    // only if a wall stands between, so the stretch takes a column of wall with it.
    plan.stretches =
        vec![CompiledStretch { axis: crate::content::Axis::X, from: 1, width: 3, min_repeats: 0, max_repeats: 5 }];
    stretched.plans.push(plan);
    let trial = trial_map();
    for lib in [&*map.buildings, &*trial.buildings, &stretched] {
        for (idx, plan) in lib.plans.iter().enumerate() {
            let seen = (0..400).map(|seed| lib.pick_variant(idx, seed, None).entrances.len()).max().expect("seeds");
            assert_eq!(plan.most_entrances(), seen, "{}", lib.plan_names[idx]);
        }
    }
    assert!(stretched.plans[0].most_entrances() > 1, "the stretch brings doors");
}

/// The base game's map with the slate house, which has a porch and a chimney, among its settlements' plans.
fn trial_map() -> Map {
    let folder = mork_test_support::content::compiled("trial-slate-house");
    crate::content::SharedContent::load(&folder).expect("the set loads").map().expect("the set has a map")
}

/// Fails if a square's making places more houses or doors than the squares' lists have room for, or a house has more
/// doors than its plan is said to have at most.
#[test]
fn what_stands_in_a_square_with_porches_and_chimneys_is_within_its_room() {
    let map = trial_map();
    let room = Room::of(&map);
    let mut porches = 0;
    for square in super::super::tests::find_sample_settlement_squares(&map, SEED) {
        let made = fresh(&map, square);
        let (houses, doors) = (made.buildings.len(), made.doors.len());
        assert!(houses <= room.buildings && doors <= room.doors, "{square:?}: {houses} and {doors} in {room:?}");
        for house in &made.buildings {
            let plan = &map.buildings.plans[usize::from(house.placed.plan_idx)];
            let doors = house.doors.of(&made.doors).len();
            assert!(doors <= plan.most_entrances(), "{doors} doors at {:?}", house.placed.origin);
            porches += u32::from(plan.chimney.is_some());
        }
    }
    assert!(porches > 20, "{porches} houses with a porch and a chimney");
}

/// Fails if a slot gives out a square it does not hold whole, or if one made in a slot that held a fuller
/// square differs from a fresh one.
#[test]
fn a_slot_gives_the_square_it_holds_whole_and_no_other() {
    let shared = base_shared();
    let map = shared.map().expect("the base game has a map");
    let slots = SquareSlots::new(2, Room::of(&map));
    let mut maker = SquareMaker::new();
    let mut counts = Vec::new();
    for x in -2..=2 {
        for z in -2..=2 {
            let square = [x, z];
            let (buildings, ..) =
                super::super::build_buildings_with_stats(&map, SEED, &fresh(&map, square).list, square);
            counts.push((buildings.len(), square));
        }
    }
    counts.sort_unstable();
    let (sparse, full) = (counts[0].1, counts.last().expect("squares").1);
    assert!(counts[0].0 < counts[counts.len() - 1].0, "squares of different sizes");

    assert!(slots.read(0, [0, 0], |_| ()).is_none(), "nothing was made, not even the square a new list names");
    assert_eq!(slots.make(0, full, &mut maker, &map, SEED), 0, "nobody was inside to wait for");
    assert_holds(&slots, 0, full, &map);
    assert!(slots.read(0, sparse, |_| ()).is_none(), "the slot holds another square");
    assert!(slots.read(1, full, |_| ()).is_none(), "the other slot holds none");
    let writing = slots.slots[0].slot.write().expect("no panic");
    assert!(slots.read(0, full, |_| ()).is_none(), "the slot is being written");
    drop(writing);
    slots.make(0, sparse, &mut maker, &map, SEED);
    assert_holds(&slots, 0, sparse, &map);
}

/// Fails if a house or a door is left out for want of room: 256 lone houses, and a plan with 64 doors.
#[test]
fn a_full_square_has_every_house_and_every_door() {
    let map = lone_only(("t:hut", 6, 6));
    let slots = SquareSlots::new(1, Room::of(&map));
    slots.make(0, [3, 3], &mut SquareMaker::new(), &map, SEED);
    let filled = slots.read(0, [3, 3], |held| held.buildings.len());
    let taken = slots.slots[0].slot.read().expect("no panic").buildings.len();
    assert_eq!((filled, taken), (Some(MAX_LONE), MAX_LONE), "every house, in the room taken at first");
    assert_holds(&slots, 0, [3, 3], &map);

    let mut map = lone_only(("t:doors", 68, 68));
    doors_round(&mut Arc::get_mut(&mut map.buildings).expect("one holder").plans[0], 16);
    let room = Room::of(&map);
    assert_eq!(room.doors, MAX_LONE * 64);
    let slots = SquareSlots::new(1, room);
    slots.make(0, [3, 3], &mut SquareMaker::new(), &map, SEED);
    slots
        .read(0, [3, 3], |held| {
            assert!(!held.buildings.is_empty(), "no building with 64 doors stands");
            assert!(held.buildings.iter().all(|b| b.doors.len == 64));
            assert_eq!(held.doors.len(), 64 * held.buildings.len());
        })
        .expect("made");
    assert_eq!(slots.slots[0].slot.read().expect("no panic").doors.len(), room.doors, "the room taken at first");
    assert_holds(&slots, 0, [3, 3], &map);
}

/// Fails if a closed slot lets another reader in while one is still inside, or if the square made next does not
/// wait for the one inside.
#[test]
#[allow(clippy::disallowed_methods, clippy::disallowed_types, reason = "the clock is read for a hang guard alone")]
fn nobody_enters_a_closed_slot() {
    /// Far past any wait of a test that passes: a hang guard.
    const GUARD: Duration = Duration::from_secs(20);
    let map = lone_only(("t:hut", 6, 6));
    let slots = SquareSlots::new(1, Room::of(&map));
    slots.make(0, [3, 3], &mut SquareMaker::new(), &map, SEED);
    let (entered, inside) = mpsc::channel();
    let (leave, left) = mpsc::channel::<()>();
    std::thread::scope(|scope| {
        let slots = &slots;
        scope.spawn(move || {
            slots.read(0, [3, 3], |_| {
                entered.send(()).expect("the test waits");
                left.recv_timeout(GUARD).expect("told to leave"); // wall: guard
            })
        });
        inside.recv_timeout(GUARD).expect("the reader went in"); // wall: guard
        slots.close(0);
        assert!(slots.read(0, [3, 3], |_| ()).is_none(), "no second reader");
        let (end, made) = mpsc::channel();
        let map = &map;
        scope.spawn(move || {
            let mut maker = SquareMaker::new();
            let waited_ns = slots.make(0, [3, 4], &mut maker, map, SEED);
            end.send(waited_ns).expect("the test waits");
        });
        // A lock that has a writer waiting lets no further reader in, so this shows that the maker waits, however
        // late it came to run. Its clock began before that.
        let began = std::time::Instant::now(); // wall: guard
        while slots.slots[0].slot.try_read().is_ok() {
            assert!(made.try_recv().is_err(), "the reader inside is waited for");
            assert!(began.elapsed() < GUARD, "the maker never came to wait"); // wall: guard
            std::thread::yield_now();
        }
        assert!(made.try_recv().is_err(), "the reader inside is waited for");
        leave.send(()).expect("the reader waits");
        let waited_ns = made.recv_timeout(GUARD).expect("made"); // wall: guard
        assert!(waited_ns > 0, "the wait for the reader is told");
    });
    assert!(slots.read(0, [3, 4], |_| ()).is_some(), "open again once the square is whole");
}

/// Fails if a square made in a client's block differs from one made on the heap, keeps anything of what its slot
/// held before, or takes from the heap after it is laid, or if the block is not the measured size.
#[test]
fn a_square_in_lent_room_equals_one_on_the_heap() {
    /// A town, a square with a road past its border and few houses, one with nothing built, and the one the slot
    /// holds before them: more houses than the town, and a road past it too.
    const TOWN: Square = [0, 0];
    const PAST: Square = [7, -7];
    const EMPTY: Square = [2, -3];
    const FIRST: Square = [8, 8];
    let shared = base_shared();
    let map = shared.map().expect("the base game has a map");
    let room = Room::of(&map);
    let lay = |arena: &Arena<'_>| -> Result<(), Full> {
        SquareSlots::lay(arena, 1, room)?;
        SquareMaker::lay(arena)?;
        Ok(())
    };
    let footprint = Arena::measure(lay).expect("measured");
    let mut short = OwnedBlock::new(footprint - BLOCK_ALIGNMENT);
    assert_eq!(lay(&short.arena()), Err(Full), "the footprint is what it takes");

    let mut block = OwnedBlock::new(footprint);
    let arena = block.arena();
    let slots = SquareSlots::lay(&arena, 1, room).expect("fits");
    let maker = SquareMaker::lay(&arena).expect("fits");
    assert_eq!(arena.used(), footprint);

    let sizes = |square| {
        let of = |held: SquareView<'_>| (held.buildings.len(), held.doors.len(), held.past != PastRoads::new(&[]));
        slots.read(0, square, of).expect("made")
    };
    let allocations = thread_allocations();
    slots.make(0, FIRST, maker, &map, SEED);
    let mut before = sizes(FIRST);
    assert_eq!(thread_allocations(), allocations, "the first square: allocated");
    let mut made = Vec::new();
    for square in [TOWN, PAST, EMPTY] {
        let allocations = thread_allocations();
        slots.make(0, square, maker, &map, SEED);
        let held = sizes(square);
        assert_eq!(thread_allocations(), allocations, "{square:?}: allocated");
        assert_holds(&slots, 0, square, &map);
        assert!(before.0 > held.0 && before.1 > held.1, "{square:?}: {held:?} after {before:?}");
        before = held;
        made.push(held);
    }
    let [town, past, empty] = made[..] else { unreachable!("three squares") };
    assert!(town.0 > 15 && past.2 && empty == (0, 0, false), "{made:?}");
}

/// The houses of the base game's settlements, whose plans have neither a porch nor a chimney, are to the voxel, and to
/// each door's way, those that the code before the two placed: the pin is that code's (d761a5ea8), so it says that they
/// changed no such house. Whoever changes the base plans or the map takes it anew, and so does whoever adds a block, as
/// the numbers hold block ids: with `slab_stone` read as the natural stone it took the place of, and the ids after it
/// and after `gravel` put back, that code's pin held.
#[test]
fn plain_plans_stand_as_they_did_before_porches_and_chimneys() {
    let shared = base_shared();
    let map = shared.map().expect("the base game has a map");
    let (mut numbers, mut houses) = (Vec::new(), 0);
    for square in super::super::tests::find_sample_settlement_squares(&map, SEED) {
        let made = fresh(&map, square);
        houses += made.buildings.len();
        for house in &made.buildings {
            let (low, high) = (house.placed.bounds_min(), house.placed.bounds_max());
            numbers.extend(low.into_iter().chain(high));
            let ground = house.placed.origin[1] - 2;
            for [x, z] in (low[2]..high[2]).flat_map(|z| (low[0]..high[0]).map(move |x| [x, z])) {
                let word = |y| house.sample_voxel(&map.buildings, &made.doors, x, y, z, ground);
                numbers.extend((low[1]..high[1]).map(|y| word(y).map_or(-1, |word| i32::from(word.bits()))));
            }
            for door in house.doors.of(&made.doors) {
                let way = door.access(&house.placed, &map.buildings);
                numbers.extend([way.outward.to_index() as i32, way.wall, way.lat_min, way.lat_max, way.floor_y]);
                numbers.extend(&way.strip_walk_y[..usize::from(way.strip_count)]);
                numbers.extend([way.slab_block, way.foundation_block].map(i32::from));
                numbers.push(way.foundation_max_depth.into());
            }
        }
    }
    let digest = numbers.iter().flat_map(|n| n.to_le_bytes()).fold(OFFSET_BASIS, fnv1a_step);
    assert_eq!((houses, digest), (94, 0xa46d_12c2_282b_61e8));
}
