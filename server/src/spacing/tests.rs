//! Spacing as a module: what a pack's grid reads and what a push is, with no sim.

use mork_core::actors::position::MorkPosition;
use mork_core::content::{MIN_SEPARATION_M, MorkHabitus, SpacingContent};
use mork_core::movement::{ActorState, FULL_INPUT, MoveInput, Solids};
use mork_core::world::coords::VOXEL_METRES;

use super::{Crowd, Spacing, at_a_door, joined, moved};
use crate::block::test_shared;

/// The minimum a pack keeps, and how far a push is felt: a minimum and a half.
const MINIMUM_M: f32 = 0.5;
const DISTANCE_M: f32 = 0.75;
const CANDIDATES: u64 = 8;

fn spacing() -> Spacing {
    Spacing::of(&SpacingContent {
        separation_m: MINIMUM_M,
        separation_weight: 1.0,
        separation_candidates: 8, // CANDIDATES
    })
}

fn at(x: f32, z: f32) -> MorkPosition {
    MorkPosition::of_voxel_centre([0, 40, 0]).moved([x, 0.0, z]).expect("in the world")
}

#[test]
fn a_pack_in_one_bucket_reads_at_most_its_candidates_each_and_not_the_square_of_the_pack() {
    const PACK: u16 = 40;
    let mut crowd = Crowd::new(64, DISTANCE_M);
    crowd.clear();
    // All of them on one point: one bucket, every one of them within the distance of every other.
    for id in 0..PACK {
        crowd.join(id, at(0.1, 0.1));
    }
    let before = crowd.reads();
    for id in 0..PACK {
        crowd.push(id, &at(0.1, 0.1), &spacing());
    }
    let reads = crowd.reads() - before;
    let bound = u64::from(PACK) * CANDIDATES;
    assert_eq!(reads, bound, "each of the pack reads its candidates, no fewer while there are more");
    assert!(reads < u64::from(PACK) * u64::from(PACK - 1), "and not each of the others");
}

#[test]
fn a_pack_smaller_than_its_candidates_reads_each_of_the_others_once() {
    let mut crowd = Crowd::new(16, DISTANCE_M);
    crowd.clear();
    for id in 0..5 {
        crowd.join(id, at(0.0, f32::from(id) * 3.0));
    }
    // Apart by more than a cell: nothing pushes (a bucket another cell hashes to may be read, and is a read).
    for id in 0..5 {
        assert_eq!(crowd.push(id, &at(0.0, f32::from(id) * 3.0), &spacing()), [0.0, 0.0]);
    }
    crowd.clear();
    let before = crowd.reads();
    for id in 0..5 {
        crowd.join(id, at(0.0, f32::from(id) * 0.1));
    }
    for id in 0..5 {
        crowd.push(id, &at(0.0, f32::from(id) * 0.1), &spacing());
    }
    assert_eq!(crowd.reads() - before, 5 * 4, "each of five reads the other four, the cap of eight not reached");
}

#[test]
fn a_push_is_away_by_the_share_of_the_distance_left_and_nothing_from_beyond_it() {
    let mut crowd = Crowd::new(16, DISTANCE_M);
    crowd.clear();
    crowd.join(0, at(0.0, 0.0));
    crowd.join(1, at(0.25, 0.0));
    crowd.join(2, at(0.0, 0.8));
    let push = crowd.push(0, &at(0.0, 0.0), &spacing());
    // Two thirds of the distance from 1 is left, to the west; 2 is beyond the distance.
    let share = 1.0 - 0.25 / DISTANCE_M;
    assert!((push[0] + share).abs() < 1e-3 && push[1].abs() < 1e-3, "pushed west by {share}: {push:?}");
    let back = crowd.push(1, &at(0.25, 0.0), &spacing());
    assert!((back[0] - share).abs() < 1e-3 && back[1].abs() < 1e-3, "and the other east: {back:?}");
}

