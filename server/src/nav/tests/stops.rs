//! A field stops at its followers (DESIGN.md): where a drawn build ends, what a stopped field answers, who a build
//! waits for, and what becomes of one it does not cover.

use mork_core::actors::position::MorkPosition;
use mork_core::world::ChunkPos;

use super::goals::{Land, at};
use super::turns::{Chase, narrow, on_a_shelf, on_ground};
use super::{Grid, Scene, build_whole, built, cell_at, field_for, navigator_route, zombie_class};
use crate::nav::descent::{Standing, descend, narrow_within};
use crate::nav::{BodyClass, CellRef, EdgeCosts, Field, FieldBuild, GraphPool, Heading, Near, Progress, UNREACHED};

fn navigator_costs() -> EdgeCosts {
    let route = navigator_route();
    EdgeCosts { walk: route.walk_cost, diagonal: route.diagonal_cost, rise: route.rise_cost, drop: route.drop_cost }
}

/// The zombie's class with the navigator's costs.
fn navigator_class() -> BodyClass {
    BodyClass { costs: navigator_costs(), ..zombie_class() }
}

/// The column of `cell`, in voxels across.
fn across(cell: CellRef) -> [i32; 2] {
    [cell.chunk.x * 16 + i32::from(cell.column % 16), cell.chunk.z * 16 + i32::from(cell.column / 16)]
}

/// The least a walk from `at` to the bounds of `stood` can cost, worked out apart from the build: a straight column
/// is the cheaper of a plain step and a diagonal one, a diagonal column the cheaper of a diagonal step and two plain.
fn least(costs: EdgeCosts, stood: &[[i32; 2]], at: [i32; 2]) -> u32 {
    let far = |axis: usize| {
        let low = stood.iter().map(|one| one[axis]).min().expect("a follower");
        let high = stood.iter().map(|one| one[axis]).max().expect("a follower");
        (low - at[axis]).max(at[axis] - high).max(0).unsigned_abs()
    };
    let (walk, diagonal) = (u32::from(costs.walk), u32::from(costs.diagonal));
    let (most, fewest) = (far(0).max(far(1)), far(0).min(far(1)));
    walk.min(diagonal) * (most - fewest) + diagonal.min(2 * walk) * fewest
}

/// Every cell of the graphs of `grid`.
fn cells<'a>(pool: &'a GraphPool, grid: &'a Grid) -> impl Iterator<Item = (CellRef, Standing)> + 'a {
    grid.chunks().iter().enumerate().flat_map(move |(place, &chunk)| {
        (0..256usize).flat_map(move |column| {
            pool.column(place, column).iter().enumerate().map(move |(level, cell)| {
                let named = CellRef { chunk, column: u8::try_from(column).expect("a column"), rest: cell.rest };
                (named, Standing { chunk, place, column, level })
            })
        })
    })
}

const EXTENT: [i32; 3] = [3, 2, 3];

/// A floor, a platform that can only be dropped from, a stair up to a deck in the layer of chunks above, and a wall
/// with a way through two voxels wide.
fn scene() -> Scene {
    let mut scene =
        Scene::flat().with([-64, 4, -64], [6, 5, 30]).with([26, 4, -64], [26, 9, 20]).with([26, 4, 23], [26, 9, 95]);
    for step in 0..14 {
        scene = scene.with([30 + step, 4, 30], [30 + step, 4 + step, 36]);
    }
    scene.with([44, 17, 20], [47, 17, 47])
}

/// The field of `scene()` for `goal`, drawn to `stood` and ended at the first look at `past` or later.
fn stopped_field(class: &BodyClass, pool: &mut GraphPool, goal: CellRef, stood: &[[i32; 2]], past: u32) -> Field {
    let grid = Grid::of(EXTENT);
    let places = usize::try_from(EXTENT.iter().product::<i32>()).expect("places");
    let (mut build, mut field) = (FieldBuild::new(class, places), Field::new(class, places));
    let area = Grid::field_box(EXTENT);
    build.start(area, goal).expect("the goal is in the box");
    build.draw(Near::of(area, stood.iter().copied()));
    let ground = scene();
    loop {
        match build.advance(pool, &grid, &ground, &mut u32::MAX.clone()) {
            Progress::Look => {
                let stop = build.now() >= past;
                build.looked(stop);
            }
            Progress::Done => break,
            other => panic!("{other:?}"),
        }
    }
    build.finish_into(&mut field);
    field
}

