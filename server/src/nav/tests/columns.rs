//! Graphs built a column at a time: a field over them is the field over whole graphs, and a column that is read is
//! as the world is.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use mork_core::movement::{Ladders, Solids};
use mork_core::world::ChunkPos;
use mork_core::world::block::Facing;

use super::goals::{Draws, Land};
use super::{Grid, build_whole, cell_at, whole_column, zombie_class};
use crate::nav::graph::GRAPH_UNIT;
use crate::nav::{
    BodyClass, COLUMNS, CellRef, DIRECTIONS, EDGE_I, Field, FieldBuild, GraphPool, Held, Places, Plan, Progress,
    Routes, UNREACHED, reach_of,
};

/// Ground of treads two voxels wide that climbs along z, in bands that alternate along x: a saw of rises of a voxel
/// and drops of three, and a ridge of rises alone that leads back up what the saw only drops down. Its ways cross the
/// chunk layers.
struct Terraces;

impl Terraces {
    fn height(x: i32, z: i32) -> i32 {
        const SAW: [i32; 8] = [0, 1, 2, 3, 4, 5, 2, 3];
        const RIDGE: [i32; 8] = [0, 1, 2, 3, 4, 3, 2, 1];
        let treads = if z.rem_euclid(10) < 6 { SAW } else { RIDGE };
        12 + z.clamp(0, 31) * 2 / 3 + treads[usize::try_from(x.div_euclid(2).rem_euclid(8)).expect("a tread")]
    }

    /// The cell of the zombie's class at column (`x`, `z`): anchored on a corner, it rests on the highest of the four
    /// columns round it.
    fn cell(x: i32, z: i32) -> CellRef {
        let rest = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dz)| Self::height(x - dx, z - dz));
        cell_at(x, z, rest.into_iter().max().expect("four columns"))
    }
}

impl Solids for Terraces {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        voxel[1] < Self::height(voxel[0], voxel[2])
    }
}

impl Ladders for Terraces {
    fn ladder(&self, _voxel: [i32; 3]) -> Option<Facing> {
        None
    }
}

const EXTENT: [i32; 3] = [2, 3, 2];

/// The most units building every column of `places` places can cost: a scan of each, and every edge of every cell.
fn all_columns_units(class: &BodyClass, places: usize) -> u64 {
    let steps = 1 + DIRECTIONS.len() * class.levels();
    (places * COLUMNS * steps) as u64 * u64::from(GRAPH_UNIT)
}

/// The field of `goal` over `pool`, building what it asks for, `budget` work units a call.
fn field_by_budget<S: Solids>(
    class: &BodyClass,
    pool: &mut GraphPool,
    grid: &Grid,
    solids: &S,
    goal: CellRef,
    budget: u32,
) -> Field {
    let places = grid.chunks().len();
    let mut build = FieldBuild::new(class, places);
    let mut field = Field::new(class, places);
    build.start(Grid::field_box(EXTENT), goal).expect("the goal is in the box");
    // Twice the calls that all the work there can be takes: a column begun afresh by each call never gets done.
    let work = all_columns_units(class, places) + (places * class.cells_per_place() * DIRECTIONS.len()) as u64;
    let mut calls = 2 * work.div_ceil(u64::from(budget));
    loop {
        let mut left = budget;
        match build.advance(pool, grid, solids, &mut left) {
            Progress::Done => break,
            Progress::Pending => {}
            other => panic!("{other:?}"),
        }
        calls = calls.checked_sub(1).expect("the build comes to an end");
    }
    build.finish_into(&mut field);
    field
}

/// A cell of whole graphs: its place, its column and its level.
type Node = (usize, usize, usize);

