//! The live actors: a fixed number of slots keyed by generational handle (D-JVZKFAZKHJMQBQBJ),
//! placed in the session block, each actor a humanoid of a loaded kind. A pump advances every
//! actor's clocks and position, composes it, and writes the frame's view: one palette row and one
//! camera-relative placement per actor, grouped by kind so that a client draws each kind with one
//! instanced call. Nothing here allocates.

use std::f64::consts::{PI, TAU};

use super::arena::{Arena, Full};
use super::compose::{ActorInput, Scratch, advance_stance_weight, attack_clip_time, target_stance_weight};
use super::glb::MorkActorVertex;
use super::pose::BoneXform;
use super::position::MorkPosition;
use super::rigs::{Figure, Kind, Rigs};

/// Names an actor. Generation 0 never names one, so a zeroed handle is a null handle.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkActorHandle {
    pub slot: u32,
    pub generation: u32,
}

/// How an actor moves: it walks at `speed` along `heading`. Rust-only: the C API takes its fields
/// as arguments, as a `bool` never comes in from C.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Locomotion {
    /// Metres per second; 0 stands.
    pub speed: f32,
    /// Radians about +y from +z toward +x; the actor faces this way.
    pub heading: f32,
    /// Holds the aggravated stance.
    pub chasing: bool,
}

/// Where an actor's palette row is drawn: its origin in metres from the camera, and its heading.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkPlacement {
    pub offset: [f32; 3],
    pub yaw: f32,
}

/// The palette rows of one kind.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkKindRange {
    pub first_row: u32,
    pub rows: u32,
}

/// The pumped frame, borrowed until the next pump. Row `r` is the actor `handles[r]`, placed by
/// `placements[r]`, posed by `palette[r * row_floats ..]`: per bone, in body order, a row-major 3x4 rigid
/// transform from rest to posed in the actor's frame (r0 r1 r2 tx, r3 r4 r5 ty, r6 r7 r8 tz).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MorkActorsView {
    pub pumps: u64,
    pub rows: u32,
    pub row_floats: u32,
    pub palette: *const f32,
    pub placements: *const MorkPlacement,
    pub handles: *const MorkActorHandle,
    pub kind_count: u32,
    /// Indexed by kind.
    pub kinds: *const MorkKindRange,
}

/// A loaded kind's static mesh, valid while the content is held.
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
    speed: f64,
    heading: f64,
    chasing: bool,
    gait_phase: f64,
    idle_time: f64,
    stance_weight: f64,
    attack: Option<Attack>,
    flinch_time: Option<f64>,
    head_yaw: f64,
    head_target: f64,
}

#[derive(Clone, Copy)]
struct Slot {
    generation: u32,
    actor: Option<Actor>,
}

/// `angle` wrapped into [-PI, PI).
fn wrapped(angle: f64) -> f64 {
    (angle + PI).rem_euclid(TAU) - PI
}

impl Actor {
    fn input(&self, kind: &Kind<'_>) -> ActorInput {
        let mut input = ActorInput {
            id: Some(self.seed),
            seed: f64::from(self.seed),
            gait_phase: self.gait_phase,
            speed: self.speed,
            chasing: self.chasing,
            idle_time: Some(self.idle_time),
            stance_weight: Some(self.stance_weight),
            hit_flinch_time: self.flinch_time,
            head_yaw: self.head_yaw,
            ..ActorInput::default()
        };
        if let Some(attack) = &self.attack {
            input.attack_windup = 0f64.max(attack.windup_seconds - attack.elapsed);
            input.attack_windup_seconds = attack.windup_seconds;
            if let Figure::Mob { humanoid, .. } = &kind.figure {
                // The cooldown fields carry the attack past its wind-up, as a persisted cooldown does in skelly.
                let cooldown = attack.windup_seconds + humanoid.attack.duration;
                input.attack_cooldown = Some(cooldown);
                input.attack_wait = Some(cooldown - attack.elapsed);
            }
        }
        input
    }

