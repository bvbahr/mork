//! The ladders the faceted tier's cache notes, held against the voxels the store has.

use std::collections::BTreeSet;

use mork_core::movement::Ladders;
use mork_core::world::block::{AIR, Facing, MorkBlockId};
use mork_core::world::coords::EDGE;
use mork_core::world::ground::{BuiltBuilding, TestSquares};
use mork_core::world::map::square_of_voxel;
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};

use super::Prepared;
use crate::block::Block;
use crate::sim::plants_tests::new_ground_options;
use crate::sim::tests::Arena;

/// The village of the content's map, and the squares about it that the houses are looked for in.
const VILLAGE: [i32; 2] = [-692, 316];
const SQUARES_OUT: i64 = 6;

#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "a chunk is a handful of voxels")]
const SIDE: i32 = EDGE as i32;

/// An arena that holds no ground, so that the tier's cache is all the ladders are asked of.
fn arena() -> Arena {
    let options = new_ground_options(8, 16, true, 10);
    Arena::on(&options, Block::allocate(&options, &[], &[]))
}

/// The squares about the village, nearest first.
fn squares_about() -> Vec<[i64; 2]> {
    let village = square_of_voxel(VILLAGE[0], VILLAGE[1]);
    let mut all: Vec<[i64; 2]> = (-SQUARES_OUT..=SQUARES_OUT)
        .flat_map(|dz| (-SQUARES_OUT..=SQUARES_OUT).map(move |dx| [village[0] + dx, village[1] + dz]))
        .collect();
    all.sort_by_key(|sq| (sq[0] - village[0]).abs() + (sq[1] - village[1]).abs());
    all
}

/// A house of each plan the content ships, with the square it stands in.
fn a_house_of_each_plan(squares: &TestSquares) -> Vec<([i64; 2], BuiltBuilding)> {
    let plans = squares.map().buildings.plans.len();
    let mut seen = BTreeSet::new();
    let mut houses = Vec::new();
    for sq in squares_about() {
        squares.make(sq);
        squares.read(sq, |built| {
            for house in built.buildings {
                if seen.insert(house.placed.plan_idx) {
                    houses.push((sq, *house));
                }
            }
        });
        if houses.len() == plans {
            return houses;
        }
    }
    panic!("{} of {plans} plans stand about the village: {:?}", houses.len(), squares.map().buildings.plan_names);
}

/// The chunks a house takes part of.
fn chunks_of(house: &BuiltBuilding) -> (ChunkPos, ChunkPos) {
    let low = house.bounds_min.map(|v| v.div_euclid(SIDE));
    let high = house.bounds_max.map(|v| (v - 1).div_euclid(SIDE));
    (ChunkPos::new(low[0], low[1], low[2]), ChunkPos::new(high[0], high[1], high[2]))
}

/// Has the tier's cache build the chunks from `low` to `high`.
fn build(arena: &mut Arena, (low, high): (ChunkPos, ChunkPos)) {
    let sim = &mut arena.sim;
    let columns = (ColumnPos::new(low.x, low.z), ColumnPos::new(high.x, high.z));
    let prepared = sim.reduced.faceted_mut().expect("faceted").prepare(
        low,
        high,
        columns,
        &sim.residency,
        &sim.store,
        &arena.shared.options.blocks,
        None,
        &sim.plant_removals,
        false,
    );
    assert!(matches!(prepared, Prepared::Ready { .. }), "warm squares");
}

/// What a look through the tier's view found.
#[derive(Debug, PartialEq)]
enum Looked {
    /// The view is not to be had.
    Cold,
    Read(Option<Facing>),
}

/// What the tier's view answers at `at`, with nothing built for the asking.
fn looked(arena: &mut Arena, at: [i32; 3]) -> Looked {
    let chunk = VoxelPos::new(at[0], at[1], at[2]).chunk();
    let column = ColumnPos::new(chunk.x, chunk.z);
    let sim = &mut arena.sim;
    let faceted = sim.reduced.faceted_mut().expect("faceted");
    // Of no chunk: the view reads what the caches hold.
    let prepared = faceted.prepare(
        ChunkPos::new(chunk.x, chunk.y + 1, chunk.z),
        chunk,
        (column, column),
        &sim.residency,
        &sim.store,
        &arena.shared.options.blocks,
        None,
        &sim.plant_removals,
        false,
    );
    match prepared {
        Prepared::Ready { view, .. } => Looked::Read(view.ladder(at)),
        Prepared::Cold => Looked::Cold,
    }
}

fn noted(arena: &mut Arena, at: [i32; 3]) -> Option<Facing> {
    match looked(arena, at) {
        Looked::Read(facing) => facing,
        Looked::Cold => panic!("the square is there"),
    }
}

fn stored(arena: &Arena, [x, y, z]: [i32; 3]) -> Option<Facing> {
    arena.shared.options.blocks.ladder(arena.sim.store.voxel(VoxelPos::new(x, y, z)).block())
}

/// Every voxel of the chunks from `low` to `high`.
fn voxels((low, high): (ChunkPos, ChunkPos)) -> impl Iterator<Item = [i32; 3]> {
    let span = |low: i32, high: i32| low * SIDE..(high + 1) * SIDE;
    span(low.y, high.y)
        .flat_map(move |y| span(low.z, high.z).flat_map(move |z| span(low.x, high.x).map(move |x| [x, y, z])))
}