/// The cost from every cell that reaches `goal` over the whole graphs of `grid`, searched here and not by
/// `FieldBuild`: every edge of every cell is followed forward to where it leads and held against the cell it ends
/// on, so no predecessor of a cell is looked for anywhere in particular.
fn costs_over_whole_graphs(class: &BodyClass, pool: &GraphPool, grid: &Grid, goal: CellRef) -> BTreeMap<Node, u32> {
    let chunks = grid.chunks();
    let mut into: BTreeMap<Node, Vec<(Node, u32)>> = BTreeMap::new();
    for (place, chunk) in chunks.iter().enumerate() {
        for column in 0..COLUMNS {
            let at = i32::try_from(column).expect("a column");
            for (level, cell) in pool.column(place, column).iter().enumerate() {
                for (direction, [dx, dz]) in DIRECTIONS.into_iter().enumerate() {
                    let Some((layers, rest)) = cell.target(direction) else { continue };
                    let (x, z) = (at % EDGE_I + dx, at / EDGE_I + dz);
                    let to =
                        ChunkPos::new(chunk.x + x.div_euclid(EDGE_I), chunk.y + layers, chunk.z + z.div_euclid(EDGE_I));
                    let Some(to_place) = grid.slot(to) else { continue };
                    let to_column =
                        usize::try_from(z.rem_euclid(EDGE_I) * EDGE_I + x.rem_euclid(EDGE_I)).expect("a column");
                    let cells = pool.column(to_place, to_column);
                    let to_level = cells.iter().position(|c| c.rest == rest).expect("an edge ends on a cell");
                    let rise = layers * EDGE_I + i32::from(rest) - i32::from(cell.rest);
                    let edge = ((place, column, level), class.edge_cost(direction, rise));
                    into.entry((to_place, to_column, to_level)).or_default().push(edge);
                }
            }
        }
    }
    let place = grid.slot(goal.chunk).expect("the goal is in the grid");
    let column = usize::from(goal.column);
    let level = pool.column(place, column).iter().position(|c| c.rest == goal.rest).expect("the goal is a cell");
    let mut costs = BTreeMap::from([((place, column, level), 0)]);
    let mut open = BinaryHeap::from([Reverse((0, (place, column, level)))]);
    while let Some(Reverse((cost, node))) = open.pop() {
        if cost > costs[&node] {
            continue;
        }
        for &(from, edge) in into.get(&node).map_or(&[][..], Vec::as_slice) {
            if costs.get(&from).is_none_or(|&known| cost + edge < known) {
                costs.insert(from, cost + edge);
                open.push(Reverse((cost + edge, from)));
            }
        }
    }
    costs
}

#[test]
fn a_field_over_columns_built_as_it_asks_is_the_field_over_whole_graphs() {
    let class = zombie_class();
    let grid = Grid::of(EXTENT);
    let mut whole = GraphPool::new(class, grid.chunks().len());
    for (place, &chunk) in grid.chunks().iter().enumerate() {
        build_whole(&mut whole, place, chunk, &Terraces);
    }
    // Low ground, high ground, and each side of the two chunk boundaries, so that predecessors lie over and under.
    let goals = [(2, 2), (5, 30), (1, 6), (8, 3), (17, 20), (4, 27)].map(|(x, z)| Terraces::cell(x, z));
    // A budget of one cuts a column's build at every unit of it; the others, at places within it and past it.
    let budgets = [1, GRAPH_UNIT - 1, GRAPH_UNIT + 1, 7 * GRAPH_UNIT + 3, u32::MAX];
    for (at, goal) in goals.into_iter().enumerate() {
        let expected = costs_over_whole_graphs(&class, &whole, &grid, goal);
        assert!(expected.len() > 500, "goal {goal:?}: the field goes a way over the terraces: {}", expected.len());
        let budgets = if at == 0 { &budgets[..] } else { &budgets[1..] };
        for &budget in budgets {
            let mut pool = GraphPool::new(class, grid.chunks().len());
            let field = field_by_budget(&class, &mut pool, &grid, &Terraces, goal, budget);
            for (place, &chunk) in grid.chunks().iter().enumerate() {
                for column in 0..COLUMNS {
                    for level in 0..whole.column(place, column).len() {
                        let expected = expected.get(&(place, column, level)).copied().unwrap_or(UNREACHED);
                        assert_eq!(
                            field.cost(chunk, column, level),
                            expected,
                            "goal {goal:?}, {budget} units a call: the cell at level {level} of column {column} of {chunk:?}"
                        );
                    }
                }
            }
        }
    }
}

