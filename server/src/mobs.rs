//! The server's mobs: plain data in fixed tables keyed by actor handle, sized from `capacity.actors`
//! (D-JVZKFAZKHJMQBQBJ, D-PSG42SGCEEZ762OS). Mobs share `ActorTable` and `movement::step` with
//! players; this module holds their kind parameters, brain state, per-tick light cache, verdict
//! table and perception scratch.

use mork_core::actors::position::MorkPosition;
use mork_core::content::{HuntContent, KindSight, MorkHabitus, WANDER_ARRIVAL_M, WanderContent};
use mork_core::movement::{FULL_INPUT, MoveInput, duration_ticks, step_seconds};
use mork_core::world::cone::Beam;
use mork_core::world::coords::{CHUNK_EDGE_METRES, VOXEL_METRES, VOXELS_PER_METRE};
use mork_core::world::light::ActorBox;
use mork_core::world::perception::{BodyLight, Verdict};
use mork_core::world::{ChunkPos, VoxelPos};

use crate::actors::ActorHandle;
use crate::spacing::DoorStep;

/// Arrival tolerance in metres when walking to a lost target's last seen position.
pub const LAST_SEEN_ARRIVAL_M: f32 = 0.25;

/// Share of a kind's first-tick unblocked step that counts as closing progress on a wander leg;
/// scales with pace, acceleration and tick rate so high tick rates and slow paces do not
/// false-stall while blocked ticks still stall. It holds only for a leg that starts from rest:
/// `WanderContent::validate_against_tick` refuses a `pause_min_s` too short for a mob to come to
/// rest, since leftover velocity away from the goal would make a valid leg read as a stall.
const WANDER_PROGRESS_SHARE: f32 = 0.25;

/// Seconds of consecutive non-closing ticks before a blocked wander leg is abandoned for a pause.
const WANDER_STALL_SECONDS: f32 = 0.5;

/// Minimum stall-tick floor so low tick rates allow a few start-up ticks before abandoning a leg.
const MIN_WANDER_STALL_TICKS: u64 = 5;

/// Maximum uniform disk samples tried to pick a wander goal outside the arrival tolerance before
/// falling back to a pause.
const WANDER_GOAL_ATTEMPTS: usize = 4;

/// Multiplier on nominal leg walk time for the wander leg timeout guard against circling or grazing.
const WANDER_LEG_TIMEOUT_FACTOR: f32 = 2.0;

/// Extra seconds added to the wander leg timeout guard for short legs and start-up acceleration.
const WANDER_LEG_TIMEOUT_SLACK_S: f32 = 1.0;

/// Per-mob deterministic PRNG stream (splitmix64, D-276Z5EFVMZJ73CIW): plain `u64` state,
/// zero allocation, seeded from the world's secret and terrain seeds plus the mob's actor handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WanderStream {
    state: u64,
}

impl WanderStream {
    const GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;

    pub(crate) fn for_mob(secret_seed: u64, terrain_seed: u64, mob: ActorHandle) -> Self {
        let base = secret_seed ^ terrain_seed.rotate_left(17);
        let tag = (u64::from(mob.generation) << 16) | u64::from(mob.id);
        let mut mix = Self { state: base ^ tag.wrapping_mul(Self::GAMMA) };
        let seeded = mix.next_u64();
        Self { state: seeded }
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(Self::GAMMA);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Uniform float in `[0, 1)`.
    #[allow(clippy::cast_precision_loss, reason = "top 24 bits of u64 are exact in f32")]
    pub(crate) fn unit_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u32 << 24) as f32
    }

    /// Uniform integer in `min..=max` (`min <= max`).
    pub(crate) fn range_u64(&mut self, min: u64, max: u64) -> u64 {
        let span = max.saturating_sub(min);
        if span == 0 {
            return min;
        }
        min + (self.next_u64() % (span + 1))
    }
}

/// Resolved per-kind wander parameters for a server tick rate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WanderParams {
    /// `MoveInput::forward` in `1..=FULL_INPUT` matching `pace_m_per_s` against `habitus.walk_speed`.
    pub(crate) forward: i8,
    /// Effective wander speed in m/s corresponding to `forward`.
    pub(crate) pace_m_per_s: f32,
    pub(crate) pause_min_ticks: u64,
    pub(crate) pause_max_ticks: u64,
    /// Maximum goal distance from home after reserving stopping deceleration so open-ground wander
    /// stays inside `radius_m`.
    pub(crate) goal_radius_m: f32,
    /// Consecutive non-closing ticks before a blocked wander leg ends and pauses.
    pub(crate) stall_ticks: u64,
    /// Minimum horizontal closing distance (metres) in a tick that counts as progress on a wander leg.
    pub(crate) progress_eps_m: f32,
}

impl WanderParams {
    pub(crate) fn new(wander: WanderContent, habitus: &MorkHabitus, tick_hz: u32) -> Self {
        let forward = wander.forward_input(habitus);
        let pace_m_per_s = wander.effective_pace_m_per_s(habitus);
        let pause_min_ticks = duration_ticks(wander.pause_min_s, tick_hz);
        let pause_max_ticks = duration_ticks(wander.pause_max_s, tick_hz).max(pause_min_ticks);
        let dt = step_seconds(tick_hz);
        let goal_radius_m = wander.goal_radius_m(habitus, tick_hz);
        let stall_ticks = duration_ticks(WANDER_STALL_SECONDS, tick_hz).max(MIN_WANDER_STALL_TICKS);
        let first_step_m = pace_m_per_s.min(habitus.ground_acceleration * dt) * dt;
        let progress_eps_m = (WANDER_PROGRESS_SHARE * first_step_m).max(f32::MIN_POSITIVE);
        Self { forward, pace_m_per_s, pause_min_ticks, pause_max_ticks, goal_radius_m, stall_ticks, progress_eps_m }
    }
}

/// Current phase of an idle mob's wander cycle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum WanderPhase {
    /// Standing still in its slack stance before choosing the next leg.
    Paused { ticks_left: u64 },
    /// Walking slowly toward `goal`, abandoning the leg if blocked or timed out.
    Walking { goal: MorkPosition, ticks_left: u64, best_dist_m: f32, stalled_ticks: u64 },
}

/// Per-mob idle wander state: home anchor, resolved parameters, seeded stream and phase.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WanderState {
    pub(crate) params: WanderParams,
    pub(crate) home: MorkPosition,
    pub(crate) stream: WanderStream,
    pub(crate) phase: WanderPhase,
}

impl WanderState {
    pub(crate) fn new(params: WanderParams, home: MorkPosition, mut stream: WanderStream) -> Self {
        let ticks_left = stream.range_u64(params.pause_min_ticks, params.pause_max_ticks);
        Self { params, home, stream, phase: WanderPhase::Paused { ticks_left } }
    }

    fn next_pause_ticks(&mut self) -> u64 {
        self.stream.range_u64(self.params.pause_min_ticks, self.params.pause_max_ticks)
    }

