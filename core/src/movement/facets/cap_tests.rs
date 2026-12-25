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
/// - `70` for `go` (`1`) + `follow` (`2` down + `67` `borne` with `self.on` set), setting `loose = true` (after
///   Fix 1 no loose second leg starts once `over()`, shrinking this path from 71 to 70);
/// - `277` for settling with `loose = true` (leading `borne` skipped): capped `fall` (`1` first + `7` one piece = `8`)
///   + `borne` (`68`) + fallback `borne` at start (`68`) + `fall(PROBE, true)` (`65`) + `borne` (`68`).
///
/// Every other unedited 30 Hz path is smaller (`<= 458` airborne falling; `<= 383 + 71 + 68 = 522` grounded `!loose`,
/// since every kept move in `follow`/`climb`/`step_up` verifies bearing). Total: `383 + 70 + 277 = 730` (+346 past
/// `CAP`). If an edit removes footing under a `grounded` body right before a tick with `far >= PROBE`, a refused
/// `climb` or `step_up` (`71`) plus the leading `borne` (`68`) reaches the universal bound `383 + 71 + 68 + 277 = 799`
/// (shrunk from 800 by Fix 1 and `step_up`'s `self.on` cache).
const MAX_CAPPED_STEP_30HZ: u32 = (CAP - 1) + 70 + 277;

/// Worst-case sweeps of a capped `step` tick at any tick rate (including when an edit removed footing under a
/// `grounded` body right before the tick): `<= 383` before crossing + `71` refused `climb` or `step_up` with
/// `self.on` + `68` leading `borne` + `277` loose settling (`8` capped `fall` + `68` `borne` + `68` fallback `borne`
/// + `65` `fall(PROBE, true)` + `68` `borne`) = `799` (+415 past `CAP`).
const MAX_CAPPED_STEP_UNIVERSAL: u32 = (CAP - 1) + 71 + 68 + 277;