/// Flat ground that notes whether the voxel `watched` has been asked for.
struct Watch {
    watched: [i32; 3],
    read: std::cell::Cell<bool>,
}

impl Solids for Watch {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        self.read.set(self.read.get() || voxel == self.watched);
        voxel[1] < super::GROUND
    }
}

#[test]
fn a_change_marks_exactly_the_columns_that_read_it() {
    // Bodies anchored on corners and in the middle of columns, narrow and wide, and at the widths the lattice
    // turns at.
    let narrower = |radius: f32| BodyClass { habitus: super::habitus_of(radius, 1.5, 0.5), ..zombie_class() };
    let classes = [zombie_class(), narrower(0.2), narrower(0.25), narrower(0.3), narrower(0.5), narrower(0.6)];
    let around = 6;
    // Each side of a corner where four chunks meet, so that each mark crosses a boundary.
    for class in classes {
        for [vx, vz] in [[15, 15], [16, 16], [15, 16], [16, 15]] {
            let voxel = [vx, super::GROUND + 1, vz];
            let (low, high) = reach_of(&class, voxel, voxel);
            for z in vz - around..=vz + around {
                for x in vx - around..=vx + around {
                    let chunk = ChunkPos::new(x.div_euclid(EDGE_I), 0, z.div_euclid(EDGE_I));
                    let column = usize::try_from(z.rem_euclid(EDGE_I) * EDGE_I + x.rem_euclid(EDGE_I)).expect("column");
                    let watch = Watch { watched: voxel, read: std::cell::Cell::new(false) };
                    whole_column(&class, chunk, column, &watch);
                    let marked = (low[0]..=high[0]).contains(&x) && (low[2]..=high[2]).contains(&z);
                    assert_eq!(
                        marked,
                        watch.read.get(),
                        "radius {}: the column ({x}, {z}) and the voxel ({vx}, {vz})",
                        class.habitus.radius
                    );
                }
            }
        }
    }
}

#[test]
fn a_box_a_rounding_short_of_a_column_is_marked_where_it_reads_it() {
    // The skin off this box leaves it a rounding short of the third column over, and a diagonal's samples, added up
    // in f32, carry it past that line at some places and not at others.
    let class = BodyClass { habitus: super::habitus_of(0.750_999_9, 1.5, 0.5), ..zombie_class() };
    let mut farthest = 0;
    for [vx, vz] in [[15, 15], [16, 16], [15, 16], [16, 15]] {
        let voxel = [vx, super::GROUND + 1, vz];
        let (low, high) = reach_of(&class, voxel, voxel);
        for z in vz - 6..=vz + 6 {
            for x in vx - 6..=vx + 6 {
                let chunk = ChunkPos::new(x.div_euclid(EDGE_I), 0, z.div_euclid(EDGE_I));
                let column = usize::try_from(z.rem_euclid(EDGE_I) * EDGE_I + x.rem_euclid(EDGE_I)).expect("column");
                let watch = Watch { watched: voxel, read: std::cell::Cell::new(false) };
                whole_column(&class, chunk, column, &watch);
                if watch.read.get() {
                    farthest = farthest.max((x - vx).abs()).max((z - vz).abs());
                    let marked = (low[0]..=high[0]).contains(&x) && (low[2]..=high[2]).contains(&z);
                    assert!(marked, "the column ({x}, {z}) reads the voxel ({vx}, {vz})");
                }
            }
        }
    }
    assert_eq!(farthest, 3, "a sweep's rounding crosses the line");
}