    /// Re-anchors wander around `pos` in a fresh idle pause after chasing ends.
    pub(crate) fn reset_at(&mut self, pos: MorkPosition) {
        self.home = pos;
        let ticks_left = self.next_pause_ticks();
        self.phase = WanderPhase::Paused { ticks_left };
    }

    /// Starts a leg from `pos`, to a goal drawn about home. Where none is past the arrival tolerance there is no
    /// leg, and a pause begins, of which this tick is one.
    fn choose_leg(&mut self, pos: &MorkPosition, tick_hz: u32) -> Option<MorkPosition> {
        let mut goal = self.home;
        for _ in 0..WANDER_GOAL_ATTEMPTS {
            let angle = self.stream.unit_f32() * std::f32::consts::TAU;
            let dist = self.stream.unit_f32().sqrt() * self.params.goal_radius_m;
            let (sin, cos) = angle.sin_cos();
            let candidate = self.home.moved([sin * dist, 0.0, cos * dist]).unwrap_or(self.home);
            let [dx, _, dz] = pos.to(&candidate);
            goal = candidate;
            if dx * dx + dz * dz > WANDER_ARRIVAL_M * WANDER_ARRIVAL_M {
                break;
            }
        }
        let [dx, _, dz] = pos.to(&goal);
        let leg_dist = dx.hypot(dz);
        if leg_dist <= WANDER_ARRIVAL_M {
            let pause = self.next_pause_ticks();
            self.phase = WanderPhase::Paused { ticks_left: pause.saturating_sub(1) };
            return None;
        }
        let leg_seconds =
            (leg_dist / self.params.pace_m_per_s) * WANDER_LEG_TIMEOUT_FACTOR + WANDER_LEG_TIMEOUT_SLACK_S;
        let ticks_left = duration_ticks(leg_seconds, tick_hz);
        self.phase = WanderPhase::Walking { goal, ticks_left, best_dist_m: leg_dist, stalled_ticks: 0 };
        Some(goal)
    }

    /// The goal of the leg the mob is on, a pause that is over giving way to a new leg.
    pub(crate) fn leg(&mut self, pos: &MorkPosition, tick_hz: u32) -> Option<MorkPosition> {
        match self.phase {
            WanderPhase::Paused { ticks_left: 0 } => self.choose_leg(pos, tick_hz),
            WanderPhase::Paused { .. } => None,
            WanderPhase::Walking { goal, .. } => Some(goal),
        }
    }

    /// Ends the leg, whole or stopped, on a tick the mob has walked: a whole pause follows it.
    pub(crate) fn end_leg(&mut self) {
        let ticks_left = self.next_pause_ticks();
        self.phase = WanderPhase::Paused { ticks_left };
    }

    /// Counts a tick of a mob nothing steps, which takes its pause or its leg's time on as a step would; whether the
    /// leg's time was up, which ends it.
    pub(crate) fn count_tick(&mut self) -> bool {
        match &mut self.phase {
            WanderPhase::Paused { ticks_left } => *ticks_left = ticks_left.saturating_sub(1),
            WanderPhase::Walking { ticks_left: 0, .. } => {
                self.end_leg();
                return true;
            }
            WanderPhase::Walking { ticks_left, .. } => *ticks_left -= 1,
        }
        false
    }

    /// Advances the idle wander state for one tick and returns the mob's `MoveInput`.
    pub(crate) fn step_intent(&mut self, pos: &MorkPosition, current_yaw: u16, tick_hz: u32) -> MoveInput {
        match self.phase {
            WanderPhase::Paused { ticks_left } if ticks_left > 0 => {
                self.phase = WanderPhase::Paused { ticks_left: ticks_left - 1 };
                MoveInput { yaw: current_yaw, ..MoveInput::default() }
            }
            WanderPhase::Paused { .. } => match self.choose_leg(pos, tick_hz) {
                Some(goal) => steer_towards_at_pace(pos, &goal, WANDER_ARRIVAL_M, current_yaw, self.params.forward),
                None => MoveInput { yaw: current_yaw, ..MoveInput::default() },
            },
            WanderPhase::Walking { goal, ticks_left, best_dist_m, stalled_ticks } => {
                let [dx, _, dz] = pos.to(&goal);
                if dx * dx + dz * dz <= WANDER_ARRIVAL_M * WANDER_ARRIVAL_M
                    || ticks_left == 0
                    || stalled_ticks >= self.params.stall_ticks
                {
                    let pause = self.next_pause_ticks();
                    self.phase = WanderPhase::Paused { ticks_left: pause.saturating_sub(1) };
                    return MoveInput { yaw: current_yaw, ..MoveInput::default() };
                }
                self.phase = WanderPhase::Walking { goal, ticks_left: ticks_left - 1, best_dist_m, stalled_ticks };
                steer_towards_at_pace(pos, &goal, WANDER_ARRIVAL_M, current_yaw, self.params.forward)
            }
        }
    }

    /// Updates stall progress after a movement step on an idle tick, tracking the closest
    /// horizontal distance achieved on the leg so small collision skin bounces do not mask a stall.
    pub(crate) fn after_step(&mut self, after: &MorkPosition) {
        let WanderPhase::Walking { goal, ticks_left, best_dist_m, stalled_ticks } = self.phase else { return };
        let [dx, _, dz] = after.to(&goal);
        let dist = dx.hypot(dz);
        let progress = best_dist_m - dist;
        let next_best = best_dist_m.min(dist);
        let next_stalled = if progress >= self.params.progress_eps_m { 0 } else { stalled_ticks + 1 };
        self.phase = WanderPhase::Walking { goal, ticks_left, best_dist_m: next_best, stalled_ticks: next_stalled };
    }
}

/// A mob's currently tracked target and when it was last seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Target {
    pub(crate) handle: ActorHandle,
    pub(crate) last_seen: MorkPosition,
    pub(crate) ticks_unseen: u64,
}

/// How much the reduced tier may read to serve a mob next, for its fall or its check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Allowance {
    /// A turn's.
    Turn,
    /// The tick's whole, alone in the tick, its last try having read past a turn's.
    Alone,
    /// None counted: over held ground, once it is held, alone in a tick, its last try having read past a tick's.
    Held,
}

/// The ticks to come a reduced turn clears a way for, and the most from one turn of a mob to its next.
pub(crate) const WAY_TICKS: usize = 15;

/// What follows the last place of a way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum WayEnd {
    /// The mob stands there until its next turn.
    #[default]
    Stands,
    /// Its wander's leg is over, arrived or stopped.
    Leg,
    /// The last place is past an edge: the mob that takes it falls.
    Drop,
}

