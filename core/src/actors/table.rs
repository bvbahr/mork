//! The live actors: a fixed number of slots keyed by generational handle (D-JVZKFAZKHJMQBQBJ),
//! placed in the session block, each actor a figure of a loaded kind. A pump advances every
//! actor's clocks and position, composes it, and writes the frame's view: one palette row and one
//! camera-relative placement per actor, grouped by kind and by the level of its mesh its distance gives,
//! so that a client draws each occupied pair with one instanced call. Nothing here allocates.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use super::arena::{Arena, Full};
use super::compose::{
    Action, ActorInput, CommonInput, DollInput, FigureInput, MobInput, Scratch, advance_stance_weight,
    attack_clip_time, lower_body_unwind, target_stance_weight,
};
use super::doll::Doll;
use super::glb::MorkActorVertex;
use super::motion::{Motion, Support};
use super::pose::BoneXform;
use super::position::MorkPosition;
use super::rig::Humanoid;
use super::rigs::{BoneSphere, Figure, Kind, Rigs};
use crate::content::MAX_ACTOR_POSE_EVERY;
use crate::world::cone::{MorkBounds, ShadeActorPose, middle_same};
use crate::world::light::{ActorLight, MAX_LIGHT};

/// Margin added to a posed actor's culling bounds on each side except the feet, matching
/// `actors_cull_box` so shading bounds agree with the renderer's.
const CULL_MARGIN_METRES: f32 = 0.05;

/// Names an actor. Generation 0 never names one, so a zeroed handle is a null handle.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkActorHandle {
    pub slot: u32,
    pub generation: u32,
}

/// Where an actor's palette row is drawn: its origin in metres from the camera, and its heading.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkPlacement {
    pub offset: [f32; 3],
    pub yaw: f32,
}

/// The light an actor is drawn by (D-KVS3DS6QHWFJRKUP): the brightest sky light and the
/// brightest block light over the voxels its body spans, each `0..=15`, the sky's before the sky's
/// own level scales it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkActorLight {
    pub sky: u8,
    pub block: u8,
}

impl MorkActorLight {
    /// What an actor is drawn by until a light slot has found the light its body stands in, and
    /// while it has none: full sky light and no block light, the owner's call (slotless-default,
    /// 2026-12-10), so that it is lit as the open ground around it is, by day and by night.
    /// A function, not a constant, as the header would export a constant without its prefix.
    pub const fn slotless() -> Self {
        Self { sky: MAX_LIGHT, block: 0 }
    }
}

impl From<ActorLight> for MorkActorLight {
    fn from(ActorLight { sky, block }: ActorLight) -> Self {
        Self { sky, block }
    }
}

/// Where the player looks out from in first person: the camera's eye, the heading it faces, in radians about +y
/// from +z toward +x, and the radians above level it looks, at most a quarter turn either way.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkFirstPersonEye {
    pub position: MorkPosition,
    pub yaw: f32,
    pub pitch: f32,
}

impl MorkFirstPersonEye {
    /// Whether every number is one a pose can take.
    pub fn is_valid(&self) -> bool {
        self.position.is_valid() && self.yaw.is_finite() && self.pitch.abs() <= FRAC_PI_2_F32
    }
}

const FRAC_PI_2_F32: f32 = std::f32::consts::FRAC_PI_2;

/// What knows better than an actor's walking does where it stands (`Table::pump_standing`).
pub type Stand<'a> = &'a mut dyn FnMut(MorkActorHandle, &mut MorkPosition);

/// The actor a pump draws as seen from its own eyes, and the eye it is seen from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FirstPerson {
    pub actor: MorkActorHandle,
    pub eye: MorkFirstPersonEye,
}

/// The palette rows of the actors of one kind drawn at one level of its mesh.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkKindRange {
    pub first_row: u32,
    pub rows: u32,
}

/// The pumped frame, borrowed until the next pump. Row `r` is the actor `handles[r]`, placed by
/// `placements[r]`, posed by `palette[r * row_floats ..]`: per bone, in body order, a row-major 3x4 rigid
/// transform from rest to posed in the actor's frame (r0 r1 r2 tx, r3 r4 r5 ty, r6 r7 r8 tz); it wields
/// the item `wielded[r]`, a number among the items content's, 0 for an empty hand, and is drawn by the
/// light `lights[r]`. The rows are ordered by kind, then by the level of the kind's mesh the actor is drawn at, which
/// its distance from the camera picks (`Rigs::level_at`): each (kind, level) pair is one instanced draw. Within a pair
/// they are nearest the camera first, two as near by their slots, so that the depth test spares the GPU the pixels of
/// those that stand behind.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MorkActorsView {
    pub pumps: u64,
    /// The slots the table holds, which the rows never pass: what a renderer sizes its per-actor state by.
    pub capacity: u32,
    pub rows: u32,
    pub row_floats: u32,
    pub palette: *const f32,
    pub placements: *const MorkPlacement,
    pub handles: *const MorkActorHandle,
    pub wielded: *const u8,
    pub lights: *const MorkActorLight,
    pub kind_count: u32,
    /// The meshes each kind is drawn by: its own, then each level derived from it.
    pub level_count: u32,
    /// Indexed by `kind * level_count + level`.
    pub ranges: *const MorkKindRange,
    /// How many of the rows the last pump posed afresh, the rest being far actors drawn as last posed.
    pub posed: u32,
}

/// A loaded kind's static mesh at one level, valid while the content is held.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MorkActorMesh {
    pub vertices: *const MorkActorVertex,
    pub vertex_count: u32,
    pub indices: *const u32,
    pub index_count: u32,
    pub bones: u32,
}

/// A bone's 3x4 transform in the palette.
pub const MORK_FLOATS_PER_BONE: u32 = 12;
const FLOATS_PER_BONE: usize = MORK_FLOATS_PER_BONE as usize;
/// Longest wind-up an attack may be given.
pub const MORK_MAX_WINDUP_SECONDS: f32 = 10.0;

/// Why the table refused a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorError {
    UnknownKind,
    /// A number out of range or not finite.
    BadArgument,
    Full,
    /// The handle's actor is gone, or the handle never named one.
    StaleHandle,
}

#[derive(Clone, Copy)]
struct Attack {
    windup_seconds: f64,
    elapsed: f64,
}

#[derive(Clone, Copy)]
struct Actor {
    kind: usize,
    seed: u32,
    position: MorkPosition,
    /// Rendered vertical offset in metres, applied to non-first-person placements only so the
    /// carried `position` stays untouched.
    render_y_offset: f32,
    motion: Motion,
    idle_time: f64,
    figure: FigureState,
    /// The item it wields, 0 for an empty hand.
    wielded: u8,
    light: MorkActorLight,
    /// The level of its kind's mesh it was drawn at in the last pump, by its distance from the camera.
    level: usize,
    /// The pump of each run of `Rigs::pose_every` it is posed in while far, its schedule's phase, given when it
    /// enters the far population (`Rigs::is_far` in a pump; never the first person's) and kept until it leaves.
    /// `None` while it is not far: it is posed every pump.
    phase: Option<usize>,
    /// Whether the pump in progress found it far: between the pump's two passes over the slots.
    far: bool,
    /// Whether its slot's entry of the table's `poses` holds its last pose: set by a pose it made far, cleared in
    /// every pump it is not far in, and not yet by a spawn.
    held: bool,
    /// The heading (`MorkPlacement::yaw`) the pose held in `poses` was composed for; reused on held frames for
    /// figures with `lower_body` so a facing turn between poses does not swing turned legs in world space.
    held_yaw: f32,
}

/// What an actor's figure keeps between pumps, its kind's figure's: fixed size, so every slot holds either.
#[derive(Clone, Copy)]
enum FigureState {
    Mob(MobState),
    Doll(DollState),
}

#[derive(Clone, Copy, Default)]
struct MobState {
    /// Radians, wrapping at the walk's period (`MobInput::gait_phase`).
    gait_phase: f64,
    /// Where the mob was last drawn, so the next pump drives gait and walk blend from drawn motion.
    last_drawn: MorkPosition,
    /// Exponentially smoothed drawn forward speed (m/s), capped at `2 * idle_blend_speed`, fed to
    /// compose as `CommonInput::speed` once `drawn` is set.
    blend_speed: f64,
    /// Whether a pump with `dt > 0` has seeded `blend_speed` from drawn motion; until then compose
    /// keeps `motion.speed()`.
    drawn: bool,
    /// Exponentially smoothed drawn horizontal velocity (m/s) in world XZ, for lower-body turning.
    smoothed_velocity: [f64; 2],
    /// World-space heading (radians, `[-PI, PI)`) the legs currently point along; `None` until the
    /// first `dt > 0` pump seeds it from the actor's facing so spawn-then-`set_motion` starts aligned.
    leg_heading: Option<f64>,
    /// Radians the lower body is turned from facing toward drawn travel (`[-PI, PI)`; `0.0` when
    /// the figure defines no `lower_body`).
    lower_body_turn: f64,
    stance_weight: f64,
    attack: Option<Attack>,
    flinch_time: Option<f64>,
    head_yaw: f64,
    head_target: f64,
}

/// The default is a doll standing as it spawns.
#[derive(Clone, Copy, Default)]
struct DollState {
    /// Radians, a turn over a gait clip's span (`DollInput::gait_phase`).
    gait_phase: f64,
    support: Support,
    stage_seconds: f64,
    airborne: f64,
    lower_body_turn: f64,
    /// The heading the body is drawn at while it is turned apart from the look, easing to a climber's wall or back
    /// from it; `None` while it faces the look.
    body_heading: Option<f64>,
    /// Whether travel is behind the facing, so the gait plays backwards; it flips only `REVERSE_SLACK` past a
    /// quarter turn either way, so a sideways move does not flicker between the two.
    reversed: bool,
    /// The build it plays until its clip ends.
    action: Option<Action>,
}

/// Radians either side of a quarter turn between travel and facing over which a doll keeps the way it was
/// playing its gait, so that the wire's quantised yaw and velocity cannot flip it back and forth.
const REVERSE_SLACK: f64 = PI / 18.0;

/// Time constant (seconds) of the exponential smoother driving a mob's walk/idle blend from drawn
/// forward speed: crosses a 35 ms late-word stall above full walk (`w = 1`) and settles a pinned
/// stop to rest in ~0.3 s.
const MOB_BLEND_TAU: f64 = 0.08;

/// Floor fraction of `idle_blend_speed` below which a mob's decaying `blend_speed` snaps to `0.0`
/// once drawn forward motion ceases, so a standing mob reaches exact rest instead of an asymptotic
/// tail.
const MOB_BLEND_ZERO_FRACTION: f64 = 1e-4;

/// Time constant (seconds) of the exponential smoother on drawn horizontal velocity (`u`) driving a
/// mob's lower-body turn toward sustained travel while cancelling side-to-side shoves.
const MOB_TURN_VELOCITY_TAU: f64 = 0.10;

/// Smoothed drawn speed range (m/s) over which the turn rate rises continuously from 0 at
/// `MOB_TURN_SPEED_LOW` to the full walking rate at `MOB_TURN_SPEED_HIGH` (and back to the full
/// walking rate toward facing at 0 m/s), so the rate never jumps where the two goals meet.
const MOB_TURN_SPEED_LOW: f64 = 0.60;
const MOB_TURN_SPEED_HIGH: f64 = 1.00;

/// Greatest angular speed (rad/s) at which a walking mob turns its legs (540 deg/s).
const MOB_TURN_WALK_RATE: f64 = 3.0 * PI;

/// Greatest angular speed (rad/s) at which a standing mob (`w < 0.1`, `|u| >= MOB_TURN_SPEED_HIGH`)
/// turns its legs and chest (1440 deg/s, 24 deg/frame at 60 fps): slowest of `{720, 900, 1440}`
/// keeping B2(b) still-leg stretches at or under `0.585 m` without a one-frame jump.
const MOB_TURN_STAND_RATE: f64 = 8.0 * PI;

/// Walk share below which a mob setting off from rest turns at `MOB_TURN_STAND_RATE`.
const MOB_STAND_TURN_WEIGHT: f64 = 0.1;

/// Deadband around facing (0.5 deg): when both the turn goal and the legs lie within it, the legs
/// take the facing exactly so off-axis rounding keeps straight walks on the unturned composer path.
const MOB_TURN_STRAIGHT_SNAP: f64 = 0.5 * PI / 180.0;

#[derive(Clone, Copy)]
struct Slot {
    generation: u32,
    actor: Option<Actor>,
}

/// A live actor's slot, and how far from the camera it stands as of the last pump, in metres squared.
#[derive(Clone, Copy, Debug, Default)]
struct Placed {
    away: f32,
    slot: u32,
}

/// `live` in the order a pump goes over it: nearest the camera first, two as near by their slots. In place, so it
/// allocates nothing.
fn in_draw_order(live: &mut [Placed]) -> &[Placed] {
    live.sort_unstable_by(|a, b| a.away.total_cmp(&b.away).then(a.slot.cmp(&b.slot)));
    live
}

/// `angle` wrapped into [-PI, PI).
fn wrapped(angle: f64) -> f64 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// `angle` wrapped into [0, TAU): `rem_euclid` alone gives TAU itself for a tiny negative angle.
fn turns(angle: f64) -> f64 {
    let turned = angle.rem_euclid(TAU);
    if turned < TAU { turned } else { 0.0 }
}

/// `from` moved toward `to` by at most `step`.
fn toward(from: f64, to: f64, step: f64) -> f64 {
    from + (to - from).clamp(-step, step)
}

/// The heading `from` turned toward `to` the shorter way round by at most `step` radians: `to` itself once within it.
fn turned_toward(from: f64, to: f64, step: f64) -> f64 {
    let off = wrapped(to - from);
    if off.abs() <= step { to } else { from + step.copysign(off) }
}

/// Caps a leg-heading step `delta` (in `[-PI, PI]`) from relative angle `a0 = wrapped(leg - heading)`
/// so the upper-body turn `c(a) = a - lower_body_unwind(a, yaw_limit)` changes by at most `max_chest`
/// radians. Past `PI - yaw_limit`, `c(a)` has slope `2`, so a full stand-rate leg step would turn the
/// chest at `2 * MOB_TURN_STAND_RATE`; capping guarantees `|delta_chest| <= max_chest + |delta_facing|`.
fn cap_lower_body_chest_step(a0: f64, delta: f64, max_chest: f64, yaw_limit: f64) -> f64 {
    if delta == 0.0 || max_chest >= PI {
        return delta;
    }
    let chest = |a: f64| {
        let w = wrapped(a);
        w - lower_body_unwind(w, yaw_limit)
    };
    let c0 = chest(a0);
    let c1 = chest(a0 + delta);
    let mut dc = wrapped(c1 - c0);
    if delta > 0.0 && dc < -1e-12 {
        dc += TAU;
    } else if delta < 0.0 && dc > 1e-12 {
        dc -= TAU;
    }
    if dc.abs() <= max_chest + 1e-12 {
        return delta;
    }
    let c_cap = wrapped(c0 + max_chest.copysign(delta));
    let m = c_cap.abs();
    let a_cap = if m == 0.0 {
        yaw_limit.copysign(delta)
    } else {
        let a_mag = if m <= PI - 2.0 * yaw_limit { m + yaw_limit } else { f64::midpoint(m, PI) };
        a_mag.copysign(c_cap)
    };
    let mut d_cap = wrapped(a_cap - wrapped(a0));
    if delta > 0.0 && d_cap < 0.0 {
        d_cap += TAU;
    } else if delta < 0.0 && d_cap > 0.0 {
        d_cap -= TAU;
    }
    if delta > 0.0 { d_cap.clamp(0.0, delta) } else { d_cap.clamp(delta, 0.0) }
}

