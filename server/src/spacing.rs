//! Spacing, the soft separation of call 9: the hunters of a pack keep from standing on one another. A kind is spaced
//! by its content's `spacing` entry, whether it follows routes or not, and the sim holds one table for all of them,
//! where any loaded kind is spaced. Each tick the spaced hunters' places are bucketed into a fixed table by the grid
//! cell they stand in, and each reads those within its kind's distance from its own bucket first and then its
//! neighbours', in a fixed order, up to the kind's candidates in all: a pack in one bucket costs pursuers ×
//! candidates reads, not pursuers squared.
//!
//! Beside the summed push away from nearby neighbours (clamped to a whole wish, with stiffness scaled by the same
//! factor when saturated), each active neighbour adds its unit axis (`dir · dirᵀ`) to a symmetric 2×2 stiffness
//! tensor. `joined` steps from the pursuer's last commanded move (falling back to post-step velocity when it was not
//! spaced on the prior tick) toward `wish + weight * push` implicitly along those neighbour axes (`(I + g J)⁻¹`,
//! gain `g = weight * walk_speed * dt / distance_m`), keeping the wish's yaw: this damps velocity changes along the
//! push axes so a dense crowd settles instead of oscillating, keeps a wall that zeroes post-step velocity from
//! freezing the step, leaves hunters moving together free of drag, and leaves motion across the line to a neighbour
//! undamped. Only a pursuer at full chase speed is kept from backing up; each facing-frame axis is held to one walk
//! speed before scaling to unit length, so excess forward push along a wall cannot crush the sideways step that
//! clears it. The push is soft: actors still pass through one another and players are not pushed.
//!
//! At a passage one lane wide (`moved`), a pursuer bound for such a passage goes unpushed before the lane by what
//! `bound` gives — its wish where it has a route there, and else what `door` gives — so that two pursuers pressing
//! into one lane do not hold each other at its mouth and a lone hunter stopped beside a door still steps into it; once
//! in the lane (`Bound::lane`, for a stepping hunter with a `DoorStep`), it gets its pack's plain push back along the
//! lane's axis (`joined_in_lane`), where the push parts bodies before they come out without ever stopping a hunter or
//! sending it back out. Its push is still read, and counted as spared only where it was left out and non-zero. Nothing
//! allocates after `SpacingTable::of` (D-PSG42SGCEEZ762OS) and every order is fixed by actor id and cell
//! (D-276Z5EFVMZJ73CIW).

use mork_core::actors::position::MorkPosition;
use mork_core::content::{HuntTable, MORK_MAX_ACTOR_KINDS, MorkHabitus, MorkHabitusTable, SpacingContent};
use mork_core::movement::{ActorState, FULL_INPUT, MoveInput, heading_sin_cos, wish_direction};
use mork_core::world::coords::{EDGE, VOXEL_METRES};

use crate::stats::SpacingStats;

mod door;

pub(crate) use door::{DoorStep, to_a_door, to_a_door_faceted};

/// How far past its minimum a push is felt, in minimums. A push falls linearly from a whole at no distance to
/// nothing at this reach, so at the minimum it is a third strong (`1 - 1 / PUSH_REACH`), and a pair whose wishes
/// press them together, a full wish against one neighbour dead ahead, settles where the weighed push meets the
/// wish: at the minimum for a weight of three, nearer for less, and farther for more, as the shipped weight is.
const PUSH_REACH: f32 = 1.5;

/// What a hunter bound for a passage one lane wide moves by, and the unit world direction into the wall (`lane`) once
/// its leading edge is past the wall's near face (`door::to_a_door`), where the pack's push returns without ever
/// stopping it or sending it back out along that way. Only a stepping hunter (`DoorStep`) has `lane: Some`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bound {
    pub(crate) input: MoveInput,
    pub(crate) lane: Option<[f32; 2]>,
    /// In the lane, the part across it that the move is to have in place of the input's and the push's, in walks along
    /// `[-lane.z, lane.x]`: where the push would take the body out of the room it has at the door, or keep it from
    /// getting there. `None` joins the push.
    pub(crate) across: Option<f32>,
}