/// What the reduced tier keeps of a mob between its turns, apart from `Mob`, which a full step copies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Way {
    /// The places cleared, one for each tick to come.
    places: [MorkPosition; WAY_TICKS],
    len: u8,
    taken: u8,
    pub(crate) end: WayEnd,
    /// Whether the place the mob stands at is known to be a standing one: it passed a check, or is one a turn
    /// cleared, and nothing has been edited about it since.
    pub(crate) checked: bool,
    /// Whether a block in the mob's body is still to be answered for: a falling mob, or one in the air that may become
    /// one, is to look whether it is in one, or the full tier held it for one on its last tick.
    pub(crate) look: bool,
    /// The box of voxels about the place the last turn found the mob at and the places it cleared: an edit in it
    /// touches the mob. Empty, low above high, before a first turn.
    low: [i32; 3],
    high: [i32; 3],
}

impl Way {
    /// No way, no box, and a place that no one has checked.
    pub(crate) const NONE: Self = Self {
        places: [MorkPosition { chunk: [0; 3], offset: [0.0; 3] }; WAY_TICKS],
        len: 0,
        taken: 0,
        end: WayEnd::Stands,
        checked: false,
        look: false,
        low: [i32::MAX; 3],
        high: [i32::MIN; 3],
    };

    /// Drops the places not taken.
    pub(crate) fn drop_places(&mut self) {
        (self.len, self.taken, self.end) = (0, 0, WayEnd::Stands);
    }

    /// Adds the place of the tick after the last; whether there was room for it.
    pub(crate) fn push(&mut self, place: MorkPosition) -> bool {
        let Some(slot) = self.places.get_mut(usize::from(self.len)) else { return false };
        *slot = place;
        self.len += 1;
        true
    }

    /// The place of this tick, and whether it is the way's last.
    pub(crate) fn take(&mut self) -> Option<(MorkPosition, bool)> {
        if self.taken == self.len {
            return None;
        }
        let place = self.places[usize::from(self.taken)];
        self.taken += 1;
        Some((place, self.taken == self.len))
    }

    /// The places cleared and not yet taken.
    pub(crate) fn ahead(&self) -> &[MorkPosition] {
        &self.places[usize::from(self.taken)..usize::from(self.len)]
    }

    /// Makes the box about `stands` and the places not taken: the body of `radius` and `height` at each, with the
    /// voxel under it, grown by `margin` on every side.
    pub(crate) fn bound(&mut self, stands: MorkPosition, radius: f32, height: f32, margin: f32) {
        let (mut low, mut high) = ([i32::MAX; 3], [i32::MIN; 3]);
        let side = radius + margin;
        for place in std::iter::once(&stands).chain(self.ahead()) {
            let corner = |delta| place.moved(delta).unwrap_or(*place).voxel();
            let (from, to) = (corner([-side, -VOXEL_METRES - margin, -side]), corner([side, height + margin, side]));
            low = std::array::from_fn(|axis| low[axis].min(from[axis]));
            high = std::array::from_fn(|axis| high[axis].max(to[axis]));
        }
        (self.low, self.high) = (low, high);
    }

    /// Whether the voxel at `at` is in the box.
    pub(crate) fn bounds(&self, at: [i32; 3]) -> bool {
        (0..3).all(|axis| (self.low[axis]..=self.high[axis]).contains(&at[axis]))
    }
}

/// Which tier has a mob's tick: one at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tier {
    /// The full tier steps it.
    Full,
    /// The reduced tier's, standing or on a way, until a turn of it passes a check over held ground. `ask_at` is
    /// the first of the ticks the sim runs on which it is due a turn.
    Standing { ask_at: u64, allowance: Allowance },
    /// The reduced tier's and falling, until it lands.
    Falling(Allowance),
}

/// Why a mob was not stepped on a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NotStepped {
    /// What its step reads is not all within the sim's reach of a player.
    Unwanted,
    /// It is wanted, and the ground is not held yet.
    Waiting,
}

/// The ticks a mob has not been stepped on for want of its ground since it was made, as `Server::mob_idle` reads
/// them. One that stands for its check is counted by neither.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MobIdle {
    /// Ticks it was not wanted.
    pub unwanted_ticks: u32,
    /// Ticks it waited for its ground.
    pub waited_ticks: u32,
    /// How many ticks in a row the wait it is in now has lasted, 0 while it is in none.
    pub waiting_ticks: u32,
    /// The longest of its waits.
    pub longest_wait_ticks: u32,
}

impl MobIdle {
    /// Counts a tick the mob was stepped on (`None`) or not.
    pub(crate) fn count(&mut self, tick: Option<NotStepped>) {
        match tick {
            Some(NotStepped::Waiting) => self.waited_ticks = self.waited_ticks.saturating_add(1),
            Some(NotStepped::Unwanted) => self.unwanted_ticks = self.unwanted_ticks.saturating_add(1),
            None => {}
        }
        self.waiting_ticks = if tick == Some(NotStepped::Waiting) { self.waiting_ticks.saturating_add(1) } else { 0 };
        self.longest_wait_ticks = self.longest_wait_ticks.max(self.waiting_ticks);
    }
}

/// The hunt of a mob whose kind has one: how long it remembers a target out of sight, and whom it holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HuntState {
    pub(crate) give_up_ticks: u64,
    pub(crate) target: Option<Target>,
}

/// What a mob carries beyond its `Actor` entry, a part for each mechanism its kind has: its resolved sight
/// parameters, its hunt brain state and its idle wander state; and, whatever its kind has, how long it has stood
/// unstepped and which tier has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mob {
    pub(crate) sight: Option<KindSight>,
    pub(crate) hunt: Option<HuntState>,
    pub(crate) wander: Option<WanderState>,
    pub(crate) idle: MobIdle,
    pub(crate) tier: Tier,
    /// Whether what its step reads was all wanted and held on the last tick.
    pub(crate) ready: bool,
}

impl Mob {
    /// A mob made after `ran` ticks of the sim. Its place is checked before the full tier first steps it.
    pub(crate) fn new(
        sight: Option<KindSight>,
        hunt: Option<HuntContent>,
        tick_hz: u32,
        wander: Option<WanderState>,
        ran: u64,
    ) -> Self {
        let hunt = hunt.map(|hunt| HuntState { give_up_ticks: duration_ticks(hunt.give_up_s, tick_hz), target: None });
        let tier = Tier::Standing { ask_at: ran, allowance: Allowance::Turn };
        Self { sight, hunt, wander, idle: MobIdle::default(), tier, ready: false }
    }

    /// Whom it hunts; `None` also for a mob that does not hunt.
    pub(crate) fn target(&self) -> Option<Target> {
        self.hunt.and_then(|hunt| hunt.target)
    }
}

/// Converts a heading in radians (`0` along +Z, `PI/2` along +X) to a wire `yaw: u16`.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "turns in [0, 1) scaled by 65536 and masked to 16 bits fits u16"
)]
pub(crate) fn yaw_from_radians(radians: f32) -> u16 {
    let turns = radians.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
    ((turns * 65536.0).round() as u32 & 0xffff) as u16
}

