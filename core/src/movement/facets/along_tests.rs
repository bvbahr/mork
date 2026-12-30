//! Steps that share their gathering end where steps that gather for themselves do, to the bit.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "made-up ground a few chunks wide"
)]

use super::along::Held;
use super::cells::MOST_PLANTS;
use super::patches::{Store, chunk_of};
use super::plants_tests::{PlantedStore, make_plant};
use super::shape_step_tests::roof;
use super::step::Gathering;
use super::tests::{Rng, thicket, warren};
use super::walk_tests::{LIMIT, ahead, position, under};
use super::*;
use crate::content::MorkHabitus;
use crate::movement::{ActorState, MoveInput};
use crate::world::block::Facing;
use crate::world::plants::ColumnPlants;
use crate::world::shape::SolidShape;
use crate::world::{ChunkPos, ColumnPos};

/// The steps of a way.
const STEPS: usize = 15;
/// Where the flat ground lies, in voxels.
const FLOOR: i32 = 4;

/// What the ways over a ground did, so that the test can say that it tried what it claims to.
#[derive(Debug, Default)]
struct Tried {
    ways: u32,
    steps: u32,
    moved: u32,
    /// Steps that read what the step before held.
    shared: u32,
    crossed: u32,
}

fn bits(state: &ActorState) -> ([i32; 3], [u32; 3], [u32; 3], bool) {
    (state.position.chunk, state.position.offset.map(f32::to_bits), state.velocity.map(f32::to_bits), state.grounded)
}

/// Both ways of stepping, side by side.
struct Pair {
    reach: Reach,
    each_cells: Box<Cells>,
    lent: Box<Cells>,
}

impl Pair {
    fn new(habitus: &MorkHabitus, hz: u32) -> Self {
        let cells = || Box::new(Cells::new(LIMIT));
        Self { reach: Reach::of(habitus, hz, LIMIT), each_cells: cells(), lent: cells() }
    }
}

/// One step of `state`, which must come to the same whichever way its cells are got.
fn both(
    reach: &Reach,
    each_cells: &mut Cells,
    along: &mut Along<'_>,
    state: ActorState,
    input: MoveInput,
    ground: &PlantedStore,
    tried: &mut Tried,
) -> ActorState {
    let mut replay = Replay::with_budget(each_cells, u32::MAX);
    let each = replay.step_actor(reach, &state, input, ground).expect("sweeps enough");
    let each_sweeps = replay.sweeps();
    drop(replay);
    let held = along.held.0;
    let (next, sweeps) = along.step_actor(u32::MAX, reach, &state, input, ground);
    let next = next.expect("sweeps enough");
    assert_eq!((bits(&next), sweeps), (bits(&each), each_sweeps), "from {state:?} with {input:?}");
    assert_eq!(next, each, "from {state:?}");
    tried.steps += 1;
    tried.moved += u32::from(next.position != state.position);
    tried.shared += u32::from(held.is_some() && held == along.held.0);
    tried.crossed += u32::from(next.position.chunk != state.position.chunk);
    next
}

/// Ways of `ways` random starts in the box from `low` to `high`, in metres, over `ground`.
fn roam(ground: &PlantedStore, pair: &mut Pair, low: [f32; 3], high: [f32; 3], ways: u32, r: &mut Rng) -> Tried {
    let Pair { reach, each_cells, lent } = pair;
    let habitus = *reach.habitus();
    let mut tried = Tried::default();
    let mut left = ways * 100;
    while tried.ways < ways {
        left -= 1;
        assert!(left > 0, "too few clear starts: {tried:?}");
        let at = std::array::from_fn(|i| low[i] + (high[i] - low[i]) * r.to(1000) as f32 / 1000.0);
        if overlaps(each_cells, &habitus, &position(at), ground) {
            continue;
        }
        tried.ways += 1;
        let mut state = ActorState { position: position(at), ..ActorState::default() };
        let mut input = ahead(r.to(65_536) as u16);
        let mut along = lent.along();
        for _ in 0..STEPS {
            if r.to(8) == 0 {
                input.yaw = r.to(65_536) as u16;
            }
            input.jump = r.to(10) == 0;
            state = both(reach, each_cells, &mut along, state, input, ground, &mut tried);
        }
    }
    assert_eq!((each_cells.outside(), lent.outside()), (0, 0), "read past the reach");
    tried
}