impl Bound {
    /// `input` as a move not in a door's lane.
    pub(crate) fn before(input: MoveInput) -> Self {
        Self { input, lane: None, across: None }
    }
}

/// What a kind asks of its pack, from its `spacing` entry, its body and the tick's length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spacing {
    /// How near another pursuer pushes, in metres: `PUSH_REACH` times the minimum the kind keeps.
    distance_m: f32,
    /// How much the push weighs against the wish.
    weight: f32,
    /// The most others read.
    candidates: usize,
    /// One-tick spring gain of a neighbour's push: `weight * walk_speed * dt / distance_m`.
    gain: f32,
    /// The kind's walk speed, in metres a second, for scaling velocity into the wish's unit frame.
    walk_speed: f32,
    /// How far along the wall that stops it a hunter without a route steps to a door, in metres.
    door_reach_m: f32,
    /// How far its goal must move before it forgets the doors it stepped to, in metres.
    door_again_m: f32,
}

impl Spacing {
    pub(crate) fn of(spacing: &SpacingContent, habitus: &MorkHabitus, dt: f32) -> Self {
        let distance_m = spacing.separation_m * PUSH_REACH;
        let weight = spacing.separation_weight;
        let walk_speed = habitus.walk_speed;
        Self {
            distance_m,
            weight,
            candidates: usize::from(spacing.separation_candidates),
            gain: weight * walk_speed * dt / distance_m,
            walk_speed,
            door_reach_m: spacing.door_reach_m,
            door_again_m: spacing.door_again_m,
        }
    }
}

/// The sim's spacing: the pack's places of a tick, and what each spaced kind asks of its pack.
pub(crate) struct SpacingTable {
    crowd: Crowd,
    kinds: [Option<Spacing>; MORK_MAX_ACTOR_KINDS],
    /// The pursuer-ticks a push was left out, since the table was made.
    spared: u64,
    /// Who had a push left out since the tick's pack was gathered, which the courses read.
    #[cfg(test)]
    spared_ids: Vec<u16>,
}

impl SpacingTable {
    /// The table for the kinds of `hunt` over `actors` actor slots, using each spaced kind's body from `habitus` and
    /// tick length `dt`, or `None` where no kind is spaced, which allocates nothing.
    pub(crate) fn of(hunt: &HuntTable, habitus: &MorkHabitusTable, dt: f32, actors: usize) -> Option<Self> {
        if !hunt.spaces() {
            return None;
        }
        let kinds: [Option<Spacing>; MORK_MAX_ACTOR_KINDS] = std::array::from_fn(|kind| {
            let kind = u8::try_from(kind).expect("a kind number is a byte");
            let spacing = hunt.spacing(kind)?;
            let body = habitus.of(kind).expect("a spaced kind has a body");
            Some(Spacing::of(&spacing, body, dt))
        });
        let cell_m = kinds.iter().flatten().map(|spacing| spacing.distance_m).fold(0.0, f32::max);
        Some(Self {
            crowd: Crowd::new(actors, cell_m),
            kinds,
            spared: 0,
            #[cfg(test)]
            spared_ids: Vec::new(),
        })
    }

    /// The bytes `of` takes from the heap.
    pub(crate) fn bytes(hunt: &HuntTable, actors: usize) -> usize {
        if hunt.spaces() { Crowd::bytes(actors) } else { 0 }
    }

    /// Starts a tick's pack: the pursuers that join it, from where they stand now, are the ones that push and are
    /// pushed this tick.
    pub(crate) fn gather(&mut self) {
        self.crowd.clear();
        #[cfg(test)]
        self.spared_ids.clear();
    }

    /// Adds mob `id`, of `kind`, standing at `position`, to the pack, if its kind is spaced.
    pub(crate) fn join(&mut self, kind: u8, id: u16, position: &MorkPosition) {
        if self.of_kind(kind).is_some() {
            self.crowd.join(id, *position);
        }
    }