    #[allow(clippy::cast_possible_truncation)] // a step of one frame, in metres
    fn advance(&mut self, kind: &Kind<'_>, dt: f64) {
        let travelled = self.speed * dt;
        let step = [(self.heading.sin() * travelled) as f32, 0.0, (self.heading.cos() * travelled) as f32];
        // A step the position cannot take, past the world's edge or longer than one move may be,
        // leaves the actor where it stands.
        if let Some(moved) = self.position.moved(step) {
            self.position = moved;
        }
        self.idle_time += dt;
        let Figure::Mob { humanoid, stride_metres, gait_period } = &kind.figure else {
            // A doll stands in its idle (`Doll::compose_pose`) until its own layers exist: a mob's attack and
            // flinch are dropped, and its head target is kept but never turned toward (B-TMKXP2T44GQ4IJ27).
            self.attack = None;
            self.flinch_time = None;
            return;
        };
        self.gait_phase = (self.gait_phase + travelled / stride_metres * TAU) % gait_period;
        if let Some(attack) = &mut self.attack {
            attack.elapsed += dt;
        }
        if self.attack.is_some() && attack_clip_time(&self.input(kind), &humanoid.attack).is_none() {
            self.attack = None;
        }
        self.flinch_time = self.flinch_time.map(|t| t + dt).filter(|&t| t <= humanoid.flinch.duration);
        let look = humanoid.body.look;
        let target = wrapped(self.head_target).clamp(-look.yaw_limit, look.yaw_limit);
        let turn = look.turn_rate * dt;
        self.head_yaw += (target - self.head_yaw).clamp(-turn, turn);
        let input = self.input(kind);
        let stance_target = target_stance_weight(&input, &humanoid.attack);
        self.stance_weight = advance_stance_weight(self.stance_weight, stance_target, dt);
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
    rows: usize,
    row_floats: usize,
    palette: &'a mut [f32],
    placements: &'a mut [MorkPlacement],
    handles: &'a mut [MorkActorHandle],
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
            rows: 0,
            row_floats,
            palette: arena.slice(rows * row_floats, 0.0)?,
            placements: arena.slice(rows, MorkPlacement::default())?,
            handles: arena.slice(rows, MorkActorHandle::default())?,
            ranges: arena.slice(rigs.kinds.len(), MorkKindRange::default())?,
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
            speed: 0.0,
            heading: f64::from(heading),
            chasing: false,
            gait_phase: 0.0,
            idle_time: 0.0,
            stance_weight: 0.0,
            attack: None,
            flinch_time: None,
            head_yaw: 0.0,
            head_target: 0.0,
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
        self.actor_mut(handle)?;
        let slot = &mut self.slots[handle.slot as usize];
        slot.actor = None;
        slot.generation = next_generation(slot.generation);
        self.free[self.free_count] = handle.slot;
        self.free_count += 1;
        Ok(())
    }

