//! Spacing, the soft separation of call 9: the hunters of a pack keep from standing on one another. A kind is spaced
//! by its content's `spacing` entry, whether it follows routes or not, and the sim holds one table for all of them,
//! where any loaded kind is spaced. Each tick the spaced hunters' places are bucketed into a fixed table by the grid
//! cell they stand in, and each is pushed away from those within its kind's distance, read from its own bucket first
//! and then its neighbours', in a fixed order, and at most the kind's candidates in all: a pack in one bucket costs
//! pursuers × candidates reads, not pursuers squared. The push joins a pursuer's own wish into the one `MoveInput`, in
//! its facing's frame, so that it sidesteps and slows and never turns from what it faces. It is soft: actors still
//! pass through one another and players are not pushed. At a passage one lane wide (`moved`), a pursuer bound for such
//! a passage goes unpushed before the lane by what `bound` gives — its wish where it has a route there, and else what
//! `door` gives — and gets its pack's push back once in the lane (`Bound::lane`, for a hunter without routes), where
//! the push slows it and never stops it or sends it back out: at the mouth a push holds two bodies in balance, and in
//! the lane it is there to part them before they come out. Its push is still read, and counted as spared only where it
//! was left out and non-zero. Nothing here allocates after `SpacingTable::of` (D-PSG42SGCEEZ762OS) and every order is
//! fixed by actor id and cell (D-276Z5EFVMZJ73CIW).

use mork_core::actors::position::MorkPosition;
use mork_core::content::{HuntTable, MORK_MAX_ACTOR_KINDS, SpacingContent};
use mork_core::movement::{FULL_INPUT, MoveInput, heading_sin_cos, wish_direction};
use mork_core::world::coords::{EDGE, VOXEL_METRES};

use crate::stats::SpacingStats;

mod door;

pub(crate) use door::{DoorStep, to_a_door};

/// How far past its minimum a push is felt, in minimums. A push falls linearly from a whole at no distance to
/// nothing at this reach, so at the minimum it is a third strong (`1 - 1 / PUSH_REACH`), and a pair whose wishes
/// press them together, a full wish against one neighbour dead ahead, settles where the weighed push meets the
/// wish: at the minimum for a weight of three, nearer for less, and farther for more, as the shipped weight is.
const PUSH_REACH: f32 = 1.5;

/// What a hunter bound for a passage one lane wide moves by, and the unit world direction into the wall (`lane`) once
/// its leading edge is past the wall's near face (`door::to_a_door`), where the pack's push returns without ever
/// stopping it or sending it back out along that way. A hunter with a route always has `lane: None`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bound {
    pub(crate) input: MoveInput,
    pub(crate) lane: Option<[f32; 2]>,
}

/// What a kind asks of its pack, from its `spacing` entry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spacing {
    /// How near another pursuer pushes, in metres: `PUSH_REACH` times the minimum the kind keeps.
    distance_m: f32,
    /// How much the push weighs against the wish.
    weight: f32,
    /// The most others read.
    candidates: usize,
    /// How far along the wall that stops it a hunter without a route steps to a door, in metres.
    door_reach_m: f32,
    /// How far its goal must move before it forgets the doors it stepped to, in metres.
    door_again_m: f32,
}

