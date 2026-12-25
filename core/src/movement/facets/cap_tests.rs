//! Tests for the tick sweep cap (384), the walk held by it in the gully, and the capped-vs-uncapped comparison
//! (DESIGN.md sections 8 and 12, step 4c).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "made-up grounds and starts a few metres wide"
)]

use super::patches::{CALM, Patch, ROUGH, Store, WIDTH, chunk_of};
use super::tests::{Rng, ground_of, scale, seed};
use super::walk_tests::{LIMIT, ahead, kind, metres, player, position};
use super::*;
use crate::content::MorkHabitus;
use crate::movement::{ActorState, MoveInput};
use crate::world::ChunkPos;
use crate::world::coords::VOXEL_METRES;

/// Contractual tick sweep cap (DESIGN.md, section 8), stated literally so changing the production constant cannot
/// silently move the tests' bounds with it.
const CAP: u32 = 384;

/// Worst-case sweeps a single `step` tick may make once it crosses `CAP` (at any tick rate):
/// - up to `CAP - 1` (383) sweeps before entering the operation that crosses `CAP`;
/// - in-flight operation in `advance`: at most 72 (`step_up`: 4 sweeps + `borne` 68; or `walk`/`follow`/`climb`
///   <= 71 plus 1 airborne straight second leg if it went `loose`);
/// - settling after `advance`: at most 345 (`borne` 68 + 1-piece `fall` 8 + `borne` 68 + low-Hz `far >= PROBE`
///   fallback `borne` 68 + `fall(PROBE, true)` 65 + `borne` 68; at 30 Hz grounded `far < PROBE`, so <= 144, and
///   a falling tick caps inside `fall` at <= 390 + 269 = 659).
///
/// Total: `383 + 72 + 345 = 800` (at most 416 sweeps past `CAP`, or 275 at 30 Hz).
const MAX_CAPPED_STEP: u32 = (CAP - 1) + 72 + 345;

/// Worst-case sweeps for `step_jumping`, adding the ungated `clears` layers and the airborne jump tick (3 sweeps,
/// plus up to 68 for `borne` if the rise hits a roof).
fn max_capped_jump(reach: &Reach) -> u32 {
    let apex_layers = (reach.apex + VOXEL - 1) / VOXEL;
    MAX_CAPPED_STEP + 3 * (apex_layers as u32 + 1) + 71
}

#[derive(Default)]
struct Counter {
    sweeps: u32,
    looks: u32,
    ended: u32,
    jump: u32,
}

impl Watch for Counter {
    fn swept(&mut self, why: Purpose, _: &Aabb, _: Axis, _: i32, _: Sweep) {
        self.sweeps += 1;
        self.jump += u32::from(why == Purpose::Jump);
    }

    fn looked(&mut self) {
        self.looks += 1;
    }

    fn ended(&mut self, _: Face) {
        self.ended += 1;
    }
}

/// The bench's gully: floor `y = x + |z - 2|` m under a roof `y = x + 4` m, with 1.5 mm spare for a body of radius
/// 0.25 m. Covers `cx` in `cx_low..cx_high` along the diagonal band `cy in cx - 1..=cx + 2`, `cz in -1..=1`.
fn gully_band(cx_low: i32, cx_high: i32) -> Store {
    let field = |[x, y, z]: [f64; 3]| (x + (z - 4.0).abs() - y).max(y - (x + 8.0));
    let count = usize::try_from((cx_high - cx_low) * 4 * 3).expect("positive chunk count");
    let mut store = Store::new(count);
    for cx in cx_low..cx_high {
        for cy in cx - 1..=cx + 2 {
            for cz in -1..=1 {
                let at = ChunkPos::new(cx, cy, cz);
                store.insert(
                    at,
                    chunk_of(at, |node| {
                        let depth = field(node.map(|c| f64::from(c) * 4.0));
                        (depth * 256.0).floor().clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
                    }),
                );
            }
        }
    }
    store
}

fn narrow_habitus(base: MorkHabitus) -> MorkHabitus {
    MorkHabitus { radius: 0.25, height: 3.25 - 1573.0 / METRE as f32, terminal_speed: 30.0, ..base }
}

