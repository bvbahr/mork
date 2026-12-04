//! The actor table: a fixed number of slots keyed by generational handle (D-JVZKFAZKHJMQBQBJ), each actor a
//! humanoid of a loaded kind. A pump advances every actor's clocks and position, composes it, and writes the
//! frame's view: one palette row and one camera-relative placement per actor, grouped by kind so that a
//! client draws each kind with one instanced call.

use std::f64::consts::{PI, TAU};
use std::path::Path;

use crate::compose::{ActorInput, Scratch, advance_stance_weight, attack_clip_time, target_stance_weight};
use crate::figure::{Humanoid, LoadError};
use crate::glb::{ActorsVertex, Mesh};
use crate::pose::BoneXform;
use crate::position::ActorsPosition;

/// What a call into the core came to. Expected failures are results, never panics (D-WAITJHUJJGGWCIPM).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorsResult {
    Ok,
    /// A pointer the call needs was null, or the core was already destroyed.
    NullArgument,
    VersionMismatch,
    /// A number out of range or not finite.
    InvalidArgument,
    /// A kind's files are missing or malformed; `actors_last_error` says how.
    LoadFailed,
    TooManyKinds,
    TooManyBones,
    UnknownKind,
    TableFull,
    /// The handle's actor is gone, or the handle never named one.
    StaleHandle,
}

/// Names an actor. Generation 0 never names one, so a zeroed handle is a null handle.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActorsHandle {
    pub slot: u32,
    pub generation: u32,
}

/// How an actor moves: it walks at `speed` along `heading`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ActorsLocomotion {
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
pub struct ActorsPlacement {
    pub offset: [f32; 3],
    pub yaw: f32,
}

/// The palette rows of one kind.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActorsKindRange {
    pub first_row: u32,
    pub rows: u32,
}

/// The pumped frame, borrowed until the next pump. Row `r` is the actor `handles[r]`, placed by
/// `placements[r]`, posed by `palette[r * row_floats ..]`: per bone, in body order, a row-major 3x4 rigid
/// transform from rest to posed in the actor's frame (r0 r1 r2 tx, r3 r4 r5 ty, r6 r7 r8 tz).
#[repr(C)]
pub struct ActorsView {
    pub pumps: u64,
    pub rows: u32,
    pub row_floats: u32,
    pub palette: *const f32,
    pub placements: *const ActorsPlacement,
    pub handles: *const ActorsHandle,
    pub kind_count: u32,
    /// Indexed by kind.
    pub kinds: *const ActorsKindRange,
}

/// A loaded kind's static mesh, valid until the core is destroyed.
#[repr(C)]
pub struct ActorsMeshView {
    pub vertices: *const ActorsVertex,
    pub vertex_count: u32,
    pub indices: *const u32,
    pub index_count: u32,
    pub bones: u32,
}

/// A bone's 3x4 transform in the palette.
pub const ACTORS_FLOATS_PER_BONE: u32 = 12;
const FLOATS_PER_BONE: usize = ACTORS_FLOATS_PER_BONE as usize;
/// Longest wind-up an attack may be given.
pub const ACTORS_MAX_WINDUP_SECONDS: f32 = 10.0;

struct Kind {
    figure: Humanoid,
    scratch: Scratch,
    mesh: Mesh,
    xforms: Vec<BoneXform>,
    stride_metres: f64,
    /// Gait phase over one span of the walk clip; the phase wraps at it, so it never grows coarse.
    gait_period: f64,
}

