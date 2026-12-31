//! Herd travel and live-member following tests on small fixed tables and open flat ground.
//!
//! Each test sets every content parameter it depends on and bounds every simulation loop so a
//! broken rule fails immediately rather than hanging.

use std::f64::consts::FRAC_1_SQRT_2;
use std::num::NonZeroU32;
use std::task::Poll;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{HerdContent, HerdSeedPlace, HerdSeedPlacement, ServerLocal, SharedContent, WanderContent};
use mork_core::movement::{ActorState, MorkMovementMode, duration_ticks};
use mork_core::net::MorkLinkStats;
use mork_core::net::trust::Fingerprint;
use mork_core::world::block::MorkBlockTable;
use mork_core::world::coords::{CHUNK_EDGE_METRES, VOXEL_METRES, VoxelPos};
use mork_core::world::worldgen::{MorkSteppedGround, MorkWorldgen, PointReader, plot_building, surface_height};
use mork_test_support::{Scratch, thread_allocations};

use super::travel::{GOAL_DRAW_ATTEMPTS, draw_goal_with, draw_trip, roam_radius_um, step_herd, step_um};
use super::unfold::UnfoldTick;
use super::unfold_tests::{
    build_options, flat_herding_shared, flat_pos, herd_stats, hunter_kind, live_herded_snapshot, move_actor, new_block,
    open_saved, patch_shared_payload, place_seed, poll_gate, spawn_player_at, step_run_tick,
};
use super::{HERD_UNITS_PER_METRE, Herd, HerdId, HerdPos, MAX_WORLD_UM, MIN_WORLD_UM, SearchProgress};
use crate::actors::ActorHandle;
use crate::block::{Block, test_shared};
use crate::gate::Outcome;
use crate::mobs::{HerdAnchor, Tier, WanderParams, WanderPhase, WanderState, WanderStream};
use crate::storage::Cut;

fn steerer_kind(shared: &SharedContent) -> u8 {
    shared.actors().kind_number("mork.test:steerer").expect("steerer")
}

fn step_herds_at(block: &mut Block, tick: u64) -> UnfoldTick {
    block.sim.actors.begin_tick(tick);
    block.sim.step_herds(&block.shared)
}

fn admit_seat(block: &mut Block, tick: &mut u64, seat: usize, tag: u8) -> ActorHandle {
    assert!(block.shared.gates[seat].claim(Fingerprint([tag; 32])));
    *tick += 1;
    step_run_tick(block, *tick);
    assert!(matches!(poll_gate(&block.shared.gates[seat]), Poll::Ready(Outcome::Admitted { .. })));
    block.sim.clients[seat].actor.expect("admitted seat holds an actor")
}

/// Projects `place` onto the flat slab's standing height without converting chunk coordinates
/// through `f32`.
fn flat_at(place: MorkPosition) -> MorkPosition {
    let ref_y = flat_pos(0.0, 0.0);
    MorkPosition {
        chunk: [place.chunk[0], ref_y.chunk[1], place.chunk[2]],
        offset: [place.offset[0], ref_y.offset[1], place.offset[2]],
    }
}

#[allow(clippy::cast_precision_loss, reason = "chunk deltas fit exact f64 across the world")]
fn horizontal_dist_m(a: &MorkPosition, b: &MorkPosition) -> f64 {
    let chunk_m = f64::from(CHUNK_EDGE_METRES);
    let dx = (i64::from(b.chunk[0]) - i64::from(a.chunk[0])) as f64 * chunk_m + f64::from(b.offset[0])
        - f64::from(a.offset[0]);
    let dz = (i64::from(b.chunk[2]) - i64::from(a.chunk[2])) as f64 * chunk_m + f64::from(b.offset[2])
        - f64::from(a.offset[2]);
    (dx * dx + dz * dz).sqrt()
}

/// Perpendicular distance in micrometres from `point` to the straight line through `a` and `b`.
#[allow(clippy::cast_precision_loss, reason = "trip offsets fit f64 with sub-micrometre precision")]
fn line_perp_um(a: HerdPos, b: HerdPos, point: HerdPos) -> f64 {
    let vx = (b.x - a.x) as f64;
    let vz = (b.z - a.z) as f64;
    let len = (vx * vx + vz * vz).sqrt();
    if len == 0.0 {
        return 0.0;
    }
    let px = (point.x - a.x) as f64;
    let pz = (point.z - a.z) as f64;
    (vx * pz - vz * px).abs() / len
}

fn dist_um(a: HerdPos, b: HerdPos) -> f64 {
    #[allow(clippy::cast_precision_loss, reason = "trip offsets fit f64 with sub-micrometre precision")]
    let (dx, dz) = ((b.x - a.x) as f64, (b.z - a.z) as f64);
    (dx * dx + dz * dz).sqrt()
}

fn dist_sq_um(a: HerdPos, b: HerdPos) -> i128 {
    let dx = i128::from(b.x) - i128::from(a.x);
    let dz = i128::from(b.z) - i128::from(a.z);
    dx * dx + dz * dz
}

/// Shared content on the flat slab with explicit wander, herd, and (when kept) sight/hunt
/// settings on `kind_key`, so no test leans on base content defaults.
fn custom_herd_shared(kind_key: &str, wander: WanderContent, herd: HerdContent, strip_hunt: bool) -> SharedContent {
    patch_shared_payload(flat_herding_shared(), 2, |actors| {
        let kind = actors["kinds"][kind_key].as_object_mut().expect("kind object");
        kind.insert(
            "wander".to_owned(),
            serde_json::json!({
                "pace_m_per_s": wander.pace_m_per_s,
                "pause_min_s": wander.pause_min_s,
                "pause_max_s": wander.pause_max_s,
                "radius_m": wander.radius_m,
            }),
        );
        kind.insert(
            "herd".to_owned(),
            serde_json::json!({
                "pace_m_per_s": herd.pace_m_per_s,
                "rest_min_s": herd.rest_min_s,
                "rest_max_s": herd.rest_max_s,
                "roam_radius_m": herd.roam_radius_m,
            }),
        );
        if strip_hunt {
            for key in ["sight", "hunt", "hearing", "spacing", "navigation", "bash"] {
                kind.remove(key);
            }
        } else {
            kind.insert("sight".to_owned(), serde_json::json!({ "range_m": 12.0, "field_of_view_deg": 360.0 }));
            kind.insert(
                "hunt".to_owned(),
                serde_json::json!({ "give_up_s": 2.0, "arrive_m": 0.25, "stuck_m": 0.15, "stuck_s": 0.5 }),
            );
        }
    })
}

fn spawn_herded_mob_at(block: &mut Block, kind: u8, herd_id: HerdId, pos: MorkPosition) -> ActorHandle {
    let state = ActorState {
        changing: 0,
        position: pos,
        velocity: [0.0; 3],
        grounded: true,
        yaw: 0,
        pitch: 0,
        mode: MorkMovementMode::Walk,
        grab_pending: false,
        ladder: None,
    };
    block.sim.register_mob(&block.shared, kind, Some(herd_id), |_, _, _, _| Ok(state)).expect("herded mob slot")
}

fn check_straight_leg(
    secret_seed: u64,
    hunter: u8,
    kind_herd: HerdContent,
    tick_hz: u32,
    offset_um: (i64, i64),
    exact_zero_err: bool,
) {
    let step = step_um(kind_herd.pace_m_per_s, tick_hz);
    let start = HerdPos::from_metres(10, -20);
    let goal = HerdPos { x: start.x + offset_um.0, z: start.z + offset_um.1 };
    let id = HerdId::new(NonZeroU32::new(7).expect("non-zero"));
    let mut h = Herd {
        place: start,
        home: start,
        goal,
        id,
        trips: 1,
        rest_ticks: 0,
        wait_ticks: 0,
        search: SearchProgress::ZERO,
        quiet_ticks: 0,
        folded: 2,
        kind: hunter,
    };
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "short leg tick count fits u32"
    )]
    let expected_ticks = (dist_um(start, goal) / step as f64).ceil() as u32;
    let mut walked = 0_u32;
    let mut finished = false;
    for t in 1..=expected_ticks + 2 {
        let prev = h.place;
        finished = step_herd(&mut h, secret_seed, kind_herd, tick_hz);
        walked = t;
        assert!(h.place.in_world());
        let step_perp = line_perp_um(prev, goal, h.place);
        let trip_perp = line_perp_um(start, goal, h.place);
        if exact_zero_err {
            assert!(step_perp == 0.0 && trip_perp == 0.0, "exact leg strayed at tick {t}");
        } else {
            assert!(step_perp <= 1.0, "step strayed {step_perp} um from ray at tick {t}");
            assert!(trip_perp <= f64::from(t) * FRAC_1_SQRT_2 + 1.0, "trip strayed {trip_perp} um at tick {t}");
        }
        if finished {
            break;
        }
        assert_ne!(h.place, goal, "must not sit on goal while still travelling");
        let step_len = dist_um(prev, h.place);
        #[allow(clippy::cast_precision_loss, reason = "step is 50_000 um")]
        let step_f = step as f64;
        assert!((step_len - step_f).abs() <= 1.5, "step length {step_len} differed from {step_f} at tick {t}");
    }
    assert!(finished, "trip must finish");
    assert_eq!(walked, expected_ticks, "trip must land on goal on the tick its length and pace say");
    assert_eq!(h.place, goal, "herd must land on exact goal");
    let (_, expected_rest) = draw_trip(secret_seed, id, 1, start, kind_herd, tick_hz);
    assert_eq!(h.rest_ticks, expected_rest, "rest after trip must match draw_trip");
}