impl MobState {
    /// Advances the mob's world-space `leg_heading` toward sustained drawn velocity `u` (when
    /// `|u| > MOB_TURN_SPEED_LOW`) or back toward `heading` (when `|u| <= MOB_TURN_SPEED_LOW`) with
    /// a rate continuous through zero at `MOB_TURN_SPEED_LOW` and bounded so neither legs nor chest
    /// exceed `MOB_TURN_STAND_RATE`.
    fn advance_lower_body_turn(&mut self, dx: f64, dz: f64, heading: f64, blend: f64, yaw_limit: f64, dt: f64) {
        let alpha_u = -(-dt / MOB_TURN_VELOCITY_TAU).exp_m1();
        self.smoothed_velocity[0] += (dx / dt - self.smoothed_velocity[0]) * alpha_u;
        self.smoothed_velocity[1] += (dz / dt - self.smoothed_velocity[1]) * alpha_u;
        let u_len = self.smoothed_velocity[0].hypot(self.smoothed_velocity[1]);
        let heading_w = wrapped(heading);
        let leg = self.leg_heading.unwrap_or(heading_w);
        let walk_share = if self.drawn { (self.blend_speed / blend).clamp(0.0, 1.0) } else { 0.0 };
        let (goal, rate) = if u_len >= MOB_TURN_SPEED_HIGH {
            let r = if walk_share < MOB_STAND_TURN_WEIGHT { MOB_TURN_STAND_RATE } else { MOB_TURN_WALK_RATE };
            (self.smoothed_velocity[0].atan2(self.smoothed_velocity[1]), r)
        } else if u_len > MOB_TURN_SPEED_LOW {
            let frac = (u_len - MOB_TURN_SPEED_LOW) / (MOB_TURN_SPEED_HIGH - MOB_TURN_SPEED_LOW);
            (self.smoothed_velocity[0].atan2(self.smoothed_velocity[1]), MOB_TURN_WALK_RATE * frac)
        } else {
            let frac = (MOB_TURN_SPEED_LOW - u_len) / MOB_TURN_SPEED_LOW;
            (heading_w, MOB_TURN_WALK_RATE * frac)
        };
        let next_leg = if wrapped(goal - heading_w).abs() <= MOB_TURN_STRAIGHT_SNAP
            && wrapped(leg - heading_w).abs() <= MOB_TURN_STRAIGHT_SNAP
        {
            heading_w
        } else {
            let diff = wrapped(goal - leg);
            let max_step = rate * dt;
            let raw_delta = if diff.abs() <= max_step { diff } else { max_step.copysign(diff) };
            let delta =
                cap_lower_body_chest_step(wrapped(leg - heading_w), raw_delta, MOB_TURN_STAND_RATE * dt, yaw_limit);
            if (delta - diff).abs() < 1e-15 { wrapped(goal) } else { wrapped(leg + delta) }
        };
        self.leg_heading = Some(next_leg);
        self.lower_body_turn =
            if next_leg.to_bits() == heading_w.to_bits() { 0.0 } else { wrapped(next_leg - heading_w) };
    }
}

impl FigureState {
    fn of(figure: &Figure<'_>, position: MorkPosition) -> Self {
        match figure {
            Figure::Mob { .. } => Self::Mob(MobState { last_drawn: position, ..MobState::default() }),
            Figure::Doll(_) => Self::Doll(DollState::default()),
        }
    }
}

impl Actor {
    /// The heading its body is drawn at (`MorkPlacement::yaw`): a doll's own, which a climber turns to its wall; a
    /// mob's look, as no mob climbs.
    #[allow(clippy::cast_possible_truncation)] // a heading within a turn or so of 0
    fn body_heading(&self) -> f32 {
        match &self.figure {
            FigureState::Doll(doll) => doll.body_heading(self.motion) as f32,
            FigureState::Mob(_) => self.motion.heading,
        }
    }

    fn input(&self, kind: &Kind<'_>) -> ActorInput {
        let figure = match (&kind.figure, &self.figure) {
            (Figure::Mob { humanoid, .. }, FigureState::Mob(mob)) => {
                FigureInput::Mob(mob.input(humanoid, self.motion.chasing))
            }
            (Figure::Doll(_), FigureState::Doll(doll)) => FigureInput::Doll(doll.input(self.motion)),
            _ => unreachable!("an actor's figure state is its kind's figure's, from its spawn"),
        };
        let speed = match &self.figure {
            FigureState::Mob(mob) if mob.drawn => mob.blend_speed,
            _ => self.motion.speed(),
        };
        let common =
            CommonInput { id: Some(self.seed), seed: f64::from(self.seed), speed, idle_time: Some(self.idle_time) };
        ActorInput { common, figure }
    }

    /// Advances the position by the velocity unless it is `placed` each pump by the one who knows
    /// better, as the first person's own row is.
    #[allow(clippy::cast_possible_truncation)] // a step of one frame, in metres
    fn step_position(&mut self, dt: f64, placed: bool) {
        let step = self.motion.velocity.map(|speed| (f64::from(speed) * dt) as f32);
        // A step the position cannot take, past the world's edge or longer than one move may be,
        // leaves the actor where it stands.
        if let Some(moved) = self.position.moved(step).filter(|_| !placed) {
            self.position = moved;
        }
    }

    /// Advances the clocks and figure state by `dt` seconds once the pump's drawn `position` (after
    /// any `stand` callback) is final. When the figure defines `lower_body`, the legs keep a world
    /// heading turning toward smoothed drawn velocity (rate continuous through 0 at
    /// `MOB_TURN_SPEED_LOW`, up to `MOB_TURN_STAND_RATE` from standing and `MOB_TURN_WALK_RATE` while
    /// walking), and gait and walk blend follow `max(0, drawn_way · leg_heading)`. Without
    /// `lower_body`, `lower_body_turn` stays 0 and gait and walk blend follow the horizontal length
    /// of the drawn way (`dx.hypot(dz)`) so figures that cannot turn their legs still walk when
    /// pushed sideways at a door.
    fn advance_figure(&mut self, kind: &Kind<'_>, dt: f64) {
        self.idle_time += dt;
        match (&kind.figure, &mut self.figure) {
            (Figure::Mob { humanoid, stride_metres, clip_distance, gait_period }, FigureState::Mob(mob)) => {
                let [dx, _, dz] = mob.last_drawn.to(&self.position).map(f64::from);
                mob.last_drawn = self.position;
                let blend = humanoid.walk.idle_blend_speed.expect("validated at kind load");
                let step = if let Some(lower) = humanoid.lower_body {
                    let heading = f64::from(self.motion.heading);
                    if dt > 0.0 {
                        mob.advance_lower_body_turn(dx, dz, heading, blend, lower.yaw_limit, dt);
                    }
                    let leg_heading = if mob.lower_body_turn == 0.0 { heading } else { heading + mob.lower_body_turn };
                    let (sin, cos) = leg_heading.sin_cos();
                    (dx * sin + dz * cos).max(0.0)
                } else {
                    dx.hypot(dz)
                };
                if step > 0.0 {
                    let delta = (step % clip_distance) / stride_metres * TAU;
                    let next = (mob.gait_phase + delta).rem_euclid(*gait_period);
                    mob.gait_phase = if next < *gait_period { next } else { 0.0 };
                }
                if dt > 0.0 {
                    let sample = (step / dt).min(2.0 * blend);
                    if mob.drawn {
                        let alpha = -(-dt / MOB_BLEND_TAU).exp_m1();
                        mob.blend_speed += (sample - mob.blend_speed) * alpha;
                    } else {
                        mob.blend_speed = sample;
                        mob.drawn = true;
                    }
                    if sample <= 0.0 && mob.blend_speed < MOB_BLEND_ZERO_FRACTION * blend {
                        mob.blend_speed = 0.0;
                    }
                }
                mob.advance(humanoid, self.motion.chasing, dt);
            }
            (Figure::Doll(doll), FigureState::Doll(state)) => {
                let travelled = self.motion.speed() * dt;
                state.advance(doll, self.motion, travelled, dt);
            }
            _ => unreachable!("an actor's figure state is its kind's figure's, from its spawn"),
        }
    }
}

impl MobState {
    fn input(&self, humanoid: &Humanoid<'_>, chasing: bool) -> MobInput {
        let mut input = MobInput {
            gait_phase: self.gait_phase,
            chasing,
            stance_weight: Some(self.stance_weight),
            hit_flinch_time: self.flinch_time,
            head_yaw: self.head_yaw,
            lower_body_turn: self.lower_body_turn,
            ..MobInput::default()
        };
        if let Some(attack) = &self.attack {
            input.attack_windup = 0f64.max(attack.windup_seconds - attack.elapsed);
            input.attack_windup_seconds = attack.windup_seconds;
            // The cooldown fields carry the attack past its wind-up, as a persisted cooldown does in skelly.
            // A wind-up longer than the clip's `hit_at` waits on the first pose until `windup - hit_at` has passed,
            // so the clip reaches `hit_at` when the wind-up ends while `attack_windup` keeps the stance aggravated.
            let hit_at = humanoid.attack.hit_at.expect("an attack clip states when it hits");
            let wait = 0f64.max(attack.windup_seconds - hit_at);
            let clip_elapsed = 0f64.max(attack.elapsed - wait);
            let cooldown = attack.windup_seconds + humanoid.attack.duration;
            input.attack_cooldown = Some(cooldown);
            input.attack_wait = Some(cooldown - clip_elapsed);
        }
        input
    }

    fn advance(&mut self, humanoid: &Humanoid<'_>, chasing: bool, dt: f64) {
        if let Some(attack) = &mut self.attack {
            attack.elapsed += dt;
        }
        if self.attack.is_some() && attack_clip_time(&self.input(humanoid, chasing), &humanoid.attack).is_none() {
            self.attack = None;
        }
        self.flinch_time = self.flinch_time.map(|t| t + dt).filter(|&t| t <= humanoid.flinch.duration);
        let look = humanoid.body.look;
        let target = wrapped(self.head_target).clamp(-look.yaw_limit, look.yaw_limit);
        self.head_yaw = toward(self.head_yaw, target, look.turn_rate * dt);
        let stance_target = target_stance_weight(&self.input(humanoid, chasing), &humanoid.attack);
        self.stance_weight = advance_stance_weight(self.stance_weight, stance_target, dt);
    }
}

impl DollState {
    /// The doll's input, looking where `motion` says the player looks: the pitch is the server's, held as heard.
    fn input(&self, motion: Motion) -> DollInput {
        DollInput {
            gait_phase: self.gait_phase,
            support: self.support,
            stage_seconds: self.stage_seconds,
            airborne: self.airborne,
            lower_body_turn: self.lower_body_turn,
            head_yaw: wrapped(f64::from(motion.heading) - self.body_heading(motion)),
            pitch: f64::from(motion.pitch),
            action: self.action,
        }
    }

    /// The heading the body is drawn at: the look's, unless it is turned apart from it.
    fn body_heading(&self, motion: Motion) -> f64 {
        self.body_heading.unwrap_or_else(|| f64::from(motion.heading))
    }

    /// Fades toward the airborne pose off the ground and back on it, turns the body toward the heading `motion` has
    /// it at and the lower body toward travel, and moves the gait phase by `travelled` metres over the blended
    /// stride, backwards when travel is behind the facing; in the air the phase holds. A doll that stops plays its
    /// next move forward until travel says not. A build plays on until its clip ends. A climber's body eases to its
    /// wall and back at the lower body's rate, so that taking hold of a ladder or letting go turns it rather than
    /// snapping it round, and its legs keep straight under it: a climber's travel is up and down its wall.
    fn advance(&mut self, doll: &Doll<'_>, motion: Motion, travelled: f64, dt: f64) {
        self.action = self
            .action
            .map(|action| Action { seconds: action.seconds + dt, ..action })
            .filter(|action| action.seconds < doll.action.end(*action, doll.clips.action(action.kind).span));
        let support = motion.support();
        if support == self.support {
            self.stage_seconds += dt;
        } else {
            self.support = support;
            self.stage_seconds = 0.0;
        }
        let airborne = if motion.grounded { 0.0 } else { 1.0 };
        self.airborne = toward(self.airborne, airborne, dt / doll.airborne_fade.seconds);
        let step = doll.lower_body.turn_rate * dt;
        let look = f64::from(motion.heading);
        let body = self.body_heading(motion);
        self.body_heading = match motion.body_heading {
            Some(wall) => Some(turned_toward(body, f64::from(wall), step)),
            None => (wrapped(look - body).abs() > step).then(|| turned_toward(body, look, step)),
        };
        let body = self.body_heading(motion);
        let speed = motion.speed();
        let mut turn = 0.0;
        if motion.climbing {
            self.reversed = false;
        } else if speed > 0.0 {
            let [x, _, z] = motion.velocity.map(f64::from);
            let off = wrapped(x.atan2(z) - body);
            if off.abs() > FRAC_PI_2 + REVERSE_SLACK {
                self.reversed = true;
            } else if off.abs() < FRAC_PI_2 - REVERSE_SLACK {
                self.reversed = false;
            }
            let legs = if self.reversed { wrapped(off + PI) } else { off };
            turn = legs.clamp(-doll.lower_body.yaw_limit, doll.lower_body.yaw_limit);
        } else {
            self.reversed = false;
        }
        self.lower_body_turn = toward(self.lower_body_turn, turn, step);
        if motion.grounded {
            let stride = doll.clips.gait_blend(speed).stride_metres();
            // Reduce distance first: a positive subnormal authored stride must not overflow phase.
            let step = (travelled % stride) / stride * TAU;
            self.gait_phase = turns(self.gait_phase + if self.reversed { -step } else { step });
        }
    }
}

/// The actor table, for the rigs it was placed for: every call that names a kind must be given
/// those same rigs.
pub struct Table<'a> {
    slots: &'a mut [Slot],
    /// Free slots, popped from `free_count - 1` down: the lowest goes first from a new table, and
    /// the last freed after.
    free: &'a mut [u32],
    free_count: usize,
    pumps: u64,
    /// The phase the next pump poses the far actors of: the pumps made modulo `Rigs::pose_every`, kept apart from
    /// the pump count so that a count that wraps cannot break the cadence.
    schedule: usize,
    /// How many far actors hold each phase.
    phase_counts: [u32; MAX_ACTOR_POSE_EVERY as usize],
    /// The live actors in the order a pump goes over them to write its rows (`in_draw_order`).
    order: &'a mut [Placed],
    rows: usize,
    row_floats: usize,
    palette: &'a mut [f32],
    /// The last pose of each far actor, a palette row a slot: what it is drawn as in the pumps that do not pose it.
    poses: &'a mut [f32],
    /// The rows the last pump composed afresh, the rest being far actors' held poses.
    posed: usize,
    placements: &'a mut [MorkPlacement],
    handles: &'a mut [MorkActorHandle],
    wielded: &'a mut [u8],
    lights: &'a mut [MorkActorLight],
    /// The levels of each kind's mesh, as the rigs hold them.
    levels: usize,
    /// A range for each (kind, level), kind by kind.
    ranges: &'a mut [MorkKindRange],
    scratch: Scratch<'a>,
    xforms: &'a mut [BoneXform],
}

/// Writes one composed actor's bone transforms into its f32 GPU palette row.
#[allow(clippy::cast_possible_truncation)] // GPU palette rows are f32
fn write_palette_row(palette: &mut [f32], xforms: &[BoneXform]) {
    for (out, BoneXform { r, t }) in palette.as_chunks_mut::<FLOATS_PER_BONE>().0.iter_mut().zip(xforms.iter()) {
        for axis in 0..3 {
            for column in 0..3 {
                out[axis * 4 + column] = r[axis * 3 + column] as f32;
            }
            out[axis * 4 + 3] = t[axis] as f32;
        }
    }
}