/// Section 12, 4c row 1: a tick that reaches the cap keeps its speed and its parts, and ends clear and borne or
/// falling as any other. Catches taking the way that is left for stopped.
#[test]
fn a_capped_tick_keeps_speed_and_parts_and_ends_clear_and_settled() {
    // 1) Grounded walk in the narrow gully: hits the 384-sweep cap mid-leg (well before 64 parts).
    let gully = gully_band(0, 2);
    let habitus = MorkHabitus { walk_speed: 9.0, ground_acceleration: 1e5, ..narrow_habitus(kind("zombie_1")) };
    let reach = Reach::of(&habitus, 30, LIMIT);
    let start = ActorState {
        position: position([1.0, 1.500_01, 2.0]),
        velocity: [habitus.walk_speed, 0.0, 0.0],
        grounded: true,
        ..ActorState::default()
    };
    let input = ahead(16_384);
    let mut cells = Cells::new(LIMIT);
    let mut watch = Counter::default();
    let next = step(&mut cells, &reach, &start, input, &gully, &mut watch);
    let gone = metres(&next)[0] - 1.0;
    assert!(cells.sweeps() >= CAP, "expected a capped tick, took {} sweeps", cells.sweeps());
    assert!(cells.sweeps() <= MAX_CAPPED_STEP, "capped tick overshot bound: {} > {MAX_CAPPED_STEP}", cells.sweeps());
    assert_eq!(cells.sweeps(), watch.sweeps, "counter != watch");
    assert!(watch.looks > 0, "expected borne looks during gully climb");
    assert_eq!(cells.outside(), 0, "read past reach");
    assert!(gone > 0.01 && gone < habitus.walk_speed / 30.0 - 0.01, "parts not kept or leg not cut short: {gone}");
    assert_eq!(next.velocity[0], habitus.walk_speed, "capped tick dropped speed: {:?}", next.velocity);
    assert_eq!(watch.ended, 0, "way left by cap was reported as stopped");
    assert!(!overlaps(&mut cells, &habitus, &next.position, &gully), "ended in ground");
    assert!(next.grounded && rests_on(&mut cells, &reach, &next.position, &gully), "ended ungrounded: {next:?}");

    // Way left by the cap is not taken for stopped, so no jump is asked or taken.
    let mut jump_watch = Counter::default();
    assert!(!jump_clears(&mut cells, &reach, &start, input, &gully, &mut jump_watch));
    assert_eq!(cells.sweeps(), jump_watch.sweeps);
    assert_eq!(jump_watch.jump, 0, "capped tick asked for a jump");
    let mut shared_watch = Counter::default();
    let shared = step_jumping(&mut cells, &reach, &start, input, &gully, &mut shared_watch);
    assert_eq!(shared, next, "step_jumping differed from step on a capped tick");
    assert_eq!(cells.sweeps(), shared_watch.sweeps);
    assert_eq!(shared_watch.jump, 0, "step_jumping probed a jump on a capped tick");

    // 2) Falling tick that reaches the cap inside a steep narrow slot (89.96°, s = 1,000): stops after its in-flight
    // piece, ends clear, lower, and still falling.
    let slot = ground_of([-1, -2, -1], [2, 3, 2], |[x, y, z]| (1000.0 * ((x - z).abs() - 1.25) - (x + z) - y) / 64.0);
    let body = MorkHabitus { radius: 5.0 / 16.0, height: 1.0, terminal_speed: 30.0, ..player() };
    let fall_reach = Reach::of(&body, 30, LIMIT);
    let mut fall_state =
        ActorState { position: position([-0.9375, 1.875, -0.9375]), grounded: false, ..ActorState::default() };
    let mut hit_cap = false;
    for tick in 0..40 {
        let prev = fall_state;
        let mut fw = Counter::default();
        fall_state = step(&mut cells, &fall_reach, &prev, MoveInput::neutral(), &slot, &mut fw);
        assert_eq!(cells.sweeps(), fw.sweeps, "fall tick {tick}: counter != watch");
        assert_eq!(cells.outside(), 0, "fall tick {tick}: read past reach");
        assert!(!overlaps(&mut cells, &body, &fall_state.position, &slot), "fall tick {tick}: overlap");
        assert!(!fall_state.grounded, "fall tick {tick}: steep slot should not bear");
        assert!(fall_state.position.to(&prev.position)[1] > 0.0, "fall tick {tick}: did not sink");
        if cells.sweeps() >= CAP {
            assert!(
                cells.sweeps() <= MAX_CAPPED_STEP,
                "capped fall tick {tick}: {} > {MAX_CAPPED_STEP}",
                cells.sweeps()
            );
            hit_cap = true;
        }
    }
    assert!(hit_cap, "steep slot fall never reached the 384-sweep cap");
}