impl Kind {
    fn load(dir: &Path, name: &str) -> Result<Self, LoadError> {
        let read = |suffix: &str| {
            let path = dir.join(format!("{name}.{suffix}"));
            std::fs::read(&path).map_err(|e| LoadError(format!("{}: {e}", path.display())))
        };
        let text = |suffix: &str| String::from_utf8(read(suffix)?).map_err(|e| LoadError(format!("{name}.{suffix}: {e}")));
        let figure = Humanoid::from_json(&text("body.json")?, &text("clips.json")?)?;
        let mesh = Mesh::from_glb(&read("glb")?)?;
        if mesh.bones != figure.body.names {
            return Err(LoadError(format!("{name}: the mesh's bones differ from the body's")));
        }
        let (Some(stride_metres), Some(cycles)) = (figure.walk.stride_metres, figure.walk.cycles) else {
            return Err(LoadError(format!("{name}: the walk states no strideMetres or cycles")));
        };
        let bones = figure.body.bones.len();
        Ok(Self {
            scratch: Scratch::new(&figure),
            xforms: vec![BoneXform::IDENTITY; bones],
            figure,
            mesh,
            stride_metres,
            gait_period: TAU * cycles,
        })
    }
}

struct Attack {
    windup_seconds: f64,
    elapsed: f64,
}

struct Actor {
    kind: usize,
    seed: u32,
    position: ActorsPosition,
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

struct Slot {
    generation: u32,
    actor: Option<Actor>,
}

pub struct Table {
    kinds: Vec<Kind>,
    max_kinds: usize,
    max_bones: usize,
    slots: Vec<Slot>,
    free: Vec<u32>,
    pumps: u64,
    rows: usize,
    palette: Vec<f32>,
    placements: Vec<ActorsPlacement>,
    handles: Vec<ActorsHandle>,
    ranges: Vec<ActorsKindRange>,
}

/// `angle` wrapped into [-PI, PI).
fn wrapped(angle: f64) -> f64 {
    (angle + PI).rem_euclid(TAU) - PI
}

impl Actor {
    fn input(&self, kind: &Kind) -> ActorInput {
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
            // The cooldown fields carry the attack past its wind-up, as a persisted cooldown does in skelly.
            let cooldown = attack.windup_seconds + kind.figure.attack.duration;
            input.attack_windup = 0f64.max(attack.windup_seconds - attack.elapsed);
            input.attack_windup_seconds = attack.windup_seconds;
            input.attack_cooldown = Some(cooldown);
            input.attack_wait = Some(cooldown - attack.elapsed);
        }
        input
    }

    fn advance(&mut self, kind: &Kind, dt: f64) {
        let travelled = self.speed * dt;
        let step = [(self.heading.sin() * travelled) as f32, 0.0, (self.heading.cos() * travelled) as f32];
        self.position = self.position.moved(step);
        self.gait_phase = (self.gait_phase + travelled / kind.stride_metres * TAU) % kind.gait_period;
        self.idle_time += dt;
        if let Some(attack) = &mut self.attack {
            attack.elapsed += dt;
        }
        if self.attack.is_some() && attack_clip_time(&self.input(kind), &kind.figure.attack).is_none() {
            self.attack = None;
        }
        self.flinch_time = self.flinch_time.map(|t| t + dt).filter(|&t| t <= kind.figure.flinch.duration);
        let look = kind.figure.body.look;
        let target = wrapped(self.head_target).clamp(-look.yaw_limit, look.yaw_limit);
        let turn = look.turn_rate * dt;
        self.head_yaw += (target - self.head_yaw).clamp(-turn, turn);
        let input = self.input(kind);
        let stance_target = target_stance_weight(&input, &kind.figure.attack);
        self.stance_weight = advance_stance_weight(self.stance_weight, stance_target, dt);
    }
}

impl Table {
    pub fn new(capacity: usize, max_kinds: usize, max_bones: usize) -> Self {
        Self {
            kinds: Vec::with_capacity(max_kinds),
            max_kinds,
            max_bones,
            slots: (0..capacity).map(|_| Slot { generation: 1, actor: None }).collect(),
            // Popped from the end, so the lowest slot goes first.
            free: (0..capacity as u32).rev().collect(),
            pumps: 0,
            rows: 0,
            palette: vec![0.0; capacity * max_bones * FLOATS_PER_BONE],
            placements: vec![ActorsPlacement::default(); capacity],
            handles: vec![ActorsHandle::default(); capacity],
            ranges: Vec::with_capacity(max_kinds),
        }
    }