fn check_forty_trips_and_rests(
    block: &mut Block,
    secret_seed: u64,
    id: HerdId,
    home: HerdPos,
    kind_herd: HerdContent,
    tick_hz: u32,
    tick: &mut u64,
) {
    let (goal1, rest1) = draw_trip(secret_seed, id, 1, home, kind_herd, tick_hz);
    let radius_um = roam_radius_um(kind_herd.roam_radius_m);
    let radius_sq = i128::from(radius_um) * i128::from(radius_um);
    let mut saw_goal_past_roam_from_place = false;
    let mut finished_trips = 0_u64;
    let mut first_rest_verified = false;
    let mut trip_start = home;

    for _ in 0..200_000 {
        let prev = block.sim.herds.as_ref().expect("herds").rows[0];
        *tick += 1;
        step_herds_at(block, *tick);
        let now = block.sim.herds.as_ref().expect("herds").rows[0];
        if prev.rest_ticks == 0 && now.rest_ticks > 0 {
            finished_trips += 1;
            let (expected_goal, expected_rest) = draw_trip(secret_seed, id, now.trips, home, kind_herd, tick_hz);
            assert_eq!(now.place, expected_goal);
            assert_eq!(now.rest_ticks, expected_rest);
            assert!(dist_sq_um(home, expected_goal) <= radius_sq, "goal outside roam_radius_m of home");
            if dist_sq_um(trip_start, expected_goal) > radius_sq {
                saw_goal_past_roam_from_place = true;
            }
            assert_eq!(herd_stats(block).trips_completed, finished_trips);
            assert_eq!(herd_stats(block).travelling, 0);
            if finished_trips == 1 {
                assert_eq!(now.rest_ticks, rest1);
                for r in 0..rest1 {
                    *tick += 1;
                    step_herds_at(block, *tick);
                    assert_eq!(
                        block.sim.herds.as_ref().expect("herds").rows[0].place,
                        goal1,
                        "moved early at rest tick {r} of {rest1}"
                    );
                }
                assert_eq!(block.sim.herds.as_ref().expect("herds").rows[0].trips, 2);
                trip_start = goal1;
                *tick += 1;
                step_herds_at(block, *tick);
                assert_ne!(
                    block.sim.herds.as_ref().expect("herds").rows[0].place,
                    goal1,
                    "must leave goal1 immediately after rest1 ends"
                );
                first_rest_verified = true;
            } else {
                trip_start = now.place;
            }
            if finished_trips >= 40 {
                break;
            }
        }
    }
    assert_eq!(finished_trips, 40, "expected 40 completed trips");
    assert!(first_rest_verified, "first drawn rest duration must be verified");
    assert!(
        saw_goal_past_roam_from_place,
        "at least one trip must exceed roam_radius_m from start place, proving goals centre on home"
    );
    let final_snap = block.shared.stats.snapshot(MorkLinkStats::default(), Vec::new());
    assert!(final_snap.to_string().contains("travelling 0 (40 trips)"), "report missing finished trips:\n{final_snap}");
}

#[test]
fn trip_leaves_when_rest_ends_walks_straight_arrives_on_schedule_and_roams_about_home() {
    let kind_herd = HerdContent { pace_m_per_s: 0.5, rest_min_s: 2.0, rest_max_s: 5.0, roam_radius_m: 80.0 };
    let wander = WanderContent { pace_m_per_s: 0.9, pause_min_s: 1.0, pause_max_s: 2.0, radius_m: 4.0 };
    let shared = custom_herd_shared("mork.test:hunter", wander, kind_herd, false);
    let hunter = hunter_kind(&shared);
    let tick_hz = 10_u32;
    let options = build_options(&shared, |content| {
        content.tick_hz = tick_hz;
    });
    assert_eq!(step_um(kind_herd.pace_m_per_s, tick_hz), 50_000);

    // Pythagorean leg (exact), non-aligned diagonal, and `dist_sq > step^2` with `isqrt == step`
    // (`35_356^2 + 35_356^2 > 50_000^2` while `isqrt == 50_000`, exercising the pullback guard).
    check_straight_leg(options.secret_seed, hunter, kind_herd, tick_hz, (30_000_000, 40_000_000), true);
    check_straight_leg(options.secret_seed, hunter, kind_herd, tick_hz, (37_000_000, 23_000_000), false);
    check_straight_leg(options.secret_seed, hunter, kind_herd, tick_hz, (35_356, 35_356), false);

    let home = HerdPos::from_metres(100, -50);
    let mut block = new_block(&shared, &options, &[place_seed(hunter, 4, 100, -50)]);
    let id = block.sim.herds.as_ref().expect("herds").rows[0].id;
    let initial_rest = block.sim.herds.as_ref().expect("herds").rows[0].rest_ticks;
    assert!(initial_rest >= 20);
    let mut tick = 0_u64;
    for _ in 0..(initial_rest - 1) {
        tick += 1;
        step_herds_at(&mut block, tick);
        let row = block.sim.herds.as_ref().expect("herds").rows[0];
        assert_eq!(row.place, home, "must stand still while resting");
        assert_eq!(row.trips, 0);
        assert_eq!(herd_stats(&block).travelling, 0);
    }
    tick += 1;
    step_herds_at(&mut block, tick);
    let (goal1, _) = draw_trip(options.secret_seed, id, 1, home, kind_herd, tick_hz);
    let row_begin = block.sim.herds.as_ref().expect("herds").rows[0];
    assert_eq!((row_begin.rest_ticks, row_begin.trips, row_begin.goal), (0, 1, goal1));
    let snap_travelling = block.shared.stats.snapshot(MorkLinkStats::default(), Vec::new());
    assert_eq!((snap_travelling.herds.travelling, snap_travelling.herds.trips_completed), (1, 0));
    assert!(
        snap_travelling.to_string().contains("travelling 1 (0 trips)"),
        "report missing travel counts:\n{snap_travelling}"
    );

    tick += 1;
    let allocs_before = thread_allocations();
    step_herds_at(&mut block, tick);
    assert_eq!(thread_allocations(), allocs_before, "travel step must not allocate");
    assert_ne!(block.sim.herds.as_ref().expect("herds").rows[0].place, home, "leaves on tick rest is over");

    check_forty_trips_and_rests(&mut block, options.secret_seed, id, home, kind_herd, tick_hz, &mut tick);
}

