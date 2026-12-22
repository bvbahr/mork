//! The flow field over the graph: directed, cheapest by cost, finished under any budget and the same every time.

use mork_core::world::ChunkPos;

use super::{COSTS, Grid, Scene, built, cell_at, cost_from, field_for, zombie_class};
use crate::nav::field::{Looked, Near, UNREACHED};
use crate::nav::{BodyClass, EDGE_I, EdgeCosts, Field, FieldBuild, GRAPH_UNIT, GraphPool, Places, Progress};

const EXTENT: [i32; 3] = [2, 1, 2];

/// A cell by its world voxel column and its world rest layer.
type At = (i32, i32, i32);

fn goal_at((x, z, layer): At) -> crate::nav::CellRef {
    cell_at(x, z, layer)
}

fn cost(field: &Field, pool: &GraphPool, grid: &Grid, (x, z, layer): At) -> Option<u32> {
    cost_from(field, pool, grid, x, z, layer)
}

/// The cells a pursuer reading `field` walks from `start`: at each, the neighbour that minimises the edge's
/// cost plus its own, ties to the first direction.
fn route(field: &Field, pool: &GraphPool, grid: &Grid, start: At) -> Vec<At> {
    let class = *pool.class();
    let mut path = vec![start];
    let mut at = start;
    while cost(field, pool, grid, at).is_some_and(|cost| cost != 0 && cost != UNREACHED) {
        let place = cell_at(at.0, at.1, at.2);
        let slot = grid.slot(place.chunk).expect("held");
        let level = pool.level_of(slot, usize::from(place.column), place.rest).expect("a cell");
        let cell = pool.column(slot, usize::from(place.column))[level];
        let mut best: Option<(u32, At)> = None;
        for direction in 0..8 {
            let Some((layers, rest)) = cell.target(direction) else { continue };
            let [dx, dz] = crate::nav::DIRECTIONS[direction];
            let layer = (place.chunk.y + layers) * EDGE_I + i32::from(rest);
            let next = (at.0 + dx, at.1 + dz, layer);
            let Some(cost_next) = cost(field, pool, grid, next).filter(|&cost| cost != UNREACHED) else { continue };
            let total = cost_next + class.edge_cost(direction, layer - at.2);
            if best.is_none_or(|(least, _)| total < least) {
                best = Some((total, next));
            }
        }
        at = best.expect("a reached cell has a way on").1;
        path.push(at);
        assert!(path.len() < 500, "the route does not end");
    }
    path
}

/// A zombie class with the costs of rises and drops set.
fn class_with(rise: u16, drop: u16) -> BodyClass {
    BodyClass { costs: EdgeCosts { rise, drop, ..COSTS }, ..zombie_class() }
}

fn reaches(class: BodyClass, scene: &Scene, goal: At, from: At) -> (Option<u32>, Field, GraphPool, Grid) {
    let grid = Grid::of(EXTENT);
    let mut pool = built(class, &grid, scene);
    let field = field_for(&class, &mut pool, &grid, scene, EXTENT, goal_at(goal));
    (cost(&field, &pool, &grid, from), field, pool, grid)
}

#[test]
fn a_drop_is_followed_down_and_never_offered_up() {
    // A platform two layers (1 m) over the floor on x < 16, within the 1.5 m drop limit.
    let scene = Scene::flat().with([-64, 4, -64], [15, 5, 95]);
    let platform = (10, 16, 6);
    let ground = (22, 16, 4);
    let (down, field, pool, grid) = reaches(zombie_class(), &scene, ground, platform);
    let down = down.expect("a cell");
    assert!(down > 0 && down != UNREACHED, "the platform reaches the ground it drops to");
    let path = route(&field, &pool, &grid, platform);
    assert_eq!(path.last(), Some(&ground));
    assert!(path.windows(2).any(|pair| pair[1].2 < pair[0].2), "by a drop: {path:?}");
    let (up, ..) = reaches(zombie_class(), &scene, platform, ground);
    assert_eq!(up, Some(UNREACHED), "the ground does not reach the platform: a rise of two blocks is a wall");
}