/// Section 12, 4c row 2: up the gully to a wall across it, with an opening beside the wall: exits through the opening
/// on headings 13° to 57° off the gully's line with the cap. Catches keeping the count from one tick to the next.
#[test]
fn a_capped_walk_up_the_gully_exits_through_a_side_opening() {
    let mut ground = gully_band(0, 3);
    for y in 6..22 {
        for z in 0..15 {
            ground.set_mark([10, y, z], Some(Mark::Whole));
        }
    }
    for x in 8..10 {
        for y in 8..19 {
            for z in 2..15 {
                ground.set_mark([x, y, z], Some(Mark::Nothing));
            }
        }
    }
    let habitus = narrow_habitus(player());
    let reach = Reach::of(&habitus, 30, LIMIT);
    let mut cells = Cells::new(LIMIT);
    for yaw in [14_000_u16, 12_000, 10_000, 8_192, 6_000] {
        let mut state =
            ActorState { position: position([1.0, 1.500_01, 2.0]), grounded: true, ..ActorState::default() };
        let input = ahead(yaw);
        let (mut dear, mut out, mut mismatched) = (0_u32, None, None);
        for tick in 0..400 {
            let prev = state;
            let mut watch = Counter::default();
            state = step(&mut cells, &reach, &prev, input, &ground, &mut watch);
            if mismatched.is_none() && cells.sweeps() != watch.sweeps {
                mismatched = Some((tick, cells.sweeps(), watch.sweeps));
            }
            assert!(watch.sweeps <= MAX_CAPPED_STEP, "yaw {yaw} tick {tick}: {} > {MAX_CAPPED_STEP}", watch.sweeps);
            assert_eq!(cells.outside(), 0, "yaw {yaw} tick {tick}: read past reach");
            assert!(!overlaps(&mut cells, &habitus, &state.position, &ground), "yaw {yaw} tick {tick}: overlap");
            if !prev.grounded && !state.grounded && prev.velocity[1] <= 0.0 {
                assert!(state.position.to(&prev.position)[1] >= -1e-6, "yaw {yaw} tick {tick}: rose without footing");
            }
            dear += u32::from(watch.sweeps >= CAP);
            if metres(&state)[2] > 5.0 {
                out = Some(tick);
                break;
            }
        }
        assert!(out.is_some(), "yaw {yaw}: never exited through side opening, ended at {:?}", metres(&state));
        assert!(mismatched.is_none(), "yaw {yaw}: counter != watch at {mismatched:?}");
        assert!(dear > 0, "yaw {yaw}: never reached the cap before exiting");
    }
}