#[test]
fn trip_draws_depend_on_seed_herd_and_trip_and_fallback_halves_eighth_attempt() {
    let kind_herd = HerdContent { pace_m_per_s: 0.5, rest_min_s: 300.0, rest_max_s: 900.0, roam_radius_m: 600.0 };
    let home = HerdPos::from_metres(500, -300);
    let id1 = HerdId::new(NonZeroU32::new(1).expect("non-zero"));
    let id2 = HerdId::new(NonZeroU32::new(2).expect("non-zero"));
    let seed_a = 0x1111_2222_3333_4444;
    let seed_b = 0x1111_2222_3333_4445;

    let base = draw_trip(seed_a, id1, 1, home, kind_herd, 30);
    assert_eq!(base, draw_trip(seed_a, id1, 1, home, kind_herd, 30), "identical inputs yield identical draws");
    assert_ne!(draw_trip(seed_b, id1, 1, home, kind_herd, 30).0, base.0, "another seed gives another goal");
    assert_ne!(draw_trip(seed_a, id2, 1, home, kind_herd, 30).0, base.0, "another herd gives another goal");
    assert_ne!(draw_trip(seed_a, id1, 2, home, kind_herd, 30).0, base.0, "another trip gives another goal");

    // 8 square-corner misses stop at exactly 8 pairs and return half of the 8th offset.
    let radius_um = 100_000_000_i64;
    let mut calls = 0_usize;
    let fallback = draw_goal_with(home, radius_um, |span| {
        calls += 1;
        if calls == 2 * GOAL_DRAW_ATTEMPTS - 1 { span - 1 } else { 0 }
    });
    assert_eq!(calls, 2 * GOAL_DRAW_ATTEMPTS, "fallback must bound sampling to {GOAL_DRAW_ATTEMPTS} pairs");
    assert_eq!(
        fallback,
        HerdPos { x: home.x + radius_um / 2, z: home.z - radius_um / 2 },
        "fallback must halve the final drawn offset"
    );
    assert!(dist_sq_um(home, fallback) <= i128::from(radius_um) * i128::from(radius_um));

    // When the 8th attempt lands inside the circle, it is accepted unhalved.
    let mut hit_calls = 0_usize;
    let hit_eighth = draw_goal_with(home, radius_um, |span| {
        hit_calls += 1;
        if hit_calls > 2 * (GOAL_DRAW_ATTEMPTS - 1) {
            u64::try_from(radius_um + 10_000_000).expect("positive")
        } else {
            span - 1
        }
    });
    assert_eq!(hit_calls, 2 * GOAL_DRAW_ATTEMPTS);
    assert_eq!(hit_eighth, HerdPos { x: home.x + 10_000_000, z: home.z + 10_000_000 });

    // Home on the world boundary always yields in-world goals within roam_radius_m.
    let corner = HerdPos { x: MIN_WORLD_UM, z: MAX_WORLD_UM - 1 };
    let max_sq = i128::from(roam_radius_um(kind_herd.roam_radius_m)).pow(2);
    for trip in 1..=100_u32 {
        let (goal, _) = draw_trip(seed_a, id1, trip, corner, kind_herd, 30);
        assert!(goal.in_world(), "trip {trip} goal {goal:?} left world");
        assert!(dist_sq_um(corner, goal) <= max_sq, "trip {trip} goal exceeded roam_radius_m");
    }
    let forced_corner = draw_goal_with(corner, radius_um, |_| 0);
    assert!(forced_corner.in_world(), "forced corner fallback must lie in world");
    assert!(dist_sq_um(corner, forced_corner) <= i128::from(radius_um) * i128::from(radius_um));
}

fn check_restarts_mid_trip_and_mid_rest(wander: WanderContent, tick_hz: u32) {
    let short_herd = HerdContent { pace_m_per_s: 1.0, rest_min_s: 3.0, rest_max_s: 6.0, roam_radius_m: 40.0 };
    let short_shared = custom_herd_shared("mork.test:hunter", wander, short_herd, false);
    let short_hunter = hunter_kind(&short_shared);
    let short_opts = build_options(&short_shared, |content| {
        content.tick_hz = tick_hz;
    });
    let one_seed = [place_seed(short_hunter, 4, 200, -100)];
    let mut continuous = new_block(&short_shared, &short_opts, &one_seed);
    let (id, home) = {
        let h = continuous.sim.herds.as_ref().expect("herds").rows[0];
        (h.id, h.home)
    };
    let mut history = Vec::new();
    let mut mid_trip_tick = None;
    let mut full_rest = None;
    let mut mid_rest_tick = None;
    for t in 1..=1_500_u64 {
        step_herds_at(&mut continuous, t);
        let row = continuous.sim.herds.as_ref().expect("herds").rows[0];
        if mid_trip_tick.is_none()
            && row.trips == 1
            && row.rest_ticks == 0
            && row.place != row.home
            && row.place != row.goal
        {
            mid_trip_tick = Some(t);
        }
        if mid_trip_tick.is_some() && row.trips == 1 && row.rest_ticks > 0 {
            let drawn = *full_rest.get_or_insert(row.rest_ticks);
            if mid_rest_tick.is_none() && row.rest_ticks == drawn / 2 {
                mid_rest_tick = Some(t);
            }
        }
        history.push((row.place, row.goal, row.trips, row.rest_ticks));
        if mid_rest_tick.is_some() && row.trips >= 2 && row.rest_ticks > 0 {
            break;
        }
    }
    let t_trip = mid_trip_tick.expect("found mid-trip tick");
    let t_rest = mid_rest_tick.expect("found mid-rest tick");
    let (_, drawn_rest) = draw_trip(short_opts.secret_seed, id, 1, home, short_herd, tick_hz);
    assert_eq!(full_rest, Some(drawn_rest), "trip-1 arrival must start with the full drawn rest");
    let rest_at_cut = history[usize::try_from(t_rest - 1).expect("fits")].3;
    assert!(
        rest_at_cut > 0 && rest_at_cut < drawn_rest,
        "mid-rest save must be partway through rest: {rest_at_cut} left of {drawn_rest}"
    );
    let total_ticks = u64::try_from(history.len()).expect("fits");

    let dir = Scratch::new("herd-travel-restarts");
    let (mut file, mut restarted) = open_saved(dir.path(), &short_shared, &short_opts, &one_seed);
    for t in 1..=total_ticks {
        step_herds_at(&mut restarted, t);
        let row = restarted.sim.herds.as_ref().expect("herds").rows[0];
        let idx = usize::try_from(t - 1).expect("fits");
        assert_eq!(
            (row.place, row.goal, row.trips, row.rest_ticks),
            history[idx],
            "restarted run diverged at tick {t}"
        );
        if t == t_trip || t == t_rest {
            restarted.sim.capture(&mut file, t, Cut::default());
            file.publish().expect("publish");
            drop((file, restarted));
            let reopened = open_saved(dir.path(), &short_shared, &short_opts, &[]);
            assert!(!reopened.0.created);
            (file, restarted) = reopened;
        }
    }
    assert!(herd_stats(&restarted).trips_completed >= 1, "post-restart trips must still count");
}

#[test]
fn empty_server_hour_matches_distant_player_and_restarts_mid_trip_and_mid_rest() {
    let kind_herd = HerdContent { pace_m_per_s: 0.5, rest_min_s: 30.0, rest_max_s: 60.0, roam_radius_m: 150.0 };
    let wander = WanderContent { pace_m_per_s: 0.9, pause_min_s: 1.0, pause_max_s: 2.0, radius_m: 4.0 };
    let shared = custom_herd_shared("mork.test:hunter", wander, kind_herd, false);
    let hunter = hunter_kind(&shared);
    let tick_hz = 10_u32;
    let options = build_options(&shared, |content| {
        content.tick_hz = tick_hz;
    });
    let seeds =
        [place_seed(hunter, 6, 2_000, 0), place_seed(hunter, 6, 2_200, 200), place_seed(hunter, 6, 2_400, -200)];

    let mut empty = new_block(&shared, &options, &seeds);
    let mut distant = new_block(&shared, &options, &seeds);
    spawn_player_at(&mut distant, flat_pos(0.0, 0.0));
    let mut all_out = new_block(&shared, &options, &[seeds[0]]);
    let id0 = all_out.sim.herds.as_ref().expect("herds").rows[0].id;
    all_out.sim.herds.as_mut().expect("herds").rows[0].folded = 0;
    spawn_herded_mob_at(&mut all_out, hunter, id0, flat_pos(0.0, 0.0));
    spawn_player_at(&mut all_out, flat_pos(0.0, 0.0));

    let hour_ticks = u64::from(tick_hz) * 3_600;
    for tick in 1..=hour_ticks {
        step_run_tick(&mut empty, tick);
        step_run_tick(&mut distant, tick);
        step_herds_at(&mut all_out, tick);
    }
    let empty_rows = &empty.sim.herds.as_ref().expect("herds").rows;
    let distant_rows = &distant.sim.herds.as_ref().expect("herds").rows;
    assert_eq!(empty_rows, distant_rows, "empty server must move herds identically to distant player");
    assert_eq!(herd_stats(&empty).trips_completed, herd_stats(&distant).trips_completed);
    assert!(herd_stats(&empty).trips_completed >= 15, "herds must complete multiple trips in an hour");
    for row in empty_rows {
        assert!(row.trips >= 5, "each herd must advance several trips in an hour");
    }
    let out_row = all_out.sim.herds.as_ref().expect("herds").rows[0];
    assert_eq!(out_row.folded, 0);
    assert_eq!(
        (out_row.place, out_row.goal, out_row.trips, out_row.rest_ticks),
        (empty_rows[0].place, empty_rows[0].goal, empty_rows[0].trips, empty_rows[0].rest_ticks),
        "herd with all members out must travel identically"
    );

    check_restarts_mid_trip_and_mid_rest(wander, tick_hz);
}