#[test]
fn a_drop_past_the_limit_is_offered_neither_way() {
    // Four layers (2 m) over the floor, past 1.5 m.
    let scene = Scene::flat().with([-64, 4, -64], [15, 7, 95]);
    let (down, ..) = reaches(zombie_class(), &scene, (22, 16, 4), (10, 16, 8));
    assert_eq!(down, Some(UNREACHED));
}

/// A ridge one layer high across the way at x = 14, with a gap three voxels wide from z = 14.
fn ridge() -> Scene {
    Scene::flat().with([14, 4, -64], [14, 4, 13]).with([14, 4, 17], [14, 4, 95])
}

#[test]
fn the_cheaper_route_is_taken_where_the_shorter_costs_more() {
    let (start, goal) = ((10, 6, 4), (20, 6, 4));
    // Over the ridge is ten steps and a rise and a drop; round it by the gap is twenty-eight steps.
    let (dear, field, pool, grid) = reaches(class_with(100, 100), &ridge(), goal, start);
    assert_eq!(dear, Some(28 * 10));
    let path = route(&field, &pool, &grid, start);
    assert!(path.iter().any(|&(x, z, _)| (13..=15).contains(&x) && z == 15), "through the gap: {path:?}");
    assert!(path.iter().all(|&(.., layer)| layer == 4), "never on the ridge: {path:?}");

    let (cheap, field, pool, grid) = reaches(class_with(30, 30), &ridge(), goal, start);
    assert_eq!(cheap, Some(10 * 10 + 30 + 30));
    let path = route(&field, &pool, &grid, start);
    assert!(path.iter().any(|&(.., layer)| layer == 5), "over the ridge: {path:?}");
}

/// One place, whose graph and field a build of one unit a tick finishes in a few thousand ticks.
const ONE: [i32; 3] = [1, 1, 1];

#[test]
fn a_goal_that_moves_every_tick_still_completes_every_build_at_a_budget_of_one() {
    let class = zombie_class();
    let scene = Scene::flat();
    let grid = Grid::of(ONE);
    // The goal is somewhere else on every tick; a build takes the goal of the tick it starts on.
    let goal_of = |tick: u32| (4 + i32::try_from(tick % 8).expect("a small number"), 8, 4);
    let mut pool = GraphPool::new(class, grid.chunks().len());
    let mut build = FieldBuild::new(&class, 1);
    let mut field = Field::new(&class, 1);
    // What each goal's field is, built whole in a pool of its own.
    let mut reference_pool = built(class, &grid, &scene);
    let mut reference = |goal: At| field_for(&class, &mut reference_pool, &grid, &scene, ONE, goal_at(goal));

    let mut snapshot = goal_of(0);
    build.start(Grid::field_box(ONE), goal_at(snapshot)).expect("starts");
    let (mut started, mut completed) = (0, Vec::new());
    for tick in 0..400_000 {
        let mut budget = 1;
        let progress = build.advance(&mut pool, &grid, &scene, &mut budget);
        if progress == Progress::Done {
            build.finish_into(&mut field);
            assert_eq!(field.goal(), Some(goal_at(snapshot)), "the field is of the goal the build started with");
            assert_eq!(
                field.costs(),
                reference(snapshot).costs(),
                "and its costs are that goal's, not those of an earlier build left in the slab"
            );
            completed.push(tick - started);
            if completed.len() == 6 {
                break;
            }
            snapshot = goal_of(tick);
            started = tick;
            build.start(Grid::field_box(ONE), goal_at(snapshot)).expect("starts");
        } else {
            assert_eq!(progress, Progress::Pending, "a unit a tick is never enough to finish a build early");
        }
    }
    assert_eq!(completed.len(), 6, "every build completes though the goal never stands still: {completed:?}");
    assert!(completed.iter().all(|&ticks| ticks > 1000), "each took many ticks at a unit each: {completed:?}");
    assert!(completed[1..].iter().all(|&ticks| ticks < completed[0]), "later builds skip the graph: {completed:?}");
}

