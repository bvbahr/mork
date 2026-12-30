//! The faceted tier's two caches: their size, their index, the two held boxes and their bytes.

use mork_core::movement::facets::Ground;
use mork_core::world::block::AIR;
use mork_core::world::coords::{ChunkPos, ColumnPos, VoxelPos};
use mork_core::world::map::square_of;
use mork_core::world::worldgen::Generator;
use mork_test_support::thread_live_bytes;

use super::{Prepared, Reduced, SpotBox};
use crate::block::Block;
use crate::generation::Job;
use crate::sim::plants_tests::new_ground_options;
use crate::sim::tests::Arena;

/// An arena of `actors` actor slots, with plants, and the squares round its first 3 km warm.
fn arena(actors: u32) -> Arena {
    let options = new_ground_options(actors, 16, true, 10);
    let mut arena = Arena::on(&options, Block::allocate(&options, &[], &[]));
    for x in 0..3 {
        arena.sim.warm_square(&arena.shared, [x, 0]);
    }
    arena
}

/// Asks the caches for the chunks of `spot` (none where its `high.y` is under its `low.y`) and its
/// plant columns; returns how many chunks and columns that built.
fn ask(arena: &mut Arena, spot: SpotBox) -> (u32, u32) {
    let prepared = arena.sim.reduced.faceted_mut().expect("faceted").prepare(
        spot.chunks.0,
        spot.chunks.1,
        spot.columns,
        &arena.sim.residency,
        &arena.sim.store,
        &arena.shared.options.blocks,
        arena.sim.plants.as_deref(),
        &arena.sim.plant_removals,
        false,
    );
    let Prepared::Ready { chunks_built, plants_built, .. } = prepared else { panic!("warm squares: {spot:?}") };
    (chunks_built, plants_built)
}

/// One chunk and one column.
fn one(chunk: ChunkPos, column: ColumnPos) -> SpotBox {
    SpotBox { chunks: (chunk, chunk), columns: (column, column) }
}

/// A box of eight chunks from `(x, y, z)` and of the four columns from `column`.
fn spot_box(x: i32, y: i32, z: i32, column: ColumnPos) -> SpotBox {
    SpotBox {
        chunks: (ChunkPos::new(x, y, z), ChunkPos::new(x + 1, y + 1, z + 1)),
        columns: (column, ColumnPos::new(column.x + 1, column.z + 1)),
    }
}

/// How many of `spot`'s chunks, and of its columns, a look finds.
fn found(arena: &mut Arena, spot: SpotBox) -> (usize, usize) {
    let ((low, high), (first, last)) = (spot.chunks, spot.columns);
    let rules = arena.sim.plants.as_deref().expect("plant rules");
    let faceted = arena.sim.reduced.faceted_mut().expect("faceted");
    // Of no chunk and no column: the view builds nothing, and reads what the caches hold.
    let Prepared::Ready { view, .. } = faceted.prepare(
        ChunkPos::new(low.x, high.y + 1, low.z),
        high,
        (ColumnPos::new(last.x + 1, first.z), last),
        &arena.sim.residency,
        &arena.sim.store,
        &arena.shared.options.blocks,
        Some(rules),
        &arena.sim.plant_removals,
        false,
    ) else {
        panic!("the squares of the box are there: {spot:?}")
    };
    let chunks = (low.y..=high.y)
        .flat_map(|y| (low.z..=high.z).flat_map(move |z| (low.x..=high.x).map(move |x| ChunkPos::new(x, y, z))))
        .filter(|&at| view.chunk(at).is_some())
        .count();
    let columns = (first.z..=last.z)
        .flat_map(|z| (first.x..=last.x).map(move |x| ColumnPos::new(x, z)))
        .filter(|&at| view.plant_column(at).is_some())
        .count();
    (chunks, columns)
}

/// Asks twice for 2048 chunks and as many columns, what 512 actor slots give room for.
#[test]
fn as_many_boxes_as_the_cache_holds_build_nothing_when_asked_again() {
    let mut arena = arena(512);
    assert_eq!(arena.sim.reduced.faceted_mut().expect("faceted").slots(), 2048);
    let mut pass = || {
        (0..2048).fold((0, 0), |(chunks, columns), i| {
            let (x, z) = (10 + i % 64, i / 64);
            let built = ask(&mut arena, one(ChunkPos::new(x, 0, z), ColumnPos::new(x, z)));
            (chunks + built.0, columns + built.1)
        })
    };
    assert_eq!(pass(), (2048, 2048));
    assert_eq!(pass(), (0, 0));
}

