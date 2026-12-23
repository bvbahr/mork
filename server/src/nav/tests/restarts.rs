//! A build starts over for a change of ground only where it reaches a column the build has read (DESIGN.md, A field
//! stops at its followers): an edit, a chunk that goes and one that comes, and what the field placed after them holds.

use mork_core::movement::Solids;
use mork_core::world::ChunkPos;

use super::goals::{Draws, Land};
use super::turns::{Chase, narrow, on_ground};
use super::zombie_class;
use crate::nav::{BodyClass, EDGE_I, GRAPH_UNIT, Places, reach_of};

/// The units the zombie's column of one cell costs: its scan, and each of its edges.
const COLUMN_UNITS: u32 = 9 * GRAPH_UNIT;

/// The chunks a build's box of a goal in chunk (2, 0, 2) reaches that are far from the goal's side towards -x, and one
/// by the goal on that side.
const FAR: ChunkPos = ChunkPos::new(3, 0, 3);
const NEAR: ChunkPos = ChunkPos::new(1, 0, 2);

fn land() -> Land {
    Land::of([5, 2, 5])
}

/// The voxels a change of the whole of `chunk` can change a cell or an edge in, as a build is asked of them.
fn reached_by(chunk: ChunkPos) -> ([i32; 3], [i32; 3]) {
    let low = [chunk.x, chunk.y, chunk.z].map(|at| at * EDGE_I);
    reach_of(&zombie_class(), low, low.map(|at| at + EDGE_I - 1))
}

/// A build for a player at voxel (34, 40), part searched towards its one follower at `at`.
fn searching(land: Land, at: [f32; 2]) -> Chase {
    let mut chase = Chase::new(zombie_class(), land, 1);
    chase.routes.set_budget(COLUMN_UNITS);
    chase.hunters[0] = Some((on_ground(34.0, 40.0), on_ground(at[0], at[1])));
    for _ in 0..60 {
        chase.tick();
    }
    assert!(chase.routes.build_of(0).is_some() && !chase.routes.finished(), "part searched");
    chase
}

/// A build for a player at voxel (34, 40) with a follower at (56, 24), past a wall the search goes round, ticked until
/// it has read the column at `until`. The follower's own column is read by a look for it, long before the search comes
/// there.
fn walled(class: BodyClass, mut ground: Land, until: [i32; 2]) -> Chase {
    for z in 18..=61 {
        for y in 4..8 {
            ground.edits.insert([44, y, z], true);
        }
    }
    let mut chase = Chase::new(class, ground, 1);
    chase.routes.set_budget(COLUMN_UNITS);
    chase.hunters[0] = Some((on_ground(34.0, 40.0), on_ground(56.0, 24.0)));
    for _ in 0..600 {
        if chase.routes.has_read(0, [until[0], 4, until[1]], [until[0], 4, until[1]]) {
            return chase;
        }
        chase.tick();
    }
    panic!("nothing reads {until:?}");
}

/// The restarts a tick after `change`, the build still in hand.
fn restarts(chase: &mut Chase, change: impl FnOnce(&mut Chase)) -> u64 {
    let before = chase.routes.stats().builds_restarted;
    change(chase);
    chase.tick();
    assert!(chase.routes.build_of(0).is_some(), "the build is still in hand");
    chase.routes.stats().builds_restarted - before
}

fn edit(chase: &mut Chase, voxel: [i32; 3]) {
    chase.land.edits.insert(voxel, !chase.land.solid(voxel));
    chase.routes.edited(&chase.land, voxel);
}

#[test]
fn an_edit_starts_a_build_over_only_in_a_column_it_has_read() {
    let mut chase = searching(land(), [18.0, 40.0]);
    for voxel in [[60, 4, 60], [50, 4, 20]] {
        let (low, high) = reach_of(&zombie_class(), voxel, voxel);
        assert!(!chase.routes.has_read(0, low, high), "{voxel:?} is in the box and unread");
        assert_eq!(restarts(&mut chase, |chase| edit(chase, voxel)), 0, "{voxel:?}");
    }
    assert!(chase.routes.has_read(0, [30, 4, 40], [30, 4, 40]));
    assert_eq!(restarts(&mut chase, |chase| edit(chase, [30, 4, 40])), 1);
}