    /// Drops any carried move for slot `id` when its actor leaves, so a later occupant of the slot never inherits it.
    pub(crate) fn forget(&mut self, id: u16) {
        self.crowd.forget(id);
    }

    /// `wish`, the move mob `id` of `kind` in `state` wants, with the push of the pack's others joined to it; or,
    /// where it is `bound` for a passage one lane wide, what `moved` makes of `bound` — unpushed before the lane (and
    /// counted as spared where the pack pushed it), and with the push joined to the bound move once in the lane.
    /// Records what the mob moved by for the next tick's implicit step.
    pub(crate) fn separated(
        &mut self,
        kind: u8,
        id: u16,
        state: &ActorState,
        wish: MoveInput,
        bound: impl FnOnce(&Spacing, [f32; 2]) -> Option<Bound>,
    ) -> MoveInput {
        let Some(spacing) = self.of_kind(kind).filter(|spacing| spacing.weight > 0.0) else {
            return wish;
        };
        let push = self.crowd.push(id, &state.position, &spacing);
        let velocity = self.crowd.carried(id, spacing.walk_speed, [state.velocity[0], state.velocity[2]]);
        let (input, spared) = moved(wish, velocity, push, &spacing, bound(&spacing, push.raw));
        self.crowd.remember(id, input);
        if spared {
            self.spared += 1;
            #[cfg(test)]
            self.spared_ids.push(id);
        }
        input
    }

    fn of_kind(&self, kind: u8) -> Option<Spacing> {
        self.kinds.get(usize::from(kind)).copied().flatten()
    }

    pub(crate) fn stats(&self) -> SpacingStats {
        SpacingStats { candidates: self.crowd.reads(), spared: self.spared }
    }

    /// Where the crowd stood mob `id` when the tick's pack was gathered.
    #[cfg(test)]
    pub(crate) fn place(&self, id: usize) -> MorkPosition {
        self.crowd.places[id]
    }

    /// Whether mob `id`'s push was left out since the tick's pack was gathered.
    #[cfg(test)]
    pub(crate) fn spared(&self, id: u16) -> bool {
        self.spared_ids.contains(&id)
    }

    /// The horizontal velocity `joined` would start from for `id` on this gather step.
    #[cfg(test)]
    pub(crate) fn carried(&self, id: u16, walk_speed: f32, fallback: [f32; 2]) -> [f32; 2] {
        self.crowd.carried(id, walk_speed, fallback)
    }
}

/// An empty list of a bucket, and the end of one.
const NONE: u16 = u16::MAX;

/// The most a push weighs before its weight: a crowd's pushes are summed, and a sum is held to a whole wish.
const MOST_PUSH: f32 = 1.0;

/// What a pursuer feels from its neighbours this tick: the summed unweighted push (`raw`) and the symmetric 2x2
/// radial stiffness tensor `[xx, xz, zz]` (`sum dir * dir^T`) over active neighbours.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Push {
    pub(crate) raw: [f32; 2],
    pub(crate) stiffness: [f32; 3],
}

/// A pursuer's last commanded horizontal velocity (normalised by walk speed) and the gather step it was recorded on.
#[derive(Clone, Copy, Default)]
struct LastMove {
    step: u32,
    velocity: [f32; 2],
}

/// Where pursuers stand, bucketed by grid cell, for one tick.
pub(crate) struct Crowd {
    /// The grid cell's edge, in metres: the farthest any kind pushes, so that a push is read from a bucket's
    /// neighbours alone.
    cell_m: f32,
    /// The first pursuer of each bucket, by actor id, `NONE` for an empty one. A power of two long.
    heads: Box<[u16]>,
    /// The pursuer after each, in its bucket.
    next: Box<[u16]>,
    /// Where each pursuer stood when it joined.
    places: Box<[MorkPosition]>,
    /// Each pursuer's last commanded move, so a wall blocking post-step velocity does not freeze the implicit step.
    last: Box<[LastMove]>,
    /// The gather count, incremented on every `clear` (never zero once started).
    step: u32,
    /// The candidates read since the crowd was made.
    reads: u64,
}

