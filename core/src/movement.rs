//! How an actor moves: one tick of its motion as a pure function of its state, what it wants this
//! tick and the voxels around it. Every actor steps with this one function (D-PEN2IMC2LDAPWBO2), and
//! it lives in the core so that a client can predict its own player with the code that decides it
//! (slice 8). It is deterministic (D-276Z5EFVMZJ73CIW): plain f32 arithmetic in a fixed order, with
//! nothing read from the clock or from outside its arguments, and with no host trigonometry or
//! `hypot`, whose results differ between hosts, so that a client's replay lands where the server's
//! step did on whatever host each runs.
//!
//! An actor is a box, `radius` either side and `height` tall, standing on its position. It moves one
//! axis at a time (x, then z, then y), stopping at the first solid voxel face on that axis, which
//! makes walls slide and keeps a fall from tunnelling through a thin floor at any speed.
//!
//! How it moves is its movement mode, part of its state: walking, under gravity, flying, with none,
//! or flying through blocks, with none and with nothing to stop it. The modes are mechanisms any
//! game's kinds may have (D-3POLEMZNRYHNLS6C), named for what they do; which kinds have them is
//! content (`MorkHabitus::flight`, `MorkHabitus::fly_through`), and whether an actor takes one is the
//! server's to grant. Every mode but flying through blocks collides through the one box. Climbing is
//! entered and left by the step itself (`climb`), and so are lying down, lying and getting up (`prone`): what
//! collides stays the standing box in all three.

use crate::actors::position::MorkPosition;
use crate::content::{MorkFlight, MorkHabitus, STEP_REACH_CHUNKS};
use crate::world::block::Facing;
use crate::world::coords::{CHUNK_EDGE_METRES, EDGE, MAX_Y, MIN_Y, VOXEL_METRES};

mod climb;
#[cfg(test)]
mod edge_tests;
pub mod facets;
mod prone;

pub(crate) use climb::rows_read;

/// The gap an actor keeps from a face it stopped at, so that rounding never leaves it overlapping
/// the face it rests on.
pub const SKIN: f32 = 1e-3;

/// The `MoveInput` axis value of full strength: `forward` and `strafe` run from `-FULL_INPUT` to
/// `FULL_INPUT`, and a brain that asks for the kind's whole speed ahead sets `forward` to it. One
/// scale for the step, a kind's wander pace and the mobs' steering, so they cannot disagree.
pub const FULL_INPUT: i8 = 127;

/// Top of the `STEP_REACH_CHUNKS` resident neighbourhood above the actor's chunk, in metres from
/// the actor chunk's low corner: `jump_clears_step` caps its lift here so it never probes past
/// the chunks a step may wait for.
#[allow(clippy::cast_sign_loss, reason = "STEP_REACH_CHUNKS is a small positive chunk count")]
#[allow(clippy::cast_precision_loss, reason = "a few chunk edges in metres are exact in f32")]
pub(crate) const MAX_JUMP_NEIGHBOURHOOD_M: f32 = ((STEP_REACH_CHUNKS as u32 + 1) * CHUNK_EDGE_METRES) as f32;

/// Most discrete ticks simulated when finding a jump's apex in `jump_clears_step`: covers normal
/// jumps up to `MAX_TICK_HZ` in exact tick arithmetic, and past it the remaining rise is bounded
/// in closed form so low-gravity or slow-climb content cannot spin the sim thread.
const MAX_JUMP_APEX_STEPS: u32 = 512;

/// What the voxels around an actor are, as far as movement is concerned.
pub trait Solids {
    /// Whether the voxel at world voxel coordinates stops an actor. What is not held (a chunk that
    /// is not resident, the sky past the world's top, the bedrock past its bottom) stops it too,
    /// so that nobody walks into what the sim cannot see.
    fn solid(&self, voxel: [i32; 3]) -> bool;
}

/// Where the voxels around an actor are ladders. A trait of its own, so that what probes the world with `Solids`
/// alone (navigation's graph) never sees a ladder: only `Collider::fall` reads this, and only `step` calls that.
/// Each `Solids` that `step` is given implements it explicitly, as a world with no ladders does by answering none.
pub trait Ladders {
    /// The facing of the ladder at world voxel coordinates, if one is there. What is not held answers none, as
    /// `Solids::solid` answers it as solid and so keeps an actor out of it.
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing>;
}

/// How an actor moves. The values are the wire's and the C API's, so a mode is appended, never
/// renumbered.
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MorkMovementMode {
    /// Under gravity, climbing a ledge no higher than its step, jumping off the ground.
    #[default]
    Walk = 0,
    /// With no gravity: the jump rises, the descend sinks and the walk's keys move across, at the
    /// kind's flight speeds, and the box collides as a walker's does.
    Fly = 1,
    /// With no gravity, as flight, at the kind's fly-through speeds, and no box test: the actor passes
    /// through solid voxels, held only to the world's heights.
    FlyThrough = 2,
    /// Held to a ladder's run and moved along it. The step enters and leaves it by what the body does, never
    /// by a mode asked for, so that a replay, which applies no mode asks, predicts it.
    Climb = 3,
    /// On the way down to lying, the eyes sinking evenly. The step enters and leaves this and the two modes after it
    /// by the actions that say what is wanted, never by a mode asked for.
    LyingDown = 4,
    /// Lying on the ground: moving at a crawl, until an action says to get up.
    Prone = 5,
    /// On the way up from lying, the eyes rising evenly.
    GettingUp = 6,
}

/// How many movement modes there are: a table with an entry for each mode has this many, indexed by
/// the mode's value.
pub const MOVEMENT_MODES: usize = MorkMovementMode::all().len();

impl MorkMovementMode {
    /// Every mode, by its value.
    pub const fn all() -> [Self; 7] {
        [Self::Walk, Self::Fly, Self::FlyThrough, Self::Climb, Self::LyingDown, Self::Prone, Self::GettingUp]
    }

    /// Whether the mode is one of the three of a body that is down or on the way there or back.
    pub const fn lies(self) -> bool {
        match self {
            Self::LyingDown | Self::Prone | Self::GettingUp => true,
            Self::Walk | Self::Fly | Self::FlyThrough | Self::Climb => false,
        }
    }

    /// Whether the ground bears the body and gravity pulls it down: walking or lying, and no flight or ladder.
    pub const fn on_foot(self) -> bool {
        match self {
            Self::Walk | Self::LyingDown | Self::Prone | Self::GettingUp => true,
            Self::Fly | Self::FlyThrough | Self::Climb => false,
        }
    }

    /// Whether the mode is a change of stance that ends by itself, so that `ActorState::changing` counts it down.
    pub const fn changes(self) -> bool {
        match self {
            Self::LyingDown | Self::GettingUp => true,
            Self::Walk | Self::Fly | Self::FlyThrough | Self::Climb | Self::Prone => false,
        }
    }

    /// The mode of a value; `None` for a value no mode has.
    pub fn of(value: u32) -> Option<Self> {
        Self::all().into_iter().find(|mode| *mode as u32 == value)
    }
}

/// Whether a server admits a movement mode for a player, and why not when it does not. The values
/// are the wire's and the C API's, so a reason is appended, never renumbered.
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MorkModeAdmission {
    #[default]
    Admitted = 0,
    /// The server grants the mode to no player of this one's standing (`devtools.grant`).
    NotGranted = 1,
    /// The player's kind has no such movement (its habitus has no `flight` for flying, no `fly_through`
    /// for flying through blocks).
    KindCannot = 2,
    /// The mode is entered by movement and never asked for (`Climb` and the three of `MorkMovementMode::lies`), so
    /// an ask for it is denied.
    ByMovement = 3,
}

/// How many admissions there are: a table with an entry for each has this many, indexed by the
/// admission's value.
pub const MODE_ADMISSIONS: usize = MorkModeAdmission::all().len();

impl MorkModeAdmission {
    /// Every admission, by its value.
    pub const fn all() -> [Self; 4] {
        [Self::Admitted, Self::NotGranted, Self::KindCannot, Self::ByMovement]
    }

    /// The admission of a value; `None` for a value no admission has.
    pub fn of(value: u32) -> Option<Self> {
        Self::all().into_iter().find(|admission| *admission as u32 == value)
    }
}

/// Where an actor is and how it is moving, all that the next step needs of the past.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ActorState {
    pub position: MorkPosition,
    /// Metres a second.
    pub velocity: [f32; 3],
    /// Whether the actor stood on something at the end of the last step; a flier never does.
    pub grounded: bool,
    /// Which way the actor faces, in 65536ths of a turn.
    pub yaw: u16,
    /// How far above level the actor looks, in the same steps; at most `MAX_PITCH` either way.
    pub pitch: i16,
    /// How it moves. The step keeps the mode it was given, but for climbing and the changes of stance.
    pub mode: MorkMovementMode,
    /// The ticks left of a change of stance (`MorkMovementMode::changes`), else 0.
    pub changing: u8,
    /// Whether a grab of a ladder is waiting for one in reach: it tries again each tick the grab's key is held.
    pub grab_pending: bool,
    /// The facing of the ladder the actor holds, in the `Climb` mode and only there.
    pub ladder: Option<Facing>,
}

impl ActorState {
    /// The state as a placement leaves it: standing, not holding a ladder, nor waiting to take hold of one, so that
    /// a player put somewhere by the server never climbs or lies on from where it was.
    #[must_use]
    pub fn unattached(self) -> Self {
        let mode = match self.mode {
            MorkMovementMode::Climb
            | MorkMovementMode::LyingDown
            | MorkMovementMode::Prone
            | MorkMovementMode::GettingUp => MorkMovementMode::Walk,
            mode @ (MorkMovementMode::Walk | MorkMovementMode::Fly | MorkMovementMode::FlyThrough) => mode,
        };
        Self { mode, changing: 0, grab_pending: false, ladder: None, ..self }
    }
}

/// What an actor wants for one tick; the same for a player's keys and a mob's brain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MoveInput {
    /// Along the facing: `FULL_INPUT` is full speed ahead, `-FULL_INPUT` full speed back.
    pub forward: i8,
    /// Across it, with the same scale: positive is to the actor's left, negative to its right.
    pub strafe: i8,
    /// The facing the actor holds this tick.
    pub yaw: u16,
    /// How far above level the actor looks this tick, in the steps of `yaw`; at most `MAX_PITCH` either
    /// way. It moves nothing: others see where the actor looks.
    pub pitch: i16,
    /// A jump off the ground while walking; a rise while flying.
    pub jump: bool,
    /// A sink while flying; nothing while walking.
    pub descend: bool,
    /// What the actor does with a ladder on this tick alone, once.
    pub action: Action,
    /// Whether the key that grabs is held: a grab that found no ladder waits for one while it is.
    pub grabbing: bool,
}

impl MoveInput {
    /// No key held, facing 0 and level, for the constants of tests and the intent of a player not yet heard from. A
    /// function and not a constant, so that no header names the type.
    pub const fn neutral() -> Self {
        Self {
            forward: 0,
            strafe: 0,
            yaw: 0,
            pitch: 0,
            jump: false,
            descend: false,
            action: Action::None,
            grabbing: false,
        }
    }
}

/// What an actor does with a ladder at one tick, which no input repeats: a client's press and hold of one key, each
/// resolved to the action it fires.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Action {
    #[default]
    None,
    /// Takes hold of the ladder looked at.
    Grab,
    /// Lets go of the ladder held, and gives up a grab that waits.
    LetGo,
    /// Wants to lie, so that one that comes twice does nothing.
    LieDown,
    /// Wants to stand.
    GetUp,
}

/// An axis index into a position or a velocity.
const X: usize = 0;
const Y: usize = 1;
const Z: usize = 2;

/// The facings a `yaw` tells apart: a whole turn, which wraps to 0.
pub const YAW_STEPS: u32 = 1 << u16::BITS;

/// The facing as radians, the unit the actors' poses take: 0 faces +z and a quarter turn faces +x.
#[allow(clippy::cast_precision_loss)] // a power of two
pub fn heading_radians(yaw: u16) -> f32 {
    f32::from(yaw) * (std::f32::consts::TAU / YAW_STEPS as f32)
}

/// The steepest a `pitch` is: a quarter turn, straight up or straight down. Past it the pitch would turn over.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)] // a quarter of the steps fits i16
pub const MAX_PITCH: i16 = (YAW_STEPS / 4) as i16;

/// Whether `pitch` is one an actor can look at.
pub fn pitch_is_valid(pitch: i16) -> bool {
    (-MAX_PITCH..=MAX_PITCH).contains(&pitch)
}

/// The pitch as radians above level, the unit the actors' poses take.
#[allow(clippy::cast_precision_loss)] // a power of two
pub fn pitch_radians(pitch: i16) -> f32 {
    f32::from(pitch) * (std::f32::consts::TAU / YAW_STEPS as f32)
}

/// An actor's collider: its box, in a frame whose origin is its chunk's low corner: `position` is where it stands,
/// in metres, and may lie outside the chunk while a step is worked out. Public so that whatever plans a move
/// asks the box the step itself collides with, never a copy of it (the server's navigation).
pub struct Collider<'a, S> {
    solids: &'a S,
    /// World voxel coordinates of the frame's origin.
    origin: [i32; 3],
    radius: f32,
    height: f32,
}

impl<'a, S: Solids> Collider<'a, S> {
    /// The collider of an actor of `habitus` in `chunk`, in the voxels `solids` describes.
    #[must_use]
    pub fn of(habitus: &MorkHabitus, chunk: [i32; 3], solids: &'a S) -> Self {
        let edge = i32::try_from(EDGE).expect("a chunk's edge is a few voxels");
        Self { solids, origin: chunk.map(|c| c.wrapping_mul(edge)), radius: habitus.radius, height: habitus.height }
    }
}