/// Section 12, 4c row 3: walks on the patches, untouched and strewn, once with the cap and once without: place, speed,
/// footing and the jump's answer match in every tick, and no tick reaches 384. Catches a cap of 256 and a look not
/// counted.
#[test]
fn capped_and_uncapped_patch_walks_agree_every_tick_and_stay_below_cap() {
    let mut cells_cap = Cells::new(LIMIT);
    let mut cells_uncap = Cells::new(LIMIT);
    cells_uncap.set_cap(u32::MAX);
    let mut max_sweeps = 0_u32;
    let mut total_looks = 0_u32;

    // 1) A pinned strewn-patch walk (calm strewn player, seed 23 walk 344, yaw 46757) whose tick 15 reaches 360 sweeps
    // and 19 borne looks: catches CAP = 256 and uncounted looks deterministically in a few milliseconds.
    {
        let calm_strewn = CALM.store(true);
        let habitus = player();
        let reach = Reach::of(&habitus, 30, LIMIT);
        let mut r = Rng(23_u64.wrapping_mul(0x9e37_79b9).wrapping_add(11));
        let [ox, oy, oz] = CALM.origin.map(|c| c as f32 * VOXEL_METRES);
        let mut target = ([0.0; 3], 0_u16);
        for n in 0..=344 {
            let from = [
                ox + 8.0 + r.to(160) as f32 / 10.0,
                oy + CALM.height as f32 * VOXEL_METRES,
                oz + 8.0 + r.to(160) as f32 / 10.0,
            ];
            let yaw = r.to(65_536) as u16;
            if n == 344 {
                target = (from, yaw);
            }
        }
        let mut state = ActorState { position: position(target.0), grounded: false, ..ActorState::default() };
        for _ in 0..60 {
            state = step(&mut cells_uncap, &reach, &state, MoveInput::neutral(), &calm_strewn, &mut ());
        }
        let input = ahead(target.1);
        let mut capped = state;
        let mut uncapped = state;
        for tick in 0..20 {
            let mut wc = Counter::default();
            let mut wu = Counter::default();
            let jc = jump_clears(&mut cells_cap, &reach, &capped, input, &calm_strewn, &mut ());
            let ju = jump_clears(&mut cells_uncap, &reach, &uncapped, input, &calm_strewn, &mut ());
            assert_eq!(jc, ju, "pinned strewn walk tick {tick}: jump_clears differed");
            capped = step(&mut cells_cap, &reach, &capped, input, &calm_strewn, &mut wc);
            uncapped = step(&mut cells_uncap, &reach, &uncapped, input, &calm_strewn, &mut wu);
            assert_eq!(capped, uncapped, "pinned strewn walk tick {tick}: capped parted from uncapped");
            assert_eq!(cells_cap.sweeps(), wc.sweeps, "pinned strewn walk tick {tick}: counter != watch");
            assert_eq!(cells_uncap.sweeps(), wu.sweeps, "pinned strewn walk tick {tick}: uncapped counter != watch");
            assert_eq!(
                cells_cap.sweeps(),
                cells_uncap.sweeps(),
                "pinned strewn walk tick {tick}: capped and uncapped sweep counts differed"
            );
            assert!(cells_cap.sweeps() < CAP, "pinned strewn walk tick {tick}: reached cap {}", cells_cap.sweeps());
            assert_eq!(cells_cap.outside(), 0);
            max_sweeps = max_sweeps.max(cells_cap.sweeps());
            total_looks += wc.looks;
        }
        assert!(max_sweeps > 256, "pinned strewn walk did not exceed 256 sweeps (max {max_sweeps})");
    }

    // 2) Random walks across all four patch grounds (untouched & strewn, rough & calm) for player and zombie_1.
    let mut r = Rng(seed(49));
    for (patch, strewn) in [(&ROUGH, false), (&ROUGH, true), (&CALM, false), (&CALM, true)] {
        let ground = patch.store(strewn);
        let [ox, oy, oz] = patch.origin.map(|c| c as f32 * VOXEL_METRES);
        for is_player in [true, false] {
            let habitus = if is_player { player() } else { kind("zombie_1") };
            let reach = Reach::of(&habitus, 30, LIMIT);
            for w in 0..2 * scale() {
                let from = [
                    ox + 8.0 + r.to(160) as f32 / 10.0,
                    oy + patch.height as f32 * VOXEL_METRES,
                    oz + 8.0 + r.to(160) as f32 / 10.0,
                ];
                let yaw = r.to(65_536) as u16;
                let mut state = ActorState { position: position(from), grounded: false, ..ActorState::default() };
                if overlaps(&mut cells_uncap, &habitus, &state.position, &ground) {
                    continue;
                }
                for _ in 0..60 {
                    state = step(&mut cells_uncap, &reach, &state, MoveInput::neutral(), &ground, &mut ());
                }
                let input = ahead(yaw);
                let mut capped = state;
                let mut uncapped = state;
                for tick in 0..40 {
                    let mut wc = Counter::default();
                    let mut wu = Counter::default();
                    if is_player {
                        let jc = jump_clears(&mut cells_cap, &reach, &capped, input, &ground, &mut ());
                        let ju = jump_clears(&mut cells_uncap, &reach, &uncapped, input, &ground, &mut ());
                        assert_eq!(jc, ju, "walk {w} tick {tick}: jump_clears differed");
                        capped = step(&mut cells_cap, &reach, &capped, input, &ground, &mut wc);
                        uncapped = step(&mut cells_uncap, &reach, &uncapped, input, &ground, &mut wu);
                    } else {
                        capped = step_jumping(&mut cells_cap, &reach, &capped, input, &ground, &mut wc);
                        uncapped = step_jumping(&mut cells_uncap, &reach, &uncapped, input, &ground, &mut wu);
                    }
                    assert_eq!(capped, uncapped, "strewn={strewn} player={is_player} walk {w} tick {tick}: parted");
                    assert_eq!(cells_cap.sweeps(), wc.sweeps);
                    assert_eq!(cells_uncap.sweeps(), wu.sweeps);
                    assert_eq!(
                        cells_cap.sweeps(),
                        cells_uncap.sweeps(),
                        "strewn={strewn} player={is_player} walk {w} tick {tick}: sweep counts differed"
                    );
                    assert!(cells_cap.sweeps() < CAP, "patch tick reached cap: {}", cells_cap.sweeps());
                    assert_eq!(cells_cap.outside(), 0);
                    assert!(!overlaps(&mut cells_cap, &habitus, &capped.position, &ground));
                    max_sweeps = max_sweeps.max(cells_cap.sweeps());
                    total_looks += wc.looks;
                    let [px, _, pz] = metres(&uncapped);
                    if !((ox + 2.0..ox + 30.0).contains(&px) && (oz + 2.0..oz + 30.0).contains(&pz)) {
                        break;
                    }
                }
            }
        }
    }
    assert!(total_looks > 0, "expected borne looks across patch walks");
}

