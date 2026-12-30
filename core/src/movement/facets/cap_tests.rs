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

/// Worst-case sweeps of an airborne falling tick that crosses `CAP` inside `fall(far, false)`:
/// - up to `CAP - 1` (383) sweeps before the piece that crosses `CAP`;
/// - `7` for the in-flight `piece` (`1` head + `5` X/Z + `1` drop);
/// - `68` for settling `borne` (`3` look + `65` `slides_little`).
///
/// The `far >= PROBE` fallback is unreachable here because `nowhere == TURNS` stops a zero-sink fall at `<= 64`, so
/// reaching `CAP` proves `fall.sank > 0`. Total: `383 + 7 + 68 = 458` (+74 past `CAP`).
const MAX_CAPPED_FALL: u32 = (CAP - 1) + 7 + 68;

/// Worst-case sweeps of a 30 Hz `step` tick on unedited ground (gravity 24 gives `far = 27_962 >= PROBE = 16_384`,
/// so the grounded-to-loose fallback is reachable):
/// - up to `CAP - 1` (383) sweeps before the in-flight operation that crosses `CAP`;
/// - `73` for `both` (`2` along + `1` down + `2` headrooms + `68` `borne`), setting `loose = true`; a leg's `go` (`1`)
///   + `follow` (`2` down + `67` `borne` with `self.on` set) takes `70`, and neither these nor a loose way's single
///     sweeps start once `over()`;
/// - `277` for settling with `loose = true` (leading `borne` skipped): capped `fall` (`1` first + `7` one piece = `8`)
///   + `borne` (`68`) + fallback `borne` at start (`68`) + `fall(PROBE, true)` (`65`) + `borne` (`68`).
///
/// Every other unedited 30 Hz path is smaller (`<= 458` airborne falling; `<= 383 + 71 + 68 = 522` grounded `!loose`,
/// since every kept move in `follow`/`climb`/`both`/`step_up` verifies bearing). Total: `383 + 73 + 277 = 733` (+349
/// past `CAP`). If an edit removes footing under a `grounded` body right before a tick with `far >= PROBE`, a refused
/// `both` (`73`, with its `2` headrooms) plus the leading `borne` (`68`) reaches the universal bound
/// `383 + 73 + 68 + 277 = 801`.
const MAX_CAPPED_STEP_30HZ: u32 = (CAP - 1) + 73 + 277;

/// Worst-case sweeps of a capped `step` tick at any tick rate (including when an edit removed footing under a
/// `grounded` body right before the tick): `<= 383` before crossing + `73` refused `both` + `68` leading `borne` +
/// `277` loose settling (`8` capped `fall` + `68` `borne` + `68` fallback `borne` + `65` `fall(PROBE, true)` + `68`
/// `borne`) = `801` (+417 past `CAP`).
const MAX_CAPPED_STEP_UNIVERSAL: u32 = (CAP - 1) + 73 + 68 + 277;

/// Worst-case sweeps for standalone `jump_clears` (`advance` `<= 383 + 73` plus the ungated `clears` layers).
fn max_capped_clears(reach: &Reach) -> u32 {
    let apex_layers = (reach.apex + VOXEL - 1) / VOXEL;
    (CAP - 1) + 73 + 3 * (apex_layers as u32 + 1)
}

/// Worst-case sweeps for 30 Hz `step_jumping` on unedited ground: `MAX_CAPPED_STEP_30HZ` plus the separate jump
/// allowance (`clears` layers plus the rising jump tick: `1` rise + `2` air legs + `<= 68` `borne` if roof-bonked).
fn max_capped_jump_30hz(reach: &Reach) -> u32 {
    let apex_layers = (reach.apex + VOXEL - 1) / VOXEL;
    MAX_CAPPED_STEP_30HZ + 3 * (apex_layers as u32 + 1) + 71
}

fn assert_capped_fall(sweeps: u32, label: &str) {
    assert!(sweeps <= MAX_CAPPED_FALL, "{label}: {sweeps} > {MAX_CAPPED_FALL}");
}

fn assert_capped_step_30hz(sweeps: u32, label: &str) {
    assert!(sweeps <= MAX_CAPPED_STEP_30HZ, "{label}: {sweeps} > {MAX_CAPPED_STEP_30HZ}");
}

fn assert_capped_step_universal(sweeps: u32, label: &str) {
    assert!(sweeps <= MAX_CAPPED_STEP_UNIVERSAL, "{label}: {sweeps} > {MAX_CAPPED_STEP_UNIVERSAL}");
}

fn assert_capped_clears(sweeps: u32, reach: &Reach, label: &str) {
    let bound = max_capped_clears(reach);
    assert!(sweeps <= bound, "{label}: {sweeps} > {bound}");
}

fn assert_capped_jump_30hz(sweeps: u32, reach: &Reach, label: &str) {
    let bound = max_capped_jump_30hz(reach);
    assert!(sweeps <= bound, "{label}: {sweeps} > {bound}");
}

fn assert_capped_kind_30hz(sweeps: u32, reach: &Reach, is_player: bool, label: &str) {
    if is_player {
        assert_capped_step_30hz(sweeps, label);
    } else {
        assert_capped_jump_30hz(sweeps, reach, label);
    }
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

#[derive(Default)]
struct PhaseWatch {
    sweeps: u32,
    last_follow: u32,
    last_step: u32,
    leading_borne: bool,
    fall_runs: u32,
    first_fall_y: Option<i32>,
    prev: Option<Purpose>,
}

impl Watch for PhaseWatch {
    fn swept(&mut self, why: Purpose, body: &Aabb, _: Axis, _: i32, _: Sweep) {
        self.sweeps += 1;
        if why == Purpose::Follow {
            self.last_follow = self.sweeps;
        }
        if why == Purpose::Step {
            self.last_step = self.sweeps;
        }
        if why == Purpose::Borne && self.last_step > 0 && self.fall_runs == 0 {
            self.leading_borne = true;
        }
        if why == Purpose::Fall && self.prev != Some(Purpose::Fall) {
            self.fall_runs += 1;
            self.first_fall_y.get_or_insert(body.low[1]);
        }
        self.prev = Some(why);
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
    assert_capped_step_30hz(cells.sweeps(), "capped gully tick");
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
    assert_capped_clears(cells.sweeps(), &reach, "capped gully jump_clears");
    assert_eq!(jump_watch.jump, 0, "capped tick asked for a jump");
    let mut shared_watch = Counter::default();
    let shared = step_jumping(&mut cells, &reach, &start, input, &gully, &mut shared_watch);
    assert_eq!(shared, next, "step_jumping differed from step on a capped tick");
    assert_eq!(cells.sweeps(), shared_watch.sweeps);
    assert_capped_jump_30hz(cells.sweeps(), &reach, "capped gully step_jumping");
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
            assert_capped_fall(cells.sweeps(), &format!("capped fall tick {tick}"));
            hit_cap = true;
        }
    }
    assert!(hit_cap, "steep slot fall never reached the 384-sweep cap");
}