#[test]
fn a_stopped_field_answers_as_the_whole_field_does_and_nowhere_from_its_stop_on() {
    let grid = Grid::of(EXTENT);
    let goal = cell_at(20, 22, 4);
    let route = navigator_costs();
    for costs in [route, EdgeCosts { diagonal: 7, ..route }, EdgeCosts { diagonal: 25, ..route }] {
        let class = BodyClass { costs, ..zombie_class() };
        let mut pool = built(class, &grid, &scene());
        let whole = field_for(&class, &mut pool, &grid, &scene(), EXTENT, goal);
        let (mut answered, mut kept_back, mut through, mut on_the_deck) = (0u32, 0u32, 0u32, 0u32);
        // Followers near, at the box's edge, and on the deck.
        for stood in [&[[23, 22]][..], &[[47, 47]], &[[0, 0], [30, 8]], &[[46, 30], [18, 40]]] {
            for past in [1, 90, 200, 330, 470, 700] {
                let field = stopped_field(&class, &mut pool, goal, stood, past);
                let end = field.stopped_at().unwrap_or(UNREACHED);
                for (cell, from) in cells(&pool, &grid) {
                    let full = whole.cost(from.chunk, from.column, from.level);
                    let under = full != UNREACHED && full + least(costs, stood, across(cell)) < end;
                    let cost = field.cost(from.chunk, from.column, from.level);
                    assert_eq!(cost, if under { full } else { UNREACHED }, "{costs:?} {stood:?} {past}: {cell:?}");
                    if !under {
                        kept_back += u32::from(full != UNREACHED);
                        continue;
                    }
                    answered += 1;
                    on_the_deck += u32::from(from.chunk.y == 1);
                    if full == 0 {
                        continue;
                    }
                    let step = |field: &Field| {
                        descend(&pool, field, &grid, from)
                            .step
                            .map(|step| (step.at.chunk, step.at.column, step.at.level, step.rest))
                    };
                    assert_eq!(step(&field), step(&whole), "{costs:?} {stood:?} {past}: the way from {cell:?}");
                    let narrow = |field: &Field| narrow_within(&pool, field, &grid, from, 6);
                    assert_eq!(narrow(&field), narrow(&whole), "{costs:?} {stood:?} {past}: ahead of {cell:?}");
                    through += u32::from(narrow(&whole));
                }
            }
        }
        assert!(answered > 0 && kept_back > 0 && through > 0 && on_the_deck > 0, "{costs:?}");
    }
}

#[test]
fn what_a_build_says_as_it_goes_is_what_the_whole_field_says() {
    let grid = Grid::of(EXTENT);
    let goal = cell_at(20, 22, 4);
    let class = BodyClass { costs: EdgeCosts { diagonal: 25, ..navigator_costs() }, ..zombie_class() };
    let mut pool = built(class, &grid, &scene());
    let whole = field_for(&class, &mut pool, &grid, &scene(), EXTENT, goal);
    let area = Grid::field_box(EXTENT);
    let mut build = FieldBuild::new(&class, usize::try_from(EXTENT.iter().product::<i32>()).expect("places"));
    build.start(area, goal).expect("the goal is in the box");
    build.draw(Near::of(area, [[46, 30], [18, 40]].into_iter()));
    let (mut answered, mut looks) = (0u32, 0u32);
    loop {
        match build.advance(&mut pool, &grid, &scene(), &mut u32::MAX.clone()) {
            // At every look, everything it answers is read.
            Progress::Look => {
                looks += 1;
                for (cell, from) in cells(&pool, &grid) {
                    let Some((cost, _)) = build.settled(from.chunk, from.column, from.level) else { continue };
                    assert_eq!(cost, whole.cost(from.chunk, from.column, from.level), "{cell:?}");
                    answered += 1;
                    if cost != 0 {
                        let step = |found: Option<crate::nav::descent::Step>| {
                            found.map(|step| (step.at.chunk, step.at.column, step.at.level, step.rest))
                        };
                        let read = descend(&pool, &build, &grid, from).step;
                        assert_eq!(step(read), step(descend(&pool, &whole, &grid, from).step), "from {cell:?}");
                    }
                }
                build.looked(false);
            }
            Progress::Done => break,
            other => panic!("{other:?}"),
        }
    }
    assert!(looks > 10 && answered > 0, "{looks} {answered}");
}

/// The graphs of `land`'s places.
fn graphs_of(class: BodyClass, land: &Land) -> GraphPool {
    let mut pool = GraphPool::new(class, land.places.len());
    for (place, chunk) in land.places.iter().enumerate() {
        if let Some(chunk) = *chunk {
            build_whole(&mut pool, place, chunk, land);
        }
    }
    pool
}