/// Worst-case sweeps for standalone `jump_clears` (`advance` `<= 383 + 71` plus the ungated `clears` layers).
fn max_capped_clears(reach: &Reach) -> u32 {
    let apex_layers = (reach.apex + VOXEL - 1) / VOXEL;
    (CAP - 1) + 71 + 3 * (apex_layers as u32 + 1)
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
pub(super) fn gully_band(cx_low: i32, cx_high: i32) -> Store {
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

pub(super) fn narrow_habitus(base: MorkHabitus) -> MorkHabitus {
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
/// touches with `sank == 0`), ending lower, clear, and within the 30 Hz bound (`MAX_CAPPED_STEP_30HZ = 730`,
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

/// Exercises the universal capped-step ceiling (`MAX_CAPPED_STEP_UNIVERSAL = 799`) when an edit removes footing under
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

/// The pinned strewn-patch start (`calm strewn player, seed 23, walk 344, yaw 46757`) whose tick 15 reaches 360 sweeps
/// and 19 borne looks: catches `CAP = 256` and uncounted looks deterministically in a few milliseconds.
fn pinned_strewn_start() -> ([f32; 3], u16) {
    let mut rng = Rng(23_u64.wrapping_mul(0x9e37_79b9).wrapping_add(11));
    let [ox, oy, oz] = CALM.origin.map(|c| c as f32 * VOXEL_METRES);
    let mut target = ([0.0; 3], 0_u16);
    for n in 0..=344 {
        let from = [
            ox + 8.0 + rng.to(160) as f32 / 10.0,
            oy + CALM.height as f32 * VOXEL_METRES,
            oz + 8.0 + rng.to(160) as f32 / 10.0,
        ];
        let yaw = rng.to(65_536) as u16;
        if n == 344 {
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
/// real start `[5.1215, 5.62151, 2.0]`, yaw 13124, 1.5 mm spare, 30 s). Ignored until step 4c2 settles the bearing
/// question between steep sides.
#[test]
#[ignore = "held by plain 384-sweep cap (0.036 m vs 28.066 m in 30 s); addressed in step 4c2"]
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
    let res = replay(&mut cells, &reach, &state, (0..20).map(|_| input), &gully, &mut grw);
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
    cells: &mut [Cells; 2],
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
    let mut cells = [Cells::new(LIMIT), Cells::new(LIMIT)];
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
pub(super) fn probe_gully_store(
    side_deg: i32,
    line_deg: i32,
    y0: f64,
    roof_offset: f64,
    cx_low: i32,
    cx_high: i32,
) -> Store {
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

pub(super) fn calibrate_gully_roof(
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
    cells: &mut [Cells; 2],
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
    cells: &mut [Cells; 2],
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
    let mut cells = [Cells::new(LIMIT), Cells::new(LIMIT)];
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

fn gully_habitus_spare(base: MorkHabitus, spare_mm: f64) -> MorkHabitus {
    if (spare_mm - 1.5).abs() < 1e-6 {
        narrow_habitus(base)
    } else {
        MorkHabitus { radius: 0.25, height: (3.25 - spare_mm / 1000.0) as f32, terminal_speed: 30.0, ..base }
    }
}

/// Temporary diagnostic for Answer-2 §1: Is the 1.5 mm held walk the walk's and not the cap's?
#[test]
#[ignore = "temporary diagnostic for Answer-2 section 1"]
fn diag_a2_sec1_walk_vs_cap() {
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
    let mut cells = Cells::new(LIMIT);
    let mut state = start;
    let mut last_cap: Option<(u32, ActorState, u32)> = None;
    let mut cap_ticks = Vec::new();
    for tick in 0..900_u32 {
        state = step_jumping(&mut cells, &reach, &state, input, &ground, &mut ());
        let sw = cells.sweeps();
        if sw >= CAP {
            cap_ticks.push((tick, sw));
            last_cap = Some((tick, state, sw));
        }
    }
    let total_m = way_along(yaw, &start, &state);
    println!("A2-SEC1 initial 30s capped: total_m={total_m:.4} m, capped_ticks={cap_ticks:?}");
    let (last_tick, post_cap, last_sw) = last_cap.expect("expected at least one tick reaching CAP");
    println!(
        "A2-SEC1 post_cap after tick {last_tick} ({last_sw} sw): pos={:?} vel={:?} grounded={}",
        metres(&post_cap),
        post_cap.velocity,
        post_cap.grounded
    );

    let mut c_cap = Cells::new(LIMIT);
    let mut c_uncap = Cells::new(LIMIT);
    c_uncap.set_cap(u32::MAX);
    let (mut s_cap, mut s_uncap) = (post_cap, post_cap);
    let (mut diff_ticks, mut max_unit_diff, mut max_sw_cap, mut max_sw_uncap) = (0_u32, 0_i32, 0_u32, 0_u32);
    for tick in 0..900_u32 {
        s_cap = step_jumping(&mut c_cap, &reach, &s_cap, input, &ground, &mut ());
        s_uncap = step_jumping(&mut c_uncap, &reach, &s_uncap, input, &ground, &mut ());
        max_sw_cap = max_sw_cap.max(c_cap.sweeps());
        max_sw_uncap = max_sw_uncap.max(c_uncap.sweeps());
        if s_cap != s_uncap {
            if diff_ticks < 5 {
                println!(
                    "  DIFF tick {tick}: cap_sw={} uncap_sw={} cap={:?} uncap={:?}",
                    c_cap.sweeps(),
                    c_uncap.sweeps(),
                    metres(&s_cap),
                    metres(&s_uncap)
                );
            }
            diff_ticks += 1;
            let d = s_cap.position.to(&s_uncap.position);
            for c in d {
                max_unit_diff = max_unit_diff.max((c.abs() * METRE as f32).round() as i32);
            }
        }
    }
    let cap_m = way_along(yaw, &post_cap, &s_cap);
    let uncap_m = way_along(yaw, &post_cap, &s_uncap);
    println!(
        "A2-SEC1 30s from post_cap: cap_m={cap_m:.6} m uncap_m={uncap_m:.6} m delta={:.6} m | \
         diff_ticks={diff_ticks} max_unit_diff={max_unit_diff} max_sw_cap={max_sw_cap} max_sw_uncap={max_sw_uncap}",
        uncap_m - cap_m
    );
}

/// Temporary diagnostic for Answer-2 §3: side opening across 10, 20, 50, 200 mm, capped and uncapped.
#[test]
#[ignore = "temporary diagnostic for Answer-2 section 3"]
fn diag_a2_sec3_side_opening() {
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
    let mut failures = 0_u32;
    for spare_mm in [10.0_f64, 20.0, 50.0, 200.0] {
        let habitus = gully_habitus_spare(player(), spare_mm);
        let reach = Reach::of(&habitus, 30, LIMIT);
        let mut probe = Cells::new(LIMIT);
        let gap = find_gully_gap(&mut probe, &habitus, &ground, 1.0, 1.500_01);
        println!("=== A2-SEC3 spare={spare_mm:.1}mm (measured gap={gap:?}) ===");
        for uncapped in [false, true] {
            let mut cells = Cells::new(LIMIT);
            if uncapped {
                cells.set_cap(u32::MAX);
            }
            for yaw in [14_000_u16, 12_000, 10_000, 8_192, 6_000] {
                let mut state =
                    ActorState { position: position([1.0, 1.500_01, 2.0]), grounded: true, ..ActorState::default() };
                let input = ahead(yaw);
                let (mut dear, mut max_sw, mut out) = (0_u32, 0_u32, None);
                for tick in 0..400_u32 {
                    state = step(&mut cells, &reach, &state, input, &ground, &mut ());
                    let sw = cells.sweeps();
                    max_sw = max_sw.max(sw);
                    dear += u32::from(sw >= CAP);
                    if metres(&state)[2] > 5.0 {
                        out = Some(tick);
                        break;
                    }
                }
                if out.is_none() {
                    failures += 1;
                }
                println!(
                    "  spare={spare_mm:5.1}mm uncap={uncapped:<5} yaw={yaw:5}: out={out:?} dear={dear:3} max_sw={max_sw:3} end={:?}",
                    metres(&state)
                );
            }
        }
    }
    println!("A2-SEC3 total failures across 4 spares x 5 yaws x 2 modes: {failures}");

    // Also test lower caps at 20 mm spare to see where ticks reach the cap on all 5 headings while exiting.
    let habitus = gully_habitus_spare(player(), 20.0);
    let reach = Reach::of(&habitus, 30, LIMIT);
    println!("=== A2-SEC3 20mm cap sweep ===");
    for test_cap in [32_u32, 48, 64, 80, 96, 128] {
        let mut cells = Cells::new(LIMIT);
        cells.set_cap(test_cap);
        let mut summary = Vec::new();
        for yaw in [14_000_u16, 12_000, 10_000, 8_192, 6_000] {
            let mut state =
                ActorState { position: position([1.0, 1.500_01, 2.0]), grounded: true, ..ActorState::default() };
            let input = ahead(yaw);
            let (mut dear, mut max_sw, mut out) = (0_u32, 0_u32, None);
            for tick in 0..400_u32 {
                state = step(&mut cells, &reach, &state, input, &ground, &mut ());
                let sw = cells.sweeps();
                max_sw = max_sw.max(sw);
                dear += u32::from(sw >= test_cap);
                if metres(&state)[2] > 5.0 {
                    out = Some(tick);
                    break;
                }
            }
            summary.push(format!("{yaw}:{out:?}/d={dear}/m={max_sw}"));
        }
        println!("  cap={test_cap:3}: {}", summary.join("  "));
    }
}

/// Temporary diagnostic for Answer-2 §2 part A: 720 bench gully walks across spares, 4s and 30s.
#[test]
#[ignore = "temporary diagnostic for Answer-2 section 2 bench gully"]
fn diag_a2_sec2_bench_gully() {
    #[allow(clippy::disallowed_methods, reason = "diagnostic tag")]
    let tag = std::env::var("MORK_DIAG_TAG").unwrap_or_else(|_| "new".to_owned());
    #[allow(clippy::disallowed_methods, reason = "diagnostic spares")]
    let spares: Vec<f64> = std::env::var("MORK_DIAG_SPARES")
        .unwrap_or_else(|_| "1.5,10,20,50,200".to_owned())
        .split(',')
        .map(|s| s.trim().parse().expect("spare"))
        .collect();
    let seeds = [1_u64, 7, 11, 23, 31, 47];
    let ground = gully_band(-22, 24);
    let ground_ref = &ground;

    for spare_mm in spares {
        let mut results: [Vec<(u32, bool, u64, u32, u16, f64, f64, f64, f64, u32, u32)>; 2] = [Vec::new(), Vec::new()];
        for (v_idx, uncapped) in [false, true].into_iter().enumerate() {
            let jobs: Vec<(bool, u64)> =
                [true, false].into_iter().flat_map(|p| seeds.into_iter().map(move |s| (p, s))).collect();
            let rows: Vec<Vec<(u32, bool, u64, u32, u16, f64, f64, f64, f64, u32, u32)>> =
                std::thread::scope(|scope| {
                    let handles: Vec<_> = jobs
                        .into_iter()
                        .enumerate()
                        .map(|(job_i, (is_player, seed_val))| {
                            scope.spawn(move || {
                                let base_h = if is_player { player() } else { kind("zombie_1") };
                                let hab = gully_habitus_spare(base_h, spare_mm);
                                let reach = Reach::of(&hab, 30, LIMIT);
                                let mut cells = Cells::new(LIMIT);
                                if uncapped {
                                    cells.set_cap(u32::MAX);
                                }
                                let mut rng = Rng(seed_val.wrapping_mul(0x9e37_79b9).wrapping_add(11));
                                let mut out = Vec::with_capacity(60);
                                for walk_idx in 0..60_u32 {
                                    let start_x = -2.0 + (walk_idx % 16) as f32 * 0.5 + rng.to(1000) as f32 / 4000.0;
                                    let from = [start_x, start_x + 0.500_01, 2.0];
                                    let yaw = rng.to(65_536) as u16;
                                    let start = ActorState {
                                        position: position(from),
                                        grounded: true,
                                        ..ActorState::default()
                                    };
                                    assert!(
                                        !overlaps(&mut cells, &hab, &start.position, ground_ref),
                                        "overlap at start spare={spare_mm} seed={seed_val} walk={walk_idx}"
                                    );
                                    let input = ahead(yaw);
                                    let (mut s, mut s89, mut s119, mut s869) = (start, start, start, start);
                                    let (mut cap_ticks, mut max_sw) = (0_u32, 0_u32);
                                    for tick in 0..900_u32 {
                                        s = probe_step(&mut cells, &reach, &s, input, ground_ref, is_player);
                                        let sw = cells.sweeps();
                                        max_sw = max_sw.max(sw);
                                        cap_ticks += u32::from(sw >= CAP);
                                        assert_eq!(
                                            cells.outside(),
                                            0,
                                            "outside spare={spare_mm} seed={seed_val} walk={walk_idx} tick={tick}"
                                        );
                                        if tick == 89 {
                                            s89 = s;
                                        } else if tick == 119 {
                                            s119 = s;
                                        } else if tick == 869 {
                                            s869 = s;
                                        }
                                    }
                                    let on4 = way_along(yaw, &start, &s119);
                                    let last4 = way_along(yaw, &s89, &s119);
                                    let on30 = way_along(yaw, &start, &s);
                                    let last30 = way_along(yaw, &s869, &s);
                                    out.push((
                                        job_i as u32 * 60 + walk_idx,
                                        is_player,
                                        seed_val,
                                        walk_idx,
                                        yaw,
                                        on4,
                                        last4,
                                        on30,
                                        last30,
                                        cap_ticks,
                                        max_sw,
                                    ));
                                }
                                out
                            })
                        })
                        .collect();
                    handles.into_iter().map(|h| h.join().expect("thread")).collect()
                });
            let flat: Vec<_> = rows.into_iter().flatten().collect();
            let path = format!(
                "/scratch/agent1/mork/facet-body/U-DTHOFXEEUHXOL5IO-step4c2-build-gully720-{tag}-{spare_mm:.1}-{}.txt",
                if uncapped { "uncap" } else { "cap" }
            );
            let mut text = String::new();
            for r in &flat {
                use std::fmt::Write;
                let _ = writeln!(
                    text,
                    "{} {} {} {} {} {:.6} {:.6} {:.6} {:.6} {} {}",
                    r.0, r.1 as u8, r.2, r.3, r.4, r.5, r.6, r.7, r.8, r.9, r.10
                );
            }
            std::fs::write(&path, text).expect("write gully720");
            results[v_idx] = flat;
        }
        let (cap, uncap) = (&results[0], &results[1]);
        let mut h4 = 0_u32;
        let mut h30_from4 = 0_u32;
        let mut h30_all = 0_u32;
        let mut stall4_c = 0_u32;
        let mut stall4_u = 0_u32;
        let mut stall30_c = 0_u32;
        let mut stall30_u = 0_u32;
        let mut mov4_u = 0_u32;
        let mut mov30_u = 0_u32;
        let mut max_c = 0_u32;
        let mut max_u = 0_u32;
        for (c, u) in cap.iter().zip(uncap.iter()) {
            max_c = max_c.max(c.10);
            max_u = max_u.max(u.10);
            stall4_c += u32::from(c.6 < 0.05);
            stall4_u += u32::from(u.6 < 0.05);
            stall30_c += u32::from(c.8 < 0.05);
            stall30_u += u32::from(u.8 < 0.05);
            mov4_u += u32::from(u.6 > 0.25);
            mov30_u += u32::from(u.8 > 0.25);
            let is_h4 = c.6 < 0.05 && u.6 > 0.25;
            let is_h30 = c.8 < 0.05 && u.8 > 0.25;
            if is_h4 {
                h4 += 1;
                if is_h30 {
                    h30_from4 += 1;
                }
                if spare_mm >= 10.0 || h4 <= 25 {
                    println!(
                        "  HELD({tag} {spare_mm:.1}mm) id={} p={} s={} w={} yaw={}: \
                         4s=({:.3},{:.3}) last4=({:.4},{:.3}) 30s=({:.3},{:.3}) last30=({:.4},{:.3}) cap_t={}",
                        c.0, c.1, c.2, c.3, c.4, c.5, u.5, c.6, u.6, c.7, u.7, c.8, u.8, c.9
                    );
                }
            }
            if is_h30 {
                h30_all += 1;
            }
        }
        println!(
            "A2-SEC2-GULLY tag={tag} spare={spare_mm:5.1}mm: held_4s={h4}/720 held_30s(from4)={h30_from4} \
             held_30s(all)={h30_all} | stall4(c={stall4_c},u={stall4_u}) mov4_u={mov4_u} | \
             stall30(c={stall30_c},u={stall30_u}) mov30_u={mov30_u} | max_sw(c={max_c},u={max_u})"
        );
    }
}

/// Temporary diagnostic for Answer-2 §2 part B: all probe grounds >= 10 mm for 30 s.
#[test]
#[ignore = "temporary diagnostic for Answer-2 section 2 probe 30s"]
fn diag_a2_sec2_probe_30s() {
    #[allow(clippy::disallowed_methods, reason = "diagnostic tag")]
    let tag = std::env::var("MORK_DIAG_TAG").unwrap_or_else(|_| "new".to_owned());
    #[allow(clippy::disallowed_methods, reason = "diagnostic mode")]
    let uncapped = std::env::var("MORK_DIAG_UNCAP").is_ok_and(|v| v == "1");
    let jobs: Vec<(bool, i32, i32)> = [true, false]
        .into_iter()
        .flat_map(|p| [30, 45, 60].into_iter().flat_map(move |s| [0, 15, 30, 45].into_iter().map(move |l| (p, s, l))))
        .collect();
    let all_lines: Vec<Vec<String>> = std::thread::scope(|scope| {
        let handles: Vec<_> = jobs
            .into_iter()
            .enumerate()
            .map(|(g_idx, (is_player, side_deg, line_deg))| {
                scope.spawn(move || {
                    let hab = if is_player { player() } else { kind("zombie_1") };
                    let reach = Reach::of(&hab, 30, LIMIT);
                    let a = f64::from(line_deg).to_radians().tan();
                    let b = f64::from(side_deg).to_radians().tan();
                    let mut cells = Cells::new(LIMIT);
                    let mut cal_cells = Cells::new(LIMIT);
                    cal_cells.set_cap(u32::MAX);
                    if uncapped {
                        cells.set_cap(u32::MAX);
                    }
                    let mut lines = Vec::new();
                    for (s_idx, spare_mm) in [10.0_f64, 20.0, 50.0, 100.0, 200.0].into_iter().enumerate() {
                        let (y0, off, _, _, x_min) =
                            calibrate_gully_roof(&mut cal_cells, &hab, side_deg, line_deg, spare_mm);
                        let big = probe_gully_store(side_deg, line_deg, y0, off, -22, 24);
                        let xs = if line_deg == 0 || (line_deg == 45 && side_deg != 60) {
                            [1.1215_f64, 3.6215_f64]
                        } else {
                            [x_min, x_min + 2.5]
                        };
                        let starts: Vec<[f32; 3]> = xs
                            .into_iter()
                            .filter_map(|x| {
                                let y_est = (y0 + a * x + (a + b) * f64::from(hab.radius)) as f32;
                                find_gully_gap(&mut cal_cells, &hab, &big, x as f32, y_est)
                                    .map(|(fy, _)| [x as f32, fy, 2.0])
                            })
                            .collect();
                        let stands = body_stands_here(&mut cal_cells, &reach, &big, &starts);
                        let row_id = g_idx * 5 + s_idx;
                        for (st_i, &p) in starts.iter().enumerate() {
                            let start = ActorState { position: position(p), grounded: true, ..ActorState::default() };
                            for h_idx in 0..64_u16 {
                                let yaw = h_idx * 1024;
                                let input = ahead(yaw);
                                let (mut s, mut s869) = (start, start);
                                let mut max_sw = 0_u32;
                                for tick in 0..900_u32 {
                                    s = probe_step(&mut cells, &reach, &s, input, &big, is_player);
                                    max_sw = max_sw.max(cells.sweeps());
                                    if tick == 869 {
                                        s869 = s;
                                    }
                                }
                                let on30 = way_along(yaw, &start, &s);
                                let last30 = way_along(yaw, &s869, &s);
                                lines.push(format!(
                                    "{row_id} {} {side_deg} {line_deg} {spare_mm:.1} {} {} {yaw} {on30:.6} {last30:.6} {max_sw}",
                                    is_player as u8, stands as u8, st_i * 64 + usize::from(h_idx)
                                ));
                            }
                        }
                    }
                    lines
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("probe30s thread")).collect()
    });
    let path = format!(
        "/scratch/agent1/mork/facet-body/U-DTHOFXEEUHXOL5IO-step4c2-build-probe30s-{tag}-{}.txt",
        if uncapped { "uncap" } else { "cap" }
    );
    let body = all_lines.into_iter().flatten().collect::<Vec<_>>().join("\n") + "\n";
    let count = body.lines().count();
    std::fs::write(&path, body).expect("write probe30s");
    println!("A2-SEC2-PROBE30S wrote {count} walks to {path}");
}

fn pct99(sorted: &[u32]) -> u32 {
    if sorted.is_empty() {
        return 0;
    }
    sorted[((sorted.len() - 1) * 99) / 100]
}

fn fnv_u64(h: &mut u64, v: u64) {
    *h ^= v;
    *h = h.wrapping_mul(0x1000_0000_01b3);
}

fn hash_tick(h1: &mut u64, h2: &mut u64, st: &ActorState, jc: bool) {
    for c in st.position.chunk {
        fnv_u64(h1, c as u64);
    }
    for o in st.position.offset {
        fnv_u64(h1, u64::from(o.to_bits()));
    }
    for v in st.velocity {
        fnv_u64(h2, u64::from(v.to_bits()));
    }
    fnv_u64(h2, u64::from(st.grounded) | (u64::from(jc) << 1));
}

/// Step 6: Point 1 (baseline-standing vs newly-standing), The Wish (probe grounds step & replay-12),
/// Point 2 (1.5 mm failed vs 20 mm), and Answer-2 §2 part B comparison against base uncapped 30s.
#[test]
#[ignore = "temporary Step 6 diagnostic: Point 1, Wish, Point 2, and probe30s compare"]
fn diag_step6_p1_wish_p2() {
    // 1. Point 1 + Wish across all 168 probe rows
    let jobs: Vec<(bool, i32, i32)> = [true, false]
        .into_iter()
        .flat_map(|p| [30, 45, 60].into_iter().flat_map(move |s| [0, 15, 30, 45].into_iter().map(move |l| (p, s, l))))
        .collect();
    struct GroundWish {
        side_deg: i32,
        line_deg: i32,
        rows: Vec<ProbeCellRow>,
        step_sw: Vec<u32>,
        rep12_sw: Vec<u32>,
        not_lower: u32,
        overlaps_end: u32,
    }
    let ground_results: Vec<GroundWish> = std::thread::scope(|scope| {
        let handles: Vec<_> = jobs
            .into_iter()
            .map(|(is_player, side_deg, line_deg)| {
                scope.spawn(move || {
                    let rows = probe_one_ground(is_player, side_deg, line_deg);
                    let hab = if is_player { player() } else { kind("zombie_1") };
                    let reach = Reach::of(&hab, 30, LIMIT);
                    let a = f64::from(line_deg).to_radians().tan();
                    let b = f64::from(side_deg).to_radians().tan();
                    let mut c = Cells::new(LIMIT);
                    let mut cal = Cells::new(LIMIT);
                    cal.set_cap(u32::MAX);
                    let mut step_sw = Vec::new();
                    let mut rep12_sw = Vec::new();
                    let mut not_lower = 0_u32;
                    let mut overlaps_end = 0_u32;
                    for row in &rows {
                        if !row.stands {
                            continue;
                        }
                        let (y0, off, _, _, x_min) =
                            calibrate_gully_roof(&mut cal, &hab, side_deg, line_deg, row.spare_mm);
                        let store = probe_gully_store(side_deg, line_deg, y0, off, -5, 7);
                        let xs = if line_deg == 0 || (line_deg == 45 && side_deg != 60) {
                            [1.1215_f64, 3.6215_f64]
                        } else {
                            [x_min, x_min + 2.5]
                        };
                        for x in xs {
                            let y_est = (y0 + a * x + (a + b) * f64::from(hab.radius)) as f32;
                            let Some((fy, _)) = find_gully_gap(&mut cal, &hab, &store, x as f32, y_est) else {
                                continue;
                            };
                            let start = ActorState {
                                position: position([x as f32, fy, 2.0]),
                                grounded: true,
                                ..ActorState::default()
                            };
                            for h_idx in 0..64_u16 {
                                let input = ahead(h_idx * 1024);
                                let mut s = start;
                                for tick in 0..120_u32 {
                                    let prev_y = metres(&s)[1];
                                    let prev_vy = s.velocity[1];
                                    let next = probe_step(&mut c, &reach, &s, input, &store, is_player);
                                    step_sw.push(c.sweeps());
                                    if !next.grounded && prev_vy <= -0.8 && metres(&next)[1] >= prev_y {
                                        not_lower += 1;
                                    }
                                    if tick % 12 == 0 {
                                        let _ = replay(&mut c, &reach, &s, [input; 12], &store, &mut ());
                                        rep12_sw.push(c.sweeps());
                                    }
                                    s = next;
                                }
                                if overlaps(&mut c, &hab, &s.position, &store) {
                                    overlaps_end += 1;
                                }
                            }
                        }
                    }
                    GroundWish { side_deg, line_deg, rows, step_sw, rep12_sw, not_lower, overlaps_end }
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("p1 wish thread")).collect()
    });

    let mut base_ge = (0_u32, 0_u32, 0_u32, 0_u32);
    let mut base_lt = (0_u32, 0_u32, 0_u32, 0_u32);
    let mut new_ge = (0_u32, 0_u32, 0_u32, 0_u32);
    let mut new_lt = (0_u32, 0_u32, 0_u32, 0_u32);
    let mut total_not_lower = 0_u32;
    let mut total_overlaps = 0_u32;
    for gw in &ground_results {
        total_not_lower += gw.not_lower;
        total_overlaps += gw.overlaps_end;
        for r in &gw.rows {
            if !r.stands {
                continue;
            }
            let is_base = !(r.side_deg == 45 && r.line_deg == 45 && (r.is_player || r.spare_mm >= 10.0));
            let acc = match (is_base, r.spare_mm >= 10.0) {
                (true, true) => &mut base_ge,
                (true, false) => &mut base_lt,
                (false, true) => &mut new_ge,
                (false, false) => &mut new_lt,
            };
            acc.0 += r.held_4s;
            acc.1 += r.walks;
            acc.2 += r.walkable_uncap;
            acc.3 += r.held_30s;
            for c in &r.cases {
                println!(
                    "  P1-HELD({}): {} s={} l={} spare={:.1} yaw={} last4=[{:.3},{:.3}] last30=[{:.3},{:.3}] still30={}",
                    if is_base { "base" } else { "new" },
                    if c.is_player { "player" } else { "zombie_1" },
                    c.side_deg,
                    c.line_deg,
                    c.spare_mm,
                    c.yaw,
                    c.last_4s[0],
                    c.last_4s[1],
                    c.last_30s[0],
                    c.last_30s[1],
                    c.still_held_30s
                );
            }
        }
    }
    println!("\n=== STEP 6 POINT 1 (standing grounds: baseline vs newly standing) ===");
    println!(
        "  BASE >=10mm: held={}/{} (walkable={}, held_30s={}) [bound: 0]",
        base_ge.0, base_ge.1, base_ge.2, base_ge.3
    );
    println!(
        "  BASE < 10mm: held={}/{} ({:.3}% all, {:.3}% of {} walkable, held_30s={}) [bound: <=1.000%]",
        base_lt.0,
        base_lt.1,
        100.0 * f64::from(base_lt.0) / f64::from(base_lt.1.max(1)),
        100.0 * f64::from(base_lt.0) / f64::from(base_lt.2.max(1)),
        base_lt.2,
        base_lt.3
    );
    println!(
        "  NEW  >=10mm: held={}/{} (walkable={}, held_30s={}) [bound: 0]",
        new_ge.0, new_ge.1, new_ge.2, new_ge.3
    );
    println!(
        "  NEW  < 10mm: held={}/{} ({:.3}% all, {:.3}% of {} walkable, held_30s={}) [bound: <=1.000%]",
        new_lt.0,
        new_lt.1,
        100.0 * f64::from(new_lt.0) / f64::from(new_lt.1.max(1)),
        100.0 * f64::from(new_lt.0) / f64::from(new_lt.2.max(1)),
        new_lt.2,
        new_lt.3
    );
    println!("  probe_not_lower={total_not_lower} probe_overlaps_end={total_overlaps}");

    println!("\n=== STEP 6 THE WISH: PROBE GROUNDS SWEEPS (standing rows, capped ticks) ===");
    for side_deg in [30, 45, 60] {
        for line_deg in [0, 15, 30, 45] {
            let mut st_r = 0_u32;
            let mut ovcap = 0_u32;
            let mut max_uc = 0_u32;
            let mut max_c = 0_u32;
            let mut s_all = Vec::new();
            let mut r_all = Vec::new();
            for gw in &ground_results {
                if gw.side_deg == side_deg && gw.line_deg == line_deg {
                    for r in &gw.rows {
                        if r.stands {
                            st_r += 1;
                            ovcap += r.over_cap_walks;
                            max_uc = max_uc.max(r.max_uncap_sweeps);
                            max_c = max_c.max(r.max_cap_sweeps);
                        }
                    }
                    s_all.extend_from_slice(&gw.step_sw);
                    r_all.extend_from_slice(&gw.rep12_sw);
                }
            }
            s_all.sort_unstable();
            r_all.sort_unstable();
            let s_mean = s_all.iter().map(|&x| f64::from(x)).sum::<f64>() / (s_all.len().max(1) as f64);
            let r_mean = r_all.iter().map(|&x| f64::from(x)).sum::<f64>() / (r_all.len().max(1) as f64);
            println!(
                "  s={side_deg:2}° l={line_deg:2}° | {st_r:2}/14 ovcap={ovcap:3} max_uc={max_uc:4} max_c={max_c:3} | \
                 step {s_mean:5.1}/{:3}/{:3} | rep12 {r_mean:6.1}/{:4}/{:4}",
                pct99(&s_all),
                s_all.last().copied().unwrap_or(0),
                pct99(&r_all),
                r_all.last().copied().unwrap_or(0),
            );
        }
    }

    // 2. Point 2: bench held walk (1.5 mm failed, 20 mm kept) + player 60/15 200mm
    println!("\n=== STEP 6 POINT 2: BENCH HELD WALK (30s) ===");
    let ground = gully_band(-2, 14);
    for spare_mm in [1.5_f64, 10.0, 20.0] {
        let hab = gully_habitus_spare(kind("zombie_1"), spare_mm);
        let reach = Reach::of(&hab, 30, LIMIT);
        let yaw = 13_124_u16;
        let input = ahead(yaw);
        let start = ActorState { position: position([5.1215, 5.62151, 2.0]), grounded: true, ..ActorState::default() };
        let run = |uncap: bool| {
            let mut c = Cells::new(LIMIT);
            if uncap {
                c.set_cap(u32::MAX);
            }
            let mut s = start;
            let mut sw = Vec::with_capacity(900);
            for _ in 0..900 {
                s = step_jumping(&mut c, &reach, &s, input, &ground, &mut ());
                sw.push(c.sweeps());
            }
            sw.sort_unstable();
            let mean = sw.iter().map(|&x| f64::from(x)).sum::<f64>() / 900.0;
            (way_along(yaw, &start, &s), mean, pct99(&sw), *sw.last().unwrap())
        };
        let (cm, cmean, cp99, cmax) = run(false);
        let (um, umean, up99, umax) = run(true);
        println!(
            "  spare={spare_mm:4.1}mm: cap={cm:.3}m uncap={um:.3}m ratio={:.3} | \
             cap_sw={cmean:.1}/{cp99}/{cmax} uncap_sw={umean:.1}/{up99}/{umax}",
            if um.abs() > 1e-6 { cm / um } else { 0.0 }
        );
    }
    // Player 60/15 200mm yaw=48128 (30s)
    {
        let hab = player();
        let reach = Reach::of(&hab, 30, LIMIT);
        let mut cal = Cells::new(LIMIT);
        let (y0, off, _, _, _) = calibrate_gully_roof(&mut cal, &hab, 60, 15, 200.0);
        let big = probe_gully_store(60, 15, y0, off, -22, 24);
        let yaw = 48_128_u16;
        let input = ahead(yaw);
        let start =
            ActorState { position: position([2.35, 1.229444, 2.0]), grounded: true, ..ActorState::default() };
        let run = |uncap: bool| {
            let mut c = Cells::new(LIMIT);
            if uncap {
                c.set_cap(u32::MAX);
            }
            let mut s = start;
            let mut sw = Vec::with_capacity(900);
            for _ in 0..900 {
                s = step(&mut c, &reach, &s, input, &big, &mut ());
                sw.push(c.sweeps());
            }
            sw.sort_unstable();
            let mean = sw.iter().map(|&x| f64::from(x)).sum::<f64>() / 900.0;
            (way_along(yaw, &start, &s), mean, pct99(&sw), *sw.last().unwrap())
        };
        let (cm, cmean, cp99, cmax) = run(false);
        let (um, umean, up99, umax) = run(true);
        println!(
            "  player 60/15 200mm yaw=48128: cap={cm:.3}m uncap={um:.3}m ratio={:.3} | \
             cap_sw={cmean:.1}/{cp99}/{cmax} uncap_sw={umean:.1}/{up99}/{umax}",
            cm / um.max(1e-6)
        );
    }
}

/// Step 6: Answer-2 §2 part B comparison of `new` probe 30s against saved `base` uncapped 30s.
#[test]
#[ignore = "temporary Step 6 diagnostic: compare probe30s new vs base uncap"]
fn diag_step6_probe30s_compare() {
    let base_text = std::fs::read_to_string(
        "/scratch/agent1/mork/facet-body/U-DTHOFXEEUHXOL5IO-step4c2-build-probe30s-base-uncap.txt",
    )
    .expect("read base probe30s");
    let new_text = std::fs::read_to_string(
        "/scratch/agent1/mork/facet-body/U-DTHOFXEEUHXOL5IO-step4c2-build-probe30s-new-cap.txt",
    )
    .expect("read new probe30s");
    let parse = |line: &str| {
        let p: Vec<&str> = line.split_whitespace().collect();
        (
            p[0].parse::<usize>().unwrap(),
            p[1].parse::<u8>().unwrap(),
            p[2].parse::<i32>().unwrap(),
            p[3].parse::<i32>().unwrap(),
            p[4].parse::<f64>().unwrap(),
            p[5].parse::<u8>().unwrap() != 0,
            p[6].parse::<usize>().unwrap(),
            p[7].parse::<u16>().unwrap(),
            p[8].parse::<f64>().unwrap(),
            p[9].parse::<f64>().unwrap(),
        )
    };
    for only_base_standing in [true, false] {
        let (mut total, mut moved_base, mut lt_half_all, mut gt_2x_all, mut lt_half_mov, mut gt_2x_mov) =
            (0_u32, 0_u32, 0_u32, 0_u32, 0_u32, 0_u32);
        let mut lt_examples = Vec::new();
        let mut gt_examples = Vec::new();
        for (bl, nl) in base_text.lines().zip(new_text.lines()) {
            let b = parse(bl);
            let n = parse(nl);
            assert_eq!((b.0, b.6, b.7), (n.0, n.6, n.7));
            if only_base_standing && !b.5 {
                continue;
            }
            if !only_base_standing && !n.5 {
                continue;
            }
            total += 1;
            let (bd, nd) = (b.8, n.8);
            if bd > 0.05 && nd < 0.5 * bd {
                lt_half_all += 1;
                if lt_examples.len() < 8 {
                    lt_examples.push(format!(
                        "p={} s={} l={} sp={:.0} yaw={} base={bd:.2}m new={nd:.2}m",
                        b.1, b.2, b.3, b.4, b.7
                    ));
                }
            }
            if (bd > 0.05 && nd > 2.0 * bd) || (bd <= 0.05 && nd > 0.25) {
                gt_2x_all += 1;
                if gt_examples.len() < 8 {
                    gt_examples.push(format!(
                        "p={} s={} l={} sp={:.0} yaw={} base={bd:.2}m new={nd:.2}m",
                        b.1, b.2, b.3, b.4, b.7
                    ));
                }
            }
            if bd > 0.5 {
                moved_base += 1;
                if nd < 0.5 * bd {
                    lt_half_mov += 1;
                }
                if nd > 2.0 * bd {
                    gt_2x_mov += 1;
                }
            }
        }
        println!(
            "A2-SEC2-PROBE30S ({}): total={total} (base>0.5m: {moved_base}) | \
             <0.5x: {lt_half_all} (of base>0.5m: {lt_half_mov}) | \
             >2x: {gt_2x_all} (of base>0.5m: {gt_2x_mov})",
            if only_base_standing { "base-standing 14080" } else { "all-standing 15360" }
        );
        println!("  <0.5x samples: {lt_examples:?}");
        println!("  >2x   samples: {gt_examples:?}");
    }
}

/// Step 6: Point 3 (19,200 patch walks vs base + ridge-borne audit), Point 4 + Reachability audit, Point 5 invariants.
#[test]
#[ignore = "temporary Step 6 diagnostic: Points 3, 4, 5 and reachability"]
fn diag_step6_p3_p4_p5() {
    use super::fall_tests::{end_within_reach, slow_reference};
    use super::step::Walker;
    use super::tests::{foam, warren};

    // --- PART A: Point 3 (19,200 patch walks) + Point 5 walk invariants ---
    let base_bytes =
        std::fs::read("/scratch/agent1/mork/facet-body/U-DTHOFXEEUHXOL5IO-step4c2-build-p3-base.bin").expect("p3 base");
    assert_eq!(base_bytes.len(), 19_200 * 16);
    let seeds = [1_u64, 7, 11, 23, 31, 47];
    let stores_p3 = [ROUGH.store(false), ROUGH.store(true), CALM.store(false), CALM.store(true)];
    let patch_meta = [(&ROUGH, "rough_u"), (&ROUGH, "rough_st"), (&CALM, "calm_u"), (&CALM, "calm_st")];
    let jobs: Vec<(usize, u64, bool)> = (0..4)
        .flat_map(|pi| seeds.into_iter().flat_map(move |s| [true, false].into_iter().map(move |p| (pi, s, p))))
        .collect();
    assert_eq!(jobs.len(), 48);

    struct P3JobRes {
        diff_walks: Vec<(usize, usize, u64, bool, u32)>,
        not_lower: u32,
        overlaps_end: u32,
        steep_borne_ticks: u32,
    }
    let p3_res: Vec<P3JobRes> = std::thread::scope(|scope| {
        let handles: Vec<_> = jobs
            .iter()
            .enumerate()
            .map(|(job_i, &(pi, seed_v, is_player))| {
                let store = &stores_p3[pi];
                let (patch, _) = patch_meta[pi];
                let base_ref = &base_bytes;
                scope.spawn(move || {
                    let hab = if is_player { player() } else { kind("zombie_1") };
                    let reach = Reach::of(&hab, 30, LIMIT);
                    let mut cells = Cells::new(LIMIT);
                    let mut rng = Rng(seed_v.wrapping_mul(0x9e37_79b9).wrapping_add(pi as u64 * 17 + is_player as u64));
                    let [ox, oy, oz] = patch.origin.map(|c| c as f32 * VOXEL_METRES);
                    let mut diff_walks = Vec::new();
                    let mut not_lower = 0_u32;
                    let mut overlaps_end = 0_u32;
                    let mut steep_borne_ticks = 0_u32;
                    for w in 0..400_u32 {
                        let walk_id = job_i * 400 + w as usize;
                        let from = [
                            ox + 8.0 + rng.to(10_000) as f32 / 10_000.0 * 16.0,
                            oy + patch.height as f32 * VOXEL_METRES,
                            oz + 8.0 + rng.to(10_000) as f32 / 10_000.0 * 16.0,
                        ];
                        let yaw = rng.to(65_536) as u16;
                        let mut st = ActorState { position: position(from), grounded: false, ..ActorState::default() };
                        let (mut h1, mut h2) = (0xcbf2_9ce4_8422_2325_u64, 0x8422_2325_cbf2_9ce4_u64);
                        for tick in 0..120_u32 {
                            let inp = ahead(yaw.wrapping_add(((tick / 30) * 3000) as u16));
                            let prev_y = metres(&st)[1];
                            let prev_vy = st.velocity[1];
                            let jc = jump_clears(&mut cells, &reach, &st, inp, store, &mut ());
                            let next = step(&mut cells, &reach, &st, inp, store, &mut ());
                            if !next.grounded && prev_vy <= -0.8 && metres(&next)[1] >= prev_y {
                                not_lower += 1;
                            }
                            if next.grounded {
                                let feet = next.position.offset.map(|m| (m * METRE as f32).round() as i32);
                                let bb = BodyBox::new(hab.radius, hab.height).at(feet);
                                let lb = Reach::looked(&bb);
                                if cells
                                    .gather(
                                        store,
                                        ChunkPos::new(
                                            next.position.chunk[0],
                                            next.position.chunk[1],
                                            next.position.chunk[2],
                                        ),
                                        &lb,
                                    )
                                    .is_ok()
                                {
                                    cells.confine(lb);
                                    if matches!(cells.sweep(&bb, Axis::Y, -3).met, Some(Face::Facet(g)) if !LIMIT.holds(g))
                                    {
                                        steep_borne_ticks += 1;
                                    }
                                }
                            }
                            hash_tick(&mut h1, &mut h2, &next, jc);
                            st = next;
                        }
                        if overlaps(&mut cells, &hab, &st.position, store) {
                            overlaps_end += 1;
                        }
                        let off = walk_id * 16;
                        let bh1 = u64::from_le_bytes(base_ref[off..off + 8].try_into().unwrap());
                        let bh2 = u64::from_le_bytes(base_ref[off + 8..off + 16].try_into().unwrap());
                        if h1 != bh1 || h2 != bh2 {
                            diff_walks.push((walk_id, pi, seed_v, is_player, w));
                        }
                    }
                    P3JobRes { diff_walks, not_lower, overlaps_end, steep_borne_ticks }
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("p3 thread")).collect()
    });
    let all_diffs: Vec<_> = p3_res.iter().flat_map(|r| r.diff_walks.iter().copied()).collect();
    let p3_nl: u32 = p3_res.iter().map(|r| r.not_lower).sum();
    let p3_ov: u32 = p3_res.iter().map(|r| r.overlaps_end).sum();
    let p3_sb: u32 = p3_res.iter().map(|r| r.steep_borne_ticks).sum();
    println!(
        "\n=== STEP 6 POINT 3: 19,200 PATCH WALKS ===\n  \
         diff_walks={}/19200 | not_lower={p3_nl} overlaps_end={p3_ov} steep_borne_ticks={p3_sb}",
        all_diffs.len()
    );
    for d in all_diffs.iter().take(40) {
        println!(
            "  P3-DIFF walk_id={} patch={} seed={} kind={} w={}",
            d.0,
            patch_meta[d.1].1,
            d.2,
            if d.3 { "player" } else { "zombie_1" },
            d.4
        );
    }
    if !all_diffs.is_empty() {
        let ids: Vec<String> = all_diffs.iter().map(|d| d.0.to_string()).collect();
        std::fs::write(
            "/scratch/agent1/mork/facet-body/U-DTHOFXEEUHXOL5IO-step4c2-build-p3-diff-ids.txt",
            ids.join("\n") + "\n",
        )
        .expect("write diff ids");
    }

    // --- PART B: Point 4 + Reachability Audit (base vs new vs slow_reference) ---
    let p4_text =
        std::fs::read_to_string("/scratch/agent1/mork/facet-body/U-DTHOFXEEUHXOL5IO-step4c2-build-p4-base.txt")
            .expect("read p4 base");
    let s_rdug = dug_store(&ROUGH, 1);
    let s_cdug = dug_store(&CALM, 1);
    let s_gully = gully_band(-2, 14);
    let mut cal_c = Cells::new(LIMIT);
    let (y60_15, o60_15, _, _, _) = calibrate_gully_roof(&mut cal_c, &player(), 60, 15, 200.0);
    let s_g60_15 = probe_gully_store(60, 15, y60_15, o60_15, -5, 7);
    let (y30_45, o30_45, _, _, _) = calibrate_gully_roof(&mut cal_c, &kind("zombie_1"), 30, 45, 50.0);
    let s_g30_45 = probe_gully_store(30, 45, y30_45, o30_45, -5, 7);
    let (y60_45, o60_45, _, _, _) = calibrate_gully_roof(&mut cal_c, &kind("zombie_1"), 60, 45, 20.0);
    let s_g60_45 = probe_gully_store(60, 45, y60_45, o60_45, -5, 7);
    let s_f10 = foam(10);
    let s_f11 = foam(11);
    let s_f12 = foam(12);
    let s_w1 = warren(1);
    let s_w2 = warren(2);
    let s_w3 = warren(3);
    let p4_stores: [&Store; 16] = [
        &stores_p3[0],
        &stores_p3[1],
        &stores_p3[2],
        &stores_p3[3],
        &s_rdug,
        &s_cdug,
        &s_gully,
        &s_g60_15,
        &s_g30_45,
        &s_g60_45,
        &s_f10,
        &s_f11,
        &s_f12,
        &s_w1,
        &s_w2,
        &s_w3,
    ];
    let habs = [player(), kind("zombie_1"), narrow_habitus(kind("zombie_1"))];
    let box_of = |hi: usize, low: [i32; 3]| {
        let bb = BodyBox::new(habs[hi].radius, habs[hi].height).at([0, 0, 0]);
        Aabb {
            low,
            high: [low[0] + bb.high[0] - bb.low[0], low[1] + bb.high[1] - bb.low[1], low[2] + bb.high[2] - bb.low[2]],
        }
    };

    #[derive(Default)]
    struct CatStat {
        total: u32,
        base_settled_same: u32,
        base_settled_diff_ref_new: u32,
        base_settled_diff_ref_base: u32,
        base_ran_out: u32,
        ro_same_ref_ok: u32,
        ro_same_ref_bad: u32,
        ro_diff_ref_new: u32,
        ro_diff_ref_base: u32,
        base_reach_v: u32,
        new_reach_v: u32,
        new_borne_ref_steep: u32,
        patch_ridge_borne_new: u32,
    }
    let mut stats: [CatStat; 4] = Default::default();
    let cat_names = ["patches", "dug", "gullies", "random(foam+warren)"];
    let mut bad_examples = Vec::new();
    let mut rock_spots: Vec<(usize, usize, [i32; 3], [i32; 3])> = Vec::new();

    for (line_i, line) in p4_text.lines().enumerate() {
        let p: Vec<&str> = line.split_whitespace().collect();
        let cat: usize = p[0].parse().unwrap();
        let si: usize = p[1].parse().unwrap();
        let hi: usize = p[2].parse().unwrap();
        let ch = [p[3].parse().unwrap(), p[4].parse().unwrap(), p[5].parse().unwrap()];
        let low = [p[6].parse().unwrap(), p[7].parse().unwrap(), p[8].parse().unwrap()];
        let b_borne = p[9] == "1";
        let b_ro = p[10] == "1";
        let b_touched = p[11] == "1";
        let b_aside = [p[12].parse::<i32>().unwrap(), p[13].parse::<i32>().unwrap()];
        let b_sank: i32 = p[14].parse().unwrap();

        let bb = box_of(hi, low);
        let mut c = Cells::new(LIMIT);
        c.gather(p4_stores[si], ChunkPos::new(ch[0], ch[1], ch[2]), &Reach::looked(&bb)).expect("g");
        c.confine(Reach::looked(&bb));
        let n_borne = Walker::new(&c, &mut (), bb).is_borne();
        let n_end = Walker::new(&c, &mut (), bb).probe_end();

        let st = &mut stats[cat];
        st.total += 1;
        if !b_borne && b_touched && !end_within_reach(b_aside, b_sank, 64) {
            st.base_reach_v += 1;
        }
        if !n_borne
            && let Some((ax, sk)) = n_end
            && !end_within_reach(ax, sk, 64)
        {
            st.new_reach_v += 1;
        }
        if n_borne && rock_spots.len() < 2000 && line_i % 5 == 0 {
            rock_spots.push((si, hi, ch, low));
        }

        if n_borne != b_borne || b_ro {
            let r = slow_reference(&c, bb);
            if !b_ro {
                if n_borne == b_borne {
                    st.base_settled_same += 1;
                } else if r.borne == n_borne {
                    st.base_settled_diff_ref_new += 1;
                    if cat == 0 && n_borne && !b_borne {
                        st.patch_ridge_borne_new += 1;
                    }
                } else {
                    st.base_settled_diff_ref_base += 1;
                    if bad_examples.len() < 15 {
                        bad_examples.push(format!(
                            "SETTLED-FAIL cat={} si={si} hi={hi} ch={ch:?} low={low:?} base={b_borne} new={n_borne} ref={}/{} n_end={n_end:?}",
                            cat_names[cat], r.borne, r.sank
                        ));
                    }
                }
            } else {
                st.base_ran_out += 1;
                if n_borne == b_borne {
                    if r.borne == n_borne {
                        st.ro_same_ref_ok += 1;
                    } else {
                        st.ro_same_ref_bad += 1;
                    }
                } else if r.borne == n_borne {
                    st.ro_diff_ref_new += 1;
                } else {
                    st.ro_diff_ref_base += 1;
                    if bad_examples.len() < 15 {
                        bad_examples.push(format!(
                            "RO-DIFF-REF-BASE cat={} si={si} hi={hi} ch={ch:?} low={low:?} base={b_borne} new={n_borne} ref={}/{} n_end={n_end:?}",
                            cat_names[cat], r.borne, r.sank
                        ));
                    }
                }
            }
            if n_borne && !r.borne {
                st.new_borne_ref_steep += 1;
            }
        } else {
            st.base_settled_same += 1;
        }
    }

    println!("\n=== STEP 6 POINT 4 & REACHABILITY AUDIT ===");
    for (ci, st) in stats.iter().enumerate() {
        println!(
            "  {:<20}: total={:6} | settled(same={:6}, diff_ref_new={:4}, diff_ref_base={:3}) | \
             ran_out={:5} (same_ok={:4}, same_bad={:3}, diff_ref_new={:4}, diff_ref_base={:3}) | \
             reach_v(base={:4}, new={:3}) | new_borne_ref_steep={:3} patch_ridge={:3}",
            cat_names[ci],
            st.total,
            st.base_settled_same,
            st.base_settled_diff_ref_new,
            st.base_settled_diff_ref_base,
            st.base_ran_out,
            st.ro_same_ref_ok,
            st.ro_same_ref_bad,
            st.ro_diff_ref_new,
            st.ro_diff_ref_base,
            st.base_reach_v,
            st.new_reach_v,
            st.new_borne_ref_steep,
            st.patch_ridge_borne_new
        );
    }
    for ex in &bad_examples {
        println!("  {ex}");
    }

    // --- PART C: Point 5 rocking to and fro at rest (60 idle ticks across grounded poses) ---
    let mut rocked = 0_u32;
    let mut rock_checked = 0_u32;
    let mut rock_overlaps = 0_u32;
    for &(si, hi, ch, low) in &rock_spots {
        let hab = &habs[hi];
        let reach = Reach::of(hab, 30, LIMIT);
        let bb = box_of(hi, low);
        let feet = [i32::midpoint(bb.low[0], bb.high[0]), bb.low[1], i32::midpoint(bb.low[2], bb.high[2])];
        let pos = crate::movement::MorkPosition { chunk: ch, offset: feet.map(|c| c as f32 / METRE as f32) };
        let mut c = Cells::new(LIMIT);
        let mut st = ActorState { position: pos, grounded: true, ..ActorState::default() };
        let mut prev_pos = st.position;
        let mut last_dir = [0_i8; 3];
        let mut flips = 0_u32;
        for t in 0..60_u32 {
            st = step(&mut c, &reach, &st, MoveInput::neutral(), p4_stores[si], &mut ());
            if t >= 10 {
                let d = prev_pos.to(&st.position);
                for ax in 0..3 {
                    let sgn = if d[ax] > 1e-6 {
                        1
                    } else if d[ax] < -1e-6 {
                        -1
                    } else {
                        0
                    };
                    if sgn != 0 && last_dir[ax] != 0 && sgn != last_dir[ax] {
                        flips += 1;
                    }
                    if sgn != 0 {
                        last_dir[ax] = sgn;
                    }
                }
            }
            prev_pos = st.position;
        }
        if overlaps(&mut c, hab, &st.position, p4_stores[si]) {
            rock_overlaps += 1;
        }
        rock_checked += 1;
        if flips > 0 {
            rocked += 1;
            if rocked <= 5 {
                println!("  ROCKED si={si} hi={hi} ch={ch:?} low={low:?} flips={flips}");
            }
        }
    }
    println!("\n=== STEP 6 POINT 5 ROCKING AT REST ===\n  checked={rock_checked} rocked={rocked} overlaps={rock_overlaps}");
}

#[test]
#[ignore = "temporary deep bug inspector for Step 6 failures"]
fn diag_inspect_bugs() {
    use super::fall_tests::slow_reference;
    use super::step::Walker;
    use super::tests::{foam, warren};
    use std::collections::BTreeSet;

    struct PrintWatch(Vec<String>);
    impl Watch for PrintWatch {
        fn swept(&mut self, why: Purpose, body: &Aabb, axis: Axis, by: i32, found: Sweep) {
            self.0.push(format!(
                "  sw[{:02}] {:?} low={:?} h={} {:?} by={} -> moved={} met={:?}",
                self.0.len(),
                why,
                body.low,
                body.high[1] - body.low[1],
                axis,
                by,
                found.moved,
                found.met
            ));
        }
        fn looked(&mut self) {
            self.0.push(format!("  sw[{:02}] LOOKED", self.0.len()));
        }
    }

    let stores_p3 = [ROUGH.store(false), ROUGH.store(true), CALM.store(false), CALM.store(true)];
    let patch_meta = [(&ROUGH, "rough_u"), (&ROUGH, "rough_st"), (&CALM, "calm_u"), (&CALM, "calm_st")];
    let s_rdug = dug_store(&ROUGH, 1);
    let s_cdug = dug_store(&CALM, 1);
    let s_gully = gully_band(-2, 14);
    let mut cal_c = Cells::new(LIMIT);
    let (y60_15, o60_15, _, _, _) = calibrate_gully_roof(&mut cal_c, &player(), 60, 15, 200.0);
    let s_g60_15 = probe_gully_store(60, 15, y60_15, o60_15, -5, 7);
    let (y30_45, o30_45, _, _, _) = calibrate_gully_roof(&mut cal_c, &kind("zombie_1"), 30, 45, 50.0);
    let s_g30_45 = probe_gully_store(30, 45, y30_45, o30_45, -5, 7);
    let (y60_45, o60_45, _, _, _) = calibrate_gully_roof(&mut cal_c, &kind("zombie_1"), 60, 45, 20.0);
    let s_g60_45 = probe_gully_store(60, 45, y60_45, o60_45, -5, 7);
    let s_f10 = foam(10);
    let s_f11 = foam(11);
    let s_f12 = foam(12);
    let s_w1 = warren(1);
    let s_w2 = warren(2);
    let s_w3 = warren(3);
    let p4_stores: [&Store; 16] = [
        &stores_p3[0],
        &stores_p3[1],
        &stores_p3[2],
        &stores_p3[3],
        &s_rdug,
        &s_cdug,
        &s_gully,
        &s_g60_15,
        &s_g30_45,
        &s_g60_45,
        &s_f10,
        &s_f11,
        &s_f12,
        &s_w1,
        &s_w2,
        &s_w3,
    ];
    let habs = [player(), kind("zombie_1"), narrow_habitus(kind("zombie_1"))];
    let box_of = |hi: usize, low: [i32; 3]| {
        let bb = BodyBox::new(habs[hi].radius, habs[hi].height).at([0, 0, 0]);
        Aabb {
            low,
            high: [low[0] + bb.high[0] - bb.low[0], low[1] + bb.high[1] - bb.low[1], low[2] + bb.high[2] - bb.low[2]],
        }
    };

    // 1. ALL new reach_v poses + ALL RO-DIFF-REF-BASE + same_bad poses across ALL 32,159 P4 poses
    println!("=== REMAINING P4 ANOMALIES (reach_v, RO-DIFF-REF-BASE, RO-SAME-BAD) ===");
    let p4_text =
        std::fs::read_to_string("/scratch/agent1/mork/facet-body/U-DTHOFXEEUHXOL5IO-step4c2-build-p4-base.txt")
            .expect("p4 base");
    let mut seen: BTreeSet<(usize, usize, usize, [i32; 3], [i32; 3])> = BTreeSet::new();
    for line in p4_text.lines() {
        let p: Vec<&str> = line.split_whitespace().collect();
        let cat: usize = p[0].parse().unwrap();
        let si: usize = p[1].parse().unwrap();
        let hi: usize = p[2].parse().unwrap();
        let ch = [p[3].parse().unwrap(), p[4].parse().unwrap(), p[5].parse().unwrap()];
        let low = [p[6].parse().unwrap(), p[7].parse().unwrap(), p[8].parse().unwrap()];
        let b_borne = p[9] == "1";
        let b_ro = p[10] == "1";
        let bb = box_of(hi, low);
        let mut c = Cells::new(LIMIT);
        c.gather(p4_stores[si], ChunkPos::new(ch[0], ch[1], ch[2]), &Reach::looked(&bb)).expect("g");
        c.confine(Reach::looked(&bb));
        let n_borne = Walker::new(&c, &mut (), bb).is_borne();
        let n_end = Walker::new(&c, &mut (), bb).probe_end();
        let reach_bad = !n_borne && n_end.is_some_and(|(a, s)| !super::fall_tests::end_within_reach(a, s, 64));
        let need_ref = reach_bad || b_ro || n_borne != b_borne;
        if !need_ref {
            continue;
        }
        let r = slow_reference(&c, bb);
        let is_bad = reach_bad || (n_borne && !r.borne) || (!b_ro && n_borne != b_borne && r.borne != n_borne) || (b_ro && r.borne != n_borne);
        if is_bad && seen.insert((cat, si, hi, ch, low)) {
            let tag = if reach_bad {
                "REACH-V"
            } else if b_ro && n_borne == b_borne {
                "RO-SAME-BAD"
            } else if b_ro {
                "RO-DIFF-REF-BASE"
            } else {
                "SETTLED-BAD"
            };
            let mut pw = PrintWatch(Vec::new());
            let _ = Walker::new(&c, &mut pw, bb).is_borne();
            println!(
                "  {tag} cat={cat} si={si} hi={hi} ch={ch:?} low={low:?} base={b_borne}(ro={b_ro}) \
                 new={n_borne} ref={}/{} n_end={n_end:?} sw={}",
                r.borne,
                r.sank,
                pw.0.len()
            );
            for l in &pw.0 {
                println!("  {l}");
            }
        }
    }
    println!("Total unique anomalies={}", seen.len());
    return;

    // 2. P1 3 held walks: detailed trace around divergence & why capped stopped
    println!("\n=== P1 3 HELD WALKS DETAILED ===");
    for &(is_player, side_deg, line_deg, spare_mm, yaw) in &[
        (true, 60, 15, 10.0, 26_624_u16),
        (false, 30, 45, 50.0, 22_528),
        (false, 30, 45, 50.0, 20_480),
    ] {
        let hab = if is_player { player() } else { kind("zombie_1") };
        let reach = Reach::of(&hab, 30, LIMIT);
        let a = f64::from(line_deg).to_radians().tan();
        let b = f64::from(side_deg).to_radians().tan();
        let mut c = Cells::new(LIMIT);
        c.set_cap(u32::MAX);
        let (y0, off, _, _, x_min) = calibrate_gully_roof(&mut c, &hab, side_deg, line_deg, spare_mm);
        let store = probe_gully_store(side_deg, line_deg, y0, off, -5, 7);
        let xs = if line_deg == 0 || (line_deg == 45 && side_deg != 60) {
            [1.1215_f64, 3.6215_f64]
        } else {
            [x_min, x_min + 2.5]
        };
        for (si_idx, x) in xs.into_iter().enumerate() {
            let y_est = (y0 + a * x + (a + b) * f64::from(hab.radius)) as f32;
            let Some((fy, _)) = find_gully_gap(&mut c, &hab, &store, x as f32, y_est) else { continue };
            let start = ActorState { position: position([x as f32, fy, 2.0]), grounded: true, ..ActorState::default() };
            let mut cells = [Cells::new(LIMIT), Cells::new(LIMIT)];
            cells[1].set_cap(u32::MAX);
            let mut both = [start, start];
            let mut late = [start, start];
            let mut first_ov = None;
            let mut first_diff = None;
            let mut traces = Vec::new();
            for t in 0..120_u32 {
                let mut by_why = [[0_u32; 7]; 2];
                for v in 0..2 {
                    struct WhyCount([u32; 7]);
                    impl Watch for WhyCount {
                        fn swept(&mut self, why: Purpose, _: &Aabb, _: Axis, _: i32, _: Sweep) {
                            self.0[why as usize] += 1;
                        }
                    }
                    let mut wc = WhyCount([0; 7]);
                    both[v] = if is_player {
                        step(&mut cells[v], &reach, &both[v], ahead(yaw), &store, &mut wc)
                    } else {
                        step_jumping(&mut cells[v], &reach, &both[v], ahead(yaw), &store, &mut wc)
                    };
                    by_why[v] = wc.0;
                }
                if t == 89 {
                    late = both;
                }
                if first_ov.is_none() && (cells[0].sweeps() >= 384 || cells[1].sweeps() >= 384) {
                    first_ov = Some(t);
                }
                if first_diff.is_none() && both[0].position != both[1].position {
                    first_diff = Some(t);
                }
                if cells[0].sweeps() >= 250 || cells[1].sweeps() >= 250 || t == 119 {
                    traces.push(format!(
                        "  t={t:3}: sw=[{:3},{:3}] c_why(W/F/C/B/Fa/J)={:?} u_why={:?} c_pos={:?} u_pos={:?}",
                        cells[0].sweeps(),
                        cells[1].sweeps(),
                        &by_why[0][..6],
                        &by_why[1][..6],
                        metres(&both[0]),
                        metres(&both[1])
                    ));
                }
            }
            let l4 = [way_along(yaw, &late[0], &both[0]), way_along(yaw, &late[1], &both[1])];
            if l4[1] >= 0.05 && l4[0] < 0.05 {
                println!(
                    "--- P1 {} s={side_deg} l={line_deg} sp={spare_mm} yaw={yaw} si={si_idx} first_ov={first_ov:?} first_diff={first_diff:?} l4={l4:?} ---",
                    if is_player { "player" } else { "zombie_1" }
                );
                for tr in traces.iter().take(25) {
                    println!("{tr}");
                }
                if let Some(dt) = first_ov.or(first_diff) {
                    let mut st = start;
                    let mut c1 = Cells::new(LIMIT);
                    c1.set_cap(u32::MAX);
                    for t in 0..=dt {
                        if t == dt {
                            let mut pw = PrintWatch(Vec::new());
                            st = if is_player {
                                step(&mut c1, &reach, &st, ahead(yaw), &store, &mut pw)
                            } else {
                                step_jumping(&mut c1, &reach, &st, ahead(yaw), &store, &mut pw)
                            };
                            println!("  DUMP uncapped t={dt} ({} sweeps, showing 0..160):", pw.0.len());
                            for l in pw.0.iter().take(160) {
                                println!("  {l}");
                            }
                        } else {
                            st = probe_step(&mut c1, &reach, &st, ahead(yaw), &store, is_player);
                        }
                    }
                }
            }
        }
    }

    // 3. P3 detailed trace of wid = 7, 25, 91, 145, 212, 359
    println!("\n=== P3 DETAILED TRACE (wid 7, 25, 91, 145, 212, 359) ===");
    let trace_txt =
        std::fs::read_to_string("/scratch/agent1/mork/facet-body/U-DTHOFXEEUHXOL5IO-step4c2-build-p3-trace-base.txt")
            .expect("read trace");
    let seeds = [1_u64, 7, 11, 23, 31, 47];
    let jobs: Vec<(usize, u64, bool)> = (0..4)
        .flat_map(|pi| seeds.into_iter().flat_map(move |s| [true, false].into_iter().map(move |p| (pi, s, p))))
        .collect();
    let mut by_walk: std::collections::BTreeMap<usize, Vec<(u32, [i32; 3], [u32; 3], [u32; 3], bool, bool)>> =
        std::collections::BTreeMap::new();
    for l in trace_txt.lines() {
        let p: Vec<&str> = l.split_whitespace().collect();
        let wid: usize = p[0].parse().unwrap();
        if ![7, 25, 91, 145, 212, 359].contains(&wid) {
            continue;
        }
        let tick: u32 = p[1].parse().unwrap();
        let ch = [p[2].parse().unwrap(), p[3].parse().unwrap(), p[4].parse().unwrap()];
        let off = [p[5].parse().unwrap(), p[6].parse().unwrap(), p[7].parse().unwrap()];
        let vel = [p[8].parse().unwrap(), p[9].parse().unwrap(), p[10].parse().unwrap()];
        let g = p[11] == "1";
        let jc = p[12] == "1";
        by_walk.entry(wid).or_default().push((tick, ch, off, vel, g, jc));
    }
    for (wid, rows) in by_walk {
        let job_i = wid / 400;
        let target_w = (wid % 400) as u32;
        let (pi, seed_v, is_player) = jobs[job_i];
        let store = &stores_p3[pi];
        let (patch, pname) = patch_meta[pi];
        let hab = if is_player { player() } else { kind("zombie_1") };
        let reach = Reach::of(&hab, 30, LIMIT);
        let mut cells = Cells::new(LIMIT);
        let mut rng = Rng(seed_v.wrapping_mul(0x9e37_79b9).wrapping_add(pi as u64 * 17 + is_player as u64));
        let [ox, oy, oz] = patch.origin.map(|c| c as f32 * VOXEL_METRES);
        for w in 0..=target_w {
            let from = [
                ox + 8.0 + rng.to(10_000) as f32 / 10_000.0 * 16.0,
                oy + patch.height as f32 * VOXEL_METRES,
                oz + 8.0 + rng.to(10_000) as f32 / 10_000.0 * 16.0,
            ];
            let yaw = rng.to(65_536) as u16;
            if w != target_w {
                continue;
            }
            let mut st = ActorState { position: position(from), grounded: false, ..ActorState::default() };
            for &(tick, bch, boff, bvel, bg, bjc) in &rows {
                let inp = ahead(yaw.wrapping_add(((tick / 30) * 3000) as u16));
                let jc = jump_clears(&mut cells, &reach, &st, inp, store, &mut ());
                let mut pw = PrintWatch(Vec::new());
                let next = step(&mut cells, &reach, &st, inp, store, &mut pw);
                let nch = next.position.chunk;
                let noff = next.position.offset.map(f32::to_bits);
                let nvel = next.velocity.map(f32::to_bits);
                if (nch, noff, nvel, next.grounded, jc) != (bch, boff, bvel, bg, bjc) {
                    let bpos = crate::movement::MorkPosition { chunk: bch, offset: boff.map(f32::from_bits) };
                    println!(
                        "\n--- P3 wid={wid} {pname} t={tick} prev_g={} prev_v={:?} | b_g={bg} n_g={} | \
                         b_pos={:?} n_pos={:?} ---",
                        st.grounded,
                        st.velocity,
                        next.grounded,
                        bpos.to(&next.position),
                        metres(&next)
                    );
                    for l in pw.0.iter().filter(|s| s.contains("Fall") || s.contains("Borne") || s.contains("LOOKED")).take(30) {
                        println!("{l}");
                    }
                    break;
                }
                st = next;
            }
        }
    }
}