#[test]
fn a_departure_starts_a_build_over_only_from_columns_it_has_read() {
    let mut chase = searching(land(), [18.0, 40.0]);
    let (low, high) = reached_by(FAR);
    assert!(!chase.routes.has_read(0, low, high));
    assert_eq!(restarts(&mut chase, |chase| _ = chase.land.leave(FAR)), 0);
    let (low, high) = reached_by(NEAR);
    assert!(chase.routes.has_read(0, low, high));
    assert_eq!(restarts(&mut chase, |chase| _ = chase.land.leave(NEAR)), 1);
}

#[test]
fn an_arrival_starts_a_build_over_only_into_columns_it_has_read() {
    let mut ground = land();
    let place = ground.leave(FAR);
    let mut chase = searching(ground, [18.0, 20.0]);
    assert_eq!(restarts(&mut chase, |chase| chase.land.places[place] = Some(FAR)), 0);

    // A narrow body stands in the last held column, so its search looks for predecessors in the chunk that is not held,
    // and has read the column there as that. (The zombie's box overhangs: it has no cell to look from.)
    let mut ground = land();
    let place = ground.leave(NEAR);
    // Ticked until the absent column itself, at x = 31, is read: nothing beside it stands in for it.
    let mut chase = walled(narrow(), ground, [31, 40]);
    assert_eq!(restarts(&mut chase, |chase| chase.land.places[place] = Some(NEAR)), 1);
}

#[test]
fn a_column_a_follower_was_met_as_absent_in_starts_the_build_over_as_it_arrives() {
    // The follower stands in the middle of a chunk that is not held, further from held ground than any column reads:
    // nothing but the look for it has been there.
    let mut ground = land();
    let chunk = ChunkPos::new(3, 0, 1);
    let place = ground.leave(chunk);
    let mut chase = walled(zombie_class(), ground, [56, 24]);
    assert!(!chase.routes.has_read(0, [52, 4, 24], [52, 4, 24]), "the search has not come near");
    assert_eq!(restarts(&mut chase, |chase| chase.land.places[place] = Some(chunk)), 1);
}

#[test]
fn an_edit_where_a_follower_was_looked_for_starts_the_build_over() {
    let mut chase = walled(zombie_class(), land(), [56, 24]);
    assert!(!chase.routes.has_read(0, [52, 4, 24], [52, 4, 24]), "the search has not come near");
    assert_eq!(restarts(&mut chase, |chase| edit(chase, [56, 4, 24])), 1);
}

#[test]
fn a_change_under_the_goal_starts_over_a_build_that_has_read_no_more_than_its_column() {
    let mut chase = Chase::new(zombie_class(), land(), 1);
    chase.routes.set_budget(COLUMN_UNITS);
    chase.hunters[0] = Some((on_ground(34.0, 40.0), on_ground(18.0, 40.0)));
    chase.tick();
    assert!(chase.routes.has_read(0, [34, 4, 40], [34, 4, 40]));
    assert!(!chase.routes.has_read(0, [32, 4, 40], [32, 4, 40]), "no neighbour of the goal is read yet");
    assert_eq!(restarts(&mut chase, |chase| chase.routes.edited(&chase.land, [34, 3, 40])), 1);
}

#[test]
fn a_build_that_starts_over_forgets_what_the_one_before_read() {
    let mut chase = walled(zombie_class(), land(), [56, 24]);
    // The follower has come round the wall by the time the ground changes, so that nothing looks where it stood.
    chase.hunters[0] = Some((on_ground(34.0, 40.0), on_ground(18.0, 40.0)));
    assert_eq!(restarts(&mut chase, |chase| chase.routes.edited(&chase.land, [34, 3, 40])), 1);
    assert_eq!(restarts(&mut chase, |chase| edit(chase, [56, 4, 24])), 0);
}