impl Spacing {
    pub(crate) fn of(spacing: &SpacingContent) -> Self {
        Self {
            distance_m: spacing.separation_m * PUSH_REACH,
            weight: spacing.separation_weight,
            candidates: usize::from(spacing.separation_candidates),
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
    /// The table for the kinds of `hunt` over `actors` actor slots, or `None` where no kind is spaced, which
    /// allocates nothing.
    pub(crate) fn of(hunt: &HuntTable, actors: usize) -> Option<Self> {
        if !hunt.spaces() {
            return None;
        }
        let kinds: [Option<Spacing>; MORK_MAX_ACTOR_KINDS] = std::array::from_fn(|kind| {
            let kind = u8::try_from(kind).expect("a kind number is a byte");
            hunt.spacing(kind).map(|spacing| Spacing::of(&spacing))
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

    /// `wish`, the move mob `id` of `kind` at `position` wants, with the push of the pack's others joined to it; or,
    /// where it is `bound` for a passage one lane wide, what `moved` makes of `bound` — unpushed before the lane (and
    /// counted as spared where the pack pushed it), and with the push joined to the bound move once in the lane.
    pub(crate) fn separated(
        &mut self,
        kind: u8,
        id: u16,
        position: &MorkPosition,
        wish: MoveInput,
        bound: impl FnOnce(&Spacing) -> Option<Bound>,
    ) -> MoveInput {
        let Some(spacing) = self.of_kind(kind).filter(|spacing| spacing.weight > 0.0) else {
            return wish;
        };
        let push = self.crowd.push(id, position, &spacing);
        let (moved, spared) = moved(wish, push, spacing.weight, bound(&spacing));
        if spared {
            self.spared += 1;
            #[cfg(test)]
            self.spared_ids.push(id);
        }
        moved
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
}

/// An empty list of a bucket, and the end of one.
const NONE: u16 = u16::MAX;

/// The most a push weighs before its weight: a crowd's pushes are summed, and a sum is held to a whole wish.
const MOST_PUSH: f32 = 1.0;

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
            reads: 0,
        }
    }

    /// The buckets of a crowd of `actors`: a power of two, at least eight times as many, so that cells of a
    /// pack seldom share one (a candidate read of another cell is still a read, and counts against the cap).
    fn buckets(actors: usize) -> usize {
        (actors * 8).next_power_of_two().max(64)
    }

    pub(crate) fn bytes(actors: usize) -> usize {
        Self::buckets(actors) * size_of::<u16>() + actors * size_of::<u16>() + actors * size_of::<MorkPosition>()
    }

    /// Empties the grid, for a tick's pursuers to join. The links go too: `push` follows that of a pursuer which
    /// may not have joined.
    pub(crate) fn clear(&mut self) {
        self.heads.fill(NONE);
        self.next.fill(NONE);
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

    /// The push on pursuer `id` at `place`, in metres east and south, unweighted: each of the others within
    /// `spacing`'s distance adds, away from it, the share of the distance still between them. At most
    /// `spacing`'s candidates are read: first the bucket of `place`, the pursuer's own, from the one after it
    /// round to the one before it, then the neighbouring buckets in a fixed order, each in the reverse of the
    /// order they joined. So each of a bucket that holds more than the candidates reads others than its
    /// fellows do and is pushed its own way, which brings a pile apart. A pair that stands at one point is pushed
    /// apart along a direction the pair's ids make, each from the other.
    pub(crate) fn push(&mut self, id: u16, place: &MorkPosition, spacing: &Spacing) -> [f32; 2] {
        let [cell_x, cell_z] = self.cell(place);
        let own = self.bucket([cell_x, cell_z]);
        let (mut push, mut read) = ([0.0_f32; 2], 0);
        // The pursuers from `from` up to `until`; false once the candidates are read.
        let mut take = |from: u16, until: u16| {
            let mut other = from;
            while other != until && other != NONE {
                if read == spacing.candidates {
                    return false;
                }
                read += 1;
                let away = away_from(id, place, other, &self.places[usize::from(other)], spacing.distance_m);
                push[0] += away[0];
                push[1] += away[1];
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
            push = [push[0] / length * MOST_PUSH, push[1] / length * MOST_PUSH];
        }
        push
    }
}

/// What the pursuer `id` at `place` is pushed by `other` at `there`: away from it, by the share of `distance_m`
/// that is still between them, nothing from beyond it.
fn away_from(id: u16, place: &MorkPosition, other: u16, there: &MorkPosition, distance_m: f32) -> [f32; 2] {
    let [dx, dy, dz] = place.to(there);
    let apart = (dx * dx + dy * dy + dz * dz).sqrt();
    if apart >= distance_m {
        return [0.0, 0.0];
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
    [direction[0] * share, direction[1] * share]
}

/// `wish` with `push` joined to it, as the push's `weight` has it: the wish's direction and the push, summed in the
/// frame of the facing the wish holds, so that the pursuer keeps its yaw and moves along it and across it.
pub(crate) fn joined(wish: MoveInput, push: [f32; 2], weight: f32) -> MoveInput {
    if weight <= 0.0 || (push[0] == 0.0 && push[1] == 0.0) {
        return wish;
    }
    let (sin, cos) = heading_sin_cos(wish.yaw);
    let full = f32::from(FULL_INPUT);
    let pushed_ahead = f32::from(wish.forward) / full + weight * (push[0] * sin + push[1] * cos);
    // A pursuer that goes forward is slowed to a stand by the pack and never sent back from where it goes.
    let ahead = if wish.forward > 0 { pushed_ahead.max(0.0) } else { pushed_ahead };
    let aside = f32::from(wish.strafe) / full + weight * (push[0] * cos - push[1] * sin);
    let axis = |share: f32| quantised(share.clamp(-1.0, 1.0) * full);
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
/// With no push or zero weight, returns `input` bit for bit.
pub(crate) fn joined_in_lane(input: MoveInput, push: [f32; 2], weight: f32, lane: [f32; 2]) -> MoveInput {
    if weight <= 0.0 || (push[0] == 0.0 && push[1] == 0.0) {
        return input;
    }
    let moved = wish_direction(input);
    let sum = [moved[0] + weight * push[0], moved[1] + weight * push[1]];
    let cross = [-lane[1], lane[0]];
    let along = (sum[0] * lane[0] + sum[1] * lane[1]).clamp(LEAST_LANE_PACE, 1.0);
    let across = (sum[0] * cross[0] + sum[1] * cross[1]).clamp(-1.0, 1.0);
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

/// What a pursuer moves by, and whether a push was left out: not `bound`, the push joined to `wish`; `bound` and not
/// in the lane (`lane: None`), the bound move unpushed (D-RKBGQLEFAYO4LGIZ), counted as spared where the push is
/// non-zero; `bound` and in the lane (`lane: Some(lane)`), the push joined along `lane` by `joined_in_lane`, not
/// spared. At the mouth a push holds two bodies in balance; in the lane it is there to part them, and stops neither.
pub(crate) fn moved(wish: MoveInput, push: [f32; 2], weight: f32, bound: Option<Bound>) -> (MoveInput, bool) {
    match bound {
        None => (joined(wish, push, weight), false),
        Some(Bound { input, lane: None }) => (input, push != [0.0, 0.0]),
        Some(Bound { input, lane: Some(lane) }) => (joined_in_lane(input, push, weight, lane), false),
    }
}

#[allow(clippy::cast_possible_truncation)] // within `-FULL_INPUT..=FULL_INPUT`
fn quantised(strength: f32) -> i8 {
    strength.round() as i8
}

#[cfg(test)]
mod tests;