    /// Loads `<dir>/<name>.body.json`, `.clips.json` and `.glb` as the next kind.
    pub fn load_kind(&mut self, dir: &Path, name: &str) -> Result<u32, (ActorsResult, Option<LoadError>)> {
        if self.kinds.len() == self.max_kinds {
            return Err((ActorsResult::TooManyKinds, None));
        }
        let kind = Kind::load(dir, name).map_err(|e| (ActorsResult::LoadFailed, Some(e)))?;
        if kind.figure.body.bones.len() > self.max_bones {
            return Err((ActorsResult::TooManyBones, None));
        }
        self.kinds.push(kind);
        self.ranges.push(ActorsKindRange::default());
        Ok(self.kinds.len() as u32 - 1)
    }

    pub fn mesh(&self, kind: u32) -> Result<ActorsMeshView, ActorsResult> {
        let kind = self.kinds.get(kind as usize).ok_or(ActorsResult::UnknownKind)?;
        Ok(ActorsMeshView {
            vertices: kind.mesh.vertices.as_ptr(),
            vertex_count: kind.mesh.vertices.len() as u32,
            indices: kind.mesh.indices.as_ptr(),
            index_count: kind.mesh.indices.len() as u32,
            bones: kind.figure.body.bones.len() as u32,
        })
    }

