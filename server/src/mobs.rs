//! The server's mobs: plain data in fixed tables keyed by actor handle, sized from `capacity.actors`
//! (D-JVZKFAZKHJMQBQBJ, D-PSG42SGCEEZ762OS). Mobs share `ActorTable` and `movement::step` with
//! players; this module holds their kind parameters, brain state, per-tick light cache, verdict
//! table and perception scratch.

use std::num::NonZeroU64;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{HuntContent, KindSight, MorkHabitus, WANDER_ARRIVAL_M, WanderContent};
use mork_core::movement::{FULL_INPUT, MoveInput, duration_ticks, step_seconds};
use mork_core::world::cone::Beam;
use mork_core::world::coords::{CHUNK_EDGE_METRES, VOXEL_METRES, VOXELS_PER_METRE};
use mork_core::world::light::ActorBox;
use mork_core::world::perception::{BodyLight, Verdict};
use mork_core::world::{ChunkPos, VoxelPos};

use crate::actors::ActorHandle;
use crate::sim::herds::HerdId;
use crate::spacing::DoorStep;
use crate::stats::HerdStayedLive;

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

/// Where a live herded mob's herd stands and how close it keeps when milling, queried only when a
/// wander leg is chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HerdAnchor {
    pub(crate) place: MorkPosition,
    pub(crate) near_radius_m: f32,
}