#[test]
fn skipped_clock_ticks_match_contiguous_with_two_trips_ending_on_one_tick() {
    let kind_herd = HerdContent { pace_m_per_s: 0.5, rest_min_s: 2.0, rest_max_s: 5.0, roam_radius_m: 60.0 };
    let wander = WanderContent { pace_m_per_s: 0.9, pause_min_s: 1.0, pause_max_s: 2.0, radius_m: 4.0 };
    let shared = custom_herd_shared("mork.test:hunter", wander, kind_herd, false);
    let hunter = hunter_kind(&shared);
    let tick_hz = 10_u32;
    let seeds = [place_seed(hunter, 3, 120, 0), place_seed(hunter, 3, 120, 80)];

    let run = |ticks: &[u64]| {
        let options = build_options(&shared, |content| {
            content.tick_hz = tick_hz;
            content.world.herds.as_mut().expect("herds").fold_after_s = 2;
        });
        let mut block = new_block(&shared, &options, &seeds);
        // Set both herds on exact 10 m legs (200 ticks at 0.05 m/tick) so both finish trip 1 on
        // step 200.
        {
            let rows = &mut block.sim.herds.as_mut().expect("herds").rows;
            rows[0].rest_ticks = 0;
            rows[0].trips = 1;
            rows[0].goal = HerdPos::from_metres(130, 0);
            rows[1].rest_ticks = 0;
            rows[1].trips = 1;
            rows[1].goal = HerdPos::from_metres(130, 80);
        }
        let player = spawn_player_at(&mut block, flat_pos(0.0, 0.0));
        let mut log = Vec::with_capacity(ticks.len());
        let mut ended_at_200 = 0_u64;
        for (step_idx, &tick) in ticks.iter().enumerate() {
            if step_idx == 10 {
                move_actor(&mut block, player, flat_pos(-200.0, 0.0));
            }
            let before_trips = herd_stats(&block).trips_completed;
            let out = step_herds_at(&mut block, tick);
            let after_trips = herd_stats(&block).trips_completed;
            if step_idx + 1 == 200 {
                ended_at_200 = after_trips - before_trips;
            }
            log.push((
                step_idx,
                out,
                block.sim.herds.as_ref().expect("herds").rows.clone(),
                live_herded_snapshot(&block),
            ));
        }
        (log, ended_at_200, herd_stats(&block))
    };

    let steps = 280_u64;
    let contiguous: Vec<u64> = (1..=steps).collect();
    let skipped: Vec<u64> = (1..=steps).map(|i| i * u64::from(tick_hz)).collect();
    let (log_a, ended_a, stats_a) = run(&contiguous);
    let (log_b, ended_b, stats_b) = run(&skipped);

    assert_eq!((ended_a, ended_b), (2, 2), "both herds must finish their trips on step 200");
    assert_eq!(log_a, log_b, "skipped clock ticks must match contiguous ticks identically");
    assert_eq!(stats_a, stats_b);

    let options = build_options(&shared, |c| c.tick_hz = tick_hz);
    for row in &log_a[199].2 {
        let (_, expected_rest) = draw_trip(options.secret_seed, row.id, 1, row.home, kind_herd, tick_hz);
        assert_eq!(row.rest_ticks, expected_rest, "herd {} rest must come from its own stream", row.id.get());
    }
    assert!(log_a.last().expect("final").2.iter().all(|h| h.trips >= 2));
}

fn standing_player_options(shared: &SharedContent, tick_hz: u32) -> crate::ServerOptions {
    build_options(shared, |content| {
        content.tick_hz = tick_hz;
        content.capacity.players = 1;
        content.capacity.loads_in_flight = 64;
        content.world.chunk_loads_per_tick = 64;
        content.players.spawn_x = -180; // -90 m east
        content.players.spawn_z = 0;
        content.world.view_distance.horizontal_m = 24;
        content.world.sim_reach.horizontal_m = 24;
        content.world.interest.horizontal_m = 40;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.near_radius_m = 6;
        herds.wide_radius_m = 16;
        herds.unfold_margin_m = 24; // unfold reach = 64 m
        herds.fold_margin_m = 48; // fold reach = 88 m
        herds.join_radius_m = 24;
        herds.widen_after_s = 5;
        herds.fold_after_s = 4;
        herds.edited_margin_m = 0;
    })
}

#[test]
fn standing_player_is_passed_repeatedly_with_no_accumulation_or_lost_lines() {
    let kind_herd = HerdContent { pace_m_per_s: 1.5, rest_min_s: 5.0, rest_max_s: 8.0, roam_radius_m: 150.0 };
    let wander = WanderContent { pace_m_per_s: 2.8, pause_min_s: 0.2, pause_max_s: 0.4, radius_m: 6.0 };
    let shared = custom_herd_shared("mork.test:steerer", wander, kind_herd, true);
    let kind = steerer_kind(&shared);
    let tick_hz = 10_u32;
    let count = 8_u32;

    let options = standing_player_options(&shared, tick_hz);
    let herds_cfg = options.content.world.herds.expect("herds");
    let unfold_reach_m = f64::from(options.content.world.interest.horizontal_m + herds_cfg.unfold_margin_m);
    let fold_reach_m = f64::from(options.content.world.interest.horizontal_m + herds_cfg.fold_margin_m);
    // Past fold_reach plus the milling ring so no member milling beside the herd can stay inside fold reach.
    let clear_reach_m = fold_reach_m + f64::from(herds_cfg.near_radius_m) + f64::from(wander.radius_m);
    let habitus_table = shared.actors().habitus_table();
    let habitus = habitus_table.of(kind).expect("habitus");
    let leg_m = f64::from(wander.goal_radius_m(habitus, tick_hz));
    let step_pace = f64::from(wander.effective_pace_m_per_s(habitus));
    let net_pace = leg_m / (leg_m / step_pace + f64::from(wander.pause_max_s) + 1.0 / f64::from(tick_hz));
    // Way out of folding reach at members' worst-pause net pace, plus fold_after_s and 1 s for the look.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "bounded positive departure ticks")]
    let leave_ticks =
        ((fold_reach_m / net_pace + f64::from(herds_cfg.fold_after_s) + 1.0) * f64::from(tick_hz)).ceil() as u64;

    let mut block = new_block(&shared, &options, &[place_seed(kind, count, 0, 0)]);
    let mut tick = 0_u64;
    let player = admit_seat(&mut block, &mut tick, 0, 1);
    let player_pos = block.sim.actors.get(player).expect("player").state.position;
    let chebyshev_m = |h: &Herd| {
        let [dx, _, dz] = player_pos.to(&h.place.to_position());
        f64::from(dx.abs()).max(f64::from(dz.abs()))
    };

    let mut had_live = false;
    let mut away_ticks = 0_u64;
    let mut judged_departures = 0_u32;
    let mut rested_beside_with_all_live = false;
    for _ in 0..35_000 {
        tick += 1;
        step_run_tick(&mut block, tick);
        let herds = block.sim.herds.as_ref().expect("herds");
        let folded = herds.folded_total();
        let live = block.sim.mobs.live_herded();
        assert_eq!(folded + live, count, "conservation broken at tick {tick}: folded={folded}, live={live}");
        for (_, mob) in block.sim.mobs.iter() {
            if let Some(hid) = mob.herd {
                assert!(herds.get(hid).is_some(), "herd line {} vanished while live members exist", hid.get());
            }
        }
        if live == count {
            assert!(herds.rows.iter().any(|h| h.folded == 0), "line with all members live must stay in table");
            if herds.rows.iter().any(|h| h.rest_ticks > 0 && chebyshev_m(h) <= unfold_reach_m) {
                rested_beside_with_all_live = true;
            }
        }
        if herds.rows.iter().all(|h| chebyshev_m(h) > clear_reach_m) {
            if had_live {
                away_ticks += 1;
                if away_ticks >= leave_ticks {
                    assert_eq!(
                        live,
                        0,
                        "departure {} left {live} live zombies {away_ticks} ticks past fold reach (tick {tick})",
                        judged_departures + 1
                    );
                    judged_departures += 1;
                    had_live = false;
                    if judged_departures >= 3 && rested_beside_with_all_live {
                        break;
                    }
                }
            } else {
                assert_eq!(live, 0, "unexpected live zombies while herd is clear at tick {tick}");
            }
        } else {
            away_ticks = 0;
            if live > 0 {
                had_live = true;
            }
        }
    }
    assert!(judged_departures >= 3, "expected at least 3 judged departures, saw {judged_departures}");
    assert!(rested_beside_with_all_live, "herd should rest beside the standing player with all members live");
    assert_eq!(block.sim.mobs.live_herded(), 0, "live count must return to 0 after leaving");
}