/// Steers a mob from `from` toward `to` at full speed (`forward = FULL_INPUT`): faces `(dx, dz)` and
/// walks forward unless within horizontal distance `stop_dist`.
pub(crate) fn steer_towards(from: &MorkPosition, to: &MorkPosition, stop_dist: f32, current_yaw: u16) -> MoveInput {
    steer_towards_at_pace(from, to, stop_dist, current_yaw, FULL_INPUT)
}

/// Width of the braking band centred on `reach`: the greater of kinematic stopping distance `v² / (2a)` and one
/// tick's stride `v * dt`, capped at `2 * reach` so `reach` stays at the band's midpoint and a hunter beyond `reach`
/// always receives at least half input.
pub(crate) fn brake_distance(habitus: &MorkHabitus, dt: f32) -> f32 {
    let stride = habitus.walk_speed * dt;
    let band = if habitus.ground_acceleration > 0.0 {
        (habitus.walk_speed * habitus.walk_speed / (2.0 * habitus.ground_acceleration)).max(stride)
    } else {
        stride
    };
    band.min(2.0 * habitus.reach)
}

/// Forward input across the braking band centred on `reach`. Walking straight passes `Some(horiz)` so an elevated
/// target cannot induce horizontal hopping beneath it; a route passes `None`, since it leads away from beneath the
/// target.
#[allow(clippy::cast_possible_truncation, reason = "share is in [0, 1], so share * FULL_INPUT fits i8")]
fn braking_forward(dist: f32, horiz: Option<f32>, habitus: &MorkHabitus, dt: f32) -> i8 {
    // Content holds `reach >= VOXEL_METRES` (`core/src/content/habitus.rs`), and `brake_distance <= 2 * reach`,
    // so `inner >= 0` always; any sub-ULP band yields `+inf` clamped to `1.0`.
    let half_brake = 0.5 * brake_distance(habitus, dt);
    let inner = habitus.reach - half_brake;
    let outer = habitus.reach + half_brake;
    let share = if dist <= inner || horiz == Some(0.0) {
        0.0
    } else {
        let excess = horiz.map_or(dist - inner, |h| (dist - inner).min(h));
        (excess / (outer - inner)).min(1.0)
    };
    (share * f32::from(FULL_INPUT)).round() as i8
}

/// Steers a mob from `from` toward `to` in 3D, ramping `forward` linearly across a band of width `brake_distance`
/// centred on `reach` so a hunter near its reach slows smoothly instead of stepping between full speed and rest.
pub(crate) fn steer_braking(
    from: &MorkPosition,
    to: &MorkPosition,
    habitus: &MorkHabitus,
    dt: f32,
    current_yaw: u16,
) -> MoveInput {
    let [dx, dy, dz] = from.to(to);
    let horiz_sq = dx * dx + dz * dz;
    let yaw = if horiz_sq > 1e-8 { yaw_from_radians(dx.atan2(dz)) } else { current_yaw };
    let horiz = horiz_sq.sqrt();
    let dist = (horiz_sq + dy * dy).sqrt();
    MoveInput { yaw, forward: braking_forward(dist, Some(horiz), habitus, dt), ..MoveInput::default() }
}

/// Steers a mob toward a seen target at `to`: takes `route` when beyond `reach` and caps its `forward` by the
/// distance-only braking share (without the horizontal cap, so a route away from beneath an overhead target moves off
/// at pace), otherwise brakes straight toward `to`.
pub(crate) fn steer_seen(
    from: &MorkPosition,
    to: &MorkPosition,
    habitus: &MorkHabitus,
    dt: f32,
    current_yaw: u16,
    route: impl FnOnce() -> Option<MoveInput>,
) -> MoveInput {
    let [dx, dy, dz] = from.to(to);
    let dist_sq = dx * dx + dy * dy + dz * dz;
    if dist_sq > habitus.reach * habitus.reach
        && let Some(via) = route()
    {
        let cap = braking_forward(dist_sq.sqrt(), None, habitus, dt);
        return MoveInput { forward: via.forward.min(cap), ..via };
    }
    steer_braking(from, to, habitus, dt, current_yaw)
}

/// Steers a mob from `from` toward `to` at the given `forward` input (`1..=FULL_INPUT`), stopping within horizontal
/// distance `stop_dist`.
pub(crate) fn steer_towards_at_pace(
    from: &MorkPosition,
    to: &MorkPosition,
    stop_dist: f32,
    current_yaw: u16,
    pace_forward: i8,
) -> MoveInput {
    let [dx, _, dz] = from.to(to);
    let horiz_sq = dx * dx + dz * dz;
    let yaw = if horiz_sq > 1e-8 { yaw_from_radians(dx.atan2(dz)) } else { current_yaw };
    let forward = if horiz_sq <= stop_dist * stop_dist { 0 } else { pace_forward };
    MoveInput { yaw, forward, ..MoveInput::default() }
}

/// The units a metre is split in where a horizontal place is kept: far finer than a `stuck_m` worth stating, in whole
/// numbers that wrap, so that two places a few metres apart differ by as much anywhere in the world.
const SAMPLE_UNITS_PER_METRE: i32 = 4096;

/// A place across the ground (east and south) in wrapping units, shared by a hunter's stuck sample and its door memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Across([i32; 2]);

impl Across {
    pub(crate) const ZERO: Self = Self([0; 2]);

    pub(crate) fn of(position: &MorkPosition) -> Self {
        #[allow(clippy::cast_possible_wrap, clippy::cast_precision_loss)] // a chunk's edge and the units are small
        let (chunk_units, per_metre) =
            (CHUNK_EDGE_METRES as i32 * SAMPLE_UNITS_PER_METRE, SAMPLE_UNITS_PER_METRE as f32);
        #[allow(clippy::cast_possible_truncation)] // an offset is within its chunk
        Self([0, 2].map(|axis| {
            position.chunk[axis].wrapping_mul(chunk_units).wrapping_add((position.offset[axis] * per_metre) as i32)
        }))
    }

    /// Squared horizontal distance in metres to `other`, exact for places within half the wrapping span.
    pub(crate) fn distance_sq(self, other: Self) -> f32 {
        #[allow(clippy::cast_precision_loss)] // metres apart, or far past any threshold
        let per_metre = SAMPLE_UNITS_PER_METRE as f32;
        #[allow(clippy::cast_precision_loss)]
        let [dx, dz] = [0, 1].map(|axis| other.0[axis].wrapping_sub(self.0[axis]) as f32 / per_metre);
        dx * dx + dz * dz
    }

    /// Signed whole-voxel offset from this place's column on level `axis` (0 or 2) to `voxel`, wrapping as the units
    /// do.
    pub(crate) fn voxel_offset(self, axis: usize, voxel: i32) -> i32 {
        #[allow(clippy::cast_possible_wrap)] // a few voxels to a metre
        const UNITS_PER_VOXEL: i32 = SAMPLE_UNITS_PER_METRE / VOXELS_PER_METRE as i32;
        const _: () = assert!(UNITS_PER_VOXEL > 0 && (UNITS_PER_VOXEL & (UNITS_PER_VOXEL - 1)) == 0);
        voxel.wrapping_mul(UNITS_PER_VOXEL).wrapping_sub(self.0[axis / 2] & !(UNITS_PER_VOXEL - 1)) / UNITS_PER_VOXEL
    }
}