/// The units the settling of a build of `chase`'s class takes, over built graphs, from its start for `goal`, drawn
/// to `stood`, to its end at `stop`.
fn settling_units(chase: &Chase, class: BodyClass, goal: CellRef, stood: &[[i32; 2]], stop: u32) -> u64 {
    let mut pool = graphs_of(class, &chase.land);
    let mut build = FieldBuild::new(&class, 27);
    let origin = ChunkPos::new(goal.chunk.x - 1, goal.chunk.y - 1, goal.chunk.z - 1);
    let area = crate::nav::FieldBox { origin, extent: [3, 3, 3] };
    build.start(area, goal).expect("the goal is in the box");
    build.draw(Near::of(area, stood.iter().copied()));
    let mut units = 0;
    loop {
        let mut budget = u32::MAX;
        let progress = build.advance(&mut pool, &chase.land, &chase.land, &mut budget);
        units += u64::from(u32::MAX - budget);
        match progress {
            Progress::Look => {
                let ends = build.now() >= stop;
                build.looked(ends);
            }
            Progress::Done => return units,
            other => panic!("{other:?}"),
        }
    }
}

/// The first look at or past `key`: looks come at every plain step past the goal's key.
fn look_at_or_past(goal_key: u32, key: u32) -> u32 {
    goal_key + (key - goal_key).div_ceil(10) * 10
}

#[test]
fn a_build_stops_at_the_first_look_six_steps_past_its_farthest_follower_at_every_budget() {
    // Corners, so that each stands in the cell of that corner; several at one distance.
    let stands: [[f32; 2]; 7] =
        [[37.0, 40.0], [34.0, 43.0], [31.0, 40.0], [37.0, 43.0], [31.0, 37.0], [36.0, 39.0], [34.0, 37.0]];
    let player = on_ground(34.0, 40.0);
    let mut chase = Chase::new(navigator_class(), Land::of([5, 2, 5]), stands.len());
    chase.routes.build_every_graph(&chase.land);
    let goal = chase.goal(&player);
    let stood: Vec<[i32; 2]> = stands.iter().map(|&[x, z]| across(chase.goal(&on_ground(x, z)))).collect();
    let goal_key = least(navigator_costs(), &stood, across(goal));
    // Flat ground with nothing on it: straight steps, and diagonal ones for as far as both axes differ.
    let keys: Vec<u32> = stood
        .iter()
        .map(|at| {
            let [dx, dz] = [0, 1].map(|axis| (at[axis] - across(goal)[axis]).unsigned_abs());
            14 * dx.min(dz) + 10 * (dx.max(dz) - dx.min(dz))
        })
        .collect();
    let farthest = *keys.iter().max().expect("followers");
    let stop = look_at_or_past(goal_key, farthest + 60);
    assert!(stop > farthest + 60, "the farthest key is off the looks' beat, so that a stop early shows");
    // A follower costs a unit at each look up to the one that finds it: the first past its key.
    let looks: u64 = keys.iter().map(|key| u64::from((key - goal_key) / 10 + 1)).sum();
    let work = settling_units(&chase, navigator_class(), goal, &stood, stop) + looks;

    for first in 1..=u32::try_from(work).expect("a small build") {
        chase.hunters.iter_mut().for_each(|hunter| *hunter = None);
        chase.tick();
        let before = chase.routes.stats().work_units;
        for (id, &[x, z]) in stands.iter().enumerate() {
            chase.hunters[id] = Some((player, on_ground(x, z)));
        }
        chase.routes.set_budget(first);
        chase.tick();
        chase.routes.set_budget(1 << 20);
        chase.serve(0);
        chase.tick();
        assert_eq!(chase.routes.stopped_at(0), Some(stop), "{first} units on the first tick");
        assert_eq!(chase.routes.stats().work_units - before, work, "{first} units on the first tick");
    }
}