impl Table<'_> {
    /// The bytes `new` places for `capacity` slots and `rigs`.
    pub fn footprint(capacity: u32, rigs: &Rigs<'_>) -> Result<usize, Full> {
        Arena::measure(|arena| Table::new(arena, capacity, rigs, 1).map(drop))
    }

    /// The generation the next table starts its slots at, past every one this table handed out,
    /// so that a handle kept from this table names nothing in the next. Read once, at its end.
    pub fn next_generation(&self) -> u32 {
        let last = self.slots.iter().map(|slot| slot.generation).max().unwrap_or(0);
        next_generation(last)
    }
}

/// The generation after `generation`; past the last it starts over at 1, as 0 names no actor.
fn next_generation(generation: u32) -> u32 {
    generation.checked_add(1).unwrap_or(1)
}

impl<'a> Table<'a> {
    /// A table of `capacity` slots for `rigs`, placed in `arena`, its slots starting at
    /// `first_generation`: the last table's `next_generation`, or 1 for the first.
    pub fn new(arena: &Arena<'a>, capacity: u32, rigs: &Rigs<'_>, first_generation: u32) -> Result<Self, Full> {
        let first_generation = first_generation.max(1);
        let rows = capacity as usize;
        let row_floats = rigs.max_bones * FLOATS_PER_BONE;
        let free = arena.slice(rows, 0u32)?;
        for (n, slot) in free.iter_mut().rev().enumerate() {
            *slot = u32::try_from(n).expect("a slot count fits u32");
        }
        Ok(Self {
            slots: arena.slice(rows, Slot { generation: first_generation, actor: None })?,
            free,
            free_count: rows,
            pumps: 0,
            schedule: 0,
            phase_counts: [0; MAX_ACTOR_POSE_EVERY as usize],
            order: arena.slice(rows, Placed::default())?,
            rows: 0,
            row_floats,
            palette: arena.slice(rows * row_floats, 0.0)?,
            poses: arena.slice(rows * row_floats, 0.0)?,
            posed: 0,
            placements: arena.slice(rows, MorkPlacement::default())?,
            handles: arena.slice(rows, MorkActorHandle::default())?,
            wielded: arena.slice(rows, 0u8)?,
            lights: arena.slice(rows, MorkActorLight::slotless())?,
            levels: rigs.levels(),
            ranges: arena.slice(rigs.kinds.len() * rigs.levels(), MorkKindRange::default())?,
            scratch: Scratch::new(arena, rigs.max_bones, rigs.max_extents)?,
            xforms: arena.slice(rigs.max_bones, BoneXform::IDENTITY)?,
        })
    }

    pub fn spawn(
        &mut self,
        rigs: &Rigs<'_>,
        kind: u32,
        seed: u32,
        position: MorkPosition,
        heading: f32,
    ) -> Result<MorkActorHandle, ActorError> {
        let kind = kind as usize;
        if kind >= rigs.kinds.len() {
            return Err(ActorError::UnknownKind);
        }
        if !position.is_valid() || !heading.is_finite() {
            return Err(ActorError::BadArgument);
        }
        if self.free_count == 0 {
            return Err(ActorError::Full);
        }
        self.free_count -= 1;
        let slot = self.free[self.free_count];
        let entry = &mut self.slots[slot as usize];
        entry.actor = Some(Actor {
            kind,
            seed,
            position,
            render_y_offset: 0.0,
            motion: Motion::walking(0.0, heading, false).expect("the heading was checked"),
            idle_time: 0.0,
            figure: FigureState::of(&rigs.kinds[kind].figure, position),
            wielded: 0,
            light: MorkActorLight::slotless(),
            level: 0,
            phase: None,
            far: false,
            held: false,
            held_yaw: heading,
        });
        Ok(MorkActorHandle { slot, generation: entry.generation })
    }

    fn actor_mut(&mut self, handle: MorkActorHandle) -> Result<&mut Actor, ActorError> {
        match self.slots.get_mut(handle.slot as usize) {
            Some(Slot { generation, actor: Some(actor) }) if *generation == handle.generation => Ok(actor),
            _ => Err(ActorError::StaleHandle),
        }
    }

    fn actor(&self, handle: MorkActorHandle) -> Result<&Actor, ActorError> {
        match self.slots.get(handle.slot as usize) {
            Some(Slot { generation, actor: Some(actor) }) if *generation == handle.generation => Ok(actor),
            _ => Err(ActorError::StaleHandle),
        }
    }

    pub fn despawn(&mut self, handle: MorkActorHandle) -> Result<(), ActorError> {
        if let Some(phase) = self.actor_mut(handle)?.phase {
            self.phase_counts[phase] -= 1;
        }
        let slot = &mut self.slots[handle.slot as usize];
        slot.actor = None;
        slot.generation = next_generation(slot.generation);
        self.free[self.free_count] = handle.slot;
        self.free_count += 1;
        Ok(())
    }

    pub fn set_motion(&mut self, handle: MorkActorHandle, motion: Motion) -> Result<(), ActorError> {
        if !motion.is_valid() {
            return Err(ActorError::BadArgument);
        }
        self.actor_mut(handle)?.motion = motion;
        Ok(())
    }

    /// Turns the actor's body to the heading its motion has it at, at once rather than eased: the wall of the ladder it
    /// climbs, or its look. One put somewhere new is not seen turning from where it was.
    pub fn face_at_once(&mut self, handle: MorkActorHandle) -> Result<(), ActorError> {
        let actor = self.actor_mut(handle)?;
        match &mut actor.figure {
            FigureState::Doll(doll) => doll.body_heading = actor.motion.body_heading.map(f64::from),
            FigureState::Mob(mob) => {
                mob.leg_heading = None;
                mob.lower_body_turn = 0.0;
            }
        }
        Ok(())
    }

    /// The build the actor plays, `seconds` into it, from here on advanced by each pump; `None` stops any. A mob
    /// ignores it: it plays the crowd's attacks.
    pub fn set_action(&mut self, handle: MorkActorHandle, action: Option<Action>) -> Result<(), ActorError> {
        let time = |seconds: f64| seconds.is_finite() && seconds >= 0.0;
        if action.is_some_and(|action| !(time(action.seconds) && action.cut.is_none_or(time))) {
            return Err(ActorError::BadArgument);
        }
        if let FigureState::Doll(doll) = &mut self.actor_mut(handle)?.figure {
            doll.action = action;
        }
        Ok(())
    }

    /// Cuts the build the actor plays short where it is: it fades out from here over the layer's fade, and ends. One
    /// already cut fades on from its cut; a mob, or a doll that plays none, has nothing to cut.
    pub fn cut_action(&mut self, handle: MorkActorHandle) -> Result<(), ActorError> {
        if let FigureState::Doll(DollState { action: Some(action), .. }) = &mut self.actor_mut(handle)?.figure {
            action.cut = action.cut.or(Some(action.seconds));
        }
        Ok(())
    }

    /// The item the actor wields from here on, a number among the items content's, 0 for an empty hand.
    pub fn set_wielded(&mut self, handle: MorkActorHandle, item: u8) -> Result<(), ActorError> {
        self.actor_mut(handle)?.wielded = item;
        Ok(())
    }

    /// The light the actor is drawn by from here on.
    pub fn set_light(&mut self, handle: MorkActorHandle, light: MorkActorLight) -> Result<(), ActorError> {
        if light.sky > MAX_LIGHT || light.block > MAX_LIGHT {
            return Err(ActorError::BadArgument);
        }
        self.actor_mut(handle)?.light = light;
        Ok(())
    }

    /// Where the actor stands.
    pub fn position_of(&self, handle: MorkActorHandle) -> Result<MorkPosition, ActorError> {
        Ok(self.actor(handle)?.position)
    }

    /// Puts the actor at `position`, as a system that knows better than its walking does.
    pub fn place(&mut self, handle: MorkActorHandle, position: MorkPosition) -> Result<(), ActorError> {
        if !position.is_valid() {
            return Err(ActorError::BadArgument);
        }
        self.actor_mut(handle)?.position = position;
        Ok(())
    }

    /// Shifts where the actor is drawn vertically by `metres` without changing its carried
    /// `position`: applied only to non-first-person rows so the own camera and view-model stay
    /// untouched.
    pub fn set_render_y_offset(&mut self, handle: MorkActorHandle, metres: f32) -> Result<(), ActorError> {
        if !metres.is_finite() {
            return Err(ActorError::BadArgument);
        }
        self.actor_mut(handle)?.render_y_offset = metres;
        Ok(())
    }

    /// Moves the actor directly to `position` as a teleport or snap rather than walked motion:
    /// for a mob, re-anchors `last_drawn` so the jump does not advance its gait or walk blend and
    /// clears any far-held pose so the next pump poses it afresh; dolls stay as `place` leaves them.
    pub fn place_at_once(&mut self, handle: MorkActorHandle, position: MorkPosition) -> Result<(), ActorError> {
        if !position.is_valid() {
            return Err(ActorError::BadArgument);
        }
        let actor = self.actor_mut(handle)?;
        actor.position = position;
        if let FigureState::Mob(mob) = &mut actor.figure {
            mob.last_drawn = position;
            mob.smoothed_velocity = [0.0; 2];
            actor.held = false;
        }
        Ok(())
    }

    /// Starts an attack whose clip hits after `windup_seconds`, for any wind-up (a wind-up longer than the clip's
    /// `hit_at` waits on its first pose until `windup_seconds - hit_at` has passed); one already under way starts
    /// over.
    /// A doll ignores it: its action and its pitch come from the server's state, never from this call.
    pub fn start_attack(&mut self, handle: MorkActorHandle, windup_seconds: f32) -> Result<(), ActorError> {
        self.play_attack(handle, windup_seconds, 0.0)
    }

    /// As `start_attack`, for an attack that began `elapsed_seconds` ago: one past its clip's end plays nothing.
    pub fn play_attack(
        &mut self,
        handle: MorkActorHandle,
        windup_seconds: f32,
        elapsed_seconds: f64,
    ) -> Result<(), ActorError> {
        let windup_is_one = (0.0..=MORK_MAX_WINDUP_SECONDS).contains(&windup_seconds);
        if !(windup_is_one && elapsed_seconds.is_finite() && elapsed_seconds >= 0.0) {
            return Err(ActorError::BadArgument);
        }
        if let FigureState::Mob(mob) = &mut self.actor_mut(handle)?.figure {
            mob.attack = Some(Attack { windup_seconds: f64::from(windup_seconds), elapsed: elapsed_seconds });
        }
        Ok(())
    }

    /// Starts a flinch.
    /// A doll ignores it: its action and its pitch come from the server's state, never from this call.
    pub fn start_flinch(&mut self, handle: MorkActorHandle) -> Result<(), ActorError> {
        if let FigureState::Mob(mob) = &mut self.actor_mut(handle)?.figure {
            mob.flinch_time = Some(0.0);
        }
        Ok(())
    }

    /// Where the head should turn, in radians from the heading; it turns there at the body's rate, as far as
    /// the body allows.
    /// A doll ignores it: its action and its pitch come from the server's state, never from this call.
    pub fn set_head_yaw(&mut self, handle: MorkActorHandle, radians: f32) -> Result<(), ActorError> {
        if !radians.is_finite() {
            return Err(ActorError::BadArgument);
        }
        if let FigureState::Mob(mob) = &mut self.actor_mut(handle)?.figure {
            mob.head_target = f64::from(radians);
        }
        Ok(())
    }

    /// What compose is given for the actor in the next pump with no time passing.
    pub fn input_of(&self, rigs: &Rigs<'_>, handle: MorkActorHandle) -> Result<ActorInput, ActorError> {
        let actor = self.actor(handle)?;
        Ok(actor.input(&rigs.kinds[actor.kind]))
    }

    /// Advances every actor by `dt` seconds, composes it, and writes the view relative to `camera`. The actor of
    /// `first_person` looks along the eye's yaw and pitch and stands where it was last placed, as the eye does over
    /// it; its body faces the yaw unless it climbs. If it is a doll, it is drawn as seen from its eye: its row, turned
    /// by its body's heading, shifted level so that its posed eye lies straight below or above the eye, and the bones
    /// its first person hides collapsed. A kind whose content names nothing to hide from its eyes, a mob's, has no
    /// row: the eye is somewhere inside its body, which drawn whole would block the view. Any other actor, and that one
    /// without an eye, is drawn whole where it walks. A `first_person` whose actor is gone is a `StaleHandle`, and
    /// nothing moves.
    ///
    /// An actor far from the camera (`Rigs::is_far`) is posed in one pump of `Rigs::pose_every` and drawn as last
    /// posed in the others, its position and clocks following every pump (figures with `lower_body` also keep the
    /// held pose's yaw until posed anew so turned legs do not swing in world space). Each takes its pump, a phase, on
    /// entering the far actors: the least held by them, the lowest of those, so that while the phases stay balanced the
    /// share a pump poses is even whichever slots they stand in (departures can empty a phase, so it is no bound on
    /// every pump). One with no held pose, a new actor or one that was near in the last pump, is posed at once,
    /// off its phase, as is everybody in the first pump.
    pub fn pump(
        &mut self,
        rigs: &Rigs<'_>,
        dt: f32,
        camera: MorkPosition,
        first_person: Option<FirstPerson>,
    ) -> Result<(), ActorError> {
        self.pump_standing(rigs, dt, camera, first_person, None)
    }