/// Fix 1: a diagonal walk off a ledge whose first leg reaches the cap on the last sweep of `follow` (setting `loose`)
/// must not start the second leg's straight sweep into a wall on the other axis, must retain its Z position and
/// velocity, and must ask no jump. A rising jump's own legs in `step_jumping` remain unaffected when `afoot + clears`
/// has already reached the cap.
#[test]
fn a_capped_walk_that_goes_loose_starts_no_second_leg() {
    // Flat ledge at y = 0.5 m (voxel y = 0) for x <= 3 (x <= 2.0 m), dropping to air for x >= 4;
    // a 1-voxel-tall wall sits along z = 5 (z = 2.5..3.0 m, y = 0.5..1.0 m) across all x.
    let mut ground = ground_of([-1; 3], [2; 3], |_| -1.0);
    for x in 0..=3 {
        for z in 0..=7 {
            ground.set_mark([x, 0, z], Some(Mark::Whole));
        }
    }
    for x in 0..=7 {
        ground.set_mark([x, 1, 5], Some(Mark::Whole));
    }

    let habitus = MorkHabitus { ground_acceleration: 1e5, ..player() };
    let reach = Reach::of(&habitus, 30, LIMIT);
    // Radius 0.30 m: at x = 2.25, low.x = 1.95 (5 cm on ledge), high.z = 2.48 (2 cm before wall at z = 2.50).
    // Moving +x by ~0.118 m leaves the ledge; `follow` sweeps down (-PART), pulls back to `short` (~0.0524 m,
    // low.x = 2.0024 > 2.0, still over air), and sweeps down again (-PART) -> 3 sweeps total before returning loose.
    let start = ActorState {
        position: position([2.25, 0.5, 2.1875]),
        velocity: [0.0; 3],
        grounded: true,
        ..ActorState::default()
    };
    let input = ahead(8_192);

    // Measure the exact sweep count through `follow`'s last sweep by checking an uncapped step's Purpose::Follow.
    let mut probe_cells = Cells::new(LIMIT);
    probe_cells.set_cap(u32::MAX);
    let mut fc = PhaseWatch::default();
    let uncapped = step(&mut probe_cells, &reach, &start, input, &ground, &mut fc);
    assert!(fc.last_follow > 0, "expected follow sweeps off the ledge");
    // Uncapped, the loose second leg hits the Z wall at z = 2.50 - 0.30 = 2.20 m and zeroes velocity[2].
    assert_eq!(uncapped.velocity[2], 0.0, "expected uncapped loose second leg to hit the Z wall");

    // Lower the cap to `follow`'s last sweep: the second leg must NOT start.
    let mut cells = Cells::new(LIMIT);
    cells.set_cap(fc.last_follow);
    let mut watch = Counter::default();
    let capped = step(&mut cells, &reach, &start, input, &ground, &mut watch);
    assert_eq!(cells.sweeps(), watch.sweeps);
    assert_eq!(cells.outside(), 0);
    assert!(!overlaps(&mut cells, &habitus, &capped.position, &ground));
    let mut jw = Counter::default();
    let asks_jump = jump_clears(&mut cells, &reach, &start, input, &ground, &mut jw);
    assert!(
        capped.position.to(&start.position)[2] == 0.0
            && capped.velocity[2] > 3.0
            && !asks_jump
            && watch.ended == 0
            && jw.jump == 0,
        "capped loose tick ran second leg: dz={} vz={} jump_clears={asks_jump} ended={} jump_sweeps={}",
        capped.position.to(&start.position)[2],
        capped.velocity[2],
        watch.ended,
        jw.jump
    );
    let mut sjw = Counter::default();
    let jumped = step_jumping(&mut cells, &reach, &start, input, &ground, &mut sjw);
    assert_eq!(jumped, capped, "step_jumping differed from step when capped on loose first leg");
    assert_eq!(sjw.jump, 0);

    // Rising-jump path preserved: when `afoot + clears` reaches the cap before `step_jumping` runs its rising jump,
    // the jump tick still moves along both horizontal axes identically to an uncapped `step_jumping`.
    let mut jump_ground = ground_of([-1; 3], [2; 3], |_| -1.0);
    for x in 0..=7 {
        for z in 0..=7 {
            jump_ground.set_mark([x, 0, z], Some(Mark::Whole));
        }
        jump_ground.set_mark([x, 1, 5], Some(Mark::Whole));
        jump_ground.set_mark([x, 2, 5], Some(Mark::Whole));
    }
    let jstart = ActorState {
        position: position([1.5, 0.5, 2.18]),
        velocity: [0.0; 3],
        grounded: true,
        ..ActorState::default()
    };
    let mut c_uncap = Cells::new(LIMIT);
    c_uncap.set_cap(u32::MAX);
    let mut w_afoot = Counter::default();
    let _ = step(&mut c_uncap, &reach, &jstart, input, &jump_ground, &mut w_afoot);
    let mut w_j = Counter::default();
    assert!(jump_clears(&mut c_uncap, &reach, &jstart, input, &jump_ground, &mut w_j));
    let mut w_full = Counter::default();
    let expected_jump = step_jumping(&mut c_uncap, &reach, &jstart, input, &jump_ground, &mut w_full);
    assert!(expected_jump.velocity[1] > 0.0, "expected a rising jump");

    // Cap above `afoot` (so `afoot` stops at the wall normally) and at `afoot + clears` (so the rising jump begins
    // already `over()`).
    let mut c_cap = Cells::new(LIMIT);
    c_cap.set_cap(w_afoot.sweeps + 1);
    assert!(w_afoot.sweeps < w_j.sweeps, "expected clears to push past cap");
    let got_jump = step_jumping(&mut c_cap, &reach, &jstart, input, &jump_ground, &mut ());
    assert_eq!(got_jump, expected_jump, "cap suppressed the rising jump's horizontal legs");
}

/// Fix 2: at 30 Hz (`far = 27_962 >= PROBE = 16_384`), a grounded body that steps onto a steep V-chute, goes `loose`
/// in `follow`, and hits the cap there takes the line-310 fallback (`fall(PROBE, true)` after 1-piece `fall(far, false)`
/// touches with `sank == 0`), ending lower, clear, and within the 30 Hz bound (`MAX_CAPPED_STEP_30HZ = 733`,
/// settling `<= 277`).
#[test]
fn a_capped_30hz_walk_that_goes_loose_takes_the_fallback() {
    // Steep V-chute descending along +X at slope 1.5 (56.3° > 50° limit) with symmetric 56.3° side walls meeting
    // along z = 2.0 m (4 voxels), tucked just below a flat cube shelf at y = 4.0 m (voxel y = 7) for x <= 2.0 m.
    let mut ground = ground_of([-1, -1, -1], [2, 2, 2], |[x, y, z]| 7.0 - 1.5 * (x - 4.0) + 1.5 * (z - 4.0).abs() - y);
    for vx in 0..=3 {
        for vz in 1..=6 {
            ground.set_mark([vx, 7, vz], Some(Mark::Whole));
            for vy in 8..=13 {
                ground.set_mark([vx, vy, vz], Some(Mark::Nothing));
            }
        }
    }
    let habitus = MorkHabitus { ground_acceleration: 1e5, ..player() };
    let reach = Reach::of(&habitus, 30, LIMIT);
    let start = ActorState {
        position: position([2.25, 4.0, 2.0]),
        velocity: [0.0; 3],
        grounded: true,
        ..ActorState::default()
    };
    let input = ahead(16_384);

    // Confirm start is borne on the shelf and find the exact sweep count of `follow`'s last sweep.
    let mut probe = Cells::new(LIMIT);
    probe.set_cap(u32::MAX);
    assert!(rests_on(&mut probe, &reach, &start.position, &ground), "start must be borne on the shelf");

    let mut fw = PhaseWatch::default();
    let _ = step(&mut probe, &reach, &start, input, &ground, &mut fw);
    assert!(fw.last_follow > 0, "expected follow sweeps stepping onto the steep chute");

    // Cap right at `follow`'s last sweep so `fall(27_962, false)` enters already `over()`, takes 1 piece that
    // meets the opposing V-wall with `sank == 0`, and triggers the fallback `fall(PROBE, true)`.
    let mut cells = Cells::new(LIMIT);
    cells.set_cap(fw.last_follow);
    let mut watch = PhaseWatch::default();
    let end = step(&mut cells, &reach, &start, input, &ground, &mut watch);
    assert_eq!(cells.sweeps(), watch.sweeps);
    assert_eq!(cells.outside(), 0);
    assert!(!overlaps(&mut cells, &habitus, &end.position, &ground));
    assert!(!end.grounded, "steep V-chute should not bear: {end:?}");
    assert_eq!(
        watch.fall_runs, 2,
        "expected capped 1-piece fall followed by fallback fall(PROBE, true), saw {} fall runs (sweeps={})",
        watch.fall_runs, watch.sweeps
    );
    let settling = cells.sweeps() - fw.last_follow;
    assert!(settling <= 277, "loose settling overshot 277: {settling}");
    assert_capped_step_30hz(cells.sweeps(), "capped 30 Hz loose fallback");
    let fall_start_y = watch.first_fall_y.expect("entered Purpose::Fall");
    let end_y = (end.position.chunk[1] - start.position.chunk[1]) * (16 * VOXEL)
        + (end.position.offset[1] * METRE as f32).round() as i32;
    assert!(end_y < fall_start_y, "fallback did not sink below follow landing: end_y={end_y} start_y={fall_start_y}");
}