impl Crowd {
    /// A crowd of at most `actors` pursuers whose grid cells are `cell_m` metres.
    pub(crate) fn new(actors: usize, cell_m: f32) -> Self {
        Self {
            cell_m,
            heads: vec![NONE; Self::buckets(actors)].into_boxed_slice(),
            next: vec![NONE; actors].into_boxed_slice(),
            places: vec![MorkPosition::default(); actors].into_boxed_slice(),
            last: vec![LastMove::default(); actors].into_boxed_slice(),
            step: 0,
            reads: 0,
        }
    }

    /// The buckets of a crowd of `actors`: a power of two, at least eight times as many, so that cells of a
    /// pack seldom share one (a candidate read of another cell is still a read, and counts against the cap).
    fn buckets(actors: usize) -> usize {
        (actors * 8).next_power_of_two().max(64)
    }

    pub(crate) fn bytes(actors: usize) -> usize {
        Self::buckets(actors) * size_of::<u16>()
            + actors * (size_of::<u16>() + size_of::<MorkPosition>() + size_of::<LastMove>())
    }

    /// Empties the grid, for a tick's pursuers to join. The links go too: `push` follows that of a pursuer which
    /// may not have joined.
    pub(crate) fn clear(&mut self) {
        self.heads.fill(NONE);
        self.next.fill(NONE);
        self.step = self.step.wrapping_add(1);
        if self.step == 0 {
            self.step = 1;
            self.last.fill(LastMove::default());
        }
    }

    /// Drops the carried move of slot `id`.
    fn forget(&mut self, id: u16) {
        self.last[usize::from(id)] = LastMove::default();
    }

    /// The horizontal velocity (in metres a second) that `joined` starts from for `id`: its commanded move from the
    /// previous tick when `id` was spaced then, else `fallback`.
    fn carried(&self, id: u16, walk_speed: f32, fallback: [f32; 2]) -> [f32; 2] {
        let last = self.last[usize::from(id)];
        if self.step > 1 && last.step == self.step - 1 {
            [last.velocity[0] * walk_speed, last.velocity[1] * walk_speed]
        } else {
            fallback
        }
    }

    /// Records the commanded move `input` for `id` on this tick, in world axes normalised by walk speed.
    fn remember(&mut self, id: u16, input: MoveInput) {
        let (sin, cos) = heading_sin_cos(input.yaw);
        let full = f32::from(FULL_INPUT);
        let forward = f32::from(input.forward) / full;
        let strafe = f32::from(input.strafe) / full;
        let mut vx = forward * sin + strafe * cos;
        let mut vz = forward * cos - strafe * sin;
        let speed = vx.hypot(vz);
        if speed > 1.0 {
            vx /= speed;
            vz /= speed;
        }
        self.last[usize::from(id)] = LastMove { step: self.step, velocity: [vx, vz] };
    }

    /// Adds pursuer `id` at `place`, first in its bucket.
    pub(crate) fn join(&mut self, id: u16, place: MorkPosition) {
        let bucket = self.bucket(self.cell(&place));
        self.places[usize::from(id)] = place;
        self.next[usize::from(id)] = std::mem::replace(&mut self.heads[bucket], id);
    }

    /// The candidates read since the crowd was made.
    pub(crate) fn reads(&self) -> u64 {
        self.reads
    }