    /// `pump`, with `stand` called for every actor once it has moved and before it is drawn, so that the view never
    /// holds it anywhere `stand` would not put it.
    #[allow(clippy::cast_possible_truncation)] // rows and slots are below the capacity, a u32
    pub fn pump_standing(
        &mut self,
        rigs: &Rigs<'_>,
        dt: f32,
        camera: MorkPosition,
        first_person: Option<FirstPerson>,
        mut stand: Option<Stand<'_>>,
    ) -> Result<(), ActorError> {
        if !pump_arguments_valid(dt, camera, first_person.map(|it| it.eye)) {
            return Err(ActorError::BadArgument);
        }
        let dt = f64::from(dt);
        // The slot of the actor seen from its eye, and the eye.
        let seen_from = first_person
            .map(|FirstPerson { actor, eye }| self.actor(actor).map(|_| (actor.slot as usize, eye)))
            .transpose()?;
        let mut live = 0;
        for (slot, entry) in self.slots.iter_mut().enumerate() {
            let Some(actor) = entry.actor.as_mut() else { continue };
            let eye = seen_from.filter(|(at, _)| *at == slot).map(|(_, eye)| eye);
            if let Some(eye) = eye {
                (actor.motion.heading, actor.motion.pitch) = (eye.yaw, eye.pitch);
            }
            actor.step_position(dt, eye.is_some());
            if let Some(stand) = stand.as_mut() {
                stand(MorkActorHandle { slot: slot as u32, generation: entry.generation }, &mut actor.position);
            }
            actor.advance_figure(&rigs.kinds[actor.kind], dt);
            let offset = camera.to(&actor.position);
            actor.level = rigs.level_at(actor.kind, offset);
            actor.far = eye.is_none() && rigs.is_far(offset);
            if let (false, Some(phase)) = (actor.far, actor.phase) {
                self.phase_counts[phase] -= 1;
                actor.phase = None;
            }
            // Whatever it was last drawn as is its own to pose again once it is far: not a held pose from before a
            // pump it was near or seen from its own eyes in.
            actor.held &= actor.far;
            self.order[live] = Placed { away: offset.iter().map(|metres| metres * metres).sum(), slot: slot as u32 };
            live += 1;
        }
        let order = in_draw_order(&mut self.order[..live]);
        // The phases of those that left are free before any is given, whichever slots leave and arrive together.
        for actor in self.slots.iter_mut().filter_map(|entry| entry.actor.as_mut()) {
            if actor.far && actor.phase.is_none() {
                let counts = &mut self.phase_counts[..rigs.pose_every() as usize];
                // The first of the least-held phases, so that the phases stay balanced as actors arrive,
                // whichever slots they stand in, and the same on every run.
                let phase = (0..counts.len()).min_by_key(|&phase| counts[phase]).unwrap_or(0);
                counts[phase] += 1;
                actor.phase = Some(phase);
            }
        }
        let (mut row, mut posed) = (0, 0);
        for (at, range) in self.ranges.iter_mut().enumerate() {
            let (index, level) = (at / self.levels, at % self.levels);
            let (kind, first_row) = (&rigs.kinds[index], row);
            let xforms = &mut self.xforms[..kind.figure.body().bones.len()];
            let floats = xforms.len() * FLOATS_PER_BONE;
            for slot in order.iter().map(|placed| placed.slot as usize) {
                let entry = &mut self.slots[slot];
                let Some(actor) = entry.actor.as_mut().filter(|actor| (actor.kind, actor.level) == (index, level))
                else {
                    continue;
                };
                let seen = seen_from.filter(|(at, _)| *at == slot).map(|(_, eye)| eye);
                if seen.is_some() && matches!(kind.figure, Figure::Mob { .. }) {
                    continue;
                }
                let mut offset = camera.to(&actor.position);
                let (palette, unused) = self.palette[row * self.row_floats..][..self.row_floats].split_at_mut(floats);
                // Past its kind's bones a row holds no other actor's, so that a row is a function of its actor.
                unused.fill(0.0);
                let pose = &mut self.poses[slot * self.row_floats..][..floats];
                let mut yaw = actor.body_heading();
                if actor.held && actor.phase != Some(self.schedule) {
                    palette.copy_from_slice(pose);
                    if matches!(&kind.figure, Figure::Mob { humanoid, .. } if humanoid.lower_body.is_some()) {
                        yaw = actor.held_yaw;
                    }
                } else {
                    kind.figure.compose(&actor.input(kind), &mut self.scratch, xforms);
                    if let (Some(eye), Figure::Doll(doll)) = (seen, &kind.figure) {
                        let [x, _, z] = doll.posed_eye(xforms);
                        doll.hide_for_first_person(xforms);
                        let (sin, cos) = f64::from(yaw).sin_cos();
                        // The posed eye turned into the world as the renderer turns the row (`MorkPlacement::yaw`).
                        let (eye_x, eye_z) = (cos * x + sin * z, cos * z - sin * x);
                        let [to_x, _, to_z] = camera.to(&eye.position);
                        offset[0] = to_x - eye_x as f32;
                        offset[2] = to_z - eye_z as f32;
                    }
                    write_palette_row(palette, xforms);
                    actor.held = actor.phase.is_some();
                    if actor.held {
                        pose.copy_from_slice(palette);
                        actor.held_yaw = yaw;
                    }
                    posed += 1;
                }
                if seen.is_none() {
                    offset[1] += actor.render_y_offset;
                }
                self.placements[row] = MorkPlacement { offset, yaw };
                self.handles[row] = MorkActorHandle { slot: slot as u32, generation: entry.generation };
                self.wielded[row] = actor.wielded;
                self.lights[row] = actor.light;
                row += 1;
            }
            *range = MorkKindRange { first_row: first_row as u32, rows: (row - first_row) as u32 };
        }
        self.rows = row;
        self.posed = posed;
        self.pumps = self.pumps.wrapping_add(1);
        self.schedule = (self.schedule + 1) % rigs.pose_every() as usize;
        Ok(())
    }

    #[allow(clippy::cast_possible_truncation)] // below the capacity, a u32
    pub fn view(&self) -> MorkActorsView {
        MorkActorsView {
            pumps: self.pumps,
            capacity: self.slots.len() as u32,
            rows: self.rows as u32,
            row_floats: self.row_floats as u32,
            palette: self.palette.as_ptr(),
            placements: self.placements.as_ptr(),
            handles: self.handles.as_ptr(),
            wielded: self.wielded.as_ptr(),
            lights: self.lights.as_ptr(),
            kind_count: (self.ranges.len() / self.levels) as u32,
            level_count: self.levels as u32,
            ranges: self.ranges.as_ptr(),
            posed: self.posed as u32,
        }
    }

    /// Row `row` of the pumped palette.
    pub fn palette_row(&self, row: usize) -> &[f32] {
        &self.palette[row * self.row_floats..(row + 1) * self.row_floats]
    }

    pub fn placements(&self) -> &[MorkPlacement] {
        &self.placements[..self.rows]
    }

    pub fn row_handles(&self) -> &[MorkActorHandle] {
        &self.handles[..self.rows]
    }

    /// The item each row's actor wields.
    pub fn row_wielded(&self) -> &[u8] {
        &self.wielded[..self.rows]
    }

    /// The light each row's actor is drawn by.
    pub fn row_lights(&self) -> &[MorkActorLight] {
        &self.lights[..self.rows]
    }

    /// The rows of each (kind, level), indexed as the view's are.
    pub fn ranges(&self) -> &[MorkKindRange] {
        self.ranges
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn pumps(&self) -> u64 {
        self.pumps
    }

    /// Writes every drawn row's handle, bounding box (`low[1]` is its feet) and posed bone middles
    /// (in metres from the last pump's camera) into `out_actors` and `out_middles` (strided by
    /// `rigs.max_bones`), using the actual drawn placements and palettes (including first-person
    /// doll shifts and collapsed bones, and omitting a first-person mob). Returns the row count.
    #[allow(clippy::cast_possible_truncation)] // a rig's bone count fits u32
    pub fn write_shade_poses(
        &self,
        rigs: &Rigs<'_>,
        out_actors: &mut [ShadeActorPose],
        out_middles: &mut [[f32; 3]],
    ) -> usize {
        let max_bones = rigs.max_bones;
        for (at, range) in self.ranges.iter().enumerate() {
            let spheres = rigs.kinds[at / self.levels].bone_spheres;
            let bones = spheres.len();
            let first = range.first_row as usize;
            for row in first..first + range.rows as usize {
                let row_middles = &mut out_middles[row * max_bones..row * max_bones + bones];
                let bounds = pose_actor_with(spheres, self.palette_row(row), &self.placements[row], |bone, middle| {
                    row_middles[bone] = middle;
                });
                out_actors[row] = ShadeActorPose { handle: self.handles[row], bones: bones as u32, bounds };
            }
        }
        self.rows
    }

    /// Whether the last pump's drawn poses match `(actors, middles)` with no threshold (vertexless
    /// NaN bones comparing unchanged), without writing to any snapshot.
    pub fn shade_poses_match(&self, rigs: &Rigs<'_>, actors: &[ShadeActorPose], middles: &[[f32; 3]]) -> bool {
        if actors.len() != self.rows {
            return false;
        }
        let max_bones = rigs.max_bones;
        for (at, range) in self.ranges.iter().enumerate() {
            let spheres = rigs.kinds[at / self.levels].bone_spheres;
            let bones = spheres.len();
            let first = range.first_row as usize;
            for row in first..first + range.rows as usize {
                let existing = &actors[row];
                if existing.handle != self.handles[row] || existing.bones as usize != bones {
                    return false;
                }
                let existing_middles = &middles[row * max_bones..row * max_bones + bones];
                let mut same = true;
                let bounds = pose_actor_with(spheres, self.palette_row(row), &self.placements[row], |bone, middle| {
                    same &= middle_same(middle, existing_middles[bone]);
                });
                if !same || existing.bounds != bounds {
                    return false;
                }
            }
        }
        true
    }

    /// The pump of each run of `Rigs::pose_every` the actor is posed in while it is far from the camera as of the last
    /// pump, `None` while it is not: posed every pump.
    pub fn pose_phase(&self, handle: MorkActorHandle) -> Result<Option<usize>, ActorError> {
        Ok(self.actor(handle)?.phase)
    }

    /// How many of the last pump's rows were posed afresh: the others are far actors drawn as last posed.
    pub fn posed(&self) -> usize {
        self.posed
    }
}

/// Packs composed bone transforms into a placement row's bone palette.
#[allow(clippy::cast_possible_truncation)] // palette floats are f32 shader matrices
/// Transforms every bone's rest sphere centre by `palette_row` and `placement` (the exact draw
/// transform of the vertex stage), calling `visit(bone, middle)` with `[f32::NAN; 3]` for
/// vertexless bones, and returns the actor's bounding box with `low[1]` at its feet.
fn pose_actor_with(
    spheres: &[BoneSphere],
    palette_row: &[f32],
    placement: &MorkPlacement,
    mut visit: impl FnMut(usize, [f32; 3]),
) -> MorkBounds {
    let (s, c) = placement.yaw.sin_cos();
    let feet = placement.offset;
    let mut low = feet;
    let mut high = feet;
    for (bone, sphere) in spheres.iter().enumerate() {
        if sphere.radius < 0.0 {
            visit(bone, [f32::NAN; 3]);
            continue;
        }
        let rows = &palette_row[bone * FLOATS_PER_BONE..(bone + 1) * FLOATS_PER_BONE];
        let moved: [f32; 3] = std::array::from_fn(|axis| {
            let r = &rows[axis * 4..axis * 4 + 4];
            r[0] * sphere.centre[0] + r[1] * sphere.centre[1] + r[2] * sphere.centre[2] + r[3]
        });
        let turned = [c * moved[0] + s * moved[2], moved[1], -s * moved[0] + c * moved[2]];
        let middle = [turned[0] + feet[0], turned[1] + feet[1], turned[2] + feet[2]];
        visit(bone, middle);
        let mut reach = [0.0_f32; 3];
        for column in 0..3 {
            let (x, y, z) = (rows[column], rows[4 + column], rows[8 + column]);
            let (across, along) = (c * x + s * z, -s * x + c * z);
            reach[0] += across * across;
            reach[1] += y * y;
            reach[2] += along * along;
        }
        for axis in 0..3 {
            let extent = sphere.radius * reach[axis].sqrt();
            low[axis] = low[axis].min(middle[axis] - extent);
            high[axis] = high[axis].max(middle[axis] + extent);
        }
    }
    low[0] -= CULL_MARGIN_METRES;
    low[1] = feet[1];
    low[2] -= CULL_MARGIN_METRES;
    for bound in &mut high {
        *bound += CULL_MARGIN_METRES;
    }
    MorkBounds { low, high }
}

/// Whether a pump's time, camera and eye are numbers it can take: what `Table::pump` refuses with a `BadArgument`,
/// for a caller to refuse before it moves anything of its own.
pub fn pump_arguments_valid(dt: f32, camera: MorkPosition, eye: Option<MorkFirstPersonEye>) -> bool {
    dt.is_finite() && dt >= 0.0 && camera.is_valid() && eye.is_none_or(|eye| eye.is_valid())
}

impl Kind<'_> {
    /// The mesh of level `level`: 0 is the kind's own, each next one derived from it. `None` past the last.
    #[allow(clippy::cast_possible_truncation)] // a loaded mesh's counts fit u32
    pub fn mesh_view(&self, level: usize) -> Option<MorkActorMesh> {
        let mesh = match level.checked_sub(1) {
            None => &self.mesh,
            Some(derived) => self.lods.levels.get(derived)?,
        };
        Some(MorkActorMesh {
            vertices: mesh.vertices.as_ptr(),
            vertex_count: mesh.vertices.len() as u32,
            indices: mesh.indices.as_ptr(),
            index_count: mesh.indices.len() as u32,
            bones: self.figure.body().bones.len() as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
    use std::f64::consts::FRAC_1_SQRT_2;

    use super::*;
    use crate::actors::arena::OwnedBlock;
    use crate::actors::glb::Mesh;
    use crate::actors::lod::Lods;
    use crate::actors::math::{IDENTITY_Q, Mat3, Vec3, euler_to_mat, mat_to_quat, mul_mm, rot_x, rot_y, transpose};
    use crate::actors::rig::{
        Body, Bone, Easing, Extent, Frame, Idle, Look, MobLowerBody, OverlayClip, OverlayFrames, PoseClip,
        QuatOverlayFrame, RolePaths, SpineShare,
    };
    use crate::content::ActorPoseRate;

    const STRIDE: f64 = 1.34;
    const BLEND_SPEED: f64 = 0.30;
    const ORIGIN: MorkPosition = MorkPosition { chunk: [0, 0, 0], offset: [4.0, 0.0, 4.0] };

    fn synthetic_body<'a>(arena: &Arena<'a>) -> Body<'a> {
        let names = arena.collect(["hip", "leg_l", "leg_r", "arm"].into_iter(), |s| arena.str(s)).expect("names");
        let bones = arena
            .collect(
                [
                    Bone { parent: None, head: [0.0, 0.9, 0.0], joint: None },
                    Bone { parent: Some(0), head: [-0.12, 0.85, 0.0], joint: None },
                    Bone { parent: Some(0), head: [0.12, 0.85, 0.0], joint: None },
                    Bone { parent: Some(0), head: [0.25, 1.3, 0.0], joint: None },
                ]
                .into_iter(),
                Ok::<_, Full>,
            )
            .expect("bones");
        let extents = arena
            .collect(
                [
                    Extent { bone: 1, min: [-0.18, 0.0, -0.08], max: [-0.06, 0.08, 0.14] },
                    Extent { bone: 2, min: [0.06, 0.0, -0.08], max: [0.18, 0.08, 0.14] },
                ]
                .into_iter(),
                Ok::<_, Full>,
            )
            .expect("extents");
        Body { names, bones, extents, head: 0, look: Look { yaw_limit: 0.5, turn_rate: 2.0 } }
    }

    fn synthetic_mob_kind<'a>(arena: &Arena<'a>, name: &'a str, cycles: f64, with_lower_body: bool) -> Kind<'a> {
        let body = synthetic_body(arena);
        let names = body.names;
        let frame = |root: Vec3, rots: [f64; 4]| -> Frame<'a> {
            let mat = arena.collect(rots.into_iter().map(rot_x), Ok::<_, Full>).expect("mat");
            let quat = arena.collect(mat.iter().map(mat_to_quat), Ok::<_, Full>).expect("quat");
            Frame { root, quat, mat }
        };
        let phases = arena.collect((0..4).map(|k| f64::from(k) / 4.0), Ok::<_, Full>).expect("phases");
        let easing = arena.slice(4, Easing::Linear).expect("easing");
        let idle = PoseClip {
            looping: true,
            frames: arena
                .collect(
                    [
                        frame([0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0]),
                        frame([0.0, 0.0, 0.0], [4.0, 6.0, -4.0, 10.0]),
                        frame([0.0, 0.0, 0.0], [8.0, 12.0, -2.0, 20.0]),
                        frame([0.0, 0.0, 0.0], [4.0, 6.0, -8.0, 10.0]),
                    ]
                    .into_iter(),
                    Ok::<_, Full>,
                )
                .expect("idle"),
            phases,
            easing,
            span: 1.0,
            cycles: None,
            idle_blend_speed: None,
            stride_metres: None,
        };
        let walk = PoseClip {
            looping: true,
            frames: arena
                .collect(
                    [
                        frame([0.0, 0.0, 0.0], [5.0, -35.0, 35.0, 25.0]),
                        frame([0.0, 0.0, 0.0], [10.0, 0.0, 0.0, 0.0]),
                        frame([0.0, 0.0, 0.0], [5.0, 35.0, -35.0, -25.0]),
                        frame([0.0, 0.0, 0.0], [10.0, 0.0, 0.0, 0.0]),
                    ]
                    .into_iter(),
                    Ok::<_, Full>,
                )
                .expect("walk"),
            phases,
            easing,
            span: 1.0,
            cycles: Some(cycles),
            idle_blend_speed: Some(BLEND_SPEED),
            stride_metres: Some(STRIDE),
        };
        let overlay_frame = QuatOverlayFrame {
            present: arena.slice(4, false).expect("present"),
            rotations: arena.slice(4, IDENTITY_Q).expect("rotations"),
            walk_blend_weight: 1.0,
            drop_metres: 0.0,
        };
        let overlay = |duration: f64, hit_at: Option<f64>| OverlayClip {
            duration,
            hit_at,
            side_scales_z: false,
            walk_blend: arena.slice(4, false).expect("walk_blend"),
            frames: OverlayFrames::Quat(arena.slice(2, overlay_frame).expect("overlay frames")),
        };
        let lower_body = with_lower_body.then(|| MobLowerBody {
            yaw_limit: 60.0_f64.to_radians(),
            spine: arena.slice(1, SpineShare { bone: 3, share: 1.0 }).expect("spine"),
        });
        let humanoid = Humanoid {
            body,
            idle: Idle::Loop(idle),
            walk,
            attack: overlay(0.5, Some(0.25)),
            flinch: overlay(0.3, None),
            lower_body,
            roles: RolePaths { walk: "walk", attack: "attack", flinch: "flinch" },
        };
        Kind {
            name: arena.str(name).expect("name"),
            figure: Figure::Mob {
                humanoid,
                stride_metres: STRIDE,
                clip_distance: STRIDE * cycles,
                gait_period: TAU * cycles,
            },
            mesh: Mesh { vertices: &[], indices: &[], bones: names },
            lods: Lods { levels: &[], mixed_bone_faces: false },
            bone_spheres: arena.slice(4, BoneSphere { centre: [0.0; 3], radius: -1.0 }).expect("spheres"),
        }
    }