/// Spawns 8 members of `herd_id` around `(-70, 0)` and, when `near_tier`, admits a player and
/// waits until residency promotes all 8 to `Tier::Full`.
fn setup_follow_trip(
    block: &mut Block,
    kind: u8,
    herd_id: HerdId,
    near_tier: bool,
    tick: &mut u64,
) -> (Option<ActorHandle>, Vec<ActorHandle>) {
    let offsets =
        [(-3.0_f32, -2.0_f32), (-1.0, 2.5), (1.5, -3.0), (3.0, 1.0), (-2.0, 0.5), (0.0, -1.5), (2.5, 2.0), (-0.5, 3.0)];
    let mob_handles: Vec<ActorHandle> =
        offsets.iter().map(|&(ox, oz)| spawn_herded_mob_at(block, kind, herd_id, flat_pos(-70.0 + ox, oz))).collect();
    let player = near_tier.then(|| admit_seat(block, tick, 0, 2));
    if near_tier {
        for _ in 0..80 {
            *tick += 1;
            step_run_tick(block, *tick);
            if mob_handles.iter().all(|&h| block.sim.mobs.get(h).expect("mob").tier == Tier::Full) {
                break;
            }
        }
        assert!(
            mob_handles.iter().all(|&h| block.sim.mobs.get(h).expect("mob").tier == Tier::Full),
            "all near mobs must reach Tier::Full before the trip starts"
        );
    }
    (player, mob_handles)
}

/// Runs one full 140 m open-ground trip plus `rest_min_s` (300 s) at base-game numbers, asserting
/// all 8 live members stay within `join_radius_m` on every tick and within `near_radius_m + leg`
/// once `rest_min_s` elapses.
fn check_base_numbers_follow(near_tier: bool) {
    let kind_herd = HerdContent { pace_m_per_s: 0.5, rest_min_s: 300.0, rest_max_s: 900.0, roam_radius_m: 600.0 };
    let wander = WanderContent { pace_m_per_s: 0.9, pause_min_s: 2.5, pause_max_s: 5.5, radius_m: 6.0 };
    let shared = custom_herd_shared("mork.test:steerer", wander, kind_herd, true);
    let kind = steerer_kind(&shared);
    let tick_hz = 30_u32;

    let options = build_options(&shared, |content| {
        content.tick_hz = tick_hz;
        content.capacity.players = 1;
        content.capacity.loads_in_flight = 256;
        content.world.chunk_loads_per_tick = 256;
        content.players.spawn_x = -140; // -70 m east
        content.players.spawn_z = 0;
        let reach = if near_tier { 64 } else { 16 };
        content.world.view_distance.horizontal_m = reach;
        content.world.sim_reach.horizontal_m = reach;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.near_radius_m = 8;
        herds.join_radius_m = 64;
        herds.fold_after_s = 3_600;
    });
    let mut block = new_block(&shared, &options, &[place_seed(kind, 1, -70, 0)]);
    let herd_id = block.sim.herds.as_ref().expect("herds").rows[0].id;
    {
        let row = &mut block.sim.herds.as_mut().expect("herds").rows[0];
        row.folded = 0;
        row.home = HerdPos::from_metres(0, 0);
    }

    let mut tick = 0_u64;
    let (player, mob_handles) = setup_follow_trip(&mut block, kind, herd_id, near_tier, &mut tick);

    let goal = HerdPos::from_metres(70, 0);
    {
        let row = &mut block.sim.herds.as_mut().expect("herds").rows[0];
        row.place = HerdPos::from_metres(-70, 0);
        row.goal = goal;
        row.trips = 1;
        row.rest_ticks = 0;
    }

    let herds_cfg = options.content.world.herds.expect("herds");
    let join_bound_m = f64::from(herds_cfg.join_radius_m);
    let habitus_table = shared.actors().habitus_table();
    let habitus = habitus_table.of(kind).expect("habitus");
    let rest_bound_m = f64::from(herds_cfg.near_radius_m) + f64::from(wander.goal_radius_m(habitus, tick_hz));
    let rest_min_ticks = duration_ticks(kind_herd.rest_min_s, tick_hz);
    let tier_name = if near_tier { "near (Tier::Full)" } else { "far (Tier::Standing)" };
    let mut max_trip_dist = 0.0_f64;
    let mut arrived = false;
    let mut rested = 0_u64;

    for _ in 0..40_000 {
        if let Some(p) = player {
            let place = block.sim.herds.as_ref().expect("herds").rows[0].place.to_position();
            let actor = block.sim.actors.get_mut(p).expect("player");
            actor.state.position = flat_at(place);
            actor.state.velocity = [0.0; 3];
            actor.state.grounded = true;
        }
        tick += 1;
        step_run_tick(&mut block, tick);
        let row = block.sim.herds.as_ref().expect("herds").rows[0];
        let place = row.place.to_position();
        for &h in &mob_handles {
            let mob = block.sim.mobs.get(h).expect("mob stays live");
            if near_tier {
                assert_eq!(mob.tier, Tier::Full, "near mob left Tier::Full at tick {tick}");
            } else {
                assert!(matches!(mob.tier, Tier::Standing { .. }), "far mob left reduced tier at tick {tick}");
            }
            let pos = block.sim.actors.get(h).expect("actor").state.position;
            let dist = horizontal_dist_m(&pos, &place);
            max_trip_dist = max_trip_dist.max(dist);
            assert!(
                dist <= join_bound_m,
                "{tier_name}: mob drifted {dist:.2} m > join_radius_m ({join_bound_m} m) at tick {tick}"
            );
        }
        if !arrived && row.place == goal && row.rest_ticks > 0 {
            arrived = true;
        } else if arrived {
            rested += 1;
            if rested >= rest_min_ticks {
                break;
            }
        }
    }
    assert!(arrived && rested == rest_min_ticks, "{tier_name}: herd must complete trip and rest_min_s");

    let final_place = block.sim.herds.as_ref().expect("herds").rows[0].place.to_position();
    for &h in &mob_handles {
        let pos = block.sim.actors.get(h).expect("actor").state.position;
        let dist = horizontal_dist_m(&pos, &final_place);
        assert!(
            dist <= rest_bound_m,
            "{tier_name}: after rest_min_s mob was {dist:.2} m > near_radius_m + leg ({rest_bound_m:.2} m) \
             (max during trip {max_trip_dist:.2} m)"
        );
    }
}

#[test]
fn live_members_keep_up_at_base_numbers_for_near_and_far_mobs() {
    check_base_numbers_follow(true);
    check_base_numbers_follow(false);
}