/// Exercises the universal capped-step ceiling (`MAX_CAPPED_STEP_UNIVERSAL = 801`) when an edit removes footing under
/// a `grounded` body right before a tick (at 30 Hz and 10 Hz): a refused `step_up` reaches the cap with `loose ==
/// false`, so settling runs both the leading `borne` and the `far >= PROBE` fall + fallback, ending clear, lower, and
/// within `<= 345` settling sweeps and `MAX_CAPPED_STEP_UNIVERSAL` overall.
#[test]
fn a_capped_step_with_footing_removed_stays_within_the_universal_ceiling() {
    // Steep V-chute descending along -X at 56.3° with a tall wall behind the climb at voxel x = 5 (x = 2.5..3.0 m)
    // that refuses `step_up` without setting `loose` while leaving the chute open down -X. Start with `grounded: true`
    // flush against the wall on the chute, as if an edit had just removed a supporting block under the feet.
    let mut ground = ground_of([-1, -1, -1], [2, 2, 2], |[x, y, z]| 7.0 + 1.5 * (x - 4.0) + 1.5 * (z - 4.0).abs() - y);
    for vz in 2..=5 {
        for vy in 8..=15 {
            ground.set_mark([5, vy, vz], Some(Mark::Whole));
        }
    }
    let habitus = MorkHabitus { ground_acceleration: 1e5, ..player() };
    let input = ahead(16_384);
    // Drop onto the chute at x = 2.20 m (flush against the x = 2.50 m wall, radius 0.30 m), then set `grounded = true`
    // to model footing just removed before the tick.
    let mut probe = Cells::new(LIMIT);
    probe.set_cap(u32::MAX);
    let drop_y = {
        let mut lo = 4.0_f32;
        let mut hi = 6.0_f32;
        for _ in 0..24 {
            let mid = f32::midpoint(lo, hi);
            if overlaps(&mut probe, &habitus, &position([2.20, mid, 2.0]), &ground) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        hi
    };
    let start = ActorState {
        position: position([2.20, drop_y, 2.0]),
        velocity: [0.0; 3],
        grounded: true,
        ..ActorState::default()
    };
    assert!(!overlaps(&mut probe, &habitus, &start.position, &ground), "start must be clear");
    let reach30 = Reach::of(&habitus, 30, LIMIT);
    assert!(!rests_on(&mut probe, &reach30, &start.position, &ground), "chute footing must be unborne");

    for hz in [30_u32, 10] {
        let reach = Reach::of(&habitus, hz, LIMIT);
        let mut pw = PhaseWatch::default();
        let _ = step(&mut probe, &reach, &start, input, &ground, &mut pw);
        assert!(pw.last_step > 0, "{hz} Hz: expected step_up attempt against the wall");

        let mut cells = Cells::new(LIMIT);
        cells.set_cap(pw.last_step);
        let mut watch = PhaseWatch::default();
        let end = step(&mut cells, &reach, &start, input, &ground, &mut watch);
        assert_eq!(cells.sweeps(), watch.sweeps, "{hz} Hz: counter != watch");
        assert_eq!(cells.outside(), 0, "{hz} Hz: read past reach");
        assert!(!overlaps(&mut cells, &habitus, &end.position, &ground), "{hz} Hz: overlap");
        assert!(!end.grounded, "{hz} Hz: steep chute should not bear");
        assert!(watch.leading_borne, "{hz} Hz: expected leading borne before fall");
        assert_eq!(watch.fall_runs, 2, "{hz} Hz: expected capped fall + PROBE fallback");
        let settling = cells.sweeps() - pw.last_step;
        assert!(settling <= 68 + 277, "{hz} Hz: universal settling {settling} > 345");
        assert_capped_step_universal(cells.sweeps(), &format!("{hz} Hz universal ceiling"));
        let start_y = (start.position.offset[1] * METRE as f32).round() as i32;
        let end_y = (end.position.chunk[1] - start.position.chunk[1]) * (16 * VOXEL)
            + (end.position.offset[1] * METRE as f32).round() as i32;
        assert!(end_y < start_y, "{hz} Hz: fallback did not sink: end_y={end_y} start_y={start_y}");
    }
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
            assert_capped_step_30hz(watch.sweeps, &format!("yaw {yaw} tick {tick}"));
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

/// The pinned strewn-patch start (`calm strewn player, seed 23, walk 11195, yaw 30655`) whose tick 19 reaches 272
/// sweeps and 34 borne looks: catches `CAP = 256` and uncounted looks deterministically in a few milliseconds.
fn pinned_strewn_start() -> ([f32; 3], u16) {
    let mut rng = Rng(23_u64.wrapping_mul(0x9e37_79b9).wrapping_add(11));
    let [ox, oy, oz] = CALM.origin.map(|c| c as f32 * VOXEL_METRES);
    let mut target = ([0.0; 3], 0_u16);
    for n in 0..=11_195 {
        let from = [
            ox + 8.0 + rng.to(160) as f32 / 10.0,
            oy + CALM.height as f32 * VOXEL_METRES,
            oz + 8.0 + rng.to(160) as f32 / 10.0,
        ];
        let yaw = rng.to(65_536) as u16;
        if n == 11_195 {
            target = (from, yaw);
        }
    }
    target
}

fn check_pinned_strewn_walk(cells_cap: &mut Cells, cells_uncap: &mut Cells) -> (u32, u32, u32) {
    let calm_strewn = CALM.store(true);
    let habitus = player();
    let reach = Reach::of(&habitus, 30, LIMIT);
    let (from, yaw) = pinned_strewn_start();
    let mut state = ActorState { position: position(from), grounded: false, ..ActorState::default() };
    for _ in 0..60 {
        state = step(cells_uncap, &reach, &state, MoveInput::neutral(), &calm_strewn, &mut ());
    }
    let input = ahead(yaw);
    let (mut capped, mut uncapped, mut max_sweeps, mut step_looks, mut jump_looks) =
        (state, state, 0_u32, 0_u32, 0_u32);
    for tick in 0..20 {
        let (mut jwc, mut jwu) = (Counter::default(), Counter::default());
        let jc = jump_clears(cells_cap, &reach, &capped, input, &calm_strewn, &mut jwc);
        let ju = jump_clears(cells_uncap, &reach, &uncapped, input, &calm_strewn, &mut jwu);
        assert_eq!(jc, ju, "pinned strewn walk tick {tick}: jump_clears differed");
        assert_eq!(cells_cap.sweeps(), jwc.sweeps);
        assert_eq!(cells_uncap.sweeps(), jwu.sweeps);
        assert_eq!(cells_cap.sweeps(), cells_uncap.sweeps());
        assert!(cells_cap.sweeps() < CAP, "pinned strewn jump_clears tick {tick}: {}", cells_cap.sweeps());
        assert_eq!(cells_cap.outside(), 0);
        jump_looks += jwc.looks;
        let (mut wc, mut wu) = (Counter::default(), Counter::default());
        capped = step(cells_cap, &reach, &capped, input, &calm_strewn, &mut wc);
        uncapped = step(cells_uncap, &reach, &uncapped, input, &calm_strewn, &mut wu);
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
        step_looks += wc.looks;
    }
    assert!(max_sweeps > 256, "pinned strewn walk did not exceed 256 sweeps (max {max_sweeps})");
    (max_sweeps, step_looks, jump_looks)
}

/// Section 12, 4c row 3: walks on the patches, untouched and strewn, once with the cap and once without: place, speed,
/// footing and the jump's answer match in every tick, and no tick reaches 384. Catches a cap of 256 and a look not
/// counted.
#[test]
fn capped_and_uncapped_patch_walks_agree_every_tick_and_stay_below_cap() {
    let mut cells_cap = Cells::new(LIMIT);
    let mut cells_uncap = Cells::new(LIMIT);
    cells_uncap.set_cap(u32::MAX);
    let (_, mut step_looks, mut jump_looks) = check_pinned_strewn_walk(&mut cells_cap, &mut cells_uncap);

    let mut rng = Rng(seed(49));
    for (patch, strewn) in [(&ROUGH, false), (&ROUGH, true), (&CALM, false), (&CALM, true)] {
        let ground = patch.store(strewn);
        let [ox, oy, oz] = patch.origin.map(|c| c as f32 * VOXEL_METRES);
        for is_player in [true, false] {
            let habitus = if is_player { player() } else { kind("zombie_1") };
            let reach = Reach::of(&habitus, 30, LIMIT);
            for w in 0..2 * scale() {
                let from = [
                    ox + 8.0 + rng.to(160) as f32 / 10.0,
                    oy + patch.height as f32 * VOXEL_METRES,
                    oz + 8.0 + rng.to(160) as f32 / 10.0,
                ];
                let yaw = rng.to(65_536) as u16;
                let mut state = ActorState { position: position(from), grounded: false, ..ActorState::default() };
                if overlaps(&mut cells_uncap, &habitus, &state.position, &ground) {
                    continue;
                }
                for _ in 0..60 {
                    state = step(&mut cells_uncap, &reach, &state, MoveInput::neutral(), &ground, &mut ());
                }
                let input = ahead(yaw);
                let (mut capped, mut uncapped) = (state, state);
                for tick in 0..40 {
                    let (mut jwc, mut jwu) = (Counter::default(), Counter::default());
                    let jc = jump_clears(&mut cells_cap, &reach, &capped, input, &ground, &mut jwc);
                    let ju = jump_clears(&mut cells_uncap, &reach, &uncapped, input, &ground, &mut jwu);
                    assert_eq!(jc, ju, "strewn={strewn} player={is_player} walk {w} tick {tick}: jump_clears differed");
                    assert_eq!(cells_cap.sweeps(), jwc.sweeps);
                    assert_eq!(cells_uncap.sweeps(), jwu.sweeps);
                    assert_eq!(
                        cells_cap.sweeps(),
                        cells_uncap.sweeps(),
                        "strewn={strewn} player={is_player} walk {w} tick {tick}: jump_clears sweep counts differed"
                    );
                    assert!(cells_cap.sweeps() < CAP, "patch jump_clears reached cap: {}", cells_cap.sweeps());
                    assert_eq!(cells_cap.outside(), 0);
                    jump_looks += jwc.looks;
                    let (mut wc, mut wu) = (Counter::default(), Counter::default());
                    if is_player {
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
                    step_looks += wc.looks;
                    let [px, _, pz] = metres(&uncapped);
                    if !((ox + 2.0..ox + 30.0).contains(&px) && (oz + 2.0..oz + 30.0).contains(&pz)) {
                        break;
                    }
                }
            }
        }
    }
    assert!(
        step_looks > 0 && jump_looks > 0,
        "expected borne looks in steps ({step_looks}) and jump_clears ({jump_looks})"
    );
}

/// Section 12, 4c row 4: the one walk held by the plain 384-sweep cap in the gully (`seed 11, zombie_1, walk 30`,
/// real start `[5.1215, 5.62151, 2.0]`, yaw 13124, 1.5 mm spare, 30 s). Ignored: the question whether a body is
/// borne between two steep sides costs too much to let it go on (B-PBPNAPI6NS5TVLIL).
#[test]
#[ignore = "9.508 m in 30 s with the cap of 384 sweeps, 19.358 m without it; B-PBPNAPI6NS5TVLIL"]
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
                assert_capped_jump_30hz(cells.sweeps(), &reach, &format!("held gully tick {tick}"));
            }
        }
        progress(&state)
    };
    let capped_m = run(false);
    let uncapped_m = run(true);
    // Half of nothing is nothing: two walks that stand still would pass.
    assert!(uncapped_m >= 5.0, "held gully walk moved {uncapped_m:.3} m in 30 s without the cap");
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
    // Includes the strewn calm walk (seed 23 walk 11195, yaw 30655) whose climb triggers dozens of borne looks.
    let (mut step_looks, mut jump_looks) = (0_u32, 0_u32);
    let calm_from = pinned_strewn_start();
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
            for warm in 0..60 {
                let mut w = Counter::default();
                state = step(&mut cells, &reach, &state, MoveInput::neutral(), &ground, &mut w);
                assert_eq!(cells.sweeps(), w.sweeps);
                assert_capped_step_30hz(cells.sweeps(), &format!("{} warm-up {warm}", patch.name));
                step_looks += w.looks;
            }
            let input = ahead(yaw);
            // Check replay counter == watch counter on 12 ticks.
            let mut rw = Counter::default();
            let replayed = replay(&mut cells, &reach, &state, (0..12).map(|_| input), &ground, &mut rw);
            assert!(replayed.is_some());
            assert_eq!(cells.sweeps(), rw.sweeps, "replay counter != watch");
            step_looks += rw.looks;

            for tick in 0..20 {
                let mut jw = Counter::default();
                let _ = jump_clears(&mut cells, &reach, &state, input, &ground, &mut jw);
                assert_eq!(cells.sweeps(), jw.sweeps, "jump_clears tick {tick}: counter != watch");
                assert_capped_clears(cells.sweeps(), &reach, &format!("{} jump_clears tick {tick}", patch.name));
                jump_looks += jw.looks;

                let mut sw = Counter::default();
                state = if is_player {
                    step(&mut cells, &reach, &state, input, &ground, &mut sw)
                } else {
                    step_jumping(&mut cells, &reach, &state, input, &ground, &mut sw)
                };
                assert_eq!(cells.sweeps(), sw.sweeps, "tick {tick}: counter != watch");
                assert_capped_kind_30hz(cells.sweeps(), &reach, is_player, &format!("{} tick {tick}", patch.name));
                assert_eq!(cells.outside(), 0);
                step_looks += sw.looks;
            }
        }
    }
    assert!(
        step_looks > 0 && jump_looks > 0,
        "expected borne looks in patch steps ({step_looks}) and jump_clears ({jump_looks})"
    );

    // 2) Capped gully walks (step, step_jumping, and capped replay) where borne looks fire dozens of times a tick.
    let gully = gully_band(0, 2);
    let habitus = narrow_habitus(kind("zombie_1"));
    let reach = Reach::of(&habitus, 30, LIMIT);
    let mut state = ActorState { position: position([1.0, 1.500_01, 2.0]), grounded: true, ..ActorState::default() };
    let input = ahead(12_000);
    let mut gully_looks = 0_u32;
    let mut capped_ticks = 0_u32;
    for tick in 0..10 {
        let mut sw = Counter::default();
        let next = step(&mut cells, &reach, &state, input, &gully, &mut sw);
        assert_eq!(cells.sweeps(), sw.sweeps, "gully step tick {tick}: counter != watch");
        assert_capped_step_30hz(cells.sweeps(), &format!("gully step tick {tick}"));
        gully_looks += sw.looks;
        capped_ticks += u32::from(cells.sweeps() >= CAP);

        let mut jw = Counter::default();
        let _ = step_jumping(&mut cells, &reach, &state, input, &gully, &mut jw);
        assert_eq!(cells.sweeps(), jw.sweeps, "gully step_jumping tick {tick}: counter != watch");
        assert_capped_jump_30hz(cells.sweeps(), &reach, &format!("gully step_jumping tick {tick}"));
        gully_looks += jw.looks;
        state = next;
    }
    let mut grw = Counter::default();
    let res = replay(&mut cells, &reach, &state, (0..60).map(|_| input), &gully, &mut grw);
    assert!(res.is_none());
    assert_eq!(cells.sweeps(), grw.sweeps, "gully replay counter != watch");
    assert_eq!(cells.sweeps(), REPLAY_SWEEPS);
    gully_looks += grw.looks;
    assert!(gully_looks > 0 && capped_ticks > 0, "expected capped gully ticks with borne looks");
}