    fn mob_phase_and_speed(table: &Table<'_>, rigs: &Rigs<'_>, handle: MorkActorHandle) -> (f64, f64) {
        let input = table.input_of(rigs, handle).expect("live mob");
        let FigureInput::Mob(mob) = input.figure else { panic!("expected mob") };
        (mob.gait_phase, input.common.speed)
    }

    fn phase_wrap_err(got: f64, want: f64, period: f64) -> f64 {
        let diff = (got - want).rem_euclid(period);
        diff.min(period - diff)
    }

    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn check_stall_and_catchup(rigs: &Rigs<'_>) {
        let mut block = OwnedBlock::new(Table::footprint(4, rigs).expect("footprint"));
        let mut table = Table::new(&block.arena(), 4, rigs, 1).expect("table");
        for speed in [0.9_f32, 3.0] {
            for fps in [60_u32, 144] {
                let dt = 1.0 / fps as f32;
                for stall_ms in [0_u32, 1, 17, 35] {
                    let h = table.spawn(rigs, 0, 1, ORIGIN, 0.0).expect("spawn");
                    table.set_motion(h, Motion::walking(speed, 0.0, false).expect("valid")).expect("motion");
                    let warm = (0.4 * fps as f32).round() as u32;
                    for _ in 0..warm {
                        table.pump(rigs, dt, ORIGIN, None).expect("pump");
                    }
                    let stall_pos = table.position_of(h).expect("pos");
                    let stall_frames =
                        if stall_ms == 0 { 0 } else { ((f64::from(stall_ms) / 1000.0) * f64::from(fps)).ceil() as u32 };
                    let mut prev_phase = mob_phase_and_speed(&table, rigs, h).0;
                    for _ in 0..stall_frames {
                        let mut pin = |_: MorkActorHandle, pos: &mut MorkPosition| *pos = stall_pos;
                        table.pump_standing(rigs, dt, ORIGIN, None, Some(&mut pin)).expect("pin");
                        let (phase, blend) = mob_phase_and_speed(&table, rigs, h);
                        let delta = (phase - prev_phase).rem_euclid(TAU);
                        assert!(delta < 1e-12, "stall {stall_ms} ms @ {speed} m/s {fps} fps moved gait by {delta}");
                        assert!(
                            blend >= BLEND_SPEED,
                            "stall {stall_ms} ms @ {speed} m/s {fps} fps dipped w < 1: blend={blend}"
                        );
                        prev_phase = phase;
                    }
                    // Catch up smoothly over 0.25 s by advancing drawn position across the missed distance + walk.
                    let catch_frames = (0.25 * fps as f32).round() as u32;
                    let extra_per_frame = speed * (stall_frames as f32 * dt) / catch_frames as f32;
                    for _ in 0..catch_frames {
                        let before = table.position_of(h).expect("pos");
                        table.place(h, before.moved([0.0, 0.0, extra_per_frame]).expect("move")).expect("place");
                        table.pump(rigs, dt, ORIGIN, None).expect("pump");
                    }
                    let end_pos = table.position_of(h).expect("pos");
                    let total_z = f64::from(ORIGIN.to(&end_pos)[2]);
                    let (end_phase, _) = mob_phase_and_speed(&table, rigs, h);
                    let expected = (total_z / STRIDE * TAU).rem_euclid(TAU);
                    let err = phase_wrap_err(end_phase, expected, TAU);
                    assert!(
                        err < 1e-4,
                        "catch-up {stall_ms} ms @ {speed} m/s {fps} fps phase err {err:.6} (got {end_phase}, want {expected})"
                    );
                    table.despawn(h).expect("despawn");
                }
            }
        }
    }

    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn check_pack_hold_and_release(rigs: &Rigs<'_>) {
        let mut block = OwnedBlock::new(Table::footprint(4, rigs).expect("footprint"));
        let mut table = Table::new(&block.arena(), 4, rigs, 1).expect("table");
        for speed in [0.5_f32, 0.9, 3.0] {
            for fps in [60_u32, 144] {
                let dt = 1.0 / fps as f32;
                let h = table.spawn(rigs, 0, 2, ORIGIN, 0.0).expect("spawn");
                table.set_motion(h, Motion::walking(speed, 0.0, true).expect("valid")).expect("motion");
                for _ in 0..fps {
                    table.pump(rigs, dt, ORIGIN, None).expect("warm");
                }
                let pinned = table.position_of(h).expect("pos");
                let hold_start_phase = mob_phase_and_speed(&table, rigs, h).0;
                let (mut t_below_0_1, mut t_zero) = (None::<f64>, None::<f64>);
                let hold_frames = (1.2 * fps as f32).round() as u32;
                for step in 1..=hold_frames {
                    let mut pin = |_: MorkActorHandle, pos: &mut MorkPosition| *pos = pinned;
                    table.pump_standing(rigs, dt, ORIGIN, None, Some(&mut pin)).expect("pin");
                    let (phase, blend) = mob_phase_and_speed(&table, rigs, h);
                    assert!(
                        phase_wrap_err(phase, hold_start_phase, TAU) < 1e-12,
                        "pinned mob @ {speed} m/s {fps} fps advanced gait"
                    );
                    let elapsed = f64::from(step) * f64::from(dt);
                    if blend / BLEND_SPEED < 0.1 {
                        t_below_0_1.get_or_insert(elapsed);
                    }
                    if blend <= 0.0 {
                        t_zero.get_or_insert(elapsed);
                    }
                }
                assert!(t_below_0_1.is_some_and(|t| t <= 0.30), "hold decay too slow: {t_below_0_1:?}");
                assert!(t_zero.is_some_and(|t| t <= 1.0), "hold zero-snap did not trigger: {t_zero:?}");
                assert!(mob_phase_and_speed(&table, rigs, h).1 <= 0.0, "blend_speed must be 0.0 at release");

                // Release from rest: 0.08 s smoothing ramps from 0 through (0, 1) to full walk.
                if speed >= 0.9 {
                    let mut t_full = None::<f64>;
                    let release_frames = (0.5 * fps as f32).round() as u32;
                    for step in 1..=release_frames {
                        table.pump(rigs, dt, ORIGIN, None).expect("release");
                        let (_, blend) = mob_phase_and_speed(&table, rigs, h);
                        let w = (blend / BLEND_SPEED).clamp(0.0, 1.0);
                        if step == 1 {
                            assert!(w > 0.0 && w < 1.0, "first release frame must ramp smoothly: w={w}");
                        }
                        if blend >= BLEND_SPEED {
                            t_full.get_or_insert(f64::from(step) * f64::from(dt));
                        }
                    }
                    assert!(
                        t_full.is_some_and(|t| (0.04..=0.09).contains(&t)),
                        "release @ {speed} m/s {fps} fps reached full walk at {t_full:?} s"
                    );
                    let (_, settled_blend) = mob_phase_and_speed(&table, rigs, h);
                    assert!(settled_blend > 0.95 * 2.0 * BLEND_SPEED, "release did not reach cap: {settled_blend}");
                }
                table.despawn(h).expect("despawn");
            }
        }
        // Backward push via stand while facing +Z: figure without `lower_body` (kind 0, Rule A)
        // walks by drawn-way length `dx.hypot(dz)` instead of gliding on still legs; figure with
        // `lower_body` (kind 2) below turn speed keeps 0 gait and 0 blend.
        let dt = 1.0 / 60.0_f32;
        let h_no = table.spawn(rigs, 0, 3, ORIGIN, 0.0).expect("spawn no_lower");
        table.set_motion(h_no, Motion::walking(2.0, 0.0, false).expect("valid")).expect("motion");
        let mut pos_now = ORIGIN;
        let mut back_dist = 0.0_f64;
        for _ in 0..70 {
            pos_now = pos_now.moved([0.0, 0.0, -0.02]).expect("back");
            back_dist += 0.02;
            let mut push = |_: MorkActorHandle, pos: &mut MorkPosition| *pos = pos_now;
            table.pump_standing(rigs, dt, ORIGIN, None, Some(&mut push)).expect("push");
            let (phase, blend) = mob_phase_and_speed(&table, rigs, h_no);
            let want = (back_dist / STRIDE * TAU).rem_euclid(TAU);
            assert!(phase_wrap_err(phase, want, TAU) < 1e-4, "Rule A backward push phase {phase:.5} != {want:.5}");
            assert!(blend > 0.0, "Rule A backward push must lift blend: {blend}");
        }
        table.despawn(h_no).expect("despawn");

        let h_lb = table.spawn(rigs, 2, 3, ORIGIN, 0.0).expect("spawn with_lower");
        table.set_motion(h_lb, Motion::walking(2.0, 0.0, false).expect("valid")).expect("motion");
        let back_one = ORIGIN.moved([0.0, 0.0, -0.02]).expect("back one");
        let mut push_one = |_: MorkActorHandle, pos: &mut MorkPosition| *pos = back_one;
        table.pump_standing(rigs, dt, ORIGIN, None, Some(&mut push_one)).expect("push one");
        assert!(mob_phase_and_speed(&table, rigs, h_lb).0 < 1e-12, "lower_body single backward shove must give 0 gait");
        assert!(mob_phase_and_speed(&table, rigs, h_lb).1 <= 0.0, "lower_body single backward shove must give 0 blend");
        table.despawn(h_lb).expect("despawn");
    }

