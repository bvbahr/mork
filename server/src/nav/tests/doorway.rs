//! A search over seeds for a generated building whose door the navigation graph walks through, from open ground
//! outside to the room inside, for `zombie_1`'s class and for a player's.

use mork_core::content::SharedContent;
use mork_core::world::ChunkPos;
use mork_core::world::coords::EDGE;
use mork_core::world::worldgen::{Building, plot_building, surface_height};

use super::price::{Region, Terrain};
use super::{build_whole, cell_at};
use crate::nav::{BodyClass, Field, FieldBox, FieldBuild, GraphPool, Places, Progress};

/// The first seed the search reads, and how many.
const FIRST_SEED: u64 = 1_618_033_988_749;
const SEEDS: u64 = 400;

/// How far from the door an outside cell is to count as open ground, in voxels.
const OUT: i32 = 10;

fn edge() -> i32 {
    i32::try_from(EDGE).expect("an edge")
}

/// The cheapest cost to the room inside the door from an outside cell at least `OUT` voxels from it, and where that
/// cell is, for `class`; `None` where no cell outside reaches inside.
fn from_outside(terrain: &Terrain, building: &Building, class: BodyClass) -> Option<(u32, [i32; 3])> {
    let mid_x = i32::midpoint(building.min_x, building.max_x);
    let door_z = building.min_z;
    let low = ChunkPos::new(
        (mid_x - 20).div_euclid(edge()),
        (building.base - 16).div_euclid(edge()),
        (door_z - 24).div_euclid(edge()),
    );
    let high = ChunkPos::new(
        (mid_x + 20).div_euclid(edge()),
        (building.base + 24).div_euclid(edge()),
        (door_z + 10).div_euclid(edge()),
    );
    let region = Region { origin: low, extent: [high.x - low.x + 1, high.y - low.y + 1, high.z - low.z + 1] };
    let mut pool = GraphPool::new(class, region.places());
    for chunk in region.chunks() {
        let slot = region.slot(chunk).expect("in the region");
        build_whole(&mut pool, slot, chunk, terrain);
    }
    // The room's floor, a few voxels in from the door.
    let goal = [door_z + 2, door_z + 3, door_z + 4].into_iter().find_map(|z| {
        [mid_x - 1, mid_x, mid_x + 1].into_iter().find_map(|x| {
            let at = cell_at(x, z, building.base + 1);
            let slot = region.slot(at.chunk)?;
            pool.level_of(slot, usize::from(at.column), at.rest).map(|_| at)
        })
    })?;
    let mut build = FieldBuild::new(&class, region.places());
    let mut field = Field::new(&class, region.places());
    build.start(FieldBox { origin: region.origin, extent: region.extent }, goal).expect("the goal is in the box");
    let mut budget = u32::MAX;
    assert_eq!(build.advance(&mut pool, &region, terrain, &mut budget), Progress::Done);
    build.finish_into(&mut field);
    let mut best: Option<(u32, [i32; 3])> = None;
    for chunk in region.chunks() {
        let slot = region.slot(chunk).expect("in the region");
        for column in 0..EDGE * EDGE {
            let (x, z) = (
                chunk.x * edge() + i32::try_from(column % EDGE).expect("a column"),
                chunk.z * edge() + i32::try_from(column / EDGE).expect("a column"),
            );
            if z > door_z - OUT || (x - mid_x).abs() > 14 {
                continue;
            }
            for rest in 0..edge() {
                let Some(level) = pool.level_of(slot, column, u8::try_from(rest).expect("a layer")) else { continue };
                let cost = field.cost(chunk, column, level);
                if cost != u32::MAX && best.is_none_or(|(least, _)| cost < least) {
                    best = Some((cost, [x, chunk.y * edge() + rest, z]));
                }
            }
        }
    }
    best
}

#[test]
#[ignore = "a search, run by hand: nav::tests::doorway -- --ignored --nocapture"]
fn search_a_door_the_graph_walks_through() {
    let folder = mork_test_support::content::compiled("test-doorway");
    let shared = SharedContent::load(&folder).expect("the set loads");
    let table = shared.table();
    let worldgen = shared.worldgen();
    let zombie = super::zombie_class();
    let player = BodyClass { habitus: *shared.actors().habitus_table().player(), ..zombie };
    let (mut tested, mut walked) = (0, 0);
    for seed in FIRST_SEED..FIRST_SEED + SEEDS {
        for (px, pz) in [(0, 0), (-1, 0), (0, -1), (-1, -1), (1, 0), (0, 1)] {
            let Some(building) = plot_building(&worldgen, seed, px, pz) else { continue };
            let mid_x = i32::midpoint(building.min_x, building.max_x);
            // The ground at the door within a step of the sill: cheap, before a graph is built.
            let level = (1..=3).all(|d| {
                (building.base - 1..=building.base + 1).contains(&surface_height(
                    &worldgen,
                    seed,
                    mid_x,
                    building.min_z - d,
                ))
            });
            if !level {
                continue;
            }
            tested += 1;
            let terrain = Terrain { table: &table, worldgen, seed };
            let by_zombie = from_outside(&terrain, &building, zombie);
            if by_zombie.is_none() {
                continue;
            }
            let by_player = from_outside(&terrain, &building, player);
            walked += usize::from(by_player.is_some());
            println!(
                "seed {seed} plot ({px},{pz}) x {}..{} z {}..{} base {} storeys {} door z mod 16 {}: zombie {by_zombie:?} player {by_player:?}",
                building.min_x,
                building.max_x,
                building.min_z,
                building.max_z,
                building.base,
                building.storeys,
                building.min_z.rem_euclid(edge()),
            );
        }
    }
    println!("tested {tested} doors with level ground, {walked} walked by both");
}
