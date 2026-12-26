//! The live actors: a fixed number of slots keyed by generational handle (D-JVZKFAZKHJMQBQBJ),
//! placed in the session block, each actor a figure of a loaded kind. A pump advances every
//! actor's clocks and position, composes it, and writes the frame's view: one palette row and one
//! camera-relative placement per actor, grouped by kind and by the level of its mesh its distance gives,
//! so that a client draws each occupied pair with one instanced call. Nothing here allocates.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use super::arena::{Arena, Full};
use super::compose::{
    Action, ActorInput, CommonInput, DollInput, FigureInput, MobInput, Scratch, advance_stance_weight,
    attack_clip_time, target_stance_weight,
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
/// its distance from the camera picks (`Rigs::level_at`): each (kind, level) pair is one instanced draw.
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

#[derive(Clone, Copy)]
struct Slot {
    generation: u32,
    actor: Option<Actor>,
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

impl FigureState {
    fn of(figure: &Figure<'_>) -> Self {
        match figure {
            Figure::Mob { .. } => Self::Mob(MobState::default()),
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
        let common = CommonInput {
            id: Some(self.seed),
            seed: f64::from(self.seed),
            speed: self.motion.speed(),
            idle_time: Some(self.idle_time),
        };
        ActorInput { common, figure }
    }

    /// Advances the clocks by `dt` seconds, and the position by the velocity unless it is `placed` each pump by the
    /// one who knows better, as the first person's own row is.
    #[allow(clippy::cast_possible_truncation)] // a step of one frame, in metres
    fn advance(&mut self, kind: &Kind<'_>, dt: f64, placed: bool) {
        let travelled = self.motion.speed() * dt;
        let step = self.motion.velocity.map(|speed| (f64::from(speed) * dt) as f32);
        // A step the position cannot take, past the world's edge or longer than one move may be,
        // leaves the actor where it stands.
        if let Some(moved) = self.position.moved(step).filter(|_| !placed) {
            self.position = moved;
        }
        self.idle_time += dt;
        match (&kind.figure, &mut self.figure) {
            (Figure::Mob { humanoid, stride_metres, gait_period }, FigureState::Mob(mob)) => {
                mob.gait_phase = (mob.gait_phase + travelled / stride_metres * TAU) % gait_period;
                mob.advance(humanoid, self.motion.chasing, dt);
            }
            (Figure::Doll(doll), FigureState::Doll(state)) => state.advance(doll, self.motion, travelled, dt),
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
            figure: FigureState::of(&rigs.kinds[kind].figure),
            wielded: 0,
            light: MorkActorLight::slotless(),
            level: 0,
            phase: None,
            far: false,
            held: false,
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
        if let FigureState::Doll(doll) = &mut actor.figure {
            doll.body_heading = actor.motion.body_heading.map(f64::from);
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
    /// posed in the others, its placement and clocks following every pump. Each takes its pump, a phase, on entering
    /// the far actors: the least held by them, the lowest of those, so that while the phases stay balanced the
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
        let seen_from = match first_person {
            Some(FirstPerson { actor, eye }) => {
                self.actor(actor)?;
                Some((actor.slot as usize, eye))
            }
            None => None,
        };
        for (slot, entry) in self.slots.iter_mut().enumerate() {
            let Some(actor) = entry.actor.as_mut() else { continue };
            let eye = seen_from.filter(|(at, _)| *at == slot).map(|(_, eye)| eye);
            if let Some(eye) = eye {
                (actor.motion.heading, actor.motion.pitch) = (eye.yaw, eye.pitch);
            }
            actor.advance(&rigs.kinds[actor.kind], dt, eye.is_some());
            if let Some(stand) = stand.as_mut() {
                stand(MorkActorHandle { slot: slot as u32, generation: entry.generation }, &mut actor.position);
            }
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
        }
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
            for (slot, entry) in self.slots.iter_mut().enumerate() {
                let generation = entry.generation;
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
                if actor.held && actor.phase != Some(self.schedule) {
                    palette.copy_from_slice(pose);
                } else {
                    kind.figure.compose(&actor.input(kind), &mut self.scratch, xforms);
                    if let (Some(eye), Figure::Doll(doll)) = (seen, &kind.figure) {
                        let [x, _, z] = doll.posed_eye(xforms);
                        doll.hide_for_first_person(xforms);
                        let (sin, cos) = f64::from(actor.body_heading()).sin_cos();
                        // The posed eye turned into the world as the renderer turns the row (`MorkPlacement::yaw`).
                        let (eye_x, eye_z) = (cos * x + sin * z, cos * z - sin * x);
                        let [to_x, _, to_z] = camera.to(&eye.position);
                        offset[0] = to_x - eye_x as f32;
                        offset[2] = to_z - eye_z as f32;
                    }
                    write_bone_palette(palette, xforms);
                    actor.held = actor.phase.is_some();
                    if actor.held {
                        pose.copy_from_slice(palette);
                    }
                    posed += 1;
                }
                if seen.is_none() {
                    offset[1] += actor.render_y_offset;
                }
                self.placements[row] = MorkPlacement { offset, yaw: actor.body_heading() };
                self.handles[row] = MorkActorHandle { slot: slot as u32, generation };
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
fn write_bone_palette(palette: &mut [f32], xforms: &[BoneXform]) {
    for (out, BoneXform { r, t }) in palette.as_chunks_mut::<FLOATS_PER_BONE>().0.iter_mut().zip(xforms.iter()) {
        for axis in 0..3 {
            for column in 0..3 {
                out[axis * 4 + column] = r[axis * 3 + column] as f32;
            }
            out[axis * 4 + 3] = t[axis] as f32;
        }
    }
}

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