    #[allow(clippy::cast_possible_truncation)]
    fn check_shoves_angles_and_forward_easing(rigs: &Rigs<'_>) {
        let mut block = OwnedBlock::new(Table::footprint(4, rigs).expect("footprint"));
        let mut table = Table::new(&block.arena(), 4, rigs, 1).expect("table");
        let dt = 1.0 / 60.0_f32;

        // 1. Figure with `lower_body` (kind 2): alternating sideways shoves (|u| < v_lo) give 0 gait/blend;
        //    figure without `lower_body` (kind 0, Rule A): steady/alternating sideways shoves advance by |dx|.
        for speed in [0.30_f32, 3.0] {
            let h_lb = table.spawn(rigs, 2, 4, ORIGIN, 0.0).expect("spawn");
            table.set_motion(h_lb, Motion::walking(speed, 0.0, false).expect("valid")).expect("motion");
            let mut cur = ORIGIN;
            for step in 0..70_u32 {
                let sign = if step.is_multiple_of(2) { 1.0_f32 } else { -1.0 };
                cur = cur.moved([sign * speed * dt, 0.0, 0.0]).expect("side");
                let mut shove = |_: MorkActorHandle, pos: &mut MorkPosition| *pos = cur;
                table.pump_standing(rigs, dt, ORIGIN, None, Some(&mut shove)).expect("shove");
                let (phase, blend) = mob_phase_and_speed(&table, rigs, h_lb);
                assert!(phase < 1e-12, "lower_body alternating sideways shove advanced gait: {phase}");
                assert!(blend <= 0.0, "lower_body alternating sideways shove raised blend: {blend}");
            }
            table.despawn(h_lb).expect("despawn");

            let h_no = table.spawn(rigs, 0, 4, ORIGIN, 0.0).expect("spawn");
            table.set_motion(h_no, Motion::walking(speed, 0.0, false).expect("valid")).expect("motion");
            let mut cur_no = ORIGIN;
            let mut dist = 0.0_f64;
            for _ in 0..30_u32 {
                let dx = speed * dt;
                cur_no = cur_no.moved([dx, 0.0, 0.0]).expect("side");
                dist += f64::from(dx);
                let mut shove = |_: MorkActorHandle, pos: &mut MorkPosition| *pos = cur_no;
                table.pump_standing(rigs, dt, ORIGIN, None, Some(&mut shove)).expect("shove");
                let (phase, blend) = mob_phase_and_speed(&table, rigs, h_no);
                let want = (dist / STRIDE * TAU).rem_euclid(TAU);
                assert!(phase_wrap_err(phase, want, TAU) < 1e-4, "Rule A sideways shove phase {phase:.5} != {want:.5}");
                assert!(blend > 0.0, "Rule A sideways shove must lift blend: {blend}");
            }
            table.despawn(h_no).expect("despawn");
        }

        // 2. Single sideways push (+50 mm along +X) with oblique told velocity (+45 deg [2, 0, 2]):
        //    kind 2 (`lower_body`, |u| < v_lo) gives 0 gait/blend; kind 0 (Rule A) advances by 50 mm.
        let oblique = Motion {
            velocity: [2.0, 0.0, 2.0],
            heading: 0.0,
            body_heading: None,
            climbing: false,
            pitch: 0.0,
            grounded: true,
            chasing: true,
        };
        let deflected = ORIGIN.moved([0.05, 0.0, 0.0]).expect("side");
        for (kind_idx, want_dist) in [(2_u32, 0.0_f64), (0, 0.05)] {
            let h = table.spawn(rigs, kind_idx, 5, ORIGIN, 0.0).expect("spawn");
            table.set_motion(h, oblique).expect("motion");
            let mut shove = |_: MorkActorHandle, pos: &mut MorkPosition| *pos = deflected;
            table.pump_standing(rigs, dt, ORIGIN, None, Some(&mut shove)).expect("oblique shove");
            let (phase, blend) = mob_phase_and_speed(&table, rigs, h);
            let want = (want_dist / STRIDE * TAU).rem_euclid(TAU);
            assert!(phase_wrap_err(phase, want, TAU) < 1e-5, "kind {kind_idx}: oblique shove {phase} != {want}");
            assert_eq!(blend > 0.0, want_dist > 0.0, "kind {kind_idx}: unexpected blend {blend}");
            table.despawn(h).expect("despawn");
        }

        // 3. Diagonal (+45 deg, 50 mm): kind 2 advances by d * cos(45 deg), kind 0 (Rule A) by full d.
        let diag_d = 0.05_f64;
        let step_comp = (diag_d * FRAC_1_SQRT_2) as f32;
        let target = ORIGIN.moved([step_comp, 0.0, step_comp]).expect("diag");
        for (kind_idx, want_dist) in [(2_u32, f64::from(step_comp)), (0, diag_d)] {
            let h = table.spawn(rigs, kind_idx, 6, ORIGIN, 0.0).expect("spawn");
            let mut move_diag = |_: MorkActorHandle, pos: &mut MorkPosition| *pos = target;
            table.pump_standing(rigs, dt, ORIGIN, None, Some(&mut move_diag)).expect("diag");
            let want = (want_dist / STRIDE * TAU).rem_euclid(TAU);
            assert!(phase_wrap_err(mob_phase_and_speed(&table, rigs, h).0, want, TAU) < 1e-5);
            table.despawn(h).expect("despawn");
        }

        // 4. Forward easing with zero told velocity steps forward along facing on both kinds.
        for kind_idx in [0_u32, 2] {
            let h = table.spawn(rigs, kind_idx, 7, ORIGIN, 0.0).expect("spawn");
            table.place(h, ORIGIN.moved([0.0, 0.0, 0.05]).expect("ease")).expect("place");
            table.pump(rigs, dt, ORIGIN, None).expect("ease pump");
            let (phase, blend) = mob_phase_and_speed(&table, rigs, h);
            let expected_ease = 0.05 / STRIDE * TAU;
            assert!(phase_wrap_err(phase, expected_ease, TAU) < 1e-5, "forward ease phase {phase} != {expected_ease}");
            assert!(blend > 0.0, "forward ease with v_told=0 must lift walk blend: {blend}");
            table.despawn(h).expect("despawn");
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn check_headings_east_west_and_slant(rigs: &Rigs<'_>) {
        let mut block = OwnedBlock::new(Table::footprint(4, rigs).expect("footprint"));
        let mut table = Table::new(&block.arena(), 4, rigs, 1).expect("table");
        let dt = 1.0 / 60.0_f32;
        let sqrt3_over_2 = 3.0_f64.sqrt() / 2.0;
        let step_d = 0.05_f64;

        for (label, heading) in [("east", FRAC_PI_2), ("west", -FRAC_PI_2), ("slant", FRAC_PI_4)] {
            let (sin, cos) = f64::from(heading).sin_cos();
            let walk = Motion::walking(2.0, heading, false).expect("valid");
            let oblique = Motion {
                velocity: [(2.0 * (sin + cos)) as f32, 0.0, (2.0 * (cos - sin)) as f32],
                heading,
                body_heading: None,
                climbing: false,
                pitch: 0.0,
                grounded: true,
                chasing: true,
            };
            let cases = [
                ("fwd", walk, [step_d * sin, step_d * cos], step_d),
                ("perp+", oblique, [step_d * cos, -step_d * sin], 0.0),
                ("perp-", oblique, [-step_d * cos, step_d * sin], 0.0),
                ("back", walk, [-step_d * sin, -step_d * cos], 0.0),
                (
                    "+60deg",
                    walk,
                    [step_d * (0.5 * sin + sqrt3_over_2 * cos), step_d * (0.5 * cos - sqrt3_over_2 * sin)],
                    0.5 * step_d,
                ),
            ];
            for (tag, motion, [dx, dz], projected_dist) in cases {
                let moved = ORIGIN.moved([dx as f32, 0.0, dz as f32]).expect("move");
                // Kind 2 (`lower_body`, |u| < v_lo): facing-projected distance; kind 0 (Rule A): full length.
                for (kind_idx, want_dist) in [(2_u32, projected_dist), (0, step_d)] {
                    let h = table.spawn(rigs, kind_idx, 20, ORIGIN, heading).expect("spawn");
                    table.set_motion(h, motion).expect("motion");
                    let mut push = |_: MorkActorHandle, pos: &mut MorkPosition| *pos = moved;
                    table.pump_standing(rigs, dt, ORIGIN, None, Some(&mut push)).expect("pump");
                    let (phase, blend) = mob_phase_and_speed(&table, rigs, h);
                    let want = (want_dist / STRIDE * TAU).rem_euclid(TAU);
                    assert!(
                        phase_wrap_err(phase, want, TAU) < 1e-5,
                        "{label} {tag} kind {kind_idx}: phase {phase:.6} != {want:.6}"
                    );
                    if want_dist > 0.0 {
                        assert!(blend > 0.0, "{label} {tag} kind {kind_idx}: expected blend > 0, got {blend}");
                    } else {
                        // `MorkPosition::moved` rounds slant steps to f32 (~1e-7 m / dt ~ 1e-5 m/s).
                        assert!(blend <= 1e-4, "{label} {tag} kind {kind_idx}: expected blend <= 1e-4, got {blend}");
                    }
                    table.despawn(h).expect("despawn");
                }
            }
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn check_multi_cycle_clip(rigs: &Rigs<'_>) {
        let mut block = OwnedBlock::new(Table::footprint(2, rigs).expect("footprint"));
        let mut table = Table::new(&block.arena(), 2, rigs, 1).expect("table");
        let h = table.spawn(rigs, 1, 8, ORIGIN, 0.0).expect("spawn 2-cycle mob");
        let period = 2.0 * TAU;
        let half_stride = (0.5 * STRIDE) as f32;
        let mut cur = ORIGIN;
        for (steps, want) in [(2, TAU), (1, 1.5 * TAU), (1, 0.0), (1, 0.5 * TAU)] {
            for _ in 0..steps {
                cur = cur.moved([0.0, 0.0, half_stride]).expect("step");
                table.place(h, cur).expect("place");
                table.pump(rigs, 1.0 / 60.0, ORIGIN, None).expect("pump");
            }
            let (got, _) = mob_phase_and_speed(&table, rigs, h);
            let err = phase_wrap_err(got, want, period);
            assert!(err < 1e-5, "2-cycle clip expected {want:.5}, got {got:.5} (err {err:.6})");
        }
        table.despawn(h).expect("despawn");

        // Single drawn step longer than one stride and shorter than the 2-cycle clip (clip_distance = 2 * STRIDE)
        // must land in the second half of the clip rather than reducing modulo `stride_metres`.
        for (strides, want) in [(1.5_f64, 1.5 * TAU), (1.25, 1.25 * TAU), (2.5, 0.5 * TAU)] {
            let h = table.spawn(rigs, 1, 14, ORIGIN, 0.0).expect("spawn 2-cycle single-step mob");
            let jumped = ORIGIN.moved([0.0, 0.0, (strides * STRIDE) as f32]).expect("single multi-stride step");
            table.place(h, jumped).expect("place");
            table.pump(rigs, 1.0 / 60.0, ORIGIN, None).expect("pump");
            let (got, _) = mob_phase_and_speed(&table, rigs, h);
            let err = phase_wrap_err(got, want, period);
            assert!(err < 1e-5, "2-cycle single step of {strides} strides expected {want:.5}, got {got:.5}");
            table.despawn(h).expect("despawn");
        }
    }

    fn check_place_at_once_and_dt_zero(rigs: &Rigs<'_>) {
        let mut block = OwnedBlock::new(Table::footprint(4, rigs).expect("footprint"));
        let mut table = Table::new(&block.arena(), 4, rigs, 1).expect("table");
        let dt = 1.0 / 60.0_f32;

        // 1. Along-travel teleport via `place_at_once` produces 0 gait jump and preserves `blend_speed`.
        let h = table.spawn(rigs, 0, 9, ORIGIN, 0.0).expect("spawn");
        table.set_motion(h, Motion::walking(2.0, 0.0, false).expect("valid")).expect("motion");
        for _ in 0..20 {
            table.pump(rigs, dt, ORIGIN, None).expect("walk");
        }
        let (phase_before, blend_before) = mob_phase_and_speed(&table, rigs, h);
        let jumped = table.position_of(h).expect("pos").moved([0.0, 0.0, 20.0]).expect("jump");
        table.place_at_once(h, jumped).expect("place_at_once");
        let (_, blend_right_after) = mob_phase_and_speed(&table, rigs, h);
        assert!((blend_right_after - blend_before).abs() < 1e-12, "place_at_once must preserve blend_speed");
        table.set_motion(h, Motion::walking(0.0, 0.0, false).expect("still")).expect("motion");
        table.pump(rigs, dt, ORIGIN, None).expect("post-jump pump");
        let (phase_after, _) = mob_phase_and_speed(&table, rigs, h);
        assert!(phase_wrap_err(phase_after, phase_before, TAU) < 1e-12, "place_at_once must not jump gait");
        table.despawn(h).expect("despawn");

        // 2. `dt == 0.0` before first timed pump preserves `motion.speed()` and produces no NaN.
        let h = table.spawn(rigs, 0, 10, ORIGIN, 0.0).expect("spawn");
        table.set_motion(h, Motion::walking(2.0, 0.0, false).expect("valid")).expect("motion");
        table.pump(rigs, 0.0, ORIGIN, None).expect("dt zero");
        let (phase_z, speed_z) = mob_phase_and_speed(&table, rigs, h);
        assert!(phase_z.is_finite() && phase_z < 1e-12);
        assert!((speed_z - 2.0).abs() < 1e-12, "dt=0 must preserve motion.speed(): got {speed_z}");
        assert!(table.palette_row(0).iter().all(|v| v.is_finite()));
        table.despawn(h).expect("despawn");

        // 3. Far-held `place_at_once` on an off-phase pump clears `held` and re-poses afresh.
        let rigs_far = (*rigs).with_far_pose(ActorPoseRate { far_from_m: 10, every: 3 });
        let mut far_block = OwnedBlock::new(Table::footprint(2, &rigs_far).expect("fp"));
        let mut ref_block = OwnedBlock::new(Table::footprint(2, rigs).expect("fp"));
        let mut far_table = Table::new(&far_block.arena(), 2, &rigs_far, 1).expect("far");
        let mut ref_table = Table::new(&ref_block.arena(), 2, rigs, 1).expect("ref");
        let far_start = ORIGIN.moved([0.0, 0.0, 30.0]).expect("far");
        let h_far = far_table.spawn(&rigs_far, 0, 11, far_start, 0.0).expect("spawn");
        let h_ref = ref_table.spawn(rigs, 0, 11, far_start, 0.0).expect("spawn");
        let walking = Motion::walking(2.0, 0.0, false).expect("walk");
        far_table.set_motion(h_far, walking).expect("motion");
        ref_table.set_motion(h_ref, walking).expect("motion");
        // Pump 0 (schedule 0 -> posed, phase 0, held=true), Pump 1 (schedule 1 -> held stale pose).
        for _ in 0..2 {
            far_table.pump(&rigs_far, dt, ORIGIN, None).expect("far");
            ref_table.pump(rigs, dt, ORIGIN, None).expect("ref");
        }
        assert_eq!(far_table.posed(), 0, "pump 1 should hold far pose");
        let stale = far_table.palette_row(0).to_vec();
        // Pump 2 (schedule 2 != phase 0): `place_at_once` must clear `held` and force a fresh pose.
        let snap_to = far_table.position_of(h_far).expect("pos").moved([0.0, 0.0, 5.0]).expect("snap");
        far_table.place_at_once(h_far, snap_to).expect("snap far");
        ref_table.place_at_once(h_ref, snap_to).expect("snap ref");
        far_table.pump(&rigs_far, dt, ORIGIN, None).expect("far pump 2");
        ref_table.pump(rigs, dt, ORIGIN, None).expect("ref pump 2");
        assert_eq!(far_table.posed(), 1, "place_at_once must clear held and pose afresh off-phase");
        assert_eq!(far_table.palette_row(0), ref_table.palette_row(0), "re-posed far mob must match reference");
        assert_ne!(far_table.palette_row(0), stale.as_slice(), "re-posed far mob must differ from stale pose");
    }

    fn check_far_mobs_and_vertical_stand(rigs: &Rigs<'_>) {
        let dt = 1.0 / 60.0_f32;
        for every in [2_u32, 3, 5] {
            let rigs_far = (*rigs).with_far_pose(ActorPoseRate { far_from_m: 10, every });
            let mut far_block = OwnedBlock::new(Table::footprint(2, &rigs_far).expect("fp"));
            let mut ref_block = OwnedBlock::new(Table::footprint(2, rigs).expect("fp"));
            let mut far_table = Table::new(&far_block.arena(), 2, &rigs_far, 1).expect("far");
            let mut ref_table = Table::new(&ref_block.arena(), 2, rigs, 1).expect("ref");
            let far_start = ORIGIN.moved([0.0, 0.0, 30.0]).expect("far");
            let h_far = far_table.spawn(&rigs_far, 0, 12, far_start, 0.0).expect("spawn");
            let h_ref = ref_table.spawn(rigs, 0, 12, far_start, 0.0).expect("spawn");
            let walking = Motion::walking(1.8, 0.0, false).expect("walk");
            far_table.set_motion(h_far, walking).expect("motion");
            ref_table.set_motion(h_ref, walking).expect("motion");
            let mut saw_held = false;
            for _ in 0..15 {
                far_table.pump(&rigs_far, dt, ORIGIN, None).expect("far");
                ref_table.pump(rigs, dt, ORIGIN, None).expect("ref");
                if far_table.posed() > 0 {
                    assert_eq!(far_table.palette_row(0), ref_table.palette_row(0));
                    assert_eq!(far_table.input_of(&rigs_far, h_far), ref_table.input_of(rigs, h_ref));
                } else {
                    saw_held = true;
                }
            }
            assert!(saw_held, "every={every} should hold pose on off-phase pumps");
        }
        // Vertical-only `stand` adjustment contributes 0 to horizontal drawn walk.
        let mut block = OwnedBlock::new(Table::footprint(2, rigs).expect("fp"));
        let mut table = Table::new(&block.arena(), 2, rigs, 1).expect("table");
        let h = table.spawn(rigs, 0, 13, ORIGIN, 0.0).expect("spawn");
        let mut y_pos = ORIGIN;
        for _ in 0..10 {
            y_pos = y_pos.moved([0.0, 0.1, 0.0]).expect("lift");
            let mut lift = |_: MorkActorHandle, pos: &mut MorkPosition| *pos = y_pos;
            table.pump_standing(rigs, dt, ORIGIN, None, Some(&mut lift)).expect("lift");
            let (phase, blend) = mob_phase_and_speed(&table, rigs, h);
            assert!(phase < 1e-12, "vertical stand moved gait: {phase}");
            assert!(blend <= 0.0, "vertical stand raised blend: {blend}");
        }
    }

    #[test]
    fn mob_drawn_gait_blend_and_shoves() {
        let mut block = OwnedBlock::new(64 * 1024);
        let arena = block.arena();
        let kinds = arena
            .collect(
                [
                    synthetic_mob_kind(&arena, "mob_1", 1.0, false),
                    synthetic_mob_kind(&arena, "mob_2", 2.0, false),
                    synthetic_mob_kind(&arena, "mob_lower", 1.0, true),
                ]
                .into_iter(),
                Ok::<_, Full>,
            )
            .expect("kinds");
        let rigs = Rigs::from_kinds(kinds);
        check_stall_and_catchup(&rigs);
        check_pack_hold_and_release(&rigs);
        check_shoves_angles_and_forward_easing(&rigs);
        check_headings_east_west_and_slant(&rigs);
        check_multi_cycle_clip(&rigs);
        check_place_at_once_and_dt_zero(&rigs);
        check_far_mobs_and_vertical_stand(&rigs);
    }

    fn synthetic_turning_mob_kind<'a>(arena: &Arena<'a>, name: &'a str, with_lower_body: bool) -> Kind<'a> {
        // 6-bone pitched rig: 0:pelvis -> 1:spine_01 -> 2:spine_02 -> 3:spine_03 (chest), 4:head (3), 5:leg (0).
        let names = arena
            .collect(["pelvis", "spine_01", "spine_02", "spine_03", "head", "leg"].into_iter(), |s| arena.str(s))
            .expect("names");
        let bones = arena
            .collect(
                [
                    Bone { parent: None, head: [0.01, 0.86, -0.17], joint: None },
                    Bone { parent: Some(0), head: [0.01, 0.98, -0.16], joint: None },
                    Bone { parent: Some(1), head: [0.01, 1.12, -0.12], joint: None },
                    Bone { parent: Some(2), head: [0.01, 1.28, -0.06], joint: None },
                    Bone { parent: Some(3), head: [0.22, 1.32, -0.04], joint: None },
                    Bone { parent: Some(0), head: [0.10, 0.80, -0.17], joint: None },
                ]
                .into_iter(),
                Ok::<_, Full>,
            )
            .expect("bones");
        let extents = arena
            .collect([Extent { bone: 5, min: [0.05, 0.0, -0.10], max: [0.15, 0.08, 0.20] }].into_iter(), Ok::<_, Full>)
            .expect("extents");
        let body = Body { names, bones, extents, head: 4, look: Look { yaw_limit: 0.5, turn_rate: 2.0 } };
        let rots = [
            euler_to_mat(12.0, -5.0, 3.0),
            euler_to_mat(16.0, 4.0, -2.0),
            euler_to_mat(10.0, -3.0, 2.0),
            euler_to_mat(-6.0, 2.0, -1.0),
            euler_to_mat(20.0, -10.0, 8.0),
            rot_x(-20.0),
        ];
        let mat = arena.collect(rots.into_iter(), Ok::<_, Full>).expect("mat");
        let quat = arena.collect(mat.iter().map(mat_to_quat), Ok::<_, Full>).expect("quat");
        let f0 = Frame { root: [0.02, 0.0, -0.02], quat, mat };
        let clip = PoseClip {
            looping: true,
            frames: arena.slice(2, f0).expect("frames"),
            phases: arena.collect([0.0, 0.5].into_iter(), Ok::<_, Full>).expect("phases"),
            easing: arena.slice(2, Easing::Linear).expect("easing"),
            span: 1.0,
            cycles: Some(1.0),
            idle_blend_speed: Some(BLEND_SPEED),
            stride_metres: Some(STRIDE),
        };
        let empty = QuatOverlayFrame {
            present: arena.slice(6, false).expect("p"),
            rotations: arena.slice(6, IDENTITY_Q).expect("r"),
            walk_blend_weight: 1.0,
            drop_metres: 0.0,
        };
        let overlay = |duration: f64, hit_at: Option<f64>| OverlayClip {
            duration,
            hit_at,
            side_scales_z: false,
            walk_blend: arena.slice(6, false).expect("wb"),
            frames: OverlayFrames::Quat(arena.slice(2, empty).expect("f")),
        };
        let lower_body = with_lower_body.then(|| {
            let spine = arena
                .collect(
                    [
                        SpineShare { bone: 1, share: 1.0 / 3.0 },
                        SpineShare { bone: 2, share: 1.0 / 3.0 },
                        SpineShare { bone: 3, share: 1.0 / 3.0 },
                    ]
                    .into_iter(),
                    Ok::<_, Full>,
                )
                .expect("spine");
            MobLowerBody { yaw_limit: 60.0_f64.to_radians(), spine }
        });
        let humanoid = Humanoid {
            body,
            idle: Idle::Loop(clip),
            walk: clip,
            attack: overlay(0.5, Some(0.25)),
            flinch: overlay(0.3, None),
            lower_body,
            roles: RolePaths { walk: "walk", attack: "attack", flinch: "flinch" },
        };
        Kind {
            name: arena.str(name).expect("name"),
            figure: Figure::Mob { humanoid, stride_metres: STRIDE, clip_distance: STRIDE, gait_period: TAU },
            mesh: Mesh { vertices: &[], indices: &[], bones: names },
            lods: Lods { levels: &[], mixed_bone_faces: false },
            bone_spheres: arena.slice(6, BoneSphere { centre: [0.0; 3], radius: -1.0 }).expect("spheres"),
        }
    }

    fn palette_bone_rot(row: &[f32], bone: usize) -> Mat3 {
        let base = bone * MORK_FLOATS_PER_BONE as usize;
        [
            f64::from(row[base]),
            f64::from(row[base + 1]),
            f64::from(row[base + 2]),
            f64::from(row[base + 4]),
            f64::from(row[base + 5]),
            f64::from(row[base + 6]),
            f64::from(row[base + 8]),
            f64::from(row[base + 9]),
            f64::from(row[base + 10]),
        ]
    }

    fn rot_angle_deg(a: &Mat3, b: &Mat3) -> f64 {
        let d = mul_mm(&transpose(a), b);
        let trace = d[0] + d[4] + d[8];
        (((trace - 1.0) * 0.5).clamp(-1.0, 1.0)).acos().to_degrees()
    }

    fn mob_turn(table: &Table<'_>, rigs: &Rigs<'_>, handle: MorkActorHandle) -> f64 {
        let input = table.input_of(rigs, handle).expect("mob");
        let FigureInput::Mob(mob) = input.figure else { panic!("expected mob") };
        mob.lower_body_turn
    }

    fn step_piece1_ref(
        prev: &mut MorkPosition,
        pos: MorkPosition,
        heading: f32,
        dt: f64,
        state: &mut (f64, f64, bool),
    ) {
        let [dx, _, dz] = prev.to(&pos).map(f64::from);
        *prev = pos;
        let (sin_h, cos_h) = f64::from(heading).sin_cos();
        let fwd = (dx * sin_h + dz * cos_h).max(0.0);
        if fwd > 0.0 {
            let delta = (fwd % STRIDE) / STRIDE * TAU;
            let next = (state.0 + delta).rem_euclid(TAU);
            state.0 = if next < TAU { next } else { 0.0 };
        }
        let sample = (fwd / dt).min(2.0 * BLEND_SPEED);
        if state.2 {
            let alpha = -(-dt / MOB_BLEND_TAU).exp_m1();
            state.1 += (sample - state.1) * alpha;
        } else {
            state.1 = sample;
            state.2 = true;
        }
        if sample <= 0.0 && state.1 < MOB_BLEND_ZERO_FRACTION * BLEND_SPEED {
            state.1 = 0.0;
        }
    }

    fn check_straight_walk_matches_piece1(rigs: &Rigs<'_>) -> Mat3 {
        let dt = 1.0 / 60.0_f32;
        // Fault: turning on straight walk at any heading (axis or slant) would diverge from Piece 1.
        let mut base_chest_rot = [0.0_f64; 9];
        for heading in [0.0_f32, FRAC_PI_2, -FRAC_PI_2, FRAC_PI_4, 0.7] {
            let mut tb = OwnedBlock::new(Table::footprint(4, rigs).expect("fp"));
            let mut t = Table::new(&tb.arena(), 4, rigs, 1).expect("table");
            let h_on = t.spawn(rigs, 0, 1, ORIGIN, heading).expect("on");
            let h_off = t.spawn(rigs, 1, 1, ORIGIN, heading).expect("off");
            let walk = Motion::walking(1.5, heading, false).expect("walk");
            t.set_motion(h_on, walk).expect("m");
            t.set_motion(h_off, walk).expect("m");
            let mut p1_last = ORIGIN;
            let mut p1_state = (0.0_f64, 0.0_f64, false);
            for _ in 0..90 {
                t.pump(rigs, dt, ORIGIN, None).expect("pump");
                step_piece1_ref(&mut p1_last, t.position_of(h_on).expect("pos"), heading, f64::from(dt), &mut p1_state);
                assert_eq!(mob_turn(&t, rigs, h_on), 0.0, "heading {heading}: straight walk must keep 0.0 turn");
                let (phase_on, speed_on) = mob_phase_and_speed(&t, rigs, h_on);
                assert_eq!(
                    (phase_on.to_bits(), speed_on.to_bits()),
                    (p1_state.0.to_bits(), p1_state.1.to_bits()),
                    "heading {heading}: straight walk diverged from Piece 1"
                );
                let (phase_off, speed_off) = mob_phase_and_speed(&t, rigs, h_off);
                if heading == 0.0 {
                    assert_eq!((phase_on, speed_on), (phase_off, speed_off));
                    assert_eq!(t.palette_row(0), t.palette_row(1), "heading 0: straight walk palette differed");
                } else {
                    let phase_err = phase_wrap_err(phase_on, phase_off, TAU);
                    assert!(
                        phase_err < 1e-8,
                        "heading {heading}: phase_on {phase_on:.12} vs phase_off {phase_off:.12} (err {phase_err:.3e})"
                    );
                    assert!(
                        (speed_on - speed_off).abs() < 1e-8,
                        "heading {heading}: speed_on {speed_on:.12} vs speed_off {speed_off:.12}"
                    );
                }
            }
            if heading == 0.0 {
                base_chest_rot = palette_bone_rot(t.palette_row(0), 3);
            }
        }
        base_chest_rot
    }

    #[allow(clippy::cast_possible_truncation)]
    fn check_turn_angles_and_chest_aim(rigs: &Rigs<'_>) {
        let dt = 1.0 / 60.0_f32;
        let base_chest_rot = check_straight_walk_matches_piece1(rigs);
        // Fault: snapping when only legs (not goal) lie within 0.5 deg would trap a slow turn (< 0.5 deg/frame) at 0.
        {
            let mut tb = OwnedBlock::new(Table::footprint(2, rigs).expect("fp"));
            let mut t = Table::new(&tb.arena(), 2, rigs, 1).expect("t");
            let h = t.spawn(rigs, 0, 1, ORIGIN, 0.0).expect("s");
            let rad = 15.0_f64.to_radians();
            let (sx, sz) = (rad.sin() * 0.62, rad.cos() * 0.62);
            let mut pos = ORIGIN;
            for _ in 0..120 {
                pos = pos.moved([(sx * f64::from(dt)) as f32, 0.0, (sz * f64::from(dt)) as f32]).expect("step");
                t.place(h, pos).expect("place");
                t.pump(rigs, dt, ORIGIN, None).expect("pump");
            }
            assert!(
                mob_turn(&t, rigs, h).to_degrees() > 14.0,
                "slow turn trapped at start: {:.2} deg",
                mob_turn(&t, rigs, h).to_degrees()
            );
        }

        // Faults: wrong turn convergence at 45/90/105/150/180 deg, 90 deg clamp or backward freeze, chest moving
        // within 60 deg spine allowance, or chest missing Rule 4's ramp back to 0 unwind at 180 deg.
        for angle_deg in [45.0_f64, 90.0, 105.0, 150.0, 180.0] {
            let mut b2 = OwnedBlock::new(Table::footprint(2, rigs).expect("fp"));
            let mut t2 = Table::new(&b2.arena(), 2, rigs, 1).expect("t2");
            let h = t2.spawn(rigs, 0, 2, ORIGIN, 0.0).expect("spawn");
            let rad = angle_deg.to_radians();
            let (sx, sz) = (rad.sin() * 1.2, rad.cos() * 1.2);
            let mut pos = ORIGIN;
            for _ in 0..120 {
                pos = pos.moved([(sx * f64::from(dt)) as f32, 0.0, (sz * f64::from(dt)) as f32]).expect("step");
                t2.place(h, pos).expect("place");
                t2.pump(rigs, dt, ORIGIN, None).expect("pump");
            }
            let turn = mob_turn(&t2, rigs, h);
            let err_deg = wrapped(turn - rad).abs().to_degrees();
            assert!(
                err_deg < 0.5,
                "angle={angle_deg}: turn {:.2} deg missed target (err {err_deg:.2})",
                turn.to_degrees()
            );
            let (phase_before, blend) = mob_phase_and_speed(&t2, rigs, h);
            assert!((blend - 2.0 * BLEND_SPEED).abs() < 1e-2, "angle={angle_deg}: blend {blend} did not walk");
            pos = pos.moved([(sx * f64::from(dt)) as f32, 0.0, (sz * f64::from(dt)) as f32]).expect("step2");
            t2.place(h, pos).expect("place2");
            t2.pump(rigs, dt, ORIGIN, None).expect("pump2");
            let (phase_after, _) = mob_phase_and_speed(&t2, rigs, h);
            let expected_step = 1.2 * f64::from(dt) / STRIDE * TAU;
            assert!(
                phase_wrap_err(phase_after, (phase_before + expected_step).rem_euclid(TAU), TAU) < 1e-3,
                "angle={angle_deg}: gait did not advance along turned legs"
            );
            let chest_rot = palette_bone_rot(t2.palette_row(0), 3);
            let leftover = (turn - lower_body_unwind(turn, 60.0_f64.to_radians())).to_degrees();
            let want_chest = mul_mm(&rot_y(leftover), &base_chest_rot);
            let chest_err = rot_angle_deg(&chest_rot, &want_chest);
            assert!(
                chest_err < 0.05,
                "angle={angle_deg}: chest drifted {chest_err:.4} deg from expected leftover {leftover:.2}"
            );
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn check_across_back_and_stand_turn(rigs: &Rigs<'_>) {
        let dt = 1.0 / 60.0_f32;
        // 1. Setting off from standing (w < 0.1, |u| >= 1.0) turns faster than walking (up to MOB_TURN_STAND_RATE)
        //    but never past MOB_TURN_STAND_RATE * dt; while walking (w >= 0.1), rate-limited at MOB_TURN_WALK_RATE.
        // Fault: stand turn instant (jump > 24 deg/frame), stand turn capped at walk rate, or walk rate bypassed.
        {
            let mut block = OwnedBlock::new(Table::footprint(2, rigs).expect("fp"));
            let mut table = Table::new(&block.arena(), 2, rigs, 1).expect("t");
            let h = table.spawn(rigs, 0, 4, ORIGIN, 0.0).expect("s");
            table.pump(rigs, dt, ORIGIN, None).expect("stand");
            // Push sideways-back (105 deg) at 3.0 m/s: while legs start at 0 deg, drawn_way · leg_hat <= 0 so w stays
            // 0 (< 0.1) as |u| crosses 1.0 m/s, firing MOB_TURN_STAND_RATE (24 deg/frame), faster than
            // MOB_TURN_WALK_RATE (9 deg/frame) and never instant.
            let mut pos = ORIGIN;
            let mut prev = mob_turn(&table, rigs, h);
            let mut max_step_deg = 0.0_f64;
            let (s105, c105) = 105.0_f64.to_radians().sin_cos();
            for _ in 0..8 {
                pos = pos
                    .moved([(3.0 * s105 * f64::from(dt)) as f32, 0.0, (3.0 * c105 * f64::from(dt)) as f32])
                    .expect("mv");
                table.place(h, pos).expect("p");
                table.pump(rigs, dt, ORIGIN, None).expect("pump");
                let cur = mob_turn(&table, rigs, h);
                max_step_deg = max_step_deg.max(wrapped(cur - prev).abs().to_degrees());
                prev = cur;
            }
            let walk_step_deg = MOB_TURN_WALK_RATE.to_degrees() * f64::from(dt);
            let stand_step_deg = MOB_TURN_STAND_RATE.to_degrees() * f64::from(dt);
            assert!(
                max_step_deg > walk_step_deg + 5.0 && max_step_deg <= stand_step_deg + 1e-4,
                "stand turn step {max_step_deg:.2} deg outside ({:.2}, {:.2}]",
                walk_step_deg + 5.0,
                stand_step_deg
            );

            // Walk straight ahead to full w == 1.0, then switch 90 deg sideways and verify walking rate cap holds.
            let mut b2 = OwnedBlock::new(Table::footprint(2, rigs).expect("fp"));
            let mut t2 = Table::new(&b2.arena(), 2, rigs, 1).expect("t2");
            let h2 = t2.spawn(rigs, 0, 5, ORIGIN, 0.0).expect("s2");
            let mut p2 = ORIGIN;
            for _ in 0..30 {
                p2 = p2.moved([0.0, 0.0, (1.5 * f64::from(dt)) as f32]).expect("fwd");
                t2.place(h2, p2).expect("p");
                t2.pump(rigs, dt, ORIGIN, None).expect("pump");
            }
            let mut prev_w = mob_turn(&t2, rigs, h2);
            for _ in 0..30 {
                p2 = p2.moved([(1.5 * f64::from(dt)) as f32, 0.0, 0.0]).expect("side");
                t2.place(h2, p2).expect("p");
                t2.pump(rigs, dt, ORIGIN, None).expect("pump");
                let cur = mob_turn(&t2, rigs, h2);
                assert!(
                    wrapped(cur - prev_w).abs() <= MOB_TURN_WALK_RATE * f64::from(dt) + 1e-6,
                    "walking turn exceeded rate cap"
                );
                prev_w = cur;
            }
        }
    }

    fn world_bone_rots(table: &Table<'_>) -> (f64, [Mat3; 3]) {
        let yaw = f64::from(table.placements()[0].yaw);
        let world_yaw = rot_y(yaw.to_degrees());
        let row = table.palette_row(0);
        let rots = [0, 3, 4].map(|bone| mul_mm(&world_yaw, &palette_bone_rot(row, bone)));
        (yaw, rots)
    }

    fn assert_b5_step(label: &str, max_rate_deg: f64, prev: (f64, [Mat3; 3]), cur: (f64, [Mat3; 3])) {
        let d_facing = wrapped(cur.0 - prev.0).abs().to_degrees();
        let leg_deg = rot_angle_deg(&prev.1[0], &cur.1[0]);
        let chest_deg = rot_angle_deg(&prev.1[1], &cur.1[1]);
        let head_deg = rot_angle_deg(&prev.1[2], &cur.1[2]);
        assert!(leg_deg <= max_rate_deg + 1e-2, "{label}: legs jumped {leg_deg:.2} deg > {max_rate_deg:.2}");
        assert!(
            chest_deg <= max_rate_deg + d_facing + 1e-2,
            "{label}: chest jumped {chest_deg:.2} deg > {:.2}",
            max_rate_deg + d_facing
        );
        assert!(
            head_deg <= max_rate_deg + d_facing + 1e-2,
            "{label}: head jumped {head_deg:.2} deg > {:.2}",
            max_rate_deg + d_facing
        );
    }

    #[allow(clippy::cast_possible_truncation)]
    fn check_b5_no_jumps(rigs: &Rigs<'_>) {
        let dt = 1.0 / 60.0_f32;
        let max_rate_deg = MOB_TURN_STAND_RATE.to_degrees() * f64::from(dt);

        // Point 1: +179 -> -179 deg moves legs, chest, and head smoothly (red on 5dcb14419: 120 deg chest/head jump).
        {
            let mut block = OwnedBlock::new(Table::footprint(2, rigs).expect("fp"));
            let mut table = Table::new(&block.arena(), 2, rigs, 1).expect("t");
            let h = table.spawn(rigs, 0, 11, ORIGIN, 0.0).expect("s");
            let mut pos = ORIGIN;
            let mut prev = None;
            for frame in 0..160 {
                let rad = (if frame < 80 { 179.0_f64 } else { -179.0 }).to_radians();
                let step = [(rad.sin() * 1.5 * f64::from(dt)) as f32, 0.0, (rad.cos() * 1.5 * f64::from(dt)) as f32];
                pos = pos.moved(step).expect("mv");
                table.place(h, pos).expect("p");
                table.pump(rigs, dt, ORIGIN, None).expect("pump");
                let cur = world_bone_rots(&table);
                if let Some(p) = prev {
                    assert_b5_step("B5 point 1 (+179 -> -179)", max_rate_deg, p, cur);
                }
                if frame >= 80 {
                    assert!(mob_turn(&table, rigs, h).abs().to_degrees() > 165.0, "swung through front across back");
                }
                prev = Some(cur);
            }
            assert!((mob_turn(&table, rigs, h).to_degrees() + 179.0).abs() < 1.0, "did not reach -179 deg");
        }

        // Point 2: backward oscillation across 180 deg at 0.62, 0.80, 1.05 m/s (red on 5dcb14419: 146 deg flip).
        for speed in [0.62_f64, 0.80, 1.05] {
            let mut block = OwnedBlock::new(Table::footprint(2, rigs).expect("fp"));
            let mut table = Table::new(&block.arena(), 2, rigs, 1).expect("t");
            let h = table.spawn(rigs, 0, 12, ORIGIN, 0.0).expect("s");
            let mut pos = ORIGIN;
            let mut prev = None;
            for frame in 0..180 {
                let rad = (if (frame / 20) % 2 == 0 { 179.0_f64 } else { -179.0 }).to_radians();
                let d = speed * f64::from(dt);
                let step = [(rad.sin() * d) as f32, 0.0, (rad.cos() * d) as f32];
                pos = pos.moved(step).expect("mv");
                table.place(h, pos).expect("p");
                table.pump(rigs, dt, ORIGIN, None).expect("pump");
                let cur = world_bone_rots(&table);
                if let Some(p) = prev {
                    assert_b5_step("B5 point 2 (backward osc)", max_rate_deg, p, cur);
                }
                prev = Some(cur);
            }
        }

        // Point 3: 90 deg facing jump while walking straight (red on 5dcb14419: 85 deg leg jump and gait drop).
        {
            let mut block = OwnedBlock::new(Table::footprint(2, rigs).expect("fp"));
            let mut table = Table::new(&block.arena(), 2, rigs, 1).expect("t");
            let h = table.spawn(rigs, 0, 13, ORIGIN, 0.0).expect("s");
            let mut pos = ORIGIN;
            let mut prev = None;
            for frame in 0..120 {
                if frame == 60 {
                    table.set_motion(h, Motion::walking(0.0, FRAC_PI_2, false).expect("m")).expect("set");
                }
                let (phase_before, _) = mob_phase_and_speed(&table, rigs, h);
                pos = pos.moved([0.0, 0.0, (1.5 * f64::from(dt)) as f32]).expect("mv");
                table.place(h, pos).expect("p");
                table.pump(rigs, dt, ORIGIN, None).expect("pump");
                let cur = world_bone_rots(&table);
                if let Some(p) = prev {
                    assert_b5_step("B5 point 3 (90 deg facing jump)", max_rate_deg, p, cur);
                    if frame == 60 {
                        let leg_jump = rot_angle_deg(&p.1[0], &cur.1[0]);
                        assert!(leg_jump < 1e-2, "legs moved {leg_jump:.3} deg on facing jump while walking straight");
                        let (phase_after, _) = mob_phase_and_speed(&table, rigs, h);
                        let want = 1.5 * f64::from(dt) / STRIDE * TAU;
                        assert!(
                            phase_wrap_err(phase_after, (phase_before + want).rem_euclid(TAU), TAU) < 1e-3,
                            "facing jump shortened straight-walk stride"
                        );
                    }
                }
                prev = Some(cur);
            }
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn check_no_entry_shoves_and_far(rigs: &Rigs<'_>) {
        let dt = 1.0 / 60.0_f32;
        // 3. Figure without `lower_body` (kind 1) stays at 0 turn and follows drawn-way length (Rule A)
        // on sideways pushes (fails on 2b70cafe8, which held 0 gait); alternating shoves cancel in u.
        // Fault: turning a figure without lowerBody, gliding sideways on still legs, or turning on alternating shoves.
        {
            let mut block = OwnedBlock::new(Table::footprint(4, rigs).expect("fp"));
            let mut table = Table::new(&block.arena(), 4, rigs, 1).expect("t");
            let h_no = table.spawn(rigs, 1, 6, ORIGIN, 0.0).expect("no");
            let h_shove = table.spawn(rigs, 0, 7, ORIGIN, 0.0).expect("shove");
            let mut p_no = ORIGIN;
            let mut expected_dist = 0.0_f64;
            let side_dx = (1.2 * f64::from(dt)) as f32;
            for step in 0..60 {
                p_no = p_no.moved([side_dx, 0.0, 0.0]).expect("side");
                expected_dist += f64::from(side_dx);
                table.place(h_no, p_no).expect("p");
                let sx = if step % 2 == 0 { 0.015_f32 } else { -0.015_f32 };
                table.place(h_shove, ORIGIN.moved([sx, 0.0, 0.0]).expect("sh")).expect("psh");
                table.pump(rigs, dt, ORIGIN, None).expect("pump");
                assert_eq!(mob_turn(&table, rigs, h_no), 0.0, "figure without lower_body must not turn");
                let (phase_no, blend_no) = mob_phase_and_speed(&table, rigs, h_no);
                let want_phase = (expected_dist / STRIDE * TAU).rem_euclid(TAU);
                assert!(
                    phase_wrap_err(phase_no, want_phase, TAU) < 1e-4,
                    "figure without lower_body must advance gait by drawn-way length on sideways push: \
                     got {phase_no:.5}, want {want_phase:.5}"
                );
                assert!(blend_no > 0.0, "figure without lower_body must lift walk blend on sideways push: {blend_no}");
                assert_eq!(mob_turn(&table, rigs, h_shove), 0.0, "alternating shoves must cancel in u");
            }
            let (_, end_blend) = mob_phase_and_speed(&table, rigs, h_no);
            assert!(
                end_blend >= BLEND_SPEED,
                "sustained sideways push on figure without lower_body must reach full walk: {end_blend}"
            );
        }

        // 4. Far zombie (`every = 2, 3`) walking sideways advances turn/gait/blend every pump with 0 posed-frame drift.
        // Fault: pass 1 skipping lower_body_turn on held far pumps.
        for every in [2_u32, 3] {
            let rigs_far = (*rigs).with_far_pose(ActorPoseRate { far_from_m: 10, every });
            let mut fb = OwnedBlock::new(Table::footprint(2, &rigs_far).expect("fp"));
            let mut rb = OwnedBlock::new(Table::footprint(2, rigs).expect("fp"));
            let mut ft = Table::new(&fb.arena(), 2, &rigs_far, 1).expect("ft");
            let mut rt = Table::new(&rb.arena(), 2, rigs, 1).expect("rt");
            let mut pos = ORIGIN.moved([0.0, 0.0, 30.0]).expect("far");
            let hf = ft.spawn(&rigs_far, 0, 8, pos, 0.0).expect("hf");
            let hr = rt.spawn(rigs, 0, 8, pos, 0.0).expect("hr");
            let mut saw_held = false;
            for _ in 0..45 {
                pos = pos.moved([(1.2 * f64::from(dt)) as f32, 0.0, 0.0]).expect("mv");
                ft.place(hf, pos).expect("pf");
                rt.place(hr, pos).expect("pr");
                ft.pump(&rigs_far, dt, ORIGIN, None).expect("f");
                rt.pump(rigs, dt, ORIGIN, None).expect("r");
                if ft.posed() > 0 {
                    assert_eq!(ft.input_of(&rigs_far, hf), rt.input_of(rigs, hr));
                    assert_eq!(ft.palette_row(0), rt.palette_row(0));
                } else {
                    saw_held = true;
                }
            }
            assert!(saw_held, "every={every} must hold off-phase far poses");
            assert!(mob_turn(&ft, &rigs_far, hf).to_degrees() > 80.0, "far zombie must turn sideways");
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn check_far_held_yaw_stays_fixed(rigs: &Rigs<'_>) {
        let dt = 1.0 / 60.0_f32;
        let rigs_far = (*rigs).with_far_pose(ActorPoseRate { far_from_m: 10, every: 3 });
        let mut fb = OwnedBlock::new(Table::footprint(2, &rigs_far).expect("fp"));
        let mut ft = Table::new(&fb.arena(), 2, &rigs_far, 1).expect("ft");
        let mut pos = ORIGIN.moved([0.0, 0.0, 30.0]).expect("far");
        let hf = ft.spawn(&rigs_far, 0, 14, pos, 0.0).expect("hf");
        for frame in 0..45 {
            pos = pos.moved([(1.2 * f64::from(dt)) as f32, 0.0, 0.0]).expect("mv");
            ft.place(hf, pos).expect("pf");
            ft.pump(&rigs_far, dt, ORIGIN, None).expect("pump");
            if frame >= 30 && ft.posed() > 0 {
                break;
            }
        }
        assert_eq!(ft.posed(), 1, "expected fresh pose before held facing turn");
        assert!(mob_turn(&ft, &rigs_far, hf).to_degrees() > 80.0, "legs must be turned sideways");
        let hips_before = world_bone_rots(&ft).1[0];
        let yaw_before = ft.placements()[0].yaw;

        // Fault: placing a held far pose with live facing swings turned legs 90 deg in world space.
        ft.set_motion(hf, Motion::walking(0.0, FRAC_PI_2, false).expect("m")).expect("set");
        for _ in 0..2 {
            pos = pos.moved([(1.2 * f64::from(dt)) as f32, 0.0, 0.0]).expect("mv");
            ft.place(hf, pos).expect("pf");
            ft.pump(&rigs_far, dt, ORIGIN, None).expect("pump held");
            assert_eq!(ft.posed(), 0, "expected held frame");
            assert_eq!(ft.placements()[0].offset, ORIGIN.to(&pos), "held far actor must keep updating position");
            assert_eq!(ft.placements()[0].yaw.to_bits(), yaw_before.to_bits(), "held yaw must match held pose");
            let hips_held = world_bone_rots(&ft).1[0];
            assert!(
                rot_angle_deg(&hips_before, &hips_held) < 1e-6,
                "far held hips swung {:.3} deg on facing turn",
                rot_angle_deg(&hips_before, &hips_held)
            );
        }

        pos = pos.moved([(1.2 * f64::from(dt)) as f32, 0.0, 0.0]).expect("mv");
        ft.place(hf, pos).expect("pf");
        ft.pump(&rigs_far, dt, ORIGIN, None).expect("pump posed");
        assert_eq!(ft.posed(), 1, "expected fresh pose on schedule");
        assert_eq!(ft.placements()[0].yaw.to_bits(), FRAC_PI_2.to_bits(), "fresh pose must take new facing");
        let hips_after = world_bone_rots(&ft).1[0];
        assert!(
            rot_angle_deg(&hips_before, &hips_after) < 1.0,
            "freshly posed far hips drifted {:.3} deg from +X",
            rot_angle_deg(&hips_before, &hips_after)
        );

        // A figure without `lower_body` (kind 1) keeps taking the new facing on held frames to the bit.
        let mut nb = OwnedBlock::new(Table::footprint(2, &rigs_far).expect("fp"));
        let mut nt = Table::new(&nb.arena(), 2, &rigs_far, 1).expect("nt");
        let far_no = ORIGIN.moved([0.0, 0.0, 30.0]).expect("far");
        let hn = nt.spawn(&rigs_far, 1, 15, far_no, 0.0).expect("hn");
        nt.pump(&rigs_far, dt, ORIGIN, None).expect("pose no_lower");
        assert_eq!(nt.posed(), 1);
        nt.set_motion(hn, Motion::walking(0.0, FRAC_PI_2, false).expect("m")).expect("set no_lower");
        nt.pump(&rigs_far, dt, ORIGIN, None).expect("held no_lower");
        assert_eq!(nt.posed(), 0, "expected held frame for figure without lower_body");
        assert_eq!(
            nt.placements()[0].yaw.to_bits(),
            FRAC_PI_2.to_bits(),
            "figure without lower_body must keep using live facing on held frames"
        );
    }

    #[test]
    fn mob_lower_body_turn_and_spine_unwind() {
        let mut block = OwnedBlock::new(64 * 1024);
        let arena = block.arena();
        let kinds = arena
            .collect(
                [
                    synthetic_turning_mob_kind(&arena, "turning", true),
                    synthetic_turning_mob_kind(&arena, "no_lower", false),
                ]
                .into_iter(),
                Ok::<_, Full>,
            )
            .expect("kinds");
        let rigs = Rigs::from_kinds(kinds);
        check_turn_angles_and_chest_aim(&rigs);
        check_across_back_and_stand_turn(&rigs);
        check_b5_no_jumps(&rigs);
        check_no_entry_shoves_and_far(&rigs);
        check_far_held_yaw_stays_fixed(&rigs);
    }
}