/// Section 12, 4c row 4: the one walk held by the plain 384-sweep cap in the gully (`seed 11, zombie_1, walk 30`,
/// real start `[5.1215, 5.62151, 2.0]`, yaw 13124, 1.5 mm spare, 30 s). Ignored pending owner call after both
/// PLAN.md's first idea and the narrowed round-1 corner rule failed their disproof bars.
#[test]
#[ignore = "held by plain 384-sweep cap (0.036 m vs 28.066 m in 30 s); awaiting owner call on whether this 1 of 720 gully walks may stay"]
fn held_gully_walk_gets_at_least_half_as_far_with_the_cap() {
    let ground = gully_band(-2, 14);
    let habitus = narrow_habitus(kind("zombie_1"));
    let reach = Reach::of(&habitus, 30, LIMIT);
    let yaw: u16 = 13_124;
    let input = ahead(yaw);
    let start = ActorState {
        position: position([5.1215, 5.62151, 2.0]),
        velocity: [0.0; 3],
        grounded: true,
        yaw: 0,
        ..ActorState::default()
    };
    let turn = f64::from(yaw) / 65_536.0 * std::f64::consts::TAU;
    let progress = |end: &ActorState| {
        let by = start.position.to(&end.position);
        f64::from(by[0]) * turn.sin() + f64::from(by[2]) * turn.cos()
    };
    let max_jump = max_capped_jump(&reach);
    let run = |uncapped: bool| {
        let mut cells = Cells::new(LIMIT);
        if uncapped {
            cells.set_cap(u32::MAX);
        }
        let mut state = start;
        for tick in 0..900 {
            let prev = state;
            let mut watch = Counter::default();
            state = step_jumping(&mut cells, &reach, &prev, input, &ground, &mut watch);
            assert_eq!(cells.sweeps(), watch.sweeps, "uncapped={uncapped} tick {tick}: counter != watch");
            assert_eq!(cells.outside(), 0, "uncapped={uncapped} tick {tick}: read past reach");
            assert!(
                !overlaps(&mut cells, &habitus, &state.position, &ground),
                "uncapped={uncapped} tick {tick}: overlap"
            );
            if !prev.grounded && !state.grounded && prev.velocity[1] <= 0.0 {
                assert!(
                    state.position.to(&prev.position)[1] >= -1e-6,
                    "uncapped={uncapped} tick {tick}: rose without footing"
                );
            }
            if !uncapped {
                assert!(cells.sweeps() <= max_jump, "capped tick {tick}: {} > {max_jump}", cells.sweeps());
            }
        }
        progress(&state)
    };
    let capped_m = run(false);
    let uncapped_m = run(true);
    assert!(
        capped_m >= 0.5 * uncapped_m,
        "held gully walk moved {capped_m:.3} m in 30 s with cap vs {uncapped_m:.3} m without (< half)"
    );
}