    /// The grid cell `place` is in, by horizontal metres from the origin.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // a cell of a bounded world
    fn cell(&self, place: &MorkPosition) -> [i64; 2] {
        let chunk_m = f64::from(VOXEL_METRES) * EDGE as f64;
        let cell = |axis: usize| {
            let metres = f64::from(place.chunk[axis]) * chunk_m + f64::from(place.offset[axis]);
            (metres / f64::from(self.cell_m)).floor() as i64
        };
        [cell(0), cell(2)]
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a hash, masked
    fn bucket(&self, [x, z]: [i64; 2]) -> usize {
        let hash = (x as u64).wrapping_mul(0x9E37_79B1_85EB_CA87) ^ (z as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        ((hash >> 32) as usize) & (self.heads.len() - 1)
    }

    /// The push on pursuer `id` at `place`, in metres east and south, unweighted, alongside the symmetric 2x2 radial
    /// stiffness tensor (`sum dir * dir^T`) of its active neighbours: each of the others within `spacing`'s distance
    /// adds, away from it, the share of the distance still between them and its unit axis to the stiffness tensor.
    /// When the summed push exceeds a whole wish, both push and stiffness are scaled by the same factor so dense
    /// scrums do not overdamp a capped push. At most `spacing`'s candidates are read: first the bucket of `place`,
    /// the pursuer's own, from the one after it round to the one before it, then the neighbouring buckets in a fixed
    /// order, each in the reverse of the order they joined. So each of a bucket that holds more than the candidates
    /// reads others than its fellows do and is pushed its own way, which brings a pile apart. A pair that stands at
    /// one point is pushed apart along a direction the pair's ids make, each from the other.
    pub(crate) fn push(&mut self, id: u16, place: &MorkPosition, spacing: &Spacing) -> Push {
        let [cell_x, cell_z] = self.cell(place);
        let own = self.bucket([cell_x, cell_z]);
        let (mut push, mut stiffness, mut read) = ([0.0_f32; 2], [0.0_f32; 3], 0);
        // The pursuers from `from` up to `until`; false once the candidates are read.
        let mut take = |from: u16, until: u16| {
            let mut other = from;
            while other != until && other != NONE {
                if read == spacing.candidates {
                    return false;
                }
                read += 1;
                if let Some((dir, share)) =
                    away_from(id, place, other, &self.places[usize::from(other)], spacing.distance_m)
                {
                    push[0] += dir[0] * share;
                    push[1] += dir[1] * share;
                    stiffness[0] += dir[0] * dir[0];
                    stiffness[1] += dir[0] * dir[1];
                    stiffness[2] += dir[1] * dir[1];
                }
                other = self.next[usize::from(other)];
            }
            true
        };
        if take(self.next[usize::from(id)], NONE) && take(self.heads[own], id) {
            let (mut seen, mut visited) = ([own; 9], 1);
            'cells: for dz in -1..=1 {
                for dx in -1..=1 {
                    let bucket = self.bucket([cell_x + dx, cell_z + dz]);
                    // Neighbouring cells may share a bucket, which is read once.
                    if seen[..visited].contains(&bucket) {
                        continue;
                    }
                    seen[visited] = bucket;
                    visited += 1;
                    if !take(self.heads[bucket], NONE) {
                        break 'cells;
                    }
                }
            }
        }
        self.reads += read as u64;
        let length = push[0].hypot(push[1]);
        if length > MOST_PUSH {
            let scale = MOST_PUSH / length;
            push = [push[0] * scale, push[1] * scale];
            stiffness = [stiffness[0] * scale, stiffness[1] * scale, stiffness[2] * scale];
        }
        Push { raw: push, stiffness }
    }
}

/// Unit direction away from `other` at `there` and share of `distance_m` still between them, or `None` at or beyond
/// `distance_m`.
fn away_from(
    id: u16,
    place: &MorkPosition,
    other: u16,
    there: &MorkPosition,
    distance_m: f32,
) -> Option<([f32; 2], f32)> {
    let [dx, dy, dz] = place.to(there);
    let apart = (dx * dx + dy * dy + dz * dz).sqrt();
    if apart >= distance_m {
        return None;
    }
    let share = 1.0 - apart / distance_m;
    let across = dx.hypot(dz);
    let direction = if across > 1e-4 {
        [-dx / across, -dz / across]
    } else {
        // On one another: the lower of the two goes east, the higher west, turned by the pair.
        let (low, high) = (id.min(other), id.max(other));
        let turn = f32::from(low) * 2.399_963 + f32::from(high) * 0.618_034;
        let along = [turn.cos(), turn.sin()];
        if id == low { along } else { [-along[0], -along[1]] }
    };
    Some((direction, share))
}

/// `wish` with `push` joined to it, stepping from horizontal `velocity` (the pursuer's last commanded move in metres
/// a second, or its post-step velocity when not spaced on the prior tick) toward `wish + weight * push` implicitly
/// along the neighbours' stiffness tensor `J` (`(I + g J) Δu = target - prev`): damps velocity changes along the push
/// axes so a crowd settles rather than oscillating while hunters moving together feel no drag and motion across the
/// line to a neighbour stays undamped. Keeps the wish's yaw, projects back into its facing frame, and holds each axis
/// to one walk speed before scaling to unit length.
pub(crate) fn joined(wish: MoveInput, velocity: [f32; 2], push: Push, spacing: &Spacing) -> MoveInput {
    let damped = spacing.gain > 0.0 && push.stiffness != [0.0, 0.0, 0.0];
    if spacing.weight <= 0.0 || (!damped && push.raw == [0.0, 0.0]) {
        return wish;
    }
    let (sin, cos) = heading_sin_cos(wish.yaw);
    let full = f32::from(FULL_INPUT);
    let forward = f32::from(wish.forward) / full;
    let strafe = f32::from(wish.strafe) / full;
    // Target move (wish + weighted push) and prior velocity, both in world axes scaled by walk speed.
    let target_x = forward * sin + strafe * cos + spacing.weight * push.raw[0];
    let target_z = forward * cos - strafe * sin + spacing.weight * push.raw[1];
    let [prev_x, prev_z] = if spacing.walk_speed > 0.0 {
        [velocity[0] / spacing.walk_speed, velocity[1] / spacing.walk_speed]
    } else {
        [0.0, 0.0]
    };
    let diff_x = target_x - prev_x;
    let diff_z = target_z - prev_z;
    // Implicit 2x2 solve `(I + g J)(move - prev) = target - prev`: with `J = sum dir * dir^T` symmetric positive
    // semi-definite and `g >= 0`, `det >= 1`.
    let diag_x = 1.0 + spacing.gain * push.stiffness[0];
    let off = spacing.gain * push.stiffness[1];
    let diag_z = 1.0 + spacing.gain * push.stiffness[2];
    let det = diag_x * diag_z - off * off;
    let move_x = prev_x + (diag_z * diff_x - off * diff_z) / det;
    let move_z = prev_z + (-off * diff_x + diag_x * diff_z) / det;
    // Project back into the wish's facing frame.
    let u_ahead = move_x * sin + move_z * cos;
    // Only a pursuer at full chase speed is kept from backing up; one braking near its reach can still yield.
    let floor = if wish.forward == FULL_INPUT { 0.0 } else { -1.0 };
    // Hold each facing-frame axis to one walk speed before scaling to unit length, so excess forward push along a
    // wall cannot crush the sideways step that clears it.
    let mut ahead = u_ahead.clamp(floor, 1.0);
    let mut aside = (move_x * cos - move_z * sin).clamp(-1.0, 1.0);
    let speed = ahead.hypot(aside);
    if speed > 1.0 {
        ahead /= speed;
        aside /= speed;
    }
    let axis = |share: f32| quantised(share * full);
    MoveInput { forward: axis(ahead), strafe: axis(aside), ..wish }
}

/// The least the part of a move along a door's lane is cut to under a push, in walks. It is a bound on that part and
/// not on the speed: with the part across at its most (`1.0`) the two are scaled to one walk, and
/// `0.5 / sqrt(1.25) = 0.447` of a walk is left along the lane.
///
/// - Hunters that step through one door from opposite sides pass one another, since no push can hold a stepping one in
///   the lane. Two that walk straight in and head on have no step and no such bound: their pushes can still hold them.
/// - A step may take four times the ticks its way needs (`budget` in `door::to_a_door`) and the lane takes at most 2.3
///   times them at 0.447, so a push alone never runs a step out of ticks.
/// - It leaves a push room to part two that enter on one tick: were one held at half pace all the way and the other not
///   at all, they would be 0.6 m apart after a one-voxel wall and a body (1.2 m), where the base game's keep 0.5 m.
const LEAST_LANE_PACE: f32 = 0.5;

/// `input`, a bound move in a door's lane, with `push` joined to it at `weight` in the lane's frame: in world space,
/// `weight * push` is added whole to `wish_direction(input)`, the part along `lane` (the unit world vector into the
/// wall) is clamped to `LEAST_LANE_PACE..=1.0` so a push never stops a hunter or sends it back out, and the part across
/// `lane` is clamped to `-1.0..=1.0` so that a cross push the door's walls swallow costs little headway along the lane.
/// Turned into the facing's frame, any component past `1.0` scales both by the larger so clamping never turns the move.
/// With no push or zero weight, returns `input` bit for bit. Where `across` is given it is the part across, and the
/// push joins only along `lane`; the two are rounded to the facing once.
pub(crate) fn joined_in_lane(
    input: MoveInput,
    push: [f32; 2],
    weight: f32,
    (lane, across): ([f32; 2], Option<f32>),
) -> MoveInput {
    if weight <= 0.0 || (push[0] == 0.0 && push[1] == 0.0) {
        return input;
    }
    let moved = wish_direction(input);
    let sum = [moved[0] + weight * push[0], moved[1] + weight * push[1]];
    let along = (sum[0] * lane[0] + sum[1] * lane[1]).clamp(LEAST_LANE_PACE, 1.0);
    let cross = [-lane[1], lane[0]];
    let across = across.unwrap_or_else(|| across_of(sum, lane)).clamp(-1.0, 1.0);
    let world = [along * lane[0] + across * cross[0], along * lane[1] + across * cross[1]];
    let (sin, cos) = heading_sin_cos(input.yaw);
    let mut ahead = world[0] * sin + world[1] * cos;
    let mut aside = world[0] * cos - world[1] * sin;
    let peak = ahead.abs().max(aside.abs());
    if peak > 1.0 {
        ahead /= peak;
        aside /= peak;
    }
    let full = f32::from(FULL_INPUT);
    MoveInput { forward: quantised(ahead * full), strafe: quantised(aside * full), ..input }
}

/// The part of `way` across `lane`, along `[-lane.z, lane.x]`.
fn across_of([x, z]: [f32; 2], lane: [f32; 2]) -> f32 {
    z * lane[0] - x * lane[1]
}

/// What a pursuer moves by, and whether a push was left out: not `bound`, the push joined to `wish` via `joined`;
/// `bound` and not in the lane (`lane: None`), the bound move unpushed (D-RKBGQLEFAYO4LGIZ), counted as spared where
/// the push is non-zero; `bound` and in the lane (`lane: Some(lane)`), the plain clamped push joined along `lane` by
/// `joined_in_lane`, not spared. At the mouth a push holds two bodies in balance; in the lane it is there to part
/// them, and stops neither.
pub(crate) fn moved(
    wish: MoveInput,
    velocity: [f32; 2],
    push: Push,
    spacing: &Spacing,
    bound: Option<Bound>,
) -> (MoveInput, bool) {
    match bound {
        None => (joined(wish, velocity, push, spacing), false),
        Some(Bound { input, lane: None, .. }) => (input, push.raw != [0.0, 0.0]),
        Some(Bound { input, lane: Some(lane), across }) => {
            (joined_in_lane(input, push.raw, spacing.weight, (lane, across)), false)
        }
    }
}

#[allow(clippy::cast_possible_truncation)] // within `-FULL_INPUT..=FULL_INPUT`
fn quantised(strength: f32) -> i8 {
    strength.round() as i8
}

#[cfg(test)]
mod tests;