#[derive(Default)]
struct CompareTally {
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

impl CompareTally {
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
    let mut rng = Rng(seed_val.wrapping_mul(0x9e37_79b9).wrapping_add(11));
    let mut store = patch.store(true);
    for _ in 0..500 {
        let [vx, vz] = [patch.origin[0] + 2 + rng.to(WIDTH - 4), patch.origin[2] + 2 + rng.to(WIDTH - 4)];
        let deep = 1 + rng.to(2);
        for dx in -1..=1 {
            for dz in -1..=1 {
                let top = (patch.origin[1]..patch.origin[1] + patch.height).rev().find(|&vy| {
                    let voxel = [vx + dx, vy, vz + dz];
                    let [cx, cy, cz] = voxel.map(|coord| coord.div_euclid(16));
                    store
                        .chunk(ChunkPos::new(cx, cy, cz))
                        .is_some_and(|chunk| chunk.filled(voxel.map(|coord| coord.rem_euclid(16) as usize)))
                });
                if let Some(top) = top {
                    for depth in 0..deep {
                        store.set_mark([vx + dx, top - depth, vz + dz], Some(Mark::Nothing));
                    }
                }
            }
        }
    }
    store
}

struct CompareContext<'a> {
    name: &'a str,
    patch: &'a Patch,
    ground: &'a Store,
    habitus: MorkHabitus,
    reach: Reach,
    is_player: bool,
    gully: bool,
    seed_val: u64,
}