#[test]
fn hunter_turns_back_to_herd_after_giving_up_chase() {
    let kind_herd = HerdContent { pace_m_per_s: 0.5, rest_min_s: 300.0, rest_max_s: 900.0, roam_radius_m: 150.0 };
    let wander = WanderContent { pace_m_per_s: 1.5, pause_min_s: 0.5, pause_max_s: 1.0, radius_m: 5.0 };
    let shared = custom_herd_shared("mork.test:hunter", wander, kind_herd, false);
    let hunter = hunter_kind(&shared);
    let tick_hz = 10_u32;

    let options = build_options(&shared, |content| {
        content.tick_hz = tick_hz;
        content.capacity.players = 1;
        content.capacity.loads_in_flight = 128;
        content.world.chunk_loads_per_tick = 128;
        content.players.spawn_x = -60; // -30 m east
        content.players.spawn_z = 0;
        content.world.view_distance.horizontal_m = 48;
        content.world.sim_reach.horizontal_m = 48;
        content.world.herds.as_mut().expect("herds").near_radius_m = 8;
    });
    let mut block = new_block(&shared, &options, &[place_seed(hunter, 1, -40, 0)]);
    let herd_id = block.sim.herds.as_ref().expect("herds").rows[0].id;
    let herd_pos = block.sim.herds.as_ref().expect("herds").rows[0].place.to_position();
    block.sim.herds.as_mut().expect("herds").rows[0].folded = 0;
    let mob = spawn_herded_mob_at(&mut block, hunter, herd_id, flat_pos(-36.0, 0.0));

    let mut tick = 0_u64;
    let player = admit_seat(&mut block, &mut tick, 0, 3);
    for _ in 0..60 {
        tick += 1;
        step_run_tick(&mut block, tick);
        if block.sim.mobs.get(mob).expect("mob").tier == Tier::Full
            && block.sim.mobs.get(mob).expect("mob").target().is_some()
        {
            break;
        }
    }
    assert!(block.sim.mobs.get(mob).expect("mob").target().is_some(), "hunter must spot and chase player");
    lure_east(&mut block, player, mob, &herd_pos, 30.0, 300, &mut tick);
    let chased_pos = block.sim.actors.get(mob).expect("mob").state.position;

    // Break sight (30 m north, > 12 m sight range) while keeping residency over the return path.
    let p_actor = block.sim.actors.get_mut(player).expect("player");
    p_actor.state.position = chased_pos.moved([0.0, 0.0, 30.0]).expect("in world");
    p_actor.state.velocity = [0.0; 3];
    p_actor.state.grounded = true;

    let mut gave_up = false;
    for _ in 0..60 {
        tick += 1;
        step_run_tick(&mut block, tick);
        if block.sim.mobs.get(mob).expect("mob").target().is_none() {
            gave_up = true;
            break;
        }
    }
    assert!(gave_up, "hunter must give up after give_up_s without seeing the player");
    let home_at_give_up = block.sim.mobs.get(mob).expect("mob").wander.expect("wander").home;
    assert!(
        horizontal_dist_m(&home_at_give_up, &herd_pos) >= 25.0,
        "reset_at must anchor wander home where the mob gave up"
    );

    let mut returned = false;
    for _ in 0..800 {
        let mob_pos = block.sim.actors.get(mob).expect("mob").state.position;
        if horizontal_dist_m(&mob_pos, &herd_pos) <= 8.0 {
            returned = true;
            break;
        }
        let p_actor = block.sim.actors.get_mut(player).expect("player");
        p_actor.state.position = mob_pos.moved([0.0, 0.0, 30.0]).expect("in world");
        p_actor.state.velocity = [0.0; 3];
        p_actor.state.grounded = true;
        tick += 1;
        step_run_tick(&mut block, tick);
    }
    let final_dist = horizontal_dist_m(&block.sim.actors.get(mob).expect("mob").state.position, &herd_pos);
    assert!(returned, "hunter must return to its herd after giving up (ended {final_dist:.1} m away)");
}

fn flat_unherded_shared(wander: WanderContent) -> SharedContent {
    patch_shared_payload(
        &patch_shared_payload(test_shared(), 1, |worldgen| {
            worldgen.as_object_mut().expect("worldgen").insert(
                "stepped".to_owned(),
                serde_json::json!({
                    "x": 0, "z": 0, "reach": 512, "floor": 200, "tile": 4,
                    "flat_x": 0, "flat_z": 0, "flat_reach": 512,
                }),
            );
        }),
        2,
        |actors| {
            let kind = actors["kinds"]["mork.test:hunter"].as_object_mut().expect("hunter");
            kind.insert(
                "wander".to_owned(),
                serde_json::json!({
                    "pace_m_per_s": wander.pace_m_per_s,
                    "pause_min_s": wander.pause_min_s,
                    "pause_max_s": wander.pause_max_s,
                    "radius_m": wander.radius_m,
                }),
            );
            kind.remove("sight");
            kind.remove("hunt");
        },
    )
}

fn check_unherded_parity(shared_h: &SharedContent, shared_no_herd: &SharedContent, tick_hz: u32, near_tier: bool) {
    let hunter_h = hunter_kind(shared_h);
    let hunter_plain = hunter_kind(shared_no_herd);
    assert_eq!(hunter_h, hunter_plain);

    let opts_herds = build_options(shared_h, |content| {
        content.tick_hz = tick_hz;
        content.capacity.players = 1;
        content.capacity.loads_in_flight = 64;
        content.world.chunk_loads_per_tick = 64;
        content.world.view_distance.horizontal_m = 24;
        content.world.sim_reach.horizontal_m = 24;
        content.world.herds.as_mut().expect("herds").fold_after_s = 3_600;
    });
    let opts_plain = build_options(shared_no_herd, |content| {
        content.tick_hz = tick_hz;
        content.capacity.players = 1;
        content.capacity.loads_in_flight = 64;
        content.world.chunk_loads_per_tick = 64;
        content.world.herds = None;
        content.world.view_distance.horizontal_m = 24;
        content.world.sim_reach.horizontal_m = 24;
    });

    // Place two active herds far past unfold reach so they travel throughout without unfolding
    // into slots ahead of `mob_a`.
    let seeds = [place_seed(hunter_h, 2, 300, 0), place_seed(hunter_h, 2, -300, 0)];
    let mut with_herds = new_block(shared_h, &opts_herds, &seeds);
    let mut without_herds = new_block(shared_no_herd, &opts_plain, &[]);
    assert!(with_herds.sim.herds.is_some() && without_herds.sim.herds.is_none());

    let mut tick_a = 0_u64;
    let mut tick_b = 0_u64;
    if near_tier {
        let _ = admit_seat(&mut with_herds, &mut tick_a, 0, 4);
        let _ = admit_seat(&mut without_herds, &mut tick_b, 0, 4);
    }
    let state0 = ActorState {
        changing: 0,
        position: flat_pos(2.0, 2.0),
        velocity: [0.0; 3],
        grounded: true,
        yaw: 0,
        pitch: 0,
        mode: MorkMovementMode::Walk,
        grab_pending: false,
        ladder: None,
    };
    let mob_a =
        with_herds.sim.register_mob(&with_herds.shared, hunter_h, None, |_, _, _, _| Ok(state0)).expect("mob a");
    let mob_b = without_herds
        .sim
        .register_mob(&without_herds.shared, hunter_plain, None, |_, _, _, _| Ok(state0))
        .expect("mob b");
    assert_eq!(mob_a, mob_b, "matching handles give identical WanderStream seeds");

    let mut moved = false;
    for _ in 0..600 {
        tick_a += 1;
        tick_b += 1;
        step_run_tick(&mut with_herds, tick_a);
        step_run_tick(&mut without_herds, tick_b);
        let sa = with_herds.sim.actors.get(mob_a).expect("a").state;
        let sb = without_herds.sim.actors.get(mob_b).expect("b").state;
        assert_eq!(sa.position.chunk, sb.position.chunk, "chunk differed at tick {tick_a}");
        assert_eq!(sa.position.offset.map(f32::to_bits), sb.position.offset.map(f32::to_bits), "offset bits differed");
        assert_eq!(sa.velocity.map(f32::to_bits), sb.velocity.map(f32::to_bits), "velocity bits differed");
        assert_eq!(sa.yaw, sb.yaw, "yaw differed");
        assert_eq!(
            with_herds.sim.mobs.get(mob_a).expect("ma").wander,
            without_herds.sim.mobs.get(mob_b).expect("mb").wander,
            "WanderState differed at tick {tick_a}"
        );
        if horizontal_dist_m(&sa.position, &state0.position) > 1.0 {
            moved = true;
        }
    }
    assert!(moved, "unherded mob must actually wander (near_tier={near_tier})");
    assert!(
        with_herds.sim.herds.as_ref().expect("herds").rows.iter().all(|h| h.place != h.home),
        "background herds must actively travel during parity run"
    );
}