/// Where a hunter was, across, when it last got on from a place, and since when: what says it is getting nowhere.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sample {
    at: Across,
    /// The tick of the sim it was taken on; `u64::MAX` where there is none.
    since: u64,
}

const _: () = assert!(size_of::<Sample>() == 16);

impl Sample {
    pub(crate) const NONE: Self = Self { at: Across::ZERO, since: u64::MAX };

    /// The ticks the hunter at `position` has stayed within `within_m` across of the sample, as of the sim's tick
    /// `now`. Where it has none, or has got that far from it, the sample becomes here and now.
    pub(crate) fn stood_for(&mut self, position: &MorkPosition, now: u64, within_m: f32) -> u64 {
        let here = Across::of(position);
        if self.since == u64::MAX || self.at.distance_sq(here) >= within_m * within_m {
            *self = Self { at: here, since: now };
        }
        now - self.since
    }
}

/// Fixed table of mobs keyed by actor slot, bounded to `capacity.actors - capacity.players`.
pub(crate) struct Mobs {
    /// Each slot's mob with the generation of the actor it is the brain of, so that a handle kept
    /// past its mob reaches the slot's next one no more than the actor table lets it.
    slots: Box<[Option<(u32, Mob)>]>,
    /// Each slot's way, which a mob new to the slot begins without.
    ways: Box<[Way]>,
    /// Each slot's sample, which a mob new to the slot begins without.
    samples: Box<[Sample]>,
    /// Each slot's door-stepping memory, which a mob new to the slot begins without.
    doors: Box<[DoorStep]>,
    count: usize,
    room: usize,
}

impl Mobs {
    pub(crate) fn new(actors: usize, room: usize) -> Self {
        let ways = vec![Way::NONE; actors].into_boxed_slice();
        let samples = vec![Sample::NONE; actors].into_boxed_slice();
        let doors = vec![DoorStep::NONE; actors].into_boxed_slice();
        Self { slots: vec![None; actors].into_boxed_slice(), ways, samples, doors, count: 0, room }
    }

    pub(crate) const fn bytes(actors: usize) -> usize {
        actors * (size_of::<Option<(u32, Mob)>>() + size_of::<Way>() + size_of::<Sample>() + size_of::<DoorStep>())
    }

    /// The sample of the slot `actor` has.
    pub(crate) fn sample_mut(&mut self, actor: ActorHandle) -> &mut Sample {
        &mut self.samples[usize::from(actor.id)]
    }

    /// The door-stepping memory of the slot `actor` has.
    pub(crate) fn door_mut(&mut self, actor: ActorHandle) -> &mut DoorStep {
        &mut self.doors[usize::from(actor.id)]
    }

    pub(crate) fn has_room(&self) -> bool {
        self.count < self.room
    }

    pub(crate) fn count(&self) -> usize {
        self.count
    }

    #[allow(clippy::large_types_passed_by_value, reason = "a spawn moves the mob into its slot, once")]
    pub(crate) fn insert(&mut self, actor: ActorHandle, mob: Mob) {
        let slot = &mut self.slots[usize::from(actor.id)];
        assert!(self.count < self.room, "mob room exceeded");
        assert!(slot.is_none(), "actor slot {} already holds a mob", actor.id);
        *slot = Some((actor.generation, mob));
        self.ways[usize::from(actor.id)] = Way::NONE;
        self.samples[usize::from(actor.id)] = Sample::NONE;
        self.doors[usize::from(actor.id)] = DoorStep::NONE;
        self.count += 1;
    }

    /// Takes away the mob `actor` is the brain of; whether it was there.
    pub(crate) fn remove(&mut self, actor: ActorHandle) -> bool {
        let Some(slot) = self.slots.get_mut(usize::from(actor.id)) else {
            return false;
        };
        if slot.as_ref().is_some_and(|(generation, _)| *generation == actor.generation) {
            *slot = None;
            self.count -= 1;
            true
        } else {
            false
        }
    }

    /// Whether the slot `id` holds a mob, whichever actor it is the brain of.
    pub(crate) fn is_mob(&self, id: u16) -> bool {
        self.slots.get(usize::from(id)).is_some_and(Option::is_some)
    }

    pub(crate) fn get(&self, actor: ActorHandle) -> Option<&Mob> {
        let (generation, mob) = self.slots.get(usize::from(actor.id))?.as_ref()?;
        (*generation == actor.generation).then_some(mob)
    }

    pub(crate) fn get_mut(&mut self, actor: ActorHandle) -> Option<&mut Mob> {
        let (generation, mob) = self.slots.get_mut(usize::from(actor.id))?.as_mut()?;
        (*generation == actor.generation).then_some(mob)
    }

    /// The mob `actor` is the brain of and its way.
    pub(crate) fn with_way(&mut self, actor: ActorHandle) -> Option<(&mut Mob, &mut Way)> {
        let (generation, mob) = self.slots.get_mut(usize::from(actor.id))?.as_mut()?;
        (*generation == actor.generation).then_some((mob, &mut self.ways[usize::from(actor.id)]))
    }
}

/// Whether the player with actor id `id` is looked at on the tick after `ran` ticks the sim has run, a mob looking at
/// a player on one tick of every `every` (`world.look_every_ticks`), so that players whose ids differ modulo `every`
/// are lit on different ticks. The count is wide enough never to wrap, so any `every` keeps every phase.
pub(crate) fn looked_at(ran: u64, id: u16, every: u32) -> bool {
    (ran + u64::from(id)).is_multiple_of(u64::from(every))
}

/// A player's last look: the tick it was on and where they stood at it. All mobs look at once, so what one saw of
/// them is its verdict of that tick.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Look {
    /// The player, whose generation is 0, which is no actor's, where the entry has not been used.
    pub(crate) handle: ActorHandle,
    pub(crate) tick: u64,
    pub(crate) place: MorkPosition,
}

/// The last look of each player, `capacity.players` of them. An entry is found by the player's full handle and not by
/// seat or slot, so that whoever takes either after one who left has no look of theirs.
pub(crate) struct Looks {
    entries: Box<[Look]>,
}

impl Looks {
    pub(crate) fn new(players: usize) -> Self {
        Self { entries: vec![Look::default(); players].into_boxed_slice() }
    }

    pub(crate) const fn bytes(players: usize) -> usize {
        players * size_of::<Look>()
    }

