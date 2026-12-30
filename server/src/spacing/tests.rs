//! Spacing as a module: what a pack's grid reads and what a push is, with no sim.

use std::cell::Cell;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{
    HuntContent, MAX_DOOR_AGAIN_M, MIN_DOOR_AGAIN_M, MIN_SEPARATION_M, MorkHabitus, SpacingContent,
};
use mork_core::movement::{
    ActorState, FULL_INPUT, Ladders, MoveInput, SKIN, Solids, duration_ticks, heading_sin_cos, overlaps_solid, step,
    step_seconds, wish_direction,
};
use mork_core::world::block::Facing;
use mork_core::world::coords::{EDGE, VOXEL_METRES};

use super::{
    Bound, Crowd, DoorStep, Push, Spacing, SpacingTable, door::going_along, joined, joined_in_lane, moved, to_a_door,
    to_a_door_faceted,
};
use crate::block::test_shared;
use crate::mobs::{Across, Sample, yaw_from_radians};

/// The minimum a pack keeps, and how far a push is felt: a minimum and a half.
const MINIMUM_M: f32 = 0.5;
const DISTANCE_M: f32 = 0.75;
const CANDIDATES: u64 = 8;

fn door_spacing(door_reach_m: f32, door_again_m: f32) -> Spacing {
    Spacing::of(
        &SpacingContent {
            separation_m: MINIMUM_M,
            separation_weight: 1.0,
            separation_candidates: 8, // CANDIDATES
            door_reach_m,
            door_again_m,
        },
        &body(),
        step_seconds(30),
    )
}

fn spacing() -> Spacing {
    door_spacing(1.0, 2.0)
}

fn spacing_with(weight: f32) -> Spacing {
    Spacing::of(
        &SpacingContent {
            separation_m: MINIMUM_M,
            separation_weight: weight,
            separation_candidates: 8, // CANDIDATES
            door_reach_m: 1.0,
            door_again_m: 2.0,
        },
        &body(),
        step_seconds(30),
    )
}