fn compare_variant_tick(
    ctx: &CompareContext<'_>,
    cells: &mut Cells,
    from_s: ActorState,
    input: MoveInput,
    walk_idx: u32,
    tick: u32,
    variant: usize,
) -> (ActorState, bool, u32, u32) {
    let mut jwatch = Counter::default();
    let asks = jump_clears(cells, &ctx.reach, &from_s, input, ctx.ground, &mut jwatch);
    assert_eq!(
        cells.sweeps(),
        jwatch.sweeps,
        "{} seed {} walk {walk_idx} tick {tick} v={variant} jump_clears",
        ctx.name,
        ctx.seed_val
    );
    assert_eq!(cells.outside(), 0, "{} seed {} walk {walk_idx} tick {tick} jump_clears", ctx.name, ctx.seed_val);
    let clears_sweeps = cells.sweeps();
    if variant == 0 {
        assert_capped_clears(clears_sweeps, &ctx.reach, &format!("{} tick {tick} jump_clears", ctx.name));
    }
    let mut watch = Counter::default();
    let next = if ctx.is_player {
        step(cells, &ctx.reach, &from_s, input, ctx.ground, &mut watch)
    } else {
        step_jumping(cells, &ctx.reach, &from_s, input, ctx.ground, &mut watch)
    };
    assert_eq!(
        cells.sweeps(),
        watch.sweeps,
        "{} seed {} walk {walk_idx} tick {tick} v={variant}",
        ctx.name,
        ctx.seed_val
    );
    assert_eq!(cells.outside(), 0, "{} seed {} walk {walk_idx} tick {tick}", ctx.name, ctx.seed_val);
    assert!(
        !overlaps(cells, &ctx.habitus, &next.position, ctx.ground),
        "{} seed {} walk {walk_idx} tick {tick} overlap",
        ctx.name,
        ctx.seed_val
    );
    if !from_s.grounded && !next.grounded && from_s.velocity[1] <= 0.0 {
        assert!(
            next.position.to(&from_s.position)[1] >= -1e-6,
            "{} seed {} walk {walk_idx} tick {tick} rose without footing",
            ctx.name,
            ctx.seed_val
        );
    }
    (next, asks, clears_sweeps, cells.sweeps())
}

fn compare_one_walk(
    ctx: &CompareContext<'_>,
    cells: &mut [Cells],
    walk_idx: u32,
    yaw: u16,
    start: ActorState,
    tally: &mut CompareTally,
) {
    tally.walks += 1;
    let input = ahead(yaw);
    let mut both = [start; 2];
    let mut parted = false;
    let mut late = [start; 2];
    for tick in 0..120 {
        let mut told = [(both[0], false); 2];
        let mut clears_sweeps = [0_u32; 2];
        let mut step_sweeps = [0_u32; 2];
        for variant in 0..2 {
            let (next, asks, cs, ss) =
                compare_variant_tick(ctx, &mut cells[variant], both[variant], input, walk_idx, tick, variant);
            told[variant] = (next, asks);
            clears_sweeps[variant] = cs;
            step_sweeps[variant] = ss;
        }
        let [spent_cap, spent_uncap] = step_sweeps;
        assert_capped_kind_30hz(spent_cap, &ctx.reach, ctx.is_player, &format!("{} tick {tick}", ctx.name));
        tally.ticks += 1;
        tally.max_capped = tally.max_capped.max(spent_cap);
        tally.max_uncapped = tally.max_uncapped.max(spent_uncap);
        tally.over_cap += u32::from(spent_uncap >= CAP);
        if both[0] == both[1] {
            let state_under = told[0].0 != told[1].0 && spent_uncap < CAP;
            let asks_under = told[0].1 != told[1].1 && clears_sweeps[1] < CAP;
            if state_under || asks_under {
                tally.parted_under_cap += 1;
                println!(
                    "  PARTED UNDER CAP (state_under={state_under} {spent_uncap} vs {spent_cap}, \
                     asks_under={asks_under} clears {} vs {}): {} player={} seed {} \
                     walk {walk_idx} tick {tick} yaw {yaw} at {:?}",
                    clears_sweeps[1],
                    clears_sweeps[0],
                    ctx.name,
                    ctx.is_player,
                    ctx.seed_val,
                    metres(&both[1])
                );
            }
        }
        if !parted && told[0] != told[1] {
            parted = true;
            tally.parted += 1;
        }
        both = [told[0].0, told[1].0];
        if tick == 89 {
            late = both;
        }
        if !ctx.gully {
            let [px, _, pz] = metres(&both[1]);
            let [ox, _, oz] = ctx.patch.origin.map(|coord| coord as f32 * VOXEL_METRES);
            if !((ox + 2.0..ox + 30.0).contains(&px) && (oz + 2.0..oz + 30.0).contains(&pz)) {
                break;
            }
        }
    }
    if parted {
        let turn = f64::from(yaw) / 65_536.0 * std::f64::consts::TAU;
        let way = |from: &ActorState, to: &ActorState| {
            let by = from.position.to(&to.position);
            f64::from(by[0]) * turn.sin() + f64::from(by[2]) * turn.cos()
        };
        let on = both.map(|end| way(&start, &end));
        let last = [0, 1].map(|variant| way(&late[variant], &both[variant]));
        if on[0] < on[1] - 0.5 {
            tally.behind += 1;
            let held = last[0] < 0.05 && last[1] > 0.25;
            tally.held += u32::from(held);
            println!(
                "  BEHIND (held={held}): {} player={} seed {} walk {walk_idx} yaw {yaw} from {:?}: \
                 on={on:?} m last_1s={last:?}",
                ctx.name,
                ctx.is_player,
                ctx.seed_val,
                metres(&start)
            );
        }
    }
}

