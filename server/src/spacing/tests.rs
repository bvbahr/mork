//! Spacing as a module: what a pack's grid reads and what a push is, with no sim.

use std::cell::Cell;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{HuntContent, MIN_SEPARATION_M, MorkHabitus, SpacingContent};
use mork_core::movement::{
    ActorState, FULL_INPUT, Ladders, MoveInput, SKIN, Solids, duration_ticks, overlaps_solid, step, step_seconds,
    wish_direction,
};
use mork_core::world::block::Facing;
use mork_core::world::coords::{EDGE, VOXEL_METRES};

use super::{Crowd, DoorStep, Push, Spacing, SpacingTable, joined, moved, to_a_door};
use crate::block::test_shared;
use crate::mobs::{Sample, yaw_from_radians};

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
fn a_pursuer_bound_for_a_passage_moves_by_that_unpushed_and_any_other_is_pushed_as_joined_gives() {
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
        (by, false),
        "bound with no one in reach: by that alone, and not counted"
    );
    assert_eq!(
        moved(wish, [0.0, 0.0], Push::default(), &four, Some(wish)),
        (wish, false),
        "routed bound with no one in reach: its wish, and not counted"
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
    let goal = state.position.moved([AHEAD[0], 0.0, AHEAD[1]]).expect("goal in world");
    to_a_door(&habitus, step_seconds(30), &state, wish, &goal, &mut DoorStep::default(), &Ground(solid)).is_some()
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
    to_a_door(&body(), step_seconds(30), state, wish, &goal, &mut DoorStep::default(), &Ground(solids))
        .map(wish_direction)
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
                            step_seconds(30),
                            &state,
                            wish,
                            &goal_pos,
                            &mut DoorStep::default(),
                            &Ground(solid),
                        )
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
    let goal = state.position.moved([AHEAD[0], 0.0, AHEAD[1]]).expect("goal in world");
    let by = to_a_door(&habitus, step_seconds(30), &state, wish, &goal, &mut DoorStep::default(), &Ground(solid))
        .expect("a door in reach");
    assert!(wish_direction(by)[1] < 0.0, "to the lower: {:?}", wish_direction(by));
}

#[test]
fn a_step_to_a_door_keeps_the_facing_of_the_wish() {
    let solid = |[x, y, z]: [i32; 3]| y <= 0 || x == WALL && !(4..6).contains(&z);
    let wish = MoveInput { yaw: 16000, forward: FULL_INPUT, ..MoveInput::default() };
    let state = standing(10.0 - CLEAR, 2.2);
    let goal = state.position.moved([AHEAD[0], 0.0, AHEAD[1]]).expect("goal in world");
    let by = to_a_door(&body(), step_seconds(30), &state, wish, &goal, &mut DoorStep::default(), &Ground(solid))
        .expect("a door in reach");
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
            let by =
                to_a_door(&habitus, step_seconds(30), &state, wish, &goal, &mut DoorStep::default(), &Ground(solid));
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
                    let Some(by) = to_a_door(&habitus, dt, &state, wish, &goal_pos, &mut door, &Ground(solid)) else {
                        break;
                    };
                    let was = short(&state);
                    state = step(&habitus, dt, &state, by, &Ground(solid));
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
        let input = to_a_door(habitus, dt, &state, wish, &goal_pos, &mut door, &Ground(&solid)).unwrap_or(wish);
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
                            step_seconds(30),
                            &state,
                            wish,
                            &goal,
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
    let first = to_a_door(&habitus, dt, &state, wish, &goal, &mut door, &Ground(wall_only)).expect("begins step");
    state = step(&habitus, dt, &state, first, &Ground(wall_only));
    for _ in 0..60 {
        reads.set(0);
        let Some(by) = to_a_door(&habitus, dt, &state, wish, &goal, &mut door, &Ground(wall_only)) else {
            most_held = most_held.max(reads.get());
            break;
        };
        most_held = most_held.max(reads.get());
        state = step(&habitus, dt, &state, by, &Ground(wall_only));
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
    assert!(to_a_door(&habitus, dt, &start, wish, &goal, &mut held_door, &Ground(overhang)).is_some());
    // Leading edge at 9.02 (in layer 9, body spans layers 7, 8, 9), 5 rows high (risen 0.25 m), 1.49 m past opening.
    reads.set(0);
    let _ = to_a_door(&habitus, dt, &at_risen(8.32, 8.98), wish, &goal, &mut held_door, &Ground(overhang));
    most_held = most_held.max(reads.get());
    assert_eq!(reads.get(), most_held_bound, "worst-case 5-row held tick exercises the exact 120-read ceiling");

    // Past the reach + 1 voxel, or with leading edge behind the layer before the wall: lets go before reading anything.
    for (label, x_vox, z_vox) in [("past reach", 10.0 - CLEAR, 9.02), ("behind pre-wall layer", 8.29, 8.0)] {
        let mut drop_door = DoorStep::NONE;
        assert!(to_a_door(&habitus, dt, &start, wish, &goal, &mut drop_door, &Ground(overhang)).is_some());
        reads.set(0);
        assert!(
            to_a_door(&habitus, dt, &at_risen(x_vox, z_vox), wish, &goal, &mut drop_door, &Ground(overhang)).is_none()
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
                let input = to_a_door(&habitus, dt, &state, wish, &goal, &mut door, &Ground(solid)).unwrap_or(wish);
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