#[test]
fn unherded_mob_wanders_bit_for_bit_identically_and_herd_lookup_runs_only_on_leg_choice() {
    let wander = WanderContent { pace_m_per_s: 0.9, pause_min_s: 1.0, pause_max_s: 2.0, radius_m: 5.0 };
    let kind_herd = HerdContent { pace_m_per_s: 0.5, rest_min_s: 2.0, rest_max_s: 4.0, roam_radius_m: 80.0 };
    let tick_hz = 20_u32;

    let shared_h = custom_herd_shared("mork.test:hunter", wander, kind_herd, true);
    let hunter_h = hunter_kind(&shared_h);
    let habitus_table = shared_h.actors().habitus_table();
    let habitus = habitus_table.of(hunter_h).expect("habitus");
    let params = WanderParams::new(wander, habitus, tick_hz);
    let start = flat_pos(0.0, 0.0);
    let anchor = HerdAnchor { place: flat_pos(40.0, 0.0), near_radius_m: 8.0 };
    let mut ws = WanderState::new(params, start, WanderStream::for_mob(7, 13, ActorHandle { id: 1, generation: 1 }));
    let mut lookups = 0_u32;
    let mut leg_choices = 0_u32;
    for _ in 0..200 {
        if matches!(ws.phase, WanderPhase::Paused { ticks_left: 0 }) {
            leg_choices += 1;
        }
        let _ = ws.step_intent(&start, 0, tick_hz, || {
            lookups += 1;
            Some(anchor)
        });
    }
    assert!(leg_choices > 0, "must choose at least one leg");
    assert_eq!(lookups, leg_choices, "herd lookup must run only on leg-choice ticks");

    let shared_no_herd = flat_unherded_shared(wander);
    check_unherded_parity(&shared_h, &shared_no_herd, tick_hz, true);
    check_unherded_parity(&shared_h, &shared_no_herd, tick_hz, false);
}

/// Lures `mob` eastward using `player` until it is at least `target_dist_m` from `origin`.
fn lure_east(
    block: &mut Block,
    player: ActorHandle,
    mob: ActorHandle,
    origin: &MorkPosition,
    target_dist_m: f64,
    max_ticks: u32,
    tick: &mut u64,
) {
    for _ in 0..max_ticks {
        let mob_pos = block.sim.actors.get(mob).expect("mob").state.position;
        if horizontal_dist_m(&mob_pos, origin) >= target_dist_m {
            break;
        }
        let p_actor = block.sim.actors.get_mut(player).expect("player");
        p_actor.state.position = mob_pos.moved([6.0, 0.0, 0.0]).expect("in world");
        p_actor.state.velocity = [0.0; 3];
        p_actor.state.grounded = true;
        *tick += 1;
        step_run_tick(block, *tick);
    }
    let dist = horizontal_dist_m(&block.sim.actors.get(mob).expect("mob").state.position, origin);
    assert!(dist >= target_dist_m, "hunter must be led past {target_dist_m} m (reached {dist:.1} m)");
}

#[test]
fn hunted_past_join_radius_folds_into_new_line_roaming_about_old_home() {
    let kind_herd = HerdContent { pace_m_per_s: 1.0, rest_min_s: 1.0, rest_max_s: 2.0, roam_radius_m: 40.0 };
    let wander = WanderContent { pace_m_per_s: 0.9, pause_min_s: 1.0, pause_max_s: 2.0, radius_m: 4.0 };
    let shared = custom_herd_shared("mork.test:hunter", wander, kind_herd, false);
    let hunter = hunter_kind(&shared);
    let tick_hz = 10_u32;

    let options = build_options(&shared, |content| {
        content.tick_hz = tick_hz;
        content.capacity.players = 1;
        content.capacity.loads_in_flight = 128;
        content.world.chunk_loads_per_tick = 128;
        content.players.spawn_x = -220; // -110 m east
        content.players.spawn_z = 0;
        content.world.view_distance.horizontal_m = 32;
        content.world.sim_reach.horizontal_m = 32;
        content.world.interest.horizontal_m = 32;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.near_radius_m = 6;
        herds.wide_radius_m = 16;
        herds.unfold_margin_m = 24;
        herds.fold_margin_m = 56;
        herds.join_radius_m = 32;
        herds.fold_after_s = 3;
    });
    let old_home = HerdPos::from_metres(-120, 0);
    let mut block = new_block(&shared, &options, &[place_seed(hunter, 1, -120, 0)]);
    let old_id = block.sim.herds.as_ref().expect("herds").rows[0].id;
    {
        let row = &mut block.sim.herds.as_mut().expect("herds").rows[0];
        row.folded = 0;
        row.rest_ticks = 2_000;
    }
    let mob = spawn_herded_mob_at(&mut block, hunter, old_id, flat_pos(-116.0, 0.0));

    let mut tick = 0_u64;
    let player = admit_seat(&mut block, &mut tick, 0, 5);
    for _ in 0..60 {
        tick += 1;
        step_run_tick(&mut block, tick);
        if block.sim.mobs.get(mob).expect("mob").target().is_some() {
            break;
        }
    }
    assert!(block.sim.mobs.get(mob).expect("mob").target().is_some(), "hunter must start chasing");
    lure_east(&mut block, player, mob, &old_home.to_position(), 140.0, 1_200, &mut tick);

    block.shared.lanes[0].leave();
    for _ in 0..120 {
        tick += 1;
        step_run_tick(&mut block, tick);
        if block.sim.mobs.live_herded() == 0 {
            break;
        }
    }
    assert_eq!(block.sim.mobs.live_herded(), 0, "left-behind hunter must fold");
    assert_eq!(herd_stats(&block).folds.new_line, 1, "must fold into a line of its own");

    let new_line = *block.sim.herds.as_ref().expect("herds").rows.iter().find(|h| h.id != old_id).expect("new line");
    assert_eq!(new_line.home, old_home, "new line must inherit old herd's home");
    assert!(
        dist_sq_um(new_line.place, old_home) >= (100 * i128::from(HERD_UNITS_PER_METRE)).pow(2),
        "new line starts far from old home"
    );

    let roam_sq = i128::from(roam_radius_um(kind_herd.roam_radius_m)).pow(2);
    let mut new_trips_done = 0_u32;
    for _ in 0..50_000 {
        let prev = *block.sim.herds.as_ref().expect("herds").get(new_line.id).expect("new line");
        tick += 1;
        step_herds_at(&mut block, tick);
        let now = *block.sim.herds.as_ref().expect("herds").get(new_line.id).expect("new line");
        if prev.rest_ticks == 0 && now.rest_ticks > 0 {
            new_trips_done += 1;
            assert!(
                dist_sq_um(old_home, now.place) <= roam_sq,
                "trip {new_trips_done} landed outside roam_radius_m of old_home"
            );
            if new_trips_done >= 10 {
                break;
            }
        }
    }
    assert_eq!(new_trips_done, 10, "new line must complete 10 trips about old_home");
}

#[test]
fn the_lit_horde_bench_s_ground_clears_what_is_under_it_and_is_flat_about_its_horde() {
    let folder = mork_test_support::content::compiled("trial-horde-d256-night-lit");
    let shared = SharedContent::load(&folder).expect("the bench's shared content");
    let local = ServerLocal::load(&folder, &shared).expect("the bench's server content");
    let config = local.server.config();
    let stepped = shared.worldgen().stepped;

    let (max_building_top, building_needed, max_solid_y, solid_needed, solid_at) =
        measure_stepped_clearance(shared.worldgen(), &shared.table(), config.world.terrain_seed);
    let lowest_floor = building_needed.max(solid_needed);
    assert!(
        stepped.floor >= lowest_floor,
        "floor {} is under {lowest_floor}, the lowest over buildings to {max_building_top} and land to {max_solid_y} at \
         {solid_at:?}",
        stepped.floor
    );

    // The horde and its player stand on the flat square's one height, with two metres to spare about them.
    let spare = 4;
    let flat = |x: i32, z: i32| (x - stepped.flat_x).abs().max((z - stepped.flat_z).abs()) + spare < stepped.flat_reach;
    assert!(flat(config.players.spawn_x, config.players.spawn_z), "the player's spawn");
    assert_eq!(local.mob_spawns.len(), 248);
    assert!(local.mob_spawns.iter().all(|spawn| flat(spawn.x, spawn.z)), "a zombie's");
}

#[test]
fn demo_hordes_layout_covers_roam_and_followers_and_excludes_scattered_trips() {
    assert_demo_layout("demo-hordes", (30.0, 60.0), 150.0, 1);
}

#[test]
fn demo_horde_night_layout_covers_roam_and_followers_and_excludes_scattered_trips() {
    assert_demo_layout("demo-horde-night", (10.0, 25.0), 115.0, 4);
}