#[test]
fn two_on_one_point_are_pushed_opposite_ways_and_the_same_ways_every_time() {
    let run = || {
        let mut crowd = Crowd::new(16, DISTANCE_M);
        crowd.clear();
        crowd.join(3, at(1.0, 1.0));
        crowd.join(9, at(1.0, 1.0));
        (crowd.push(3, &at(1.0, 1.0), &spacing()), crowd.push(9, &at(1.0, 1.0), &spacing()))
    };
    let (low, high) = run();
    assert!((low[0] + high[0]).abs() < 1e-6 && (low[1] + high[1]).abs() < 1e-6, "{low:?} against {high:?}");
    assert!(low[0].hypot(low[1]) > 0.99, "a whole push at none apart: {low:?}");
    assert_eq!(run(), (low, high), "the same on every run");
}

#[test]
fn a_push_is_the_same_across_a_chunk_boundary_and_never_past_a_whole_wish() {
    let mut crowd = Crowd::new(16, DISTANCE_M);
    crowd.clear();
    // 7.9 and 8.1 m: a chunk's edge between them.
    let (west, east) = (at(-0.3, 0.0), at(-0.1, 0.0));
    assert_ne!(west.chunk, east.chunk, "one is in the chunk beside the other");
    crowd.join(0, west);
    crowd.join(1, east);
    let push = crowd.push(0, &west, &spacing());
    assert!(push[0] < 0.0 && push[1].abs() < 1e-3, "pushed away across the chunk's edge: {push:?}");
    // A crowd of many on all sides is a whole push at most.
    for id in 2..10 {
        crowd.join(id, at(0.01 * f32::from(id), 0.0));
    }
    let crowded = crowd.push(0, &west, &spacing());
    assert!(crowded[0].hypot(crowded[1]) <= 1.0 + 1e-6, "{crowded:?}");
}

#[test]
fn the_nearest_spacing_content_may_ask_grids_the_farthest_chunk_of_the_world_without_overflow() {
    let spacing = Spacing::of(&SpacingContent {
        separation_m: MIN_SEPARATION_M,
        separation_weight: 1.0,
        separation_candidates: 8,
    });
    let mut crowd = Crowd::new(4, spacing.distance_m);
    crowd.clear();
    let far = |offset: f32| MorkPosition { chunk: [i32::MAX, 0, i32::MIN], offset: [offset, 1.0, 1.0] };
    let (here, near) = (far(1.0), far(1.0 + MIN_SEPARATION_M / 2.0));
    crowd.join(0, here);
    crowd.join(1, near);
    let push = crowd.push(0, &here, &spacing);
    assert!(push[0] < 0.0 && push[1].abs() < 1e-3, "pushed away from the one beside it: {push:?}");
}

#[test]
fn a_push_is_joined_to_a_wish_in_the_frame_of_the_facing_and_never_turns_it() {
    let full = f32::from(FULL_INPUT);
    // Facing south (yaw 0), at full speed ahead.
    let wish = MoveInput { forward: FULL_INPUT, yaw: 0, ..MoveInput::default() };
    let slowed = joined(wish, [0.0, -0.4], 1.0);
    assert_eq!((slowed.yaw, slowed.strafe), (0, 0), "the yaw is kept");
    assert!((f32::from(slowed.forward) / full - 0.6).abs() < 0.01, "slowed by what pushes back: {slowed:?}");
    // A push to the east is a strafe to the left of a facing south.
    let aside = joined(wish, [0.5, 0.0], 1.0);
    assert!((f32::from(aside.strafe) / full - 0.5).abs() < 0.01, "{aside:?}");
    assert_eq!(aside.forward, FULL_INPUT);
    // A wish ahead is slowed to a stand by a push, and never sent back; a standing wish is pushed back.
    let stopped = joined(wish, [0.0, -1.0], 4.0);
    assert_eq!(stopped.forward, 0, "{stopped:?}");
    let standing = MoveInput { yaw: 0, ..MoveInput::default() };
    assert!(joined(standing, [0.0, -0.5], 1.0).forward < 0);
    // No push or no weight changes nothing.
    assert_eq!(joined(standing, [0.0, 0.0], 1.0), standing);
    assert_eq!(joined(wish, [0.3, 0.3], 0.0), wish);
    // Half the weight, half the push.
    let half = joined(wish, [0.0, -0.4], 0.5);
    assert!((f32::from(half.forward) / full - 0.8).abs() < 0.01, "{half:?}");
}