fn bare(raw: [f32; 2]) -> Push {
    Push { raw, stiffness: [0.0; 3] }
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
        assert_eq!(crowd.push(id, &at(0.0, f32::from(id) * 3.0), &spacing()), Push::default());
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

/// A pile of `PILE` on one point after three seconds of each going by its push alone, a tenth of a metre a tick.
fn scattered() -> Vec<MorkPosition> {
    const PILE: u16 = 40;
    let mut crowd = Crowd::new(64, DISTANCE_M);
    let mut places = vec![at(0.1, 0.1); usize::from(PILE)];
    for _ in 0..90 {
        crowd.clear();
        for (id, place) in (0..PILE).zip(&places) {
            crowd.join(id, *place);
        }
        for (id, place) in (0..PILE).zip(&mut places) {
            let [east, south] = crowd.push(id, place, &spacing()).raw;
            *place = place.moved([0.1 * east, 0.0, 0.1 * south]).expect("in the world");
        }
    }
    places
}

#[test]
fn a_pile_of_more_than_the_candidates_comes_apart_and_the_same_way_every_time() {
    let places = scattered();
    let most = places
        .iter()
        .map(|here| places.iter().filter(|there| here.to(there).iter().map(|d| d * d).sum::<f32>() < 0.0625).count())
        .max()
        .expect("a pile");
    // Those that all read the same others are pushed as one and stay as one.
    assert_eq!(most, 1, "{most} within 0.25 m of one");
    assert_eq!(scattered(), places, "the same on every run");
}

#[test]
fn a_pursuer_reads_its_own_bucket_before_its_neighbours() {
    let one = Spacing::of(
        &SpacingContent {
            separation_m: MINIMUM_M,
            separation_weight: 1.0,
            separation_candidates: 1,
            door_reach_m: 1.0,
            door_again_m: 2.0,
        },
        &body(),
        step_seconds(30),
    );
    let mut crowd = Crowd::new(16, DISTANCE_M);
    crowd.clear();
    // The one to the west is in the cell beside, which the fixed order comes to before the pursuer's own.
    let here = at(0.1, 0.1);
    crowd.join(0, here);
    crowd.join(1, at(0.2, 0.1));
    crowd.join(2, at(-0.5, 0.1));
    let push = crowd.push(0, &here, &one).raw;
    assert!(push[0] < 0.0, "pushed west, by the one in its own cell: {push:?}");
}

#[test]
fn one_that_did_not_join_follows_no_link_of_an_earlier_tick() {
    let mut crowd = Crowd::new(16, DISTANCE_M);
    crowd.clear();
    crowd.join(1, at(0.2, 0.1));
    crowd.join(0, at(0.1, 0.1));
    crowd.clear();
    crowd.join(1, at(0.2, 0.1));
    let before = crowd.reads();
    crowd.push(0, &at(0.1, 0.1), &spacing());
    assert_eq!(crowd.reads() - before, 1, "the one other, once");
}

#[test]
fn a_push_is_away_by_the_share_of_the_distance_left_and_nothing_from_beyond_it() {
    let mut crowd = Crowd::new(16, DISTANCE_M);
    crowd.clear();
    crowd.join(0, at(0.0, 0.0));
    crowd.join(1, at(0.25, 0.0));
    crowd.join(2, at(0.0, 0.8));
    let push = crowd.push(0, &at(0.0, 0.0), &spacing()).raw;
    // Two thirds of the distance from 1 is left, to the west; 2 is beyond the distance.
    let share = 1.0 - 0.25 / DISTANCE_M;
    assert!((push[0] + share).abs() < 1e-3 && push[1].abs() < 1e-3, "pushed west by {share}: {push:?}");
    let back = crowd.push(1, &at(0.25, 0.0), &spacing()).raw;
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
    assert!(
        (low.raw[0] + high.raw[0]).abs() < 1e-6 && (low.raw[1] + high.raw[1]).abs() < 1e-6,
        "{low:?} against {high:?}"
    );
    assert!(low.raw[0].hypot(low.raw[1]) > 0.99, "a whole push at none apart: {low:?}");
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
    let push = crowd.push(0, &west, &spacing()).raw;
    assert!(push[0] < 0.0 && push[1].abs() < 1e-3, "pushed away across the chunk's edge: {push:?}");
    // A crowd of many on all sides is a whole push at most.
    for id in 2..10 {
        crowd.join(id, at(0.01 * f32::from(id), 0.0));
    }
    let crowded = crowd.push(0, &west, &spacing()).raw;
    assert!(crowded[0].hypot(crowded[1]) <= 1.0 + 1e-6, "{crowded:?}");
}

#[test]
fn the_nearest_spacing_content_may_ask_grids_the_farthest_chunk_of_the_world_without_overflow() {
    let spacing = Spacing::of(
        &SpacingContent {
            separation_m: MIN_SEPARATION_M,
            separation_weight: 1.0,
            separation_candidates: 8,
            door_reach_m: 1.0,
            door_again_m: 2.0,
        },
        &body(),
        step_seconds(30),
    );
    let mut crowd = Crowd::new(4, spacing.distance_m);
    crowd.clear();
    let far = |offset: f32| MorkPosition { chunk: [i32::MAX, 0, i32::MIN], offset: [offset, 1.0, 1.0] };
    let (here, near) = (far(1.0), far(1.0 + MIN_SEPARATION_M / 2.0));
    crowd.join(0, here);
    crowd.join(1, near);
    let push = crowd.push(0, &here, &spacing).raw;
    assert!(push[0] < 0.0 && push[1].abs() < 1e-3, "pushed away from the one beside it: {push:?}");
}

#[test]
fn a_push_is_joined_to_a_wish_in_the_frame_of_the_facing_and_never_turns_it() {
    let full = f32::from(FULL_INPUT);
    let (one, four, zero, half_weight) = (spacing_with(1.0), spacing_with(4.0), spacing_with(0.0), spacing_with(0.5));
    // Facing south (yaw 0), at full speed ahead.
    let wish = MoveInput { forward: FULL_INPUT, yaw: 0, ..MoveInput::default() };
    let slowed = joined(wish, [0.0, 0.0], bare([0.0, -0.4]), &one);
    assert_eq!((slowed.yaw, slowed.strafe), (0, 0), "the yaw is kept");
    assert!((f32::from(slowed.forward) / full - 0.6).abs() < 0.01, "slowed by what pushes back: {slowed:?}");
    // A push to the east is a strafe to the left of a facing south; radial clamping keeps the 2:1 direction at unit
    // length.
    let aside = joined(wish, [0.0, 0.0], bare([0.5, 0.0]), &one);
    let norm = 1.0_f32.hypot(0.5);
    assert!((f32::from(aside.strafe) / full - 0.5 / norm).abs() < 0.01, "{aside:?}");
    assert!((f32::from(aside.forward) / full - 1.0 / norm).abs() < 0.01, "{aside:?}");
    // A wish ahead is slowed to a stand by a push, and never sent back; a standing wish is pushed back.
    let stopped = joined(wish, [0.0, 0.0], bare([0.0, -1.0]), &four);
    assert_eq!(stopped.forward, 0, "{stopped:?}");
    let standing = MoveInput { yaw: 0, ..MoveInput::default() };
    assert!(joined(standing, [0.0, 0.0], bare([0.0, -0.5]), &one).forward < 0);
    // No push or no weight changes nothing.
    assert_eq!(joined(standing, [0.0, 0.0], Push::default(), &one), standing);
    assert_eq!(joined(wish, [0.0, 0.0], bare([0.3, 0.3]), &zero), wish);
    // Half the weight, half the push.
    let half = joined(wish, [0.0, 0.0], bare([0.0, -0.4]), &half_weight);
    assert!((f32::from(half.forward) / full - 0.8).abs() < 0.01, "{half:?}");
}

#[test]
fn moved_joins_pushes_outside_and_in_the_lane_and_spares_only_before_the_lane() {
    let wish = MoveInput { forward: FULL_INPUT, yaw: 16384, ..MoveInput::default() };
    let raw = [-0.5, 0.25];
    let push = bare(raw);
    let by = MoveInput { forward: 0, strafe: FULL_INPUT, ..wish };
    let four = spacing_with(4.0);

    // 1. Not bound: push joined to wish, not spared.
    let pushed_wish = joined(wish, [0.0, 0.0], push, &four);
    assert_ne!(pushed_wish, wish, "the push changes the wish");
    assert_eq!(moved(wish, [0.0, 0.0], push, &four, None), (pushed_wish, false), "not bound and pushed: wish joined");
    assert_eq!(moved(wish, [0.0, 0.0], Push::default(), &four, None), (wish, false), "not bound and unpushed: wish");

    // 2. Bound and not in the lane: bound move unpushed, spared only when push is non-zero.
    let at_mouth = Bound { input: by, lane: None, across: None };
    assert_eq!(
        moved(wish, [0.0, 0.0], push, &four, Some(at_mouth)),
        (by, true),
        "bound before lane and pushed: unpushed and spared"
    );
    assert_eq!(
        moved(wish, [0.0, 0.0], Push::default(), &four, Some(at_mouth)),
        (by, false),
        "bound before lane with no one in reach: unpushed and not spared"
    );
    assert_eq!(
        moved(wish, [0.0, 0.0], Push::default(), &four, Some(Bound { input: wish, lane: None, across: None })),
        (wish, false),
        "routed bound with no one in reach: its wish, and not spared"
    );

    // 3. Bound and in the lane: plain push joined along the lane (not wish), and not spared.
    let lane = [1.0, 0.0];
    let in_lane = Bound { input: by, lane: Some(lane), across: None };
    let pushed_bound = joined_in_lane(by, raw, 4.0, (lane, None));
    assert_ne!(pushed_bound, by, "the push changes the bound move");
    assert_ne!(pushed_bound, pushed_wish, "the push joins the bound move, not the wish");
    assert_eq!(
        moved(wish, [0.0, 0.0], push, &four, Some(in_lane)),
        (pushed_bound, false),
        "bound in lane and pushed: bound move joined along lane, not spared"
    );
    assert_eq!(
        moved(wish, [0.0, 0.0], Push::default(), &four, Some(in_lane)),
        (by, false),
        "bound in lane with no one in reach: bound move, not spared"
    );
}

#[test]
fn a_push_is_joined_in_the_frame_movement_turns_a_yaw_into_so_that_a_cardinal_facing_is_exact() {
    // Facing yaw 32768, a push of an eighth each way at weight 4 is half of each input, exactly: the host's own sine
    // of pi would round the strafe one to 63.
    let wish = MoveInput { yaw: 32768, ..MoveInput::default() };
    let pushed = joined(wish, [0.0, 0.0], bare([-0.125, -0.125]), &spacing_with(4.0));
    assert_eq!((pushed.forward, pushed.strafe), (64, 64), "{pushed:?}");
}

fn hunter_body() -> MorkHabitus {
    MorkHabitus { walk_speed: 3.0, ground_acceleration: 30.0, reach: 1.5, ..body() }
}

fn hunter_spacing() -> Spacing {
    Spacing::of(
        &SpacingContent {
            separation_m: MINIMUM_M,
            separation_weight: 4.0,
            separation_candidates: 24,
            door_reach_m: 1.0,
            door_again_m: 2.0,
        },
        &hunter_body(),
        step_seconds(30),
    )
}

#[test]
fn hunters_moving_together_are_not_slowed_by_each_other() {
    let habitus = hunter_body();
    let spacing = hunter_spacing();
    let mut crowd = Crowd::new(8, spacing.distance_m);
    crowd.clear();
    // Flanked ahead and behind at equal distance: the raw pushes cancel while stiffness along z is 2.
    let here = at(0.0, 0.0);
    crowd.join(0, here);
    crowd.join(1, at(0.0, 0.5));
    crowd.join(2, at(0.0, -0.5));
    let push = crowd.push(0, &here, &spacing);
    assert!(push.raw[0].abs() < 1e-6 && push.raw[1].abs() < 1e-6, "balanced push: {push:?}");
    assert!((push.stiffness[2] - 2.0).abs() < 1e-5, "stiffness along the line: {push:?}");

    let wish = MoveInput { forward: FULL_INPUT, yaw: 0, ..MoveInput::default() };
    let moving = joined(wish, [0.0, habitus.walk_speed], push, &spacing);
    assert_eq!((moving.forward, moving.strafe), (FULL_INPUT, 0), "moving together feels no drag: {moving:?}");

    // Moving together at the exact pushed pace behind a single fellow ahead also feels no extra drag.
    crowd.clear();
    crowd.join(0, here);
    crowd.join(1, at(0.0, 0.65));
    let trailing = crowd.push(0, &here, &spacing);
    let target = 1.0 + spacing.weight * trailing.raw[1];
    let kept = joined(wish, [0.0, habitus.walk_speed * target], trailing, &spacing);
    #[allow(clippy::cast_possible_truncation)] // in [0, FULL_INPUT]
    let expected = (target * f32::from(FULL_INPUT)).round() as i8;
    assert_eq!((kept.forward, kept.strafe), (expected, 0), "matched pace is kept: {kept:?}");
}

#[test]
fn a_hunter_sliding_past_another_across_the_line_between_them_is_not_slowed() {
    let spacing = hunter_spacing();
    let mut crowd = Crowd::new(8, spacing.distance_m);
    let here = at(0.0, 0.0);

    // Neighbours directly east and west: stiffness is purely along x, so moving south from rest is undamped.
    crowd.clear();
    crowd.join(0, here);
    crowd.join(1, at(0.5, 0.0));
    crowd.join(2, at(-0.5, 0.0));
    let push = crowd.push(0, &here, &spacing);
    let south = MoveInput { forward: FULL_INPUT, yaw: 0, ..MoveInput::default() };
    let across = joined(south, [0.0, 0.0], push, &spacing);
    assert_eq!((across.forward, across.strafe), (FULL_INPUT, 0), "undamped across cardinal line: {across:?}");

    // Neighbours along the diagonal (1, 1): stiffness has equal xx, xz, zz, so moving perpendicular (-1, 1) is
    // undamped.
    crowd.clear();
    crowd.join(0, here);
    crowd.join(1, at(0.35, 0.35));
    crowd.join(2, at(-0.35, -0.35));
    let diag = crowd.push(0, &here, &spacing);
    assert!(diag.stiffness[1] > 0.9, "off-diagonal stiffness is populated: {diag:?}");
    let perpendicular =
        MoveInput { forward: FULL_INPUT, yaw: yaw_from_radians((-1.0_f32).atan2(1.0)), ..MoveInput::default() };
    let slide = joined(perpendicular, [0.0, 0.0], diag, &spacing);
    assert_eq!((slide.forward, slide.strafe), (FULL_INPUT, 0), "undamped across diagonal line: {slide:?}");
}

#[test]
fn a_pair_pushed_apart_is_damped_on_its_first_step_and_settles_to_rest() {
    let habitus = hunter_body();
    let dt = step_seconds(30);
    let spacing = hunter_spacing();
    let floor = Ground(|voxel: [i32; 3]| voxel[1] <= 0);
    let mut crowd = Crowd::new(4, spacing.distance_m);

    // Two standing hunters 0.70 m apart (0.05 m inside push reach): starting from rest, the damped first step
    // separates them without jumping past 0.75 m in one tick.
    let mut states = [-0.35_f32, 0.35].map(|x| ActorState {
        position: MorkPosition::at_metres([f64::from(x), f64::from(VOXEL_METRES), 0.0]).expect("in the world"),
        grounded: true,
        ..ActorState::default()
    });
    crowd.clear();
    for (id, state) in states.iter().enumerate() {
        crowd.join(u16::try_from(id).expect("a pair"), state.position);
    }
    let stand = MoveInput::default();
    for (id, state) in states.iter_mut().enumerate() {
        let push = crowd.push(u16::try_from(id).expect("a pair"), &state.position, &spacing);
        let input = joined(stand, [state.velocity[0], state.velocity[2]], push, &spacing);
        *state = step(&habitus, dt, state, input, &floor);
    }
    let apart = states[0].position.to(&states[1].position)[0].abs();
    assert!(
        apart > 0.70 && apart <= spacing.distance_m,
        "first damped step separated to {apart:.4} m, expected within {}",
        spacing.distance_m
    );

    // Two hunters pressed closer than their spring equilibrium settle to rest instead of oscillating.
    let mut states = [-0.275_f32, 0.275].map(|x| ActorState {
        position: MorkPosition::at_metres([f64::from(x), f64::from(VOXEL_METRES), 0.0]).expect("in the world"),
        grounded: true,
        ..ActorState::default()
    });
    let wishes = [
        MoveInput { forward: 32, yaw: 16384, ..MoveInput::default() },
        MoveInput { forward: 32, yaw: 49152, ..MoveInput::default() },
    ];
    let mut late_speed = 0.0_f32;
    for tick in 0..60 {
        crowd.clear();
        for (id, state) in states.iter().enumerate() {
            crowd.join(u16::try_from(id).expect("a pair"), state.position);
        }
        let pushes = [0_u16, 1].map(|id| crowd.push(id, &states[usize::from(id)].position, &spacing));
        for id in 0..2 {
            let input = joined(wishes[id], [states[id].velocity[0], states[id].velocity[2]], pushes[id], &spacing);
            states[id] = step(&habitus, dt, &states[id], input, &floor);
            if tick >= 40 {
                late_speed = late_speed.max(states[id].velocity[0].hypot(states[id].velocity[2]));
            }
        }
    }
    assert!(late_speed < 0.03, "the pair settled instead of oscillating: peak speed {late_speed:.4} m/s");
}

#[test]
fn a_saturated_push_scales_its_stiffness_by_the_same_factor() {
    let spacing = hunter_spacing();
    let mut crowd = Crowd::new(16, spacing.distance_m);
    let here = at(0.0, 0.0);
    // Single neighbour at 0.25 m (share = 2/3 <= 1): stiffness stays unscaled at 1.0 along x.
    crowd.clear();
    crowd.join(0, here);
    crowd.join(1, at(0.25, 0.0));
    let single = crowd.push(0, &here, &spacing);
    assert!((single.stiffness[0] - 1.0).abs() < 1e-5, "unsaturated stiffness stays 1.0: {single:?}");

    // Four neighbours at 0.15 m east (each share = 0.8, raw length = 3.2 > 1.0): raw clamps to 1.0 and stiffness
    // scales by 1.0 / 3.2 so dense scrums are not overdamped against a capped push.
    crowd.clear();
    crowd.join(0, here);
    for id in 1..=4 {
        crowd.join(id, at(0.15, 0.0));
    }
    let crowded = crowd.push(0, &here, &spacing);
    let expected_stiffness = 4.0 / (4.0 * (1.0 - 0.15 / spacing.distance_m));
    assert!((crowded.raw[0] + 1.0).abs() < 1e-5 && crowded.raw[1].abs() < 1e-5, "clamped push: {crowded:?}");
    assert!(
        (crowded.stiffness[0] - expected_stiffness).abs() < 1e-4,
        "stiffness scaled with push saturation: got {}, want {expected_stiffness}",
        crowded.stiffness[0]
    );
}

#[test]
fn excess_forward_push_along_a_wall_does_not_crush_the_sideways_step() {
    // Hunter pressed against a south wall wishing WSW (10° south of west) while pushed west by neighbours on the same
    // wall line: radial clamping of `wish + 4 * raw` would stay south (+z, into the wall), while axis-then-unit
    // clamping caps excess forward speed to 1.0 and lets the sideways step turn north (-z) away from the wall.
    let spacing = hunter_spacing();
    let angle = (-0.985_f32).atan2(0.174);
    let wish = MoveInput { yaw: yaw_from_radians(angle), forward: FULL_INPUT, ..MoveInput::default() };
    let out = joined(wish, [0.0, 0.0], bare([-1.0, 0.0]), &spacing);
    let dir = wish_direction(out);
    assert!(dir[1] < -0.3, "expected northward escape off the south wall, got {dir:?} ({out:?})");
}

#[test]
fn a_blocked_hunter_carries_its_commanded_move_across_ticks_and_resets_when_skipped() {
    let actors = test_shared().actors();
    let hunt = actors.hunt_table();
    let habitus = actors.habitus_table();
    let kind = (0..=u8::MAX).find(|&k| hunt.spacing(k).is_some()).expect("a spaced kind");
    let mut table = SpacingTable::of(&hunt, &habitus, step_seconds(30), 8).expect("spaced table");

    // Hunter 0 at (0, 0) pushed west by three fellows at 0.55 m (unsaturated `|raw| = 0.80 <= 1.0`, `J_xx = 3.0`),
    // wishing SW into a south wall, with post-collision velocity zeroed every tick as a wall does.
    let here = at(0.0, 0.0);
    let fellows = [at(0.55, 0.0), at(0.55, 0.0), at(0.55, 0.0)];
    let state = ActorState { position: here, grounded: true, ..ActorState::default() };
    let wish =
        MoveInput { yaw: yaw_from_radians((-0.807_f32).atan2(0.591)), forward: FULL_INPUT, ..MoveInput::default() };
    let step_blocked = |table: &mut SpacingTable| {
        table.gather();
        table.join(kind, 0, &here);
        for (i, place) in fellows.iter().enumerate() {
            table.join(kind, u16::try_from(i + 1).expect("few"), place);
        }
        table.separated(kind, 0, &state, wish, |_, _| None)
    };

    let first = step_blocked(&mut table);
    assert!(
        wish_direction(first)[1] > 0.0,
        "tick 1 from zero velocity starts damped toward the wall: {:?}",
        wish_direction(first)
    );
    let mut latest = first;
    for _ in 0..4 {
        latest = step_blocked(&mut table);
    }
    assert!(
        wish_direction(latest)[1] < 0.0,
        "carrying last commanded move clears the wall even with zero post-step velocity: {:?}",
        wish_direction(latest)
    );

    // Skipping a gather resets carried state back to post-step velocity (`state.velocity = [0, 0]`).
    table.gather();
    let after_skip = step_blocked(&mut table);
    assert_eq!(after_skip, first, "skipping a tick resets carried move to state.velocity");
}

/// The offset to a goal well past a wall east of the walker.
const AHEAD: [f32; 2] = [10.0, 0.0];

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

impl<F> Ladders for Ground<F> {
    fn ladder(&self, _: [i32; 3]) -> Option<Facing> {
        None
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
    let goal = state.position.moved([AHEAD[0], 0.0, AHEAD[1]]).expect("goal in world");
    to_a_door(&habitus, &spacing(), step_seconds(30), &state, (wish, &goal), &mut DoorStep::default(), &Ground(solid))
        .is_some()
}

/// How far before a wall the walk leaves a body's middle that it has pressed against it: the radius of the box it
/// moves. `radius` in f32 can fall a unit short of that, which puts a body set there into the wall.
#[allow(clippy::cast_precision_loss)] // within a metre
fn flush(habitus: &MorkHabitus) -> f32 {
    use mork_core::movement::facets::{BodyBox, METRE};

    BodyBox::new(habitus.radius, habitus.height).radius as f32 / METRE as f32
}

/// A walker's body, as the tests below take it.
pub(super) fn body() -> MorkHabitus {
    MorkHabitus { radius: 0.35, height: 1.8, ..test_shared().actors().player_habitus() }
}

/// A walker on the floor, its middle at `x` and `z` voxels.
fn standing(x: f32, z: f32) -> ActorState {
    let position = MorkPosition::at_metres([x * VOXEL_METRES, VOXEL_METRES, z * VOXEL_METRES].map(f64::from))
        .expect("in the world");
    ActorState { position, grounded: true, ..ActorState::default() }
}

/// Where the walker's middle is, in voxels east and south.
#[allow(clippy::cast_precision_loss)] // a few chunks from the origin
fn voxels_of(state: &ActorState) -> [f32; 2] {
    [0, 2].map(|axis| (state.position.chunk[axis] as f32 * EDGE as f32) + state.position.offset[axis] / VOXEL_METRES)
}

/// The middle's distance from the wall's face at `WALL` of a walker that touches it, in voxels.
const CLEAR: f32 = 0.702;

/// The way, `[x, z]`, the walker at `state` goes by the move to a door, facing east and south as `toward` has it.
fn door_way(state: &ActorState, toward: [f32; 2], solids: impl Fn([i32; 3]) -> bool) -> Option<[f32; 2]> {
    let yaw = yaw_from_radians(toward[0].atan2(toward[1]));
    let wish = MoveInput { yaw, forward: FULL_INPUT, ..MoveInput::default() };
    // A goal 10 m off the way the walker faces, past any wall here that it faces.
    let goal = state.position.moved([10.0 * toward[0], 0.0, 10.0 * toward[1]]).expect("goal in world");
    to_a_door(&body(), &spacing(), step_seconds(30), state, (wish, &goal), &mut DoorStep::default(), &Ground(solids))
        .map(|bound| wish_direction(bound.input))
}

#[test]
fn no_step_is_taken_to_a_slit_a_gap_two_abreast_fit_an_opening_out_of_reach_or_along_an_unbroken_wall() {
    #[allow(clippy::reversed_empty_ranges)] // no opening
    for (what, opening, middle) in [
        ("an unbroken wall", 0..0, 2.2),
        ("a slit", 4..5, 2.2),
        ("a gap two abreast fit", 4..7, 2.2),
        ("an opening 1.05 m off", 4..6, 1.9),
    ] {
        let wall = door_in_a_wall(opening, 4);
        let way = door_way(&standing(10.0 - CLEAR, middle), [1.0, 0.0], |voxel| voxel[1] <= 0 || wall(voxel));
        assert_eq!(way, None, "{what}");
    }
}

#[test]
fn a_walker_steps_to_the_nearer_of_two_openings_and_to_the_lower_of_two_as_near() {
    let wall = door_in_a_wall(0..2, 4);
    let other = |from: i32| door_in_a_wall(from..from + 2, 4);
    let step = |middle: f32, second: i32| {
        let (wall, second) = (&wall, other(second));
        let way = door_way(&standing(10.0 - CLEAR, middle), [1.0, 0.0], move |voxel| {
            voxel[1] <= 0 || wall(voxel) && second(voxel)
        });
        way.expect("a door in reach")[1].signum()
    };
    assert!(step(3.2, 5) < 0.0, "the lower is nearer");
    assert!(step(3.8, 5) > 0.0, "the higher is nearer");
    assert!(step(4.0, 6) < 0.0, "as near: the lower");
    assert!(step(3.99, 6) < 0.0, "and still so once a step has made it the nearer");
}

#[test]
fn a_walker_in_a_corner_steps_along_the_wall_that_has_the_nearer_opening() {
    // Walls across x and across z at `WALL`, each with an opening two voxels wide from the column given.
    let step = |in_x_wall: i32, in_z_wall: i32| {
        let solid = move |[x, y, z]: [i32; 3]| {
            y <= 0
                || x == WALL && !(in_x_wall..in_x_wall + 2).contains(&z)
                || z == WALL && !(in_z_wall..in_z_wall + 2).contains(&x)
        };
        door_way(&standing(10.0 - CLEAR, 10.0 - CLEAR), [1.0, 1.0], solid).expect("a door in reach")
    };
    let [x, z] = step(6, 7);
    assert!(x < -0.9 && z > 0.0, "west along the wall across z: {x} {z}");
    let [x, z] = step(7, 6);
    assert!(z < -0.9 && x > 0.0, "north along the wall across x: {x} {z}");
}

#[test]
#[allow(clippy::cast_precision_loss)] // tenths of a voxel, and a sign
fn a_walker_is_turned_back_to_a_door_it_has_passed_only_by_a_goal_past_the_walls_face() {
    let habitus = body();
    // The wall across x or across z, before the walker or behind, with the opening up or down it from nothing.
    for (across, sign, side) in [0, 2].into_iter().flat_map(|a| [(a, 1, 1), (a, 1, -1), (a, -1, 1), (a, -1, -1)]) {
        let along = 2 - across;
        // A voxel's index mirrored is `-1 - index`, as a place mirrored is its negation.
        let mirrored = |index: i32, by: i32| if by > 0 { index } else { -1 - index };
        let solid = move |voxel: [i32; 3]| {
            voxel[1] <= 0 || mirrored(voxel[across], sign) == WALL && !(4..6).contains(&mirrored(voxel[along], side))
        };
        // Degrees from square into the wall, and voxels off it: touching, and up to half a metre. The walker is past
        // the opening, its wish leading on and a little into the wall.
        for degrees in [0.0_f32, 20.0, 45.0, 60.0, 80.0, 89.0, 89.9] {
            for off in 0..=9 {
                // At rest across the wall, as one that touches it is, and slow toward it.
                for slow in [0.0, 0.02] {
                    let slant = degrees.to_radians();
                    let mut toward = [0.0; 3];
                    (toward[across], toward[along]) = (sign as f32 * slant.cos(), side as f32 * slant.sin());
                    let yaw = yaw_from_radians(toward[0].atan2(toward[2]));
                    let wish = MoveInput { yaw, forward: FULL_INPUT, ..MoveInput::default() };
                    let mut place = [0.0; 3];
                    (place[across], place[along]) =
                        (sign as f32 * (10.0 - CLEAR - off as f32 / 10.0), side as f32 * 6.5);
                    let mut state = standing(place[0], place[2]);
                    state.velocity[across] = sign as f32 * slow;
                    state.velocity[along] = side as f32 * habitus.walk_speed * slant.sin();
                    // A goal `past` metres beyond the wall's near face, and as far along as the slant takes it.
                    let by = |past: f32| {
                        let far = (CLEAR + off as f32 / 10.0) * VOXEL_METRES + past;
                        let mut goal = [0.0; 3];
                        (goal[across], goal[along]) = (sign as f32 * far, side as f32 * far * slant.tan());
                        let goal_pos = state.position.moved(goal).expect("goal in world");
                        to_a_door(
                            &habitus,
                            &spacing(),
                            step_seconds(30),
                            &state,
                            (wish, &goal_pos),
                            &mut DoorStep::default(),
                            &Ground(solid),
                        )
                    };
                    let course =
                        format!("across {across} {sign}, opening {side}, {degrees} degrees, 0.{off} off, {slow}");
                    let short = by(-0.01);
                    assert!(short.is_none_or(|by| by.input == wish), "{course}, short of the face: {short:?}");
                    let past = by(0.01);
                    let steps = past.is_some_and(|by| by.input != wish);
                    // Off the wall it has stopped against nothing, however slow toward it.
                    assert!(if off == 0 { steps } else { past.is_none() }, "{course}, past the face: {past:?}");
                }
            }
        }
    }
}

#[test]
fn of_two_openings_as_near_a_body_that_fits_two_widths_steps_to_the_lower() {
    // 1.2 m across: an opening of three voxels holds it, and one of four, which two abreast do not fit.
    let habitus = MorkHabitus { radius: 0.6, ..body() };
    let state = standing(10.0 - 1.202, 10.0);
    // The wider opening down z and the narrower up it, each a voxel from the walker's middle.
    let solid = |[x, y, z]: [i32; 3]| y <= 0 || x == WALL && !(5..9).contains(&z) && !(11..14).contains(&z);
    let wish = MoveInput { yaw: 16384, forward: FULL_INPUT, ..MoveInput::default() };
    let goal = state.position.moved([AHEAD[0], 0.0, AHEAD[1]]).expect("goal in world");
    let by = to_a_door(
        &habitus,
        &spacing(),
        step_seconds(30),
        &state,
        (wish, &goal),
        &mut DoorStep::default(),
        &Ground(solid),
    )
    .expect("a door in reach")
    .input;
    assert!(wish_direction(by)[1] < 0.0, "to the lower: {:?}", wish_direction(by));
}

#[test]
fn a_step_to_a_door_keeps_the_facing_of_the_wish() {
    let solid = |[x, y, z]: [i32; 3]| y <= 0 || x == WALL && !(4..6).contains(&z);
    let wish = MoveInput { yaw: 16000, forward: FULL_INPUT, ..MoveInput::default() };
    let state = standing(10.0 - CLEAR, 2.2);
    let goal = state.position.moved([AHEAD[0], 0.0, AHEAD[1]]).expect("goal in world");
    let by = to_a_door(
        &body(),
        &spacing(),
        step_seconds(30),
        &state,
        (wish, &goal),
        &mut DoorStep::default(),
        &Ground(solid),
    )
    .expect("a door in reach")
    .input;
    assert_ne!(by, wish, "it steps");
    assert_eq!(by.yaw, wish.yaw);
}

#[test]
fn only_a_walker_that_touches_the_wall_steps() {
    let habitus = body();
    let solid = |[x, y, z]: [i32; 3]| y <= 0 || x == WALL && !(4..6).contains(&z);
    let walk = habitus.walk_speed;
    let near_parallel = 89.5_f32.to_radians();
    // Degrees from square into the wall that the wish has, and the velocity across the wall and along it.
    for (how, degrees, across, along) in [
        ("at rest", 0.0_f32, 0.0, 0.0),
        ("setting off", 0.0, 0.02, 0.0),
        ("turning about along the wall", 45.0, 0.0, -walk),
        ("turning about toward it", 0.0, -0.02, 0.0),
        ("walking near parallel", 89.5, walk * near_parallel.cos(), walk * near_parallel.sin()),
    ] {
        let slant = degrees.to_radians();
        let yaw = yaw_from_radians(slant.cos().atan2(slant.sin()));
        let wish = MoveInput { yaw, forward: FULL_INPUT, ..MoveInput::default() };
        // Metres clear of the wall: touching it, as a step rests a body, and from a few millimetres off.
        for clear in [SKIN, 0.005, 0.01, 0.1, 0.25, 0.45, 0.5] {
            let mut state = standing(10.0 - (habitus.radius + clear) / VOXEL_METRES, 6.5);
            state.velocity = [across, 0.0, along];
            let goal = state.position.moved([AHEAD[0], 0.0, AHEAD[1]]).expect("goal in world");
            let by = to_a_door(
                &habitus,
                &spacing(),
                step_seconds(30),
                &state,
                (wish, &goal),
                &mut DoorStep::default(),
                &Ground(solid),
            );
            assert_eq!(by.is_some_and(|by| by.input != wish), clear == SKIN, "{how}, {clear} m clear: {by:?}");
        }
    }
}

/// A walker that wishes on every tick at a goal that stands still beyond the wall, from square past the opening to far
/// along the wall on either side, from a stand and from sliding away at full pace. From a stand it gains on the
/// opening on every tick; from sliding away, on every tick after those its acceleration needs to turn it about.
#[test]
#[allow(clippy::cast_precision_loss)] // a sign
fn a_walker_that_steps_gains_on_the_opening_on_every_tick_once_it_has_turned_about() {
    let (habitus, dt) = (body(), step_seconds(30));
    // Ticks until a velocity of full pace away has become one toward the opening.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a few ticks
    let turning = (habitus.walk_speed / (habitus.ground_acceleration * dt)).floor() as u32;
    // The wall across x or across z, before the walker or behind, with the opening up or down it from the walker.
    for (across, sign, side) in [0, 2].into_iter().flat_map(|a| [(a, 1, 1), (a, 1, -1), (a, -1, 1), (a, -1, -1)]) {
        let along = 2 - across;
        // A voxel's index mirrored is `-1 - index`, as a place mirrored is its negation.
        let mirrored = |index: i32, by: i32| if by > 0 { index } else { -1 - index };
        let solid = move |voxel: [i32; 3]| {
            voxel[1] <= 0 || mirrored(voxel[across], sign) == WALL && !(4..6).contains(&mirrored(voxel[along], side))
        };
        // Where the walker, touching the wall, starts along it, and at what pace away from the opening: from a stand,
        // and nearer and sliding.
        for (from, away) in [(2.2, 0.0), (3.2, habitus.walk_speed)] {
            // Voxels past the wall's far face, and along the wall from the opening's middle: the last square on from
            // where the walker starts.
            let asides = [-60.0_f32, -20.0, -6.0, -1.0, 0.0, 1.0, 6.0, 20.0, 60.0, from - 5.0];
            for (past, aside) in
                [0.1_f32, 1.0, 6.0, 20.0].into_iter().flat_map(|past| asides.map(|aside| (past, aside)))
            {
                let mut goal = [0.0; 3];
                (goal[across], goal[along]) = (sign as f32 * (11.0 + past), side as f32 * (5.0 + aside));
                let mut place = [0.0; 3];
                (place[across], place[along]) = (sign as f32 * (10.0 - CLEAR), side as f32 * from);
                let mut state = standing(place[0], place[2]);
                state.velocity[along] = -side as f32 * away;
                let turning = if away > 0.0 { turning } else { 0 };
                // How far short of the opening's middle the walker is, in voxels.
                let short = |state: &ActorState| 5.0 - side as f32 * voxels_of(state)[along / 2];
                let course =
                    format!("across {across} {sign}, opening {side}, {away} away, goal {past} past and {aside} aside");
                let mut ticks = 0;
                let mut fitted = false;
                let mut door = DoorStep::NONE;
                let goal_pos = MorkPosition::at_metres([
                    f64::from(goal[0]) * f64::from(VOXEL_METRES),
                    f64::from(VOXEL_METRES),
                    f64::from(goal[2]) * f64::from(VOXEL_METRES),
                ])
                .expect("goal in world");
                loop {
                    let [x, z] = voxels_of(&state);
                    let offset = [goal[0] - x, goal[2] - z].map(|part| part * VOXEL_METRES);
                    let yaw = yaw_from_radians(offset[0].atan2(offset[1]));
                    let wish = MoveInput { yaw, forward: FULL_INPUT, ..MoveInput::default() };
                    let Some(by) =
                        to_a_door(&habitus, &spacing(), dt, &state, (wish, &goal_pos), &mut door, &Ground(solid))
                    else {
                        break;
                    };
                    let was = short(&state);
                    state = step(&habitus, dt, &state, by.input, &Ground(solid));
                    ticks += 1;
                    if !fitted {
                        assert!(ticks <= turning || short(&state) < was, "{course}: no gain on tick {ticks}");
                        if short(&state).abs() <= 0.3 - SKIN / VOXEL_METRES + 1e-4 {
                            fitted = true;
                        } else {
                            assert!(ticks < 30, "{course}: never fits");
                        }
                    }
                    assert!(ticks < 60, "{course}: never clears wall");
                }
                // The body, 0.7 m wide, is as far through as the opening was asked to be free: two voxels.
                let through = sign as f32 * voxels_of(&state)[across / 2] - 0.7 - 10.0;
                assert!(through >= 2.0 - 1e-3, "{course}: let go {through} voxels through");
            }
        }
    }
}

/// The habitus and hunt timing of a spaced straight hunter, as `sim::pack` runs it.
fn hunter() -> (MorkHabitus, HuntContent) {
    let actors = test_shared().actors();
    let kind = actors.kind_number("mork.test:spaced_steerer").expect("spaced steerer");
    (*actors.habitus_table().of(kind).expect("habitus"), actors.hunt_table().of(kind).expect("hunt"))
}

enum Walk {
    /// Reached the goal within the course's ticks, on this tick.
    Arrived(u32),
    /// Did not arrive, and counted as held (`Sample::stood_for >= stuck_s`) on at least one tick of the 2 s past the
    /// bound.
    Held,
    /// Neither arrived nor counted as held during the 2 s past the bound, with its places over that watch.
    Neither(Vec<[f32; 2]>),
}

/// Walks a lone hunter from `start` toward `goal` (both in metres) by `to_a_door`, or by its wish where that gives
/// `None`, until it is within its reach of `goal`. When `watch_ticks > 0` and it has not arrived within the arrival
/// bound, walks on for `watch_ticks` more and checks whether it arrives or counts as held (`Sample::stood_for`) on at
/// least one tick of that watch.
fn walk_to(
    habitus: &MorkHabitus,
    hunt: HuntContent,
    start: [f32; 2],
    goal: [f32; 2],
    watch_ticks: u32,
    solid: impl Fn([i32; 3]) -> bool,
) -> (Walk, f32, [f32; 2]) {
    const TICK_HZ: u32 = 30;
    let dt = step_seconds(TICK_HZ);
    let mut state = standing(start[0] / VOXEL_METRES, start[1] / VOXEL_METRES);
    assert!(!overlaps_solid(habitus, &state.position, &Ground(&solid)), "start {start:?} is in solid");
    let straight = ((goal[0] - start[0]).hypot(goal[1] - start[1]) - habitus.reach).max(0.0);
    let bound = 1.5 * straight / habitus.walk_speed * 30.0 + 2.0 * 30.0;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a few hundred ticks
    let limit = bound.floor() as u32;
    let stuck_ticks = duration_ticks(hunt.stuck_s, TICK_HZ);
    let mut sample = Sample::NONE;
    let mut door = DoorStep::NONE;
    let goal_pos =
        MorkPosition::at_metres([f64::from(goal[0]), f64::from(VOXEL_METRES), f64::from(goal[1])]).expect("goal");
    let mut at_m = start;
    let mut held = false;
    let mut watch = Vec::with_capacity(watch_ticks as usize);
    for tick in 1..=limit + watch_ticks {
        let offset = [goal[0] - at_m[0], goal[1] - at_m[1]];
        let yaw = yaw_from_radians(offset[0].atan2(offset[1]));
        let wish = MoveInput { yaw, forward: FULL_INPUT, ..MoveInput::default() };
        let input = to_a_door(habitus, &spacing(), dt, &state, (wish, &goal_pos), &mut door, &Ground(&solid))
            .map_or(wish, |by| by.input);
        state = step(habitus, dt, &state, input, &Ground(&solid));
        at_m = voxels_of(&state).map(|v| v * VOXEL_METRES);
        let stood = sample.stood_for(&state.position, u64::from(tick), hunt.stuck_m);
        if (goal[0] - at_m[0]).hypot(goal[1] - at_m[1]) <= habitus.reach {
            return (Walk::Arrived(tick), bound, at_m);
        }
        if tick > limit {
            held |= stood >= stuck_ticks;
            watch.push(at_m);
        }
    }
    let outcome = if held { Walk::Held } else { Walk::Neither(watch) };
    (outcome, bound, at_m)
}

/// A straight-walking hunter finds no routes (D-4CAVBY52XNUR55NB): it slides off what blocks it and, where held at a
/// post with its player behind it, stands until bashing takes over once its sample reaches `stuck_s`. So in a field of
/// posts arriving by 2 s past the bound or counting as held on at least one tick of those 2 s is allowed, while
/// oscillating to and fro between openings never reaches `stuck_s` and fails; around the corner of two perpendicular
/// openings it must arrive within the bound.
#[test]
fn a_lone_hunter_passes_corner_posts_and_arrives_or_stands_held_in_a_field_of_posts() {
    let (habitus, hunt) = hunter();
    let mut worst: Option<(f32, String)> = None;
    let mut note_arrived = |label: &str, ticks: u32, bound: f32, end: [f32; 2]| {
        let share = f32::from(u16::try_from(ticks).expect("a few ticks")) / bound;
        if worst.as_ref().is_none_or(|(most, _)| share > *most) {
            worst = Some((share, format!("{label}: arrived at tick {ticks} of {bound:.1} (end {end:?})")));
        }
    };

    // Three posts of one voxel, 1 m high, making two perpendicular one-lane openings sharing a corner, turned to all
    // four quarters: must arrive within the bound.
    for quarter in 0..4_u8 {
        let turn = |[x, z]: [f32; 2]| match quarter {
            0 => [x, z],
            1 => [-z, x],
            2 => [-x, -z],
            _ => [z, -x],
        };
        let unturn = |[vx, vz]: [i32; 2]| match quarter {
            0 => [vx, vz],
            1 => [vz, -1 - vx],
            2 => [-1 - vx, -1 - vz],
            _ => [-1 - vz, vx],
        };
        let solid = move |[vx, y, vz]: [i32; 3]| {
            if y <= 0 {
                return true;
            }
            if !(1..=2).contains(&y) {
                return false;
            }
            let [ix, iz] = unturn([vx, vz]);
            matches!((ix, iz), (0 | -3, 0) | (0, -3))
        };
        let (start, goal) = (turn([-0.25, -0.3505]), turn([3.0, 3.0]));
        let (outcome, bound, end) = walk_to(&habitus, hunt, start, goal, 0, solid);
        match outcome {
            Walk::Arrived(ticks) => note_arrived(&format!("corner quarter {quarter}"), ticks, bound, end),
            Walk::Held | Walk::Neither(_) => {
                panic!("corner quarter {quarter}: missed bound {bound:.1}, ended at [{:.3}, {:.3}]", end[0], end[1]);
            }
        }
    }

    // A field of one-voxel posts, 1 m apart on both axes and 2 blocks high, with the player 6 m off in 16 directions
    // and the hunter starting at several parts of a voxel: must arrive by 2 s past the bound, or count as held on at
    // least one tick of those 2 s.
    let field = |[x, y, z]: [i32; 3]| y <= 0 || (1..=2).contains(&y) && x.rem_euclid(3) == 0 && z.rem_euclid(3) == 0;
    let starts = [[1.0, 1.0], [1.25, 1.1495], [0.9, 1.05], [0.25, 1.0], [1.0, 0.25], [1.1, 0.86]];
    let (mut arrived, mut held) = (0_u32, 0_u32);
    let mut neither = Vec::new();
    for start in starts {
        for dir in 0..16_u8 {
            let angle = f32::from(dir) * std::f32::consts::TAU / 16.0;
            let goal = [start[0] + 6.0 * angle.cos(), start[1] + 6.0 * angle.sin()];
            let (outcome, bound, end) = walk_to(&habitus, hunt, start, goal, 60, field);
            match outcome {
                Walk::Arrived(ticks) => {
                    arrived += 1;
                    note_arrived(&format!("field start {start:?} dir {dir}"), ticks, bound, end);
                }
                Walk::Held => held += 1,
                Walk::Neither(watch) => {
                    neither.push(format!(
                        "field start {start:?} dir {dir} (bound {bound:.1}, end [{:.3}, {:.3}]): last 2 s {:?}",
                        end[0], end[1], watch
                    ));
                }
            }
        }
    }

    if let Some((_, ref line)) = worst {
        println!("posts worst arriving: {line}; field: {arrived} arrived, {held} held, {} neither", neither.len());
    }
    assert!(
        neither.is_empty(),
        "{} of 96 field courses neither arrived nor stood held; first:\n{}",
        neither.len(),
        neither[0]
    );
}

#[test]
fn the_move_to_a_door_reads_no_more_voxels_than_it_says() {
    // As its comment states, for this body: 1,230 for a search and 120 for a hunter that holds on.
    const MOST_SEARCH: u32 = 1_230;
    const MOST_HELD: u32 = 120;
    let reads = Cell::new(0);
    let mut most_search = 0;
    // Two walls with openings at every place about the walker, both open behind and with an opposite wall making a
    // one-lane passage, and the walker at every part of a voxel.
    for passage in [false, true] {
        for opening in 4..12 {
            for part in 0..10 {
                #[allow(clippy::cast_precision_loss)] // a tenth
                let part = part as f32 / 10.0;
                for period in [3, 4, 6] {
                    let solid = |[x, y, z]: [i32; 3]| {
                        reads.set(reads.get() + 1);
                        let open = |column: i32| (column - opening).rem_euclid(period) < 2;
                        y <= 0
                            || x == WALL && !open(z)
                            || z == WALL && !open(x)
                            || passage && (x == WALL - 3 || z == WALL - 3)
                    };
                    let state = standing(10.0 - CLEAR, 8.0 + part);
                    for state in [state, standing(10.0 - CLEAR, 10.0 - CLEAR - part)] {
                        reads.set(0);
                        let wish = MoveInput { yaw: 8192, forward: FULL_INPUT, ..MoveInput::default() };
                        let goal = state.position.moved([10.0, 0.0, 10.0]).expect("goal");
                        to_a_door(
                            &body(),
                            &spacing(),
                            step_seconds(30),
                            &state,
                            (wish, &goal),
                            &mut DoorStep::default(),
                            &Ground(solid),
                        );
                        most_search = most_search.max(reads.get());
                    }
                }
            }
        }
    }
    println!("most voxels read: search {most_search} (bound {MOST_SEARCH})");
    assert!(most_search <= MOST_SEARCH, "{most_search} voxels read on search, at most {MOST_SEARCH}");
    assert_held_reads_within_bound(MOST_HELD);
}

/// Checks the held-step voxel-read bound (including the exact 5-row overhang ceiling and zero-read drop guards).
fn assert_held_reads_within_bound(most_held_bound: u32) {
    let reads = Cell::new(0);
    let mut most_held = 0;
    let wall_only = |[x, y, z]: [i32; 3]| {
        reads.set(reads.get() + 1);
        y <= 0 || x == WALL && !(4..6).contains(&z)
    };
    let habitus = body();
    let dt = step_seconds(30);
    let goal = MorkPosition::at_metres([10.0, f64::from(VOXEL_METRES), 2.5]).expect("goal");
    let wish = MoveInput { yaw: 16384, forward: FULL_INPUT, ..MoveInput::default() };

    // Normal walk through the opening from the far edge of reach, sliding away first so braking reaches the 6th column.
    let mut state = standing(10.0 - CLEAR, 8.0);
    state.velocity = [0.0, 0.0, habitus.walk_speed];
    let mut door = DoorStep::NONE;
    let first = to_a_door(&habitus, &spacing(), dt, &state, (wish, &goal), &mut door, &Ground(wall_only))
        .expect("begins step")
        .input;
    state = step(&habitus, dt, &state, first, &Ground(wall_only));
    for _ in 0..60 {
        reads.set(0);
        let Some(by) = to_a_door(&habitus, &spacing(), dt, &state, (wish, &goal), &mut door, &Ground(wall_only)) else {
            most_held = most_held.max(reads.get());
            break;
        };
        most_held = most_held.max(reads.get());
        state = step(&habitus, dt, &state, by.input, &Ground(wall_only));
    }

    // Worst-case 5-row airborne geometry: 3 layers before the wall, 6 columns along it, and only the top row solid so
    // the jambs do not short-circuit early.
    let overhang = |[x, y, z]: [i32; 3]| {
        reads.set(reads.get() + 1);
        y <= 0 || y == 5 && x == WALL && !(4..6).contains(&z)
    };
    let at_risen = |x_vox: f32, z_vox: f32| ActorState {
        position: MorkPosition::at_metres([
            f64::from(x_vox * VOXEL_METRES),
            f64::from(VOXEL_METRES + 0.25),
            f64::from(z_vox * VOXEL_METRES),
        ])
        .expect("in world"),
        ..ActorState::default()
    };
    let start = at_risen(10.0 - CLEAR, 8.0);
    let mut held_door = DoorStep::NONE;
    assert!(to_a_door(&habitus, &spacing(), dt, &start, (wish, &goal), &mut held_door, &Ground(overhang)).is_some());
    // Leading edge at 9.02 (in layer 9, body spans layers 7, 8, 9), 5 rows high (risen 0.25 m), 1.49 m past opening.
    reads.set(0);
    let _ =
        to_a_door(&habitus, &spacing(), dt, &at_risen(8.32, 8.98), (wish, &goal), &mut held_door, &Ground(overhang));
    most_held = most_held.max(reads.get());
    assert_eq!(reads.get(), most_held_bound, "worst-case 5-row held tick exercises the exact 120-read ceiling");

    // Past the reach + 1 voxel, or with leading edge behind the layer before the wall: lets go before reading anything.
    for (label, x_vox, z_vox) in [("past reach", 10.0 - CLEAR, 9.02), ("behind pre-wall layer", 8.29, 8.0)] {
        let mut drop_door = DoorStep::NONE;
        assert!(
            to_a_door(&habitus, &spacing(), dt, &start, (wish, &goal), &mut drop_door, &Ground(overhang)).is_some()
        );
        reads.set(0);
        assert!(
            to_a_door(
                &habitus,
                &spacing(),
                dt,
                &at_risen(x_vox, z_vox),
                (wish, &goal),
                &mut drop_door,
                &Ground(overhang)
            )
            .is_none()
        );
        assert_eq!(reads.get(), 0, "{label}: let go before reading anything");
    }

    println!("most voxels read: held {most_held} (bound {most_held_bound})");
    assert!(most_held <= most_held_bound, "{most_held} voxels read while holding on, at most {most_held_bound}");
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

#[test]
fn a_lone_hunter_goes_through_both_doors_of_the_porch_and_the_recess() {
    let (habitus, _) = hunter();
    let dt = step_seconds(30);
    let step_course =
        |start: [f32; 2], goal_m: [f32; 2], limit: u32, solid: &dyn Fn([i32; 3]) -> bool| -> Vec<[f32; 2]> {
            let mut state = standing(start[0] / VOXEL_METRES, start[1] / VOXEL_METRES);
            let goal = MorkPosition::at_metres([f64::from(goal_m[0]), f64::from(VOXEL_METRES), f64::from(goal_m[1])])
                .expect("goal in world");
            let mut door = DoorStep::NONE;
            let mut path = Vec::with_capacity(limit as usize);
            for _ in 0..limit {
                let at = voxels_of(&state).map(|v| v * VOXEL_METRES);
                let yaw = yaw_from_radians((goal_m[0] - at[0]).atan2(goal_m[1] - at[1]));
                let wish = MoveInput { yaw, forward: FULL_INPUT, ..MoveInput::default() };
                let input = to_a_door(&habitus, &spacing(), dt, &state, (wish, &goal), &mut door, &Ground(solid))
                    .map_or(wish, |by| by.input);
                state = step(&habitus, dt, &state, input, &Ground(solid));
                let now = voxels_of(&state).map(|v| v * VOXEL_METRES);
                path.push(now);
                if (goal_m[0] - now[0]).hypot(goal_m[1] - now[1]) <= habitus.reach {
                    break;
                }
            }
            path
        };

    for mirror in [1_i32, -1] {
        #[allow(clippy::cast_precision_loss)]
        let sign = mirror as f32;
        let m_vox = |v: i32| if mirror > 0 { v } else { -1 - v };

        // The porch: walls at x = 0..0.5 and 1.5..2 m, openings at z = -1..0 and -2..-1 m.
        let porch = move |[x, y, z]: [i32; 3]| {
            y <= 0
                || (1..=4).contains(&y)
                    && ((x == 0 && !(-2..0).contains(&m_vox(z))) || (x == 3 && !(-4..-2).contains(&m_vox(z))))
        };
        let path = step_course([-0.351, sign * 0.98], [2.4, sign * 5.0], 240, &porch);
        assert!(path.iter().any(|&[x, _]| x >= 0.5 + habitus.radius), "porch ({mirror}): never passed first door");
        assert!(path.iter().any(|&[x, _]| x >= 2.0 + habitus.radius), "porch ({mirror}): never passed second door");
        let end = *path.last().expect("stepped");
        assert!((2.4 - end[0]).hypot(sign * 5.0 - end[1]) <= habitus.reach, "porch ({mirror}): ended at {end:?}");

        // The recess: wall at x = 0..0.5 with openings at z = -1..0 and 2..3; back wall at x = 1..1.5 ending at z = 0.5;
        // cross-wall at z = 0..0.5 with an opening at x = -1..0.
        let recess = move |[x, y, z]: [i32; 3]| {
            if y <= 0 {
                return true;
            }
            if !(1..=4).contains(&y) {
                return false;
            }
            let mz = m_vox(z);
            (x == 0 && !(-2..0).contains(&mz) && !(4..6).contains(&mz))
                || (x == 2 && mz <= 0)
                || (mz == 0 && !(-2..0).contains(&x) && x <= 2)
        };
        let path = step_course([-0.351, sign * -1.5], [3.0, sign * 1.25], 240, &recess);
        let entered = path.iter().position(|&[x, z]| x > 0.5 && sign * z < 0.0).expect("recess: entered first door");
        let exited = path[entered..]
            .iter()
            .position(|&[_, z]| sign * z >= 0.5 + habitus.radius)
            .map(|i| entered + i)
            .expect("recess: exited through cross-wall door");
        assert!(
            path[exited..].iter().any(|&[x, _]| x >= 0.5 + habitus.radius),
            "recess ({mirror}): never passed second door"
        );
        let end = *path.last().expect("stepped");
        assert!((3.0 - end[0]).hypot(sign * 1.25 - end[1]) <= habitus.reach, "recess ({mirror}): ended at {end:?}");
    }
}

#[test]
fn a_zero_door_reach_steps_only_for_an_opening_that_holds_the_walkers_centre() {
    let solid = |[x, y, z]: [i32; 3]| y <= 0 || x == WALL && !(4..6).contains(&z);
    let zero = door_spacing(0.0, 2.0);
    let (habitus, dt) = (body(), step_seconds(30));
    let wish = MoveInput { yaw: 16384, forward: FULL_INPUT, ..MoveInput::default() };
    let try_at = |z_vox: f32| {
        let state = standing(10.0 - CLEAR, z_vox);
        let goal = state.position.moved([AHEAD[0], 0.0, AHEAD[1]]).expect("goal in world");
        to_a_door(&habitus, &zero, dt, &state, (wish, &goal), &mut DoorStep::default(), &Ground(solid))
    };
    // Inside the opening's columns or on its edges, a jamb catches the side of the body and zero reach still steps in.
    for (z_vox, toward_middle) in [(4.0, 1.0_f32), (4.2, 1.0), (5.8, -1.0), (6.0, -1.0)] {
        let by =
            try_at(z_vox).unwrap_or_else(|| panic!("at z = {z_vox} voxels: expected a step into the opening")).input;
        assert!(
            wish_direction(by)[1] * toward_middle > 0.0,
            "at z = {z_vox} voxels: stepped {:?}, expected sign {toward_middle}",
            wish_direction(by)
        );
    }
    // Outside the opening's columns by even 0.05 m, zero reach never steps to an opening beside it.
    for z_vox in [3.9, 6.1] {
        assert_eq!(try_at(z_vox), None, "at z = {z_vox} voxels: outside the opening");
    }
    // Walking from a jamb catch with zero reach still clears the wall and goes through.
    let mut state = standing(10.0 - CLEAR, 4.2);
    let goal = MorkPosition::at_metres([10.0, f64::from(VOXEL_METRES), 2.5]).expect("goal in world");
    let mut door = DoorStep::NONE;
    for _ in 0..60 {
        let Some(by) = to_a_door(&habitus, &zero, dt, &state, (wish, &goal), &mut door, &Ground(solid)) else {
            break;
        };
        state = step(&habitus, dt, &state, by.input, &Ground(solid));
    }
    assert!(voxels_of(&state)[0] > 11.0 + habitus.radius / VOXEL_METRES, "cleared the wall: {:?}", voxels_of(&state));
}

#[test]
fn two_kinds_with_different_door_reach_m_differ_at_the_same_wall() {
    let mut actors = test_shared().actors().clone();
    let short_kind = actors.kind_number("mork.test:spaced_steerer").expect("spaced steerer");
    let long_kind = actors.kind_number("mork.test:navigator").expect("navigator");
    actors
        .kinds
        .get_mut("mork.test:spaced_steerer")
        .expect("spaced steerer")
        .spacing
        .as_mut()
        .expect("spaced")
        .door_reach_m = 0.5;
    actors.kinds.get_mut("mork.test:navigator").expect("navigator").spacing.as_mut().expect("spaced").door_reach_m =
        1.0;
    let mut table =
        SpacingTable::of(&actors.hunt_table(), &actors.habitus_table(), step_seconds(30), 16).expect("spaced kinds");
    table.gather();

    let solid = |[x, y, z]: [i32; 3]| y <= 0 || x == WALL && !(4..6).contains(&z);
    // 0.7 m south of the opening's edge at z = 4: past 0.5 m and within 1.0 m.
    let state = standing(10.0 - CLEAR, 2.6);
    let wish = MoveInput { yaw: 16384, forward: FULL_INPUT, ..MoveInput::default() };
    let goal = state.position.moved([AHEAD[0], 0.0, AHEAD[1]]).expect("goal in world");
    let (habitus, dt) = (body(), step_seconds(30));

    let mut short_step = None;
    let short_move = table.separated(short_kind, 0, &state, wish, |kind_spacing, _| {
        short_step =
            to_a_door(&habitus, kind_spacing, dt, &state, (wish, &goal), &mut DoorStep::default(), &Ground(solid));
        short_step
    });
    assert_eq!(short_step, None, "0.5 m reach does not step to a door 0.7 m off");
    assert_eq!(short_move, wish);

    let mut long_step = None;
    let long_move = table.separated(long_kind, 1, &state, wish, |kind_spacing, _| {
        long_step =
            to_a_door(&habitus, kind_spacing, dt, &state, (wish, &goal), &mut DoorStep::default(), &Ground(solid));
        long_step
    });
    let stepped = long_step.expect("1.0 m reach steps to a door 0.7 m off");
    assert_eq!(long_move, stepped.input);
    assert_ne!(stepped.input, wish);
    assert!(wish_direction(stepped.input)[1] > 0.0, "steps toward the opening: {:?}", wish_direction(stepped.input));
}

#[test]
fn a_goal_moved_between_two_kinds_door_again_m_lets_only_one_step_again() {
    let mut actors = test_shared().actors().clone();
    let soon_kind = actors.kind_number("mork.test:spaced_steerer").expect("spaced steerer");
    let late_kind = actors.kind_number("mork.test:navigator").expect("navigator");
    actors
        .kinds
        .get_mut("mork.test:spaced_steerer")
        .expect("spaced steerer")
        .spacing
        .as_mut()
        .expect("spaced")
        .door_again_m = 1.0;
    actors.kinds.get_mut("mork.test:navigator").expect("navigator").spacing.as_mut().expect("spaced").door_again_m =
        2.0;
    let mut table =
        SpacingTable::of(&actors.hunt_table(), &actors.habitus_table(), step_seconds(30), 16).expect("spaced kinds");
    table.gather();

    let solid = |[x, y, z]: [i32; 3]| y <= 0 || x == WALL && !(4..6).contains(&z);
    let at_wall = standing(10.0 - CLEAR, 3.0);
    let away = standing(7.0, 3.0);
    let wish = MoveInput { yaw: 16384, forward: FULL_INPUT, ..MoveInput::default() };
    let goal_at = |x: f64, z: f64| MorkPosition::at_metres([x, f64::from(VOXEL_METRES), z]).expect("goal in world");
    let (habitus, dt) = (body(), step_seconds(30));

    let goal_1 = goal_at(10.0, 2.5);
    let (mut soon_mem, mut late_mem) = (DoorStep::NONE, DoorStep::NONE);
    let ask =
        |table: &mut SpacingTable, kind: u8, id: u16, state: &ActorState, goal: &MorkPosition, mem: &mut DoorStep| {
            let mut out = None;
            table.separated(kind, id, state, wish, |kind_spacing, _| {
                out = to_a_door(&habitus, kind_spacing, dt, state, (wish, goal), mem, &Ground(solid));
                out
            });
            out
        };

    // Both take the door once and anchor `goal_1`, then leave the wall so their held opening drops while memory stays.
    assert!(ask(&mut table, soon_kind, 0, &at_wall, &goal_1, &mut soon_mem).is_some());
    assert!(ask(&mut table, late_kind, 1, &at_wall, &goal_1, &mut late_mem).is_some());
    assert_eq!(ask(&mut table, soon_kind, 0, &away, &goal_1, &mut soon_mem), None);
    assert_eq!(ask(&mut table, late_kind, 1, &away, &goal_1, &mut late_mem), None);

    // With the goal still at `goal_1`, neither steps to the same door again.
    assert_eq!(ask(&mut table, soon_kind, 0, &at_wall, &goal_1, &mut soon_mem), None);
    assert_eq!(ask(&mut table, late_kind, 1, &at_wall, &goal_1, &mut late_mem), None);

    // Moved by 1.5 m (past 1.0 m, short of 2.0 m): only the shorter `door_again_m` forgets and steps again.
    let goal_2 = goal_at(10.0, 4.0);
    let again = ask(&mut table, soon_kind, 0, &at_wall, &goal_2, &mut soon_mem).expect("1.0 m kind steps again");
    assert_ne!(again.input, wish);
    assert_eq!(ask(&mut table, late_kind, 1, &at_wall, &goal_2, &mut late_mem), None, "2.0 m kind still remembers");

    // Moved by 2.5 m from `goal_1` (past 2.0 m): now the longer kind forgets and steps again too.
    let goal_3 = goal_at(10.0, 5.0);
    let late_again = ask(&mut table, late_kind, 1, &at_wall, &goal_3, &mut late_mem).expect("2.0 m kind steps again");
    assert_ne!(late_again.input, wish);
}

#[test]
fn door_again_m_bounds_hold_for_across_resolution_and_span() {
    let solid = |[x, y, z]: [i32; 3]| y <= 0 || x == WALL && !(4..6).contains(&z);
    let at_wall = standing(10.0 - CLEAR, 3.0);
    let away = standing(7.0, 3.0);
    let wish = MoveInput { yaw: 16384, forward: FULL_INPUT, ..MoveInput::default() };
    let (habitus, dt) = (body(), step_seconds(30));
    let goal_1 = MorkPosition::at_metres([10.0, f64::from(VOXEL_METRES), 2.5]).expect("goal in world");

    // At `MIN_DOOR_AGAIN_M`, a stationary goal never forgets and steps end.
    let min_spacing = door_spacing(1.0, MIN_DOOR_AGAIN_M);
    let mut mem = DoorStep::NONE;
    assert!(to_a_door(&habitus, &min_spacing, dt, &at_wall, (wish, &goal_1), &mut mem, &Ground(solid)).is_some());
    assert_eq!(to_a_door(&habitus, &min_spacing, dt, &away, (wish, &goal_1), &mut mem, &Ground(solid)), None);
    assert_eq!(to_a_door(&habitus, &min_spacing, dt, &at_wall, (wish, &goal_1), &mut mem, &Ground(solid)), None);

    // At `MAX_DOOR_AGAIN_M`, one `Across` unit (1/4096 m) shy still refuses, and the bound itself forgets without wrap.
    let max_spacing = door_spacing(1.0, MAX_DOOR_AGAIN_M);
    let mut mem = DoorStep::NONE;
    assert!(to_a_door(&habitus, &max_spacing, dt, &at_wall, (wish, &goal_1), &mut mem, &Ground(solid)).is_some());
    assert_eq!(to_a_door(&habitus, &max_spacing, dt, &away, (wish, &goal_1), &mut mem, &Ground(solid)), None);
    let one_unit = 1.0 / 4096.0_f64;
    let shy = MorkPosition::at_metres([10.0 + f64::from(MAX_DOOR_AGAIN_M) - one_unit, f64::from(VOXEL_METRES), 2.5])
        .expect("goal in world");
    assert!(Across::of(&goal_1).distance_sq(Across::of(&shy)) < MAX_DOOR_AGAIN_M * MAX_DOOR_AGAIN_M);
    assert_eq!(to_a_door(&habitus, &max_spacing, dt, &at_wall, (wish, &shy), &mut mem, &Ground(solid)), None);
    let reached = MorkPosition::at_metres([10.0 + f64::from(MAX_DOOR_AGAIN_M), f64::from(VOXEL_METRES), 2.5])
        .expect("goal in world");
    assert!(Across::of(&goal_1).distance_sq(Across::of(&reached)) >= MAX_DOOR_AGAIN_M * MAX_DOOR_AGAIN_M);
    assert!(to_a_door(&habitus, &max_spacing, dt, &at_wall, (wish, &reached), &mut mem, &Ground(solid)).is_some());
}

#[test]
#[allow(clippy::cast_precision_loss)] // a few voxels and a sign
fn to_a_door_marks_in_lane_past_the_walls_near_face_on_both_axes_and_directions() {
    let (habitus, dt, sp) = (body(), step_seconds(30), spacing());
    let wall_face_m = WALL as f32 * VOXEL_METRES;

    for (across, sign) in [(0_usize, 1_i32), (0, -1), (2, 1), (2, -1)] {
        let along = 2 - across;
        let sign_f = sign as f32;
        let mirrored = |index: i32| if sign > 0 { index } else { -1 - index };
        let solid =
            move |voxel: [i32; 3]| voxel[1] <= 0 || mirrored(voxel[across]) == WALL && !(4..6).contains(&voxel[along]);

        let mut toward = [0.0_f32; 3];
        toward[across] = sign_f;
        let yaw = yaw_from_radians(toward[0].atan2(toward[2]));
        let wish = MoveInput { yaw, forward: FULL_INPUT, ..MoveInput::default() };

        let state_at = |past_near_face_m: f32, along_vox: f32| {
            let mut m = [0.0_f64; 3];
            m[1] = f64::from(VOXEL_METRES);
            m[across] = f64::from(sign_f * (wall_face_m - habitus.radius + past_near_face_m));
            m[along] = f64::from(along_vox * VOXEL_METRES);
            let position = MorkPosition::at_metres(m).expect("in the world");
            ActorState { position, grounded: true, ..ActorState::default() }
        };
        let mut goal_m = [0.0_f64; 3];
        goal_m[1] = f64::from(VOXEL_METRES);
        goal_m[across] = f64::from(sign_f * (wall_face_m + 5.0));
        goal_m[along] = f64::from(5.0 * VOXEL_METRES);
        let goal = MorkPosition::at_metres(goal_m).expect("goal in world");

        let mut expected_lane = [0.0_f32; 2];
        expected_lane[across / 2] = sign_f;

        // 1. Direct boundary probes right at the near face's `2 * SKIN` threshold while holding the opening.
        let mut door = DoorStep::NONE;
        let start = state_at(-SKIN, 3.0);
        let begun = to_a_door(&habitus, &sp, dt, &start, (wish, &goal), &mut door, &Ground(solid))
            .unwrap_or_else(|| panic!("axis {across} sign {sign}: expected step to start"));
        assert_eq!(begun.lane, None, "axis {across} sign {sign}: starting beside wall must not be in lane");

        for (label, past_m, expected) in [
            ("short of near face", -SKIN, None),
            ("within 2*SKIN margin", 2.0 * SKIN - 5e-4, None),
            ("just past 2*SKIN margin", 2.0 * SKIN + 5e-4, Some(expected_lane)),
            ("mid-wall", 0.25, Some(expected_lane)),
        ] {
            let mut probe = door;
            let bound = to_a_door(&habitus, &sp, dt, &state_at(past_m, 5.0), (wish, &goal), &mut probe, &Ground(solid))
                .unwrap_or_else(|| panic!("axis {across} sign {sign} ({label}): expected held step"));
            assert_eq!(
                bound.lane, expected,
                "axis {across} sign {sign} ({label}, past={past_m}): lane={:?}",
                bound.lane
            );
        }

        // 2. Full walk from beside the opening through the wall: `lane` switches once at the near face + 2*SKIN.
        let mut state = start;
        let mut walk_door = DoorStep::NONE;
        let (mut before_ticks, mut in_lane_ticks) = (0_u32, 0_u32);
        let mut saw_in_lane = false;
        for tick in 1..=60 {
            let Some(bound) = to_a_door(&habitus, &sp, dt, &state, (wish, &goal), &mut walk_door, &Ground(solid))
            else {
                break;
            };
            let pos_m = voxels_of(&state)[across / 2] * VOXEL_METRES;
            let lead_past_m = sign_f * pos_m + habitus.radius - wall_face_m;
            let expected = (lead_past_m > 2.0 * SKIN).then_some(expected_lane);
            assert_eq!(
                bound.lane, expected,
                "axis {across} sign {sign} tick {tick}: lead_past_m={lead_past_m}, lane={:?}",
                bound.lane
            );
            if bound.lane.is_some() {
                in_lane_ticks += 1;
                saw_in_lane = true;
            } else {
                assert!(!saw_in_lane, "axis {across} sign {sign} tick {tick}: lane flipped back to None");
                before_ticks += 1;
            }
            state = step(&habitus, dt, &state, bound.input, &Ground(solid));
        }
        assert!(
            before_ticks > 0 && in_lane_ticks > 0,
            "axis {across} sign {sign}: expected ticks both before ({before_ticks}) and in ({in_lane_ticks}) the lane"
        );
    }
}

#[test]
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)] // angles in steps and bounded quantised inputs
fn joined_in_lane_keeps_at_least_044_walk_along_the_lane_and_keeps_unpushed_input_bit_for_bit() {
    // 0.5 / sqrt(1.25) = 0.447 less the rounding of the quantised input to whole parts.
    const LEAST_LANE_WALK: f32 = 0.44;
    let full = f32::from(FULL_INPUT);
    let lanes = [[1.0_f32, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];

    for step_yaw in 0..128_u16 {
        let yaw = step_yaw.wrapping_mul(512);
        let (sin, cos) = heading_sin_cos(yaw);
        let plain_wish = MoveInput { yaw, forward: FULL_INPUT, ..MoveInput::default() };

        for lane in lanes {
            let lane_move = MoveInput {
                yaw,
                forward: ((lane[0] * sin + lane[1] * cos) * full).round() as i8,
                strafe: ((lane[0] * cos - lane[1] * sin) * full).round() as i8,
                ..MoveInput::default()
            };
            // Exercise the plain forward wish where the facing is within 60 deg of the lane, and the lane-directed
            // move where it is past 60 deg (as `door::step_move` chooses).
            let facing_along = sin * lane[0] + cos * lane[1];
            let inputs: &[MoveInput] = if facing_along >= 0.5 { &[plain_wish, lane_move] } else { &[lane_move] };

            for &input in inputs {
                assert_eq!(
                    joined_in_lane(input, [0.0, 0.0], 4.0, (lane, None)),
                    input,
                    "no push keeps input bit for bit"
                );
                assert_eq!(
                    joined_in_lane(input, [1.0, 0.0], 0.0, (lane, None)),
                    input,
                    "zero weight keeps input bit for bit"
                );

                for push_step in 0..24_i32 {
                    let rad = (push_step as f32 * 15.0).to_radians();
                    let push = [rad.cos(), rad.sin()];
                    for weight in [0.25_f32, 0.5, 1.0, 4.0, 8.0, 32.0, 64.0] {
                        let out = joined_in_lane(input, push, weight, (lane, None));
                        let dir = wish_direction(out);
                        let along = dir[0] * lane[0] + dir[1] * lane[1];
                        assert!(
                            along >= LEAST_LANE_WALK,
                            "yaw={yaw}, lane={lane:?}, input={input:?}, push={push:?}, w={weight}: along={along} < {LEAST_LANE_WALK} (out={out:?})"
                        );
                    }
                }
            }
        }
    }
}

#[test]
#[allow(clippy::cast_precision_loss)] // angles in whole degrees and a sign
fn a_hunter_in_the_lane_facing_57_to_83_degrees_off_it_keeps_at_least_044_walk_along_the_lane() {
    const LEAST_LANE_WALK: f32 = 0.44;
    let (habitus, dt, sp) = (body(), step_seconds(30), spacing());
    let wall_face_m = WALL as f32 * VOXEL_METRES;
    let solid = |[x, y, z]: [i32; 3]| y <= 0 || x == WALL && !(4..6).contains(&z);

    let start_at = |past_near_face_m: f32, z_vox: f32| {
        let x = wall_face_m - habitus.radius + past_near_face_m;
        let position =
            MorkPosition::at_metres([f64::from(x), f64::from(VOXEL_METRES), f64::from(z_vox * VOXEL_METRES)])
                .expect("in the world");
        ActorState { position, grounded: true, ..ActorState::default() }
    };

    // Establish a held opening on the wall, then place the hunter inside the lane (past near_face + 2 * SKIN).
    let mut base_door = DoorStep::NONE;
    let at_mouth = start_at(-SKIN, 3.0);
    let straight = MoveInput { yaw: 16384, forward: FULL_INPUT, ..MoveInput::default() };
    let straight_goal = at_mouth.position.moved([5.0, 0.0, 0.0]).expect("goal");
    assert!(
        to_a_door(&habitus, &sp, dt, &at_mouth, (straight, &straight_goal), &mut base_door, &Ground(solid)).is_some()
    );
    let in_lane_state = start_at(0.10, 5.0);

    let (mut saw_plain_wish, mut saw_lane_move) = (false, false);
    for side in [-1.0_f32, 1.0] {
        for degrees in 57..=83_i32 {
            let rad = (degrees as f32).to_radians();
            let (dir_x, dir_z) = (rad.cos(), side * rad.sin());
            let yaw = yaw_from_radians(dir_x.atan2(dir_z));
            let wish = MoveInput { yaw, forward: FULL_INPUT, ..MoveInput::default() };
            let goal = in_lane_state.position.moved([5.0 * dir_x, 0.0, 5.0 * dir_z]).expect("goal");

            let mut door = base_door;
            let bound = to_a_door(&habitus, &sp, dt, &in_lane_state, (wish, &goal), &mut door, &Ground(solid))
                .unwrap_or_else(|| panic!("side {side:+.0}, {degrees} deg: expected held move in lane"));
            assert_eq!(bound.lane, Some([1.0, 0.0]), "side {side:+.0}, {degrees} deg: expected +x lane");
            if bound.input == wish {
                saw_plain_wish = true;
            } else {
                saw_lane_move = true;
            }

            // No push returns the bound move bit for bit and is not spared.
            let four = spacing_with(4.0);
            assert_eq!(moved(wish, [0.0, 0.0], Push::default(), &four, Some(bound)), (bound.input, false));

            for step_deg in 0..24_i32 {
                let p_rad = (step_deg as f32 * 15.0).to_radians();
                for mag in [0.25_f32, 0.5, 1.0] {
                    let push = bare([mag * p_rad.cos(), mag * p_rad.sin()]);
                    for weight in [1.0_f32, 4.0, 8.0] {
                        let (out, spared) = moved(wish, [0.0, 0.0], push, &spacing_with(weight), Some(bound));
                        assert!(!spared, "side {side:+.0}, {degrees} deg: push spared in lane");
                        let out_dir = wish_direction(out);
                        assert!(
                            out_dir[0] >= LEAST_LANE_WALK,
                            "side {side:+.0}, {degrees} deg, push {push:?} w={weight}: lane component {} < {LEAST_LANE_WALK} (out {out:?})",
                            out_dir[0]
                        );
                    }
                }
            }
        }
    }
    assert!(
        saw_plain_wish && saw_lane_move,
        "expected both step_move branches (plain={saw_plain_wish}, lane={saw_lane_move})"
    );
}

#[test]
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)] // push angles and bounded quantised floor
fn joined_in_lane_matches_joined_above_half_pace_and_holds_the_floor_when_facing_straight_down_the_lane() {
    let floor = (super::LEAST_LANE_PACE * f32::from(FULL_INPUT)).round() as i8;
    let four = spacing_with(4.0);
    let zero = spacing_with(0.0);
    for (lane, yaw) in [([1.0_f32, 0.0], 16384_u16), ([-1.0, 0.0], 49152), ([0.0, 1.0], 0), ([0.0, -1.0], 32768)] {
        let input = MoveInput { yaw, forward: FULL_INPUT, ..MoveInput::default() };
        assert_eq!(
            joined_in_lane(input, [0.0, 0.0], 4.0, (lane, None)),
            joined(input, [0.0, 0.0], Push::default(), &four)
        );
        assert_eq!(
            joined_in_lane(input, [1.0, 0.0], 0.0, (lane, None)),
            joined(input, [0.0, 0.0], bare([1.0, 0.0]), &zero)
        );

        for push_step in 0..24_i32 {
            let rad = (push_step as f32 * 15.0).to_radians();
            let push = [rad.cos(), rad.sin()];
            for weight in [0.25_f32, 0.5, 1.0, 4.0, 8.0, 32.0, 64.0] {
                let in_lane = joined_in_lane(input, push, weight, (lane, None));
                let plain = joined(input, [0.0, 0.0], bare(push), &spacing_with(weight));
                assert_eq!(in_lane.yaw, plain.yaw);
                let along = 1.0 + weight * (push[0] * lane[0] + push[1] * lane[1]);
                if along >= super::LEAST_LANE_PACE {
                    // Above half pace, `joined` scales `(ahead, aside)` to the unit disc while `joined_in_lane` keeps
                    // square components, so both ask `movement::step` for the same `wish_direction`.
                    let lane_dir = wish_direction(in_lane);
                    let plain_dir = wish_direction(plain);
                    assert!(
                        (lane_dir[0] - plain_dir[0]).abs() <= 0.02 && (lane_dir[1] - plain_dir[1]).abs() <= 0.02,
                        "lane={lane:?}, yaw={yaw}, push={push:?}, w={weight}: lane_dir={lane_dir:?} vs plain_dir={plain_dir:?} (in_lane={in_lane:?}, plain={plain:?})"
                    );
                } else {
                    assert_eq!(
                        in_lane.forward, floor,
                        "lane={lane:?}, yaw={yaw}, push={push:?}, w={weight}: expected floor {floor}, got {in_lane:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn bound_in_lane_move_uses_clamped_plain_push_and_ignores_stiffness_and_carried_velocity() {
    let sp = hunter_spacing();
    let here = at(0.0, 0.0);
    let lane = [1.0_f32, 0.0];
    let wish = MoveInput { yaw: 16384, forward: FULL_INPUT, ..MoveInput::default() };
    let bound = Bound { input: wish, lane: Some(lane), across: None };

    // Unsaturated, balanced, and densely saturated neighbour layouts: in a lane, `moved` uses the plain clamped sum
    // (`Push.raw`, clamped to `MOST_PUSH = 1.0`) with no stiffness damping and no carried-velocity blend.
    let layouts: [&[MorkPosition]; 3] = [
        &[at(0.35, 0.15)],
        &[at(0.30, 0.0), at(-0.30, 0.0)],
        &[at(0.15, 0.05), at(0.18, -0.04), at(0.20, 0.08), at(0.12, 0.02)],
    ];
    for (idx, fellows) in layouts.into_iter().enumerate() {
        let mut crowd = Crowd::new(16, sp.distance_m);
        crowd.clear();
        crowd.join(0, here);
        for (i, &there) in fellows.iter().enumerate() {
            crowd.join(u16::try_from(i + 1).expect("few"), there);
        }
        let push = crowd.push(0, &here, &sp);

        // Main's reference push: sum of `(away * share)` clamped to `MOST_PUSH`.
        let mut main_push = [0.0_f32; 2];
        for (i, &there) in fellows.iter().enumerate() {
            let [dx, dy, dz] = here.to(&there);
            let apart = (dx * dx + dy * dy + dz * dz).sqrt();
            if apart < sp.distance_m {
                let share = 1.0 - apart / sp.distance_m;
                let across = dx.hypot(dz);
                let dir = if across > 1e-4 {
                    [-dx / across, -dz / across]
                } else {
                    let turn = 0.618_034 * f32::from(u16::try_from(i + 1).expect("few"));
                    [turn.cos(), turn.sin()]
                };
                main_push[0] += dir[0] * share;
                main_push[1] += dir[1] * share;
            }
        }
        let length = main_push[0].hypot(main_push[1]);
        if length > super::MOST_PUSH {
            main_push = [main_push[0] / length * super::MOST_PUSH, main_push[1] / length * super::MOST_PUSH];
        }
        let expected = joined_in_lane(wish, main_push, sp.weight, (lane, None));

        // Must match main bit for bit regardless of prior carried velocity.
        for velocity in [[0.0, 0.0], [3.0, 0.0], [-3.0, 2.5]] {
            let (out, spared) = moved(wish, velocity, push, &sp, Some(bound));
            assert!(!spared, "layout {idx}: in-lane push is not spared");
            assert_eq!(out, expected, "layout {idx}, velocity {velocity:?}: {out:?} vs main {expected:?}");
        }
    }
}

#[test]
fn bound_ticks_remember_what_they_moved_by_and_hand_off_smoothly_at_lane_end() {
    let actors = test_shared().actors();
    let hunt = actors.hunt_table();
    let habitus = actors.habitus_table();
    let kind = actors.kind_number("mork.test:spaced_steerer").expect("spaced steerer");
    let walk_speed = habitus.of(kind).expect("habitus").walk_speed;
    let mut table = SpacingTable::of(&hunt, &habitus, step_seconds(30), 8).expect("spaced table");

    let here = at(0.0, 0.0);
    let state = ActorState { position: here, grounded: true, ..ActorState::default() };
    let wish = MoveInput { yaw: 16384, forward: FULL_INPUT, ..MoveInput::default() };
    let lane = [1.0_f32, 0.0];

    // 1. Bound before the lane (`lane: None`): `remember` records the bound move (what it moved by).
    let slide = MoveInput { yaw: 16384, forward: 0, strafe: FULL_INPUT, ..MoveInput::default() };
    table.gather();
    table.join(kind, 0, &here);
    let out = table.separated(kind, 0, &state, wish, |_, _| Some(Bound { input: slide, lane: None, across: None }));
    assert_eq!(out, slide);
    table.gather();
    let carried = table.carried(0, walk_speed, [0.0, 0.0]);
    let slide_dir = wish_direction(slide);
    assert!(
        (carried[0] - slide_dir[0] * walk_speed).abs() < 1e-4 && (carried[1] - slide_dir[1] * walk_speed).abs() < 1e-4,
        "carried after bound-before-lane tick: {carried:?}, expected {:?}",
        [slide_dir[0] * walk_speed, slide_dir[1] * walk_speed]
    );

    // 2. Bound in the lane (`lane: Some`) with diagonal output: `remember` records unit-normalised `wish_direction`
    //    even when `joined_in_lane` produces full components on both axes (`forward=127, strafe=127`), and `forget`
    //    clears it.
    table.join(kind, 0, &here);
    table.join(kind, 1, &at(0.0, 0.25)); // pushes north (-z -> strafe +127 when facing east)
    let in_lane_diag =
        table.separated(kind, 0, &state, wish, |_, _| Some(Bound { input: wish, lane: Some(lane), across: None }));
    assert_eq!((in_lane_diag.forward, in_lane_diag.strafe), (FULL_INPUT, FULL_INPUT));
    table.gather();
    let carried_diag = table.carried(0, walk_speed, [0.0, 0.0]);
    assert!(
        (carried_diag[0].hypot(carried_diag[1]) - walk_speed).abs() < 1e-4,
        "carried diagonal move is normalised to walk_speed: {carried_diag:?}"
    );
    table.forget(0);
    assert_eq!(table.carried(0, walk_speed, [0.25, -0.5]), [0.25, -0.5], "forget drops carried move");

    // 3. Lane-end handoff under moderate opposing push: `joined_in_lane` held `0.5` walk along `+x`; on the first
    //    unbounded tick with the same neighbour ahead (`0.55 m`, target `-0.067` walk), carrying `0.5` damps the step
    //    down smoothly instead of snapping immediately to zero.
    let ahead_fellow = at(0.55, 0.0);
    table.gather();
    table.join(kind, 0, &here);
    table.join(kind, 1, &ahead_fellow);
    let last_in_lane =
        table.separated(kind, 0, &state, wish, |_, _| Some(Bound { input: wish, lane: Some(lane), across: None }));
    assert_eq!(last_in_lane.forward, 64, "held at LEAST_LANE_PACE in lane: {last_in_lane:?}");
    table.gather();
    table.join(kind, 0, &here);
    table.join(kind, 1, &ahead_fellow);
    let first_after_lane = table.separated(kind, 0, &state, wish, |_, _| None);
    assert!(
        first_after_lane.forward > 0 && first_after_lane.forward < last_in_lane.forward,
        "lane exit damps smoothly from LEAST_LANE_PACE instead of snapping to zero: {first_after_lane:?}"
    );

    // 4. Lane-end handoff with jamb-zeroed cross velocity: with no fellow pushing across on exit (`J_zz = 0`), a
    //    remembered cross move leaves no stale lateral drag on exit.
    table.gather();
    table.join(kind, 0, &here);
    table.join(kind, 1, &at(0.0, 0.25));
    let _ = table.separated(kind, 0, &state, wish, |_, _| Some(Bound { input: wish, lane: Some(lane), across: None }));
    table.gather();
    table.join(kind, 0, &here);
    let clean_exit = table.separated(kind, 0, &state, wish, |_, _| None);
    assert_eq!(clean_exit, wish, "no stale lateral drag once cross-pushing fellow is gone: {clean_exit:?}");
}

pub(super) struct FacetGrid(
    std::collections::BTreeMap<mork_core::world::ChunkPos, mork_core::movement::facets::ChunkGround>,
);

impl FacetGrid {
    pub(super) fn from_depth(depth_fn: impl Fn(i32, i32, i32) -> i16) -> Self {
        use mork_core::movement::facets::{CELL_VOXELS, ChunkGround, NODES, NODES_A_SIDE};
        use mork_core::world::ChunkPos;

        let mut map = std::collections::BTreeMap::new();
        for cy in -1..=1 {
            for cz in -1..=1 {
                for cx in -1..=1 {
                    let pos = ChunkPos::new(cx, cy, cz);
                    let low = pos.voxel(0);
                    let mut nodes = [0i16; NODES];
                    for iy in 0..NODES_A_SIDE {
                        for iz in 0..NODES_A_SIDE {
                            for ix in 0..NODES_A_SIDE {
                                let wx = low.x + i32::try_from(ix * CELL_VOXELS).expect("small");
                                let wy = low.y + i32::try_from(iy * CELL_VOXELS).expect("small");
                                let wz = low.z + i32::try_from(iz * CELL_VOXELS).expect("small");
                                nodes[ix + NODES_A_SIDE * (iz + NODES_A_SIDE * iy)] = depth_fn(wx, wy, wz);
                            }
                        }
                    }
                    map.insert(pos, ChunkGround::new(nodes));
                }
            }
        }
        Self(map)
    }

    fn set_mark(&mut self, vx: i32, vy: i32, vz: i32, mark: Option<mork_core::movement::facets::Mark>) {
        use mork_core::world::VoxelPos;
        use mork_core::world::coords::local_xyz;

        let pos = VoxelPos::new(vx, vy, vz);
        let (lx, ly, lz) = local_xyz(pos.index());
        self.0.get_mut(&pos.chunk()).expect("chunk in test grid").set_mark([lx, ly, lz], mark);
    }
}

impl mork_core::movement::facets::Ground for FacetGrid {
    fn chunk(&self, at: mork_core::world::ChunkPos) -> Option<&mork_core::movement::facets::ChunkGround> {
        self.0.get(&at)
    }
}

#[test]
fn faceted_door_refuses_two_columns_that_do_not_fit_together_under_one_lintel() {
    use mork_core::movement::facets::{Cells, Limit, Mark};

    let (habitus, dt, sp) = (body(), step_seconds(30), spacing());
    let wish = MoveInput { yaw: 16384, forward: FULL_INPUT, ..MoveInput::default() };
    let mut cells = Cells::new(Limit::FIFTY_DEGREES);

    // Part A: side-by-side columns in one doorway (vz = 9 and vz = 10 at wx = 8..=9):
    // - vz = 9 has floor at wy = 6 (y = 3.5 m) and lintel at wy = 11 (y = 5.5 m): 2.0 m clear alone.
    // - vz = 10 has floor at wy = 7 (y = 4.0 m) and lintel at wy = 12 (y = 6.0 m): 2.0 m clear alone.
    // Together, a 1.8 m body has only [4.0, 5.5] = 1.5 m clear and cannot fit both columns under the lintel.
    let mut grid = FacetGrid::from_depth(|_, _, _| -1024);
    for vx in 4..=12 {
        for vz in 4..=14 {
            grid.set_mark(vx, 7, vz, Some(Mark::Whole));
        }
    }
    // Solid wall at wx = 8 across vz = 4..=14, wy = 8..=13, leaving doorway at vz = 9..=10.
    for vz in (4..=14).filter(|vz| !(9..=10).contains(vz)) {
        for vy in 8..=13 {
            grid.set_mark(8, vy, vz, Some(Mark::Whole));
        }
    }
    for vx in 8..=9 {
        // vz = 9: lower floor at y = 3.5 m, low lintel at y = 5.5 m.
        grid.set_mark(vx, 6, 9, Some(Mark::Whole));
        grid.set_mark(vx, 7, 9, Some(Mark::Nothing));
        grid.set_mark(vx, 11, 9, Some(Mark::Whole));
        // vz = 10: flat floor at y = 4.0 m, higher lintel at y = 6.0 m.
        grid.set_mark(vx, 12, 10, Some(Mark::Whole));
    }
    let state = ActorState {
        position: MorkPosition { chunk: [0, 0, 0], offset: [4.0 - flush(&habitus), 4.0, 4.0] },
        grounded: true,
        ..ActorState::default()
    };
    let goal = MorkPosition { chunk: [0, 0, 0], offset: [7.0, 4.0, 4.0] };
    assert_eq!(
        to_a_door_faceted(
            &habitus,
            &sp,
            dt,
            &state,
            (wish, &goal),
            &mut DoorStep::default(),
            (&mut cells, &grid, [0.0, 0.0])
        ),
        None,
        "two side-by-side columns with disjoint vertical openings under a lintel must be refused"
    );

    // Part B: front-and-back columns (wx = 8 and wx = 9) under one flat lintel at wx = 8, wy = 12 (y = 6.0 m)
    // on a 26.6-degree uphill slope:
    // - wx = 8 (x in [4.0, 4.5]) rises 3.90..4.15 m: 4.15 + 1.80 = 5.95 < 6.00 (fits alone).
    // - wx = 9 (x in [4.5, 5.0]) rises 4.15..4.40 m with open sky above (fits alone).
    // Together across wx = 8..=9, the 4.40 m floor pushes the 1.8 m body into the 6.00 m lintel (6.20 > 6.00).
    let uphill = |wx: i32, wy: i32, _wz: i32| -> i16 {
        let d = 3 * 256 + 205 + wx * 128 - wy * 256;
        i16::try_from(d.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).expect("clamped")
    };
    let mut slope_grid = FacetGrid::from_depth(uphill);
    for vz in (4..=14).filter(|vz| !(9..=10).contains(vz)) {
        for vy in 8..=13 {
            slope_grid.set_mark(8, vy, vz, Some(Mark::Whole));
        }
    }
    for vz in 9..=10 {
        slope_grid.set_mark(8, 12, vz, Some(Mark::Whole));
    }
    // At wx = 8 (x = 4.0 m), the slope sits at wy = (3 * 256 + 205 + 8 * 128) / 256 = 7.80 vox (3.90 m).
    // Placing the hunter pressed against the wall (x = 4.0 - radius, right edge at x = 4.0 m) at y = 3.90 m
    // leaves its body resting cleanly on the slope with zero overlap.
    let pushed_to_wall = ActorState {
        position: MorkPosition { chunk: [0, 0, 0], offset: [4.0 - habitus.radius - SKIN, 3.91, 4.0] },
        grounded: true,
        ..ActorState::default()
    };
    assert!(
        !mork_core::movement::facets::overlaps_solid(&mut cells, &habitus, &pushed_to_wall.position, &slope_grid),
        "fixture: hunter rests cleanly on slope before wall"
    );
    let slope_goal = MorkPosition { chunk: [0, 0, 0], offset: [7.0, 4.5, 4.0] };
    assert_eq!(
        to_a_door_faceted(
            &habitus,
            &sp,
            dt,
            &pushed_to_wall,
            (wish, &slope_goal),
            &mut DoorStep::default(),
            (&mut cells, &slope_grid, [0.0, 0.0]),
        ),
        None,
        "two depth columns under one lintel that do not fit a body together must be refused"
    );
}

#[test]
fn faceted_door_takes_flat_threshold_and_refuses_block_high_sill() {
    use mork_core::movement::facets::Limit;

    // A threshold the step climbs is one however gentle the slope the world walks up, down to the least.
    for limit in [Limit::FIFTY_DEGREES, Limit::new(1).expect("the gentlest")] {
        takes_flat_threshold_and_refuses_block_high_sill(limit);
    }
}

#[allow(clippy::too_many_lines)] // the grids it builds
fn takes_flat_threshold_and_refuses_block_high_sill(limit: mork_core::movement::facets::Limit) {
    use mork_core::movement::facets::{Cells, Mark};

    let (habitus, dt, sp) = (body(), step_seconds(30), spacing());
    let wish = MoveInput { yaw: 16384, forward: FULL_INPUT, ..MoveInput::default() };
    let mut cells = Cells::new(limit);

    let mut grid = FacetGrid::from_depth(|_, _, _| -1024);
    for vx in 4..=12 {
        for vz in 4..=14 {
            grid.set_mark(vx, 7, vz, Some(Mark::Whole));
        }
    }
    for vz in (4..=14).filter(|vz| !(9..=10).contains(vz)) {
        for vy in 8..=13 {
            grid.set_mark(8, vy, vz, Some(Mark::Whole));
        }
    }
    // Flat threshold at y = 4.0 m (wy = 7) with one lintel across vz = 9..=10 at wy = 12 (y = 6.0 m).
    for vz in 9..=10 {
        grid.set_mark(8, 12, vz, Some(Mark::Whole));
    }

    let goal = MorkPosition { chunk: [0, 0, 0], offset: [7.0, 4.0, 4.0] };
    // Level approach and slightly above (descending from a lintel overlap onto the flat floor)
    // must both take the doorway with a flat threshold.
    for (label, feet_y) in [("level", 4.0_f32), ("slightly above", 4.25)] {
        let state = ActorState {
            position: MorkPosition { chunk: [0, 0, 0], offset: [4.0 - flush(&habitus), feet_y, 4.0] },
            grounded: true,
            ..ActorState::default()
        };
        let bound = to_a_door_faceted(
            &habitus,
            &sp,
            dt,
            &state,
            (wish, &goal),
            &mut DoorStep::default(),
            (&mut cells, &grid, [0.0, 0.0]),
        );
        let bound = bound.unwrap_or_else(|| panic!("{limit:?}, {label}: flat-threshold doorway must be taken"));
        assert!(wish_direction(bound.input)[1] > 0.5, "{label}: expected sidestep toward +z doorway, got {bound:?}");
    }

    // Approach from slightly below (0.15 m <= step_cap) on a clear lower pre-wall floor must also take the flat threshold.
    let mut lower_approach = FacetGrid::from_depth(|_, _, _| -1024);
    for vx in 4..=12 {
        for vz in 4..=14 {
            lower_approach.set_mark(vx, if vx < 8 { 6 } else { 7 }, vz, Some(Mark::Whole));
        }
    }
    for vz in (4..=14).filter(|vz| !(9..=10).contains(vz)) {
        for vy in 8..=13 {
            lower_approach.set_mark(8, vy, vz, Some(Mark::Whole));
        }
    }
    for vz in 9..=10 {
        lower_approach.set_mark(8, 12, vz, Some(Mark::Whole));
    }
    let below_state = ActorState {
        position: MorkPosition { chunk: [0, 0, 0], offset: [4.0 - flush(&habitus), 3.85, 4.0] },
        grounded: true,
        ..ActorState::default()
    };
    let bound = to_a_door_faceted(
        &habitus,
        &sp,
        dt,
        &below_state,
        (wish, &goal),
        &mut DoorStep::default(),
        (&mut cells, &lower_approach, [0.0, 0.0]),
    )
    .unwrap_or_else(|| panic!("{limit:?}: slightly below, a flat-threshold doorway must be taken"));
    assert!(wish_direction(bound.input)[1] > 0.5, "slightly below: expected sidestep toward +z doorway, got {bound:?}");

    // Adding a one-block-high sill at wy = 8 (y = 4.5 m, lintel raised to wy = 13 = 6.5 m) must be refused, as on main.
    for vx in 8..=9 {
        for vz in 9..=10 {
            grid.set_mark(vx, 8, vz, Some(Mark::Whole));
            grid.set_mark(vx, 12, vz, Some(Mark::Nothing));
            grid.set_mark(vx, 13, vz, Some(Mark::Whole));
        }
    }
    let at_floor = ActorState {
        position: MorkPosition { chunk: [0, 0, 0], offset: [4.0 - flush(&habitus), 4.0, 4.0] },
        grounded: true,
        ..ActorState::default()
    };
    assert_eq!(
        to_a_door_faceted(
            &habitus,
            &sp,
            dt,
            &at_floor,
            (wish, &goal),
            &mut DoorStep::default(),
            (&mut cells, &grid, [0.0, 0.0])
        ),
        None,
        "a sill a block high must stay refused on facets, as on main"
    );
}

#[test]
#[allow(clippy::too_many_lines)] // the grids it builds
fn faceted_door_ignores_plant_blocked_gap() {
    use mork_core::content::Toughness;
    use mork_core::movement::facets::{Cells, ChunkGround, Ground, Limit, Mark};
    use mork_core::world::map::Q;
    use mork_core::world::plants::{ColumnPlants, Plant, PlantKind, PlantRules, PlantShape};
    use mork_core::world::{ChunkPos, ColumnPos};

    struct PlantedGrid {
        grid: FacetGrid,
        rules: PlantRules,
        plants: ColumnPlants,
    }

    impl Ground for PlantedGrid {
        fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
            self.grid.chunk(at)
        }

        fn plant_rules(&self) -> Option<&PlantRules> {
            Some(&self.rules)
        }

        fn plant_column(&self, at: ColumnPos) -> Option<ColumnPlants> {
            if at == ColumnPos::new(0, 0) { Some(self.plants) } else { Some(ColumnPlants::EMPTY) }
        }
    }

    let (habitus, dt, sp) = (body(), step_seconds(30), spacing());
    let wish = MoveInput { yaw: 16384, forward: FULL_INPUT, ..MoveInput::default() };
    let mut cells = Cells::new(Limit::FIFTY_DEGREES);

    // Flat floor at y = 4.0 m (wy = 7) with a solid wall at vx = 8 and a 2-voxel doorway at vz = 9..=10.
    let mut grid = FacetGrid::from_depth(|_, _, _| -1024);
    for vx in 4..=12 {
        for vz in 4..=15 {
            grid.set_mark(vx, 7, vz, Some(Mark::Whole));
        }
    }
    for vz in (4..=15).filter(|vz| !(9..=10).contains(vz)) {
        for vy in 8..=13 {
            grid.set_mark(8, vy, vz, Some(Mark::Whole));
        }
    }

    let rules = PlantRules {
        kinds: vec![PlantKind {
            shape: PlantShape::PineLow,
            radius_mm: 500,
            height_mm: 6_000,
            tree: true,
            toughness: Toughness { threshold: 6, durability: 80 },
        }],
        countries: Vec::new(),
    };
    let mut trunk_col = ColumnPlants::EMPTY;
    // Trunk centred right in the doorway gap (vx = 8 -> x = 4.25 m, vz = 9..=10 -> z = 5.0 m).
    trunk_col.plants[0] =
        Some(Plant { at: [17 * Q / 2, 10 * Q], height: 8 * Q, steep: 0, kind: 0, large: false, look: 0 });

    let state = ActorState {
        position: MorkPosition { chunk: [0, 0, 0], offset: [4.0 - flush(&habitus), 4.0, 4.0] },
        grounded: true,
        ..ActorState::default()
    };
    let goal = MorkPosition { chunk: [0, 0, 0], offset: [7.0, 4.0, 4.0] };

    // Control: open doorway without a trunk is taken.
    let open = PlantedGrid { grid: FacetGrid(grid.0.clone()), rules: rules.clone(), plants: ColumnPlants::EMPTY };
    let taken = to_a_door_faceted(
        &habitus,
        &sp,
        dt,
        &state,
        (wish, &goal),
        &mut DoorStep::default(),
        (&mut cells, &open, [0.0, 0.0]),
    )
    .expect("open doorway without trunk must be taken");
    assert!(wish_direction(taken.input)[1] > 0.5, "open doorway sidesteps toward +z: {taken:?}");

    // With a standing trunk in the doorway, DoorProbe must refuse the plant-blocked gap.
    let blocked = PlantedGrid { grid, rules: rules.clone(), plants: trunk_col };
    assert_eq!(
        to_a_door_faceted(
            &habitus,
            &sp,
            dt,
            &state,
            (wish, &goal),
            &mut DoorStep::default(),
            (&mut cells, &blocked, [0.0, 0.0])
        ),
        None,
        "DoorProbe must ignore a doorway gap blocked by a standing trunk"
    );

    // Add a second clear doorway on the opposite side (vz = 5..=6): DoorProbe skips the trunk-blocked
    // gap at vz = 9..=10 and steps toward the clear doorway at -z instead.
    let mut two_doors = blocked.grid;
    for vz in 5..=6 {
        for vy in 8..=13 {
            two_doors.set_mark(8, vy, vz, Some(Mark::Nothing));
        }
    }
    let mixed = PlantedGrid { grid: two_doors, rules, plants: trunk_col };
    let detoured = to_a_door_faceted(
        &habitus,
        &sp,
        dt,
        &state,
        (wish, &goal),
        &mut DoorStep::default(),
        (&mut cells, &mixed, [0.0, 0.0]),
    )
    .expect("clear second doorway must be chosen when nearer gap is blocked by a trunk");
    assert!(
        wish_direction(detoured.input)[1] < -0.5,
        "must sidestep toward -z clear doorway, not the +z trunk-blocked gap: {detoured:?}"
    );
}

/// A wall across one level axis with a hunter before it, told in voxels of its own: `d` is the depth, the wall's near
/// face at 0 and the hunter before it at negative `d`, and `c` runs along the wall from the hunter's middle. Turned to
/// either axis and either sign, it lies over chunk borders, at voxel 16 both ways.
#[derive(Clone, Copy, Debug)]
struct Turned {
    axis: usize,
    step: i32,
    mirror: i32,
}

/// Where a [`Turned`] layout's `d` and `c` are 0, in world voxels: a chunk's edge.
const TURNED_AT: i32 = 16;

#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::many_single_char_names)] // a few voxels
impl Turned {
    fn each() -> impl Iterator<Item = Self> {
        [0, 2].into_iter().flat_map(|axis| {
            [1, -1].into_iter().flat_map(move |step| [1, -1].map(|mirror| Self { axis, step, mirror }))
        })
    }

    /// The world voxel of the layout's `(d, y, c)`.
    fn voxel(self, d: i32, y: i32, c: i32) -> [i32; 3] {
        let turn = |local: i32, sign: i32| if sign > 0 { TURNED_AT + local } else { TURNED_AT - 1 - local };
        let mut at = [0, y, 0];
        (at[self.axis], at[2 - self.axis]) = (turn(d, self.step), turn(c, self.mirror));
        at
    }

    /// The place `d` and `c` metres into the layout, `y` metres up.
    fn position(self, d: f32, y: f32, c: f32) -> MorkPosition {
        let edge = TURNED_AT as f32 * VOXEL_METRES;
        let mut at = [0.0, f64::from(y), 0.0];
        at[self.axis] = f64::from(edge + self.step as f32 * d);
        at[2 - self.axis] = f64::from(edge + self.mirror as f32 * c);
        MorkPosition::at_metres(at).expect("in the world")
    }

    /// The layout's `[d, c]` of `position`, in metres.
    fn metres(self, position: &MorkPosition) -> [f32; 2] {
        let by = self.position(0.0, 0.0, 0.0).to(position);
        [self.step as f32 * by[self.axis], self.mirror as f32 * by[2 - self.axis]]
    }

    /// The wish straight ahead into the wall.
    fn ahead(self) -> MoveInput {
        let mut way = [0.0; 2];
        way[self.axis / 2] = self.step as f32;
        MoveInput { yaw: yaw_from_radians(way[0].atan2(way[1])), forward: FULL_INPUT, ..MoveInput::default() }
    }

    fn mark(self, grid: &mut FacetGrid, [d, y, c]: [i32; 3], mark: mork_core::movement::facets::Mark) {
        let [x, y, z] = self.voxel(d, y, c);
        grid.set_mark(x, y, z, Some(mark));
    }

    /// Natural ground whose surface, in voxels, is `surface` of the depth.
    fn ground(self, surface: impl Fn(f32) -> f32) -> FacetGrid {
        self.ground_of(|d, _| surface(d))
    }

    /// As [`Turned::ground`], with `surface` of the depth and the place along the wall.
    fn ground_of(self, surface: impl Fn(f32, f32) -> f32) -> FacetGrid {
        FacetGrid::from_depth(|x, y, z| {
            let [a, b] = if self.axis == 0 { [x, z] } else { [z, x] };
            let d = if self.step > 0 { a - TURNED_AT } else { TURNED_AT - a };
            let c = if self.mirror > 0 { b - TURNED_AT } else { TURNED_AT - b };
            #[allow(clippy::cast_possible_truncation)]
            let depth = ((surface(d as f32, c as f32) - y as f32) * 256.0).round() as i32;
            i16::try_from(depth.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).expect("clamped")
        })
    }

    /// A wall a voxel thick at depth 0 from `y` 8 up, open in the columns `door`.
    fn wall(self, grid: &mut FacetGrid, door: &std::ops::RangeInclusive<i32>) {
        for c in (-6..=8).filter(|c| !door.contains(c)) {
            for y in 8..=15 {
                self.mark(grid, [0, y, c], mork_core::movement::facets::Mark::Whole);
            }
        }
    }
}

/// The door of these layouts, to one side of the hunter.
const SIDE_DOOR: std::ops::RangeInclusive<i32> = 1..=2;

#[test]
fn faceted_door_refuses_a_way_past_a_lintel_behind_and_a_floor_before_that_leave_no_room_together() {
    use mork_core::movement::facets::{Cells, Limit, Mark};

    let (habitus, dt, sp) = (body(), step_seconds(30), spacing());
    let mut cells = Cells::new(Limit::FIFTY_DEGREES);
    for turned in Turned::each() {
        for slope in [false, true] {
            // A lintel at y = 6.0 m in the layer behind (d = -2), over the first column the hunter has not reached.
            // Before it (d = -1), a floor at y = 4.5 m: a flat sill in the one layout, and in the other ground that
            // rises 26.6 degrees to the wall. Each layer leaves 1.8 m on its own; both together do not.
            let mut grid = if slope { turned.ground(|d| 8.8 + 0.5 * d) } else { turned.ground(|_| -100.0) };
            if !slope {
                for d in -6..=6 {
                    for c in -6..=8 {
                        turned.mark(&mut grid, [d, 7, c], Mark::Whole);
                    }
                }
            }
            turned.wall(&mut grid, &SIDE_DOOR);
            let feet = if slope { 4.41 } else { 4.01 };
            let state = ActorState {
                position: turned.position(-habitus.radius - SKIN, feet, 0.0),
                grounded: true,
                ..ActorState::default()
            };
            let goal = turned.position(3.0, feet, 0.0);
            let mut door = |grid: &FacetGrid| {
                let mut memory = DoorStep::default();
                to_a_door_faceted(
                    &habitus,
                    &sp,
                    dt,
                    &state,
                    (turned.ahead(), &goal),
                    &mut memory,
                    (&mut cells, grid, [0.0, 0.0]),
                )
            };
            let case = format!("{turned:?}, slope {slope}");
            assert!(door(&grid).is_some(), "{case}: the door is taken with its way clear");

            turned.mark(&mut grid, [-2, 12, 1], Mark::Whole);
            if !slope {
                assert!(door(&grid).is_some(), "{case}: the lintel alone leaves room");
                turned.mark(&mut grid, [-1, 8, 1], Mark::Whole);
            }
            assert_eq!(door(&grid), None, "{case}: no room past the lintel and the floor together");
        }
    }
}

#[test]
fn faceted_door_keeps_its_hold_over_a_built_floor_a_step_above_the_ground() {
    use mork_core::movement::facets::{self, Cells, Limit, Mark};

    let (habitus, dt, sp) = (body(), step_seconds(30), spacing());
    let reach = facets::walks_on_facets("zombie", &habitus, 30, Limit::FIFTY_DEGREES).expect("walks on facets");
    let mut cells = Cells::new(Limit::FIFTY_DEGREES);
    for turned in Turned::each() {
        // A floor of whole blocks, its top at y = 4.0 m, from the wall's near face on. Before it natural ground, flat
        // at y = 3.8 m in the one layout and in the other rising 14 degrees to the wall. A lintel at y = 6.0 m leaves
        // the body less than a whole step over its head before it has climbed.
        for (grade, lintel) in [(0.0, false), (0.25, false), (0.0, true), (0.25, true)] {
            let mut grid = turned.ground(|d| 7.6 + grade * d.min(0.0));
            for d in 0..=8 {
                for c in -6..=8 {
                    turned.mark(&mut grid, [d, 7, c], Mark::Whole);
                }
            }
            turned.wall(&mut grid, &SIDE_DOOR);
            for c in SIDE_DOOR.filter(|_| lintel) {
                turned.mark(&mut grid, [0, 12, c], Mark::Whole);
            }
            let mut state = ActorState {
                position: turned.position(-habitus.radius - SKIN, 3.81, 0.0),
                grounded: true,
                ..ActorState::default()
            };
            let goal = turned.position(3.0, 4.0, 0.0);
            let mut memory = DoorStep::default();
            let case = format!("{turned:?}, grade {grade}, lintel {lintel}");
            let through = (0..120).any(|tick| {
                let [d, c] = turned.metres(&state.position);
                // Toward the goal, as a hunter wishes: back toward its own column once it is in.
                let wish = turned.ahead();
                let input = to_a_door_faceted(
                    &habitus,
                    &sp,
                    dt,
                    &state,
                    (wish, &goal),
                    &mut memory,
                    (&mut cells, &grid, [0.0, 0.0]),
                )
                .map(|by| by.input);
                let through = d - habitus.radius > VOXEL_METRES;
                assert!(through || memory.is_holding(), "{case}: let go at tick {tick}, {d} m in and {c} m along");
                state = facets::step(&mut cells, &reach, &state, input.unwrap_or(wish), &grid, &mut ());
                through
            });
            assert!(through, "{case}: never through, at {:?}", turned.metres(&state.position));
        }
    }
}

/// Ground flat at y = 3.6 m, a wall with its door in the columns 2 and 3, and a hunter before it whose middle is at the
/// border of the columns -1 and 0: it fills those two, and on its way the door's, two or three at once.
fn way_to_a_far_door(turned: Turned, blocks: &[[i32; 3]]) -> (MorkHabitus, FacetGrid, ActorState, MorkPosition) {
    let habitus = body();
    let mut grid = turned.ground(|_| 7.2);
    turned.wall(&mut grid, &(2..=3));
    for &at in blocks {
        turned.mark(&mut grid, at, mork_core::movement::facets::Mark::Whole);
    }
    let position = turned.position(-habitus.radius - SKIN, 3.61, 0.0);
    let state = ActorState { position, grounded: true, ..ActorState::default() };
    (habitus, grid, state, turned.position(3.0, 3.61, 0.0))
}

fn takes_the_far_door(turned: Turned, blocks: &[[i32; 3]]) -> bool {
    use mork_core::movement::facets::{Cells, Limit};

    let (habitus, grid, state, goal) = way_to_a_far_door(turned, blocks);
    let (mut cells, mut memory) = (Cells::new(Limit::FIFTY_DEGREES), DoorStep::default());
    let wish = (turned.ahead(), &goal);
    let dt = step_seconds(30);
    to_a_door_faceted(&habitus, &spacing(), dt, &state, wish, &mut memory, (&mut cells, &grid, [0.0, 0.0])).is_some()
}

/// A lintel whose underside is at 5.5 m, before the wall, over the column `c`.
const fn lintel(c: i32) -> [i32; 3] {
    [-1, 11, c]
}

/// A built floor whose top is at 4 m, before the wall, in the column `c`.
const fn raised(c: i32) -> [i32; 3] {
    [-1, 7, c]
}

#[test]
fn faceted_door_judges_the_way_along_the_wall_by_the_columns_the_body_fills_at_once() {
    for turned in Turned::each() {
        for blocks in [&[lintel(0)], &[raised(2)]] {
            assert!(takes_the_far_door(turned, blocks), "{turned:?}: {blocks:?} alone leaves room");
        }
        // Its leading edge is in the column 2 before its trailing edge is out of the column 0.
        assert!(!takes_the_far_door(turned, &[lintel(0), raised(2)]), "{turned:?}: no room over three columns");
        // It is out of the column -1 before it is in the column 2: it steps up once its rear is clear.
        assert!(takes_the_far_door(turned, &[lintel(-1), raised(2)]), "{turned:?}: room by turns");
    }
}

#[test]
fn faceted_door_judges_the_approach_and_the_opening_together_where_the_body_straddles_the_near_face() {
    use mork_core::movement::facets::{Cells, Limit, Mark};

    let (habitus, dt, sp) = (body(), step_seconds(30), spacing());
    let mut cells = Cells::new(Limit::FIFTY_DEGREES);
    for turned in Turned::each() {
        // Ground flat at 3.6 m. A threshold in the doorway, its top at 4 m, and a lintel at 5.5 m before it, in the
        // layer against the wall or the one before that: the body is still under either with its front on the threshold.
        let mut taken = |lintel: Option<i32>, threshold: bool| {
            let mut grid = turned.ground(|_| 7.2);
            turned.wall(&mut grid, &SIDE_DOOR);
            for c in SIDE_DOOR {
                if let Some(d) = lintel {
                    turned.mark(&mut grid, [d, 11, c], Mark::Whole);
                }
                if threshold {
                    turned.mark(&mut grid, [0, 7, c], Mark::Whole);
                }
            }
            let position = turned.position(-habitus.radius - SKIN, 3.61, 0.0);
            let state = ActorState { position, grounded: true, ..ActorState::default() };
            let (goal, mut memory) = (turned.position(3.0, 3.61, 0.0), DoorStep::default());
            let wish = (turned.ahead(), &goal);
            to_a_door_faceted(&habitus, &sp, dt, &state, wish, &mut memory, (&mut cells, &grid, [0.0, 0.0])).is_some()
        };
        assert!(taken(None, true), "{turned:?}: the threshold alone");
        for d in [-1, -2] {
            assert!(taken(Some(d), false), "{turned:?}: the lintel at {d} alone");
            assert!(!taken(Some(d), true), "{turned:?}: the lintel at {d} over the step up");
        }
        assert!(taken(Some(-3), true), "{turned:?}: the body is past the lintel before it has to step up");
    }
}

/// Ground that slopes by a half under a lintel at 5.5 m, on the way to a door where the body fits and the whole voxels
/// it comes into do not.
#[derive(Clone, Copy, Debug)]
struct Pinch {
    /// The door's columns.
    door: [i32; 2],
    /// The voxels of surface gained with each voxel of depth, and along the wall.
    grade: [f32; 2],
    /// The surface in voxels at depth 0 in the column `level_at` along the wall, before it is raised.
    base: f32,
    level_at: f32,
    /// The lintel's `[d, c]`.
    lintel: [i32; 2],
}

/// Uphill to the wall with the lintel over the rear, downhill with it over the front inside the wall, along the wall
/// uphill with it over the rear and downhill with it over the front, and downhill with it beside the way along the
/// wall, where only the ground behind the body is higher than it has room for.
const PINCHES: [Pinch; 5] = [
    Pinch { door: [1, 2], grade: [0.5, 0.0], base: 7.0, level_at: 0.0, lintel: [-2, 1] },
    Pinch { door: [1, 2], grade: [-0.5, 0.0], base: 7.0, level_at: 0.0, lintel: [1, 1] },
    Pinch { door: [3, 4], grade: [0.0, 0.5], base: 7.0, level_at: 2.0, lintel: [-1, 0] },
    Pinch { door: [3, 4], grade: [0.0, -0.5], base: 7.0, level_at: 2.0, lintel: [-1, 3] },
    Pinch { door: [3, 4], grade: [-0.5, 0.0], base: 6.6, level_at: 0.0, lintel: [-1, 2] },
];

#[allow(clippy::cast_precision_loss)] // a few voxels
impl Pinch {
    /// The layout with its ground raised by `up` metres, and a hunter on it against the wall beside the door.
    fn lay(self, turned: Turned, up: f32) -> (FacetGrid, ActorState) {
        use mork_core::movement::facets::{self, Cells, Limit, Mark};

        let habitus = body();
        let mut grid = turned
            .ground_of(|d, c| self.base + up / VOXEL_METRES + self.grade[0] * d + self.grade[1] * (c - self.level_at));
        let [first, last] = self.door;
        turned.wall(&mut grid, &(first..=last));
        let [d, c] = self.lintel;
        for c in if d == 1 || d == -2 { c..=c + 1 } else { c..=c } {
            turned.mark(&mut grid, [d, 11, c], Mark::Whole);
        }
        // Set down from a little over the ground.
        let reach = facets::walks_on_facets("zombie", &habitus, 30, Limit::FIFTY_DEGREES).expect("walks on facets");
        let mut cells = Cells::new(Limit::FIFTY_DEGREES);
        let mut state =
            ActorState { position: turned.position(-habitus.radius - SKIN, 4.1 + up, 0.7), ..ActorState::default() };
        let still = MoveInput { forward: 0, ..turned.ahead() };
        for _ in 0..30 {
            state = facets::step(&mut cells, &reach, &state, still, &grid, &mut ());
        }
        assert!(state.grounded, "{self:?} {turned:?}: set down");
        (grid, state)
    }

    fn door_is_taken(self, turned: Turned, up: f32) -> bool {
        use mork_core::movement::facets::{Cells, Limit};

        let (grid, state) = self.lay(turned, up);
        let goal = turned.position(3.0, 4.0 + up, 0.7);
        let (mut cells, mut memory) = (Cells::new(Limit::FIFTY_DEGREES), DoorStep::default());
        let wish = (turned.ahead(), &goal);
        let dt = step_seconds(30);
        to_a_door_faceted(&body(), &spacing(), dt, &state, wish, &mut memory, (&mut cells, &grid, [0.0, 0.0])).is_some()
    }

    /// Whether the walk itself brings the body through: along the wall until it is lined up, then ahead until its
    /// front is two voxels past the near face.
    fn walks_through(self, turned: Turned, up: f32) -> bool {
        use mork_core::movement::facets::{self, Cells, Limit};

        let habitus = body();
        let (grid, mut state) = self.lay(turned, up);
        let reach = facets::walks_on_facets("zombie", &habitus, 30, Limit::FIFTY_DEGREES).expect("walks on facets");
        let mut cells = Cells::new(Limit::FIFTY_DEGREES);
        let lined_up = self.door[0] as f32 * VOXEL_METRES + habitus.radius + 2.0 * SKIN;
        let mut along = turned.ahead();
        let mut way = [0.0; 2];
        way[1 - turned.axis / 2] = turned.mirror as f32;
        along.yaw = yaw_from_radians(way[0].atan2(way[1]));
        (0..200).any(|_| {
            let [d, c] = turned.metres(&state.position);
            let wish = if c < lined_up { along } else { turned.ahead() };
            state = facets::step(&mut cells, &reach, &state, wish, &grid, &mut ());
            d + habitus.radius >= 2.0 * VOXEL_METRES
        })
    }
}

#[test]
fn faceted_door_is_taken_where_the_body_fits_and_the_voxels_it_comes_into_do_not() {
    for turned in Turned::each() {
        for pinch in PINCHES {
            assert!(pinch.walks_through(turned, 0.0), "{pinch:?} {turned:?}: fixture: the walk gets through");
            assert!(pinch.door_is_taken(turned, 0.0), "{pinch:?} {turned:?}: refused");
        }
    }
}

#[test]
#[allow(clippy::cast_precision_loss)] // a few steps
fn faceted_door_agrees_with_the_walk_as_the_lintel_comes_down() {
    // How far the ground may be raised under the lintel, in steps of 5 mm, and still `pass`.
    let highest = |pass: &dyn Fn(f32) -> bool| {
        let steps = (0..80).take_while(|&n| pass(n as f32 * 0.005)).count();
        assert!((1..80).contains(&steps), "the lintel is never, or always, too low: {steps}");
        (steps - 1) as f32 * 0.005
    };
    for turned in Turned::each() {
        for pinch in PINCHES {
            let walk = highest(&|up| pinch.walks_through(turned, up));
            let door = highest(&|up| pinch.door_is_taken(turned, up));
            assert!((walk - door).abs() <= MARGIN_M, "{pinch:?} {turned:?}: walk {walk}, door {door}");
        }
    }
}

/// How closely a door's judgement and the walk are asked to agree on how low a lintel may come.
const MARGIN_M: f32 = 0.01;

#[test]
#[allow(clippy::cast_precision_loss)] // unit steps
fn faceted_door_is_not_refused_for_a_wall_the_body_is_pressed_against() {
    use mork_core::movement::facets::{self, Cells, Limit, Mark};

    let (habitus, dt, sp) = (body(), step_seconds(30), spacing());
    let reach = facets::walks_on_facets("zombie", &habitus, 30, Limit::FIFTY_DEGREES).expect("walks on facets");
    let mut cells = Cells::new(Limit::FIFTY_DEGREES);
    for turned in Turned::each() {
        let mut grid = turned.ground(|_| 8.0);
        turned.wall(&mut grid, &SIDE_DOOR);
        // A wall along the way in, on the side away from the door.
        for d in -4..0 {
            for y in 8..=15 {
                turned.mark(&mut grid, [d, y, -2], Mark::Whole);
            }
        }
        // Walked into that wall and the wall ahead, to where the walk leaves a body.
        let mut into = turned.ahead();
        let mut way = [0.0; 2];
        (way[turned.axis / 2], way[1 - turned.axis / 2]) = (turned.step as f32, -turned.mirror as f32);
        into.yaw = yaw_from_radians(way[0].atan2(way[1]));
        let mut state =
            ActorState { position: turned.position(-0.6, 4.0 + SKIN, 0.0), grounded: true, ..ActorState::default() };
        for _ in 0..30 {
            state = facets::step(&mut cells, &reach, &state, into, &grid, &mut ());
        }
        let [d, c] = turned.metres(&state.position);
        assert!((d + habitus.radius).abs() < 1e-5, "{turned:?}: fixture: against the wall ahead, {d}");
        assert!((c - habitus.radius + VOXEL_METRES).abs() < 1e-5, "{turned:?}: fixture: against the side wall, {c}");
        let goal = turned.position(3.0, 4.0, c);
        let mut memory = DoorStep::default();
        let wish = (turned.ahead(), &goal);
        let taken = to_a_door_faceted(&habitus, &sp, dt, &state, wish, &mut memory, (&mut cells, &grid, [0.0, 0.0]));
        assert!(taken.is_some(), "{turned:?}: refused for a touch of the wall beside it");
    }
}

/// The content's zombie, which the bestiary pack gives its own walk.
fn zombie_habitus() -> MorkHabitus {
    use mork_core::content::SharedContent;

    let shared = SharedContent::load(&mork_test_support::content::compiled("new-ground")).expect("new-ground shared");
    shared.actors().kinds["mork.bestiary:zombie_1"].habitus
}

/// How much higher the ground before the doors under a lintel lies than the heights the tests state for it, which leave
/// a body of 1.8 m its room under the lintel to the centimetre: with this the content's zombie has the same. Natural
/// ground lies in these 512ths of a metre.
fn raised_for_the_zombie() -> f32 {
    static RAISED: std::sync::LazyLock<f32> =
        std::sync::LazyLock::new(|| ((1.8 - zombie_habitus().height) * 512.0).round() / 512.0);
    *RAISED
}

/// The content's zombie, its height to the 512th of a metre that [`raised_for_the_zombie`] is of, so that no room under
/// a lintel is off by the rest.
fn zombie_under_a_lintel() -> MorkHabitus {
    MorkHabitus { height: 1.8 - raised_for_the_zombie(), ..zombie_habitus() }
}

#[test]
#[allow(clippy::cast_precision_loss)] // a few units
fn faceted_door_is_taken_by_a_hunter_a_hair_into_either_jamb() {
    use mork_core::movement::facets::{self, Cells, Limit, METRE};

    let (dt, sp) = (step_seconds(30), spacing());
    // How far the body's side is past the jamb's plane: every unit about it, and every tenth of a millimetre from
    // half a millimetre clear to two millimetres in.
    let into: Vec<f32> =
        (-2..=3).map(|unit| unit as f32 / METRE as f32).chain((-5..=20).map(|tenth| tenth as f32 * 1e-4)).collect();
    let mut cells = Cells::new(Limit::FIFTY_DEGREES);
    for (who, habitus) in [("the test body", body()), ("the content's zombie", zombie_habitus())] {
        let reach = facets::walks_on_facets("zombie", &habitus, 30, Limit::FIFTY_DEGREES).expect("walks on facets");
        for turned in Turned::each() {
            let mut grid = turned.ground(|_| 8.0);
            turned.wall(&mut grid, &SIDE_DOOR);
            // The jambs' planes are at c = 0.5 m and 1.5 m.
            for (plane, side) in [(0.5, 1.0), (1.5, -1.0)] {
                for &deep in &into {
                    let c = plane + side * (flush(&habitus) - deep);
                    let goal = turned.position(3.0, 4.0, c);
                    let mut state = ActorState {
                        position: turned.position(-flush(&habitus), 4.0, c),
                        grounded: true,
                        ..ActorState::default()
                    };
                    let mut memory = DoorStep::default();
                    let through = (0..150).any(|_| {
                        let [d, _] = turned.metres(&state.position);
                        let wish = turned.ahead();
                        let by = to_a_door_faceted(
                            &habitus,
                            &sp,
                            dt,
                            &state,
                            (wish, &goal),
                            &mut memory,
                            (&mut cells, &grid, [0.0, 0.0]),
                        );
                        state =
                            facets::step(&mut cells, &reach, &state, by.map_or(wish, |by| by.input), &grid, &mut ());
                        d - habitus.radius > VOXEL_METRES
                    });
                    let at = turned.metres(&state.position);
                    assert!(through, "{who}, {turned:?}, {deep} m into the jamb at {plane}: stays at {at:?}");
                }
            }
        }
    }
}

#[test]
#[allow(clippy::cast_precision_loss)] // a few centimetres
fn faceted_door_holding_judges_at_most_seventeen_boxes() {
    use super::door::JUDGED;
    use mork_core::movement::facets::{Cells, Limit};

    let (habitus, dt, sp) = (body(), step_seconds(30), spacing());
    let mut cells = Cells::new(Limit::FIFTY_DEGREES);
    let mut most = 0;
    // Both ways along the wall: the door is taken on one side, then the hunter is put up to 1.5 m off it on either.
    for turned in Turned::each().filter(|turned| turned.axis == 0 && turned.step == 1) {
        let mut grid = turned.ground(|_| 8.0);
        turned.wall(&mut grid, &SIDE_DOOR);
        let at = |d: f32, c: f32| ActorState {
            position: turned.position(d, 4.0, c),
            grounded: true,
            ..ActorState::default()
        };
        let goal = turned.position(3.0, 4.0, 0.25);
        let wish = (turned.ahead(), &goal);
        let mut memory = DoorStep::default();
        let beside = at(-habitus.radius - SKIN, 0.25);
        to_a_door_faceted(&habitus, &sp, dt, &beside, wish, &mut memory, (&mut cells, &grid, [0.0, 0.0]))
            .expect("taken");
        // Over offsets within a voxel and beyond: every centimetre in depth that keeps the hold, and along the wall.
        for d in 0..=50 {
            for c in -100..=300 {
                let state = at(-habitus.radius - SKIN - d as f32 * 0.01, c as f32 * 0.01);
                let mut held = memory;
                JUDGED.set(0);
                if to_a_door_faceted(&habitus, &sp, dt, &state, wish, &mut held, (&mut cells, &grid, [0.0, 0.0]))
                    .is_some()
                {
                    most = most.max(JUDGED.get());
                }
            }
        }
    }
    assert_eq!(most, 17, "the bound `to_a_door` states");
}

#[test]
#[allow(clippy::cast_possible_truncation)] // a few metres
fn faceted_door_holding_sees_a_crown_over_its_rear_at_a_threshold() {
    use mork_core::movement::facets::{Cells, ChunkGround, Ground, Limit, Mark};
    use mork_core::world::plants::{ColumnPlants, Plant, PlantKind, PlantRules, PlantShape};
    use mork_core::world::{ChunkPos, ColumnPos};

    struct Crowned {
        grid: FacetGrid,
        rules: PlantRules,
        at: ColumnPos,
        plants: ColumnPlants,
    }

    impl Ground for Crowned {
        fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
            self.grid.chunk(at)
        }

        fn plant_rules(&self) -> Option<&PlantRules> {
            Some(&self.rules)
        }

        fn plant_column(&self, at: ColumnPos) -> Option<ColumnPlants> {
            Some(if at == self.at { self.plants } else { ColumnPlants::EMPTY })
        }
    }

    let (habitus, dt, sp) = (body(), step_seconds(30), spacing());
    let toughness = mork_core::content::Toughness { threshold: 6, durability: 80 };
    let kind = PlantKind { shape: PlantShape::PineLow, radius_mm: 500, height_mm: 6_000, tree: true, toughness };
    for turned in Turned::each() {
        // Ground at 3.8 m and a floor in the doorway at 4.0 m: a threshold of 0.2 m.
        let mut grid = turned.ground(|_| 7.6);
        turned.wall(&mut grid, &SIDE_DOOR);
        for d in 0..=3 {
            for c in SIDE_DOOR {
                turned.mark(&mut grid, [d, 7, c], Mark::Whole);
            }
        }
        // A crown from 5.7 m up, over a head at 5.6 m and under one at 5.8 m, on the grid plants stand on.
        let crown = -614.0 / 512.0;
        let at = turned.position(crown, 0.0, 1.0);
        let q =
            |axis: usize| ((f64::from(at.chunk[axis] * 16) * 0.5 + f64::from(at.offset[axis])) * 512.0).round() as i64;
        let mut plants = ColumnPlants::EMPTY;
        plants.plants[0] = Some(Plant { at: [q(0), q(2)], height: 3046, steep: 0, kind: 0, large: false, look: 0 });
        let rules = PlantRules { kinds: vec![kind], countries: Vec::new() };
        let column = ColumnPos::new(at.chunk[0], at.chunk[2]);
        let crowned = Crowned { grid: FacetGrid(grid.0.clone()), rules: rules.clone(), at: column, plants };
        let bare = Crowned { grid, rules, at: column, plants: ColumnPlants::EMPTY };

        let goal = turned.position(3.0, 4.0, 1.0);
        let wish = (turned.ahead(), &goal);
        let stand = |d: f32, c: f32| ActorState {
            position: turned.position(d, 3.8 + SKIN, c),
            grounded: true,
            ..ActorState::default()
        };
        let mut cells = Cells::new(Limit::FIFTY_DEGREES);
        let mut memory = DoorStep::default();
        let beside = stand(-habitus.radius - SKIN, 0.25);
        to_a_door_faceted(&habitus, &sp, dt, &beside, wish, &mut memory, (&mut cells, &bare, [0.0, 0.0]))
            .expect("taken");

        // Half a skin short of the threshold. Brought to it, its rear is under the crown by less than a skin.
        let under = stand(-habitus.radius - 0.5 * SKIN, 1.0);
        let mut held = memory;
        let on = to_a_door_faceted(&habitus, &sp, dt, &under, wish, &mut held, (&mut cells, &bare, [0.0, 0.0]));
        assert!(on.is_some(), "{turned:?}: fixture: without the crown the hold goes on");
        let mut held = memory;
        let on = to_a_door_faceted(&habitus, &sp, dt, &under, wish, &mut held, (&mut cells, &crowned, [0.0, 0.0]));
        assert_eq!(on, None, "{turned:?}: the crown over its rear leaves no room to climb");
    }
}

#[test]
fn faceted_door_judges_the_way_with_the_part_of_the_body_past_the_near_face() {
    use mork_core::movement::facets::{Cells, Limit, Mark};

    let (habitus, dt, sp) = (body(), step_seconds(30), spacing());
    for turned in Turned::each() {
        // The wall is a bank too steep to walk, with the body's front over its foot; a level way is cut through it.
        let mut grid = turned.ground(|d| 8.0 + 1.7 * d.max(0.0));
        for d in 0..=3 {
            for c in 3..=4 {
                turned.mark(&mut grid, [d, 7, c], Mark::Whole);
                for y in 8..=15 {
                    turned.mark(&mut grid, [d, y, c], Mark::Nothing);
                }
            }
        }
        // The hunter's front is a fifth of a voxel past the foot of the bank, on the ground there.
        let state = ActorState {
            position: turned.position(-habitus.radius + 0.1, 4.0 + 0.17 + SKIN, 0.55),
            grounded: true,
            ..ActorState::default()
        };
        let goal = turned.position(3.0, 4.0, 0.55);
        let wish = (turned.ahead(), &goal);
        let taken = |grid: &FacetGrid| {
            let (mut cells, mut memory) = (Cells::new(Limit::FIFTY_DEGREES), DoorStep::default());
            to_a_door_faceted(&habitus, &sp, dt, &state, wish, &mut memory, (&mut cells, grid, [0.0, 0.0]))
        };
        assert!(taken(&grid).is_some(), "{turned:?}: fixture: the level way through the bank is taken");

        // A block in the face's layer on the way, which only the part of the body past the near face runs into.
        let mut blocked = grid;
        for y in 8..=15 {
            turned.mark(&mut blocked, [0, y, 2], Mark::Whole);
        }
        assert_eq!(taken(&blocked), None, "{turned:?}: a block on the way of the body's front");
    }
}

#[test]
fn faceted_door_is_not_started_in_the_air() {
    use mork_core::movement::facets::{Cells, Limit, Mark};

    let (habitus, dt, sp) = (body(), step_seconds(30), spacing());
    for turned in Turned::each() {
        // A floor at 4.0 m and a way through the wall over a sill a block high: too high from the floor, and within
        // a step of a body a little over it.
        let mut grid = turned.ground(|_| 8.0);
        turned.wall(&mut grid, &SIDE_DOOR);
        for c in SIDE_DOOR {
            turned.mark(&mut grid, [0, 8, c], Mark::Whole);
        }
        let goal = turned.position(3.0, 4.0, 0.25);
        let taken = |feet: f32, grounded: bool| {
            let position = turned.position(-habitus.radius - SKIN, feet, 0.25);
            let state = ActorState { position, grounded, ..ActorState::default() };
            let (mut cells, mut memory) = (Cells::new(Limit::FIFTY_DEGREES), DoorStep::default());
            let wish = (turned.ahead(), &goal);
            let by = to_a_door_faceted(&habitus, &sp, dt, &state, wish, &mut memory, (&mut cells, &grid, [0.0, 0.0]));
            (by.is_some(), memory.is_holding())
        };
        assert_eq!(taken(4.1, true), (true, true), "{turned:?}: fixture: from this height the sill is a step");
        assert_eq!(taken(4.1, false), (false, false), "{turned:?}: in the air");
        assert_eq!(taken(4.0, true), (false, false), "{turned:?}: standing, the sill is too high");
    }
}

/// How a hunter is off the floor before the wall: it has just hopped, it hops on every tick it can, or a blow has
/// thrown it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Off {
    Hop,
    Hopping,
    Knocked,
}

#[test]
#[allow(clippy::cast_precision_loss)]
fn faceted_door_is_taken_on_landing_after_a_hop_or_a_blow() {
    use mork_core::movement::facets::{self, Cells, Limit};

    let (habitus, dt, sp) = (body(), step_seconds(30), spacing());
    let reach = facets::walks_on_facets("zombie", &habitus, 30, Limit::FIFTY_DEGREES).expect("walks on facets");
    let mut cells = Cells::new(Limit::FIFTY_DEGREES);
    for turned in Turned::each() {
        let mut grid = turned.ground(|_| 8.0);
        turned.wall(&mut grid, &SIDE_DOOR);
        let goal = turned.position(3.0, 4.0, 0.0);
        for off in [Off::Hop, Off::Hopping, Off::Knocked] {
            let case = format!("{turned:?}, {off:?}");
            let mut state = ActorState {
                position: turned.position(-habitus.radius - SKIN, 4.0 + SKIN, 0.0),
                grounded: true,
                ..ActorState::default()
            };
            if off == Off::Knocked {
                state.velocity = [0.0, 4.0, 0.0];
                state.velocity[turned.axis] = -5.0 * turned.step as f32;
                state.grounded = false;
            } else {
                let jump = MoveInput { jump: true, ..turned.ahead() };
                state = facets::step(&mut cells, &reach, &state, jump, &grid, &mut ());
                assert!(!state.grounded, "{case}: fixture: off the floor");
            }
            let mut memory = DoorStep::default();
            let (mut in_the_air, mut farthest) = (0, 0.0_f32);
            let through = (0..150).any(|_| {
                let [d, _] = turned.metres(&state.position);
                farthest = farthest.min(d);
                let held = memory.is_holding();
                let wish = MoveInput { jump: off == Off::Hopping, ..turned.ahead() };
                let by = to_a_door_faceted(
                    &habitus,
                    &sp,
                    dt,
                    &state,
                    (wish, &goal),
                    &mut memory,
                    (&mut cells, &grid, [0.0, 0.0]),
                );
                if !state.grounded && !held {
                    in_the_air += 1;
                    assert!(!memory.is_holding(), "{case}: a door started in the air");
                }
                let input = by.map_or(wish, |by| by.input);
                state = facets::step(&mut cells, &reach, &state, input, &grid, &mut ());
                d - habitus.radius > VOXEL_METRES
            });
            assert!(in_the_air > 0, "{case}: fixture: it was in the air");
            assert!(off != Off::Knocked || farthest < -1.0, "{case}: fixture: thrown back, {farthest}");
            assert!(through, "{case}: never through, at {:?}", turned.metres(&state.position));
        }
    }
}

#[test]
fn faceted_door_held_is_kept_off_the_ground() {
    use mork_core::movement::facets::{self, Cells, Limit, Mark};

    let (habitus, dt, sp) = (body(), step_seconds(30), spacing());
    let reach = facets::walks_on_facets("zombie", &habitus, 30, Limit::FIFTY_DEGREES).expect("walks on facets");
    let mut cells = Cells::new(Limit::FIFTY_DEGREES);
    for turned in Turned::each() {
        // Ground at 3.5 m, and before the wall beside the door a floor at 4.0 m, which the way to the door steps off.
        let mut grid = turned.ground(|_| 7.0);
        turned.wall(&mut grid, &SIDE_DOOR);
        for c in (-6..=8).filter(|c| !SIDE_DOOR.contains(c)) {
            turned.mark(&mut grid, [0, 7, c], Mark::Whole);
        }
        for d in -4..0 {
            for c in -4..=0 {
                turned.mark(&mut grid, [d, 7, c], Mark::Whole);
            }
        }
        let goal = turned.position(3.0, 3.5, 0.0);
        let mut state = ActorState {
            position: turned.position(-habitus.radius - SKIN, 4.0 + SKIN, 0.0),
            grounded: true,
            ..ActorState::default()
        };
        let mut memory = DoorStep::default();
        let mut in_the_air = 0;
        let through = (0..150).any(|tick| {
            let [d, _] = turned.metres(&state.position);
            let wish = turned.ahead();
            let by = to_a_door_faceted(
                &habitus,
                &sp,
                dt,
                &state,
                (wish, &goal),
                &mut memory,
                (&mut cells, &grid, [0.0, 0.0]),
            );
            let through = d - habitus.radius > VOXEL_METRES;
            assert!(through || by.is_some(), "{turned:?}: no door at tick {tick}, grounded {}", state.grounded);
            in_the_air += u32::from(!state.grounded);
            state = facets::step(&mut cells, &reach, &state, by.map_or(wish, |by| by.input), &grid, &mut ());
            through
        });
        assert!(in_the_air > 0, "{turned:?}: fixture: it left the ground on its way");
        assert!(through, "{turned:?}: never through, at {:?}", turned.metres(&state.position));
    }
}

/// Natural ground `height(c)` metres high along a wall with `door` in it, and a lintel at 5.5 m over that door in the
/// layer `lintel` voxels into the wall.
fn lay_across(
    turned: Turned,
    height: impl Fn(f32) -> f32,
    door: std::ops::RangeInclusive<i32>,
    lintel: Option<i32>,
) -> FacetGrid {
    use mork_core::movement::facets::Mark;

    let mut grid = turned.ground_of(|_, c| height(c * VOXEL_METRES) / VOXEL_METRES);
    turned.wall(&mut grid, &door);
    for c in (-6..=8).filter(|c| !door.contains(c)) {
        for y in 0..8 {
            turned.mark(&mut grid, [0, y, c], Mark::Whole);
        }
    }
    if let Some(d) = lintel {
        for c in door {
            turned.mark(&mut grid, [d, 11, c], Mark::Whole);
        }
    }
    grid
}

/// What a ticked hunt at a door came to.
struct Hunt {
    through: bool,
    taken: bool,
    /// Whether a door once held was held up to the end.
    kept: bool,
    /// Ticks from taking the door to going into the wall.
    turned_in: Option<u32>,
    swings: u32,
    at: [f32; 2],
}

/// The content's zombie and its walk on faceted ground, loaded once for a test's runs.
struct Walker {
    habitus: MorkHabitus,
    reach: mork_core::movement::facets::Reach,
    cells: mork_core::movement::facets::Cells,
}

impl Walker {
    fn new() -> Self {
        use mork_core::movement::facets::{self, Cells, Limit};

        let habitus = zombie_under_a_lintel();
        let reach = facets::walks_on_facets("zombie", &habitus, 30, Limit::FIFTY_DEGREES).expect("walks on facets");
        Self { habitus, reach, cells: Cells::new(Limit::FIFTY_DEGREES) }
    }

    fn step(&mut self, state: &ActorState, input: MoveInput, grid: &FacetGrid) -> ActorState {
        mork_core::movement::facets::step(&mut self.cells, &self.reach, state, input, grid, &mut ())
    }
}

/// Ticks the content's zombie at the door from `state`, wishing `wish`, until its rear is `past` metres beyond the
/// near face. `each` is told where it is before every tick. A door dropped before the wall fails.
fn hunt(
    walker: &mut Walker,
    turned: Turned,
    grid: &FacetGrid,
    start: (ActorState, DoorStep),
    wish: MoveInput,
    past: f32,
    mut each: impl FnMut([f32; 2]),
) -> Hunt {
    let (habitus, dt, sp) = (walker.habitus, step_seconds(30), spacing());
    let radius = flush(&habitus);
    let (mut state, mut memory) = start;
    let [_, from] = turned.metres(&state.position);
    let goal = turned.position(3.0, state.position.offset[1], from);
    let (mut taken, mut first, mut turned_in, mut swings, mut way) = (false, None, None, 0, 0.0_f32);
    let mut kept = true;
    let through = (0..90_u32).any(|tick| {
        let [d, c] = turned.metres(&state.position);
        each([d, c]);
        let held = memory.is_holding();
        let by = to_a_door_faceted(
            &habitus,
            &sp,
            dt,
            &state,
            (wish, &goal),
            &mut memory,
            (&mut walker.cells, grid, [0.0, 0.0]),
        );
        if memory.is_holding() {
            taken = true;
            first.get_or_insert(tick);
        }
        // Past the far side of a wall a voxel thick the hold ends by itself.
        kept &= !held || memory.is_holding() || d - radius >= 2.0 * VOXEL_METRES - SKIN;
        assert!(!held || memory.is_holding() || d + radius > 0.01, "{turned:?}: dropped before the wall, at {d}, {c}");
        if d + radius > 0.01 {
            turned_in = turned_in.or(first.map(|first| tick - first));
        }
        state = walker.step(&state, by.map_or(wish, |by| by.input), grid);
        let moved = turned.metres(&state.position)[1] - c;
        if moved.abs() > 1e-4 {
            swings += u32::from(way * moved < 0.0);
            way = moved;
        }
        d - radius > past
    });
    Hunt { through, taken, kept, turned_in, swings, at: turned.metres(&state.position) }
}

/// Ground sloping along the wall, `rise` metres down (`sign` 1) or up for each metre of c, at `base` metres under the
/// middle of `SIDE_DOOR`, and all of it raised for the zombie.
#[derive(Clone, Copy, Debug)]
struct Aslant {
    rise: f32,
    sign: f32,
    base: f32,
}

impl Aslant {
    fn height(self, c: f32) -> f32 {
        raised_for_the_zombie() + self.base - self.sign * self.rise * (c.clamp(-2.0, 4.0) - 1.0)
    }

    /// Every centimetre of `base` from where each place of the opening lets a body of 0.35 m through to
    /// where none does, for the three slopes, both ways.
    fn all() -> impl Iterator<Item = Self> {
        [0.25_f32, 0.5, 1.0].into_iter().flat_map(|rise| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // a few centimetres
            let bases = (0..=(30.0 * rise).ceil() as i32 + 4).map(move |cm| 3.68 - rise * 0.5 + cm as f32 * 0.01);
            bases.flat_map(move |base| [1.0, -1.0].map(|sign| Self { rise, sign, base }))
        })
    }

    fn lay(self, turned: Turned, lintel: Option<i32>) -> FacetGrid {
        lay_across(turned, |c| self.height(c), SIDE_DOOR, lintel)
    }

    /// A body of `radius` standing `back` metres before the wall with its middle at `c`, on the highest ground under it.
    fn stand(self, turned: Turned, radius: f32, back: f32, c: f32) -> ActorState {
        let position = turned.position(-back, self.height(c - self.sign * radius) + SKIN, c);
        ActorState { position, grounded: true, ..ActorState::default() }
    }
}

/// Every slope of [`Aslant::all`] with the lintel in the layer `lintel`, a hunter from beside the door and from just
/// off it on either side, against where the walk itself passes.
#[allow(clippy::cast_precision_loss)] // a few centimetres
fn sweep_cross_slopes(lintel: i32, facings: impl Fn(Turned) -> bool) -> u32 {
    let mut walker = Walker::new();
    let radius = flush(&walker.habitus);
    // Through is with the rear past the lintel's layer.
    let past = (lintel + 1) as f32 * VOXEL_METRES;
    let mut cases = 0;
    for aslant in Aslant::all() {
        // Where the walk itself passes: up to three of the places a centimetre apart in the opening, which is three
        // centimetres of its width, told once for every facing.
        let mut places = None;
        // A mirrored facing on one sign is the plain one on the other.
        for turned in Turned::each().filter(|&turned| turned.mirror > 0 && facings(turned)) {
            let grid = aslant.lay(turned, Some(lintel));
            let places = *places.get_or_insert_with(|| {
                (0..=30)
                    .filter(|&cm| {
                        let c = (0.5 + radius + cm as f32 * 0.01).min(1.5 - radius);
                        let mut state = aslant.stand(turned, radius, radius, c);
                        (0..90).any(|_| {
                            state = walker.step(&state, turned.ahead(), &grid);
                            turned.metres(&state.position)[0] - radius > past
                        })
                    })
                    .take(3)
                    .count()
            });
            for from in [0.25, 0.749, 1.251, 1.75] {
                cases += 1;
                let case = format!("{aslant:?}, {turned:?}, from {from}, {places} places");
                let state = aslant.stand(turned, radius, radius, from);
                let got = hunt(&mut walker, turned, &grid, (state, DoorStep::default()), turned.ahead(), past, |_| ());
                assert!(places < 3 || got.through, "{case}: stays outside, at {:?}", got.at);
                assert!(places > 0 || got.through || !got.taken, "{case}: taken and can't be passed");
                let turned_in = got.turned_in.map_or(!got.through, |ticks| ticks <= 23);
                assert!(got.swings <= 1 && turned_in, "{case}: {} swings, {:?}", got.swings, got.turned_in);
            }
        }
    }
    cases
}

#[test]
fn faceted_door_on_a_cross_slope_is_turned_into_where_there_is_room() {
    assert_eq!(sweep_cross_slopes(0, |_| true), 2_176, "cases run");
}

#[test]
fn faceted_door_under_a_recessed_lintel_is_turned_into_where_there_is_room() {
    assert_eq!(sweep_cross_slopes(1, |turned| turned.step > 0), 1_088, "cases run");
}

/// Going to where the way in is free, under a lintel a layer into the wall, the body stays before the wall whichever
/// way it faces. Where the input's rounding is left to fall either way, it goes in at -32 and 37 degrees off the wall.
#[test]
fn faceted_door_is_not_pressed_into_before_there_is_room() {
    let mut walker = Walker::new();
    let radius = flush(&walker.habitus);
    // The ground, where along the wall its way in comes free, and where the hunter starts.
    for (base, free_at, from) in [(3.470_703, 1.12, 0.749), (3.498_047, 1.1479, 0.25)] {
        let aslant = Aslant { rise: 1.0, sign: 1.0, base };
        for turned in Turned::each() {
            let grid = aslant.lay(turned, Some(1));
            for off in [0.0_f32, 20.0, -20.0, -32.0, 37.0, 45.0, -45.0, 70.0, -70.0] {
                let mut wish = turned.ahead();
                wish.yaw = wish.yaw.wrapping_add(yaw_from_radians(off.to_radians()));
                let state = aslant.stand(turned, radius, radius, from);
                let mut free = false;
                let got = hunt(
                    &mut walker,
                    turned,
                    &grid,
                    (state, DoorStep::default()),
                    wish,
                    2.0 * VOXEL_METRES,
                    |[d, c]| {
                        let front = d + radius;
                        free |= c >= free_at;
                        assert!(free || (-0.006..0.002).contains(&front), "{turned:?}, facing {off}: {front} at {c}");
                    },
                );
                // A facing far off the wall's axis walks into a jamb once inside.
                assert!(off != 0.0 || got.through, "{turned:?}: stays at {:?}", got.at);
                assert!(got.turned_in.is_some(), "{turned:?}, facing {off}: never turned in, at {:?}", got.at);
            }
        }
    }
}

/// The last millimetre to the place that is free is walked: an input rounded to nothing would leave it standing.
#[test]
fn faceted_door_is_reached_from_a_millimetre_short_of_the_place() {
    let mut walker = Walker::new();
    let radius = flush(&walker.habitus);
    let aslant = Aslant { rise: 1.0, sign: 1.0, base: 3.498_047 };
    for turned in Turned::each() {
        let grid = aslant.lay(turned, Some(0));
        let state = aslant.stand(turned, radius, radius, 1.1479);
        let got = hunt(&mut walker, turned, &grid, (state, DoorStep::default()), turned.ahead(), VOXEL_METRES, |_| ());
        assert!(got.through, "{turned:?}: stays at {:?}", got.at);
    }
}

/// A gully along the wall, two sides of 45 degrees, is freest over its bottom. Natural ground turns only at its nodes,
/// every four voxels, so the bottom stays at c = 2 m and the door moves over it: its middle, then its low and high
/// jamb.
#[test]
#[allow(clippy::cast_precision_loss)] // a few voxels
fn faceted_door_over_a_gully_is_taken_wherever_the_bottom_lies() {
    let mut walker = Walker::new();
    let radius = flush(&walker.habitus);
    for (door, base) in [(3..=4, 3.281_25), (4..=5, 2.95), (2..=3, 2.95)] {
        let height = |c: f32| raised_for_the_zombie() + base + (c - 2.0).abs().min(2.0);
        let low = *door.start() as f32 * VOXEL_METRES;
        for turned in Turned::each() {
            let grid = lay_across(turned, height, door.clone(), Some(0));
            for from in [low + 0.249, low + 0.751] {
                let under = height(from - radius).max(height(from + radius));
                let position = turned.position(-radius, under + SKIN, from);
                let state = ActorState { position, grounded: true, ..ActorState::default() };
                let got = hunt(
                    &mut walker,
                    turned,
                    &grid,
                    (state, DoorStep::default()),
                    turned.ahead(),
                    VOXEL_METRES,
                    |_| (),
                );
                assert!(got.through, "{turned:?}, door {door:?}, from {from}: stays at {:?}", got.at);
            }
        }
    }
}

#[test]
#[allow(clippy::cast_precision_loss)] // a few centimetres
fn faceted_door_on_a_cross_slope_judges_a_bounded_number_of_boxes() {
    use super::door::JUDGED;
    use mork_core::movement::facets::{Cells, Limit};

    let (habitus, dt, sp) = (zombie_under_a_lintel(), step_seconds(30), spacing());
    let mut cells = Cells::new(Limit::FIFTY_DEGREES);
    let radius = flush(&habitus);
    let (mut held_most, mut search_most) = (0, 0);
    for turned in Turned::each().filter(|turned| turned.axis == 0 && turned.step == 1) {
        for aslant in Aslant::all().step_by(3) {
            let (open, shut) = (aslant.lay(turned, None), aslant.lay(turned, Some(0)));
            let goal = turned.position(3.0, aslant.height(1.0), 1.0);
            let wish = (turned.ahead(), &goal);
            for from in [0.25, 0.749, 1.0, 1.251, 1.75] {
                let beside = aslant.stand(turned, radius, radius, from);
                JUDGED.set(0);
                let mut memory = DoorStep::default();
                to_a_door_faceted(&habitus, &sp, dt, &beside, wish, &mut memory, (&mut cells, &shut, [0.0, 0.0]));
                search_most = search_most.max(JUDGED.get());
                // Taken with nothing overhead, then held under the lintel from places along the wall.
                let mut taken = DoorStep::default();
                to_a_door_faceted(&habitus, &sp, dt, &beside, wish, &mut taken, (&mut cells, &open, [0.0, 0.0]));
                if !taken.is_holding() {
                    continue;
                }
                // And in the wall, with a push across it either way and none.
                for place in 0..30 {
                    for (back, push) in [(0.0, 0.0), (0.1, 0.0), (-0.45, -1.0), (-0.45, 1.0)] {
                        let there = aslant.stand(turned, radius, radius + back, -0.9 + place as f32 * 0.12);
                        let mut memory = taken;
                        JUDGED.set(0);
                        to_a_door_faceted(
                            &habitus,
                            &sp,
                            dt,
                            &there,
                            wish,
                            &mut memory,
                            (&mut cells, &shut, [0.0, push]),
                        );
                        held_most = held_most.max(JUDGED.get());
                    }
                }
            }
        }
    }
    assert_eq!((held_most, search_most), (18, 26), "boxes: held, searched");
}

/// A way in towards high coordinates is judged from its far end as the mirrored one, so the stretches are to be the
/// same ones, whichever end they are counted from.
#[test]
fn a_way_s_stretches_are_the_same_from_either_end() {
    use super::door::filled;
    use mork_core::movement::facets::VOXEL;

    let half = VOXEL / 2;
    let starts = (-7..=7).map(|part| part * VOXEL / 7).chain([-half, half, -1, 1]);
    for from in starts {
        for radius in [1, half - 1, half, half + 1, VOXEL * 7 / 10, VOXEL - 1, VOXEL, VOXEL + 1] {
            // Lengths that end short of, on and past where an edge crosses a border, too.
            let borders = (-3..=3).flat_map(|k| [k * VOXEL - radius, k * VOXEL + radius]);
            let ends = borders.flat_map(|at| [at - 1, at, at + 1]).chain([from, from + 1, from + 3 * VOXEL]);
            for to in ends.filter(|&to| to >= from) {
                let near: Vec<_> = filled(from..=to, radius).collect();
                let mut far: Vec<_> = filled(-to..=-from, radius).map(|deep| -deep.end..-deep.start).collect();
                far.reverse();
                assert_eq!(near, far, "{from}..={to}, radius {radius}");
            }
        }
    }
}

/// The memory of a hunter that took `SIDE_DOOR` from beside it, with nothing overhead.
fn holding(walker: &mut Walker, turned: Turned, aslant: Aslant) -> DoorStep {
    let (habitus, radius) = (walker.habitus, flush(&walker.habitus));
    let open = aslant.lay(turned, None);
    let beside = aslant.stand(turned, radius, radius, 0.25);
    let goal = turned.position(3.0, aslant.height(1.0), 0.25);
    let (mut memory, wish) = (DoorStep::default(), (turned.ahead(), &goal));
    let (dt, sp) = (step_seconds(30), spacing());
    to_a_door_faceted(&habitus, &sp, dt, &beside, wish, &mut memory, (&mut walker.cells, &open, [0.0, 0.0]));
    memory
}

/// A hunter that holds a door is given a speed along the wall, up to its whole walk, before the wall and at several
/// depths in the opening. It comes through and never lets the door go.
#[test]
#[allow(clippy::cast_precision_loss)] // a few facings
fn faceted_door_pushed_sideways_is_come_through() {
    let mut walker = Walker::new();
    let radius = flush(&walker.habitus);
    // The walk's own speed is the most: a pack's push in a lane gives 0.89 of it across.
    let most = walker.habitus.walk_speed;
    let turned = Turned { axis: 0, step: 1, mirror: 1 };
    let mut cases = 0;
    for aslant in Aslant::all().step_by(9) {
        let memory = holding(&mut walker, turned, aslant);
        assert!(memory.is_holding(), "{aslant:?}: takes no door");
        // How far the body is under the lintel's height as it stands, a skin over the highest ground under it.
        let tall = walker.habitus.height;
        let room = |c: f32| 5.5 - (aslant.height(c - aslant.sign * radius) + tall);
        let places = [0.5 + radius + SKIN, 1.0, 1.5 - radius - SKIN];
        for lintel in [0, 1] {
            let grid = aslant.lay(turned, Some(lintel));
            let low = lintel as f32 * VOXEL_METRES;
            for front in [-0.25_f32, 0.0, 0.25, 0.45] {
                for c in places {
                    let d = front - radius;
                    let under_lintel = front > low && d - radius < low + VOXEL_METRES;
                    // No place of the opening has room, or the body can't stand where it would be pushed from.
                    if room(places[0]).max(room(places[2])) < SKIN || under_lintel && room(c) < SKIN {
                        continue;
                    }
                    for share in [0.1, 0.35, 0.7, 1.0] {
                        for speed in [share * most, -share * most] {
                            cases += 1;
                            let mut state = aslant.stand(turned, radius, -d, c);
                            state.velocity[2] = speed;
                            let case = format!("{aslant:?}, lintel {lintel}, front {front}, c {c}, speed {speed}");
                            let got = hunt(&mut walker, turned, &grid, (state, memory), turned.ahead(), 1.0, |_| ());
                            assert!(got.through && got.kept, "{case}: kept {}, at {:?}", got.kept, got.at);
                        }
                    }
                }
            }
        }
    }
    assert_eq!(cases, 2_416, "cases run");
}

/// A push of a metre a second carries a body nowhere, and in the wall a hunter can only go on: it keeps the door it
/// has room to pass, though it wishes mostly along the wall.
#[test]
#[allow(clippy::cast_precision_loss)] // a mirror of one or less one
fn faceted_door_keeps_its_hold_in_the_wall_after_a_push() {
    let mut walker = Walker::new();
    let radius = flush(&walker.habitus);
    let aslant = Aslant { rise: 1.0, sign: -1.0, base: 3.359_375 };
    for turned in Turned::each() {
        let memory = holding(&mut walker, turned, aslant);
        let grid = aslant.lay(turned, Some(1));
        let mut state = aslant.stand(turned, radius, 0.25, 0.983_33);
        state.velocity[2 - turned.axis] = turned.mirror as f32;
        // Mostly up the slope along the wall, a quarter of it into the wall.
        let wish = [75.5_f32, -75.5]
            .map(|off| {
                let mut wish = turned.ahead();
                wish.yaw = wish.yaw.wrapping_add(yaw_from_radians(off.to_radians()));
                wish
            })
            .into_iter()
            .find(|&wish| wish_direction(wish)[1 - turned.axis / 2] * turned.mirror as f32 > 0.9)
            .expect("one side is up");
        let got = hunt(&mut walker, turned, &grid, (state, memory), wish, 1.0, |_| ());
        assert!(got.through && got.kept, "{turned:?}: kept {}, at {:?}", got.kept, got.at);
    }
}

/// Pushed in the wall to where a recessed lintel leaves no room ahead, a hunter goes along to where it does.
#[test]
fn faceted_door_goes_along_in_the_wall_to_where_there_is_room() {
    let mut walker = Walker::new();
    let radius = flush(&walker.habitus);
    let aslant = Aslant { rise: 1.0, sign: -1.0, base: 3.359_375 };
    for turned in Turned::each() {
        let memory = holding(&mut walker, turned, aslant);
        let grid = aslant.lay(turned, Some(1));
        let state = aslant.stand(turned, radius, radius - 0.25, 1.1);
        let got = hunt(&mut walker, turned, &grid, (state, memory), turned.ahead(), 1.0, |_| ());
        assert!(got.through && got.kept, "{turned:?}: kept {}, at {:?}", got.kept, got.at);
    }
}

/// A speed along the wall toward where there is no room costs a hunter nothing where the walk sheds it in time: before
/// the wall a metre a second carries it nowhere, and in the wall, where it can only go on, the carry isn't asked.
#[test]
fn faceted_door_waits_before_the_wall_only_for_a_speed_that_carries_it_from_the_room() {
    let mut walker = Walker::new();
    let (habitus, radius) = (walker.habitus, flush(&walker.habitus));
    let (dt, sp) = (step_seconds(30), spacing());
    let aslant = Aslant { rise: 1.0, sign: -1.0, base: 3.359_375 };
    let turned = Turned { axis: 0, step: 1, mirror: 1 };
    let grid = aslant.lay(turned, Some(1));
    // The last would be carried 0.1 m on, under the lintel.
    for (back, speed, at_once) in [(radius, 1.0, true), (radius - 0.25, 2.1, true), (radius, 3.0, false)] {
        let mut memory = holding(&mut walker, turned, aslant);
        let mut state = aslant.stand(turned, radius, back, 0.975);
        state.velocity[2] = speed;
        let goal = turned.position(3.0, aslant.height(1.0), 0.975);
        let wish = turned.ahead();
        let by = to_a_door_faceted(
            &habitus,
            &sp,
            dt,
            &state,
            (wish, &goal),
            &mut memory,
            (&mut walker.cells, &grid, [0.0, 0.0]),
        );
        let input = by.expect("it holds the door").input;
        assert_eq!(input == wish, at_once, "{back} m back at {speed} m/s: {input:?}");
        assert!(at_once || input.forward.abs().max(input.strafe.abs()) <= 1, "it brakes: {input:?}");
    }
}

/// Hunters of a pack, ticked together, each moved by `moved` with the push the crowd has on it, up to when all are
/// through the wall. Gives whether each came through holding any door it took to the end, and how far from `c` = 2 m the
/// widest of them went before that.
fn pack_hunt(
    walker: &mut Walker,
    turned: Turned,
    grid: &FacetGrid,
    pack: &mut [(ActorState, DoorStep)],
    wishes: &[MoveInput],
) -> (bool, f32) {
    let (habitus, dt, sp) = (walker.habitus, step_seconds(30), spacing_with(4.0));
    let radius = flush(&habitus);
    let mut crowd = Crowd::new(pack.len(), sp.distance_m);
    let goals: Vec<MorkPosition> = pack
        .iter()
        .map(|(state, _)| turned.position(3.0, state.position.offset[1], turned.metres(&state.position)[1]))
        .collect();
    let (mut through, mut kept, mut widest) = (vec![false; pack.len()], true, 0.0_f32);
    for _ in 0..150 {
        crowd.clear();
        for (id, (state, _)) in (0_u16..).zip(pack.iter()) {
            crowd.join(id, state.position);
        }
        for (i, (state, memory)) in pack.iter_mut().enumerate() {
            let id = u16::try_from(i).expect("a few");
            // Till it has its door a hunter wishes straight on, or one askew would walk by it.
            let wish = if memory.is_holding() { wishes[i] } else { turned.ahead() };
            let push = crowd.push(id, &state.position, &sp);
            let held = memory.is_holding();
            let cells = (&mut walker.cells, grid, push.raw);
            let by = to_a_door_faceted(&habitus, &sp, dt, state, (wish, &goals[i]), memory, cells);
            let velocity = crowd.carried(id, sp.walk_speed, [state.velocity[0], state.velocity[2]]);
            let (input, _) = moved(wish, velocity, push, &sp, by);
            crowd.remember(id, input);
            through[i] |= turned.metres(&state.position)[0] - radius >= 2.0 * VOXEL_METRES - SKIN;
            kept &= !held || memory.is_holding() || through[i];
            *state = walker.step(state, input, grid);
            if !through[i] {
                widest = widest.max((turned.metres(&state.position)[1] - 2.0).abs());
            }
        }
        if through.iter().all(|&through| through) {
            break;
        }
    }
    (kept && through.iter().all(|&through| through), widest)
}

/// A hunter standing with its middle `front - radius` from the near face and `c` along it, on the highest ground under
/// it, holding no door.
fn hunter_on(turned: Turned, height: impl Fn(f32) -> f32, radius: f32, front: f32, c: f32) -> (ActorState, DoorStep) {
    // The highest is at an edge of the body or at the kink of the ground.
    let y = [c - radius, 2.0_f32.clamp(c - radius, c + radius), c + radius].map(height).into_iter().fold(0.0, f32::max);
    let position = turned.position(front - radius, y + SKIN, c);
    (ActorState { position, grounded: true, ..ActorState::default() }, DoorStep::default())
}

/// The memory of a hunter that took the opening two voxels wide at `c` = 2 m from beside it, with nothing overhead.
fn held_beside(walker: &mut Walker, turned: Turned, height: impl Fn(f32) -> f32) -> DoorStep {
    let radius = flush(&walker.habitus);
    let open = lay_across(turned, &height, 3..=4, None);
    let (beside, mut memory) = hunter_on(turned, &height, radius, 0.0, 1.25);
    let goal = turned.position(3.0, beside.position.offset[1], 1.25);
    let (dt, sp) = (step_seconds(30), spacing());
    let cells = (&mut walker.cells, &open, [0.0, 0.0]);
    to_a_door_faceted(&walker.habitus, &sp, dt, &beside, (turned.ahead(), &goal), &mut memory, cells);
    assert!(memory.is_holding(), "{turned:?}: takes no door");
    memory
}

/// A wish `degrees` to one side of straight through.
fn askew(turned: Turned, degrees: f32) -> MoveInput {
    let mut wish = turned.ahead();
    wish.yaw = wish.yaw.wrapping_add(yaw_from_radians(degrees.to_radians()));
    wish
}

/// Two abreast in a gully under a recessed lintel, with room for both only in the middle: each asks for the middle and
/// their push asks them apart.
#[test]
fn faceted_door_two_abreast_are_not_pushed_out_of_its_room() {
    let mut walker = Walker::new();
    let radius = flush(&walker.habitus);
    let gully = |c: f32| raised_for_the_zombie() + 3.281_25 + (c - 2.0).abs();
    // Flush with each jamb, and both already in the room.
    for (turned, apart) in Turned::each().flat_map(|turned| [(turned, 0.5 - radius), (turned, 0.05)]) {
        let grid = lay_across(turned, gully, 3..=4, Some(1));
        let memory = held_beside(&mut walker, turned, gully);
        let mut pack = [2.0 - apart, 2.0 + apart].map(|c| (hunter_on(turned, gully, radius, 0.45, c).0, memory));
        let (came, widest) = pack_hunt(&mut walker, turned, &grid, &mut pack, &[turned.ahead(); 2]);
        let at = pack.map(|(state, _)| turned.metres(&state.position));
        assert!(came, "{turned:?}: at {at:?}");
        // One that has room isn't pushed out of it.
        assert!(apart > 0.05 || widest <= apart + SKIN, "{turned:?}: went {widest} m from the middle");
    }
}

/// Two and three abreast, one behind another and both, over ground that slopes either way along the wall, dips or
/// crests in the opening, with a flush and a recessed lintel.
#[test]
#[allow(clippy::cast_precision_loss)]
fn faceted_door_a_pack_comes_through_together() {
    let mut walker = Walker::new();
    let radius = flush(&walker.habitus);
    let grounds: [fn(f32) -> f32; 4] = [
        |c| raised_for_the_zombie() + 3.281_25 + (c - 2.0).abs(),
        |c| raised_for_the_zombie() + 3.687_5 - 0.5 * (c - 2.0).abs(),
        |c| raised_for_the_zombie() + 3.5 + 0.5 * (c - 2.0),
        |c| raised_for_the_zombie() + 3.5 - 0.5 * (c - 2.0),
    ];
    let mut cases = 0;
    for (which, height) in grounds.into_iter().enumerate() {
        // Every facing over the gully, one over the rest.
        for turned in Turned::each().take(if which == 0 { 8 } else { 1 }) {
            for lintel in [0, 1] {
                let grid = lay_across(turned, height, 3..=4, Some(lintel));
                // Before the wall and as deep as a body not yet under this lintel can be.
                for front in [-0.25, if lintel == 0 { 0.0 } else { 0.45 }] {
                    let flush_apart = 0.5 - radius;
                    let apart = if front > 0.0 { flush_apart } else { 0.4 };
                    let two = [(front, 2.0 - flush_apart), (front, 2.0 + flush_apart)];
                    let three = [(front, 2.0 - apart), (front, 2.0), (front, 2.0 + apart)];
                    let file = [(front, 2.0), (front - 0.4, 2.0)];
                    let wedge = [two[0], two[1], (front - 0.5, 2.0)];
                    for formation in [&two[..], &three, &file, &wedge] {
                        cases += 1;
                        // One already past the near face has its door.
                        let held = held_beside(&mut walker, turned, height);
                        let mut pack: Vec<_> = formation
                            .iter()
                            .map(|&(front, c)| {
                                let (state, none) = hunter_on(turned, height, radius, front, c);
                                (state, if front > 0.0 { held } else { none })
                            })
                            .collect();
                        // Every other pack wishes askew at its door, each the other way from the one before.
                        let wishes: Vec<_> = (0..pack.len())
                            .map(|i| askew(turned, if cases % 2 == 0 { [55.0, -55.0][i % 2] } else { 0.0 }))
                            .collect();
                        let (came, _) = pack_hunt(&mut walker, turned, &grid, &mut pack, &wishes);
                        let at: Vec<_> = pack.iter().map(|(state, _)| turned.metres(&state.position)).collect();
                        assert!(came, "ground {which}, {turned:?}, lintel {lintel}, {formation:?}: at {at:?}");
                    }
                }
            }
        }
    }
    assert_eq!(cases, 176, "cases run");
}

/// A body flush with the uphill jamb has a skin less room than one lined up beside it, and the room's border may lie
/// between the two.
#[test]
fn faceted_door_flush_with_a_jamb_without_room_goes_along() {
    let mut walker = Walker::new();
    let radius = flush(&walker.habitus);
    for (rise, base) in [(511.0 / 512.0, 1639.0 / 512.0), (0.5, 3.45)] {
        for sign in [-1.0, 1.0] {
            let aslant = Aslant { rise, sign, base };
            for turned in Turned::each() {
                let memory = holding(&mut walker, turned, aslant);
                let grid = aslant.lay(turned, Some(1));
                let state = aslant.stand(turned, radius, radius - 0.45, 1.0 - sign * (0.5 - radius));
                let got = hunt(&mut walker, turned, &grid, (state, memory), turned.ahead(), 1.0, |_| ());
                assert!(got.through && got.kept, "{aslant:?}, {turned:?}: kept {}, at {:?}", got.kept, got.at);
            }
        }
    }
}

/// Just inside the wall a hunter that goes along to its place never backs out, whatever it faces.
#[test]
#[allow(clippy::cast_precision_loss)]
fn faceted_door_never_backs_out_of_the_wall() {
    let mut walker = Walker::new();
    let (habitus, radius) = (walker.habitus, flush(&walker.habitus));
    let (dt, sp) = (step_seconds(30), spacing());
    let aslant = Aslant { rise: 1.0, sign: -1.0, base: 3.359_375 };
    for turned in Turned::each() {
        let held = holding(&mut walker, turned, aslant);
        let grid = aslant.lay(turned, Some(1));
        let state = aslant.stand(turned, radius, radius - 0.002_5, 1.1);
        let goal = turned.position(3.0, aslant.height(1.0), 1.1);
        for facing in 0..360 {
            let mut wish = turned.ahead();
            wish.yaw = wish.yaw.wrapping_add(yaw_from_radians((facing as f32).to_radians()));
            let mut memory = held;
            let cells = (&mut walker.cells, &grid, [0.0, 0.0]);
            let by = to_a_door_faceted(&habitus, &sp, dt, &state, (wish, &goal), &mut memory, cells).expect("held");
            let (lane, way) = (by.lane.expect("in the wall"), wish_direction(by.input));
            assert!(way[0] * lane[0] + way[1] * lane[1] >= 0.0, "{turned:?}, facing {facing}: {:?}", by.input);
        }
    }
}

/// In the wall a hunter that goes along to its place is moved towards it and on, whatever it faces and however the pack
/// pushes it: what `moved` gives is rounded to the facing once.
#[test]
#[allow(clippy::cast_precision_loss)]
fn faceted_door_move_in_the_wall_keeps_its_way_in_every_facing() {
    let sp = spacing_with(4.0);
    for (axis, step) in [(0, 1), (0, -1), (2, 1), (2, -1)] {
        // To the place: from the least part to the whole.
        for off in [0.000_1, 10.0, -0.000_1, -10.0] {
            for yaw in 0..=u16::MAX {
                let wish = MoveInput { yaw, forward: FULL_INPUT, ..MoveInput::default() };
                let bound = going_along(axis, step, off, 0.1, wish);
                let lane = bound.lane.expect("in the wall");
                let mut place = [0.0; 2];
                place[1 - axis / 2] = f32::copysign(1.0, off);
                // None, straight on, across both ways, and the most there is, back and away from the place.
                let away = [-(lane[0] + place[0]) * 0.707, -(lane[1] + place[1]) * 0.707];
                for push in [[0.0; 2], lane, [0.6 * place[0], 0.6 * place[1]], [-0.6 * place[0], -0.6 * place[1]], away]
                {
                    let (input, _) = moved(wish, [0.0; 2], bare(push), &sp, Some(bound));
                    let way = wish_direction(input);
                    let along = way[0] * place[0] + way[1] * place[1];
                    let on = way[0] * lane[0] + way[1] * lane[1];
                    assert!(along > 0.0 && on > 0.0, "{axis}, {step}, {off}, yaw {yaw}, push {push:?}: {input:?}");
                }
            }
        }
    }
}

/// Two abreast that wish askew, each in a facing where a move rounded twice lost its way along to the place.
#[test]
fn faceted_door_two_abreast_askew_come_through() {
    let mut walker = Walker::new();
    let radius = flush(&walker.habitus);
    let gully = |c: f32| raised_for_the_zombie() + 1639.0 / 512.0 + (511.0 / 512.0) * (c - 2.0).abs();
    let turned = Turned { axis: 0, step: 1, mirror: 1 };
    let grid = lay_across(turned, gully, 3..=4, Some(1));
    let memory = held_beside(&mut walker, turned, gully);
    let apart = 0.5 - radius;
    let mut pack = [2.0 - apart, 2.0 + apart].map(|c| (hunter_on(turned, gully, radius, 0.5, c).0, memory));
    let wishes = [25_863, 6_905].map(|yaw| MoveInput { yaw, ..turned.ahead() });
    let (came, _) = pack_hunt(&mut walker, turned, &grid, &mut pack, &wishes);
    let at = pack.map(|(state, _)| turned.metres(&state.position));
    assert!(came, "at {at:?}");
}

/// A hunter that stands beside a shut wall looks along it on every third tick, at once when something first stops it,
/// and takes a door that opens there at its next look.
#[test]
fn faceted_door_not_found_is_looked_for_again_on_every_third_tick() {
    use super::door::{JUDGED, LOOK_EVERY};

    let (dt, sp) = (step_seconds(30), spacing());
    let mut walker = Walker::new();
    let (habitus, radius) = (walker.habitus, flush(&walker.habitus));
    let turned = Turned { axis: 0, step: 1, mirror: 1 };
    let aslant = Aslant::all().next().expect("a slope");
    // Under the lintel's lowest there is no way in.
    let (open, shut) = (aslant.lay(turned, None), aslant.lay(turned, Some(-2)));
    let beside = aslant.stand(turned, radius, radius, 0.25);
    let goal = turned.position(3.0, aslant.height(1.0), 0.25);
    let wish = (turned.ahead(), &goal);
    let mut look = |memory: &mut DoorStep, grid: &FacetGrid, state: &ActorState| {
        JUDGED.set(0);
        let by = to_a_door_faceted(&habitus, &sp, dt, state, wish, memory, (&mut walker.cells, grid, [0.0, 0.0]));
        (JUDGED.get() > 0, by.is_some())
    };

    // Nothing stops it out on the field, so it hasn't used up its look when it comes to the wall.
    let mut memory = DoorStep::default();
    let away = aslant.stand(turned, radius, radius + 2.0, 0.25);
    assert_eq!(look(&mut memory, &shut, &away), (false, false), "on the field");
    for tick in 0..3 * LOOK_EVERY {
        assert_eq!(look(&mut memory, &shut, &beside), (tick % LOOK_EVERY == 0, false), "shut, tick {tick}");
    }
    // It has just looked, so the door that opens now is found at the third tick from that look.
    assert_eq!(look(&mut memory, &shut, &beside), (true, false));
    for tick in 1..LOOK_EVERY {
        assert_eq!(look(&mut memory, &open, &beside), (false, false), "open, tick {tick}");
    }
    assert_eq!(look(&mut memory, &open, &beside), (true, true), "the door that opened");
    assert!(memory.is_holding());
    // Held on to, it is judged on every tick.
    assert_eq!(look(&mut memory, &open, &beside), (true, true), "held");
}

/// Whose goal lies on this side of the wall keeps its wish on the ticks between its looks too, so that its pack's push
/// doesn't come and go. Once the goal lies past the wall it takes the door at its next look, and at once if the goal
/// went far or it stood without a wish meanwhile.
#[test]
fn a_hunter_before_a_door_past_its_goal_keeps_its_wish_between_looks() {
    let solid = |[x, y, z]: [i32; 3]| y <= 0 || x == WALL && !(4..6).contains(&z);
    let wish = MoveInput { yaw: 16384, forward: FULL_INPUT, ..MoveInput::default() };
    let (habitus, dt, sp) = (body(), step_seconds(30), spacing());
    let at_wall = standing(10.0 - CLEAR, 2.5);
    // Just before the wall's near face, behind it, and behind it by more than the goal may move, 2 m.
    let [short, past, far] = [9.9, 13.0, 14.0].map(|x| standing(x, 2.5).position);
    let ask = |mem: &mut DoorStep, wish: MoveInput, goal: &MorkPosition| {
        to_a_door(&habitus, &sp, dt, &at_wall, (wish, goal), mem, &Ground(solid))
    };
    let before = Some(Bound::before(wish));
    let mut looked = DoorStep::NONE;
    for tick in 0..7 {
        assert_eq!(ask(&mut looked, wish, &short), before, "tick {tick}");
    }
    // The seventh was a look.
    let mut mem = looked;
    assert_eq!([(); 2].map(|()| ask(&mut mem, wish, &past)), [before; 2], "between looks");
    assert!(ask(&mut mem, wish, &past).is_some() && mem.is_holding(), "takes the door at its next look");
    let mut mem = looked;
    assert!(ask(&mut mem, wish, &far).is_some() && mem.is_holding(), "takes it at once for a goal that went far");
    let mut mem = looked;
    assert_eq!(ask(&mut mem, MoveInput { forward: 0, ..wish }, &past), None, "no wish");
    assert!(ask(&mut mem, wish, &past).is_some() && mem.is_holding(), "takes it at once after standing without a wish");
}
