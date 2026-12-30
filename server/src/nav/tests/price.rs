//! What a work unit costs, measured by hand over generated chunks held beforehand: the graph's column scans and
//! edge tests against a field's relaxations, a ratio that `GRAPH_UNIT` is a tuning weight toward, not a bound.
//! Beside it, the generated terrain as a `Solids` and a held box of chunks as `Places`, which the tests over
//! generated buildings share.

use mork_core::content::SharedContent;
use mork_core::movement::Solids;
use mork_core::world::ChunkPos;
use mork_core::world::block::MorkBlockTable;
use mork_core::world::chunk::Blocks;
use mork_core::world::coords::{EDGE, VoxelPos};
use mork_core::world::store::generated_chunk;
use mork_core::world::worldgen::{MorkWorldgen, block_at, surface_height};
use mork_test_support::wall::Stopwatch;

use crate::nav::{COLUMNS, CellRef, FieldBox, FieldBuild, GRAPH_UNIT, GraphPool, Places, Progress};

/// The terrain and buildings a seed generates, solid where a block is.
pub(super) struct Terrain<'a> {
    pub(super) table: &'a MorkBlockTable,
    pub(super) worldgen: MorkWorldgen,
    pub(super) seed: u64,
}

impl Solids for Terrain<'_> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        self.table.solid(block_at(&self.worldgen, self.seed, VoxelPos::new(voxel[0], voxel[1], voxel[2])))
    }
}

/// Chunks generated beforehand and read as the sim reads a held chunk, a voxel an index, what is not held solid:
/// the price of a graph step on what production hands it, not of generating terrain on each query.
struct Held<'a> {
    table: MorkBlockTable,
    region: &'a Region,
    /// By the region's slot.
    chunks: Vec<Box<Blocks>>,
}

impl Solids for Held<'_> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        let at = VoxelPos::new(voxel[0], voxel[1], voxel[2]);
        self.region.slot(at.chunk()).is_none_or(|slot| self.table.solid(self.chunks[slot][at.index()].block()))
    }
}

/// A box of chunks from `origin`, each in the place its position in the box gives.
pub(super) struct Region {
    pub(super) origin: ChunkPos,
    pub(super) extent: [i32; 3],
}

impl Places for Region {
    fn slot(&self, chunk: ChunkPos) -> Option<usize> {
        let (x, y, z) = (chunk.x - self.origin.x, chunk.y - self.origin.y, chunk.z - self.origin.z);
        ((0..self.extent[0]).contains(&x) && (0..self.extent[1]).contains(&y) && (0..self.extent[2]).contains(&z))
            .then(|| usize::try_from((y * self.extent[2] + z) * self.extent[0] + x).expect("a place"))
    }
}

impl Region {
    pub(super) fn chunks(&self) -> impl Iterator<Item = ChunkPos> + '_ {
        let (origin, extent) = (self.origin, self.extent);
        (0..extent[1]).flat_map(move |y| {
            (0..extent[2])
                .flat_map(move |z| (0..extent[0]).map(move |x| ChunkPos::new(origin.x + x, origin.y + y, origin.z + z)))
        })
    }

    pub(super) fn places(&self) -> usize {
        self.chunks().count()
    }
}

#[test]
#[ignore = "a measurement, run by hand: nav::tests::price::a_graph_step_costs_what_graph_unit_says -- --ignored --nocapture"]
fn a_graph_step_costs_what_graph_unit_says() {
    let folder = mork_test_support::content::compiled("test-doorway");
    let shared = SharedContent::load(&folder).expect("the demo set loads");
    let table = shared.table();
    let seed = 1_618_033_988_749;
    let worldgen = shared.worldgen();
    let class = super::zombie_class();
    let edge = i32::try_from(EDGE).expect("an edge");
    let surface = surface_height(&worldgen, seed, 40, 40);
    let region = Region { origin: ChunkPos::new(0, (surface - 16).div_euclid(edge), 0), extent: [5, 4, 5] };
    let chunks = region.chunks().map(|chunk| generated_chunk(&worldgen, seed, chunk)).collect();
    let terrain = Held { table, region: &region, chunks };
    let mut pool = GraphPool::new(class, region.places());
    let clock = Stopwatch::start();
    let mut units = 0u64;
    for chunk in region.chunks() {
        let slot = region.slot(chunk).expect("in the region");
        let mut budget = u32::MAX;
        for column in 0..COLUMNS {
            assert!(pool.ensure(slot, chunk, column, &terrain, &mut budget), "built");
        }
        units += u64::from(u32::MAX - budget);
    }
    println!(
        "graphs: {} places, {} scans and edge tests in {}, over held chunks",
        region.places(),
        units / u64::from(GRAPH_UNIT),
        clock.wall()
    );

    let chunk = ChunkPos::new(2, surface.div_euclid(edge), 2);
    let slot = region.slot(chunk).expect("in the region");
    let goal = (0..EDGE * EDGE)
        .flat_map(|column| (0..16u8).map(move |rest| (column, rest)))
        .find(|&(column, rest)| pool.level_of(slot, column, rest).is_some())
        .map(|(column, rest)| CellRef { chunk, column: u8::try_from(column).expect("a column"), rest })
        .expect("a cell");
    let mut build = FieldBuild::new(&class, region.places());
    build.start(FieldBox { origin: region.origin, extent: region.extent }, goal).expect("in the box");
    let mut budget = u32::MAX;
    let clock = Stopwatch::start();
    assert_eq!(build.advance(&mut pool, &region, &terrain, &mut budget), Progress::Done);
    println!("field: {} relaxations in {}", u32::MAX - budget, clock.wall());
}