/// Flat ground with posts and panels standing on it every metre or two.
fn posts() -> Store {
    let mut ground = under(|_, _| f64::from(FLOOR));
    let shapes = [SolidShape::Post, SolidShape::Panel(Facing::of_turns(1).expect("a quarter"))];
    for x in -24..24 {
        for z in -24..24 {
            if (x * 3 + z * 5_i32).rem_euclid(11) == 0 {
                for up in 0..5 {
                    let shape = shapes[usize::from((x + z).rem_euclid(2) == 0)];
                    ground.set_mark([x, FLOOR + up, z], Some(Mark::Shaped(shape)));
                }
            }
        }
    }
    ground
}

/// Slopes strewn with standing plants of every test kind, and one column in nine not there.
fn planted(r: &mut Rng) -> PlantedStore {
    let mut ground = PlantedStore::new(under(|x, z| 4.0 + 2.5 * (x / 7.0).sin() * (z / 9.0).cos()));
    for cx in -3..3 {
        for cz in -3..3 {
            let column = ColumnPos::new(cx, cz);
            if (cx + 3 * cz).rem_euclid(9) == 4 {
                ground.set_cold(column);
                continue;
            }
            for cell in 0..ColumnPlants::EMPTY.plants.len() {
                let at = |c: i32, r: &mut Rng| f64::from(c) * 8.0 + f64::from(r.to(800)) / 100.0;
                let (x, z) = (at(cx, r), at(cz, r));
                let surface = 2.0 + 1.25 * (x * 2.0 / 7.0).sin() * (z * 2.0 / 9.0).cos();
                let kind = u8::try_from(r.to(6)).expect("a kind");
                ground.add_plant(column, cell, make_plant(x, z, surface, 0, kind));
            }
        }
    }
    ground
}

#[test]
fn ways_that_share_their_gathering_end_on_the_bits_of_ways_that_do_not() {
    let mut r = Rng(0x5eed_a109);
    let player = super::walk_tests::player();
    let grounds: [(&str, PlantedStore, [f32; 3], [f32; 3]); 6] = [
        ("slopes", planted(&mut r), [-12.0, 1.0, -12.0], [12.0, 5.0, 12.0]),
        ("a roof", PlantedStore::new(roof()), [-5.0, 2.0, -6.0], [5.0, 7.0, 6.0]),
        ("posts and panels", PlantedStore::new(posts()), [-10.0, 2.0, -10.0], [10.0, 2.1, 10.0]),
        ("rooms", PlantedStore::new(warren(7)), [2.0, 2.0, 2.0], [30.0, 28.0, 30.0]),
        ("shapes", PlantedStore::new(thicket(11)), [2.0, 2.0, 2.0], [30.0, 28.0, 30.0]),
        ("air over flat ground", PlantedStore::new(posts()), [-10.0, 2.5, -10.0], [10.0, 5.0, 10.0]),
    ];
    for hz in [30, 8] {
        for (name, ground, low, high) in &grounds {
            let tried = roam(ground, &mut Pair::new(&player, hz), *low, *high, 120, &mut r);
            assert!(tried.shared > tried.steps / 4, "{name} at {hz} Hz shares: {tried:?}");
            assert!(tried.moved > tried.steps / 8 && tried.crossed > 0, "{name} at {hz} Hz walks: {tried:?}");
        }
    }
}

/// Flat ground of the chunks from -1 to 1 along x and z, the one past them along x only where `east`.
fn floor_to(east: bool) -> Store {
    let mut store = Store::new(64);
    for y in -1..2 {
        for z in -1..2 {
            for x in -1..2 {
                if x < 1 || east {
                    let at = ChunkPos::new(x, y, z);
                    store.insert(at, chunk_of(at, |n| i16::try_from((FLOOR - n[1] * 4) * 256).unwrap_or(i16::MIN)));
                }
            }
        }
    }
    store
}