#[test]
fn a_look_that_costs_more_than_a_ticks_budget_is_paid_for_before_other_work() {
    const FROZEN: usize = 40;
    let [player, other] = [on_ground(34.0, 40.0), on_ground(20.0, 20.0)];
    let mut chase = Chase::new(navigator_class(), Land::of([5, 2, 5]), FROZEN + 2);
    chase.routes.build_every_graph(&chase.land);
    let goal = chase.goal(&player);
    // One who stands in a cell, and many beyond the box, who are looked for at every look and never found.
    let mut stood = vec![across(chase.goal(&on_ground(38.0, 40.0)))];
    stood.extend([[63, 40]; FROZEN]);
    chase.routes.set_budget(3);
    chase.hunters[0] = Some((player, on_ground(38.0, 40.0)));
    for id in 1..=FROZEN {
        chase.hunters[id] = Some((player, on_ground(70.0, 40.0)));
    }
    chase.tick();
    let goal_key = least(navigator_costs(), &stood, across(goal));
    let stop = look_at_or_past(goal_key, 40 + 60);
    let looks_made = u64::from((stop - goal_key) / 10);
    let found_by = u64::from((40 - goal_key) / 10 + 1);
    let work = settling_units(&chase, navigator_class(), goal, &stood, stop) + looks_made * FROZEN as u64 + found_by;

    chase.hunters[FROZEN + 1] = Some((other, on_ground(24.0, 20.0)));
    let mut indebted = 0;
    let next = chase.goal(&other);
    for _ in 0..20_000 {
        let (owed, spent) = (chase.routes.debt(0), chase.routes.stats().work_units);
        let built = chase.routes.build_of(0);
        chase.tick();
        if owed >= 3 {
            indebted += 1;
            assert_eq!(chase.routes.stats().work_units - spent, 3, "the debt is paid first, and no more than given");
            // The next build starts, and settles nothing.
            let now = chase.routes.build_of(0);
            assert!(
                now == built || built.is_some_and(|(of, _)| now.is_some_and(|(to, _)| of != to)),
                "{built:?} {now:?}"
            );
        }
        if chase.routes.stopped_at(0).is_some() && chase.routes.debt(0) == 0 {
            break;
        }
    }
    assert!(indebted > 50, "{indebted} ticks in debt");
    assert_eq!(chase.routes.stopped_at(0), Some(stop));
    // What the second build has had since is its own.
    assert_eq!(chase.routes.build_of(0).map(|(of, _)| of), Some(next));
    chase.hunters[FROZEN + 1] = None;
    let spent = chase.routes.stats().work_units;
    assert!(spent >= work && spent < work + 3, "{spent} units for {work}");
}

#[test]
fn what_one_classs_looks_owe_takes_nothing_from_anothers_turn() {
    const FROZEN: usize = 40;
    let mut chase = Chase::of_classes(&[zombie_class(), narrow()], Land::of([5, 2, 5]), FROZEN + 2);
    chase.routes.build_every_graph(&chase.land);
    chase.routes.set_budget(3);
    // The first class: one who stands in a cell, and many beyond the box, looked for at every look and never found.
    chase.hunters[0] = Some((on_ground(34.0, 40.0), on_ground(38.0, 40.0)));
    for id in 1..=FROZEN {
        chase.hunters[id] = Some((on_ground(34.0, 40.0), on_ground(70.0, 40.0)));
    }
    until(&mut chase, 2000, |chase| chase.routes.debt(0) > 3);
    // The second, whose build is a long one.
    chase.kinds[FROZEN + 1] = 1;
    chase.hunters[FROZEN + 1] = Some((on_ground(20.0, 20.0), on_ground(60.0, 60.0)));
    chase.tick();

    let (mut its_own, mut the_others) = (0, 0);
    for _ in 0..2000 {
        let (owed, spent) = (chase.routes.debt(0), chase.routes.stats().work_units);
        if owed < 3 || chase.routes.route_of(FROZEN + 1).is_some() {
            break;
        }
        chase.tick();
        assert!(chase.routes.stats().work_units - spent <= 3, "no more than given");
        // The classes go first in turn, by the tick.
        if chase.tick % 2 == 1 {
            assert_eq!(chase.routes.debt(0), owed, "tick {}: the second class goes first", chase.tick);
            the_others += 1;
        } else {
            assert_eq!(chase.routes.debt(0), owed - 3, "tick {}: the debt is paid before other work", chase.tick);
            its_own += 1;
        }
    }
    assert!(its_own >= 3 && the_others >= 3, "{its_own} and {the_others} ticks seen in debt");
}

#[test]
fn a_field_its_last_follower_leaves_by_a_placement_is_let_go_on_that_tick() {
    let mut chase = flat(2);
    let [first, second] = [on_ground(34.0, 40.0), on_ground(24.0, 40.0)];
    chase.hunters[0] = Some((first, on_ground(38.0, 40.0)));
    chase.serve(0);
    // It keeps the first field while the second is built, and the placement moves it off.
    chase.hunters[0] = Some((second, on_ground(38.0, 40.0)));
    chase.tick();
    assert!(chase.routes.route_of(0).is_some() && !chase.has_its_own(0), "it keeps the first field");
    chase.serve(0);
    assert_eq!(chase.routes.stats().slots_in_use, 1, "no field that nobody follows");
    // One who turns to the first goal now finds none to share, and none of the marks of those who left.
    chase.hunters[1] = Some((first, on_ground(38.0, 40.0)));
    let shared = chase.routes.stats().routes_shared;
    chase.tick();
    assert_eq!((chase.routes.route_of(1), chase.routes.stats().routes_shared), (None, shared));
}