#[test]
fn a_change_at_the_far_edge_of_the_world_starts_no_build_over() {
    // The chunks at either end of the world along x, further apart in voxels than an i32 holds.
    const EDGE_OF_WORLD: i32 = 1 << 26;
    assert!(ChunkPos::new(-EDGE_OF_WORLD, 0, 0).in_world() && !ChunkPos::new(-EDGE_OF_WORLD - 1, 0, 0).in_world());
    for side in [-1, 1] {
        let mut ground = land();
        for chunk in ground.places.iter_mut().flatten() {
            chunk.x += side * (EDGE_OF_WORLD - 2);
        }
        let shifted = |x: f32| {
            let mut at = on_ground(x, 40.0);
            at.chunk[0] += side * (EDGE_OF_WORLD - 2);
            at
        };
        let mut chase = Chase::new(zombie_class(), ground, 1);
        chase.routes.set_budget(COLUMN_UNITS);
        chase.hunters[0] = Some((shifted(34.0), shifted(18.0)));
        chase.tick();
        assert!(chase.routes.build_of(0).is_some(), "a build in hand by the edge");
        let far = [-side * EDGE_OF_WORLD * EDGE_I, 4, 40];
        assert_eq!(restarts(&mut chase, |chase| chase.routes.edited(&chase.land, far)), 0, "side {side}");
    }
}

/// The one completeness rests on: whatever changes while builds are under way, a field as it is placed is the field a
/// search of the ground as it then is makes.
#[test]
fn a_field_placed_through_changes_of_ground_is_the_field_of_the_ground_as_it_is() {
    let mut draws = Draws(0x9E37_79B9_7F4A_7C15);
    let (mut restarted, mut placed, mut passed_over) = (0, 0, 0);
    for round in 0..30 {
        let mut chase = Chase::new(zombie_class(), land(), 2);
        let within = |draws: &mut Draws| [draws.within(18, 61), draws.within(18, 61)];
        // Rough ground to route through.
        for _ in 0..150 {
            let [x, z] = within(&mut draws);
            chase.land.edits.insert([x, 4, z], true);
        }
        let goal = on_ground(34.0, 40.0);
        chase.land.edits.insert([34, 4, 40], false);
        for id in 0..2 {
            let [x, z] = within(&mut draws).map(|at| f32::from(u8::try_from(at).expect("in the box")));
            chase.hunters[id] = Some((goal, on_ground(x, z)));
        }
        chase.routes.set_budget(u32::try_from(draws.within(100, 1500)).expect("a budget"));
        let mut gone: Option<(usize, ChunkPos)> = None;
        for tick in 0..400 {
            let completed = chase.routes.stats().builds_completed;
            let before = chase.routes.stats().builds_restarted;
            let in_hand = chase.routes.build_of(0).is_some();
            let change = tick < 200 && draws.within(0, 5) == 0;
            if change {
                if draws.within(0, 7) > 0 {
                    let [x, z] = within(&mut draws);
                    let voxel = [x, draws.within(3, 5), z];
                    if voxel != [34, 3, 40] && voxel != [34, 4, 40] {
                        edit(&mut chase, voxel);
                    }
                } else if let Some((place, chunk)) = gone.take() {
                    chase.land.places[place] = Some(chunk);
                } else {
                    // Any chunk of the box's layer but the goal's.
                    let chunk = ChunkPos::new(draws.within(1, 3), 0, draws.within(1, 3));
                    if chunk != ChunkPos::new(2, 0, 2) {
                        assert!(chase.land.slot(chunk).is_some());
                        gone = Some((chase.land.leave(chunk), chunk));
                    }
                }
            }
            chase.tick();
            let after = chase.routes.stats().builds_restarted;
            restarted += after - before;
            passed_over += u64::from(change && in_hand && after == before);
            if chase.routes.stats().builds_completed > completed {
                let id = (0..2).find(|&id| chase.routes.route_of(id).is_some()).expect("a follower");
                assert!(chase.routes.field_is_of(id, &chase.land), "round {round}, tick {tick}");
                placed += 1;
            }
        }
    }
    assert!(
        restarted > 20 && passed_over > 20 && placed > 30,
        "changes restart some builds and pass others: {restarted} {passed_over} {placed}"
    );
}