#[test]
fn a_field_builds_only_the_columns_beside_cells_it_reaches() {
    // A pen of walls a body cannot climb, round a goal, on flat ground.
    let class = zombie_class();
    let grid = Grid::of([3, 2, 3]);
    let mut pen = super::Scene::flat();
    for (low, high) in [([10, 10], [30, 10]), ([10, 30], [30, 30]), ([10, 11], [10, 29]), ([30, 11], [30, 29])] {
        pen = pen.with([low[0], super::GROUND, low[1]], [high[0], super::GROUND + 7, high[1]]);
    }
    let mut pool = GraphPool::new(class, grid.chunks().len());
    let mut build = FieldBuild::new(&class, grid.chunks().len());
    let mut field = Field::new(&class, grid.chunks().len());
    build.start(Grid::field_box([3, 2, 3]), cell_at(20, 20, super::GROUND)).expect("the goal is in the box");
    assert_eq!(build.advance(&mut pool, &grid, &pen, &mut u32::MAX.clone()), Progress::Done);
    build.finish_into(&mut field);
    let mut reached = std::collections::BTreeSet::new();
    let mut columns = Vec::new();
    for (place, &chunk) in grid.chunks().iter().enumerate() {
        for column in 0..COLUMNS {
            if !pool.ready(place, chunk, column) {
                continue;
            }
            let at = i32::try_from(column).expect("a column");
            let across = [chunk.x * EDGE_I + at % EDGE_I, chunk.z * EDGE_I + at / EDGE_I];
            columns.push(across);
            let cells = pool.column(place, column).len();
            if (0..cells).any(|level| field.cost(chunk, column, level) != UNREACHED) {
                reached.insert(across);
            }
        }
    }
    assert!(
        reached.len() > 200 && columns.len() < 25 * 25,
        "the pen holds the search: {} {}",
        reached.len(),
        columns.len()
    );
    for [x, z] in columns {
        let beside = (-1..=1).any(|dx| (-1..=1).any(|dz| reached.contains(&[x + dx, z + dz])));
        assert!(beside, "the column at ({x}, {z}) was built and nothing asked for it");
    }
}

/// The units building `column` of `chunk` alone costs.
fn units_of<S: Solids>(chunk: ChunkPos, column: usize, solids: &S) -> u64 {
    let mut alone = GraphPool::new(zombie_class(), 1);
    assert!(alone.ensure(0, chunk, column, solids, &mut u32::MAX.clone()));
    alone.paid_units()
}

#[test]
fn a_column_the_budget_cut_short_is_finished_before_another_and_nothing_is_paid_twice() {
    let chunk = ChunkPos::new(0, 0, 0);
    let (first, second) = (16 * 3 + 5, 16 * 9 + 2);
    let both = units_of(chunk, first, &Terraces) + units_of(chunk, second, &Terraces);
    let whole = u32::try_from(units_of(chunk, first, &Terraces)).expect("a column");
    for given in 0..whole {
        let mut pool = GraphPool::new(zombie_class(), 1);
        assert!(!pool.ensure(0, chunk, first, &Terraces, &mut given.clone()), "{given} units are not enough");
        assert!(pool.ensure(0, chunk, second, &Terraces, &mut u32::MAX.clone()));
        // With nothing paid there is nothing to finish.
        if given > 0 {
            assert!(pool.ready(0, chunk, first), "the column cut at {given} units was finished first");
        }
        assert!(pool.ensure(0, chunk, first, &Terraces, &mut u32::MAX.clone()));
        assert_eq!(pool.paid_units(), both, "cut at {given} units");
        for column in [first, second] {
            assert_eq!(pool.column(0, column), whole_column(pool.class(), chunk, column, &Terraces), "cut at {given}");
        }
    }
}

/// A voxel coordinate up to `high`, near a chunk boundary as often as not.
fn coordinate(draws: &mut Draws, high: i32) -> i32 {
    if draws.within(0, 1) == 0 { draws.within(0, high) } else { 16 * draws.within(1, high / 16) + draws.within(-2, 1) }
}

/// The chunk and column of the world's voxel column (`x`, `z`) in chunk layer `y`.
fn column_at(x: i32, y: i32, z: i32) -> (ChunkPos, usize) {
    let column = usize::try_from(z.rem_euclid(EDGE_I) * EDGE_I + x.rem_euclid(EDGE_I)).expect("a column");
    (ChunkPos::new(x.div_euclid(EDGE_I), y, z.div_euclid(EDGE_I)), column)
}