/// Asks the cache's view and the store about every voxel of `chunks`, and returns the ladder voxels.
fn agree(arena: &mut Arena, chunks: (ChunkPos, ChunkPos)) -> Vec<[i32; 3]> {
    let mut ladders = Vec::new();
    for at in voxels(chunks) {
        let facing = stored(arena, at);
        assert_eq!(noted(arena, at), facing, "at {at:?}");
        if facing.is_some() {
            ladders.push(at);
        }
    }
    ladders
}

/// Has the player build: the voxel at `at` becomes `block`.
fn lay(arena: &mut Arena, [x, y, z]: [i32; 3], block: MorkBlockId) {
    arena.sim.edit(VoxelPos::new(x, y, z), block, &arena.shared).expect("edited chunk room");
}

/// The first house found that has a ladder, in a square that `passes`, with a rung of it and the
/// chunks of the house, built.
fn a_ladder(arena: &mut Arena, passes: impl Fn([i64; 2]) -> bool) -> ((ChunkPos, ChunkPos), [i32; 3]) {
    let squares = crate::block::surveyed_squares(&arena.shared.options);
    for sq in squares_about().into_iter().filter(|&sq| passes(sq)) {
        squares.make(sq);
        arena.sim.hold_square(&arena.shared, sq);
        let houses = squares.read(sq, |built| built.buildings.to_vec());
        for house in houses {
            let chunks = chunks_of(&house);
            build(arena, chunks);
            if let Some(rung) = voxels(chunks).find(|&at| stored(arena, at).is_some()) {
                return (chunks, rung);
            }
        }
    }
    panic!("no house with a ladder");
}

#[test]
fn every_voxel_of_every_house_plan_answers_as_the_store_does() {
    let mut arena = arena();
    let squares = crate::block::surveyed_squares(&arena.shared.options);
    let mut with_ladders = 0;
    for (sq, house) in a_house_of_each_plan(&squares) {
        arena.sim.warm_square(&arena.shared, sq);
        let chunks = chunks_of(&house);
        build(&mut arena, chunks);
        with_ladders += u32::from(!agree(&mut arena, chunks).is_empty());
    }
    assert!(with_ladders > 0, "no house the content ships has a ladder");
}

#[test]
fn a_cached_chunk_with_a_ladder_is_read_only_while_its_square_is_there() {
    for edited in [false, true] {
        let mut arena = arena();
        // A square the arena does not hold for good.
        let spawn = crate::squares::spawn_squares(&arena.shared.options.content);
        let (chunks, rung) = a_ladder(&mut arena, |sq| !spawn.iter().any(|at| at.map(i64::from) == sq));
        let at = VoxelPos::new(rung[0], rung[1], rung[2]);
        if edited {
            // The ladder is moved beside where it was, in its chunk.
            let ladder = arena.sim.store.voxel(at).block();
            lay(&mut arena, rung, AIR);
            lay(&mut arena, [rung[0] ^ 1, rung[1], rung[2]], ladder);
            build(&mut arena, chunks);
        }
        let rung = if edited { [rung[0] ^ 1, rung[1], rung[2]] } else { rung };
        let facing = noted(&mut arena, rung);
        assert!(facing.is_some(), "edited {edited}: a ladder");
        let square = square_of_voxel(rung[0], rung[2]);
        arena.sim.drop_square(square);
        assert_eq!(looked(&mut arena, rung), Looked::Cold, "edited {edited}: nothing is read without the square");
        arena.sim.hold_square(&arena.shared, square);
        assert_eq!(looked(&mut arena, rung), Looked::Read(facing), "edited {edited}: what was cached is still right");
    }
}

#[test]
fn a_chunk_with_more_runs_than_are_noted_asks_the_store() {
    let mut arena = arena();
    let (chunks, rung) = a_ladder(&mut arena, |_| true);
    let at = VoxelPos::new(rung[0], rung[1], rung[2]);
    arena.sim.reduced.faceted_mut().expect("faceted").crowd_ladders(at.chunk());
    assert_ne!(agree(&mut arena, chunks), [] as [[i32; 3]; 0]);
}

#[test]
fn an_edited_chunk_answers_with_its_edits_before_and_after_it_is_rebuilt() {
    let mut arena = arena();
    let (chunks, rung) = a_ladder(&mut arena, |_| true);
    let ladder = arena.sim.store.voxel(VoxelPos::new(rung[0], rung[1], rung[2])).block();
    let facing = arena.shared.options.blocks.ladder(ladder);
    // Beside the rung, in its chunk, where there is none.
    let beside = [rung[0] ^ 1, rung[1], rung[2]];
    assert_eq!((stored(&arena, beside), noted(&mut arena, beside)), (None, None));
    lay(&mut arena, rung, AIR);
    lay(&mut arena, beside, ladder);
    let now = |arena: &mut Arena| (noted(arena, rung), noted(arena, beside));
    assert_eq!(now(&mut arena), (None, facing), "before its ground is rebuilt");
    agree(&mut arena, chunks);
    build(&mut arena, chunks);
    assert_eq!(now(&mut arena), (None, facing), "after");
    agree(&mut arena, chunks);
}