/// Ticks until `done`, within `ticks`.
fn until(chase: &mut Chase, ticks: u32, mut done: impl FnMut(&mut Chase) -> bool) {
    for _ in 0..ticks {
        if done(chase) {
            return;
        }
        chase.tick();
    }
    assert!(done(chase), "not within {ticks} ticks");
}

fn flat(hunters: usize) -> Chase {
    let mut chase = Chase::flat(hunters);
    chase.routes.build_every_graph(&chase.land);
    chase
}

fn headed(chase: &mut Chase, id: usize) -> bool {
    chase.heading(id) != Heading::Lost
}

/// The player at voxel 34 along x: its field's box is voxels 16 to 63.
fn player() -> MorkPosition {
    on_ground(34.0, 40.0)
}

fn along(x: f32) -> MorkPosition {
    on_ground(x, 40.0)
}

#[test]
fn a_follower_on_ground_nobody_built_has_a_heading_once_the_field_is_placed() {
    // On a shelf whose own layer of chunks no search comes to, with its nearest cell far below.
    let (mut chase, player, edge) = on_a_shelf(2);
    chase.hunters[0] = Some((player, on_ground(12.5, 24.5)));
    chase.hunters[1] = Some((player, edge));
    until(&mut chase, 500, |chase| chase.has_its_own(1));
    assert!(headed(&mut chase, 1), "headed as the field is placed, having asked for nothing itself");
    assert!(headed(&mut chase, 0));

    // And far along the flat, where the search for the near one never comes: passed over, or given a stand-in, it
    // would be left out.
    let mut chase = Chase::flat(2);
    chase.hunters[0] = Some((self::player(), along(36.0)));
    chase.hunters[1] = Some((self::player(), along(60.0)));
    until(&mut chase, 500, |chase| chase.has_its_own(1));
    assert!(headed(&mut chase, 1));
}

#[test]
fn a_follower_who_walks_on_is_looked_for_where_it_stands_by_then() {
    let mut chase = flat(1);
    chase.routes.set_budget(8);
    chase.hunters[0] = Some((player(), along(42.0)));
    chase.tick();
    chase.hunters[0] = Some((player(), along(60.0)));
    until(&mut chase, 2000, |chase| chase.has_its_own(0));
    assert!(headed(&mut chase, 0));
}

#[test]
fn a_build_waits_for_nobody_it_has_found_and_covers_one_who_joins() {
    let mut chase = flat(4);
    chase.routes.set_budget(16);
    // One near, one far, and one who leaves.
    for (id, x) in [(0, 38.0), (1, 46.0), (2, 36.0)] {
        chase.hunters[id] = Some((player(), along(x)));
    }
    until(&mut chase, 500, |chase| chase.routes.found(0));
    assert!(!chase.routes.found(1), "the far one is still looked for");
    chase.hunters[0] = Some((player(), along(62.0)));
    chase.hunters[2] = None;
    chase.hunters[3] = Some((player(), along(52.0)));
    until(&mut chase, 2000, |chase| chase.has_its_own(1));
    // The joiner is the farthest: 18 steps to it, and 6 past what the bounds of where they stood add to that.
    assert_eq!(chase.routes.stopped_at(1), Some(300));
    assert!(headed(&mut chase, 1) && headed(&mut chase, 3));
    assert!(!headed(&mut chase, 0), "it walked off once found, and holds nothing back");
}

#[test]
fn a_change_of_ground_looks_again_for_one_it_had_found() {
    let mut chase = flat(2);
    chase.routes.set_budget(16);
    chase.hunters[0] = Some((player(), along(38.0)));
    chase.hunters[1] = Some((player(), along(52.0)));
    until(&mut chase, 500, |chase| chase.routes.found(0));
    assert!(!chase.routes.found(1));
    // It walks past where this build would stop, and then the ground changes.
    chase.hunters[0] = Some((player(), along(62.0)));
    // Under the goal, which the search has read; the floor there stays as it was.
    chase.routes.edited(&chase.land, [34, 3, 40]);
    chase.routes.set_budget(1 << 20);
    until(&mut chase, 500, |chase| chase.has_its_own(0));
    assert_eq!(chase.routes.stats().builds_restarted, 1);
    assert!(headed(&mut chase, 0), "it is looked for again");
    assert!(headed(&mut chase, 1));
}

/// A wall across the straight way from the player to one at x = 42.
fn wall(chase: &mut Chase) {
    for z in 36..=44 {
        for y in 4..8 {
            chase.land.edits.insert([38, y, z], true);
            chase.routes.edited(&chase.land, [38, y, z]);
        }
    }
}