/// Builds the field of `goal` handing the build `split` units a call, in a pool of its own: the field, and the
/// units the calls spent in all, which no call may take past what it was given.
fn built_in_splits(class: BodyClass, scene: &Scene, goal: At, split: u32) -> (Field, u64) {
    let grid = Grid::of(EXTENT);
    let mut pool = GraphPool::new(class, grid.chunks().len());
    let places = usize::try_from(EXTENT.iter().product::<i32>()).expect("places");
    let mut build = FieldBuild::new(&class, places);
    let mut field = Field::new(&class, places);
    build.start(Grid::field_box(EXTENT), goal_at(goal)).expect("starts");
    let mut spent = 0;
    loop {
        let mut left = split;
        let progress = build.advance(&mut pool, &grid, scene, &mut left);
        spent += u64::from(split - left);
        if progress == Progress::Done {
            break;
        }
        assert_eq!(progress, Progress::Pending);
        assert_eq!(left, 0, "a build that is not done has spent what it was given, to the unit");
    }
    build.finish_into(&mut field);
    (field, spent)
}

#[test]
fn the_field_is_the_same_over_two_builds_and_over_budget_splits() {
    let scene = ridge().with([20, 4, 20], [21, 5, 24]);
    let goal = (20, 6, 4);
    let class = zombie_class();
    let (whole, work) = built_in_splits(class, &scene, goal, u32::MAX);
    assert_eq!(whole.costs(), built_in_splits(class, &scene, goal, u32::MAX).0.costs(), "two builds");
    // Splits that are no multiple of a graph step's price, one short of it, and past it.
    for split in [1, 7, GRAPH_UNIT - 1, GRAPH_UNIT, GRAPH_UNIT + 1, 500] {
        let (field, spent) = built_in_splits(class, &scene, goal, split);
        assert_eq!(whole.costs(), field.costs(), "{split} units a call");
        assert_eq!(spent, work, "{split} units a call do the work of the whole build, no more and no less");
    }
    assert!(whole.costs().iter().any(|&cost| cost != 0 && cost != UNREACHED));
}

/// Prototype: the direction a descent takes from each cell `field` answers for, by `field` alone.
fn steps_of(field: &Field, pool: &GraphPool, grid: &Grid) -> Vec<(ChunkPos, usize, usize, u32, Option<usize>)> {
    let class = *pool.class();
    let step = |chunk: ChunkPos, column: usize, level: usize| {
        let slot = grid.slot(chunk).expect("held");
        let cell = pool.column(slot, column)[level];
        let (x, z) = (i32::try_from(column).expect("a column") % EDGE_I, i32::try_from(column).expect("one") / EDGE_I);
        let totals = (0..8).filter_map(|direction| {
            let (layers, rest) = cell.target(direction)?;
            let [dx, dz] = crate::nav::DIRECTIONS[direction];
            let to = [chunk.x * EDGE_I + x + dx, chunk.z * EDGE_I + z + dz];
            let layer = (chunk.y + layers) * EDGE_I + i32::from(rest);
            let next = cost_from(field, pool, grid, to[0], to[1], layer).filter(|&cost| cost != UNREACHED)?;
            Some((next + class.edge_cost(direction, layer - chunk.y * EDGE_I - i32::from(cell.rest)), direction))
        });
        totals.min().map(|(_, direction)| direction)
    };
    // At the goal itself it has arrived.
    let stepped = |(chunk, column, level, cost)| {
        (chunk, column, level, cost, (cost != 0).then(|| step(chunk, column, level).expect("a way on")))
    };
    field.answered().map(stepped).collect()
}