/// A way east towards a chunk and a plant column that are not there, which come while it is walked. Must fail where
/// what was not there is held.
#[test]
fn a_chunk_or_a_column_that_comes_within_a_way_is_read() {
    let player = super::walk_tests::player();
    for (chunk_missing, column_missing) in [(true, false), (false, true)] {
        let mut ground = PlantedStore::new(floor_to(!chunk_missing));
        let beyond = ColumnPos::new(1, 0);
        if column_missing {
            ground.set_cold(beyond);
        }
        let Pair { reach, mut each_cells, mut lent } = Pair::new(&player, 30);
        // The first step reads short of where the missing thing counts as solid, and holds cells that reach it.
        let from = if chunk_missing { 7.4 } else { 5.4 };
        let mut state = ActorState { position: position([from, 2.0, 2.0]), grounded: true, ..ActorState::default() };
        let mut along = lent.along();
        let mut tried = Tried::default();
        let input = ahead(16_384);
        state = both(&reach, &mut each_cells, &mut along, state, input, &ground, &mut tried);
        if chunk_missing {
            ground.store = floor_to(true);
        }
        ground.set_warm(beyond);
        for _ in 0..40 {
            state = both(&reach, &mut each_cells, &mut along, state, input, &ground, &mut tried);
        }
        let [x, _, _] = super::walk_tests::metres(&state);
        assert!(x > 9.0, "walks on past where it was not there: {x}");
    }
}

/// More plants in the whole cells than there is room for, though not in the step's own bounds: the cells are gathered
/// for that step alone, as a sweep would call everything in them solid. Must fail where they are held.
#[test]
fn whole_cells_with_more_plants_than_there_is_room_for_are_not_held() {
    let mut ground = PlantedStore::new(under(|_, _| f64::from(FLOOR)));
    let columns = (-1..2).flat_map(|x| (-1..2).map(move |z| ColumnPos::new(x, z)));
    let mut cells_left =
        columns.flat_map(|column| (0..ColumnPlants::EMPTY.plants.len()).map(move |cell| (column, cell)));
    // Rocks of 0.4 m: as many as there is room for inside the bounds, and one that reaches the whole cells only.
    let inside = (0..MOST_PLANTS).map(|i| [1.0 + (i % 6) as f64, 1.0 + (i / 6) as f64]);
    for [x, z] in inside.chain([[-0.35, 4.0]]) {
        let (column, cell) = cells_left.next().expect("room in the columns");
        ground.add_plant(column, cell, make_plant(x, z, 2.0, 0, 0));
    }
    let metre = |m: f32| (m * METRE as f32) as i32;
    let bounds = Aabb { low: [metre(0.1), metre(2.0), metre(0.1)], high: [metre(7.9), metre(3.0), metre(7.9)] };
    let mut cells = Cells::new(LIMIT);
    let mut held = Held::default();
    assert!(held.gather(&mut cells, &ground, [0; 3], bounds));
    assert_eq!((held.0, cells.plants_overflow, cells.plant_len), (None, false, MOST_PLANTS));
}

/// The same offsets in the next chunk are another place. Must fail where what is held is read for them.
#[test]
fn a_state_in_another_chunk_is_not_read_from_what_is_held() {
    let mut ground = PlantedStore::new(floor_to(true));
    for up in 0..4 {
        for z in 0..16 {
            ground.store.set_mark([16 + 3, FLOOR + up, z], Some(Mark::Whole));
        }
    }
    let player = super::walk_tests::player();
    let Pair { reach, mut each_cells, mut lent } = Pair::new(&player, 30);
    let mut along = lent.along();
    let mut tried = Tried::default();
    let at = |x: f32| ActorState { position: position([x, 2.0, 2.0]), grounded: true, ..ActorState::default() };
    let input = ahead(16_384);
    let moving = |x| ActorState { velocity: [5.0, 0.0, 0.0], ..at(x) };
    let _ = both(&reach, &mut each_cells, &mut along, moving(1.1), input, &ground, &mut tried);
    let stopped = both(&reach, &mut each_cells, &mut along, moving(9.1), input, &ground, &mut tried);
    let [x, _, _] = super::walk_tests::metres(&stopped);
    assert!((x + player.radius - 9.5).abs() < 1e-3, "stopped by the wall: {x}");
}