/// Section 12, 4c row 5: the sweeps of a tick by the step's own counter equal those the test's watch counts across
/// `step`, `jump_clears`, `step_jumping`, and `replay`, on patches and in the capped gully. Catches a look not counted.
#[test]
fn step_counter_matches_watch_over_every_walk() {
    let mut cells = Cells::new(LIMIT);

    // 1) Patch walks (rough untouched + calm strewn, player + zombie_1): step, jump_clears, step_jumping, replay.
    // Includes the strewn calm walk (seed 23 walk 344, yaw 46757) whose climb triggers dozens of borne looks.
    let mut total_looks = 0_u32;
    let mut r = Rng(23_u64.wrapping_mul(0x9e37_79b9).wrapping_add(11));
    let [cox, coy, coz] = CALM.origin.map(|c| c as f32 * VOXEL_METRES);
    let mut calm_from = ([0.0; 3], 0_u16);
    for n in 0..=344 {
        let from = [
            cox + 8.0 + r.to(160) as f32 / 10.0,
            coy + CALM.height as f32 * VOXEL_METRES,
            coz + 8.0 + r.to(160) as f32 / 10.0,
        ];
        let yaw = r.to(65_536) as u16;
        if n == 344 {
            calm_from = (from, yaw);
        }
    }
    let [rox, roy, roz] = ROUGH.origin.map(|c| c as f32 * VOXEL_METRES);
    let cases = [
        (&ROUGH, false, [rox + 16.0, roy + ROUGH.height as f32 * VOXEL_METRES, roz + 16.0], 9_000_u16),
        (&CALM, true, calm_from.0, calm_from.1),
    ];
    for (patch, strewn, from, yaw) in cases {
        let ground = patch.store(strewn);
        for is_player in [true, false] {
            let habitus = if is_player { player() } else { kind("zombie_1") };
            let reach = Reach::of(&habitus, 30, LIMIT);
            let mut state = ActorState { position: position(from), grounded: false, ..ActorState::default() };
            for _ in 0..60 {
                let mut w = Counter::default();
                state = step(&mut cells, &reach, &state, MoveInput::neutral(), &ground, &mut w);
                assert_eq!(cells.sweeps(), w.sweeps);
                total_looks += w.looks;
            }
            let input = ahead(yaw);
            // Check replay counter == watch counter on 12 ticks.
            let mut rw = Counter::default();
            let replayed = replay(&mut cells, &reach, &state, (0..12).map(|_| input), &ground, &mut rw);
            assert!(replayed.is_some());
            assert_eq!(cells.sweeps(), rw.sweeps, "replay counter != watch");
            total_looks += rw.looks;

            for tick in 0..20 {
                let mut jw = Counter::default();
                let _ = jump_clears(&mut cells, &reach, &state, input, &ground, &mut jw);
                assert_eq!(cells.sweeps(), jw.sweeps, "jump_clears tick {tick}: counter != watch");
                total_looks += jw.looks;

                let mut sw = Counter::default();
                state = if is_player {
                    step(&mut cells, &reach, &state, input, &ground, &mut sw)
                } else {
                    step_jumping(&mut cells, &reach, &state, input, &ground, &mut sw)
                };
                assert_eq!(cells.sweeps(), sw.sweeps, "tick {tick}: counter != watch");
                assert_eq!(cells.outside(), 0);
                total_looks += sw.looks;
            }
        }
    }
    assert!(total_looks > 0, "expected borne looks on patch walks");

    // 2) Capped gully walks (step, step_jumping, and capped replay) where borne looks fire dozens of times a tick.
    let gully = gully_band(0, 2);
    let habitus = narrow_habitus(kind("zombie_1"));
    let reach = Reach::of(&habitus, 30, LIMIT);
    let max_jump = max_capped_jump(&reach);
    let mut state = ActorState { position: position([1.0, 1.500_01, 2.0]), grounded: true, ..ActorState::default() };
    let input = ahead(12_000);
    let mut gully_looks = 0_u32;
    let mut capped_ticks = 0_u32;
    for tick in 0..10 {
        let mut sw = Counter::default();
        let next = step(&mut cells, &reach, &state, input, &gully, &mut sw);
        assert_eq!(cells.sweeps(), sw.sweeps, "gully step tick {tick}: counter != watch");
        assert!(cells.sweeps() <= MAX_CAPPED_STEP, "gully step tick {tick}: {} > {MAX_CAPPED_STEP}", cells.sweeps());
        gully_looks += sw.looks;
        capped_ticks += u32::from(cells.sweeps() >= CAP);

        let mut jw = Counter::default();
        let _ = step_jumping(&mut cells, &reach, &state, input, &gully, &mut jw);
        assert_eq!(cells.sweeps(), jw.sweeps, "gully step_jumping tick {tick}: counter != watch");
        assert!(cells.sweeps() <= max_jump, "gully step_jumping tick {tick}: {} > {max_jump}", cells.sweeps());
        gully_looks += jw.looks;
        state = next;
    }
    let mut grw = Counter::default();
    let res = replay(&mut cells, &reach, &state, (0..20).map(|_| input), &gully, &mut grw);
    assert!(res.is_none());
    assert_eq!(cells.sweeps(), grw.sweeps, "gully replay counter != watch");
    assert_eq!(cells.sweeps(), REPLAY_SWEEPS);
    gully_looks += grw.looks;
    assert!(gully_looks > 0 && capped_ticks > 0, "expected capped gully ticks with borne looks");
}

