//! Navigation's module tests: no sim, a `Solids` laid out by hand and `movement::step` as the judge.

mod columns;
mod counts;
mod doorway;
mod edits;
mod fields;
mod goals;
mod narrow;
mod price;
mod proof;
mod restarts;
mod sizing;
mod stops;
mod turns;

use std::sync::OnceLock;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{MorkClimbing, MorkFlight, MorkHabitus, NavigationContent, SharedContent};
use mork_core::movement::{Collider, Ladders, Solids};
use mork_core::world::ChunkPos;
use mork_core::world::block::Facing;
use mork_core::world::coords::EDGE;

use super::graph::{column_cells, transition};
use crate::block::test_shared;

use super::{
    BodyClass, COLUMNS, Cell, CellRef, DIRECTIONS, EdgeCosts, Field, FieldBox, FieldBuild, GraphPool, Places, Progress,
};

/// The layer a flat scene's ground rests a body at: the first one over the floor's solid voxels.
pub(super) const GROUND: i32 = 4;

/// The height of that layer's start, in metres.
pub(super) const GROUND_METRES: f32 = 2.0;

/// Voxels given as boxes of solid, in world voxel coordinates. Anything outside every box is air, so a
/// scene is laid out with a floor wide enough for the chunks a test builds.
pub(super) struct Scene {
    boxes: Vec<([i32; 3], [i32; 3])>,
    /// Voxels taken out of the boxes, as an edit does.
    holes: Vec<[i32; 3]>,
}

impl Solids for Scene {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        !self.holes.contains(&voxel)
            && self.boxes.iter().any(|(low, high)| (0..3).all(|axis| (low[axis]..=high[axis]).contains(&voxel[axis])))
    }
}

impl Ladders for Scene {
    fn ladder(&self, _voxel: [i32; 3]) -> Option<Facing> {
        None
    }
}

impl Scene {
    /// A floor, solid below `GROUND`, over every place a test builds.
    pub(super) fn flat() -> Self {
        Self { boxes: vec![([-64, -64, -64], [95, GROUND - 1, 95])], holes: Vec::new() }
    }

    /// The scene with the voxel `voxel` air.
    pub(super) fn without(mut self, voxel: [i32; 3]) -> Self {
        self.holes.push(voxel);
        self
    }

    /// Solid voxels from `low` to `high`, both included.
    pub(super) fn with(mut self, low: [i32; 3], high: [i32; 3]) -> Self {
        self.boxes.push((low, high));
        self
    }

    /// A scene of floors at the given layers only, each one voxel thick.
    pub(super) fn solid_layers(layers: &[i32]) -> Self {
        Self { boxes: layers.iter().map(|&y| ([-64, y, -64], [95, y, 95])).collect(), holes: Vec::new() }
    }
}

/// The habitus of `mork.bestiary:zombie_1`, as the demo set's content gives it.
pub(super) fn zombie() -> MorkHabitus {
    static ZOMBIE: OnceLock<MorkHabitus> = OnceLock::new();
    *ZOMBIE.get_or_init(|| {
        let folder = mork_test_support::content::compiled("demo-zombie");
        let shared = SharedContent::load(&folder).expect("the demo set loads");
        let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("the demo set has zombie_1");
        *shared.actors().habitus_table().of(kind).expect("a kind of the set")
    })
}

pub(super) const COSTS: EdgeCosts = EdgeCosts { walk: 10, diagonal: 20, rise: 5, drop: 5 };

/// The navigation of the test set's navigator, the route values the tests run on.
pub(super) fn navigator_route() -> NavigationContent {
    let actors = test_shared().actors();
    actors.kinds["mork.test:navigator"].navigation.expect("the navigator routes")
}

/// The zombie's body class: its box and step from content, and the navigator's drop limit.
pub(super) fn zombie_class() -> BodyClass {
    BodyClass { habitus: zombie(), drop_limit_m: navigator_route().drop_limit_m, costs: COSTS }
}

/// A habitus that no mechanism but walking reads, for the tests that set sizes of their own.
pub(super) fn habitus_of(radius: f32, height: f32, step_height: f32) -> MorkHabitus {
    MorkHabitus {
        radius,
        height,
        step_height,
        flight: MorkFlight::default(),
        fly_through: MorkFlight::default(),
        climbing: MorkClimbing::default(),
        ..zombie()
    }
}

/// The chunks a test holds, as residency's places: each chunk's slot is its place in the list.
pub(super) struct Grid {
    extent: [i32; 3],
    chunks: Vec<ChunkPos>,
}