impl<S: Solids> Collider<'_, S> {
    /// The box's extent along `axis`: below the position and above it.
    fn reach(&self, axis: usize) -> (f32, f32) {
        if axis == Y { (0.0, self.height) } else { (self.radius, self.radius) }
    }

    /// The voxel layers a span of metres touches, with a hair's breadth ignored at both ends so a
    /// box resting against a face does not touch the layer behind it.
    fn layers(low: f32, high: f32) -> std::ops::RangeInclusive<i32> {
        floor_layer(low + SKIN)..=floor_layer(high - SKIN)
    }

    /// Whether the layer `layer` along `axis` holds a voxel `is` accepts inside the box at `position`.
    fn any_in_layer(&self, position: [f32; 3], axis: usize, layer: i32, mut is: impl FnMut([i32; 3]) -> bool) -> bool {
        let [a, b] = other_axes(axis);
        let span = |axis: usize| {
            let (below, above) = self.reach(axis);
            Self::layers(position[axis] - below, position[axis] + above)
        };
        span(a).any(|first| {
            span(b).any(|second| {
                let mut voxel = [0; 3];
                voxel[axis] = layer;
                voxel[a] = first;
                voxel[b] = second;
                is(std::array::from_fn(|i| self.origin[i].wrapping_add(voxel[i])))
            })
        })
    }

    /// Whether the layer `layer` along `axis` holds a solid voxel inside the box at `position`.
    fn blocked_at(&self, position: [f32; 3], axis: usize, layer: i32) -> bool {
        self.any_in_layer(position, axis, layer, |voxel| self.solids.solid(voxel))
    }

    /// The layers along `axis` at the two ends of the box standing at `position` on it, summed as `overlaps` sums
    /// them: sums that are equal on paper round to either side of a layer's edge.
    fn ends(&self, axis: usize, position: f32) -> (i32, i32) {
        let (below, above) = self.reach(axis);
        Self::layers(position - below, position + above).into_inner()
    }

    /// Where a box at `from` along `axis` goes when it is set at `to`, a move of under two skins that no layer was
    /// asked about for: `to`, or `from` where the box at `to` would reach into a solid voxel of a layer that it is
    /// not in at `from`, as one about as long as a whole number of voxels may. Only solid voxels hold it back: a
    /// run's top, which `fall` stops at, bears a box coming down and is passed through going up.
    fn set_back(&self, position: [f32; 3], axis: usize, from: f32, to: f32) -> f32 {
        let ((first, last), (low, high)) = (self.ends(axis, from), self.ends(axis, to));
        let mut reached = (low..first).chain(last + 1..=high);
        if reached.any(|layer| self.blocked_at(position, axis, layer)) { from } else { to }
    }

    /// `offset`, where a step leaves the box in this collider's frame, made fit to be stored in the chunk it is in.
    ///
    /// Carrying an offset into another chunk rounds it, and the sums for the box's ends round differently there, so
    /// that an end on a layer's edge may come to lie in the layer past it, which nothing has asked about. Where an
    /// axis would, the box is first put within the layers it is in here, a skin or less away: there both ends are a
    /// skin from where they would leave those layers, far more than any rounding, and it is in no voxel it was not
    /// in here, on this axis or at a corner. That holds for every size that loads: the one length with no such room,
    /// whole voxels and two skins, content is refused (`content::habitus`).
    #[must_use]
    pub fn carried(&self, mut offset: [f32; 3]) -> [f32; 3] {
        let edge = i32::try_from(EDGE).expect("a chunk's edge is a few voxels");
        if offset.iter().all(|&metres| (0.0..layer_start(edge)).contains(&metres)) {
            return offset;
        }
        let Some(there) = (MorkPosition { chunk: [0; 3], offset }).moved([0.0; 3]) else { return offset };
        for axis in [X, Y, Z] {
            // An offset inside the chunk is stored as it is.
            if there.offset[axis].to_bits() == offset[axis].to_bits() {
                continue;
            }
            let (first, last) = self.ends(axis, offset[axis]);
            let (low, high) = self.ends(axis, there.offset[axis]);
            let shift = there.chunk[axis] * edge;
            if low + shift < first || high + shift > last {
                let (below, above) = self.reach(axis);
                let (nearest, farthest) = (layer_start(first) + below, layer_start(last + 1) - above);
                // A box a hair longer than those layers overhangs them by as little either side.
                offset[axis] = if nearest <= farthest {
                    offset[axis].clamp(nearest, farthest)
                } else {
                    f32::midpoint(nearest, farthest)
                };
            }
        }
        offset
    }

    /// Whether the box at `position` overlaps any solid voxel.
    #[must_use]
    pub fn overlaps(&self, position: [f32; 3]) -> bool {
        let (below, above) = self.reach(Y);
        Self::layers(position[Y] - below, position[Y] + above).any(|layer| self.blocked_at(position, Y, layer))
    }

    /// Whether the column `(lx, lz)` holds a solid voxel inside the box's vertical span at `y`.
    fn column_blocked(&self, y: f32, lx: i32, lz: i32) -> bool {
        let (below, above) = self.reach(Y);
        Self::layers(y - below, y + above).any(|ly| {
            let voxel =
                [self.origin[X].wrapping_add(lx), self.origin[Y].wrapping_add(ly), self.origin[Z].wrapping_add(lz)];
            self.solids.solid(voxel)
        })
    }

    /// Whether the box at `from` reaches `[from[0] + dx, from[1], from[2] + dz]` along the straight horizontal
    /// segment without crossing into a solid voxel.
    ///
    /// Every newly entered voxel layer along X and Z is checked in the order the segment reaches it, at the box's
    /// position on the segment when it enters that layer.
    #[must_use]
    pub fn clear_across(&self, from: [f32; 3], dx: f32, dz: f32) -> bool {
        let span = |axis: usize, delta: f32| {
            if delta == 0.0 {
                return None;
            }
            let (below, above) = self.reach(axis);
            let at = from[axis];
            let (first, last, dir, face) = if delta > 0.0 {
                (self.ends(axis, at).1 + 1, self.ends(axis, at + delta).1, 1, above - SKIN)
            } else {
                (self.ends(axis, at).0 - 1, self.ends(axis, at + delta).0, -1, -(below - SKIN))
            };
            let active = if dir > 0 { first <= last } else { first >= last };
            active.then_some((first, last, dir, face, delta))
        };
        let crossing = |axis: usize, (layer, _, dir, face, delta): (i32, i32, i32, f32, f32)| {
            let edge = layer_start(if dir > 0 { layer } else { layer + 1 });
            ((edge - face - from[axis]) / delta).clamp(0.0, 1.0)
        };
        let mut x = span(X, dx);
        let mut z = span(Z, dz);
        while x.is_some() || z.is_some() {
            let (tx, tz) = (x.map(|s| crossing(X, s)), z.map(|s| crossing(Z, s)));
            let pick_x = match (tx, tz) {
                (Some(tx), Some(tz)) => tx <= tz,
                (Some(_), None) => true,
                (None, _) => false,
            };
            let (axis, cur, t) = if pick_x {
                (X, x.expect("picked a live x"), tx.unwrap_or(0.0))
            } else {
                (Z, z.expect("picked a live z"), tz.unwrap_or(0.0))
            };
            let at = [from[X] + dx * t, from[Y], from[Z] + dz * t];
            if self.blocked_at(at, axis, cur.0) {
                return false;
            }
            // When both leading faces cross a boundary at the same instant, float rounding can leave the other axis a
            // hair short of the corner voxel that both faces enter together.
            if let (Some(tx), Some(tz), Some(xs), Some(zs)) = (tx, tz, x, z) {
                let gap = if pick_x { (tz - tx) * dz.abs() } else { (tx - tz) * dx.abs() };
                if gap <= 1e-5 && self.column_blocked(from[Y], xs.0, zs.0) {
                    return false;
                }
            }
            let next = (cur.0 != cur.1).then_some((cur.0 + cur.2, cur.1, cur.2, cur.3, cur.4));
            if pick_x { x = next } else { z = next }
        }
        true
    }

    /// Moves along `axis` by `delta` metres from `position`, stopping at the first solid face;
    /// whether it was stopped.
    pub fn slide(&self, position: &mut [f32; 3], axis: usize, delta: f32) -> bool {
        self.slide_stopped_by(position, axis, delta, |at, layer| self.blocked_at(at, axis, layer))
    }

    /// `slide`, stopped at the first layer `blocked` says holds the box at the position it is asked at.
    ///
    /// A box that overlaps no solid voxel where it starts overlaps none where this leaves it, in this frame: every
    /// layer the box is in there is one it was in at the start, or one asked about here. `carried` keeps it so in the
    /// frame it is stored in, for every size that loads.
    fn slide_stopped_by(
        &self,
        position: &mut [f32; 3],
        axis: usize,
        delta: f32,
        blocked: impl Fn([f32; 3], i32) -> bool,
    ) -> bool {
        if delta == 0.0 {
            return false;
        }
        let (below, above) = self.reach(axis);
        let at = position[axis];
        if delta > 0.0 {
            for layer in self.ends(axis, at).1 + 1..=self.ends(axis, at + delta).1 {
                if blocked(*position, layer) {
                    let stop = layer_start(layer) - above - SKIN;
                    // A box nearer the face than a skin is pushed back from it.
                    position[axis] = if stop < at { self.set_back(*position, axis, at, stop) } else { stop };
                    return true;
                }
            }
        } else {
            for layer in (self.ends(axis, at + delta).0..self.ends(axis, at).0).rev() {
                if blocked(*position, layer) {
                    let stop = layer_start(layer + 1) + below + SKIN;
                    position[axis] = if stop > at { self.set_back(*position, axis, at, stop) } else { stop };
                    return true;
                }
            }
        }
        position[axis] = at + delta;
        false
    }

    /// Moves along a horizontal `axis`, climbing a ledge no higher than `step` if one is in the way.
    pub fn walk(&self, position: &mut [f32; 3], axis: usize, delta: f32, step: Option<f32>) -> bool {
        let before = *position;
        if !self.slide(position, axis, delta) {
            return false;
        }
        let Some(step) = step else { return true };
        let top = before[Y] + step;
        // A lift is a voxel layer's start, so the ledges are counted in layers and no sum of steps drifts.
        for layer in floor_layer(before[Y]) + 1..=floor_layer(top - SKIN) {
            let mut lifted = before;
            lifted[Y] = layer_start(layer) + SKIN;
            if !self.overlaps(lifted) && !self.slide(&mut lifted, axis, delta) {
                *position = lifted;
                return false;
            }
        }
        true
    }
}

impl<S: Solids + Ladders> Collider<'_, S> {
    /// Whether the voxel is the top of a run of ladder: a ladder with none of its facing above it.
    fn is_run_top(&self, voxel: [i32; 3]) -> bool {
        let facing = self.solids.ladder(voxel);
        let above = [voxel[X], voxel[Y].wrapping_add(1), voxel[Z]];
        facing.is_some() && self.solids.ladder(above) != facing
    }

    /// `slide` along y, where a run's top also bears a box coming down onto it, as ground does. Nothing else
    /// stops at a ladder: a rise and the walks pass through it, and so do the graph's probes, which never call
    /// this. A layer is reached only when the box's feet are within a skin of its top face or above it, so a box
    /// that is already past the top is not caught by it from below.
    pub fn fall(&self, position: &mut [f32; 3], delta: f32) -> bool {
        self.slide_stopped_by(position, Y, delta, |at, layer| {
            self.blocked_at(at, Y, layer)
                || (delta < 0.0 && self.any_in_layer(at, Y, layer, |voxel| self.is_run_top(voxel)))
        })
    }
}

/// The two axes other than `axis`.
const fn other_axes(axis: usize) -> [usize; 2] {
    match axis {
        X => [Y, Z],
        Y => [X, Z],
        _ => [X, Y],
    }
}

#[allow(clippy::cast_possible_truncation)] // a position within a few chunks of its frame's origin
fn floor_layer(metres: f32) -> i32 {
    (metres / VOXEL_METRES).floor() as i32
}

#[allow(clippy::cast_precision_loss)] // a layer within a few chunks of the frame's origin
fn layer_start(layer: i32) -> f32 {
    layer as f32 * VOXEL_METRES
}

/// Moves `value` toward `target` by at most `by`.
fn approach(value: f32, target: f32, by: f32) -> f32 {
    if value < target { (value + by).min(target) } else { (value - by).max(target) }
}

/// Yaw steps in a quarter turn: the heading is reduced to one before any conversion to an angle.
const QUADRANT_STEPS: u16 = 1 << (u16::BITS - 2);

/// Radians in one yaw step, exactly a power of two below pi in `f64`.
const RADIANS_PER_STEP: f64 = std::f64::consts::PI / (2.0 * QUADRANT_STEPS as f64);

/// The series of `sin x / x` in x squared: reciprocal factorials, alternating in sign, through degree 13 of `sin`.
/// The first term left out, x^15 / 15!, is below 3e-14 on [0, pi/4], far under half an `f32` ulp.
const SIN_SERIES: [f64; 7] =
    [1.0, -1.0 / 6.0, 1.0 / 120.0, -1.0 / 5040.0, 1.0 / 362_880.0, -1.0 / 39_916_800.0, 1.0 / 6_227_020_800.0];

/// The series of `cos x` in x squared, through degree 14. The first term left out, x^16 / 16!, is below 1e-15
/// on [0, pi/4].
const COS_SERIES: [f64; 8] = [
    1.0,
    -1.0 / 2.0,
    1.0 / 24.0,
    -1.0 / 720.0,
    1.0 / 40_320.0,
    -1.0 / 3_628_800.0,
    1.0 / 479_001_600.0,
    -1.0 / 87_178_291_200.0,
];

/// A series of x squared by Horner's rule, from its last coefficient to its first, in that fixed order.
fn horner(series: &[f64], squared: f64) -> f64 {
    series.iter().rev().fold(0.0, |sum, coefficient| sum * squared + coefficient)
}

/// The sine and cosine of a heading, the same bits on every host: no host trigonometry (D-276Z5EFVMZJ73CIW).
/// The yaw is reduced by quadrant and reflection into the first eighth of a turn as integers, the
/// polynomials run in `f64` and the result is rounded once to `f32`. A zero is positive.
pub fn heading_sin_cos(yaw: u16) -> (f32, f32) {
    let quadrant = yaw / QUADRANT_STEPS;
    let within = yaw % QUADRANT_STEPS;
    let reflected = within > QUADRANT_STEPS / 2;
    let steps = if reflected { QUADRANT_STEPS - within } else { within };
    let x = f64::from(steps) * RADIANS_PER_STEP;
    let squared = x * x;
    let (low, high) = (x * horner(&SIN_SERIES, squared), horner(&COS_SERIES, squared));
    // Within the quadrant: the sine of the quadrant's angle, then its cosine.
    let (sin, cos) = if reflected { (high, low) } else { (low, high) };
    let (sin, cos) = match quadrant {
        0 => (sin, cos),
        1 => (cos, -sin),
        2 => (-sin, -cos),
        _ => (-cos, sin),
    };
    // Rounding to f32 once; adding zero turns a negative zero into the positive one.
    #[allow(clippy::cast_possible_truncation)] // the rounding
    ((sin as f32) + 0.0, (cos as f32) + 0.0)
}

/// How much of the keys' strength a pair of axes is, never below the full strength of one: the diagonal
/// is held to the same speed as the straight. Square, add and take a correctly rounded square root, in
/// that order; the axes are bounded, so there is nothing for a general `hypot` to guard against.
fn key_strength(forward: f32, strafe: f32) -> f32 {
    (forward * forward + strafe * strafe).sqrt().max(1.0)
}

/// The horizontal wish vector of `input` at unit speed, in the same axes as `ActorState::velocity` (`[x, z]`).
#[must_use]
pub fn wish_direction(input: MoveInput) -> [f32; 2] {
    wanted_velocity(1.0, input)
}

/// The horizontal velocity an input asks for at `speed`, in metres a second.
fn wanted_velocity(speed: f32, input: MoveInput) -> [f32; 2] {
    let full = f32::from(FULL_INPUT);
    let (forward, strafe) = (f32::from(input.forward) / full, f32::from(input.strafe) / full);
    let strength = key_strength(forward, strafe);
    let (sin, cos) = heading_sin_cos(input.yaw);
    let speed = speed / strength;
    [(sin * forward + cos * strafe) * speed, (cos * forward - sin * strafe) * speed]
}

/// The fastest an actor of `habitus` takes itself along a horizontal axis. Every mode counts, as a change of
/// mode carries the velocity over.
pub fn fastest_across(habitus: &MorkHabitus) -> f32 {
    let (flight, fly_through, climbing) = (habitus.flight, habitus.fly_through, habitus.climbing);
    habitus.walk_speed.max(flight.speed).max(fly_through.speed).max(climbing.speed)
}

/// The fastest an actor of `habitus` takes itself upward, by a jump or a mode's climb.
pub fn fastest_up(habitus: &MorkHabitus) -> f32 {
    let (flight, fly_through, climbing) = (habitus.flight, habitus.fly_through, habitus.climbing);
    habitus.jump_speed.max(flight.climb_speed).max(fly_through.climb_speed).max(climbing.climb_speed)
}

/// The fastest an actor of `habitus` goes down: a fall's terminal speed, or a mode's descent at its climb's
/// speed, which may pass it.
pub fn fastest_down(habitus: &MorkHabitus) -> f32 {
    habitus.terminal_speed.max(fastest_up(habitus))
}

/// `velocity` held, axis by axis, to the speeds of `habitus`, one already within them unchanged: for a
/// velocity that another habitus may have made, as a saved one is after a retune. A step only approaches the
/// speeds it is asked for, so a faster body would keep going past the reads that are counted for it
/// (`world::slope::reach`).
pub fn held_to_speeds(habitus: &MorkHabitus, velocity: [f32; 3]) -> [f32; 3] {
    let (across, up) = (fastest_across(habitus), fastest_up(habitus));
    let down = fastest_down(habitus);
    let [x, y, z] = velocity;
    [x.clamp(-across, across), y.clamp(-down, up), z.clamp(-across, across)]
}

/// How high above its feet the eyes of an actor of `habitus` in `state` are, in metres, on a server of `tick_hz`: the
/// one function that reads the state for it. Everyone who reads the eyes of an actor that is there takes it, so that
/// they sink and rise together. In a change they move evenly, a tick's share each tick.
#[must_use]
pub fn eye_height(habitus: &MorkHabitus, state: &ActorState, tick_hz: u32) -> f32 {
    prone::eye_height(habitus, state, tick_hz)
}