    /// Keeps a look, in the entry of the slot's last holder or else in one whose player is gone. `present` says
    /// whether a handle still names an actor. There is an entry for every seat, and a player's actor is a seat's: only
    /// a test that puts more players in the actor table than there are seats finds none, and those are not looked at.
    pub(crate) fn keep(&mut self, look: Look, present: impl Fn(ActorHandle) -> bool) {
        let at = self
            .entries
            .iter()
            .position(|entry| entry.handle.id == look.handle.id && entry.handle.generation != 0)
            .or_else(|| self.entries.iter().position(|entry| !present(entry.handle)));
        if let Some(at) = at {
            self.entries[at] = look;
        }
    }

    pub(crate) fn of(&self, player: ActorHandle) -> Option<&Look> {
        self.entries.iter().find(|entry| entry.handle == player && player.generation != 0)
    }

    pub(crate) fn all(&self) -> &[Look] {
        &self.entries
    }
}

/// One target's cached `BodyLight` for a single tick, keyed by actor slot, and the revision of the
/// held world its world light was made from.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct CachedLight {
    pub(crate) tick: u64,
    /// The generation of the target the light is of.
    pub(crate) generation: u32,
    pub(crate) world_revision: u64,
    pub(crate) available: bool,
    pub(crate) light: BodyLight,
}

/// Light cache of `capacity.actors` entries, so that each target's light is computed at most once on the tick it is
/// looked at, regardless of how many mobs evaluate it.
pub(crate) struct LightCache {
    entries: Box<[CachedLight]>,
}

impl LightCache {
    pub(crate) fn new(actors: usize) -> Self {
        Self { entries: vec![CachedLight::default(); actors].into_boxed_slice() }
    }

    pub(crate) const fn bytes(actors: usize) -> usize {
        actors * size_of::<CachedLight>()
    }

    pub(crate) fn slot(&mut self, actor: u16) -> &mut CachedLight {
        &mut self.entries[usize::from(actor)]
    }
}

/// What a mob has made of a held sight since its look, beside the verdict, which it does not change: what the look saw
/// is still what the desk is told.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SightMark {
    #[default]
    Unmarked,
    /// A noise of the target came after the look: the sight counts only while the mob still hunts them.
    Heard,
    /// The mob has turned from a target heard since the look: the sight counts no more, or turning back to them would
    /// go to a place older than the last the mob knew.
    Spent,
}

/// One viewer-target pair's recorded perception verdict from the tick it was last evaluated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct VerdictEntry {
    pub(crate) tick: u64,
    pub(crate) viewer_generation: u32,
    pub(crate) target_generation: u32,
    pub(crate) verdict: Verdict,
    pub(crate) lit_voxels: u16,
    pub(crate) mark: SightMark,
}

impl Default for VerdictEntry {
    fn default() -> Self {
        Self {
            tick: 0,
            viewer_generation: 0,
            target_generation: 0,
            verdict: Verdict::Unavailable,
            lit_voxels: 0,
            mark: SightMark::Unmarked,
        }
    }
}

impl VerdictEntry {
    /// Whether it is the verdict of `viewer` on `target` at the look of tick `tick`.
    pub(crate) fn is_of(&self, viewer: ActorHandle, target: ActorHandle, tick: u64) -> bool {
        self.tick == tick && self.viewer_generation == viewer.generation && self.target_generation == target.generation
    }
}

/// Fixed `capacity.actors` × `capacity.actors` table of perception verdicts.
pub(crate) struct Verdicts {
    stride: usize,
    entries: Box<[VerdictEntry]>,
}

impl Verdicts {
    pub(crate) fn new(actors: usize) -> Self {
        Self { stride: actors, entries: vec![VerdictEntry::default(); actors * actors].into_boxed_slice() }
    }

    pub(crate) const fn bytes(actors: usize) -> usize {
        actors * actors * size_of::<VerdictEntry>()
    }

    pub(crate) fn record(
        &mut self,
        viewer: ActorHandle,
        target: ActorHandle,
        tick: u64,
        verdict: Verdict,
        lit_voxels: u16,
    ) {
        let index = usize::from(viewer.id) * self.stride + usize::from(target.id);
        self.entries[index] = VerdictEntry {
            tick,
            viewer_generation: viewer.generation,
            target_generation: target.generation,
            verdict,
            lit_voxels,
            mark: SightMark::Unmarked,
        };
    }

    /// Marks the pair's verdict as heard since its look, unless it is already spent.
    pub(crate) fn mark_heard(&mut self, viewer: ActorHandle, target: ActorHandle) {
        let entry = self.entry_mut(viewer.id, target.id);
        if entry.mark == SightMark::Unmarked {
            entry.mark = SightMark::Heard;
        }
    }

    /// Spends the pair's sight where it has been heard since its look, as the mob turns from the target.
    pub(crate) fn spend_heard(&mut self, viewer: ActorHandle, target: ActorHandle) {
        let entry = self.entry_mut(viewer.id, target.id);
        if entry.mark == SightMark::Heard {
            entry.mark = SightMark::Spent;
        }
    }

    fn entry_mut(&mut self, viewer: u16, target: u16) -> &mut VerdictEntry {
        &mut self.entries[usize::from(viewer) * self.stride + usize::from(target)]
    }

    pub(crate) fn get(&self, viewer: u16, target: u16) -> VerdictEntry {
        let index = usize::from(viewer) * self.stride + usize::from(target);
        self.entries[index]
    }
}

const EMPTY_BEAM: Beam = Beam {
    frame: ChunkPos::new(0, 0, 0),
    eye: [0.0; 3],
    look: [0.0, 0.0, 1.0],
    cos_half_angle: 1.0,
    range: 0.0,
    level: 0,
};

/// Pre-allocated perception scratch reused for every target evaluated on a tick.
pub(crate) struct PerceptionScratch {
    pub(crate) actor_box: ActorBox,
    pub(crate) point_lights: Box<[(VoxelPos, u8)]>,
    pub(crate) beams: Box<[Beam]>,
}

impl PerceptionScratch {
    /// `reach_voxels` is how far about a target its light is flooded (`perception::sight_reach`).
    pub(crate) fn new(actors: usize, reach_voxels: usize) -> Self {
        let mut actor_box = ActorBox::new();
        actor_box.set_reach(reach_voxels);
        Self {
            actor_box,
            point_lights: vec![(VoxelPos::new(0, 0, 0), 0); actors].into_boxed_slice(),
            beams: vec![EMPTY_BEAM; actors].into_boxed_slice(),
        }
    }

    pub(crate) const fn heap_bytes(actors: usize) -> usize {
        ActorBox::heap_bytes() + actors * (size_of::<(VoxelPos, u8)>() + size_of::<Beam>())
    }
}

#[cfg(test)]
mod tests {
    use mork_core::content::MAX_TICK_HZ;
    use mork_core::movement::{ActorState, Ladders, Solids, step};
    use mork_core::protocol::INCARNATIONS;
    use mork_core::world::block::Facing;

    use super::*;

    struct FlatFloor {
        pen_box: Option<(i32, i32)>,
    }