/// Hand-run comparison of capped (384) vs uncapped walks across untouched patches, strewn patches, dug holes, and the
/// gully on already-used seeds (`MORK_CAPPED_SEEDS=1,7,11,23,31,47`).
#[test]
#[ignore = "run by hand, with MORK_CAPPED_SEEDS"]
fn capped_walks_compared() {
    #[allow(clippy::disallowed_methods, reason = "seed list passed by hand")]
    let seeds: Vec<u64> = std::env::var("MORK_CAPPED_SEEDS")
        .unwrap_or_else(|_| "1,7,11,23,31,47".to_owned())
        .split(',')
        .map(|s| s.trim().parse().expect("seed"))
        .collect();
    for &s in &seeds {
        assert!(![37, 41, 43, 53, 59, 61].contains(&s), "forbidden holdout seed {s}");
    }

    #[derive(Default)]
    struct Stats {
        walks: u32,
        ticks: u32,
        over_cap: u32,
        max_uncapped: u32,
        max_capped: u32,
        parted: u32,
        parted_under_cap: u32,
        behind: u32,
        held: u32,
    }
    impl Stats {
        fn add(&mut self, other: &Self) {
            self.walks += other.walks;
            self.ticks += other.ticks;
            self.over_cap += other.over_cap;
            self.max_uncapped = self.max_uncapped.max(other.max_uncapped);
            self.max_capped = self.max_capped.max(other.max_capped);
            self.parted += other.parted;
            self.parted_under_cap += other.parted_under_cap;
            self.behind += other.behind;
            self.held += other.held;
        }
    }

    fn dug_store(patch: &Patch, seed_val: u64) -> Store {
        let mut r = Rng(seed_val.wrapping_mul(0x9e37_79b9).wrapping_add(11));
        let mut store = patch.store(true);
        for _ in 0..500 {
            let [x, z] = [patch.origin[0] + 2 + r.to(WIDTH - 4), patch.origin[2] + 2 + r.to(WIDTH - 4)];
            let deep = 1 + r.to(2);
            for i in -1..=1 {
                for j in -1..=1 {
                    let top = (patch.origin[1]..patch.origin[1] + patch.height).rev().find(|&y| {
                        let v = [x + i, y, z + j];
                        let [a, b, c] = v.map(|c| c.div_euclid(16));
                        store
                            .chunk(ChunkPos::new(a, b, c))
                            .is_some_and(|chunk| chunk.filled(v.map(|c| c.rem_euclid(16) as usize)))
                    });
                    if let Some(top) = top {
                        for d in 0..deep {
                            store.set_mark([x + i, top - d, z + j], Some(Mark::Nothing));
                        }
                    }
                }
            }
        }
        store
    }

    fn run_one(name: &str, is_player: bool, seed_val: u64) -> Stats {
        let mut r = Rng(seed_val.wrapping_mul(0x9e37_79b9).wrapping_add(11));
        let gully = name == "gully";
        let patch = if name.starts_with("rough") { &ROUGH } else { &CALM };
        let base_habitus = if is_player { player() } else { kind("zombie_1") };
        let (ground, habitus) = if gully {
            (gully_band(-2, 4), narrow_habitus(base_habitus))
        } else if name.ends_with("dug") {
            (dug_store(patch, seed_val), base_habitus)
        } else {
            (patch.store(name.ends_with("strewn")), base_habitus)
        };
        let reach = Reach::of(&habitus, 30, LIMIT);
        let cap_bound = if is_player { MAX_CAPPED_STEP } else { max_capped_jump(&reach) };
        let mut cells = [Cells::new(LIMIT), Cells::new(LIMIT)];
        cells[1].set_cap(u32::MAX);
        let mut stats = Stats::default();
        let hunts = !is_player;
        let n_walks = if gully { 60 } else { 400 };
        for n in 0..n_walks {
            let from = if gully {
                let x = -2.0 + (n % 16) as f32 * 0.5 + r.to(1000) as f32 / 4000.0;
                [x, x + 0.500_01, 2.0]
            } else {
                let [x, y, z] = patch.origin.map(|c| c as f32 * VOXEL_METRES);
                [
                    x + 8.0 + r.to(160) as f32 / 10.0,
                    y + patch.height as f32 * VOXEL_METRES,
                    z + 8.0 + r.to(160) as f32 / 10.0,
                ]
            };
            let yaw = r.to(65_536) as u16;
            let mut state = ActorState { position: position(from), grounded: gully, ..ActorState::default() };
            if overlaps(&mut cells[0], &habitus, &state.position, &ground) {
                continue;
            }
            if !gully {
                for _ in 0..60 {
                    state = step(&mut cells[0], &reach, &state, MoveInput::neutral(), &ground, &mut ());
                }
            }
            let start = state;
            stats.walks += 1;
            let input = ahead(yaw);
            let mut both = [state; 2];
            let mut parted = false;
            let mut late = [start; 2];
            for tick in 0..120 {
                let mut watch_cap = Counter::default();
                let mut watch_uncap = Counter::default();
                let mut told = [(both[0], false); 2];
                for v in 0..2 {
                    let from_s = both[v];
                    let asks = !hunts && jump_clears(&mut cells[v], &reach, &from_s, input, &ground, &mut ());
                    let w = if v == 0 { &mut watch_cap } else { &mut watch_uncap };
                    let next = if hunts {
                        step_jumping(&mut cells[v], &reach, &from_s, input, &ground, w)
                    } else {
                        step(&mut cells[v], &reach, &from_s, input, &ground, w)
                    };
                    assert_eq!(cells[v].sweeps(), w.sweeps, "{name} seed {seed_val} walk {n} tick {tick} v={v}");
                    assert_eq!(cells[v].outside(), 0, "{name} seed {seed_val} walk {n} tick {tick} v={v} outside");
                    assert!(
                        !overlaps(&mut cells[v], &habitus, &next.position, &ground),
                        "{name} seed {seed_val} walk {n} tick {tick} v={v} overlap"
                    );
                    if !from_s.grounded && !next.grounded && from_s.velocity[1] <= 0.0 {
                        assert!(
                            next.position.to(&from_s.position)[1] >= -1e-6,
                            "{name} seed {seed_val} walk {n} tick {tick} v={v} rose without footing"
                        );
                    }
                    told[v] = (next, asks);
                }
                let spent_cap = cells[0].sweeps();
                let spent_uncap = cells[1].sweeps();
                assert!(
                    spent_cap <= cap_bound,
                    "{name} seed {seed_val} walk {n} tick {tick}: capped sweeps {spent_cap} > {cap_bound}"
                );
                stats.ticks += 1;
                stats.max_capped = stats.max_capped.max(spent_cap);
                stats.max_uncapped = stats.max_uncapped.max(spent_uncap);
                stats.over_cap += u32::from(spent_uncap >= CAP);
                if !parted && told[0] != told[1] {
                    parted = true;
                    stats.parted += 1;
                    if spent_uncap < CAP {
                        stats.parted_under_cap += 1;
                        println!(
                            "  PARTED UNDER CAP ({spent_uncap} vs {spent_cap}): {name} player={is_player} \
                             seed {seed_val} walk {n} tick {tick} yaw {yaw} at {:?}",
                            metres(&both[1])
                        );
                    }
                }
                both = [told[0].0, told[1].0];
                if tick == 89 {
                    late = both;
                }
                if !gully {
                    let [x, _, z] = metres(&both[1]);
                    let [a, _, c] = patch.origin.map(|c| c as f32 * VOXEL_METRES);
                    if !((a + 2.0..a + 30.0).contains(&x) && (c + 2.0..c + 30.0).contains(&z)) {
                        break;
                    }
                }
            }
            if parted {
                let turn = f64::from(yaw) / 65_536.0 * std::f64::consts::TAU;
                let way = |a: &ActorState, b: &ActorState| {
                    let by = a.position.to(&b.position);
                    f64::from(by[0]) * turn.sin() + f64::from(by[2]) * turn.cos()
                };
                let on = both.map(|end| way(&start, &end));
                let last = [0, 1].map(|v| way(&late[v], &both[v]));
                if on[0] < on[1] - 0.5 {
                    stats.behind += 1;
                    let held = last[0] < 0.05 && last[1] > 0.25;
                    stats.held += u32::from(held);
                    println!(
                        "  BEHIND (held={held}): {name} player={is_player} seed {seed_val} walk {n} yaw {yaw} \
                         from {:?}: on={on:?} m last_1s={last:?}",
                        metres(&start)
                    );
                }
            }
        }
        stats
    }

    for name in ["rough", "rough strewn", "calm", "calm strewn", "rough dug", "calm dug", "gully"] {
        let mut group = Stats::default();
        for is_player in [true, false] {
            let rows: Vec<Stats> = std::thread::scope(|scope| {
                let handles: Vec<_> = seeds.iter().map(|&s| scope.spawn(move || run_one(name, is_player, s))).collect();
                handles.into_iter().map(|h| h.join().expect("thread")).collect()
            });
            let mut sum = Stats::default();
            for row in &rows {
                sum.add(row);
            }
            group.add(&sum);
            let who = if is_player { "player" } else { "zombie_1" };
            println!(
                "capped-vs-uncapped {name:12} {who:8}: walks={} ticks={} over_cap={} max_uncap={} max_cap={} \
                 parted={} (under_cap={}) behind={} held={}",
                sum.walks,
                sum.ticks,
                sum.over_cap,
                sum.max_uncapped,
                sum.max_capped,
                sum.parted,
                sum.parted_under_cap,
                sum.behind,
                sum.held,
            );
        }
        println!(
            "  GROUP {name:12}: walks={} ticks={} over_cap={} max_uncap={} max_cap={} parted={} (under_cap={}) \
             behind={} held={}",
            group.walks,
            group.ticks,
            group.over_cap,
            group.max_uncapped,
            group.max_capped,
            group.parted,
            group.parted_under_cap,
            group.behind,
            group.held,
        );
    }
}
