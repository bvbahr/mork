//! Straight-line herd travel between drawn goals around each herd's home.
//!
//! Every tick the server runs, before folding looks and unfolding, every herd either counts down
//! its rest or advances one whole-number micrometre step toward its goal, asking no ground and no
//! player. A trip's goal and the rest that follows it come from one `HerdStream::for_herd` stream
//! keyed only by `(secret_seed, id, trip)` so nothing extra is saved when a server restarts
//! mid-trip.

use mork_core::content::HerdContent;
use mork_core::movement::duration_ticks;

use super::{HERD_UNITS_PER_METRE, Herd, HerdId, HerdPos, HerdStream, MAX_WORLD_UM, MIN_WORLD_UM};
use crate::block::Shared;
use crate::sim::Sim;

/// Maximum square-sampling attempts to find a goal inside the roam circle before falling back to
/// half the final drawn offset.
pub(super) const GOAL_DRAW_ATTEMPTS: usize = 8;

/// Per-tick straight-line step for a herd pace at `tick_hz`, in whole micrometres (at least 1).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "validated pace_m_per_s and tick_hz produce a small positive micrometre step"
)]
pub(super) fn step_um(pace_m_per_s: f32, tick_hz: u32) -> i64 {
    let step = ((f64::from(pace_m_per_s) * HERD_UNITS_PER_METRE as f64) / f64::from(tick_hz)).round() as i64;
    step.max(1)
}

/// Roam radius converted to whole micrometres.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "validated roam_radius_m in (0, MAX_HERD_ROAM_RADIUS_M] fits i64 micrometres"
)]
pub(super) fn roam_radius_um(roam_radius_m: f32) -> i64 {
    ((f64::from(roam_radius_m) * HERD_UNITS_PER_METRE as f64).round() as i64).max(0)
}

/// Draws a goal within `radius_um` of `home` in at most `GOAL_DRAW_ATTEMPTS` uniform samples from
/// `[-radius_um, radius_um]^2`; if none lands inside both the circle and the world, takes half the
/// last drawn offset (guaranteed inside the circle) clamped to world bounds.
pub(super) fn draw_goal_with(home: HerdPos, radius_um: i64, mut draw_below: impl FnMut(u64) -> u64) -> HerdPos {
    debug_assert!(home.in_world(), "herd home must lie inside the world");
    debug_assert!(radius_um >= 0, "roam radius must be non-negative");
    let span = u64::try_from(radius_um).expect("non-negative radius") * 2 + 1;
    let radius_sq = i128::from(radius_um) * i128::from(radius_um);
    let mut last = (0_i64, 0_i64);
    for _ in 0..GOAL_DRAW_ATTEMPTS {
        let dx = -radius_um + i64::try_from(draw_below(span)).expect("offset fits i64");
        let dz = -radius_um + i64::try_from(draw_below(span)).expect("offset fits i64");
        last = (dx, dz);
        if i128::from(dx) * i128::from(dx) + i128::from(dz) * i128::from(dz) <= radius_sq {
            let candidate = HerdPos { x: home.x + dx, z: home.z + dz };
            if candidate.in_world() {
                return candidate;
            }
        }
    }
    // Halving each axis puts the offset at most `radius_um / sqrt(2)` from `home`, and clamping to
    // world bounds moves monotonically toward `home` (which is already in-world).
    HerdPos {
        x: (home.x + last.0 / 2).clamp(MIN_WORLD_UM, MAX_WORLD_UM - 1),
        z: (home.z + last.1 / 2).clamp(MIN_WORLD_UM, MAX_WORLD_UM - 1),
    }
}