    pub fn set_locomotion(&mut self, handle: MorkActorHandle, locomotion: Locomotion) -> Result<(), ActorError> {
        if !(locomotion.speed.is_finite() && locomotion.speed >= 0.0 && locomotion.heading.is_finite()) {
            return Err(ActorError::BadArgument);
        }
        let actor = self.actor_mut(handle)?;
        actor.speed = f64::from(locomotion.speed);
        actor.heading = f64::from(locomotion.heading);
        actor.chasing = locomotion.chasing;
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

    /// Starts an attack that hits after `windup_seconds`, or at its clip's `hit_at` when that is
    /// sooner (`compose::attack_clip_time`); one already under way starts over.
    /// A doll ignores it until its own layers exist (slice/avatar tasks 3 to 6; B-TMKXP2T44GQ4IJ27).
    pub fn start_attack(&mut self, handle: MorkActorHandle, windup_seconds: f32) -> Result<(), ActorError> {
        if !(0.0..=MORK_MAX_WINDUP_SECONDS).contains(&windup_seconds) {
            return Err(ActorError::BadArgument);
        }
        self.actor_mut(handle)?.attack = Some(Attack { windup_seconds: f64::from(windup_seconds), elapsed: 0.0 });
        Ok(())
    }

    /// Starts a flinch.
    /// A doll ignores it until its own layers exist (slice/avatar tasks 3 to 6; B-TMKXP2T44GQ4IJ27).
    pub fn start_flinch(&mut self, handle: MorkActorHandle) -> Result<(), ActorError> {
        self.actor_mut(handle)?.flinch_time = Some(0.0);
        Ok(())
    }

    /// Where the head should turn, in radians from the heading; it turns there at the body's rate, as far as
    /// the body allows.
    /// A doll ignores it until its own layers exist (slice/avatar tasks 3 to 6; B-TMKXP2T44GQ4IJ27).
    pub fn set_head_yaw(&mut self, handle: MorkActorHandle, radians: f32) -> Result<(), ActorError> {
        if !radians.is_finite() {
            return Err(ActorError::BadArgument);
        }
        self.actor_mut(handle)?.head_target = f64::from(radians);
        Ok(())
    }

    /// What compose is given for the actor in the next pump with no time passing.
    pub fn input_of(&self, rigs: &Rigs<'_>, handle: MorkActorHandle) -> Result<ActorInput, ActorError> {
        let actor = self.actor(handle)?;
        Ok(actor.input(&rigs.kinds[actor.kind]))
    }

    /// Advances every actor by `dt` seconds, composes it, and writes the view relative to `camera`.
    #[allow(clippy::cast_possible_truncation)] // rows and slots are below the capacity, a u32
    pub fn pump(&mut self, rigs: &Rigs<'_>, dt: f32, camera: MorkPosition) -> Result<(), ActorError> {
        if !(dt.is_finite() && dt >= 0.0 && camera.is_valid()) {
            return Err(ActorError::BadArgument);
        }
        let dt = f64::from(dt);
        for actor in self.slots.iter_mut().filter_map(|slot| slot.actor.as_mut()) {
            actor.advance(&rigs.kinds[actor.kind], dt);
        }
        let mut row = 0;
        for (index, kind) in rigs.kinds.iter().enumerate() {
            let first_row = row;
            let xforms = &mut self.xforms[..kind.figure.body().bones.len()];
            for (slot, entry) in self.slots.iter().enumerate() {
                let Some(actor) = entry.actor.as_ref().filter(|actor| actor.kind == index) else { continue };
                kind.figure.compose(&actor.input(kind), &mut self.scratch, xforms);
                let palette = &mut self.palette[row * self.row_floats..][..xforms.len() * FLOATS_PER_BONE];
                for (out, BoneXform { r, t }) in
                    palette.as_chunks_mut::<FLOATS_PER_BONE>().0.iter_mut().zip(xforms.iter())
                {
                    for axis in 0..3 {
                        for column in 0..3 {
                            out[axis * 4 + column] = r[axis * 3 + column] as f32;
                        }
                        out[axis * 4 + 3] = t[axis] as f32;
                    }
                }
                self.placements[row] = MorkPlacement { offset: camera.to(&actor.position), yaw: actor.heading as f32 };
                self.handles[row] = MorkActorHandle { slot: slot as u32, generation: entry.generation };
                row += 1;
            }
            self.ranges[index] = MorkKindRange { first_row: first_row as u32, rows: (row - first_row) as u32 };
        }
        self.rows = row;
        self.pumps += 1;
        Ok(())
    }

    #[allow(clippy::cast_possible_truncation)] // below the capacity, a u32
    pub fn view(&self) -> MorkActorsView {
        MorkActorsView {
            pumps: self.pumps,
            rows: self.rows as u32,
            row_floats: self.row_floats as u32,
            palette: self.palette.as_ptr(),
            placements: self.placements.as_ptr(),
            handles: self.handles.as_ptr(),
            kind_count: self.ranges.len() as u32,
            kinds: self.ranges.as_ptr(),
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

    pub fn kind_ranges(&self) -> &[MorkKindRange] {
        self.ranges
    }

    pub fn rows(&self) -> usize {
        self.rows
    }
}

impl Kind<'_> {
    #[allow(clippy::cast_possible_truncation)] // a loaded mesh's counts fit u32
    pub fn mesh_view(&self) -> MorkActorMesh {
        MorkActorMesh {
            vertices: self.mesh.vertices.as_ptr(),
            vertex_count: self.mesh.vertices.len() as u32,
            indices: self.mesh.indices.as_ptr(),
            index_count: self.mesh.indices.len() as u32,
            bones: self.figure.body().bones.len() as u32,
        }
    }
}
