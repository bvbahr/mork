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
    Bound, Crowd, DoorStep, Push, Spacing, SpacingTable, joined, joined_in_lane, moved, to_a_door, to_a_door_faceted,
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
    let at_mouth = Bound { input: by, lane: None };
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
        moved(wish, [0.0, 0.0], Push::default(), &four, Some(Bound { input: wish, lane: None })),
        (wish, false),
        "routed bound with no one in reach: its wish, and not spared"
    );

    // 3. Bound and in the lane: plain push joined along the lane (not wish), and not spared.
    let lane = [1.0, 0.0];
    let in_lane = Bound { input: by, lane: Some(lane) };
    let pushed_bound = joined_in_lane(by, raw, 4.0, lane);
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
        table.separated(kind, 0, &state, wish, |_| None)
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

/// A walker's body, as the tests below take it.
fn body() -> MorkHabitus {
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
    let short_move = table.separated(short_kind, 0, &state, wish, |kind_spacing| {
        short_step =
            to_a_door(&habitus, kind_spacing, dt, &state, (wish, &goal), &mut DoorStep::default(), &Ground(solid));
        short_step
    });
    assert_eq!(short_step, None, "0.5 m reach does not step to a door 0.7 m off");
    assert_eq!(short_move, wish);

    let mut long_step = None;
    let long_move = table.separated(long_kind, 1, &state, wish, |kind_spacing| {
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
            table.separated(kind, id, state, wish, |kind_spacing| {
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
                assert_eq!(joined_in_lane(input, [0.0, 0.0], 4.0, lane), input, "no push keeps input bit for bit");
                assert_eq!(joined_in_lane(input, [1.0, 0.0], 0.0, lane), input, "zero weight keeps input bit for bit");

                for push_step in 0..24_i32 {
                    let rad = (push_step as f32 * 15.0).to_radians();
                    let push = [rad.cos(), rad.sin()];
                    for weight in [0.25_f32, 0.5, 1.0, 4.0, 8.0, 32.0, 64.0] {
                        let out = joined_in_lane(input, push, weight, lane);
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
        assert_eq!(joined_in_lane(input, [0.0, 0.0], 4.0, lane), joined(input, [0.0, 0.0], Push::default(), &four));
        assert_eq!(joined_in_lane(input, [1.0, 0.0], 0.0, lane), joined(input, [0.0, 0.0], bare([1.0, 0.0]), &zero));

        for push_step in 0..24_i32 {
            let rad = (push_step as f32 * 15.0).to_radians();
            let push = [rad.cos(), rad.sin()];
            for weight in [0.25_f32, 0.5, 1.0, 4.0, 8.0, 32.0, 64.0] {
                let in_lane = joined_in_lane(input, push, weight, lane);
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
    let bound = Bound { input: wish, lane: Some(lane) };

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
        let expected = joined_in_lane(wish, main_push, sp.weight, lane);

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
    let out = table.separated(kind, 0, &state, wish, |_| Some(Bound { input: slide, lane: None }));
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
    let in_lane_diag = table.separated(kind, 0, &state, wish, |_| Some(Bound { input: wish, lane: Some(lane) }));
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
    let last_in_lane = table.separated(kind, 0, &state, wish, |_| Some(Bound { input: wish, lane: Some(lane) }));
    assert_eq!(last_in_lane.forward, 64, "held at LEAST_LANE_PACE in lane: {last_in_lane:?}");
    table.gather();
    table.join(kind, 0, &here);
    table.join(kind, 1, &ahead_fellow);
    let first_after_lane = table.separated(kind, 0, &state, wish, |_| None);
    assert!(
        first_after_lane.forward > 0 && first_after_lane.forward < last_in_lane.forward,
        "lane exit damps smoothly from LEAST_LANE_PACE instead of snapping to zero: {first_after_lane:?}"
    );

    // 4. Lane-end handoff with jamb-zeroed cross velocity: with no fellow pushing across on exit (`J_zz = 0`), a
    //    remembered cross move leaves no stale lateral drag on exit.
    table.gather();
    table.join(kind, 0, &here);
    table.join(kind, 1, &at(0.0, 0.25));
    let _ = table.separated(kind, 0, &state, wish, |_| Some(Bound { input: wish, lane: Some(lane) }));
    table.gather();
    table.join(kind, 0, &here);
    let clean_exit = table.separated(kind, 0, &state, wish, |_| None);
    assert_eq!(clean_exit, wish, "no stale lateral drag once cross-pushing fellow is gone: {clean_exit:?}");
}

struct FacetGrid(std::collections::BTreeMap<mork_core::world::ChunkPos, mork_core::movement::facets::ChunkGround>);

impl FacetGrid {
    fn from_depth(depth_fn: impl Fn(i32, i32, i32) -> i16) -> Self {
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
    let mut cells = Cells::new(Limit::walk());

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
        position: MorkPosition { chunk: [0, 0, 0], offset: [4.0 - habitus.radius, 4.0, 4.0] },
        grounded: true,
        ..ActorState::default()
    };
    let goal = MorkPosition { chunk: [0, 0, 0], offset: [7.0, 4.0, 4.0] };
    assert_eq!(
        to_a_door_faceted(&habitus, &sp, dt, &state, (wish, &goal), &mut DoorStep::default(), (&mut cells, &grid)),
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
            (&mut cells, &slope_grid),
        ),
        None,
        "two depth columns under one lintel that do not fit a body together must be refused"
    );
}

#[test]
fn faceted_door_takes_flat_threshold_and_refuses_block_high_sill() {
    use mork_core::movement::facets::{Cells, Limit, Mark};

    let (habitus, dt, sp) = (body(), step_seconds(30), spacing());
    let wish = MoveInput { yaw: 16384, forward: FULL_INPUT, ..MoveInput::default() };
    let mut cells = Cells::new(Limit::walk());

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
            position: MorkPosition { chunk: [0, 0, 0], offset: [4.0 - habitus.radius, feet_y, 4.0] },
            grounded: true,
            ..ActorState::default()
        };
        let bound =
            to_a_door_faceted(&habitus, &sp, dt, &state, (wish, &goal), &mut DoorStep::default(), (&mut cells, &grid));
        let bound = bound.unwrap_or_else(|| panic!("{label}: flat-threshold doorway must be taken"));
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
        position: MorkPosition { chunk: [0, 0, 0], offset: [4.0 - habitus.radius, 3.85, 4.0] },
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
        (&mut cells, &lower_approach),
    )
    .expect("slightly below: flat-threshold doorway must be taken");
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
        position: MorkPosition { chunk: [0, 0, 0], offset: [4.0 - habitus.radius, 4.0, 4.0] },
        grounded: true,
        ..ActorState::default()
    };
    assert_eq!(
        to_a_door_faceted(&habitus, &sp, dt, &at_floor, (wish, &goal), &mut DoorStep::default(), (&mut cells, &grid)),
        None,
        "a sill a block high must stay refused on facets, as on main"
    );
}

#[test]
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
    let mut cells = Cells::new(Limit::walk());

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
    trunk_col.plants[0] = Some(Plant {
        at: [(4.25 * f64::from(2 * Q as i32)).round() as i64, (5.0 * f64::from(2 * Q as i32)).round() as i64],
        height: (4.0 * f64::from(2 * Q as i32)).round() as i64,
        steep: 0,
        kind: 0,
        large: false,
        look: 0,
    });

    let state = ActorState {
        position: MorkPosition { chunk: [0, 0, 0], offset: [4.0 - habitus.radius, 4.0, 4.0] },
        grounded: true,
        ..ActorState::default()
    };
    let goal = MorkPosition { chunk: [0, 0, 0], offset: [7.0, 4.0, 4.0] };

    // Control: open doorway without a trunk is taken.
    let open = PlantedGrid { grid: FacetGrid(grid.0.clone()), rules: rules.clone(), plants: ColumnPlants::EMPTY };
    let taken =
        to_a_door_faceted(&habitus, &sp, dt, &state, (wish, &goal), &mut DoorStep::default(), (&mut cells, &open))
            .expect("open doorway without trunk must be taken");
    assert!(wish_direction(taken.input)[1] > 0.5, "open doorway sidesteps toward +z: {taken:?}");

    // With a standing trunk in the doorway, DoorProbe must refuse the plant-blocked gap.
    let blocked = PlantedGrid { grid, rules: rules.clone(), plants: trunk_col };
    assert_eq!(
        to_a_door_faceted(&habitus, &sp, dt, &state, (wish, &goal), &mut DoorStep::default(), (&mut cells, &blocked)),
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
    let detoured =
        to_a_door_faceted(&habitus, &sp, dt, &state, (wish, &goal), &mut DoorStep::default(), (&mut cells, &mixed))
            .expect("clear second doorway must be chosen when nearer gap is blocked by a trunk");
    assert!(
        wish_direction(detoured.input)[1] < -0.5,
        "must sidestep toward -z clear doorway, not the +z trunk-blocked gap: {detoured:?}"
    );
}