#[test]
fn a_change_of_ground_under_a_finished_build_is_covered_before_it_is_placed() {
    let stands = along(42.0);
    let cost = |chase: &Chase| chase.routes.cost_at(0, &stands, &chase.land).expect("a route");
    let mut fresh = flat(1);
    wall(&mut fresh);
    fresh.hunters[0] = Some((player(), stands));
    fresh.serve(0);

    let mut chase = flat(1);
    chase.hunters[0] = Some((player(), stands));
    chase.tick();
    assert!(chase.routes.finished() && !chase.has_its_own(0), "the build has ended and is not placed");
    wall(&mut chase);
    chase.serve(0);
    assert_eq!(cost(&chase), cost(&fresh), "a field of the ground as it is");
    assert_eq!(chase.routes.stats().builds_restarted, 1);
}

#[test]
fn hunters_have_headings_once_edits_in_every_tick_stop() {
    let mut chase = flat(2);
    chase.routes.set_budget(64);
    chase.hunters[0] = Some((player(), along(38.0)));
    chase.hunters[1] = Some((player(), along(52.0)));
    for tick in 0..40 {
        chase.land.edits.insert([34, 4, 41], tick % 2 == 0);
        chase.routes.edited(&chase.land, [34, 4, 41]);
        chase.tick();
    }
    assert_eq!(chase.routes.stats().builds_completed, 0, "the edits hold every build back");
    until(&mut chase, 2000, |chase| headed(chase, 0) && headed(chase, 1));
}

#[test]
fn a_restart_of_one_classs_build_leaves_the_others_marks() {
    let mut chase = Chase::of_classes(&[zombie_class(), narrow()], Land::of([8, 2, 8]), 4);
    chase.routes.build_every_graph(&chase.land);
    chase.kinds = vec![0, 0, 1, 1];
    chase.routes.set_budget(32);
    let [here, there] = [on_ground(24.0, 24.0), on_ground(104.0, 104.0)];
    chase.hunters[0] = Some((here, on_ground(28.0, 24.0)));
    chase.hunters[1] = Some((here, on_ground(44.0, 24.0)));
    chase.hunters[2] = Some((there, on_ground(108.0, 104.0)));
    chase.hunters[3] = Some((there, on_ground(124.0, 104.0)));
    until(&mut chase, 1000, |chase| chase.routes.found(0) && chase.routes.found(2));
    assert!(!chase.routes.found(3), "the second class's build goes on");
    // It walks off, so that a second look for it would not find it at once.
    chase.hunters[2] = Some((there, on_ground(127.0, 127.0)));
    chase.routes.edited(&chase.land, [24, 3, 24]);
    chase.tick();
    assert_eq!(chase.routes.stats().builds_restarted, 1, "the first class's alone");
    assert!(chase.routes.found(2));
}

#[test]
fn one_on_ground_not_held_and_one_outside_the_box_hold_no_build_back() {
    let mut chase = flat(3);
    let frozen = on_ground(24.0, 56.0);
    let chunk = ChunkPos::new(1, 0, 3);
    let place = chase.land.leave(chunk);
    chase.tick();
    chase.hunters[0] = Some((player(), along(38.0)));
    chase.hunters[1] = Some((player(), frozen));
    chase.hunters[2] = Some((player(), along(70.0)));
    chase.serve(0);
    assert_eq!(chase.routes.stopped_at(0), Some(100), "six steps past the one that has a cell");
    let started = chase.routes.stats().builds_started;
    for _ in 0..50 {
        assert!(!headed(&mut chase, 1) && !headed(&mut chase, 2));
        chase.tick();
    }
    assert_eq!(chase.routes.stats().builds_started, started, "neither asks for another");
    chase.land.places[place] = Some(chunk);
    until(&mut chase, 500, |chase| headed(chase, 1));
}

/// A pillar too high to climb or drop from, whose top no route reaches.
fn pillar(chase: &mut Chase) -> MorkPosition {
    for x in 42..=45 {
        for z in 38..=41 {
            for y in 4..12 {
                chase.land.edits.insert([x, y, z], true);
            }
        }
    }
    at(44.0, 12.0, 40.0)
}

/// A wall between the player and one at x = 44, with the ways round it far off.
fn long_wall(chase: &mut Chase) -> MorkPosition {
    for z in 18..=61 {
        for y in 4..8 {
            chase.land.edits.insert([40, y, z], true);
        }
    }
    along(44.0)
}