/// Loads the ground round `centre`, so that residency holds its columns.
pub(super) fn settle_residency(arena: &mut Arena, centre: ChunkPos) {
    let worldgen = arena.shared.options.worldgen;
    let seed = arena.shared.options.content.world.terrain_seed;
    let rules = arena.sim.plants.as_deref().expect("plant rules").clone();
    arena.sim.residency.centre(0, Some(centre));
    let mut generator = Generator::new();
    for tick in 1..=64 {
        let _ = arena.sim.residency.keep_with_plants(
            tick,
            &arena.sim.store,
            &arena.shared.loads,
            &arena.shared.jobs,
            Some(&rules),
            Some(&arena.sim.plant_removals),
        );
        while let Some(Job::Load { slot }) = arena.shared.jobs.take() {
            let blocks = &arena.shared.options.blocks;
            arena.shared.loads.build(slot as usize, &mut generator, &worldgen, seed, blocks);
        }
        if arena.sim.residency.is_settled() {
            return;
        }
    }
    panic!("residency did not settle");
}

/// The hordes' held box and the far round's, at the fewest entries a cache holds, while all else in
/// both caches is replaced, by columns residency holds as well as by ones built.
#[test]
fn neither_held_box_is_given_up_while_all_else_is_replaced() {
    let mut arena = arena(8);
    assert_eq!(arena.sim.reduced.faceted_mut().expect("faceted").slots(), 256);
    let centre = ChunkPos::new(40, 0, 8);
    settle_residency(&mut arena, centre);
    let resident = |arena: &Arena, column| arena.sim.residency.column_plants(column, 0).is_some();
    let near = ColumnPos::new(centre.x, centre.z);
    let hordes = spot_box(100, 0, 8, ColumnPos::new(100, 8));
    // Chunks high over what residency holds, and columns that it holds.
    let turn = spot_box(centre.x, 30, centre.z, near);
    assert!(resident(&arena, near), "the turn's columns are residency's");
    let other = spot_box(110, 0, 8, ColumnPos::new(110, 8));
    assert_eq!(ask(&mut arena, hordes), (8, 4));
    arena.sim.reduced.faceted_mut().expect("faceted").keep(Some(hordes));
    assert_eq!(ask(&mut arena, turn), (8, 0));
    arena.sim.reduced.faceted_mut().expect("faceted").keep_turn(Some(turn));
    assert_eq!(ask(&mut arena, other), (8, 4));

    // More than the cache holds, one chunk and one column a call: residency's columns first.
    let mut columns: Vec<ColumnPos> = (-3..=3)
        .flat_map(|z| (-3..=3).map(move |x| ColumnPos::new(near.x + x, near.z + z)))
        .filter(|&c| resident(&arena, c) && !turn.holds_column(c))
        .collect();
    let held_by_residency = columns.len();
    assert!(held_by_residency >= 5, "{held_by_residency} columns of residency's");
    columns.extend((0..300).map(|i| ColumnPos::new(150 + i % 20, i / 20)));
    let flood = |arena: &mut Arena| {
        for (i, &column) in (0..).zip(&columns) {
            ask(arena, one(ChunkPos::new(150 + i % 20, 0, i / 20), column));
        }
    };
    flood(&mut arena);
    assert_eq!(found(&mut arena, other), (0, 0), "a box nobody holds is replaced");
    assert_eq!(found(&mut arena, hordes), (8, 4));
    assert_eq!(found(&mut arena, turn), (8, 4));

    // Let go, both are replaced as any other.
    let faceted = arena.sim.reduced.faceted_mut().expect("faceted");
    faceted.keep(None);
    faceted.keep_turn(None);
    flood(&mut arena);
    assert_eq!(found(&mut arena, hordes), (0, 0));
    assert_eq!(found(&mut arena, turn), (0, 0));
}