/// `eye_height` of an actor that is in no change of stance, which no tick rate is needed for. A build is judged from
/// it, as one in a change is refused before its eyes are asked for.
#[must_use]
pub fn resting_eye_height(habitus: &MorkHabitus, state: &ActorState) -> f32 {
    match habitus.lying() {
        Some(lying) if state.mode == MorkMovementMode::Prone => lying.eye_height,
        _ => habitus.eye_height,
    }
}

/// The velocity a walker of `habitus` takes on toward what `input` asks over `dt` seconds, under gravity: what
/// `step` then moves it by, before any block is met. One lying asks for a crawl.
#[must_use]
pub fn walking(habitus: &MorkHabitus, dt: f32, state: &ActorState, input: MoveInput) -> [f32; 3] {
    let mut velocity = state.velocity;
    let (speed, ground_acceleration) = prone::gait(habitus, state.mode);
    let wanted = wanted_velocity(speed, input);
    let acceleration = if state.grounded { ground_acceleration } else { habitus.air_acceleration };
    velocity[X] = approach(velocity[X], wanted[0], acceleration * dt);
    velocity[Z] = approach(velocity[Z], wanted[1], acceleration * dt);
    if state.grounded && input.jump {
        velocity[Y] = habitus.jump_speed;
    }
    velocity[Y] = (velocity[Y] - habitus.gravity * dt).max(-habitus.terminal_speed);
    velocity
}

/// The way, in metres, that a walker of `habitus` goes on along one axis from `speed` along it, met by nothing,
/// while its input asks nothing along that axis: what `walking` gives, tick by tick. Each tick sheds a tick's braking
/// before the body moves, so a speed under it carries nowhere. Endless off the ground for a kind that loses no speed
/// there.
#[must_use]
pub fn coasting(habitus: &MorkHabitus, dt: f32, grounded: bool, speed: f32) -> f32 {
    let acceleration = if grounded { habitus.ground_acceleration } else { habitus.air_acceleration };
    let shed = acceleration * dt;
    if shed <= 0.0 {
        return if speed == 0.0 { 0.0 } else { f32::INFINITY.copysign(speed) };
    }
    // The ticks that still move it, at `speed` less one, two, … `ticks` times what a tick sheds.
    let ticks = (speed.abs() / shed).floor();
    (dt * ticks * (speed.abs() - shed * (ticks + 1.0) / 2.0)).copysign(speed)
}

/// The velocity a flier of `flight` takes on toward what `input` asks over `dt` seconds: across at
/// its speed, up for the jump and down for the descend at its climb speed, all at its acceleration.
fn flying(flight: &MorkFlight, dt: f32, state: &ActorState, input: MoveInput) -> [f32; 3] {
    let [x, z] = wanted_velocity(flight.speed, input);
    let climb = (f32::from(u8::from(input.jump)) - f32::from(u8::from(input.descend))) * flight.climb_speed;
    let by = flight.acceleration * dt;
    let [vx, vy, vz] = state.velocity;
    [approach(vx, x, by), approach(vy, climb, by), approach(vz, z, by)]
}

/// The seconds a step is for a server ticking at `tick_hz`: the `dt` the server's sim and a client's replay of
/// it step by, one number for both so that they go the same way. A rate past what the content's bounds allow,
/// or none yet, is the nearest there is.
pub fn step_seconds(tick_hz: u32) -> f32 {
    1.0 / f32::from(u16::try_from(tick_hz).unwrap_or(u16::MAX).max(1))
}

/// Converts a duration in seconds to ticks at `tick_hz`, at least one tick: the one rounding content
/// validation and the server's brains both hold a duration to.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "positive bounded content duration at validated tick_hz fits non-negative u64"
)]
#[must_use]
pub fn duration_ticks(seconds: f32, tick_hz: u32) -> u64 {
    (seconds * tick_hz as f32).round().max(1.0) as u64
}

/// The server's integer tick rate that `step_seconds` of it came from.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "valid tick rate fits u16")]
pub(crate) fn tick_hz_of(step_seconds: f32) -> u32 {
    (1.0 / step_seconds).round().clamp(1.0, f32::from(u16::MAX)) as u32
}

/// The mode an actor of `habitus` in `state`, asking for the mode `asked`, steps in this tick: the one
/// it asked for, except that an actor flying through blocks whose box overlaps a solid voxel stays in
/// that mode until the box is clear, as no other mode can move it out of the blocks it is in, and an
/// actor climbing or lying, or on the way there or back, stays in that mode while walking is asked, as the step
/// alone ends those; only a flight asked for takes it off. Entering a mode, and leaving fly-through outside blocks, take effect
/// at once. A kind with no fly-through part is never held, as it never flies through blocks. `asked` is
/// an admitted ask, so never a mode of `MorkModeAdmission::ByMovement`: the server denies those asks.
pub fn stepping_mode<S: Solids>(
    habitus: &MorkHabitus,
    state: &ActorState,
    asked: MorkMovementMode,
    solids: &S,
) -> MorkMovementMode {
    let held = match state.mode {
        MorkMovementMode::FlyThrough => {
            asked != state.mode && habitus.fly_through().is_some() && overlaps_solid(habitus, &state.position, solids)
        }
        MorkMovementMode::Climb
        | MorkMovementMode::LyingDown
        | MorkMovementMode::Prone
        | MorkMovementMode::GettingUp => asked == MorkMovementMode::Walk,
        MorkMovementMode::Walk | MorkMovementMode::Fly => false,
    };
    if held { state.mode } else { asked }
}

/// Whether the box of an actor of `habitus` at `position` overlaps a solid voxel of `solids`: the
/// test the walk's box makes, so an actor it holds fast is one this is true of.
pub fn overlaps_solid<S: Solids>(habitus: &MorkHabitus, position: &MorkPosition, solids: &S) -> bool {
    Collider::of(habitus, position.chunk, solids).overlaps(position.offset)
}

/// Whether an actor of `habitus` at `position` stands on something: the box's lowest face rests on a solid voxel
/// or a ladder's top, as a step's fall would find it, so that an actor placed there needs no tick to land. The
/// probe falls a few skins, enough to cross the layer boundary a box standing on a face is a skin above. Its
/// one caller places actors, which `step` then moves: it reads what `step` does, ladders included, unlike the
/// graph's solid-only probes.
pub fn rests_on<S: Solids + Ladders>(habitus: &MorkHabitus, position: &MorkPosition, solids: &S) -> bool {
    let mut offset = position.offset;
    Collider::of(habitus, position.chunk, solids).fall(&mut offset, -3.0 * SKIN)
}

/// Calls `each` with the voxels that bear an actor of `habitus` standing at `position`, as `rests_on` finds them:
/// the solid ones and the ladders' tops of the layer under its box.
pub fn bearing_voxels<S: Solids + Ladders>(
    habitus: &MorkHabitus,
    position: &MorkPosition,
    solids: &S,
    mut each: impl FnMut([i32; 3]),
) {
    let collider = Collider::of(habitus, position.chunk, solids);
    let offset = position.offset;
    for layer in collider.ends(Y, offset[Y] - 3.0 * SKIN).0..collider.ends(Y, offset[Y]).0 {
        collider.any_in_layer(offset, Y, layer, |voxel| {
            if solids.solid(voxel) || collider.is_run_top(voxel) {
                each(voxel);
            }
            false
        });
    }
}

/// Calls `each` with the solid voxels of the lowest layer above the box of an actor of `habitus` at `position` that
/// holds any over it, of the layers the box would enter on rising `rise` metres. A `rise` of none or less asks about
/// none.
pub fn overhead_voxels<S: Solids>(
    habitus: &MorkHabitus,
    position: &MorkPosition,
    rise: f32,
    solids: &S,
    mut each: impl FnMut([i32; 3]),
) {
    let collider = Collider::of(habitus, position.chunk, solids);
    let offset = position.offset;
    for layer in collider.ends(Y, offset[Y]).1 + 1..=collider.ends(Y, offset[Y] + rise).1 {
        let mut found = false;
        collider.any_in_layer(offset, Y, layer, |voxel| {
            if solids.solid(voxel) {
                found = true;
                each(voxel);
            }
            false
        });
        if found {
            return;
        }
    }
}

/// The facing of the ladder an actor of `habitus` told as `state` climbs, as one who is told only that it climbs
/// reads it from `solids`: none for an actor that does not climb, and none where no run within its reach holds it,
/// as where the chunk is not held. The wire tells the mode and not the ladder, which only the climber's own step
/// keeps.
pub fn ladder_seen<S: Solids + Ladders>(habitus: &MorkHabitus, state: &ActorState, solids: &S) -> Option<Facing> {
    climb::seen(habitus, state, solids)
}

/// The lowest and highest offset in the chunk at height `chunk_y` an actor of `height` may stand at
/// and keep its box within the world's heights, in metres.
#[allow(clippy::cast_possible_truncation)] // an offset within a few chunks of its frame, or the world's edge
fn height_limits(chunk_y: i32, height: f32) -> (f32, f32) {
    let metres = |voxels: i32| f64::from(voxels) * f64::from(VOXEL_METRES);
    let base = f64::from(chunk_y) * f64::from(CHUNK_EDGE_METRES);
    ((metres(MIN_Y) - base) as f32, (metres(MAX_Y) - f64::from(height) - base) as f32)
}

/// One tick of an actor flying through blocks: the velocity of a flier, and its box moved by it on
/// every axis with no voxel read, held only to the world's heights. It is never grounded.
fn pass_through(habitus: &MorkHabitus, part: &MorkFlight, dt: f32, state: &ActorState, input: MoveInput) -> ActorState {
    let mut velocity = flying(part, dt, state, input);
    let mut position = state.position.offset;
    for axis in [X, Z, Y] {
        position[axis] += velocity[axis] * dt;
    }
    let (lowest, highest) = height_limits(state.position.chunk[Y], habitus.height);
    if !(lowest..=highest).contains(&position[Y]) {
        position[Y] = position[Y].clamp(lowest, highest);
        velocity[Y] = 0.0;
    }
    placed(state, input, position, velocity, false)
}

/// The state after a step that left the actor at `position` in its chunk's frame, which may lie outside
/// the chunk. A step that leaves the numbers stops the actor where it stands, rather than carrying on at a
/// speed it cannot use.
fn placed(state: &ActorState, input: MoveInput, offset: [f32; 3], velocity: [f32; 3], grounded: bool) -> ActorState {
    match (MorkPosition { chunk: state.position.chunk, offset }).moved([0.0; 3]) {
        Some(position) => ActorState { position, velocity, grounded, yaw: input.yaw, pitch: input.pitch, ..*state },
        None => ActorState { velocity: [0.0; 3], yaw: input.yaw, pitch: input.pitch, ..*state },
    }
}

/// One tick of `state`, an actor of `habitus`, under `input`: `dt` seconds in the voxels `solids`
/// describes, in the actor's movement mode, which it keeps. A flier of a kind with no flight, or
/// one that flies through blocks of a kind with no such part, walks, as a mode is granted only to a
/// kind that has it. An actor that cannot be placed (a position outside the world's numbers) stays
/// where it is.
#[must_use]
pub fn step<S: Solids + Ladders>(
    habitus: &MorkHabitus,
    dt: f32,
    state: &ActorState,
    input: MoveInput,
    solids: &S,
) -> ActorState {
    let (state, input) = prone::stance(habitus, tick_hz_of(dt), state, input);
    let collider = Collider::of(habitus, state.position.chunk, solids);
    let entered = climb::enter(habitus, dt, &collider, &state, input);
    let mut state = entered.state;
    if state.mode == MorkMovementMode::Climb {
        match climb::hold(habitus, dt, &entered, input, &collider) {
            climb::Outcome::Climbing(next) => return next,
            climb::Outcome::Released(next) => state = next,
        }
    }
    let state = &state;
    if let Some(part) = habitus.fly_through().filter(|_| state.mode == MorkMovementMode::FlyThrough) {
        return pass_through(habitus, part, dt, state, input);
    }
    let flight = habitus.flight().filter(|_| state.mode == MorkMovementMode::Fly);
    let (mut velocity, step_height) = match flight {
        // A flier rises over a ledge rather than step onto it.
        Some(flight) => (flying(flight, dt, state, input), None),
        None => (walking(habitus, dt, state, input), state.grounded.then_some(habitus.step_height)),
    };

    let mut position = state.position.offset;
    for axis in [X, Z] {
        if collider.walk(&mut position, axis, velocity[axis] * dt, step_height) {
            velocity[axis] = 0.0;
        }
    }
    let stopped = collider.fall(&mut position, velocity[Y] * dt);
    // A flier hangs where nothing holds it, so standing on the ground is a walker's alone; a flier
    // that is on the floor at one tick and not the next, as it stops sinking, would flicker.
    let grounded = flight.is_none() && stopped && velocity[Y] <= 0.0;
    if stopped {
        velocity[Y] = 0.0;
    }

    placed(state, input, collider.carried(position), velocity, grounded)
}

/// Finds a jump's apex height from `start_y`, capped at `max_y` and bounded to at most
/// `MAX_JUMP_APEX_STEPS` discrete tick iterations (falling back to the exact arithmetic-series
/// sum of the remaining upward ticks when gravity is very low). Returns `(apex_y, steps_taken)`.
pub(crate) fn jump_apex_y(start_y: f32, max_y: f32, habitus: &MorkHabitus, dt: f32) -> (f32, u32) {
    let mut apex_y = start_y;
    let mut vy = habitus.jump_speed;
    let drop = habitus.gravity * dt;
    let mut steps = 0;
    if drop > 0.0 && apex_y < max_y {
        while steps < MAX_JUMP_APEX_STEPS {
            let next_vy = (vy - drop).max(-habitus.terminal_speed);
            if next_vy <= 0.0 || next_vy >= vy {
                vy = 0.0;
                break;
            }
            vy = next_vy;
            apex_y += vy * dt;
            steps += 1;
            if apex_y >= max_y {
                apex_y = max_y;
                vy = 0.0;
                break;
            }
        }
        if vy > 0.0 && apex_y < max_y {
            let remaining_ticks = (f64::from(vy) / f64::from(drop)).ceil() - 1.0;
            if remaining_ticks > 0.0 {
                let remaining_rise = remaining_ticks
                    * (f64::from(vy) - f64::midpoint(remaining_ticks, 1.0) * f64::from(drop))
                    * f64::from(dt);
                #[allow(clippy::cast_possible_truncation, reason = "clamped to max_y within a few chunks")]
                let capped = (f64::from(apex_y) + remaining_rise).min(f64::from(max_y)) as f32;
                apex_y = capped;
            }
        }
    }
    (apex_y, steps)
}

/// Whether a grounded walker of `habitus` at `state` wanting `input` is horizontally blocked by a
/// step that a jump of `habitus` can clear (with headroom on top), and that `habitus.step_height`
/// does not already walk up (D-4DJW22T654YXHX4K). Probing stays inside the `STEP_REACH_CHUNKS`
/// resident neighbourhood above the actor's chunk.
#[must_use]
pub fn jump_clears_step<S: Solids>(
    habitus: &MorkHabitus,
    dt: f32,
    state: &ActorState,
    input: MoveInput,
    solids: &S,
) -> bool {
    if !state.grounded
        || state.mode != MorkMovementMode::Walk
        || habitus.jump_speed <= 0.0
        || habitus.air_acceleration <= 0.0
        || (input.forward == 0 && input.strafe == 0)
    {
        return false;
    }
    let velocity = walking(habitus, dt, state, MoveInput { jump: false, ..input });
    let (dx, dz) = (velocity[X] * dt, velocity[Z] * dt);
    if dx == 0.0 && dz == 0.0 {
        return false;
    }
    let collider = Collider::of(habitus, state.position.chunk, solids);
    let before = state.position.offset;
    let mut walked = before;
    let step_height = Some(habitus.step_height);
    let blocked_x = collider.walk(&mut walked, X, dx, step_height);
    let blocked_z = collider.walk(&mut walked, Z, dz, step_height);
    if !blocked_x && !blocked_z {
        return false;
    }
    let max_y = MAX_JUMP_NEIGHBOURHOOD_M - habitus.height;
    let (apex_y, _) = jump_apex_y(before[Y], max_y, habitus, dt);
    let first_layer = floor_layer(before[Y]) + 1;
    debug_assert!(apex_y <= max_y, "jump_apex_y caps the apex at max_y, above any grounded start");
    let last_layer = floor_layer(apex_y - SKIN);
    for layer in first_layer..=last_layer {
        let mut lifted = before;
        lifted[Y] = layer_start(layer) + SKIN;
        if collider.overlaps(lifted) {
            break;
        }
        let mut test = lifted;
        let now_blocked_x = collider.slide(&mut test, X, dx);
        let now_blocked_z = collider.slide(&mut test, Z, dz);
        if (blocked_x && !now_blocked_x) || (blocked_z && !now_blocked_z) {
            return true;
        }
    }
    false
}