impl Grid {
    /// The chunks `x` by `y` by `z` from the origin.
    pub(super) fn of(extent: [i32; 3]) -> Self {
        let mut chunks = Vec::new();
        for y in 0..extent[1] {
            for z in 0..extent[2] {
                for x in 0..extent[0] {
                    chunks.push(ChunkPos::new(x, y, z));
                }
            }
        }
        Self { extent, chunks }
    }

    pub(super) fn chunks(&self) -> &[ChunkPos] {
        &self.chunks
    }

    pub(super) fn field_box(extent: [i32; 3]) -> FieldBox {
        FieldBox { origin: ChunkPos::new(0, 0, 0), extent }
    }
}

impl Places for Grid {
    fn slot(&self, chunk: ChunkPos) -> Option<usize> {
        let [ex, ey, ez] = self.extent;
        if (0..ex).contains(&chunk.x) && (0..ey).contains(&chunk.y) && (0..ez).contains(&chunk.z) {
            usize::try_from((chunk.y * ez + chunk.z) * ex + chunk.x).ok()
        } else {
            None
        }
    }
}

/// The cells of `column` of `chunk` with their edges, all at once: the whole graph as it is defined, which the graph
/// built by the column is held to.
pub(super) fn whole_column<S: Solids>(class: &BodyClass, chunk: ChunkPos, column: usize, solids: &S) -> Vec<Cell> {
    let mut cells = vec![Cell::default(); class.levels()];
    let count = column_cells(class, chunk, column, solids, &mut cells);
    cells.truncate(count);
    let collider = Collider::of(&class.habitus, [chunk.x, chunk.y, chunk.z], solids);
    for cell in &mut cells {
        for direction in 0..DIRECTIONS.len() {
            if let Some(to) = transition(&collider, class, column, *cell, direction) {
                cell.mask |= 1 << direction;
                cell.to[direction] = to;
            }
        }
    }
    cells
}

/// Gives `place` of `pool` the whole graph of `chunk`, outside any budget.
pub(super) fn build_whole<S: Solids>(pool: &mut GraphPool, place: usize, chunk: ChunkPos, solids: &S) {
    let class = *pool.class();
    for column in 0..COLUMNS {
        pool.put(place, chunk, column, &whole_column(&class, chunk, column, solids));
    }
}

/// A pool with every graph of `grid` built, whatever the work.
pub(super) fn built(class: BodyClass, grid: &Grid, scene: &Scene) -> GraphPool {
    let mut pool = GraphPool::new(class, grid.chunks().len());
    for (slot, &chunk) in grid.chunks().iter().enumerate() {
        build_whole(&mut pool, slot, chunk, scene);
    }
    pool
}

/// The cell at world voxel column (`x`, `z`) resting at world layer `layer`, in the chunk of `grid` that has it.
pub(super) fn cell_at(x: i32, z: i32, layer: i32) -> CellRef {
    let edge = i32::try_from(EDGE).expect("an edge");
    CellRef {
        chunk: ChunkPos::new(x.div_euclid(edge), layer.div_euclid(edge), z.div_euclid(edge)),
        column: u8::try_from(z.rem_euclid(edge) * edge + x.rem_euclid(edge)).expect("a column"),
        rest: u8::try_from(layer.rem_euclid(edge)).expect("a layer"),
    }
}

/// A field of `grid` for `goal`, built in one go.
pub(super) fn field_for(
    class: &BodyClass,
    pool: &mut GraphPool,
    grid: &Grid,
    scene: &Scene,
    extent: [i32; 3],
    goal: CellRef,
) -> Field {
    let places = usize::try_from(extent.iter().product::<i32>()).expect("places");
    let mut build = FieldBuild::new(class, places);
    let mut field = Field::new(class, places);
    build.start(Grid::field_box(extent), goal).expect("the goal is in the box");
    let mut budget = u32::MAX;
    assert_eq!(build.advance(pool, grid, scene, &mut budget), Progress::Done);
    build.finish_into(&mut field);
    field
}

/// The cost from the cell at world column (`x`, `z`) resting at world layer `layer`; `None` where it is no cell.
pub(super) fn cost_from(field: &Field, pool: &GraphPool, grid: &Grid, x: i32, z: i32, layer: i32) -> Option<u32> {
    let at = cell_at(x, z, layer);
    let slot = grid.slot(at.chunk)?;
    let level = pool.level_of(slot, usize::from(at.column), at.rest)?;
    Some(field.cost(at.chunk, usize::from(at.column), level))
}

/// The anchor of a cell of the zombie's class, as a position: where `movement::step` is asked to stand and to
/// arrive. The graph's own anchor function places it, so a test reads the lattice the graph is built on.
pub(super) fn anchor(chunk: ChunkPos, column: usize, cell: &Cell) -> MorkPosition {
    super::graph::standing_at(&zombie_class(), chunk, column, cell.rest)
}