/// An edit makes a cached chunk stale: it is built again where it is, and no other entry is lost.
#[test]
fn an_edited_chunk_is_rebuilt_in_its_own_slot_and_found() {
    let mut arena = arena(8);
    let chunk_of = |i: i32| ChunkPos::new(10 + i % 32, 0, i / 32);
    // Every slot taken, the plant columns left out.
    let ask_chunk = |arena: &mut Arena, i| {
        // No column: the range is empty.
        let none = (ColumnPos::new(1, 0), ColumnPos::new(0, 0));
        ask(arena, SpotBox { chunks: (chunk_of(i), chunk_of(i)), columns: none }).0
    };
    for i in 0..256 {
        assert_eq!(ask_chunk(&mut arena, i), 1);
    }
    let edited = chunk_of(100);
    let ground = |arena: &mut Arena| {
        let faceted = arena.sim.reduced.faceted_mut().expect("faceted");
        // Of no chunk: the view builds nothing, and reads what the caches hold.
        let Prepared::Ready { view, .. } = faceted.prepare(
            ChunkPos::new(edited.x, edited.y + 1, edited.z),
            edited,
            (ColumnPos::new(edited.x, edited.z), ColumnPos::new(edited.x, edited.z)),
            &arena.sim.residency,
            &arena.sim.store,
            &arena.shared.options.blocks,
            None,
            &arena.sim.plant_removals,
            false,
        ) else {
            panic!("the square of the chunk is there")
        };
        view.chunk(edited).expect("cached").clone()
    };
    let before = ground(&mut arena);
    let low = edited.voxel(0);
    let at = VoxelPos::new(low.x, low.y + 15, low.z);
    let rock = arena.shared.options.worldgen.rock;
    let target = if arena.sim.store.voxel(at).block() == AIR { rock } else { AIR };
    assert!(arena.sim.edit(at, target, &arena.shared).expect("room").is_some());
    assert_eq!(ask_chunk(&mut arena, 100), 1, "what was built of it is stale");
    assert!(ground(&mut arena) != before, "the look finds the new one");
    for i in 0..256 {
        assert_eq!(ask_chunk(&mut arena, i), 0, "chunk {i} is still cached");
    }
}

/// What the block takes from the heap follows what it declares as the actor slots, and with them
/// the caches, grow; without facets the tier declares nothing for either.
#[test]
fn the_declared_bytes_of_the_caches_are_those_allocated_and_none_without_facets() {
    let declared_and_allocated = |actors| {
        let options = new_ground_options(actors, 16, true, 10);
        let declared = Block::bytes(
            &options.content,
            &options.habitus_table,
            &options.hunt_table,
            &options.herd_table,
            &options.spawn_kit,
            0,
            options.stage_ticks,
            options.new_ground(),
        );
        let before = thread_live_bytes();
        let block = Block::allocate(&options, &[], &[]);
        let taken = thread_live_bytes() - before;
        drop(block);
        (declared, usize::try_from(taken).expect("allocating takes bytes"))
    };
    let (declared_small, taken_small) = declared_and_allocated(64);
    let (declared_large, taken_large) = declared_and_allocated(512);
    assert_eq!(taken_large - taken_small, declared_large - declared_small);
    let reduced = |faceted, actors| Reduced::bytes(16, faceted, actors);
    println!("caches at 512 actor slots: {} bytes", reduced(true, 512) - reduced(false, 512));
    println!("block at 512 actor slots: declared {declared_large}, allocated {taken_large}");
    assert_eq!(reduced(false, 64), reduced(false, 512));
    assert!(reduced(true, 512) - reduced(true, 64) >= (2048 - 256) * 2 * size_of::<u64>());
}

#[test]
fn a_far_mob_s_box_is_cold_once_the_table_drops_its_square_though_the_cache_holds_the_ground() {
    let mut arena = arena(4);
    let spot = one(ChunkPos::new(1000, 8, 1000), ColumnPos::new(1000, 1000));
    let square = square_of(spot.chunks.0);
    arena.sim.hold_square(&arena.shared, square);
    assert_eq!(ask(&mut arena, spot), (1, 1));
    arena.sim.drop_square(square);
    let rules = arena.sim.plants.as_deref().expect("plant rules");
    let prepared = arena.sim.reduced.faceted_mut().expect("faceted").prepare(
        spot.chunks.0,
        spot.chunks.1,
        spot.columns,
        &arena.sim.residency,
        &arena.sim.store,
        &arena.shared.options.blocks,
        Some(rules),
        &arena.sim.plant_removals,
        false,
    );
    assert!(matches!(prepared, Prepared::Cold), "{prepared:?}");
    arena.sim.hold_square(&arena.shared, square);
    assert_eq!(found(&mut arena, spot), (1, 1), "the cache still holds it");
}

#[test]
fn a_server_s_store_is_new_ground() {
    let arena = arena(4);
    assert!(arena.sim.store.on_new_ground());
}