#[test]
fn a_drawn_build_answers_as_the_whole_field_wherever_it_stops_whatever_a_step_costs() {
    let scene = ridge().with([20, 4, 20], [21, 5, 24]);
    let (goal, grid) = ((6, 6, 4), Grid::of(EXTENT));
    let places = usize::try_from(EXTENT.iter().product::<i32>()).expect("places");
    // As content has it, a straight step dearer than a diagonal, and a diagonal dearer than the two steps round it.
    for (walk, diagonal) in [(10, 14), (30, 10), (10, 30)] {
        let class = BodyClass { costs: EdgeCosts { walk, diagonal, rise: 5, drop: 5 }, ..zombie_class() };
        let mut pool = built(class, &grid, &scene);
        let whole = field_for(&class, &mut pool, &grid, &scene, EXTENT, goal_at(goal));
        let whole_steps = steps_of(&whole, &pool, &grid);
        for stood in [vec![[28, 27]], vec![[24, 6], [27, 9]], vec![[6, 6]], vec![[-900, 40], [2, 25]]] {
            let near = Near::of(&class, Grid::field_box(EXTENT), stood.iter().copied());
            for (stop, split) in [(1, 500), (4, 1), (9, 7), (20, 500), (45, 90), (u32::MAX, 7), (u32::MAX, u32::MAX)] {
                let mut build = FieldBuild::new(&class, places);
                let mut field = Field::new(&class, places);
                build.start(Grid::field_box(EXTENT), goal_at(goal)).expect("starts");
                build.draw_to(near);
                let (mut looks, mut owed) = (0u32, 0);
                loop {
                    let mut left = split;
                    // Each look costs forty units: more than the least of these budgets hold.
                    let progress = build.advance_until(&mut pool, &grid, &scene, &mut left, |build, _, left| {
                        assert!(*left > 0, "a look begins with something left");
                        looks += 1;
                        for &(chunk, column, level, cost, _) in whole_steps.iter().step_by(97) {
                            let settled = build.settled(chunk, column, level);
                            assert!(settled == UNREACHED || settled == cost, "a build under way answers {settled}");
                        }
                        Looked { enough: looks == stop, units: 40 }
                    });
                    owed += u64::from(build.take_debt());
                    if progress == Progress::Done {
                        break;
                    }
                    assert_eq!((progress, left), (Progress::Pending, 0));
                }
                assert!(looks > 0);
                assert!(split >= 40 || owed >= u64::from(40 - split) * u64::from(looks), "what a budget did not hold");
                assert!(split != u32::MAX || owed == 0);
                build.finish_into(&mut field);
                let steps = steps_of(&field, &pool, &grid);
                assert!(!steps.is_empty());
                if stop == u32::MAX {
                    assert_eq!(steps.len(), whole_steps.len(), "one not stopped answers for every cell");
                }
                for step in &steps {
                    assert!(whole_steps.contains(step), "walk {walk} diagonal {diagonal} to {stood:?}: {step:?}");
                }
            }
        }
    }
}

#[test]
fn a_straight_step_dearer_than_a_diagonal_one_is_settled_in_order() {
    // The queue's ring is as long as the dearest edge, whichever of the two it is: a straight step of 30 and
    // a diagonal of 10 on flat ground, with the distances worked by hand from the goal at (10, 10).
    let class = BodyClass { costs: EdgeCosts { walk: 30, diagonal: 10, rise: 5, drop: 5 }, ..zombie_class() };
    assert_eq!(class.max_edge_cost(), 35);
    let scene = Scene::flat();
    let goal = (10, 10, 4);
    let (_, whole, pool, grid) = reaches(class, &scene, goal, goal);
    let by_hand = [
        ((10, 10), 0),
        ((11, 11), 10), // a diagonal
        ((12, 10), 20), // two diagonals, there and back across the row
        ((11, 10), 30), // one straight step, no diagonal reaches a neighbour in one
        ((12, 12), 20),
        ((13, 10), 50), // two diagonals and a straight step
        ((14, 10), 40), // four diagonals
    ];
    for ((x, z), cost_by_hand) in by_hand {
        assert_eq!(cost(&whole, &pool, &grid, (x, z, 4)), Some(cost_by_hand), "from ({x}, {z})");
    }
    for split in [1, 7, 500] {
        let (split_field, _) = built_in_splits(class, &scene, goal, split);
        assert_eq!(whole.costs(), split_field.costs(), "{split} units a call");
    }
}