    pub fn spawn(&mut self, kind: u32, seed: u32, position: ActorsPosition, heading: f32) -> Result<ActorsHandle, ActorsResult> {
        if kind as usize >= self.kinds.len() {
            return Err(ActorsResult::UnknownKind);
        }
        if !position.is_valid() || !heading.is_finite() {
            return Err(ActorsResult::InvalidArgument);
        }
        let slot = self.free.pop().ok_or(ActorsResult::TableFull)?;
        let entry = &mut self.slots[slot as usize];
        entry.actor = Some(Actor {
            kind: kind as usize,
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
        Ok(ActorsHandle { slot, generation: entry.generation })
    }

    fn actor_mut(&mut self, handle: ActorsHandle) -> Result<&mut Actor, ActorsResult> {
        match self.slots.get_mut(handle.slot as usize) {
            Some(Slot { generation, actor: Some(actor) }) if *generation == handle.generation => Ok(actor),
            _ => Err(ActorsResult::StaleHandle),
        }
    }

    fn actor(&self, handle: ActorsHandle) -> Result<&Actor, ActorsResult> {
        match self.slots.get(handle.slot as usize) {
            Some(Slot { generation, actor: Some(actor) }) if *generation == handle.generation => Ok(actor),
            _ => Err(ActorsResult::StaleHandle),
        }
    }

    pub fn despawn(&mut self, handle: ActorsHandle) -> Result<(), ActorsResult> {
        self.actor_mut(handle)?;
        let slot = &mut self.slots[handle.slot as usize];
        slot.actor = None;
        slot.generation = slot.generation.checked_add(1).unwrap_or(1);
        self.free.push(handle.slot);
        Ok(())
    }

    pub fn set_locomotion(&mut self, handle: ActorsHandle, locomotion: ActorsLocomotion) -> Result<(), ActorsResult> {
        if !(locomotion.speed.is_finite() && locomotion.speed >= 0.0 && locomotion.heading.is_finite()) {
            return Err(ActorsResult::InvalidArgument);
        }
        let actor = self.actor_mut(handle)?;
        actor.speed = f64::from(locomotion.speed);
        actor.heading = f64::from(locomotion.heading);
        actor.chasing = locomotion.chasing;
        Ok(())
    }

    /// Starts an attack that hits after `windup_seconds`; one already under way starts over.
    pub fn start_attack(&mut self, handle: ActorsHandle, windup_seconds: f32) -> Result<(), ActorsResult> {
        if !(0.0..=ACTORS_MAX_WINDUP_SECONDS).contains(&windup_seconds) {
            return Err(ActorsResult::InvalidArgument);
        }
        self.actor_mut(handle)?.attack = Some(Attack { windup_seconds: f64::from(windup_seconds), elapsed: 0.0 });
        Ok(())
    }

    pub fn start_flinch(&mut self, handle: ActorsHandle) -> Result<(), ActorsResult> {
        self.actor_mut(handle)?.flinch_time = Some(0.0);
        Ok(())
    }

    /// Where the head should turn, in radians from the heading; it turns there at the body's rate, as far as
    /// the body allows.
    pub fn set_head_yaw(&mut self, handle: ActorsHandle, radians: f32) -> Result<(), ActorsResult> {
        if !radians.is_finite() {
            return Err(ActorsResult::InvalidArgument);
        }
        self.actor_mut(handle)?.head_target = f64::from(radians);
        Ok(())
    }

    /// What compose is given for the actor in the next pump with no time passing.
    pub fn input_of(&self, handle: ActorsHandle) -> Result<ActorInput, ActorsResult> {
        let actor = self.actor(handle)?;
        Ok(actor.input(&self.kinds[actor.kind]))
    }

    /// Advances every actor by `dt` seconds, composes it, and writes the view relative to `camera`.
    pub fn pump(&mut self, dt: f32, camera: ActorsPosition) -> Result<(), ActorsResult> {
        if !(dt.is_finite() && dt >= 0.0) || !camera.is_valid() {
            return Err(ActorsResult::InvalidArgument);
        }
        let dt = f64::from(dt);
        for actor in self.slots.iter_mut().filter_map(|slot| slot.actor.as_mut()) {
            actor.advance(&self.kinds[actor.kind], dt);
        }
        let row_floats = self.max_bones * FLOATS_PER_BONE;
        let mut row = 0;
        for (index, kind) in self.kinds.iter_mut().enumerate() {
            let first_row = row;
            for (slot, entry) in self.slots.iter().enumerate() {
                let Some(actor) = entry.actor.as_ref().filter(|actor| actor.kind == index) else { continue };
                kind.figure.compose(&actor.input(kind), &mut kind.scratch, &mut kind.xforms);
                let palette = &mut self.palette[row * row_floats..][..kind.xforms.len() * FLOATS_PER_BONE];
                for (out, BoneXform { r, t }) in palette.chunks_exact_mut(FLOATS_PER_BONE).zip(&kind.xforms) {
                    for axis in 0..3 {
                        for column in 0..3 {
                            out[axis * 4 + column] = r[axis * 3 + column] as f32;
                        }
                        out[axis * 4 + 3] = t[axis] as f32;
                    }
                }
                self.placements[row] = ActorsPlacement { offset: camera.to(&actor.position), yaw: actor.heading as f32 };
                self.handles[row] = ActorsHandle { slot: slot as u32, generation: entry.generation };
                row += 1;
            }
            self.ranges[index] = ActorsKindRange { first_row: first_row as u32, rows: (row - first_row) as u32 };
        }
        self.rows = row;
        self.pumps += 1;
        Ok(())
    }

    pub fn view(&self) -> ActorsView {
        ActorsView {
            pumps: self.pumps,
            rows: self.rows as u32,
            row_floats: (self.max_bones * FLOATS_PER_BONE) as u32,
            palette: self.palette.as_ptr(),
            placements: self.placements.as_ptr(),
            handles: self.handles.as_ptr(),
            kind_count: self.kinds.len() as u32,
            kinds: self.ranges.as_ptr(),
        }
    }

    /// The pumped palette as a slice, for tests on the Rust side.
    pub fn palette_row(&self, row: usize) -> &[f32] {
        let row_floats = self.max_bones * FLOATS_PER_BONE;
        &self.palette[row * row_floats..(row + 1) * row_floats]
    }

    pub fn row_handle(&self, row: usize) -> ActorsHandle {
        self.handles[row]
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn figure(&self, kind: u32) -> Option<&Humanoid> {
        self.kinds.get(kind as usize).map(|kind| &kind.figure)
    }
}