fn compare_seed(name: &str, is_player: bool, seed_val: u64) -> CompareTally {
    let mut rng = Rng(seed_val.wrapping_mul(0x9e37_79b9).wrapping_add(11));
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
    let ctx = CompareContext { name, patch, ground: &ground, habitus, reach, is_player, gully, seed_val };
    let mut cells = vec![Cells::new(LIMIT), Cells::new(LIMIT)];
    cells[1].set_cap(u32::MAX);
    let mut tally = CompareTally::default();
    let n_walks = if gully { 60 } else { 400 };
    for walk_idx in 0..n_walks {
        let from = if gully {
            let start_x = -2.0 + (walk_idx % 16) as f32 * 0.5 + rng.to(1000) as f32 / 4000.0;
            [start_x, start_x + 0.500_01, 2.0]
        } else {
            let [ox, oy, oz] = patch.origin.map(|coord| coord as f32 * VOXEL_METRES);
            [
                ox + 8.0 + rng.to(160) as f32 / 10.0,
                oy + patch.height as f32 * VOXEL_METRES,
                oz + 8.0 + rng.to(160) as f32 / 10.0,
            ]
        };
        let yaw = rng.to(65_536) as u16;
        let mut state = ActorState { position: position(from), grounded: gully, ..ActorState::default() };
        if overlaps(&mut cells[0], &habitus, &state.position, &ground) {
            continue;
        }
        if !gully {
            for warm in 0..60 {
                state = step(&mut cells[0], &ctx.reach, &state, MoveInput::neutral(), &ground, &mut ());
                assert_capped_step_30hz(
                    cells[0].sweeps(),
                    &format!("{name} seed {seed_val} walk {walk_idx} warm-up {warm}"),
                );
            }
        }
        compare_one_walk(&ctx, &mut cells, walk_idx, yaw, state, &mut tally);
    }
    tally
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
    for &seed_val in &seeds {
        assert!(![37, 41, 43, 53, 59, 61].contains(&seed_val), "forbidden holdout seed {seed_val}");
    }

    for name in ["rough", "rough strewn", "calm", "calm strewn", "rough dug", "calm dug", "gully"] {
        let mut group = CompareTally::default();
        for is_player in [true, false] {
            let rows: Vec<CompareTally> = std::thread::scope(|scope| {
                let handles: Vec<_> =
                    seeds.iter().map(|&s| scope.spawn(move || compare_seed(name, is_player, s))).collect();
                handles.into_iter().map(|h| h.join().expect("thread")).collect()
            });
            let mut sum = CompareTally::default();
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

/// Builds a gully store with side slope `side_deg` and crease line slope `line_deg`, crease at `z = 2.0 m`,
/// vertical base `y0`, and parallel roof at `y_floor(x, 2) + roof_offset` using `floor.max(roof)` (the same
/// field shape as `gully_band`).
fn probe_gully_store(side_deg: i32, line_deg: i32, y0: f64, roof_offset: f64, cx_low: i32, cx_high: i32) -> Store {
    let a = f64::from(line_deg).to_radians().tan();
    let b = f64::from(side_deg).to_radians().tan();
    let field = |[xm, ym, zm]: [f64; 3]| {
        let floor = y0 + a * xm + b * (zm - 2.0).abs() - ym;
        let roof = ym - (y0 + a * xm + roof_offset);
        floor.max(roof) * 2.0
    };
    let mut chunks = Vec::new();
    for cx in cx_low..cx_high {
        let x0 = f64::from(cx) * 8.0;
        let x1 = x0 + 8.0;
        let y_lo = (y0 + a * x0 - 2.0).div_euclid(8.0) as i32 - 1;
        let y_hi = (y0 + a * x1 + roof_offset + 4.0).div_euclid(8.0) as i32 + 2;
        for cy in y_lo..=y_hi {
            for cz in -1..=1 {
                chunks.push(ChunkPos::new(cx, cy, cz));
            }
        }
    }
    let mut store = Store::new(chunks.len());
    for at in chunks {
        store.insert(
            at,
            chunk_of(at, |node| {
                let depth = field(node.map(|c| f64::from(c) * 2.0));
                (depth * 256.0).round().clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
            }),
        );
    }
    store
}

/// Finds `(floor_y, headroom)` at `(x, z = 2.0)` inside `store` by scanning vertically around `y_est`, then
/// refining floor and roof via bisection.
fn find_gully_gap(cells: &mut Cells, hab: &MorkHabitus, store: &Store, x: f32, y_est: f32) -> Option<(f32, f32)> {
    let clear_y = (0..=4000_u32)
        .map(|k| y_est - 0.25 + k as f32 * 0.0005)
        .find(|&y| !overlaps(cells, hab, &position([x, y, 2.0]), store))?;
    let (mut lo, mut hi) = (clear_y - 0.5, clear_y);
    for _ in 0..24 {
        let mid = f32::midpoint(lo, hi);
        if overlaps(cells, hab, &position([x, mid, 2.0]), store) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let fy = hi;
    let (mut h_lo, mut h_hi) = (0.0_f32, 2.0_f32);
    for _ in 0..18 {
        let mid = f32::midpoint(h_lo, h_hi);
        if overlaps(cells, hab, &position([x, fy + mid, 2.0]), store) {
            h_hi = mid;
        } else {
            h_lo = mid;
        }
    }
    Some((fy, h_lo))
}

#[derive(Clone)]
struct HeldWalkCase {
    is_player: bool,
    side_deg: i32,
    line_deg: i32,
    spare_mm: f64,
    y0: f64,
    roof_offset: f64,
    start: [f32; 3],
    yaw: u16,
    last_4s: [f64; 2],
    on_4s: [f64; 2],
    on_30s: [f64; 2],
    last_30s: [f64; 2],
    still_held_30s: bool,
}

struct ProbeCellRow {
    is_player: bool,
    side_deg: i32,
    line_deg: i32,
    spare_mm: f64,
    min_hr_mm: f32,
    max_hr_mm: f32,
    stands_open: bool,
    stands: bool,
    walks: u32,
    walkable_uncap: u32,
    over_cap_walks: u32,
    max_uncap_sweeps: u32,
    max_cap_sweeps: u32,
    held_4s: u32,
    held_30s: u32,
    cases: Vec<HeldWalkCase>,
}

fn probe_step(
    cells: &mut Cells,
    reach: &Reach,
    state: &ActorState,
    input: MoveInput,
    ground: &Store,
    is_player: bool,
) -> ActorState {
    if is_player {
        step(cells, reach, state, input, ground, &mut ())
    } else {
        step_jumping(cells, reach, state, input, ground, &mut ())
    }
}

fn way_along(yaw: u16, from: &ActorState, to: &ActorState) -> f64 {
    let turn = f64::from(yaw) / 65_536.0 * std::f64::consts::TAU;
    let by = from.position.to(&to.position);
    f64::from(by[0]) * turn.sin() + f64::from(by[2]) * turn.cos()
}

fn body_stands_here(cells: &mut Cells, reach: &Reach, store: &Store, starts: &[[f32; 3]]) -> bool {
    starts.iter().any(|&p| {
        let mut s = ActorState { position: position(p), grounded: true, ..ActorState::default() };
        for _ in 0..120 {
            s = step(cells, reach, &s, MoveInput::neutral(), store, &mut ());
        }
        s.grounded && (metres(&s)[0] - p[0]).hypot(metres(&s)[2] - p[2]) < 0.05
    })
}

fn calibrate_gully_roof(
    cells: &mut Cells,
    hab: &MorkHabitus,
    side_deg: i32,
    line_deg: i32,
    spare_mm: f64,
) -> (f64, f64, f32, f32, f64) {
    let a = f64::from(line_deg).to_radians().tan();
    let b = f64::from(side_deg).to_radians().tan();
    let anal = f64::from(hab.height) + spare_mm / 1000.0 + (2.0 * a + b) * f64::from(hab.radius);
    let y0 = match (side_deg, line_deg) {
        (_, 0) => -1.0,
        (30, 45) => -0.25,
        (45, 45) => 1.0 - 0.5 * (f64::from(hab.height) + 0.0015 + 3.0 * f64::from(hab.radius)),
        (60, 45) => -1.70,
        _ => 0.0,
    };
    let (n_samp, dx_samp) = match line_deg {
        0 => (4_usize, 0.5),
        45 => (20_usize, 0.1),
        _ => (80_usize, 0.1),
    };
    let target = (spare_mm / 1000.0) as f32;
    let eval = |cells: &mut Cells, off: f64| -> (usize, f32, f32, f64) {
        let st = probe_gully_store(side_deg, line_deg, y0, off, -2, 3);
        let (mut fit, mut min_h, mut max_h, mut x_min) = (0, f32::INFINITY, 0.0_f32, 1.1215_f64);
        for i in 0..n_samp {
            let x = 0.05 + i as f64 * dx_samp;
            let y_est = (y0 + a * x + (a + b) * f64::from(hab.radius)) as f32;
            if let Some((_, hr)) = find_gully_gap(cells, hab, &st, x as f32, y_est) {
                fit += 1;
                if hr < min_h {
                    min_h = hr;
                    x_min = x;
                }
                max_h = max_h.max(hr);
            }
        }
        (fit, min_h, max_h, x_min)
    };
    let (mut lo, mut hi) = (anal - 0.25, anal + 2.0);
    for _ in 0..20 {
        let mid = f64::midpoint(lo, hi);
        let (fit, min_h, _, _) = eval(cells, mid);
        if fit == n_samp && min_h >= target {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let (_, min_h, max_h, x_min) = eval(cells, hi);
    (y0, hi, min_h * 1000.0, max_h * 1000.0, x_min)
}

#[allow(clippy::too_many_arguments, reason = "probe walk helper packs ground and body state")]
fn extend_held_30s(
    cells: &mut [Cells],
    hab: &MorkHabitus,
    reach: &Reach,
    big: &Store,
    start: ActorState,
    yaw: u16,
    is_player: bool,
) -> ([f64; 2], [f64; 2], bool) {
    let input = ahead(yaw);
    let (mut b30, mut l30) = ([start, start], [start, start]);
    for tick in 0..900_u32 {
        for v in 0..2 {
            b30[v] = probe_step(&mut cells[v], reach, &b30[v], input, big, is_player);
            assert_eq!(cells[v].outside(), 0, "probe 30s outside reach");
            if v == 0 {
                assert_capped_kind_30hz(cells[v].sweeps(), reach, is_player, "probe 30s");
            }
            assert!(!overlaps(&mut cells[v], hab, &b30[v].position, big), "probe 30s overlap");
        }
        if tick == 869 {
            l30 = b30;
        }
    }
    let on_30s = b30.map(|end| way_along(yaw, &start, &end));
    let last_30s = [0, 1].map(|v| way_along(yaw, &l30[v], &b30[v]));
    (on_30s, last_30s, last_30s[0] < 0.05 && last_30s[1] > 0.25)
}

/// Runs one 4 s capped-vs-uncapped probe walk; returns `(on_4s, last_4s, hit_cap)`.
#[allow(clippy::too_many_arguments, reason = "probe walk helper packs ground and body state")]
fn run_probe_walk_4s(
    cells: &mut [Cells],
    hab: &MorkHabitus,
    reach: &Reach,
    store: &Store,
    start: ActorState,
    yaw: u16,
    is_player: bool,
    row: &mut ProbeCellRow,
) -> ([f64; 2], [f64; 2], bool) {
    let input = ahead(yaw);
    let (mut both, mut late, mut hit_cap) = ([start, start], [start, start], false);
    for tick in 0..120_u32 {
        for v in 0..2 {
            both[v] = probe_step(&mut cells[v], reach, &both[v], input, store, is_player);
            let sw = cells[v].sweeps();
            assert_eq!(cells[v].outside(), 0, "probe outside reach");
            if v == 0 {
                assert_capped_kind_30hz(sw, reach, is_player, "probe 4s");
                row.max_cap_sweeps = row.max_cap_sweeps.max(sw);
                hit_cap |= sw >= CAP;
            } else {
                row.max_uncap_sweeps = row.max_uncap_sweeps.max(sw);
            }
            assert!(!overlaps(&mut cells[v], hab, &both[v].position, store), "probe overlap");
        }
        if tick == 89 {
            late = both;
        }
    }
    let on_4s = both.map(|end| way_along(yaw, &start, &end));
    let last_4s = [0, 1].map(|v| way_along(yaw, &late[v], &both[v]));
    (on_4s, last_4s, hit_cap)
}

fn probe_one_ground(is_player: bool, side_deg: i32, line_deg: i32) -> Vec<ProbeCellRow> {
    let hab = if is_player { player() } else { kind("zombie_1") };
    let reach = Reach::of(&hab, 30, LIMIT);
    let a = f64::from(line_deg).to_radians().tan();
    let b = f64::from(side_deg).to_radians().tan();
    let mut cells = vec![Cells::new(LIMIT), Cells::new(LIMIT)];
    cells[1].set_cap(u32::MAX);
    // Check whether the body can stand at rest in this gully with open sky (roof 20 m above floor).
    let open_store = probe_gully_store(side_deg, line_deg, 0.0, 20.0, -2, 3);
    let open_starts: Vec<[f32; 3]> = [1.1215_f64, 3.6215]
        .into_iter()
        .filter_map(|x| {
            let y_est = (a * x + (a + b) * f64::from(hab.radius)) as f32;
            find_gully_gap(&mut cells[1], &hab, &open_store, x as f32, y_est).map(|(fy, _)| [x as f32, fy, 2.0])
        })
        .collect();
    let stands_open = body_stands_here(&mut cells[1], &reach, &open_store, &open_starts);

    let mut out = Vec::new();
    for spare_mm in [1.5, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0] {
        let (y0, off, min_hr_mm, max_hr_mm, x_min) =
            calibrate_gully_roof(&mut cells[1], &hab, side_deg, line_deg, spare_mm);
        let store = probe_gully_store(side_deg, line_deg, y0, off, -5, 7);
        let xs = if line_deg == 0 || (line_deg == 45 && side_deg != 60) {
            [1.1215_f64, 3.6215_f64]
        } else {
            [x_min, x_min + 2.5]
        };
        let starts: Vec<[f32; 3]> = xs
            .into_iter()
            .filter_map(|x| {
                let y_est = (y0 + a * x + (a + b) * f64::from(hab.radius)) as f32;
                find_gully_gap(&mut cells[1], &hab, &store, x as f32, y_est).map(|(fy, _)| [x as f32, fy, 2.0])
            })
            .collect();
        let stands = body_stands_here(&mut cells[1], &reach, &store, &starts);
        let mut row = ProbeCellRow {
            is_player,
            side_deg,
            line_deg,
            spare_mm,
            min_hr_mm,
            max_hr_mm,
            stands_open,
            stands,
            walks: 0,
            walkable_uncap: 0,
            over_cap_walks: 0,
            max_uncap_sweeps: 0,
            max_cap_sweeps: 0,
            held_4s: 0,
            held_30s: 0,
            cases: Vec::new(),
        };
        let mut long_store: Option<Store> = None;
        for &p in &starts {
            let start = ActorState { position: position(p), grounded: true, ..ActorState::default() };
            for h_idx in 0..64_u16 {
                let yaw = h_idx * 1024;
                let (on_4s, last_4s, hit_cap) =
                    run_probe_walk_4s(&mut cells, &hab, &reach, &store, start, yaw, is_player, &mut row);
                row.walks += 1;
                row.over_cap_walks += u32::from(hit_cap);
                row.walkable_uncap += u32::from(last_4s[1] > 0.25);
                if last_4s[0] < 0.05 && last_4s[1] > 0.25 {
                    row.held_4s += 1;
                    let big = long_store.get_or_insert_with(|| probe_gully_store(side_deg, line_deg, y0, off, -22, 24));
                    let (on_30s, last_30s, still_held_30s) =
                        extend_held_30s(&mut cells, &hab, &reach, big, start, yaw, is_player);
                    row.held_30s += u32::from(still_held_30s);
                    row.cases.push(HeldWalkCase {
                        is_player,
                        side_deg,
                        line_deg,
                        spare_mm,
                        y0,
                        roof_offset: off,
                        start: p,
                        yaw,
                        last_4s,
                        on_4s,
                        on_30s,
                        last_30s,
                        still_held_30s,
                    });
                }
            }
        }
        out.push(row);
    }
    out
}

fn pick_held_followup<'a>(cases: &'a [&'a HeldWalkCase]) -> Vec<&'a HeldWalkCase> {
    let mut by_ground: Vec<Vec<&'a HeldWalkCase>> = Vec::new();
    for &c in cases {
        let key = (c.side_deg, c.line_deg);
        if let Some(g) = by_ground.iter_mut().find(|g| (g[0].side_deg, g[0].line_deg) == key) {
            g.push(c);
        } else {
            by_ground.push(vec![c]);
        }
    }
    // Within each ground, prioritise 30s-held walks first, then largest spare, then spread across spares/bodies.
    for g in &mut by_ground {
        g.sort_by(|a, b| {
            b.still_held_30s
                .cmp(&a.still_held_30s)
                .then_with(|| b.spare_mm.total_cmp(&a.spare_mm))
                .then_with(|| b.is_player.cmp(&a.is_player))
        });
    }
    let mut picked = Vec::new();
    let mut idx = 0;
    while picked.len() < 10 {
        let mut added = false;
        for g in &by_ground {
            if idx < g.len() && picked.len() < 10 {
                picked.push(g[idx]);
                added = true;
            }
        }
        if !added {
            break;
        }
        idx += 1;
    }
    picked
}

fn run_held_followup(picked: &[&HeldWalkCase]) {
    let mut cells = Cells::new(LIMIT);
    for (ci, c) in picked.iter().enumerate() {
        let hab = if c.is_player { player() } else { kind("zombie_1") };
        let reach = Reach::of(&hab, 30, LIMIT);
        let store = probe_gully_store(c.side_deg, c.line_deg, c.y0, c.roof_offset, -22, 24);
        let start = ActorState { position: position(c.start), grounded: true, ..ActorState::default() };
        let who = if c.is_player { "player" } else { "zombie_1" };

        let mut find_turn = |sign: f64| -> Option<f64> {
            for step_half in 1..=90 {
                let deg = f64::from(step_half) * 0.5;
                let dyaw = (sign * deg / 360.0 * 65_536.0).round() as i32;
                let tyaw = c.yaw.wrapping_add(dyaw as u16);
                let (mut s, mut late) = (start, start);
                for t in 0..120_u32 {
                    s = probe_step(&mut cells, &reach, &s, ahead(tyaw), &store, c.is_player);
                    assert_capped_kind_30hz(
                        cells.sweeps(),
                        &reach,
                        c.is_player,
                        &format!("followup turn [{ci}] t={t}"),
                    );
                    if t == 89 {
                        late = s;
                    }
                }
                if way_along(tyaw, &late, &s) >= 0.05 {
                    return Some(deg);
                }
            }
            None
        };
        let (turn_plus, turn_minus) = (find_turn(1.0), find_turn(-1.0));

        let (mut s_sway, mut l4, mut e4, mut l30) = (start, start, start, start);
        for t in 0..900_u32 {
            let phase = std::f64::consts::TAU * 2.0 * (f64::from(t) / 30.0);
            let dyaw = (2.0 / 360.0 * 65_536.0 * phase.sin()).round() as i32;
            let tyaw = c.yaw.wrapping_add(dyaw as u16);
            s_sway = probe_step(&mut cells, &reach, &s_sway, ahead(tyaw), &store, c.is_player);
            assert_capped_kind_30hz(cells.sweeps(), &reach, c.is_player, &format!("followup sway [{ci}] t={t}"));
            if t == 89 {
                l4 = s_sway;
            } else if t == 119 {
                e4 = s_sway;
            } else if t == 869 {
                l30 = s_sway;
            }
        }
        let (sway_on4, sway_last4) = (way_along(c.yaw, &start, &e4), way_along(c.yaw, &l4, &e4));
        let (sway_on30, sway_last30) = (way_along(c.yaw, &start, &s_sway), way_along(c.yaw, &l30, &s_sway));
        let sway_gets_on = sway_last4 >= 0.05 || sway_last30 >= 0.05;
        println!(
            "  [{ci}] {who} s={}° l={}° spare={:.1}mm yaw={} ({:.1}°) start={:?}: \
             4s_on=[{:.3},{:.3}]m 4s_last=[{:.4},{:.3}]m | 30s_on=[{:.3},{:.3}]m 30s_last=[{:.4},{:.3}]m (still={}) | \
             turn=(+{turn_plus:?}°, -{turn_minus:?}°) | sway±2°@2Hz: gets_on={sway_gets_on} \
             (4s={sway_on4:.3}m/last={sway_last4:.3}m, 30s={sway_on30:.3}m/last={sway_last30:.3}m)",
            c.side_deg,
            c.line_deg,
            c.spare_mm,
            c.yaw,
            f64::from(c.yaw) * 360.0 / 65_536.0,
            c.start,
            c.on_4s[0],
            c.on_4s[1],
            c.last_4s[0],
            c.last_4s[1],
            c.on_30s[0],
            c.on_30s[1],
            c.last_30s[0],
            c.last_30s[1],
            c.still_held_30s,
        );
    }
}

fn print_probe_summaries(all_rows: &[ProbeCellRow]) {
    println!("\n=== EXCLUDED UNSTANDABLE ROWS (body cannot stand at rest on neutral input) ===");
    for r in all_rows.iter().filter(|r| !r.stands) {
        let who = if r.is_player { "player" } else { "zombie_1" };
        println!(
            "  excluded: {who} s={}° l={}° spare={:.1}mm (open_sky_stands={}, held4s={} held30s={})",
            r.side_deg, r.line_deg, r.spare_mm, r.stands_open, r.held_4s, r.held_30s
        );
    }

    println!("\n=== SUMMARY BY ROOM TO SPARE (standing rows only; all rows in parens) ===");
    for spare_mm in [1.5, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0] {
        let m: Vec<&ProbeCellRow> = all_rows.iter().filter(|r| (r.spare_mm - spare_mm).abs() < 0.01).collect();
        let (sw, swu, sh4, sh30, aw, ah4) = m.iter().fold((0_u32, 0_u32, 0_u32, 0_u32, 0_u32, 0_u32), |a, r| {
            let st = u32::from(r.stands);
            (
                a.0 + r.walks * st,
                a.1 + r.walkable_uncap * st,
                a.2 + r.held_4s * st,
                a.3 + r.held_30s * st,
                a.4 + r.walks,
                a.5 + r.held_4s,
            )
        });
        println!(
            "  spare={spare_mm:5.1}mm: held_4s={sh4:3}/{sw:4} ({:.3}%, walkable={sh4}/{swu}) held_30s={sh30:2} (all={ah4}/{aw})",
            100.0 * f64::from(sh4) / f64::from(sw.max(1)),
        );
    }

    println!("\n=== SUMMARY BY GROUND (side, line; standing rows only) ===");
    for side_deg in [30, 45, 60] {
        for line_deg in [0, 15, 30, 45] {
            let m: Vec<&ProbeCellRow> =
                all_rows.iter().filter(|r| r.side_deg == side_deg && r.line_deg == line_deg).collect();
            let (mut lt_h, mut lt_w, mut lt_wu, mut ge_h, mut ge_w, mut ge_wu, mut st_n, mut open_n) =
                (0_u32, 0, 0, 0, 0, 0, 0, 0);
            for r in m {
                let st = u32::from(r.stands);
                st_n += st;
                open_n += u32::from(r.stands_open);
                if r.spare_mm < 10.0 {
                    lt_h += r.held_4s * st;
                    lt_w += r.walks * st;
                    lt_wu += r.walkable_uncap * st;
                } else {
                    ge_h += r.held_4s * st;
                    ge_w += r.walks * st;
                    ge_wu += r.walkable_uncap * st;
                }
            }
            println!(
                "  s={side_deg:2}° l={line_deg:2}°: open={open_n:2}/14 stands={st_n:2}/14 | \
                 <10mm held={lt_h:2}/{lt_w:3} (walkable={lt_wu:3}) | >=10mm held={ge_h:2}/{ge_w:4} (walkable={ge_wu:4})"
            );
        }
    }

    let (mut lt_h, mut lt_w, mut lt_wu, mut lt_30, mut ge_h, mut ge_w, mut ge_wu, mut ge_30) =
        (0_u32, 0, 0, 0, 0, 0, 0, 0);
    for r in all_rows.iter().filter(|r| r.stands) {
        if r.spare_mm < 10.0 {
            lt_h += r.held_4s;
            lt_w += r.walks;
            lt_wu += r.walkable_uncap;
            lt_30 += r.held_30s;
        } else {
            ge_h += r.held_4s;
            ge_w += r.walks;
            ge_wu += r.walkable_uncap;
            ge_30 += r.held_30s;
        }
    }
    let pct_all = 100.0 * f64::from(lt_h) / f64::from(lt_w.max(1));
    let pct_wu = 100.0 * f64::from(lt_h) / f64::from(lt_wu.max(1));
    let disproved = ge_h > 0 || pct_all > 1.0 || pct_wu > 1.0;
    println!("\n=== PRE-REGISTERED DISPROOF CHECK (standing grounds only) ===");
    println!("  >=10mm held: {ge_h}/{ge_w} (walkable={ge_wu}, held_30s={ge_30}) [threshold: 0]");
    println!(
        "  <10mm  held: {lt_h}/{lt_w} ({pct_all:.3}% all, {pct_wu:.3}% of {lt_wu} walkable, held_30s={lt_30}) [threshold: <= 1.000%]"
    );
    println!("  VERDICT: {}", if disproved { "DISPROVED (cannot recommend it stays)" } else { "HOLDS" });
}

/// Hand-run owner probe (step 4c fixes, section 2): tests player and `zombie_1` at their own size across gullies of
/// sides 30/45/60 deg and lines 0/15/30/45 deg under a parallel roof with 1.5..200 mm to spare, 64 headings x 2 cells.
#[test]
#[ignore = "run by hand: owner probe for how rare held gully walks are"]
fn gully_held_probe() {
    let jobs: Vec<(bool, i32, i32)> = [true, false]
        .into_iter()
        .flat_map(|p| [30, 45, 60].into_iter().flat_map(move |s| [0, 15, 30, 45].into_iter().map(move |l| (p, s, l))))
        .collect();
    let all_rows: Vec<ProbeCellRow> = std::thread::scope(|scope| {
        let handles: Vec<_> =
            jobs.into_iter().map(|(p, s, l)| scope.spawn(move || probe_one_ground(p, s, l))).collect();
        handles.into_iter().flat_map(|h| h.join().expect("probe thread")).collect()
    });

    println!("=== PROBE DETAIL (body, side, line, spare) ===");
    println!(
        "{:<8} {:>4} {:>4} {:>6} | {:>13} {:>4} {:>6} | {:>5} {:>5} {:>5} {:>7} {:>5} | {:>6} {:>6}",
        "body",
        "side",
        "line",
        "spare",
        "hr [min,max]",
        "open",
        "stands",
        "walks",
        "w_unc",
        "ovcap",
        "max_unc",
        "max_c",
        "held4s",
        "held30"
    );
    let mut standing_cases: Vec<&HeldWalkCase> = Vec::new();
    for r in &all_rows {
        let who = if r.is_player { "player" } else { "zombie_1" };
        println!(
            "{who:<8} {:>3}° {:>3}° {:>5.1}m | [{:>5.1},{:>6.1}] {:>4} {:>6} | {:>5} {:>5} {:>5} {:>7} {:>5} | {:>6} {:>6}",
            r.side_deg,
            r.line_deg,
            r.spare_mm,
            r.min_hr_mm,
            r.max_hr_mm,
            if r.stands_open { "yes" } else { "NO" },
            r.stands,
            r.walks,
            r.walkable_uncap,
            r.over_cap_walks,
            r.max_uncap_sweeps,
            r.max_cap_sweeps,
            r.held_4s,
            r.held_30s,
        );
        if r.stands {
            standing_cases.extend(r.cases.iter());
        }
    }

    print_probe_summaries(&all_rows);

    println!("\n=== FOLLOW-UP ON UP TO 10 HELD WALKS (standing grounds, spread across grounds) ===");
    println!("  total standing held_4s cases: {}", standing_cases.len());
    let picked = pick_held_followup(&standing_cases);
    run_held_followup(&picked);
}