    /// The slot's first mobs are told apart by the wire's incarnation, and its occupants past the
    /// 32 the wire tells apart still walk their own paths.
    #[test]
    fn wander_streams_differ_across_a_slots_occupants_past_the_wire_s_incarnations() {
        let draws = |generation| {
            let mut stream = WanderStream::for_mob(42, 7, ActorHandle { id: 3, generation });
            [stream.next_u64(), stream.next_u64()]
        };
        let occupants: Vec<_> =
            (1..=3 * u32::from(INCARNATIONS)).map(|generation| (generation, draws(generation))).collect();
        for (at, (generation, first)) in occupants.iter().enumerate() {
            assert_eq!(draws(*generation), *first, "a stream is the same for the same occupant");
            assert!(
                occupants[at + 1..].iter().all(|(_, other)| other != first),
                "generation {generation} shares its stream with a later occupant"
            );
        }
    }

    impl Solids for FlatFloor {
        fn solid(&self, voxel: [i32; 3]) -> bool {
            if voxel[1] <= 7 {
                return true;
            }
            if let Some((min_v, max_v)) = self.pen_box
                && voxel[1] <= 9
                && (voxel[0] < min_v || voxel[0] > max_v || voxel[2] < min_v || voxel[2] > max_v)
            {
                return true;
            }
            false
        }
    }

    impl Ladders for FlatFloor {
        fn ladder(&self, _voxel: [i32; 3]) -> Option<Facing> {
            None
        }
    }

    #[test]
    fn open_ground_wander_at_max_tick_hz_does_not_false_stall_and_blocked_leg_still_stalls() {
        let tick_hz = MAX_TICK_HZ;
        let dt = step_seconds(tick_hz);
        let habitus = MorkHabitus {
            radius: 0.3,
            height: 1.8,
            eye_height: 1.6,
            walk_speed: 3.0,
            ground_acceleration: 30.0,
            air_acceleration: 8.0,
            jump_speed: 6.0,
            gravity: 24.0,
            terminal_speed: 40.0,
            step_height: 0.6,
            reach: 1.5,
            flight: mork_core::content::MorkFlight::default(),
            fly_through: mork_core::content::MorkFlight::default(),
            climbing: mork_core::content::MorkClimbing::default(),
        };
        let wander = WanderContent { pace_m_per_s: 0.9, pause_min_s: 0.2, pause_max_s: 0.3, radius_m: 6.0 };
        assert_eq!(wander.validate(), Ok(()));
        assert_eq!(wander.validate_against_habitus(&habitus), Ok(()));
        assert_eq!(wander.validate_against_tick(&habitus, tick_hz), Ok(()));

        let params = WanderParams::new(wander, &habitus, tick_hz);
        let start_pos =
            MorkPosition { chunk: [0, 0, 0], offset: [0.5, 0.0, 0.5] }.moved([0.0, 4.001, 0.0]).expect("in world");

        // Open ground: mob walks a full leg past stall_ticks and arrives at its goal with zero stalls.
        let floor = FlatFloor { pen_box: None };
        let mut state = ActorState { position: start_pos, grounded: true, ..ActorState::default() };
        let mut ws =
            WanderState::new(params, start_pos, WanderStream::for_mob(42, 7, ActorHandle { id: 1, generation: 1 }));
        let mut active_goal = None;
        let mut walk_ticks = 0u64;
        let mut arrived = false;
        for _ in 0..10_000 {
            let intent = ws.step_intent(&state.position, state.yaw, tick_hz);
            state = step(&habitus, dt, &state, intent, &floor);
            ws.after_step(&state.position);
            match ws.phase {
                WanderPhase::Walking { goal, stalled_ticks, .. } => {
                    assert_eq!(stalled_ticks, 0, "open-ground wander at {tick_hz} Hz must not stall");
                    active_goal = Some(goal);
                    walk_ticks += 1;
                }
                WanderPhase::Paused { .. } if active_goal.is_some() => {
                    let goal = active_goal.expect("goal");
                    let [dx, _, dz] = state.position.to(&goal);
                    let dist = dx.hypot(dz);
                    assert!(
                        dist <= WANDER_ARRIVAL_M,
                        "leg ended at {dist:.3} m from goal instead of arriving within {WANDER_ARRIVAL_M} m"
                    );
                    arrived = true;
                    break;
                }
                WanderPhase::Paused { .. } => {}
            }
        }
        assert!(arrived, "open-ground wander leg completed by arrival at {tick_hz} Hz");
        assert!(
            walk_ticks > params.stall_ticks,
            "leg walked {walk_ticks} ticks (exceeding stall threshold {}) without stalling",
            params.stall_ticks
        );

        // Tight 2x2-voxel pen at 1000 Hz: blocked leg still stalls and abandons well before timeout.
        let pen = FlatFloor { pen_box: Some((0, 1)) };
        let mut state = ActorState { position: start_pos, grounded: true, ..ActorState::default() };
        let mut ws =
            WanderState::new(params, start_pos, WanderStream::for_mob(42, 7, ActorHandle { id: 1, generation: 1 }));
        let mut entered = false;
        let mut last_ticks_left = 0u64;
        let mut last_stalled_ticks = 0u64;
        let mut abandoned = false;
        for _ in 0..3_000 {
            let intent = ws.step_intent(&state.position, state.yaw, tick_hz);
            state = step(&habitus, dt, &state, intent, &pen);
            ws.after_step(&state.position);
            match ws.phase {
                WanderPhase::Walking { ticks_left, stalled_ticks, .. } => {
                    entered = true;
                    last_ticks_left = ticks_left;
                    last_stalled_ticks = stalled_ticks;
                }
                WanderPhase::Paused { .. } if entered => {
                    abandoned = true;
                    break;
                }
                WanderPhase::Paused { .. } => {}
            }
        }
        assert!(abandoned, "blocked wander leg at {tick_hz} Hz still abandoned by stall: {:?}", ws.phase);
        assert!(
            last_ticks_left > 0,
            "blocked leg abandoned by stall rather than timing out (last_ticks_left={last_ticks_left})"
        );
        assert!(
            last_stalled_ticks >= params.stall_ticks,
            "blocked leg ended on a stall, not by arrival ({last_stalled_ticks} of {} stalled ticks)",
            params.stall_ticks
        );
    }

    fn braking_habitus() -> MorkHabitus {
        MorkHabitus {
            radius: 0.35,
            height: 1.8,
            eye_height: 1.6,
            walk_speed: 3.0,
            ground_acceleration: 30.0,
            air_acceleration: 4.0,
            jump_speed: 6.0,
            gravity: 24.0,
            terminal_speed: 50.0,
            step_height: 0.6,
            reach: 1.5,
            flight: mork_core::content::MorkFlight::default(),
            fly_through: mork_core::content::MorkFlight::default(),
            climbing: mork_core::content::MorkClimbing::default(),
        }
    }