/// Holds `set` to the rests and roam it is to have, to its count of fixed-place hordes, to laid ground
/// that covers each of those hordes' trips and followers, to scattered hordes whose trips never reach
/// that ground, and to a stepped floor that nothing underneath sticks out of.
fn assert_demo_layout(set: &str, (rest_min_s, rest_max_s): (f32, f32), roam_radius_m: f32, place_seeds: usize) {
    let folder = mork_test_support::content::compiled(set);
    let shared = SharedContent::load(&folder).unwrap_or_else(|e| panic!("{set} shared: {e}"));
    let local = ServerLocal::load(&folder, &shared).unwrap_or_else(|e| panic!("{set} server: {e}"));
    let config = local.server.config();
    let herds_cfg = config.world.herds.unwrap_or_else(|| panic!("{set} has no herds config"));
    let stepped = shared.worldgen().stepped;

    // Laid ground covers [centre - (reach - 1), centre + (reach - 1)] in voxels (0.5 m per voxel).
    let half_span_m = f64::from(stepped.reach - 1) * f64::from(VOXEL_METRES);
    let centre_east_m = f64::from(stepped.x) * f64::from(VOXEL_METRES);
    let centre_south_m = f64::from(stepped.z) * f64::from(VOXEL_METRES);
    let west_m = centre_east_m - half_span_m;
    let east_m = centre_east_m + half_span_m;
    let north_m = centre_south_m - half_span_m;
    let south_m = centre_south_m + half_span_m;

    let start_east_m = (f64::from(config.players.spawn_x) + 0.5) * f64::from(VOXEL_METRES);
    let start_south_m = (f64::from(config.players.spawn_z) + 0.5) * f64::from(VOXEL_METRES);
    assert!(
        (west_m..=east_m).contains(&start_east_m) && (north_m..=south_m).contains(&start_south_m),
        "{set}: the start is off the laid ground"
    );

    let mut judged = 0;
    for seed in &local.herd_seeds {
        let HerdSeedPlacement::Place(HerdSeedPlace { x_m, z_m }) = seed.placement else {
            continue;
        };
        judged += 1;
        let kind_herd = shared.actors().herd_table().of(seed.kind).expect("zombie herd");
        assert_eq!(
            (kind_herd.rest_min_s, kind_herd.rest_max_s, kind_herd.roam_radius_m),
            (rest_min_s, rest_max_s, roam_radius_m),
            "{set} seed at ({x_m}, {z_m}): rests and roam"
        );
        let needed = f64::from(kind_herd.roam_radius_m) + f64::from(herds_cfg.join_radius_m);
        for (side, margin) in [
            ("west", f64::from(x_m) - west_m),
            ("east", east_m - f64::from(x_m)),
            ("north", f64::from(z_m) - north_m),
            ("south", south_m - f64::from(z_m)),
        ] {
            assert!(
                margin >= needed,
                "{set} seed at ({x_m}, {z_m}): {side} margin {margin} m below roam + follow {needed} m"
            );
        }
    }
    assert_eq!(judged, place_seeds, "{set}: fixed-place hordes");

    // Every fixed-place horde may be live at once beside a full house.
    let placed: usize = local
        .herd_seeds
        .iter()
        .filter(|seed| matches!(seed.placement, HerdSeedPlacement::Place(_)))
        .map(|seed| seed.max_count as usize)
        .sum();
    let room = config.capacity.mob_room();
    assert!(placed <= room, "{set}: the fixed-place hordes' {placed} zombies do not fit the {room} slots for mobs");

    // Scattered herds keep far enough from spawn that no point in their convex roam disk reaches
    // the laid ground.
    let laid_cheb_from_start = (start_east_m - west_m)
        .abs()
        .max((east_m - start_east_m).abs())
        .max((start_south_m - north_m).abs())
        .max((south_m - start_south_m).abs());
    let scattered = local
        .herd_seeds
        .iter()
        .find(|s| matches!(s.placement, HerdSeedPlacement::Area(_)))
        .unwrap_or_else(|| panic!("{set} has no scattered hordes"));
    let HerdSeedPlacement::Area(area) = scattered.placement else {
        unreachable!("matched area seed above");
    };
    let scattered_roam_m = shared.actors().herd_table().of(scattered.kind).expect("zombie herd").roam_radius_m;
    assert!(
        f64::from(area.clear_radius_m) - f64::from(scattered_roam_m) > laid_cheb_from_start,
        "{set}: scattered clear_radius_m ({}) minus roam ({scattered_roam_m}) must exceed laid ground reach \
         ({laid_cheb_from_start:.1})",
        area.clear_radius_m,
    );

    // Check the entire `reach`-voxel stepped square against underlying buildings and terrain so
    // `stepped.floor` sits at or above everything underneath with zero protrusion.
    let (max_building_top, building_needed, max_solid_y, solid_needed, solid_at) =
        measure_stepped_clearance(shared.worldgen(), &shared.table(), config.world.terrain_seed);
    let lowest_floor = building_needed.max(solid_needed);
    println!(
        "{set} stepped ({}, {}) reach {}: max_building_top={max_building_top} (needs {building_needed}), \
         max_solid_y={max_solid_y} at {solid_at:?} (needs {solid_needed}), lowest_floor={lowest_floor}, \
         current_floor={}",
        stepped.x, stepped.z, stepped.reach, stepped.floor
    );
    assert!(
        stepped.floor >= lowest_floor,
        "{set}: stepped.floor ({}) is below what land and buildings need ({lowest_floor}: \
         building needs {building_needed}, terrain/solid needs {solid_needed})",
        stepped.floor
    );
}

/// Scans every column inside `worldgen.stepped`'s `reach`-voxel square against the unstepped
/// generator, returning `(max_building_top, building_needed_floor, max_solid_y, solid_needed_floor, peak_col)`.
fn measure_stepped_clearance(
    worldgen: MorkWorldgen,
    blocks: &MorkBlockTable,
    seed: u64,
) -> (i32, i32, i32, i32, (i32, i32)) {
    let stepped = worldgen.stepped;
    let plain = MorkWorldgen { stepped: MorkSteppedGround::default(), ..worldgen };
    let overhang = plain.shape.overhang;
    let west_vx = stepped.x - (stepped.reach - 1);
    let east_vx = stepped.x + (stepped.reach - 1);
    let north_vz = stepped.z - (stepped.reach - 1);
    let south_vz = stepped.z + (stepped.reach - 1);

    let mut max_building_top = i32::MIN;
    let mut building_needed = i32::MIN;
    for pz in (north_vz >> 7)..=(south_vz >> 7) {
        for px in (west_vx >> 7)..=(east_vx >> 7) {
            let Some(b) = plot_building(&plain, seed, px, pz) else {
                continue;
            };
            let ox0 = b.min_x.max(west_vx);
            let ox1 = (b.max_x - 1).min(east_vx);
            let oz0 = b.min_z.max(north_vz);
            let oz1 = (b.max_z - 1).min(south_vz);
            if ox0 > ox1 || oz0 > oz1 {
                continue;
            }
            max_building_top = max_building_top.max(b.top);
            for bz in oz0..=oz1 {
                for bx in ox0..=ox1 {
                    let raised = stepped.top(bx, bz).expect("inside stepped") - stepped.floor;
                    building_needed = building_needed.max(b.top + 1 - raised);
                }
            }
        }
    }

    let mut reader = PointReader::new(plain, seed);
    let mut max_solid_y = i32::MIN;
    let mut solid_needed = i32::MIN;
    let mut solid_at = (0, 0);
    for vz in north_vz..=south_vz {
        for vx in west_vx..=east_vx {
            let surface = surface_height(&plain, seed, vx, vz);
            let ceiling = surface + overhang;
            if ceiling <= max_solid_y && ceiling <= solid_needed {
                continue;
            }
            let floor_limit = (surface - overhang).max(max_solid_y.min(solid_needed));
            for y in (floor_limit..=ceiling).rev() {
                if blocks.solid(reader.block(VoxelPos::new(vx, y, vz))) {
                    if y > max_solid_y {
                        max_solid_y = y;
                        solid_at = (vx, vz);
                    }
                    let raised = stepped.top(vx, vz).expect("inside stepped") - stepped.floor;
                    // No solid voxel may stand above `top(vx, vz) = floor + raised`, so `floor >= y - raised`.
                    solid_needed = solid_needed.max(y - raised);
                    break;
                }
            }
        }
    }
    (max_building_top, building_needed, max_solid_y, solid_needed, solid_at)
}