/// Where the first field stops with followers at `near` (where given) and at the place `ground` puts up, beside one
/// who waits for another goal where `waiting`: the key it stopped at, and whether the one at that place is headed.
fn first_field(near: bool, waiting: bool, ground: fn(&mut Chase) -> MorkPosition) -> (Option<u32>, bool) {
    let mut chase = Chase::flat(3);
    let far = ground(&mut chase);
    chase.routes.build_every_graph(&chase.land);
    chase.routes.set_budget(64);
    chase.hunters[0] = near.then(|| (player(), along(36.0)));
    chase.hunters[1] = Some((player(), far));
    chase.tick();
    if waiting {
        chase.hunters[2] = Some((on_ground(20.0, 20.0), on_ground(24.0, 20.0)));
    }
    until(&mut chase, 2000, |chase| chase.has_its_own(1));
    let stopped = chase.routes.stopped_at(1);
    (stopped, headed(&mut chase, 1))
}

#[test]
fn a_build_that_has_found_somebody_ends_without_the_rest_only_while_another_waits() {
    let (stopped, headed) = first_field(true, true, pillar);
    assert!(stopped.is_some() && !headed, "a pack is not held up by one under a cliff: {stopped:?}");
    assert_eq!(first_field(false, true, pillar).0, None, "with none found it goes on");
    assert_eq!(first_field(true, false, pillar).0, None, "and while nobody waits");
    let (stopped, headed) = first_field(true, false, long_wall);
    assert!(headed, "one with a long way round has its heading: {stopped:?}");
    let (stopped, headed) = first_field(true, true, long_wall);
    assert!(stopped.is_some() && !headed, "unless another waits: {stopped:?}");
}

#[test]
fn one_that_cannot_be_reached_has_the_box_searched_once() {
    let mut chase = Chase::flat(1);
    let top = pillar(&mut chase);
    chase.routes.build_every_graph(&chase.land);
    chase.hunters[0] = Some((player(), top));
    chase.serve(0);
    assert_eq!(chase.routes.stopped_at(0), None, "the whole box");
    for _ in 0..100 {
        assert!(!headed(&mut chase, 0));
        chase.tick();
    }
    assert_eq!(chase.routes.stats().builds_started, 1);
    assert_eq!(chase.routes.stats().followers_missed, 0);
    chase.land.edits.insert([20, 4, 20], true);
    chase.routes.edited(&chase.land, [20, 4, 20]);
    for _ in 0..10 {
        chase.tick();
    }
    assert_eq!(chase.routes.stats().builds_started, 2, "until the ground changes");
}

/// Some ridges, so that the cheapest way to a cell is often not the first one found.
fn ridges(chase: &mut Chase) {
    for z in 24..=52 {
        chase.land.edits.insert([30, 4, z], true);
        chase.land.edits.insert([42, 4, z + 8], true);
    }
    for x in 30..=40 {
        chase.land.edits.insert([x, 4, 36], true);
    }
}

#[test]
fn a_follower_reads_the_build_where_it_has_settled_and_its_old_field_after_a_restart() {
    const PACK: usize = 144;
    let [old, new] = [on_ground(34.0, 30.0), on_ground(34.0, 50.0)];
    let stands: Vec<MorkPosition> = (0..PACK)
        .map(|id| {
            let along = |n: usize| 23.0 + 2.0 * f32::from(u8::try_from(n).expect("a few"));
            on_ground(along(id % 12), along(id / 12))
        })
        .collect();
    let dear = BodyClass { costs: EdgeCosts { diagonal: 25, ..navigator_costs() }, ..zombie_class() };
    let pack = |goal: MorkPosition| {
        let mut chase = Chase::new(dear, Land::of([5, 2, 5]), PACK);
        ridges(&mut chase);
        chase.routes.build_every_graph(&chase.land);
        for (id, &stands) in stands.iter().enumerate() {
            chase.hunters[id] = Some((goal, stands));
        }
        chase
    };
    let headings = |chase: &mut Chase| (0..PACK).map(|id| chase.heading(id)).collect::<Vec<_>>();
    let mut placed = pack(new);
    placed.serve(0);
    let last = headings(&mut placed);

    let mut chase = pack(old);
    chase.serve(0);
    let first = headings(&mut chase);
    assert!(first.iter().filter(|&&heading| heading != Heading::Lost).count() > PACK / 2);
    let turn = |chase: &mut Chase| {
        for (hunter, &stands) in chase.hunters.iter_mut().zip(&stands) {
            *hunter = Some((new, stands));
        }
    };
    turn(&mut chase);
    // A cell a tick or so, so that the headings are read after each.
    chase.routes.set_budget(8);
    let mut early = 0;
    for _ in 0..5000 {
        chase.tick();
        if chase.has_its_own(0) {
            break;
        }
        for (id, heading) in headings(&mut chase).into_iter().enumerate() {
            if chase.routes.found(id) {
                early += 1;
                assert_eq!(heading, last[id], "{id}: settled, so headed as the placed field heads it");
            } else {
                assert!(heading == first[id] || heading == last[id], "{id}: {heading:?} from a cost that may change");
            }
        }
    }
    assert!(chase.has_its_own(0) && early > 0);

    let mut chase = pack(old);
    chase.serve(0);
    turn(&mut chase);
    chase.routes.set_budget(400);
    until(&mut chase, 500, |chase| (0..PACK).any(|id| chase.routes.found(id)));
    chase.routes.set_budget(1);
    chase.routes.edited(&chase.land, [34, 3, 50]);
    chase.tick();
    assert_eq!(chase.routes.stats().builds_restarted, 1);
    assert_eq!(headings(&mut chase), first, "by the older field again");
}