#[test]
fn a_pursuer_bound_for_a_passage_moves_by_its_wish_where_it_is_pushed_and_any_other_is_pushed_as_joined_gives() {
    let wish = MoveInput { forward: FULL_INPUT, yaw: 16384, ..MoveInput::default() };
    let push = [-0.5, 0.0];
    assert_eq!(moved(wish, push, 4.0, true), (wish, true), "bound and pushed: its wish alone, and it is counted");
    assert_eq!(moved(wish, [0.0, 0.0], 4.0, true), (wish, false), "bound with no one in reach: nothing is left out");
    let pushed = joined(wish, push, 4.0);
    assert_ne!(pushed, wish, "the push changes the wish");
    assert_eq!(moved(wish, push, 4.0, false), (pushed, false), "not bound: pushed as joined gives");
}

#[test]
fn a_push_is_joined_in_the_frame_movement_turns_a_yaw_into_so_that_a_cardinal_facing_is_exact() {
    // Facing yaw 32768, a push of an eighth each way at weight 4 is half of each input, exactly: the host's own sine
    // of pi would round the strafe one to 63.
    let wish = MoveInput { yaw: 32768, ..MoveInput::default() };
    let pushed = joined(wish, [-0.125, -0.125], 4.0);
    assert_eq!((pushed.forward, pushed.strafe), (64, 64), "{pushed:?}");
}

/// The voxels of a wall across x at `WALL`, one thick, open over `z` for the rows from 1 to `high`.
const WALL: i32 = 10;

fn door_in_a_wall(z: std::ops::Range<i32>, high: i32) -> impl Fn([i32; 3]) -> bool {
    move |[x, y, at]| x == WALL && !(z.contains(&at) && (1..=high).contains(&y))
}

struct Ground<F>(F);

impl<F: Fn([i32; 3]) -> bool> Solids for Ground<F> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        (self.0)(voxel)
    }
}

/// Whether a walker stopped at the wall, its middle `aside` voxels along it and its feet `risen` metres above the
/// floor of their voxel, gives way among the voxels `solid` names.
fn gives_way(aside: f32, risen: f32, solid: impl Fn([i32; 3]) -> bool) -> bool {
    let habitus = MorkHabitus { radius: 0.35, height: 1.8, ..test_shared().actors().player_habitus() };
    #[allow(clippy::cast_precision_loss)] // a few voxels
    let x = WALL as f32 * VOXEL_METRES - habitus.radius - 0.001;
    let position =
        MorkPosition::at_metres([x, VOXEL_METRES + risen, aside * VOXEL_METRES].map(f64::from)).expect("in the world");
    let state = ActorState { position, ..ActorState::default() };
    // A quarter turn faces east, into the wall.
    let wish = MoveInput { yaw: 16384, forward: FULL_INPUT, ..MoveInput::default() };
    at_a_door(&habitus, &state, wish, &Ground(solid))
}

/// The door the walker of these tests is beside: two voxels wide, one side of it reached.
const BESIDE: f32 = 2.2;

fn a_door(voxel: [i32; 3]) -> bool {
    door_in_a_wall(4..6, 4)(voxel)
}

#[test]
fn an_opening_through_the_wall_beside_a_stopped_walker_is_a_door() {
    assert!(gives_way(BESIDE, 0.0, a_door));
}

#[test]
fn a_niche_one_voxel_deep_is_no_door() {
    assert!(!gives_way(BESIDE, 0.0, |voxel| a_door(voxel) || voxel[0] == WALL + 1 && voxel[1] >= 1));
}

#[test]
fn a_door_beyond_a_side_wall_is_not_one_the_walker_is_at() {
    let side = |[x, y, z]: [i32; 3]| (WALL - 2..WALL).contains(&x) && y >= 1 && z == 3;
    assert!(!gives_way(BESIDE, 0.0, |voxel| a_door(voxel) || side(voxel)));
}

#[test]
fn a_walker_off_its_floor_is_given_no_opening_too_low_for_the_rows_it_spans() {
    assert!(!gives_way(BESIDE, 0.4, a_door));
}