/// Draws a trip's `(goal, rest_ticks)` from `HerdStream::for_herd(secret_seed, id, trip)` in that
/// order. Queried once when a trip begins (for `goal`) and once when it ends (for `rest_ticks`) so
/// the save format carries nothing extra.
pub(super) fn draw_trip(
    secret_seed: u64,
    id: HerdId,
    trip: u32,
    home: HerdPos,
    kind_herd: HerdContent,
    tick_hz: u32,
) -> (HerdPos, u32) {
    let mut stream = HerdStream::for_herd(secret_seed, id, trip);
    let goal = draw_goal_with(home, roam_radius_um(kind_herd.roam_radius_m), |span| stream.below(span));
    let rest_min = u32::try_from(duration_ticks(kind_herd.rest_min_s, tick_hz)).expect("bounded rest");
    let rest_max = u32::try_from(duration_ticks(kind_herd.rest_max_s, tick_hz)).expect("bounded rest").max(rest_min);
    let rest_ticks = u32::try_from(stream.range_u64(u64::from(rest_min), u64::from(rest_max))).expect("bounded rest");
    (goal, rest_ticks)
}

/// Integer division rounded to the nearest integer (half away from zero) for positive `den`.
fn div_round_signed(num: i128, den: i128) -> i64 {
    debug_assert!(den > 0);
    let half = den / 2;
    let quotient = if num >= 0 { (num + half) / den } else { (num - half) / den };
    i64::try_from(quotient).expect("step fits i64")
}

/// Advances one herd by one tick; returns `true` on the tick it finishes its trip and begins to
/// rest at its goal.
pub(super) fn step_herd(herd: &mut Herd, secret_seed: u64, kind_herd: HerdContent, tick_hz: u32) -> bool {
    if herd.rest_ticks > 0 {
        herd.rest_ticks -= 1;
        if herd.rest_ticks == 0 {
            // Trip 0 belongs to seeding, so even an unreachable wrap skips 0.
            herd.trips = herd.trips.checked_add(1).unwrap_or(1);
            let (goal, _) = draw_trip(secret_seed, herd.id, herd.trips, herd.home, kind_herd, tick_hz);
            herd.goal = goal;
        }
        return false;
    }
    let step = step_um(kind_herd.pace_m_per_s, tick_hz);
    let dx = i128::from(herd.goal.x) - i128::from(herd.place.x);
    let dz = i128::from(herd.goal.z) - i128::from(herd.place.z);
    let dist_sq = dx * dx + dz * dz;
    let step_i = i128::from(step);
    if dist_sq <= step_i * step_i {
        herd.place = herd.goal;
        let (_, rest_ticks) = draw_trip(secret_seed, herd.id, herd.trips, herd.home, kind_herd, tick_hz);
        herd.rest_ticks = rest_ticks;
        return true;
    }
    let dist = i128::try_from(dist_sq.unsigned_abs().isqrt()).expect("world distance fits i128");
    let mut sx = div_round_signed(dx * step_i, dist);
    let mut sz = div_round_signed(dz * step_i, dist);
    // Remaining distance is strictly longer than one step, so rounding must not land on `goal` a
    // tick early and leave the herd parked on its goal with `rest_ticks == 0`.
    if herd.place.x + sx == herd.goal.x && herd.place.z + sz == herd.goal.z {
        if dx.abs() >= dz.abs() {
            sx -= i64::try_from(dx.signum()).expect("signum fits i64");
        } else {
            sz -= i64::try_from(dz.signum()).expect("signum fits i64");
        }
    }
    herd.place = HerdPos { x: herd.place.x + sx, z: herd.place.z + sz };
    false
}

impl Sim {
    /// Advances every herd line by one tick of rest or straight-line travel before folding looks
    /// and unfolding run.
    pub(super) fn step_travel(&mut self, shared: &Shared) {
        let Some(herds) = self.herds.as_mut() else { return };
        let secret_seed = shared.options.secret_seed;
        let tick_hz = shared.options.content.tick_hz;
        let herd_table = &shared.options.herd_table;
        for herd in &mut herds.rows {
            let kind_herd = herd_table.of(herd.kind).expect("herd line kind has herd");
            if step_herd(herd, secret_seed, kind_herd, tick_hz) {
                herds.trips_completed += 1;
            }
        }
    }
}