/// Horizontal offset `(dx_m, dz_m)` from `from` to `to` in exact `f64` metres when strictly
/// farther than `radius_m`, or `None` when within `radius_m`.
#[allow(clippy::cast_precision_loss, reason = "chunk deltas fit exact f64 across the world")]
fn beyond_radius(from: &MorkPosition, to: &MorkPosition, radius_m: f32) -> Option<(f64, f64)> {
    let chunk_m = f64::from(CHUNK_EDGE_METRES);
    let dx = (i64::from(to.chunk[0]) - i64::from(from.chunk[0])) as f64 * chunk_m + f64::from(to.offset[0])
        - f64::from(from.offset[0]);
    let dz = (i64::from(to.chunk[2]) - i64::from(from.chunk[2])) as f64 * chunk_m + f64::from(to.offset[2])
        - f64::from(from.offset[2]);
    let r = f64::from(radius_m);
    (dx * dx + dz * dz > r * r).then_some((dx, dz))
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

    /// Starts a leg from `pos`: toward a point drawn within `near_radius_m` of the mob's herd when
    /// it stands farther than that from the herd (capped to `goal_radius_m`, moving `home` to the
    /// leg's end), or milling about `home` otherwise. Where none is past the arrival tolerance
    /// there is no leg, and a pause begins, of which this tick is one.
    fn choose_leg(
        &mut self,
        pos: &MorkPosition,
        tick_hz: u32,
        herd: impl FnOnce() -> Option<HerdAnchor>,
    ) -> Option<MorkPosition> {
        let mut goal = self.home;
        let mut pulled_to_herd = false;
        if let Some(anchor) = herd()
            && let Some((dx_herd, dz_herd)) = beyond_radius(pos, &anchor.place, anchor.near_radius_m)
        {
            pulled_to_herd = true;
            let max_leg = f64::from(self.params.goal_radius_m);
            for _ in 0..WANDER_GOAL_ATTEMPTS {
                let angle = self.stream.unit_f32() * std::f32::consts::TAU;
                let dist = self.stream.unit_f32().sqrt() * anchor.near_radius_m;
                let (sin, cos) = angle.sin_cos();
                let tx = dx_herd + f64::from(sin * dist);
                let tz = dz_herd + f64::from(cos * dist);
                let target_dist = (tx * tx + tz * tz).sqrt();
                let (step_x, step_z) = if target_dist > max_leg {
                    let scale = max_leg / target_dist;
                    (tx * scale, tz * scale)
                } else {
                    (tx, tz)
                };
                #[allow(clippy::cast_possible_truncation, reason = "step is bounded by goal_radius_m")]
                let candidate = pos.moved([step_x as f32, 0.0, step_z as f32]).unwrap_or(*pos);
                let [dx, _, dz] = pos.to(&candidate);
                goal = candidate;
                if dx * dx + dz * dz > WANDER_ARRIVAL_M * WANDER_ARRIVAL_M {
                    break;
                }
            }
        } else {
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
        }
        let [dx, _, dz] = pos.to(&goal);
        let leg_dist = dx.hypot(dz);
        if leg_dist <= WANDER_ARRIVAL_M {
            let pause = self.next_pause_ticks();
            self.phase = WanderPhase::Paused { ticks_left: pause.saturating_sub(1) };
            return None;
        }
        if pulled_to_herd {
            self.home = goal;
        }
        let leg_seconds =
            (leg_dist / self.params.pace_m_per_s) * WANDER_LEG_TIMEOUT_FACTOR + WANDER_LEG_TIMEOUT_SLACK_S;
        let ticks_left = duration_ticks(leg_seconds, tick_hz);
        self.phase = WanderPhase::Walking { goal, ticks_left, best_dist_m: leg_dist, stalled_ticks: 0 };
        Some(goal)
    }

    /// The goal of the leg the mob is on, a pause that is over giving way to a new leg.
    pub(crate) fn leg(
        &mut self,
        pos: &MorkPosition,
        tick_hz: u32,
        herd: impl FnOnce() -> Option<HerdAnchor>,
    ) -> Option<MorkPosition> {
        match self.phase {
            WanderPhase::Paused { ticks_left: 0 } => self.choose_leg(pos, tick_hz, herd),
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
    pub(crate) fn step_intent(
        &mut self,
        pos: &MorkPosition,
        current_yaw: u16,
        tick_hz: u32,
        herd: impl FnOnce() -> Option<HerdAnchor>,
    ) -> MoveInput {
        match self.phase {
            WanderPhase::Paused { ticks_left } if ticks_left > 0 => {
                self.phase = WanderPhase::Paused { ticks_left: ticks_left - 1 };
                MoveInput { yaw: current_yaw, ..MoveInput::default() }
            }
            WanderPhase::Paused { .. } => match self.choose_leg(pos, tick_hz, herd) {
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

/// The ticks to come a reduced turn clears a way for (the round may serve the next turn later).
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

    /// Whether the inclusive voxel box `[low, high]` overlaps this way's box (empty box never overlaps).
    pub(crate) fn overlaps(&self, low: [i32; 3], high: [i32; 3]) -> bool {
        (0..3).all(|axis| {
            self.low[axis] <= self.high[axis] && self.low[axis] <= high[axis] && low[axis] <= self.high[axis]
        })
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
    /// The sim's tick from which it may hit a block again, whatever its tier or target does between.
    pub(crate) hit_from: u64,
    /// The sim's tick the swing it has under way lands on. Nothing of the hit is kept with it: all that a hit goes by
    /// is asked again then.
    pub(crate) swing_lands: Option<NonZeroU64>,
}

/// Why a mob that has been away for at least `fold_after_s` looks stayed live on its last look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FoldBlock {
    /// No nearby herd had room and no line in `max_herds` was free.
    NoLine,
    /// Unherded mob with no room left in `max_members`.
    NoRoom,
}

/// What of a mob the herd gauges count; none of it is saved but the herd.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct HerdPart {
    herd: Option<HerdId>,
    /// Whether it stood past `join_radius_m` from its herd's place when it was last looked at.
    far: bool,
    /// Why it stayed live on its last eligible folding look, if any.
    fold_block: Option<FoldBlock>,
}

/// The herd gauges that live mobs make, which change only as a mob's part in them does, so that telling them walks
/// no mob.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct HerdCounts {
    pub(crate) live: u32,
    pub(crate) far: u32,
    pub(crate) stayed_live: HerdStayedLive,
}

impl HerdCounts {
    /// Each count with whether `part` is in it.
    fn of(&mut self, part: HerdPart) -> [(&mut u32, bool); 4] {
        [
            (&mut self.live, part.herd.is_some()),
            (&mut self.far, part.far),
            (&mut self.stayed_live.no_line, part.fold_block == Some(FoldBlock::NoLine)),
            (&mut self.stayed_live.no_room, part.fold_block == Some(FoldBlock::NoRoom)),
        ]
    }

    fn add(&mut self, part: HerdPart) {
        for (count, counted) in self.of(part) {
            *count += u32::from(counted);
        }
    }

    fn take(&mut self, part: HerdPart) {
        for (count, counted) in self.of(part) {
            *count -= u32::from(counted);
        }
    }
}

/// What a mob carries beyond its `Actor` entry, a part for each mechanism its kind has: its resolved sight
/// parameters, its hunt brain state and its idle wander state; and, whatever its kind has, how long it has stood
/// unstepped and which tier has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mob {
    pub(crate) sight: Option<KindSight>,
    pub(crate) hunt: Option<HuntState>,
    pub(crate) wander: Option<WanderState>,
    /// Its part in the herd gauges, which `Mobs` alone changes, as it counts them.
    part: HerdPart,
    /// Consecutive once-a-second looks that found this mob strictly past folding reach, capped at
    /// `fold_after_s` and never saved.
    pub(crate) away_looks: u32,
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
        herd: Option<HerdId>,
        ran: u64,
    ) -> Self {
        let hunt = hunt.map(|hunt| HuntState {
            give_up_ticks: duration_ticks(hunt.give_up_s, tick_hz),
            target: None,
            hit_from: 0,
            swing_lands: None,
        });
        let tier = Tier::Standing { ask_at: ran, allowance: Allowance::Turn };
        Self {
            sight,
            hunt,
            wander,
            part: HerdPart { herd, ..HerdPart::default() },
            away_looks: 0,
            idle: MobIdle::default(),
            tier,
            ready: false,
        }
    }

    /// The herd it belongs to, if any.
    pub(crate) fn herd(&self) -> Option<HerdId> {
        self.part.herd
    }

    /// Why it stayed live on its last eligible folding look, if any.
    #[cfg(test)]
    pub(crate) fn fold_block(&self) -> Option<FoldBlock> {
        self.part.fold_block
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

    /// The metres along x and z from this place to `other`, exact as [`Across::distance_sq`] is.
    fn to(self, other: Self) -> [f32; 2] {
        #[allow(clippy::cast_precision_loss)] // metres apart, or far past any threshold
        let per_metre = SAMPLE_UNITS_PER_METRE as f32;
        #[allow(clippy::cast_precision_loss)]
        [0, 1].map(|axis| other.0[axis].wrapping_sub(self.0[axis]) as f32 / per_metre)
    }

    /// Squared horizontal distance in metres to `other`, exact for places within half the wrapping span.
    pub(crate) fn distance_sq(self, other: Self) -> f32 {
        let [dx, dz] = self.to(other);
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
    /// The tick of the sim it was taken on, with [`FLOWN`] set where the hunter has been in the air since;
    /// `u64::MAX` where there is none.
    since: u64,
}

/// No tick of the sim gets this far.
const FLOWN: u64 = 1 << 63;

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

    /// [`Sample::stood_for`] on faceted ground, asked only where the hunter stands on ground. One that has stayed on it
    /// since the sample has got on where it is `ahead_m` from it, whichever way: along a wall too. One that has flown
    /// since ([`Sample::flew`]) may have bounced off a face, and comes down about where it rose: it has got on only
    /// where it is `ahead_m` further along its `wish`, a unit way or none, than the sample, or `away_m` from it any way
    /// at all.
    pub(crate) fn stood_on_ground(
        &mut self,
        position: &MorkPosition,
        wish: [f32; 2],
        now: u64,
        ahead_m: f32,
        away_m: f32,
    ) -> u64 {
        let here = Across::of(position);
        let [dx, dz] = self.at.to(here);
        let got_on = if self.since & FLOWN == 0 {
            self.at.distance_sq(here) >= ahead_m * ahead_m
        } else {
            dx * wish[0] + dz * wish[1] >= ahead_m || self.at.distance_sq(here) >= away_m * away_m
        };
        if self.since == u64::MAX || got_on {
            *self = Self { at: here, since: now };
        }
        self.stood(now)
    }

    /// Marks that the hunter has been in the air since the sample, if it has one.
    pub(crate) fn flew(&mut self) {
        if self.since != u64::MAX {
            self.since |= FLOWN;
        }
    }

    /// The ticks since the sample was taken, as of `now`: none where there is no sample.
    pub(crate) fn stood(self, now: u64) -> u64 {
        if self.since == u64::MAX { 0 } else { now - (self.since & !FLOWN) }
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
    herd_counts: HerdCounts,
    room: usize,
}

impl Mobs {
    pub(crate) fn new(actors: usize, room: usize) -> Self {
        let ways = vec![Way::NONE; actors].into_boxed_slice();
        let samples = vec![Sample::NONE; actors].into_boxed_slice();
        let doors = vec![DoorStep::NONE; actors].into_boxed_slice();
        let slots = vec![None; actors].into_boxed_slice();
        Self { slots, ways, samples, doors, count: 0, herd_counts: HerdCounts::default(), room }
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
        self.herd_counts.add(mob.part);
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
        let Some((_, mob)) = slot.take_if(|(generation, _)| *generation == actor.generation) else {
            return false;
        };
        self.herd_counts.take(mob.part);
        self.count -= 1;
        true
    }

    /// The herd gauges of the live mobs.
    pub(crate) fn herd_counts(&self) -> HerdCounts {
        self.herd_counts
    }

    /// Keeps whether the mob `actor` is the brain of stood far from its herd on the look just made.
    pub(crate) fn set_far(&mut self, actor: ActorHandle, far: bool) {
        self.change_part(actor, |part| part.far = far);
    }

    /// Keeps why the mob `actor` is the brain of could not fold on the look just made, if it was to.
    pub(crate) fn set_fold_block(&mut self, actor: ActorHandle, fold_block: Option<FoldBlock>) {
        self.change_part(actor, |part| part.fold_block = fold_block);
    }

    /// Gives a mob that was spawned without one to `herd`.
    #[cfg(test)]
    pub(crate) fn set_herd(&mut self, actor: ActorHandle, herd: HerdId) {
        self.change_part(actor, |part| part.herd = Some(herd));
    }

    /// The one way a mob's part in the herd gauges changes, which keeps the counts with it.
    fn change_part(&mut self, actor: ActorHandle, change: impl FnOnce(&mut HerdPart)) {
        let mut part = self.get(actor).expect("live mob").part;
        self.herd_counts.take(part);
        change(&mut part);
        self.herd_counts.add(part);
        self.get_mut(actor).expect("live mob").part = part;
    }

    /// Whether the slot `id` holds a mob, whichever actor it is the brain of.
    pub(crate) fn is_mob(&self, id: u16) -> bool {
        self.slots.get(usize::from(id)).is_some_and(Option::is_some)
    }

    /// The herd the live mob in slot `id` belongs to, if any.
    pub(crate) fn herd_of(&self, id: u16) -> Option<HerdId> {
        self.slots.get(usize::from(id))?.as_ref()?.1.herd()
    }

    /// How many live mobs currently belong to `herd`.
    pub(crate) fn live_in_herd(&self, herd: HerdId) -> u32 {
        let count =
            self.slots.iter().filter(|slot| slot.as_ref().is_some_and(|(_, mob)| mob.herd() == Some(herd))).count();
        u32::try_from(count).expect("live mobs fit u32")
    }

    /// How many live mobs currently belong to any herd.
    #[cfg(test)]
    pub(crate) fn live_herded(&self) -> u32 {
        let count = self.slots.iter().filter(|slot| slot.as_ref().is_some_and(|(_, mob)| mob.herd().is_some())).count();
        u32::try_from(count).expect("live mobs fit u32")
    }

    /// Every live mob with its actor slot id, in ascending slot order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (u16, &Mob)> {
        self.slots.iter().enumerate().filter_map(|(id, slot)| {
            let (_, mob) = slot.as_ref()?;
            Some((u16::try_from(id).expect("actor id fits"), mob))
        })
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
            lying: mork_core::content::MorkLying::default(),
            prone: mork_core::content::MorkProne::default(),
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
            let intent = ws.step_intent(&state.position, state.yaw, tick_hz, || None);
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
            let intent = ws.step_intent(&state.position, state.yaw, tick_hz, || None);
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
}