/// The voxel columns either side of its own that the box of an actor of `habitus` in the middle of
/// a voxel reaches into, with a hair's breadth ignored as `Collider::layers` does: content bounds
/// the radius to a few metres.
pub fn reach_columns(habitus: &MorkHabitus) -> i32 {
    #[allow(clippy::cast_possible_truncation)]
    let reach = ((habitus.radius - VOXEL_METRES / 2.0 - SKIN) / VOXEL_METRES).ceil().max(0.0) as i32;
    reach
}

/// An actor of `habitus` standing in the middle of the voxel column (`x`, `z`), on the highest
/// solid voxel of the columns its box covers there with room above it for the box, inside the
/// world, and resting on it as a step leaves an actor that stands: nothing solid is in its box, so
/// it neither falls nor is stopped where it stands. `top(x, z, below)` gives the highest solid voxel
/// of a column below the height `below`, or one under `MIN_Y` where there is none, and `solid(x, y,
/// z)` says whether a voxel is. Where no solid voxel of the covered columns has that room, the actor
/// stands nowhere, `None`: the world's floor is no ground, since what `top` leaves out under the
/// columns may be solid there, as rock under the ground a caller counts is.
pub fn stand(
    habitus: &MorkHabitus,
    x: i32,
    z: i32,
    mut top: impl FnMut(i32, i32, i32) -> i32,
    mut solid: impl FnMut(i32, i32, i32) -> bool,
) -> Option<ActorState> {
    let reach = reach_columns(habitus);
    // The voxels the box is tall; content bounds it to a few metres.
    #[allow(clippy::cast_possible_truncation)]
    let tall = (habitus.height / VOXEL_METRES).ceil().max(1.0) as i32;
    let covered = move || (-reach..=reach).flat_map(move |dz| (-reach..=reach).map(move |dx| (x + dx, z + dz)));
    let mut below = MAX_Y;
    let under = loop {
        let under = covered().map(|(x, z)| top(x, z, below)).max().expect("a box covers its own column");
        if under < MIN_Y {
            return None;
        }
        // Nothing of the covered columns is solid from over `under` to `below`; the lowest voxel the
        // box would reach into past that which is solid, or past the world.
        let blocked = (under + 1..=under + tall)
            .filter(|&y| y >= below)
            .find(|&y| y >= MAX_Y || covered().any(|(x, z)| solid(x, y, z)));
        match blocked {
            None => break under,
            // A box under what blocks this one stands lower than it by its height at least.
            Some(blocked) => below = blocked - tall,
        }
    };
    let position = MorkPosition::of_voxel_centre([x, under + 1, z])
        .moved([0.0, SKIN - VOXEL_METRES / 2.0, 0.0])
        .expect("a voxel of the world is a position");
    Some(ActorState { position, grounded: true, ..ActorState::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::MorkClimbing;
    use crate::content::tests_support::{base_habitus, base_shared, test_shared};
    use crate::world::block::{MORK_SHAPE_LADDER_FIRST, MorkBlockTable};
    use crate::world::coords::VoxelPos;
    use crate::world::hash::{OFFSET_BASIS, fnv1a_step};
    use crate::world::worldgen::{Building, MorkShape, MorkWorldgen, block_at, plot_building};

    pub(super) const DT: f32 = 1.0 / 30.0;

    #[test]
    fn a_placement_leaves_no_hold_of_a_ladder_nor_a_grab_waiting() {
        let held = ActorState {
            mode: MorkMovementMode::Climb,
            grab_pending: true,
            ladder: Some(Facing::of_shape(1).unwrap()),
            ..standing_at(4.0, 4.0)
        };
        let placed = held.unattached();
        assert_eq!((placed.mode, placed.grab_pending, placed.ladder), (MorkMovementMode::Walk, false, None));
        let flying = ActorState { mode: MorkMovementMode::Fly, grab_pending: true, ..held };
        assert_eq!(flying.unattached().mode, MorkMovementMode::Fly, "only a ladder's mode is taken back");
        assert_eq!(placed.position, held.position);
    }

    #[test]
    fn a_step_is_the_tick_rates_share_of_a_second_and_a_rate_out_of_bounds_the_nearest_there_is() {
        assert_eq!(step_seconds(30).to_bits(), DT.to_bits());
        assert_eq!(step_seconds(0), 1.0, "no rate yet");
        assert_eq!(step_seconds(u32::MAX).to_bits(), (1.0 / f32::from(u16::MAX)).to_bits());
    }

    /// Voxels given as boxes of solid, in world voxel coordinates, inside chunk (0, 0, 0)'s frame
    /// and beyond: a floor, and whatever a test builds on it.
    pub(super) struct Scene {
        pub(super) solid: Vec<([i32; 3], [i32; 3])>,
        /// Ladder voxels, each facing +z.
        pub(super) ladders: Vec<[i32; 3]>,
    }

    impl Solids for Scene {
        fn solid(&self, voxel: [i32; 3]) -> bool {
            self.solid.iter().any(|(low, high)| (0..3).all(|axis| (low[axis]..=high[axis]).contains(&voxel[axis])))
        }
    }

    impl Ladders for Scene {
        fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
            self.ladders.contains(&voxel).then(|| Facing::of_shape(MORK_SHAPE_LADDER_FIRST)).flatten()
        }
    }

    /// A floor whose top face is at world y = 4 m (voxel layers below 8), wide enough for any test.
    pub(super) fn floor() -> Scene {
        Scene { solid: vec![([-64, -64, -64], [64, 7, 64])], ladders: Vec::new() }
    }

    pub(super) fn habitus() -> MorkHabitus {
        crate::content::tests_support::test_habitus()
    }

    pub(super) const FLOOR_Y: f32 = 4.0;

    pub(super) fn standing_at(x: f32, z: f32) -> ActorState {
        let position =
            MorkPosition { chunk: [0, 0, 0], offset: [x, 0.0, z] }.moved([0.0, FLOOR_Y + SKIN, 0.0]).expect("a place");
        ActorState { position, grounded: true, ..ActorState::default() }
    }

    pub(super) fn run(scene: &(impl Solids + Ladders), state: ActorState, input: MoveInput, ticks: u32) -> ActorState {
        run_as(&habitus(), scene, state, input, ticks)
    }

    pub(super) fn run_as(
        habitus: &MorkHabitus,
        scene: &(impl Solids + Ladders),
        mut state: ActorState,
        input: MoveInput,
        ticks: u32,
    ) -> ActorState {
        for _ in 0..ticks {
            state = step(habitus, DT, &state, input, scene);
        }
        state
    }

    pub(super) fn metres(state: &ActorState) -> [f32; 3] {
        MorkPosition::default().to(&state.position)
    }

    pub(super) const FORWARD: MoveInput = MoveInput { forward: 127, ..MoveInput::neutral() };

    #[test]
    fn an_actor_on_the_floor_stays_on_it() {
        let state = run(&floor(), standing_at(4.0, 4.0), MoveInput::default(), 30);
        assert!(state.grounded);
        assert!((metres(&state)[Y] - (FLOOR_Y + SKIN)).abs() < 1e-5);
    }

    #[test]
    fn an_actor_stood_on_a_column_rests_on_the_highest_its_box_covers_and_stays_there() {
        // A post in the next column, which the box reaches into, two voxels over the floor, and a
        // taller one two columns over, which it does not.
        let mut scene = floor();
        scene.solid.push(([5, 8, 4], [5, 9, 4]));
        scene.solid.push(([6, 8, 4], [6, 30, 4]));
        let stood = stand(&habitus(), 4, 4, top_of(&scene), solid_of(&scene)).expect("room on the post");
        assert!(stood.grounded);
        assert!((metres(&stood)[Y] - (5.0 + SKIN)).abs() < 1e-5, "on the post's top face, not {}", metres(&stood)[Y]);
        assert!((metres(&stood)[X] - 2.25).abs() < 1e-5 && (metres(&stood)[Z] - 2.25).abs() < 1e-5, "its own column");
        let still = run(&scene, stood, MoveInput::default(), 30);
        assert_eq!(still.position, stood.position, "it neither falls nor is pushed");
        assert!(still.grounded);
    }

    /// The highest solid voxel of a column of `scene` below a height, as `stand` asks.
    fn top_of(scene: &Scene) -> impl FnMut(i32, i32, i32) -> i32 + '_ {
        |x, z, below| (MIN_Y..below).rev().find(|&y| scene.solid([x, y, z])).unwrap_or(MIN_Y - 1)
    }

    fn solid_of(scene: &Scene) -> impl FnMut(i32, i32, i32) -> bool + '_ {
        |x, y, z| scene.solid([x, y, z])
    }

    /// The voxel layer an actor's feet are in.
    fn feet(state: &ActorState) -> i32 {
        state.position.voxel()[Y]
    }

    /// The voxels an actor of the test habitus is tall.
    fn tall() -> i32 {
        #[allow(clippy::cast_possible_truncation)]
        let tall = (habitus().height / VOXEL_METRES).ceil() as i32;
        tall
    }

    #[test]
    fn an_actor_stood_under_a_roof_at_the_top_of_the_world_stands_under_it() {
        // A roof over the box three voxels short of the world's top, which has no room over it,
        // over a slab above the floor.
        let mut scene = floor();
        scene.solid.push(([3, MAX_Y - 3, 3], [5, MAX_Y - 3, 5]));
        scene.solid.push(([3, 30, 3], [5, 30, 5]));
        let stood = stand(&habitus(), 4, 4, top_of(&scene), solid_of(&scene)).expect("room under the roof");
        assert_eq!(feet(&stood), 31, "on the slab under the roof, the highest ground with room");
        let still = run(&scene, stood, MoveInput::default(), 30);
        assert_eq!(still.position, stood.position, "it stands where it is put");
    }

    #[test]
    fn an_actor_stood_by_a_pillar_to_the_top_of_the_world_stands_nowhere() {
        // A pillar from the world's bottom to its last voxel in a column the box covers: no ground
        // of the box's columns has room for it, and the world's floor, which the pillar stands in,
        // is no ground.
        let mut scene = floor();
        scene.solid.push(([5, MIN_Y, 4], [5, MAX_Y - 1, 4]));
        assert_eq!(stand(&habitus(), 4, 4, top_of(&scene), solid_of(&scene)), None);
        let beside = stand(&habitus(), 7, 4, top_of(&scene), solid_of(&scene)).expect("room past the box's reach");
        assert_eq!(feet(&beside), 8, "on the floor beside the pillar");
        assert!(feet(&beside) + tall() <= MAX_Y && beside.grounded && beside.position.is_valid());
    }

    #[test]
    fn an_actor_stood_over_nothing_stands_nowhere() {
        let nothing = Scene { solid: Vec::new(), ladders: Vec::new() };
        assert_eq!(stand(&habitus(), 4, 4, top_of(&nothing), solid_of(&nothing)), None);
    }

    #[test]
    fn an_actor_walks_at_the_walk_speed() {
        let habitus = habitus();
        let state = run(&floor(), standing_at(4.0, 1.0), FORWARD, 30);
        let walked = metres(&state)[Z] - 1.0;
        let ramp = habitus.walk_speed * habitus.walk_speed / (2.0 * habitus.ground_acceleration);
        assert!((walked - (habitus.walk_speed - ramp)).abs() < 0.2, "walked {walked} m in a second");
    }

    #[test]
    fn coasting_is_the_way_walking_goes_on_with_nothing_asked_along() {
        for (ground, air) in [(30.0, 4.0), (40.0, 8.0), (1000.0, 0.5)] {
            let habitus = MorkHabitus { ground_acceleration: ground, air_acceleration: air, ..habitus() };
            for tick_hz in [1, 2, 10, 20, 30, 60, 144, 1000] {
                let dt = step_seconds(tick_hz);
                for grounded in [true, false] {
                    for speed in [0.0, 0.02, 0.5, 1.0, 1.5, 2.999, 3.0, 5.7, 12.0_f32] {
                        for speed in [speed, -speed] {
                            let mut state =
                                ActorState { velocity: [speed, 0.0, 0.0], grounded, ..ActorState::default() };
                            let mut way = 0.0;
                            while state.velocity[X] != 0.0 {
                                state.velocity = walking(&habitus, dt, &state, MoveInput::default());
                                way += state.velocity[X] * dt;
                            }
                            let said = coasting(&habitus, dt, grounded, speed);
                            assert!(
                                (said - way).abs() <= 1e-6 + 5e-4 * way.abs(),
                                "{ground} and {air} at {tick_hz} Hz, grounded {grounded}, {speed}: {said}, walked {way}"
                            );
                        }
                    }
                }
            }
        }
        // A kind that loses no speed off the ground never comes to rest there.
        let floating = MorkHabitus { air_acceleration: 0.0, ..habitus() };
        assert_eq!(coasting(&floating, 0.1, false, -1.0), f32::NEG_INFINITY);
        assert_eq!(coasting(&floating, 0.1, false, 0.0).to_bits(), 0.0_f32.to_bits());
    }

    #[test]
    fn walking_diagonally_is_no_faster() {
        let diagonal = MoveInput { forward: 127, strafe: 127, ..FORWARD };
        let state = run(&floor(), standing_at(4.0, 4.0), diagonal, 60);
        let [vx, _, vz] = state.velocity;
        assert!((vx.hypot(vz) - habitus().walk_speed).abs() < 1e-3);
    }

    #[test]
    fn yaw_turns_the_way_forward_points() {
        let east = MoveInput { yaw: 16384, ..FORWARD };
        let state = run(&floor(), standing_at(1.0, 4.0), east, 30);
        assert!(metres(&state)[X] > 3.0 && (metres(&state)[Z] - 4.0).abs() < 1e-3);
    }

    #[test]
    fn pitch_is_where_the_actor_looks_and_moves_nothing() {
        let level = run(&floor(), standing_at(4.0, 1.0), FORWARD, 30);
        for pitch in [MAX_PITCH, 4000, -MAX_PITCH] {
            let pitched = run(&floor(), standing_at(4.0, 1.0), MoveInput { pitch, ..FORWARD }, 30);
            assert_eq!(pitched.pitch, pitch);
            assert_eq!((pitched.position, pitched.velocity), (level.position, level.velocity));
        }
        assert!((pitch_radians(MAX_PITCH) - std::f32::consts::FRAC_PI_2).abs() < 1e-6, "a quarter turn is straight up");
        assert!(pitch_is_valid(MAX_PITCH) && pitch_is_valid(-MAX_PITCH));
        assert!(!pitch_is_valid(MAX_PITCH + 1) && !pitch_is_valid(-MAX_PITCH - 1));
    }

    #[test]
    fn a_wall_stops_an_actor_and_it_slides_along_it() {
        // A wall across z = 6 m, 2.5 m tall.
        let mut scene = floor();
        scene.solid.push(([-64, 8, 12], [64, 12, 12]));
        let state = run(&scene, standing_at(4.0, 4.0), FORWARD, 60);
        assert!(metres(&state)[Z] < 6.0 - habitus().radius + 0.01, "stopped by the wall");
        assert!(metres(&state)[Z] > 6.0 - habitus().radius - 0.05, "right up to it");
        assert_eq!(state.velocity[Z], 0.0);

        let aslant = MoveInput { forward: 127, strafe: -127, ..FORWARD };
        let slid = run(&scene, standing_at(4.0, 4.0), aslant, 60);
        assert!(metres(&slid)[Z] < 6.0, "still outside the wall");
        assert!((metres(&slid)[X] - 4.0).abs() > 2.0, "carried along it");
    }

    #[test]
    fn a_ledge_of_a_voxel_is_stepped_onto_and_one_of_two_is_a_wall() {
        let mut scene = floor();
        scene.solid.push(([-64, 8, 12], [64, 8, 64]));
        let climbed = run(&scene, standing_at(4.0, 4.0), FORWARD, 60);
        assert!(metres(&climbed)[Z] > 6.5, "up and over the half-metre ledge");
        assert!((metres(&climbed)[Y] - (FLOOR_Y + 0.5 + SKIN)).abs() < 1e-3, "standing on it");
        assert!(climbed.grounded);

        scene.solid.push(([-64, 9, 12], [64, 9, 64]));
        let blocked = run(&scene, standing_at(4.0, 4.0), FORWARD, 60);
        assert!(metres(&blocked)[Z] < 6.0, "a metre is too high to step");
    }

    #[test]
    fn a_ledge_with_a_low_ceiling_over_it_is_not_stepped_onto() {
        let mut scene = floor();
        scene.solid.push(([-64, 8, 12], [64, 8, 64]));
        scene.solid.push(([-64, 10, 12], [64, 10, 64]));
        let state = run(&scene, standing_at(4.0, 4.0), FORWARD, 60);
        assert!(metres(&state)[Z] < 6.0, "the actor does not fit under the ceiling");
    }

    #[test]
    fn jump_clears_step_jumps_only_when_blocked_and_habitus_can_clear_it() {
        let run_climbing = |habitus: &MorkHabitus, scene: &Scene, mut state: ActorState, ticks: u32| {
            let mut jumped = false;
            for _ in 0..ticks {
                let jump = jump_clears_step(habitus, DT, &state, FORWARD, scene);
                jumped |= jump;
                state = step(habitus, DT, &state, MoveInput { jump, ..FORWARD }, scene);
            }
            (state, jumped)
        };

        // Flat ground: never jumps.
        let (_, jumped) = run_climbing(&habitus(), &floor(), standing_at(4.0, 4.0), 30);
        assert!(!jumped, "flat ground needs no jump");

        // One-voxel ledge with step_height 0.6 m: walked, never jumped (D-4DJW22T654YXHX4K).
        let mut one_voxel = floor();
        one_voxel.solid.push(([-64, 8, 12], [64, 8, 64]));
        let (climbed, jumped) = run_climbing(&habitus(), &one_voxel, standing_at(4.0, 4.0), 60);
        assert!(!jumped, "normal step_height walks up one voxel without jumping");
        assert!(metres(&climbed)[Z] > 6.5 && (metres(&climbed)[Y] - (FLOOR_Y + 0.5 + SKIN)).abs() < 1e-3);

        // One-voxel ledge with step_height 0.3 m (cannot auto-step): jumps and lands on top.
        let low_step = MorkHabitus { step_height: 0.3, jump_speed: 6.0, air_acceleration: 4.0, ..habitus() };
        let (climbed, jumped) = run_climbing(&low_step, &one_voxel, standing_at(4.0, 4.0), 60);
        assert!(jumped, "blocked by one-voxel ledge with low step_height, so jumps");
        assert!(metres(&climbed)[Z] > 6.5, "cleared one-voxel ledge, z={}", metres(&climbed)[Z]);
        assert!((metres(&climbed)[Y] - (FLOOR_Y + 0.5 + SKIN)).abs() < 1e-3 && climbed.grounded);

        // One-voxel ledge with low ceiling over it: does not jump.
        let mut low_ceiling = one_voxel;
        low_ceiling.solid.push(([-64, 11, 12], [64, 11, 64]));
        let (blocked, jumped) = run_climbing(&low_step, &low_ceiling, standing_at(4.0, 4.0), 60);
        assert!(!jumped, "no headroom over the ledge, so does not jump");
        assert!(metres(&blocked)[Z] < 6.0);

        // Two-voxel ledge (1.0 m): jump_speed 8.0 clears it; jump_speed 6.0 (apex ~0.65 m) does not jump.
        let mut two_voxel = floor();
        two_voxel.solid.push(([-64, 8, 12], [64, 9, 64]));
        let (climbed, jumped) = run_climbing(&habitus(), &two_voxel, standing_at(4.0, 4.0), 60);
        assert!(jumped, "jump_speed 8.0 clears a two-voxel ledge");
        assert!(metres(&climbed)[Z] > 6.5 && (metres(&climbed)[Y] - (FLOOR_Y + 1.0 + SKIN)).abs() < 1e-3);

        let weak_jump = MorkHabitus { jump_speed: 6.0, ..habitus() };
        let (blocked, jumped) = run_climbing(&weak_jump, &two_voxel, standing_at(4.0, 4.0), 60);
        assert!(!jumped, "jump_speed 6.0 cannot clear 1.0 m, so does not jump");
        assert!(metres(&blocked)[Z] < 6.0);

        // Three-voxel wall (1.5 m): jump_speed 8.0 (apex ~1.20 m) cannot clear it, does not jump.
        let mut three_voxel = floor();
        three_voxel.solid.push(([-64, 8, 12], [64, 10, 64]));
        let (blocked, jumped) = run_climbing(&habitus(), &three_voxel, standing_at(4.0, 4.0), 60);
        assert!(!jumped, "three-voxel wall exceeds jump apex, so does not jump");
        assert!(metres(&blocked)[Z] < 6.0);
    }

    #[test]
    fn jump_clears_step_bounds_apex_steps_and_height_for_low_gravity_habitus() {
        use std::cell::Cell;

        struct SpySolids<'a> {
            inner: &'a Scene,
            calls: Cell<usize>,
            max_y: Cell<i32>,
        }

        impl Solids for SpySolids<'_> {
            fn solid(&self, voxel: [i32; 3]) -> bool {
                self.calls.set(self.calls.get() + 1);
                if voxel[Y] > self.max_y.get() {
                    self.max_y.set(voxel[Y]);
                }
                self.inner.solid(voxel)
            }
        }

        // Valid low-gravity high-jump content: jump_speed = 64.0, gravity = 3e-4.
        let low_grav = MorkHabitus { jump_speed: 64.0, gravity: 3e-4, ..habitus() };
        assert_eq!(low_grav.validate(), Ok(()));
        assert_eq!(low_grav.validate_against_tick(30), Ok(()));

        // Walk right up to a tall wall that extends past chunk cy + 1.
        let mut tall_wall = floor();
        tall_wall.solid.push(([-64, 8, 12], [64, 80, 64]));
        let at_wall = run(&tall_wall, standing_at(4.0, 4.0), FORWARD, 30);
        let max_y = MAX_JUMP_NEIGHBOURHOOD_M - low_grav.height;
        let (apex_y, steps) = jump_apex_y(at_wall.position.offset[Y], max_y, &low_grav, DT);
        assert!(steps <= MAX_JUMP_APEX_STEPS, "apex loop must stay bounded ({steps} > {MAX_JUMP_APEX_STEPS})");
        assert!((apex_y - max_y).abs() < 1e-5, "apex capped at resident neighbourhood top ({apex_y} vs {max_y})");

        let spy = SpySolids { inner: &tall_wall, calls: Cell::new(0), max_y: Cell::new(i32::MIN) };
        assert!(
            !jump_clears_step(&low_grav, DT, &at_wall, FORWARD, &spy),
            "wall above cy + 1 is not probed past reach"
        );
        let top_held_voxel =
            (at_wall.position.chunk[Y] + STEP_REACH_CHUNKS + 1) * i32::try_from(EDGE).expect("edge") - 1;
        assert!(
            spy.max_y.get() <= top_held_voxel,
            "probed voxel y={} past held neighbourhood top {top_held_voxel}",
            spy.max_y.get()
        );
        assert!(spy.calls.get() < 10_000, "voxel queries must stay bounded, got {}", spy.calls.get());

        // A high ledge inside cy + 1 is still cleared without exceeding the held neighbourhood.
        let mut high_ledge = floor();
        high_ledge.solid.push(([-64, 8, 12], [64, 20, 64]));
        let spy_ledge = SpySolids { inner: &high_ledge, calls: Cell::new(0), max_y: Cell::new(i32::MIN) };
        assert!(jump_clears_step(&low_grav, DT, &at_wall, FORWARD, &spy_ledge), "high ledge inside cy + 1 is cleared");
        assert!(spy_ledge.max_y.get() <= top_held_voxel);

        // Slow-climb low-gravity habitus at 1000 Hz exercises the step cap + closed-form tail.
        let slow_climb = MorkHabitus { jump_speed: 0.05, gravity: 1e-5, ..habitus() };
        let dt_1000 = step_seconds(1000);
        let (slow_apex, slow_steps) = jump_apex_y(at_wall.position.offset[Y], max_y, &slow_climb, dt_1000);
        assert_eq!(slow_steps, MAX_JUMP_APEX_STEPS, "slow-climb loop hits the step bound and uses closed-form tail");
        assert!((slow_apex - max_y).abs() < 1e-5, "closed-form tail still caps at resident neighbourhood top");
    }

    #[test]
    fn jump_apex_tail_below_the_cap_sums_the_remaining_rise() {
        // Valid content whose jump rises 999 ticks at 1000 Hz, past the step bound and far short of
        // the cap, so the closed-form tail decides the apex.
        let slow_fall = MorkHabitus { jump_speed: 1.0, gravity: 1.0, ..habitus() };
        assert_eq!(slow_fall.validate_against_tick(1000), Ok(()));
        let dt = step_seconds(1000);
        let start = standing_at(4.0, 4.0).position.offset[Y];
        let max_y = MAX_JUMP_NEIGHBOURHOOD_M - slow_fall.height;
        let (apex_y, steps) = jump_apex_y(start, max_y, &slow_fall, dt);
        assert_eq!(steps, MAX_JUMP_APEX_STEPS, "the step bound hands the rest of the rise to the tail");

        // The reference: the same rising ticks summed one by one in f64, speed first, then the rise.
        let (drop, dt) = (f64::from(slow_fall.gravity * dt), f64::from(dt));
        let mut reference = 0.0;
        let mut speed = f64::from(slow_fall.jump_speed) - drop;
        while speed > 0.0 {
            reference += speed * dt;
            speed -= drop;
        }
        assert!(reference < 0.6, "the reference apex is well under the cap ({reference})");
        let rise = f64::from(apex_y - start);
        assert!((rise - reference).abs() < 1e-4, "tail rise {rise} against the summed ticks {reference}");
    }

    #[test]
    fn an_actor_rests_on_a_solid_voxel_or_a_runs_top_only_where_the_step_would_find_it_standing() {
        let (habitus, scene) = (habitus(), floor_with_ladder(8..=9));
        let on_top = standing_at(4.25, 4.25).position.moved([0.0, 1.0, 0.0]).expect("a place");
        assert!(rests_on(&habitus, &on_top, &scene), "on a run's top face, 5 m up");
        let inside_run = standing_at(4.25, 4.25).position.moved([0.0, 0.5, 0.0]).expect("a place");
        assert!(!rests_on(&habitus, &inside_run, &scene), "not inside the run, under its top");
        let scene = floor();
        assert!(rests_on(&habitus, &standing_at(4.0, 4.0).position, &scene), "on the floor");
        let hovering = standing_at(4.0, 4.0).position.moved([0.0, 0.25, 0.0]).expect("a place");
        assert!(!rests_on(&habitus, &hovering, &scene), "a quarter metre over it");
        let over_the_edge = standing_at(80.0, 4.0).position;
        assert!(!rests_on(&habitus, &over_the_edge, &scene), "past the floor's edge");
        let landed = run(&scene, ActorState { position: hovering, ..ActorState::default() }, MoveInput::default(), 30);
        assert!(landed.grounded && rests_on(&habitus, &landed.position, &scene), "where a step lands it");
    }

    #[test]
    fn an_actor_off_an_edge_falls_and_lands_on_what_is_below() {
        let mut scene = floor();
        scene.solid.clear();
        scene.solid.push(([-64, -64, -64], [64, 7, 4]));
        scene.solid.push(([-64, -64, 5], [64, -20, 64]));
        let mut state = standing_at(4.0, 1.0);
        let habitus = habitus();
        let mut fell = false;
        for _ in 0..120 {
            state = step(&habitus, DT, &state, FORWARD, &scene);
            fell |= !state.grounded;
        }
        assert!(fell, "off the edge there was a fall");
        assert!(state.grounded);
        assert!((metres(&state)[Y] + 9.5 - SKIN).abs() < 1e-3, "landed on the floor at -9.5 m");
    }

    /// The floor, and ladder voxels facing +z at `layers`, in voxel column (8, 8): x and z from 4 m to 4.5 m.
    fn floor_with_ladder(layers: impl IntoIterator<Item = i32>) -> Scene {
        Scene { ladders: layers.into_iter().map(|layer| [8, layer, 8]).collect(), ..floor() }
    }

    /// A body of `habitus` let go with its feet `feet` metres above the floor's face, centred at `x`, `z`.
    fn dropped_at(x: f32, z: f32, feet: f32) -> ActorState {
        let state = standing_at(x, z);
        ActorState { position: state.position.moved([0.0, feet, 0.0]).expect("a place"), grounded: false, ..state }
    }

    #[test]
    fn a_body_dropped_onto_a_runs_top_lands_and_stands_on_it() {
        // Three voxels of ladder, 4 m to 5.5 m: the top face is at 5.5 m.
        let scene = floor_with_ladder(8..=10);
        let landed = run(&scene, dropped_at(4.25, 4.25, 3.0), MoveInput::default(), 60);
        assert!(landed.grounded, "it stands");
        assert!((metres(&landed)[Y] - (5.5 + SKIN)).abs() < 1e-4, "on the top face: {}", metres(&landed)[Y]);
        let stood = run(&scene, landed, MoveInput::default(), 30);
        assert_eq!(stood.position, landed.position, "and stays");
    }

    #[test]
    fn a_body_walks_over_a_runs_top_and_is_not_lifted_onto_it() {
        // A body on the floor walks through the ladder's lower voxels, as it does through air.
        let scene = floor_with_ladder(8..=10);
        let walked = run(&scene, standing_at(4.25, 2.0), FORWARD, 60);
        assert!(metres(&walked)[Z] > 5.0, "through the ladder's column: {}", metres(&walked)[Z]);
        assert!((metres(&walked)[Y] - (FLOOR_Y + SKIN)).abs() < 1e-4, "on the floor still");
    }

    #[test]
    fn a_body_walks_from_a_platform_onto_a_flush_runs_top_and_across_it() {
        // A platform to x = 4 m, a voxel above the floor, and the tops of single ladder voxels flush with it from
        // there on, three across in z: past x = 4.3 m no solid is under the box, and only the ladder holds it.
        let mut scene = floor();
        scene.solid.push(([-64, 8, -64], [7, 8, 64]));
        scene.ladders = (8..=13).flat_map(|x| (7..=9).map(move |z| [x, 8, z])).collect();
        let habitus = habitus();
        let east = MoveInput { yaw: 16_384, ..FORWARD };
        let mut state = standing_at(2.0, 4.25);
        state.position = state.position.moved([0.0, 0.5, 0.0]).expect("a place");
        let height = metres(&state)[Y];
        let mut held_by_ladder_only = 0;
        for _ in 0..30 {
            state = step(&habitus, DT, &state, east, &scene);
            let mut probe = state.position.offset;
            let on_solid = Collider::of(&habitus, state.position.chunk, &scene).slide(&mut probe, Y, -3.0 * SKIN);
            held_by_ladder_only += u32::from(!on_solid);
            assert!(state.grounded, "grounded at x = {}", metres(&state)[X]);
            assert!((metres(&state)[Y] - height).abs() < 1e-5, "at one height");
        }
        assert!(held_by_ladder_only > 0 && metres(&state)[X] > 4.5, "it crossed on the ladder alone");
    }

    #[test]
    fn a_body_below_a_runs_top_falls_through_the_ladder_to_the_ground() {
        let scene = floor_with_ladder(8..=10);
        // Its feet are inside the top voxel, under the top face: the voxel is no floor to it.
        let inside = run(&scene, dropped_at(4.25, 4.25, 1.2), MoveInput::default(), 60);
        assert!(inside.grounded && (metres(&inside)[Y] - (FLOOR_Y + SKIN)).abs() < 1e-4, "{}", metres(&inside)[Y]);
        // A voxel with another of its run above it is no floor either, even to a body that stands inside it.
        let lower = floor_with_ladder([8, 9]);
        let through = run(&lower, dropped_at(4.25, 4.25, 0.2), MoveInput::default(), 60);
        assert!((metres(&through)[Y] - (FLOOR_Y + SKIN)).abs() < 1e-4, "{}", metres(&through)[Y]);
        let onto = run(&lower, dropped_at(4.25, 4.25, 2.0), MoveInput::default(), 60);
        assert!((metres(&onto)[Y] - (5.0 + SKIN)).abs() < 1e-4, "while from above the run bears at its top face");
        // A voxel with a gap above it is a run of its own.
        let apart = floor_with_ladder([8, 10]);
        let first = run(&apart, dropped_at(4.25, 4.25, 0.6), MoveInput::default(), 60);
        assert!((metres(&first)[Y] - (4.5 + SKIN)).abs() < 1e-4, "the lower run's top: {}", metres(&first)[Y]);
    }

    #[test]
    fn a_jump_rises_through_a_top_from_below_and_comes_down_on_it() {
        // One voxel of ladder, 0.5 m up from the floor: its top face at 4.5 m, within the jump's rise.
        let scene = floor_with_ladder([8]);
        let jump = MoveInput { jump: true, ..MoveInput::default() };
        let mut state = run(&scene, standing_at(4.25, 4.25), jump, 1);
        let mut highest = metres(&state)[Y];
        for _ in 0..90 {
            state = step(&habitus(), DT, &state, MoveInput::default(), &scene);
            highest = highest.max(metres(&state)[Y]);
        }
        assert!(highest > 4.5 + SKIN + 0.1, "it rose through the top: to {highest}");
        assert!(state.grounded && (metres(&state)[Y] - (4.5 + SKIN)).abs() < 1e-4, "and came down on it");
    }

    #[test]
    fn a_box_over_a_gap_beside_a_top_stands_on_the_top_by_what_it_overlaps() {
        // The top's column spans x 4 m to 4.5 m, and the gap beside it x 3.5 m to 4 m. A box of 0.6 m centred
        // at 3.8 m spans 3.5 m to 4.1 m: all the gap and 0.1 m of the top, which is a floor to the part over it.
        let radius = habitus().radius;
        assert!((radius - 0.3).abs() < 1e-6, "the box is 0.6 m wide");
        let scene = floor_with_ladder([8]);
        let landed = run(&scene, dropped_at(3.8, 4.25, 2.0), MoveInput::default(), 60);
        assert!(landed.grounded && (metres(&landed)[Y] - (4.5 + SKIN)).abs() < 1e-4, "{}", metres(&landed)[Y]);
        // Over the gap alone, a box of the same width with only a skin on the top falls to the floor.
        let clear = run(&scene, dropped_at(3.6, 4.25, 2.0), MoveInput::default(), 60);
        assert!((metres(&clear)[Y] - (FLOOR_Y + SKIN)).abs() < 1e-4, "{}", metres(&clear)[Y]);
    }

    #[test]
    fn the_probes_the_graph_calls_see_a_column_of_isolated_tops_as_air() {
        // A ladder voxel every other layer, each its own top, from 4 m to 6 m.
        let scene = floor_with_ladder([8, 10, 12]);
        let (habitus, mut position) = (habitus(), standing_at(4.25, 4.25).position.offset);
        let collider = Collider::of(&habitus, [0; 3], &scene);
        position[Y] = 7.0;
        assert!(collider.slide(&mut position, Y, -4.0), "slide stops, on the floor");
        assert!((position[Y] - (FLOOR_Y + SKIN)).abs() < 1e-4, "all the way down: {}", position[Y]);
        assert!(!collider.overlaps(position), "no ladder is a solid to overlap");
        let mut across = [3.0, FLOOR_Y + SKIN, 4.25];
        assert!(!collider.walk(&mut across, X, 3.0, Some(habitus.step_height)), "a walk through the column is free");
        assert!((across[X] - 6.0).abs() < 1e-4);
        let mut falling = [4.25, 7.0, 4.25];
        assert!(collider.fall(&mut falling, -3.0), "while a fall is caught by the highest top");
        assert!((falling[Y] - (6.5 + SKIN)).abs() < 1e-4, "{}", falling[Y]);
    }

    #[test]
    fn every_walking_kind_stands_on_a_runs_top_as_the_player_does() {
        let table = base_shared().actors.habitus_table();
        let scene = floor_with_ladder(8..=10);
        let walkers = (0..=u8::MAX).map_while(|kind| table.of(kind)).filter(|habitus| habitus.flight().is_none());
        for habitus in walkers {
            let from = ActorState { grounded: false, ..dropped_at(4.25, 4.25, 3.0) };
            let landed = run_as(habitus, &scene, from, MoveInput::default(), 90);
            assert!(landed.grounded, "{habitus:?} stands");
            assert!((metres(&landed)[Y] - (5.5 + SKIN)).abs() < 1e-4, "on the top face: {}", metres(&landed)[Y]);
        }
    }

    #[test]
    fn a_fall_at_terminal_speed_does_not_pass_through_a_one_voxel_floor() {
        let scene = Scene { solid: vec![([-64, -2, -64], [64, -2, 64])], ladders: Vec::new() };
        let high = ActorState {
            position: MorkPosition { chunk: [0, 0, 0], offset: [4.0, 0.0, 4.0] }
                .moved([0.0, 40.0, 0.0])
                .expect("a place"),
            ..ActorState::default()
        };
        let state = run(&scene, high, MoveInput::default(), 200);
        assert!(state.grounded);
        assert!((metres(&state)[Y] + 0.5 - SKIN).abs() < 1e-3, "on the floor, the top of voxel layer -2");
    }

    #[test]
    fn a_step_that_cannot_be_placed_leaves_the_actor_where_it_was_stopped_and_looking_as_wanted() {
        // The far edge of the numbers, which a step east would leave.
        let edge = MorkPosition { chunk: [i32::MAX, 0, 0], offset: [7.99, 0.0, 0.0] };
        let state = ActorState { position: edge, velocity: [1.0, 0.0, 0.0], ..ActorState::default() };
        let east = MoveInput { yaw: 16384, pitch: -MAX_PITCH, ..FORWARD };
        let stepped = step(&habitus(), DT, &state, east, &Scene { solid: vec![], ladders: Vec::new() });
        assert_eq!((stepped.position, stepped.velocity), (state.position, [0.0; 3]));
        assert_eq!((stepped.yaw, stepped.pitch), (east.yaw, east.pitch));
    }

    #[test]
    fn a_jump_rises_by_what_the_jump_speed_and_gravity_make_of_it() {
        let habitus = habitus();
        let mut state = standing_at(4.0, 4.0);
        let jump = MoveInput { jump: true, ..MoveInput::default() };
        state = step(&habitus, DT, &state, jump, &floor());
        assert!(!state.grounded);
        let mut top = metres(&state)[Y];
        for _ in 0..60 {
            state = step(&habitus, DT, &state, MoveInput::default(), &floor());
            top = top.max(metres(&state)[Y]);
        }
        let apex = habitus.jump_speed * habitus.jump_speed / (2.0 * habitus.gravity);
        assert!((top - FLOOR_Y - apex).abs() < 0.2, "rose {} m, expected {apex}", top - FLOOR_Y);
        assert!(state.grounded, "and came down");
    }

    #[test]
    fn a_ceiling_stops_a_jump() {
        let mut scene = floor();
        scene.solid.push(([-64, 12, -64], [64, 12, 64]));
        let jump = MoveInput { jump: true, ..MoveInput::default() };
        let mut state = step(&habitus(), DT, &standing_at(4.0, 4.0), jump, &scene);
        for _ in 0..30 {
            state = step(&habitus(), DT, &state, MoveInput::default(), &scene);
            assert!(metres(&state)[Y] + habitus().height <= 6.0 + 1e-3, "the head stays under the ceiling");
        }
    }

    #[test]
    fn walking_across_a_chunk_edge_carries_the_position_over() {
        let state = run(&floor(), standing_at(4.0, 6.0), FORWARD, 30);
        assert_eq!(state.position.chunk[Z], 1);
        assert!(state.position.is_valid());
    }

    #[test]
    fn what_is_not_held_stops_an_actor() {
        /// The floor as far as the chunk next door, and a wall of the unheld beyond it.
        struct Held(Scene);
        impl Solids for Held {
            fn solid(&self, voxel: [i32; 3]) -> bool {
                voxel[Z] >= 16 || self.0.solid(voxel)
            }
        }
        impl Ladders for Held {
            fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
                self.0.ladder(voxel)
            }
        }
        let state = run(&Held(floor()), standing_at(4.0, 2.0), FORWARD, 90);
        assert!(metres(&state)[Z] < 16.0 * VOXEL_METRES, "no further than what is held");
    }

    #[test]
    fn the_same_steps_give_the_same_state() {
        let script = |state: ActorState| {
            let wander =
                MoveInput { forward: 100, strafe: -60, yaw: 12345, pitch: -1234, jump: true, ..MoveInput::default() };
            run(&floor(), run(&floor(), state, wander, 50), FORWARD, 50)
        };
        assert_eq!(script(standing_at(3.0, 3.0)), script(standing_at(3.0, 3.0)));
        assert_eq!(script(flying_at(3.0, 3.0)), script(flying_at(3.0, 3.0)), "and the same in flight");
    }

    fn flight() -> MorkFlight {
        *habitus().flight().expect("the test player flies")
    }

    /// An actor of the test habitus on the floor at (`x`, `z`), flying.
    fn flying_at(x: f32, z: f32) -> ActorState {
        ActorState { mode: MorkMovementMode::Fly, ..standing_at(x, z) }
    }

    const RISE: MoveInput = MoveInput { forward: 0, jump: true, ..FORWARD };
    const SINK: MoveInput = MoveInput { forward: 0, descend: true, ..FORWARD };

    #[test]
    fn a_flier_rises_hangs_and_sinks_at_its_climb_speed_and_keeps_its_mode() {
        let flight = flight();
        let risen = run(&floor(), flying_at(4.0, 4.0), RISE, 30);
        let ramp = flight.climb_speed * flight.climb_speed / (2.0 * flight.acceleration);
        let rise = metres(&risen)[Y] - FLOOR_Y;
        assert!((rise - (flight.climb_speed - ramp)).abs() < flight.climb_speed * DT, "rose {rise} m in a second");
        assert_eq!(risen.mode, MorkMovementMode::Fly);
        assert!(!risen.grounded);

        // With nothing held it slows to a stop and hangs there: no gravity pulls it down.
        let slowed = run(&floor(), risen, MoveInput::default(), 30);
        let hung = run(&floor(), slowed, MoveInput::default(), 60);
        assert_eq!(hung.velocity, [0.0; 3]);
        assert_eq!(hung.position, slowed.position, "a flier with nothing asked of it hangs where it is");

        let sunk = run(&floor(), hung, SINK, 90);
        assert!((metres(&sunk)[Y] - (FLOOR_Y + SKIN)).abs() < 1e-3, "sank onto the floor, not through it");
        assert_eq!(sunk.mode, MorkMovementMode::Fly, "and flies on");
        let rested = run(&floor(), sunk, MoveInput::default(), 10);
        assert_eq!(rested.position, sunk.position, "resting on the floor");
        assert!(!sunk.grounded && !rested.grounded, "a flier stands on nothing, sinking or not");
    }

    #[test]
    fn a_ceiling_stops_a_flier_rising() {
        let mut scene = floor();
        scene.solid.push(([-64, 14, -64], [64, 14, 64]));
        let state = run(&scene, flying_at(4.0, 4.0), RISE, 60);
        assert!(
            (metres(&state)[Y] + habitus().height - (7.0 - SKIN)).abs() < 1e-3,
            "the head under the ceiling's face"
        );
        assert_eq!(state.velocity[Y], 0.0);
    }

    #[test]
    fn a_flier_moves_across_at_its_flight_speed_and_a_wall_stops_it_and_it_slides_along_it() {
        let flight = flight();
        let lifted = run(&floor(), flying_at(4.0, 1.0), RISE, 10);
        let across = run(&floor(), lifted, FORWARD, 30);
        let walked = metres(&across)[Z] - metres(&lifted)[Z];
        let ramp = flight.speed * flight.speed / (2.0 * flight.acceleration);
        assert!((walked - (flight.speed - ramp)).abs() < flight.speed * DT, "flew {walked} m in a second");
        // The rise it had slows to nothing at the flight's acceleration, and no gravity takes it down.
        let coasted = lifted.velocity[Y] * lifted.velocity[Y] / (2.0 * flight.acceleration);
        let climbed = metres(&across)[Y] - metres(&lifted)[Y];
        assert!((climbed - coasted).abs() < flight.climb_speed * DT, "rose {climbed} m once it stopped asking to");

        // A wall across z = 6 m, from the floor to well above the flier.
        let mut scene = floor();
        scene.solid.push(([-64, 8, 12], [64, 30, 12]));
        let lifted = run(&scene, flying_at(4.0, 4.0), RISE, 10);
        let stopped = run(&scene, lifted, FORWARD, 60);
        assert!((metres(&stopped)[Z] - (6.0 - habitus().radius - SKIN)).abs() < 1e-3, "stopped at the wall's face");
        assert_eq!(stopped.velocity[Z], 0.0);
        let aslant = MoveInput { forward: 127, strafe: -127, ..FORWARD };
        let slid = run(&scene, lifted, aslant, 60);
        assert!(metres(&slid)[Z] < 6.0, "still outside the wall");
        assert!((metres(&slid)[X] - 4.0).abs() > 2.0, "carried along it");
    }

    #[test]
    fn a_flier_does_not_step_onto_a_ledge_and_a_walker_of_a_kind_with_no_flight_walks() {
        // A ledge of a voxel, which a walker steps onto.
        let mut scene = floor();
        scene.solid.push(([-64, 8, 12], [64, 8, 64]));
        let flown = run(&scene, flying_at(4.0, 4.0), FORWARD, 60);
        assert!(metres(&flown)[Z] < 6.0, "a flier rises over a ledge, and does not step onto it");

        let grounded = MorkHabitus { flight: MorkFlight::default(), ..habitus() };
        assert_eq!(grounded.flight(), None);
        let mut state = flying_at(4.0, 4.0);
        for _ in 0..30 {
            state = step(&grounded, DT, &state, RISE, &floor());
        }
        let walker = run(&floor(), standing_at(4.0, 4.0), RISE, 30);
        assert_eq!((state.position, state.velocity), (walker.position, walker.velocity), "it jumps, as a walker");
    }

    /// The test player, with a part to fly through blocks by: slower across than the base's, quicker up.
    fn phasing() -> MorkHabitus {
        MorkHabitus {
            fly_through: MorkFlight { able: 1, speed: 12.0, climb_speed: 8.0, acceleration: 40.0 },
            ..habitus()
        }
    }

    /// An actor of the phasing habitus on the floor at (`x`, `z`), in the fly-through mode.
    fn phasing_at(x: f32, z: f32) -> ActorState {
        ActorState { mode: MorkMovementMode::FlyThrough, ..standing_at(x, z) }
    }

    #[test]
    fn a_fly_through_actor_passes_through_a_wall_and_a_floor_at_its_speeds() {
        let habitus = phasing();
        let part = habitus.fly_through;
        // A wall across z from 6 m to 6.5 m, from the floor to well above the actor.
        let mut scene = floor();
        scene.solid.push(([-64, 8, 12], [64, 30, 12]));
        let lifted = run_as(&habitus, &scene, phasing_at(4.0, 4.0), RISE, 10);
        let across = run_as(&habitus, &scene, lifted, FORWARD, 60);
        assert!(metres(&across)[Z] > 6.5 + habitus.radius, "through the wall and out of its far side");
        assert_eq!(across.velocity[Z].to_bits(), part.speed.to_bits(), "at the part's speed across");
        assert_eq!(across.mode, MorkMovementMode::FlyThrough);
        assert!(!lifted.grounded && !across.grounded, "never grounded");

        // Through the floor, no gravity and no stop: down at the climb speed, as far as it asks.
        let sunk = run_as(&habitus, &scene, across, SINK, 30);
        assert!(metres(&sunk)[Y] < FLOOR_Y - 2.0, "down into and through the floor");
        assert_eq!(sunk.velocity[Y].to_bits(), (-part.climb_speed).to_bits(), "at the part's climb speed");
        assert!(!sunk.grounded);
        let hung = run_as(&habitus, &scene, sunk, MoveInput::default(), 60);
        assert_eq!(hung.velocity, [0.0; 3]);
        assert_eq!(hung.mode, MorkMovementMode::FlyThrough, "and hangs in the floor, in the mode it has");
    }

    #[test]
    fn a_fly_through_actor_is_held_to_the_world_s_heights() {
        let habitus = phasing();
        let empty = Scene { solid: Vec::new(), ladders: Vec::new() };
        let (top, bottom) = (f64::from(MAX_Y) * f64::from(VOXEL_METRES), f64::from(MIN_Y) * f64::from(VOXEL_METRES));
        let at = |y: f64| ActorState {
            position: MorkPosition::at_metres([4.0, y, 4.0]).expect("a place in the world"),
            mode: MorkMovementMode::FlyThrough,
            ..ActorState::default()
        };
        let high = run_as(&habitus, &empty, at(top - 3.0), RISE, 60);
        let head = f64::from(MorkPosition::default().to(&high.position)[Y]) + f64::from(habitus.height);
        assert!((head - top).abs() < 1e-3, "the head at the world's top, not past it: {head} m");
        assert_eq!(high.velocity[Y], 0.0, "the speed it was stopped at is lost");
        let low = run_as(&habitus, &empty, at(bottom + 3.0), SINK, 60);
        let feet = f64::from(MorkPosition::default().to(&low.position)[Y]);
        assert!((feet - bottom).abs() < 1e-3, "the feet at the world's bottom, not past it: {feet} m");
        assert_eq!(low.velocity[Y], 0.0);
        assert_eq!(low.mode, MorkMovementMode::FlyThrough);
    }

    #[test]
    fn a_fly_through_actor_of_a_kind_with_none_walks() {
        let grounded = MorkHabitus { fly_through: MorkFlight::default(), ..habitus() };
        assert_eq!(grounded.fly_through(), None);
        let state = run_as(&grounded, &floor(), phasing_at(4.0, 4.0), RISE, 30);
        let walker = run(&floor(), standing_at(4.0, 4.0), RISE, 30);
        assert_eq!((state.position, state.velocity), (walker.position, walker.velocity), "it jumps, as a walker");
    }

    #[test]
    fn leaving_fly_through_inside_blocks_waits_for_a_clear_box() {
        let habitus = phasing();
        // A wall across z from 6 m to 8 m, from the floor to well above the actor.
        let mut scene = floor();
        scene.solid.push(([-64, 8, 12], [64, 30, 15]));
        let inside = ActorState {
            position: MorkPosition::at_metres([4.0, 5.0, 7.0]).expect("a place"),
            mode: MorkMovementMode::FlyThrough,
            ..ActorState::default()
        };
        for asked in [MorkMovementMode::Walk, MorkMovementMode::Fly] {
            assert_eq!(stepping_mode(&habitus, &inside, asked, &scene), MorkMovementMode::FlyThrough, "{asked:?}");
        }
        assert_eq!(
            stepping_mode(&habitus, &inside, MorkMovementMode::FlyThrough, &scene),
            MorkMovementMode::FlyThrough
        );

        // Entering a mode inside blocks is at once, and so is leaving fly-through outside them.
        let walker = ActorState { mode: MorkMovementMode::Walk, ..inside };
        for asked in [MorkMovementMode::Walk, MorkMovementMode::Fly, MorkMovementMode::FlyThrough] {
            assert_eq!(stepping_mode(&habitus, &walker, asked, &scene), asked, "entered at once");
        }
        let outside = phasing_at(4.0, 3.0);
        assert_eq!(stepping_mode(&habitus, &outside, MorkMovementMode::Walk, &scene), MorkMovementMode::Walk);

        // Walking out of the wall, asking to walk all the way: the first tick the box is clear is the one it walks.
        let out = MoveInput { yaw: 0, ..FORWARD };
        let mut state = ActorState { velocity: [0.0, 0.0, 2.0], ..inside };
        let clear = 8.0 + habitus.radius - 2.0 * SKIN;
        let mut told = Vec::new();
        for _ in 0..60 {
            state.mode = stepping_mode(&habitus, &state, MorkMovementMode::Walk, &scene);
            told.push((state.mode, metres(&state)[Z]));
            state = step(&habitus, DT, &state, out, &scene);
        }
        let first = told.iter().position(|(mode, _)| *mode == MorkMovementMode::Walk).expect("it walks out");
        assert!(first > 0 && told[..first].iter().all(|(mode, _)| *mode == MorkMovementMode::FlyThrough));
        assert!(told[first].1 >= clear, "walks only once its box is clear: at {} m", told[first].1);
        assert!(
            told[first - 1].1 < 8.0 + habitus.radius,
            "and as soon as it is: the tick before it was at {} m",
            told[first - 1].1
        );
    }

    #[test]
    fn a_climber_stays_in_climb_while_walking_is_asked_and_a_flight_asked_for_takes_it_off() {
        let climber = ActorState { mode: MorkMovementMode::Climb, ..standing_at(4.0, 4.0) };
        let habitus = habitus();
        let stepping = |asked| stepping_mode(&habitus, &climber, asked, &floor());
        assert_eq!(stepping(MorkMovementMode::Walk), MorkMovementMode::Climb);
        assert_eq!(stepping(MorkMovementMode::Fly), MorkMovementMode::Fly);
        assert_eq!(stepping(MorkMovementMode::FlyThrough), MorkMovementMode::FlyThrough);
    }

    /// The test set's generated world in the columns of one building, and ground flat at the level
    /// of its floor around it, so that a walk meets the building and not the terrain beside it.
    struct OnFlatGround {
        table: MorkBlockTable,
        worldgen: MorkWorldgen,
        seed: u64,
        building: Building,
    }

    impl Solids for OnFlatGround {
        fn solid(&self, [x, y, z]: [i32; 3]) -> bool {
            if self.building.contains_column(x, z) {
                self.table.solid(block_at(&self.worldgen, self.seed, VoxelPos::new(x, y, z)))
            } else {
                y <= self.building.base
            }
        }
    }

    impl Ladders for OnFlatGround {
        fn ladder(&self, _voxel: [i32; 3]) -> Option<Facing> {
            None
        }
    }

    /// How far past the outer face of its door's wall, in metres, the base set's player gets
    /// walking a second straight at the door of the first plot's building from two voxels in front.
    fn walked_through_the_door(worldgen: MorkWorldgen) -> f32 {
        let seed = 5;
        let building = plot_building(&worldgen, seed, 0, 0).expect("plot 0 0 has a building with seed 5");
        let ground = OnFlatGround { table: test_shared().table(), worldgen, seed, building };
        // The door is the voxel either side of the middle of the wall facing -z.
        let metres = |voxels: i32| f64::from(voxels) * f64::from(VOXEL_METRES);
        let start = [
            metres(building.min_x.midpoint(building.max_x)),
            metres(building.base + 1) + f64::from(SKIN),
            metres(building.min_z - 2),
        ];
        let (habitus, position) = (base_habitus(), MorkPosition::at_metres(start).expect("a place"));
        let mut state = ActorState { position, grounded: true, ..ActorState::default() };
        for _ in 0..30 {
            state = step(&habitus, DT, &state, FORWARD, &ground);
        }
        let face = MorkPosition::at_metres([start[0], start[1], metres(building.min_z)]).expect("a place");
        face.to(&state.position)[Z]
    }

    #[test]
    fn the_player_walks_through_a_generated_door() {
        let worldgen = test_shared().worldgen();
        let player = base_habitus();
        assert!(player.height > 3.0 * VOXEL_METRES, "the player is taller than a door of 3 voxels");
        let past = walked_through_the_door(worldgen);
        assert!(past > VOXEL_METRES + player.radius, "the player's box is wholly past the door's wall: {past} m");
        let low = MorkWorldgen { shape: MorkShape { door_height: 3, ..worldgen.shape }, ..worldgen };
        assert!(walked_through_the_door(low) < 0.0, "while a door of 3 voxels stops it at the wall");
    }

    /// The headings' bits, which the oracle script audits (`heading-oracle.py` in this unit's folder):
    /// one line each, the yaw, then the bits of its sine and of its cosine in hex.
    #[test]
    #[ignore = "prints the table the oracle script reads"]
    fn print_every_heading() {
        for yaw in 0..=u16::MAX {
            let (sin, cos) = heading_sin_cos(yaw);
            println!("heading {yaw} {:08x} {:08x}", sin.to_bits(), cos.to_bits());
        }
    }

    /// The distance between two finite floats in steps of the format, in order.
    fn ulps_between(a: f32, b: f32) -> u32 {
        let ordered = |x: f32| {
            let bits = i64::from(x.to_bits());
            if bits >= 1 << 31 { (1_i64 << 31) - bits } else { bits }
        };
        u32::try_from((ordered(a) - ordered(b)).abs()).expect("floats this close are a few steps apart")
    }

    #[test]
    fn every_heading_is_within_an_ulp_of_the_true_sine_and_cosine_and_exact_at_the_cardinals() {
        for yaw in 0..=u16::MAX {
            let (sin, cos) = heading_sin_cos(yaw);
            // Pi times a fraction of a turn that is a power of two over 32768, to f64's rounding; a host's
            // trigonometry is far finer than an f32, and it only checks the table here (the pin holds its bits).
            let angle = std::f64::consts::PI * f64::from(yaw) / 32768.0;
            #[allow(clippy::cast_possible_truncation)] // the rounding to the format under test
            let (near_sin, near_cos) = (angle.sin() as f32, angle.cos() as f32);
            if yaw % QUADRANT_STEPS != 0 {
                assert!(ulps_between(sin, near_sin) <= 1, "sin of yaw {yaw}: {sin} against {near_sin}");
                assert!(ulps_between(cos, near_cos) <= 1, "cos of yaw {yaw}: {cos} against {near_cos}");
            }
        }
        let cardinals = [(0, (0.0, 1.0)), (16384, (1.0, 0.0)), (32768, (0.0, -1.0)), (49152, (-1.0, 0.0))];
        for (yaw, (sin, cos)) in cardinals {
            let (got_sin, got_cos) = heading_sin_cos(yaw);
            assert_eq!((got_sin.to_bits(), got_cos.to_bits()), (f32::to_bits(sin), f32::to_bits(cos)), "yaw {yaw}");
        }
    }

    #[test]
    fn the_diagonal_is_held_to_the_straight_speed_and_a_lone_key_is_not_scaled() {
        assert_eq!(key_strength(1.0, 0.0), 1.0);
        assert_eq!(key_strength(0.0, -1.0), 1.0);
        assert_eq!(key_strength(0.0, 0.0), 1.0);
        assert_eq!(key_strength(1.0, 1.0), 2.0_f32.sqrt());
        assert_eq!(
            key_strength(0.5, 0.5).to_bits(),
            1.0_f32.to_bits(),
            "half keys, at under full strength, are not scaled up"
        );
    }

    /// An explicit habitus, so that no edit to the content's player moves the pin below.
    fn pinned_habitus() -> MorkHabitus {
        MorkHabitus {
            lying: crate::content::MorkLying::default(),
            prone: crate::content::MorkProne::default(),
            walk_speed: 5.0,
            ground_acceleration: 60.0,
            air_acceleration: 20.0,
            gravity: 28.0,
            jump_speed: 8.0,
            terminal_speed: 50.0,
            step_height: 0.5,
            radius: 0.3,
            height: 1.8,
            eye_height: 1.6,
            reach: 4.0,
            // A flier of its own speeds, which only an actor in the fly mode takes: the walkers' trajectories
            // below keep their bits with it.
            flight: MorkFlight { able: 1, speed: 9.0, climb_speed: 6.0, acceleration: 30.0 },
            // And of the speeds it flies through blocks at, likewise.
            fly_through: MorkFlight { able: 1, speed: 12.0, climb_speed: 8.0, acceleration: 40.0 },
            // The part of a climber of its own speeds, which only a body that takes hold of a ladder meets.
            climbing: MorkClimbing { able: 1, speed: 1.5, climb_speed: 2.0, acceleration: 20.0, reach: 0.5 },
        }
    }

    /// The actor's state after each step of each pinned trajectory, all written out here. The first two
    /// are the step's tracer pin; the others add what a replay must also get right on every host.
    struct Pinned {
        /// A diagonal into a wall, then a jump beside it and a stop.
        walled: Vec<ActorState>,
        /// A turn under a strafe in the open.
        turning: Vec<ActorState>,
        /// Forward, then back at once, a strafe each way: a reversal under the speed held.
        reversing: Vec<ActorState>,
        /// Onto a ledge of a voxel, along it and off its end to a landing on the floor.
        ledge: Vec<ActorState>,
        /// A running jump and its landing.
        jumping: Vec<ActorState>,
        /// West across the chunk edge into the negative chunks, and south.
        westward: Vec<ActorState>,
        /// A flier's climb, cruise into a wall and a slide along it, and its sink.
        flying: Vec<ActorState>,
        /// A walker the server lets fly, running, and let walk again in the air.
        switching: Vec<ActorState>,
        /// A walker the server lets fly through blocks: it rises off the floor, goes into a thick wall,
        /// asks to walk inside it and hangs there, walks out of its far side, then falls and lands.
        through: Vec<ActorState>,
        /// A walker that takes hold of a ladder, climbs it, goes down a little, lets go, falls back to the floor,
        /// takes hold again from the air and hops off.
        climbing: Vec<ActorState>,
    }

    impl Pinned {
        /// In the order the digest takes them.
        fn all(self) -> [Vec<ActorState>; 10] {
            [
                self.walled,
                self.turning,
                self.reversing,
                self.ledge,
                self.jumping,
                self.westward,
                self.flying,
                self.switching,
                self.through,
                self.climbing,
            ]
        }
    }

    fn pinned_trajectories() -> Pinned {
        let habitus = pinned_habitus();
        let mut walled = floor();
        walled.solid.push(([-64, 8, 12], [64, 12, 12]));
        let diagonal = MoveInput { forward: 127, strafe: -127, yaw: 5000, ..FORWARD };
        let jumping = MoveInput { jump: true, ..diagonal };
        let around = MoveInput { forward: -90, strafe: 45, yaw: 40_000, pitch: -321, ..FORWARD };
        let turned = MoveInput { yaw: 41_001, ..around };
        let walk = |mut state: ActorState, scene: &Scene, stretches: &[(MoveInput, usize)]| -> Vec<ActorState> {
            stretches
                .iter()
                .flat_map(|&(input, ticks)| std::iter::repeat_n(input, ticks))
                .map(|input| {
                    state = step(&habitus, DT, &state, input, scene);
                    state
                })
                .collect()
        };

        let ahead = MoveInput { yaw: 12_345, ..FORWARD };
        let back = MoveInput { forward: -127, ..ahead };
        let left = MoveInput { forward: 0, strafe: 127, ..ahead };
        let right = MoveInput { strafe: -127, ..left };

        // A ledge a voxel high across z from 6 m to 8 m, so that a walker goes up it and off its far end.
        let mut ledged = floor();
        ledged.solid.push(([-64, 8, 12], [64, 8, 15]));

        let running = MoveInput { jump: true, ..FORWARD };
        let west = MoveInput { forward: 127, strafe: 60, yaw: 49_152, ..FORWARD };
        let south = MoveInput { yaw: 32_768, ..FORWARD };

        // A wall over the flier's reach, from the floor to well above it, across z at 6 m.
        let mut screened = floor();
        screened.solid.push(([-64, 8, 12], [64, 30, 12]));
        let rise = MoveInput { forward: 0, jump: true, ..FORWARD };
        let sink = MoveInput { forward: 0, descend: true, ..FORWARD };
        let aslant = MoveInput { forward: 127, strafe: -127, ..FORWARD };
        let flier = |state: ActorState| ActorState { mode: MorkMovementMode::Fly, ..state };

        // The server grants flight to a runner and takes it back in the air, each time at the velocity and
        // the ground it has said, which is what a client's replay goes on from.
        let mut switching = walk(standing_at(3.0, 3.0), &floor(), &[(FORWARD, 20)]);
        let granted = flier(*switching.last().expect("steps"));
        switching.push(granted);
        switching.extend(walk(granted, &floor(), &[(rise, 10), (FORWARD, 20)]));
        let revoked = ActorState { mode: MorkMovementMode::Walk, ..*switching.last().expect("steps") };
        switching.push(revoked);
        switching.extend(walk(revoked, &floor(), &[(FORWARD, 40)]));

        let lifted = walk(flier(standing_at(4.0, 4.0)), &screened, &[(rise, 10)]);
        let mut flying = lifted.clone();
        flying.extend(walk(*lifted.last().expect("steps"), &screened, &[(FORWARD, 40), (aslant, 40), (sink, 60)]));

        // A wall of 4 m across z from 6 m, from the floor to well above the actor, which the walker goes into
        // and cannot be carried out of by any mode but fly-through. Each tick the mode it moves in is the one
        // `stepping_mode` says for the mode it asks, as the server's sim does.
        let mut thick = floor();
        thick.solid.push(([-64, 8, 12], [64, 30, 19]));
        let mut state = ActorState { mode: MorkMovementMode::FlyThrough, ..standing_at(4.0, 4.0) };
        let through: Vec<ActorState> = [
            (MorkMovementMode::FlyThrough, rise, 10),
            (MorkMovementMode::FlyThrough, FORWARD, 14),
            (MorkMovementMode::Walk, MoveInput::default(), 20),
            (MorkMovementMode::Walk, FORWARD, 14),
            (MorkMovementMode::Walk, MoveInput::default(), 60),
        ]
        .into_iter()
        .flat_map(|(asked, input, ticks)| std::iter::repeat_n((asked, input), ticks))
        .map(|(asked, input)| {
            let mode = stepping_mode(&habitus, &state, asked, &thick);
            state = step(&habitus, DT, &ActorState { mode, ..state }, input, &thick);
            state
        })
        .collect();

        // Eight voxels of ladder up from the floor; the body takes hold of it, climbs, lets go by a press, falls, takes
        // hold again in the air and hops off.
        let ladder = floor_with_ladder(8..=15);
        let grab = MoveInput { action: Action::Grab, grabbing: true, ..MoveInput::neutral() };
        let let_go = MoveInput { action: Action::LetGo, ..MoveInput::neutral() };
        let hop = MoveInput { jump: true, forward: 127, yaw: 32_768, ..MoveInput::neutral() };
        let mut climbing = walk(
            standing_at(4.25, 3.9),
            &ladder,
            &[
                (grab, 1),
                (FORWARD, 30),
                (MoveInput { forward: -90, ..FORWARD }, 6),
                (let_go, 1),
                (MoveInput::default(), 8),
            ],
        );
        let falling = *climbing.last().expect("steps");
        climbing.extend(walk(falling, &ladder, &[(grab, 1), (FORWARD, 12), (hop, 1), (MoveInput::default(), 40)]));

        Pinned {
            walled: walk(
                standing_at(4.0, 4.0),
                &walled,
                &[(diagonal, 40), (jumping, 3), (diagonal, 40), (MoveInput::default(), 20)],
            ),
            turning: walk(standing_at(3.0, 3.0), &floor(), &[(around, 30), (turned, 30)]),
            reversing: walk(standing_at(3.0, 3.0), &floor(), &[(ahead, 20), (back, 20), (left, 15), (right, 15)]),
            ledge: walk(standing_at(4.0, 4.0), &ledged, &[(FORWARD, 70), (MoveInput::default(), 30)]),
            jumping: walk(standing_at(2.0, 2.0), &floor(), &[(FORWARD, 10), (running, 3), (FORWARD, 30)]),
            westward: walk(standing_at(1.0, 1.0), &floor(), &[(west, 30), (south, 40), (MoveInput::default(), 20)]),
            flying,
            switching,
            through,
            climbing,
        }
    }

    #[test]
    fn the_pinned_trajectories_do_what_each_is_pinned_for() {
        let pinned = pinned_trajectories();
        let (walled, open) = (&pinned.walled, &pinned.turning);
        assert!(walled.iter().any(|state| state.velocity[Z] == 0.0 && state.grounded), "stopped by the wall, standing");
        assert!(walled.iter().any(|state| !state.grounded), "the jump leaves the ground");
        assert!(walled.last().expect("steps").velocity.iter().all(|speed| speed.abs() < 1e-3), "and comes to rest");
        assert!(open.iter().map(|state| state.yaw).collect::<std::collections::BTreeSet<_>>().len() == 2, "a turn");

        // The velocity along the facing's forward and its left, the axes the keys are of.
        let (sin, cos) = heading_sin_cos(12_345);
        let forward = |state: &ActorState| state.velocity[X] * sin + state.velocity[Z] * cos;
        let leftward = |state: &ActorState| state.velocity[X] * cos - state.velocity[Z] * sin;
        let reversing = &pinned.reversing;
        assert!(forward(&reversing[19]) > 4.9, "up to speed ahead");
        assert!(forward(&reversing[39]) < -4.9, "and back at it, past the stop between");
        assert!(reversing[20..39].iter().any(|state| forward(state).abs() < 1.0), "through a stop in between");
        assert!(reversing[40..].iter().any(|state| leftward(state) > 4.9), "a strafe to the left");
        assert!(reversing.last().is_some_and(|state| leftward(state) < -1.0), "and back across to the right");

        let ledge = &pinned.ledge;
        let height = |state: &ActorState| metres(state)[Y];
        assert!(
            ledge.iter().any(|state| state.grounded && (height(state) - (FLOOR_Y + 0.5 + SKIN)).abs() < 1e-3),
            "on"
        );
        assert!(ledge.iter().any(|state| !state.grounded), "off its far end it falls");
        let landed = ledge.last().expect("steps");
        assert!(landed.grounded && (height(landed) - (FLOOR_Y + SKIN)).abs() < 1e-3, "and lands on the floor");

        let jumping = &pinned.jumping;
        assert!(jumping.iter().any(|state| !state.grounded && height(state) > FLOOR_Y + 0.5), "the jump leaves it");
        assert!(jumping.last().expect("steps").grounded, "and it lands");

        let westward = &pinned.westward;
        assert!(westward.iter().any(|state| state.position.chunk[X] < 0), "into a negative chunk");
        assert!(westward.iter().any(|state| state.position.chunk[Z] < 0), "and another");
        assert!(westward.iter().any(|state| state.position.chunk[X] == 0), "from where it started");

        let flying = &pinned.flying;
        assert!(flying.iter().all(|state| state.mode == MorkMovementMode::Fly && !state.grounded), "a flier flies");
        assert!(flying.iter().any(|state| height(state) > FLOOR_Y + 2.0), "it climbed");
        assert!(flying.iter().any(|state| state.velocity[Z] == 0.0 && state.velocity[X] != 0.0), "slid on the wall");
        assert!(height(flying.last().expect("steps")) < FLOOR_Y + 0.1, "and sank to the floor");

        let switching = &pinned.switching;
        let modes: Vec<_> = switching.iter().map(|state| state.mode).collect();
        assert_eq!(modes.first(), Some(&MorkMovementMode::Walk));
        assert!(modes.contains(&MorkMovementMode::Fly), "granted");
        assert_eq!(modes.last(), Some(&MorkMovementMode::Walk), "and taken back");
        let at = modes.iter().position(|&mode| mode == MorkMovementMode::Fly).expect("granted");
        assert_eq!(switching[at].position, switching[at - 1].position, "a grant moves no one");
        assert_eq!(switching[at].velocity, switching[at - 1].velocity, "and keeps its speed");
        assert!(switching[at + 1].velocity[Z] > 3.0, "the runner's speed carried into the first flight step");
        assert!(switching[at + 1].velocity[Y] > 0.0 && !switching[at + 1].grounded, "the flier rose on its first step");
        let revoked_at =
            at + modes[at..].iter().position(|&mode| mode == MorkMovementMode::Walk).expect("revoked back to walk");
        assert!(
            !switching[revoked_at].grounded && height(&switching[revoked_at]) > FLOOR_Y + 0.5,
            "flight was revoked while airborne"
        );
        assert!(switching[revoked_at + 1].velocity[Z] > 4.0, "the flier's speed carried into the first walk step");
        assert!(switching[revoked_at + 1].velocity[Y] < 0.0, "gravity pulled the walker down on its first step");
        assert!(switching.last().expect("steps").grounded, "the walker came down to land");

        let through = &pinned.through;
        let in_the_wall = |state: &ActorState| (6.0 - 0.3..10.0 + 0.3).contains(&metres(state)[Z]);
        assert!(through[..10].iter().all(|state| !state.grounded && state.mode == MorkMovementMode::FlyThrough));
        assert!(height(&through[9]) > FLOOR_Y + 1.0, "it rose off the floor");
        let hung = through
            .windows(2)
            .position(|pair| {
                pair.iter().all(|state| in_the_wall(state) && state.velocity.iter().all(|v| v.abs() < 1e-6))
            })
            .expect("it came to a stop in the wall");
        assert!(through[hung].mode == MorkMovementMode::FlyThrough && hung >= 24, "after crossing in, asked to walk");
        assert_eq!(through[hung + 1].position, through[hung].position, "and hangs there, asking nothing");
        let afoot = through.iter().position(|state| state.mode == MorkMovementMode::Walk).expect("it walks again");
        assert!(afoot > hung + 5, "once it had waited and gone on out of the wall");
        assert!(
            !in_the_wall(&through[afoot]) && metres(&through[afoot])[Z] > 10.0,
            "and only on the far side of it, its box clear"
        );
        assert!(through[afoot..].iter().all(|state| state.mode == MorkMovementMode::Walk), "for good");
        assert!(
            through[afoot + 1].velocity[Y] < 0.0 && !through[afoot + 1].grounded,
            "gravity takes it on its first walking step"
        );
        let landed = through.last().expect("steps");
        assert!(landed.grounded && (height(landed) - (FLOOR_Y + SKIN)).abs() < 1e-3, "and it lands on the floor");
    }

    /// The climb takes hold, goes up the run, lets go and falls, takes hold again in the air and hops off away from
    /// the ladder, where it lands.
    #[test]
    fn the_pinned_climb_does_what_it_is_pinned_for() {
        let pinned = pinned_trajectories();
        let climbing = &pinned.climbing;
        let height = |state: &ActorState| metres(state)[Y];
        // The script: a grab, 30 ticks up, 6 back, a press, 8 falling, then a grab in the air, 12 up and a hop.
        let (let_go, regrab, hop) = (37, 46, 59);
        let facing = Facing::of_shape(MORK_SHAPE_LADDER_FIRST);
        assert!(climbing[..let_go].iter().all(|state| state.mode == MorkMovementMode::Climb && state.ladder == facing));
        assert!(height(&climbing[30]) > FLOOR_Y + 1.0, "up the run");
        assert!(height(&climbing[36]) < height(&climbing[30]), "and back down it");
        assert!(
            climbing[let_go].mode == MorkMovementMode::Walk && climbing[let_go].ladder.is_none(),
            "the press lets go on its own tick"
        );
        assert!(
            climbing[let_go + 1..regrab].iter().all(|state| state.mode == MorkMovementMode::Walk && !state.grounded),
            "and the body falls"
        );
        assert!(climbing[regrab - 1].velocity[Y] < 0.0, "still falling when the second grab comes");
        assert!(
            climbing[regrab..hop].iter().all(|state| state.mode == MorkMovementMode::Climb && state.ladder == facing),
            "which takes hold from the air"
        );
        assert!(height(&climbing[hop - 1]) > height(&climbing[regrab]), "and climbs");
        let hopped = climbing[hop];
        assert!(hopped.mode == MorkMovementMode::Walk && hopped.ladder.is_none(), "the jump lets go on its tick");
        assert!(
            hopped.velocity[Y] > 0.0 && hopped.velocity[Z] < -1.0,
            "up and away from the wall: {:?}",
            hopped.velocity
        );
        let last = climbing.last().expect("steps");
        assert!(last.grounded && (height(last) - (FLOOR_Y + SKIN)).abs() < 1e-3, "and lands on the floor");
    }

    #[test]
    fn clear_across_follows_the_straight_diagonal_in_both_directions() {
        let mut scene = floor();
        // One solid pillar at voxel (8, 8..=11, 8), spanning [4.0, 4.5] in X and Z.
        scene.solid.push(([8, 8, 8], [8, 11, 8]));
        let hab = habitus();
        let collider = Collider::of(&hab, [0, 0, 0], &scene);
        let y = FLOOR_Y + SKIN;
        // A diagonal that passes straight through the pillar is blocked in both directions and on both mirror sides.
        assert!(!collider.clear_across([3.0, y, 3.0], 2.5, 2.5));
        assert!(!collider.clear_across([5.5, y, 5.5], -2.5, -2.5));
        assert!(!collider.clear_across([3.0, y, 5.5], 2.5, -2.5));
        assert!(!collider.clear_across([5.5, y, 3.0], -2.5, 2.5));
        // A diagonal whose corner barely clips the pillar is caught, even where an L-step (X then Z) would sidestep it.
        let r = hab.radius;
        let start = [4.0 - r - 0.15, y, 4.0 - r - 0.15];
        assert!(!collider.clear_across(start, 0.30, 0.30));
        // A simultaneous X and Z boundary entry into the corner voxel is caught.
        let before_corner = [4.0 - r - 0.25, y, 4.0 - r - 0.25];
        assert!(!collider.clear_across(before_corner, 0.50, 0.50));
        // A diagonal passing clear of the pillar's expanded box [4.0 - r, 4.5 + r] succeeds in both directions.
        let clear = [4.0 - r - 0.05, y, 4.5 + r + 0.05];
        assert!(collider.clear_across(clear, -0.5, 0.5));
        assert!(collider.clear_across([clear[0] - 0.5, y, clear[2] + 0.5], 0.5, -0.5));
        // Passing strictly outside the corner by 2 cm along one side clears it symmetrically.
        let miss_z = [4.0 - r - 0.20, y, 4.5 + r + 0.02];
        assert!(collider.clear_across(miss_z, 1.0, 0.0));
        let miss_x = [4.5 + r + 0.02, y, 4.0 - r - 0.20];
        assert!(collider.clear_across(miss_x, 0.0, 1.0));
    }

    /// One digest, FNV-1a over the little-endian bytes, of what must come out the same on every host
    /// (D-276Z5EFVMZJ73CIW): every heading's sine and cosine, the strength of every pair of key axes,
    /// then every field of the actor after each step of the trajectories. A change that moves it is
    /// reviewed against those trajectories; the figure is no platform's output.
    #[test]
    fn the_step_is_pinned_across_builds() {
        let mut bytes: Vec<u8> = Vec::new();
        for yaw in 0..=u16::MAX {
            let (sin, cos) = heading_sin_cos(yaw);
            bytes.extend([sin.to_bits(), cos.to_bits()].into_iter().flat_map(u32::to_le_bytes));
        }
        for forward in i8::MIN..=i8::MAX {
            for strafe in i8::MIN..=i8::MAX {
                let strength =
                    key_strength(f32::from(forward) / f32::from(FULL_INPUT), f32::from(strafe) / f32::from(FULL_INPUT));
                bytes.extend(strength.to_bits().to_le_bytes());
            }
        }
        for state in pinned_trajectories().all().into_iter().flatten() {
            bytes.extend(state.position.chunk.into_iter().flat_map(i32::to_le_bytes));
            let floats = state.position.offset.into_iter().chain(state.velocity);
            bytes.extend(floats.flat_map(|float| float.to_bits().to_le_bytes()));
            bytes.push(u8::from(state.grounded));
            bytes.extend(state.yaw.to_le_bytes());
            bytes.extend(state.pitch.to_le_bytes());
            bytes.extend((state.mode as u32).to_le_bytes());
            bytes.push(u8::from(state.grab_pending));
            bytes.extend(state.ladder.map_or([0, 0], |facing| {
                let (axis, positive) = facing.direction();
                [u8::try_from(axis).expect("an axis is 0 to 2") + 1, u8::from(positive)]
            }));
        }
        let digest = bytes.into_iter().fold(OFFSET_BASIS, fnv1a_step);
        assert_eq!(digest, 880_276_022_186_930_631);
    }
}