/// One hunter by the player with a stopped field, and the far one that field does not cover.
fn one_uncovered(hunters: usize) -> Chase {
    let mut chase = flat(hunters);
    chase.hunters[0] = Some((player(), along(38.0)));
    chase.serve(0);
    chase
}

const FAR: f32 = 58.0;

#[test]
fn an_uncovered_follower_restarts_nothing_and_has_its_turn_though_all_others_leave() {
    let mut chase = one_uncovered(2);
    chase.routes.set_budget(64);
    chase.hunters[1] = Some((player(), along(FAR)));
    chase.tick();
    assert!(!headed(&mut chase, 1));
    chase.tick();
    assert!(chase.routes.build_of(0).is_some(), "its slot is built again");
    chase.hunters[0] = None;
    until(&mut chase, 500, |chase| headed(chase, 1));
    assert!(chase.routes.stats().followers_missed > 1, "it asked on many ticks");
    assert_eq!(chase.routes.stats().builds_restarted, 0);
    assert_eq!(chase.routes.stats().builds_started, 2);
}

#[test]
fn a_marked_slot_that_many_follow_has_its_turn_once_every_hunter_has_a_route() {
    let mut chase = one_uncovered(5);
    let other = on_ground(20.0, 20.0);
    for id in 1..3 {
        chase.hunters[id] = Some((player(), along(36.0)));
    }
    chase.routes.set_budget(64);
    chase.hunters[3] = Some((player(), along(FAR)));
    chase.hunters[4] = Some((other, on_ground(24.0, 20.0)));
    chase.tick();
    assert!(!headed(&mut chase, 3));
    let next = chase.goal(&other);
    assert_eq!(chase.routes.building(), Some(next), "the one without a route goes first");
    until(&mut chase, 1000, |chase| headed(chase, 3));
    assert!(headed(&mut chase, 4));
    assert_eq!(chase.routes.stats().builds_started, 3);
}

#[test]
fn one_whose_marked_slot_is_taken_has_its_goals_turn_and_the_slot_is_not_built_again() {
    let mut chase = one_uncovered(6);
    let [second, third] = [on_ground(20.0, 20.0), on_ground(60.0, 20.0)];
    chase.hunters[1] = Some((player(), along(FAR)));
    chase.tick();
    for id in 2..4 {
        chase.hunters[id] = Some((second, on_ground(24.0, 20.0)));
    }
    for id in 4..6 {
        chase.hunters[id] = Some((third, on_ground(56.0, 20.0)));
    }
    assert!(!headed(&mut chase, 1), "marked");
    chase.hunters[0] = None;
    // The second goal takes the free slot, and the third the marked one, which one alone follows.
    until(&mut chase, 500, |chase| chase.has_its_own(4));
    assert!(chase.has_its_own(2) && chase.routes.route_of(1).is_none(), "its slot is taken");
    // Those of the second goal leave, which frees a slot for it.
    chase.hunters[2] = None;
    chase.hunters[3] = None;
    until(&mut chase, 500, |chase| headed(chase, 1));
    for _ in 0..30 {
        chase.tick();
        assert!(headed(&mut chase, 1) && headed(&mut chase, 4));
    }
    let stats = chase.routes.stats();
    assert_eq!(stats.routes_released_by_saturation, 1, "its slot was taken");
    assert_eq!(stats.builds_started, 4, "the two new goals, and its own once more");
}

#[test]
fn a_hunter_on_a_field_that_is_not_its_goals_marks_nothing() {
    let mut chase = one_uncovered(2);
    chase.hunters[1] = Some((player(), along(36.0)));
    chase.tick();
    chase.routes.set_budget(8);
    let other = on_ground(20.0, 20.0);
    chase.hunters[0] = Some((other, along(FAR)));
    chase.tick();
    assert!(!headed(&mut chase, 0), "beyond where the field it still follows stopped");
    until(&mut chase, 2000, |chase| chase.has_its_own(0));
    for _ in 0..200 {
        chase.tick();
    }
    assert_eq!(chase.routes.stats().followers_missed, 0);
    assert_eq!(chase.routes.stats().builds_started, 2);
}