    #[test]
    fn brake_distance_uses_stopping_distance_or_one_tick_stride() {
        let dt = step_seconds(30);
        let habitus = braking_habitus();
        // v^2 / (2a) = 0.15 m > v * dt = 0.10 m.
        assert!((brake_distance(&habitus, dt) - 0.15).abs() < 1e-6);
        // High acceleration: stopping distance 0.0225 m < one-tick stride 0.10 m.
        let snappy = MorkHabitus { ground_acceleration: 200.0, ..habitus };
        assert!((brake_distance(&snappy, dt) - 0.10).abs() < 1e-6);
        let instant = MorkHabitus { ground_acceleration: 0.0, ..habitus };
        assert!((brake_distance(&instant, dt) - 0.10).abs() < 1e-6);
        // Slow braking: stopping distance 320 m is capped at 2 * reach (1.0 m).
        let sluggish = MorkHabitus { walk_speed: 8.0, ground_acceleration: 0.1, reach: 0.5, ..habitus };
        assert!((brake_distance(&sluggish, dt) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn steer_braking_ramps_across_reach_and_does_not_hop_under_a_ledge() {
        let dt = step_seconds(30);
        let habitus = braking_habitus();
        let origin = MorkPosition::at_metres([0.0, 4.0, 0.0]).expect("in world");
        let target = |dx: f32, dy: f32| origin.moved([dx, dy, 0.0]).expect("in world");
        let band = brake_distance(&habitus, dt);
        let inner = habitus.reach - 0.5 * band;
        let outer = habitus.reach + 0.5 * band;

        // Flat ground: zero on and inside inner, full on and past outer, rising between.
        assert_eq!(steer_braking(&origin, &target(inner - 0.05, 0.0), &habitus, dt, 0).forward, 0);
        assert_eq!(steer_braking(&origin, &target(inner, 0.0), &habitus, dt, 0).forward, 0);
        assert_eq!(steer_braking(&origin, &target(outer, 0.0), &habitus, dt, 0).forward, FULL_INPUT);
        assert_eq!(steer_braking(&origin, &target(outer + 0.5, 0.0), &habitus, dt, 0).forward, FULL_INPUT);
        let quarter = steer_braking(&origin, &target(inner + 0.25 * band, 0.0), &habitus, dt, 0).forward;
        let middle = steer_braking(&origin, &target(habitus.reach, 0.0), &habitus, dt, 0).forward;
        let three_quarters = steer_braking(&origin, &target(inner + 0.75 * band, 0.0), &habitus, dt, 0).forward;
        assert!(0 < quarter && quarter < middle && middle < three_quarters && three_quarters < FULL_INPUT);
        assert_eq!(middle, 64, "half of FULL_INPUT at reach");

        // Player on a ledge above: no forward wish directly beneath, and stepping from just off beneath settles
        // without hopping back and forth.
        assert_eq!(steer_braking(&origin, &target(0.0, habitus.reach), &habitus, dt, 0).forward, 0);
        assert_eq!(steer_braking(&origin, &target(0.0, habitus.reach + 0.5), &habitus, dt, 0).forward, 0);
        let off = steer_braking(&origin, &target(0.02, habitus.reach), &habitus, dt, 0).forward;
        assert!(off > 0 && off < 25, "horizontal cap slows approach directly under a ledge: {off}");

        let floor = FlatFloor { pen_box: None };
        let ledge_player = origin.moved([0.0, habitus.reach, 0.0]).expect("in world");
        let mut state = ActorState {
            position: origin.moved([-0.05, 0.0, 0.0]).expect("in world"),
            grounded: true,
            ..ActorState::default()
        };
        let mut reversed = 0;
        for _ in 0..30 {
            let wish = steer_braking(&state.position, &ledge_player, &habitus, dt, state.yaw);
            state = step(&habitus, dt, &state, wish, &floor);
            if state.velocity[0] < -1e-3 {
                reversed += 1;
            }
        }
        assert_eq!(reversed, 0, "hunter does not overshoot and hop back under a ledge");
        assert!(state.velocity[0].abs() < 1e-3, "settled under the ledge: {:?}", state.velocity);
    }

    #[test]
    fn a_slow_braking_hunter_still_reaches_its_target() {
        let dt = step_seconds(30);
        let habitus = MorkHabitus { walk_speed: 8.0, ground_acceleration: 0.1, reach: 0.5, ..braking_habitus() };
        assert_eq!(habitus.validate(), Ok(()), "content allows a slow-braking hunter");
        assert_eq!(habitus.validate_against_tick(30), Ok(()));
        let floor = FlatFloor { pen_box: None };
        let target = MorkPosition::at_metres([0.0, 4.0, 0.0]).expect("in world");
        let mut state = ActorState {
            position: target.moved([-0.6, 0.0, 0.0]).expect("in world"),
            grounded: true,
            ..ActorState::default()
        };
        let mut arrived = false;
        for _ in 0..120 {
            let wish = steer_braking(&state.position, &target, &habitus, dt, state.yaw);
            state = step(&habitus, dt, &state, wish, &floor);
            let [dx, dy, dz] = state.position.to(&target);
            if dx * dx + dy * dy + dz * dz <= habitus.reach * habitus.reach {
                arrived = true;
                break;
            }
        }
        assert!(
            arrived,
            "slow-braking hunter from 0.6 m never came within reach {}: ended at {:?}",
            habitus.reach,
            state.position.to(&target)
        );
    }

    #[test]
    fn a_routed_hunter_beneath_an_overhead_target_moves_off_along_its_route() {
        let dt = step_seconds(30);
        let habitus = braking_habitus();
        let origin = MorkPosition::at_metres([0.0, 4.0, 0.0]).expect("in world");
        // Player stands directly overhead past reach (e.g. on an upper floor reached by stairs).
        let overhead = origin.moved([0.0, habitus.reach + 0.5, 0.0]).expect("in world");
        let route_east = MoveInput { yaw: 16384, forward: FULL_INPUT, ..MoveInput::default() };

        // Walking straight without a route still stays put (no horizontal hopping beneath the player).
        let straight = steer_seen(&origin, &overhead, &habitus, dt, 0, || None);
        assert_eq!(straight.forward, 0, "unrouted hunter stays put directly beneath the player");

        // With a route leading away to the stairs, the hunter moves off along it at full pace.
        let routed = steer_seen(&origin, &overhead, &habitus, dt, 0, || Some(route_east));
        assert_eq!(routed, route_east, "routed hunter moves off along its route beneath an overhead target");

        // Just past reach overhead (still inside the braking band), a route moves at the distance-only braking pace.
        let just_above = origin.moved([0.0, habitus.reach + 0.02, 0.0]).expect("in world");
        let slow_routed = steer_seen(&origin, &just_above, &habitus, dt, 0, || Some(route_east));
        assert_eq!(slow_routed.yaw, route_east.yaw);
        assert!(
            slow_routed.forward > 64 && slow_routed.forward < FULL_INPUT,
            "just past reach overhead, routed speed is capped by distance alone: {slow_routed:?}"
        );
    }
}