#[test]
fn after_edits_every_column_read_is_the_column_built_fresh() {
    let class = zombie_class();
    let extent = [3, 2, 3];
    let mut land = Land::of(extent);
    let mut routes = Routes::new(&Plan::of_bodies(&[class], land.places()), 1);
    let mut draws = Draws(0x2545_F491_4F6C_DD1D);
    // Columns across the chunks' borders, built or cut short as budgets fall, then edits among them.
    let across = extent[0] * EDGE_I - 1;
    let mut crossed = 0;
    for edit in 0..400 {
        // An edit about the ground, or about the chunk layer above it.
        let voxel = [
            coordinate(&mut draws, across),
            [super::GROUND, EDGE_I][usize::try_from(draws.within(0, 1)).expect("a height")] + draws.within(-3, 3),
            coordinate(&mut draws, across),
        ];
        // The columns about where it falls, part built.
        for _ in 0..40 {
            let [x, z] = [voxel[0], voxel[2]].map(|at| (at + draws.within(-4, 4)).clamp(0, across));
            let (chunk, column) = column_at(x, draws.within(0, extent[1] - 1), z);
            let mut budget = if draws.within(0, 3) == 0 {
                u32::try_from(draws.within(1, 4 * i32::try_from(GRAPH_UNIT).expect("small"))).expect("a budget")
            } else {
                u32::MAX
            };
            routes.build_column(&land, 0, chunk, column, &mut budget);
        }
        let ready_about = |routes: &Routes, land: &Land, reach: i32| {
            let mut ready = Vec::new();
            for y in 0..extent[1] {
                for z in (voxel[2] - reach).max(0)..=(voxel[2] + reach).min(across) {
                    for x in (voxel[0] - reach).max(0)..=(voxel[0] + reach).min(across) {
                        let (chunk, column) = column_at(x, y, z);
                        if let Some(cells) = routes.cells_of(land, 0, chunk, column) {
                            ready.push((x, y, z, cells));
                        }
                    }
                }
            }
            ready
        };
        let before = ready_about(&routes, &land, 7);
        land.edits.insert(voxel, !land.solid(voxel));
        routes.edited(&land, voxel);
        let (low, high) = reach_of(&class, voxel, voxel);
        // A change marks only what it can reach.
        for &(x, y, z, _) in &before {
            let reached = (low[0]..=high[0]).contains(&x)
                && (low[2]..=high[2]).contains(&z)
                && (low[1].div_euclid(EDGE_I)..=high[1].div_euclid(EDGE_I)).contains(&y);
            let (chunk, column) = column_at(x, y, z);
            let kept = routes.cells_of(&land, 0, chunk, column).is_some();
            assert_eq!(kept, !reached, "edit {edit} at {voxel:?}, the column at ({x}, {y}, {z})");
        }
        // What is read now, or once a budget has let it be finished, is as the world is.
        for (x, y, z, cells) in ready_about(&routes, &land, 7) {
            let (chunk, column) = column_at(x, y, z);
            assert_eq!(cells, whole_column(&class, chunk, column, &land), "edit {edit} at {voxel:?}: ({x}, {y}, {z})");
        }
        let edit_column = (voxel[0].div_euclid(EDGE_I), voxel[2].div_euclid(EDGE_I));
        for (x, y, z, cells) in before {
            let reached = (low[0]..=high[0]).contains(&x)
                && (low[2]..=high[2]).contains(&z)
                && (low[1].div_euclid(EDGE_I)..=high[1].div_euclid(EDGE_I)).contains(&y);
            if !reached {
                continue;
            }
            let (chunk, column) = column_at(x, y, z);
            if (chunk.x, chunk.z) != edit_column && cells != whole_column(&class, chunk, column, &land) {
                crossed += 1;
            }
        }
    }
    assert!(crossed > 100, "edits changed columns of other chunks: {crossed}");
}
