//! What routing counts for a measured run's report: the rebuilds and restarts an edit caused told from those a chunk's
//! coming or going caused.

use mork_core::movement::Solids;
use mork_core::world::ChunkPos;

use super::goals::Land;
use super::turns::{Chase, on_ground};
use super::zombie_class;
use crate::nav::GRAPH_UNIT;

/// A hunter at voxel (18, 40) with its route to a player at (34, 40), over flat ground.
fn routed() -> Chase {
    let mut chase = Chase::new(zombie_class(), Land::of([5, 2, 5]), 1);
    chase.hunters[0] = Some((on_ground(34.0, 40.0), on_ground(18.0, 40.0)));
    chase.serve(0);
    chase
}

/// The rebuilds, and those of them an edit caused, over the ticks after `change`.
fn rebuilds(chase: &mut Chase, change: impl FnOnce(&mut Chase)) -> (u64, u64) {
    let before = chase.routes.stats();
    change(chase);
    for _ in 0..20 {
        chase.tick();
    }
    let after = chase.routes.stats();
    (after.rebuilds - before.rebuilds, after.rebuilds_by_edit - before.rebuilds_by_edit)
}

fn edit(chase: &mut Chase, voxel: [i32; 3]) {
    chase.land.edits.insert(voxel, !chase.land.solid(voxel));
    chase.routes.edited(&chase.land, voxel);
}

#[test]
fn a_rebuild_an_edit_caused_is_told_from_one_a_chunk_caused() {
    let mut chase = routed();
    assert_eq!(rebuilds(&mut chase, |chase| edit(chase, [26, 4, 40])), (1, 1));
    // A chunk of the field's box that neither end stands in.
    let chunk = ChunkPos::new(3, 0, 3);
    let mut place = 0;
    assert_eq!(rebuilds(&mut chase, |chase| place = chase.land.leave(chunk)), (1, 0));
    assert_eq!(rebuilds(&mut chase, |chase| chase.land.places[place] = Some(chunk)), (1, 0));
    // The mark an edit left does not outlast its rebuild.
    assert_eq!(rebuilds(&mut chase, |chase| edit(chase, [26, 4, 40])), (1, 1));
}

#[test]
fn a_restart_an_edit_caused_is_told_from_one_a_chunk_caused() {
    let mut chase = Chase::new(zombie_class(), Land::of([5, 2, 5]), 1);
    // A column's worth of units a tick, so that the build stays in hand.
    chase.routes.set_budget(9 * GRAPH_UNIT);
    chase.hunters[0] = Some((on_ground(34.0, 40.0), on_ground(18.0, 40.0)));
    let restarts = |chase: &mut Chase, change: fn(&mut Chase)| {
        for _ in 0..60 {
            chase.tick();
        }
        let before = chase.routes.stats();
        change(chase);
        chase.tick();
        let after = chase.routes.stats();
        (after.builds_restarted - before.builds_restarted, after.restarts_by_edit - before.restarts_by_edit)
    };
    assert_eq!(restarts(&mut chase, |chase| edit(chase, [30, 4, 40])), (1, 1));
    assert_eq!(restarts(&mut chase, |chase| _ = chase.land.leave(ChunkPos::new(1, 0, 2))), (1, 0));
}
