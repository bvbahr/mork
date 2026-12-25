//! Spacing as a module: what a pack's grid reads and what a push is, with no sim.

use std::cell::Cell;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{MIN_SEPARATION_M, MorkHabitus, SpacingContent};
use mork_core::movement::{
    ActorState, FULL_INPUT, Ladders, MoveInput, SKIN, Solids, step, step_seconds, wish_direction,
};
use mork_core::world::block::Facing;
use mork_core::world::coords::{EDGE, VOXEL_METRES};

use super::{Crowd, Push, Spacing, SpacingTable, joined, moved, to_a_door};
use crate::block::test_shared;
use crate::mobs::yaw_from_radians;

/// The minimum a pack keeps, and how far a push is felt: a minimum and a half.
const MINIMUM_M: f32 = 0.5;
const DISTANCE_M: f32 = 0.75;
const CANDIDATES: u64 = 8;

fn spacing() -> Spacing {
    spacing_with(1.0)
}

fn spacing_with(weight: f32) -> Spacing {
    Spacing::of(
        &SpacingContent {
            separation_m: MINIMUM_M,
            separation_weight: weight,
            separation_candidates: 8, // CANDIDATES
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
        &SpacingContent { separation_m: MINIMUM_M, separation_weight: 1.0, separation_candidates: 1 },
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
        &SpacingContent { separation_m: MIN_SEPARATION_M, separation_weight: 1.0, separation_candidates: 8 },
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
fn a_pursuer_bound_for_a_passage_moves_unpushed_where_it_is_pushed_and_any_other_is_pushed_as_joined_gives() {
    let wish = MoveInput { forward: FULL_INPUT, yaw: 16384, ..MoveInput::default() };
    let push = bare([-0.5, 0.0]);
    let by = MoveInput { strafe: FULL_INPUT, ..wish };
    let four = spacing_with(4.0);
    assert_eq!(
        moved(wish, [0.0, 0.0], push, &four, Some(by)),
        (by, true),
        "bound and pushed: by that alone, and it is counted"
    );
    assert_eq!(
        moved(wish, [0.0, 0.0], Push::default(), &four, Some(by)),
        (wish, false),
        "bound with no one in reach: its wish"
    );
    let pushed = joined(wish, [0.0, 0.0], push, &four);
    assert_ne!(pushed, wish, "the push changes the wish");
    assert_eq!(moved(wish, [0.0, 0.0], push, &four, None), (pushed, false), "not bound: pushed as joined gives");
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
        &SpacingContent { separation_m: MINIMUM_M, separation_weight: 4.0, separation_candidates: 24 },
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
        table.separated(kind, 0, &state, wish, || None)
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
    to_a_door(&habitus, step_seconds(30), &state, wish, AHEAD, &Ground(solid)).is_some()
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
    let goal = toward.map(|part| 10.0 * part);
    to_a_door(&body(), step_seconds(30), state, wish, goal, &Ground(solids)).map(wish_direction)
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
                        to_a_door(&habitus, step_seconds(30), &state, wish, [goal[0], goal[2]], &Ground(solid))
                    };
                    let course =
                        format!("across {across} {sign}, opening {side}, {degrees} degrees, 0.{off} off, {slow}");
                    let short = by(-0.01);
                    assert!(short.is_none_or(|by| by == wish), "{course}, short of the face: {short:?}");
                    let past = by(0.01);
                    let steps = past.is_some_and(|by| by != wish);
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
    let by = to_a_door(&habitus, step_seconds(30), &state, wish, AHEAD, &Ground(solid)).expect("a door in reach");
    assert!(wish_direction(by)[1] < 0.0, "to the lower: {:?}", wish_direction(by));
}

#[test]
fn a_step_to_a_door_keeps_the_facing_of_the_wish() {
    let solid = |[x, y, z]: [i32; 3]| y <= 0 || x == WALL && !(4..6).contains(&z);
    let wish = MoveInput { yaw: 16000, forward: FULL_INPUT, ..MoveInput::default() };
    let state = standing(10.0 - CLEAR, 2.2);
    let by = to_a_door(&body(), step_seconds(30), &state, wish, AHEAD, &Ground(solid)).expect("a door in reach");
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
            let by = to_a_door(&habitus, step_seconds(30), &state, wish, AHEAD, &Ground(solid));
            assert_eq!(by.is_some_and(|by| by != wish), clear == SKIN, "{how}, {clear} m clear: {by:?}");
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
                loop {
                    let [x, z] = voxels_of(&state);
                    let offset = [goal[0] - x, goal[2] - z].map(|part| part * VOXEL_METRES);
                    let yaw = yaw_from_radians(offset[0].atan2(offset[1]));
                    let wish = MoveInput { yaw, forward: FULL_INPUT, ..MoveInput::default() };
                    let Some(by) = to_a_door(&habitus, dt, &state, wish, offset, &Ground(solid)) else { break };
                    let was = short(&state);
                    state = step(&habitus, dt, &state, by, &Ground(solid));
                    ticks += 1;
                    assert!(ticks <= turning || short(&state) < was, "{course}: no gain on tick {ticks}");
                    assert!(ticks < 30, "{course}: never fits");
                }
                // A body 0.7 m wide fits an opening of 1 m within 0.15 m of its middle, 0.3 of a voxel.
                assert!(short(&state).abs() <= 0.3 + 1e-3, "{course}: stopped {} voxels short", short(&state));
            }
        }
    }
}

#[test]
fn the_move_to_a_door_reads_no_more_voxels_than_it_says() {
    // As its comment states, for this body.
    const MOST: u32 = 1_230;
    let reads = Cell::new(0);
    let mut most = 0;
    // Two walls with openings at every place about the walker, and the walker at every part of a voxel.
    for opening in 4..12 {
        for part in 0..10 {
            #[allow(clippy::cast_precision_loss)] // a tenth
            let part = part as f32 / 10.0;
            for period in [3, 4, 6] {
                let solid = |[x, y, z]: [i32; 3]| {
                    reads.set(reads.get() + 1);
                    let open = |column: i32| (column - opening).rem_euclid(period) < 2;
                    y <= 0 || x == WALL && !open(z) || z == WALL && !open(x)
                };
                let state = standing(10.0 - CLEAR, 8.0 + part);
                for state in [state, standing(10.0 - CLEAR, 10.0 - CLEAR - part)] {
                    reads.set(0);
                    let wish = MoveInput { yaw: 8192, forward: FULL_INPUT, ..MoveInput::default() };
                    to_a_door(&body(), step_seconds(30), &state, wish, [10.0, 10.0], &Ground(solid));
                    most = most.max(reads.get());
                }
            }
        }
    }
    println!("most voxels read {most}");
    assert!(most <= MOST, "{most} voxels read, at most {MOST}");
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
