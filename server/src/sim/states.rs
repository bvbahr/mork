//! Where each mob stands on a tick (slice/tiers, DESIGN-straight section 5), which is counted, and which bashing acts
//! on. An obstruction is read on the tick that asks (unloaded ground reads as solid and can be one), and the line it
//! is looked for on runs to the remembered place, so that a hunter knows no more than it saw.

use std::cell::RefCell;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{HuntContent, MorkHabitus};
use mork_core::movement::{
    ActorState, FULL_INPUT, Ladders, MoveInput, SKIN, Solids, bearing_voxels, duration_ticks, overhead_voxels,
    overlaps_solid, wish_direction,
};
use mork_core::world::block::Facing;
use mork_core::world::cone::line_of_sight_clear;
use mork_core::world::coords::{VOXEL_METRES, VOXELS_PER_METRE};
use mork_core::world::{ChunkPos, VoxelPos};

use crate::actors::ActorHandle;
use crate::block::Shared;
use crate::mobs::{Sample, Tier, steer_towards, yaw_from_radians};
use crate::residency::Residency;
use crate::stages::{OBSTRUCTIONS_EVERY, Obstruction};
use crate::stats::MobState;

use super::Sim;

#[cfg(test)]
mod tests;

/// What a full step left of a hunter that holds a target.
pub(super) struct Stepped<'a> {
    pub(super) habitus: &'a MorkHabitus,
    pub(super) hunt: HuntContent,
    /// The velocity the step tried: what its walk gives before any block is met (`movement::walking`).
    pub(super) tried: [f32; 3],
    /// Its state after the step.
    pub(super) after: ActorState,
    /// What the step was asked for.
    pub(super) intent: MoveInput,
    /// Where it remembers its target.
    pub(super) place: MorkPosition,
    /// Whether that target is a player it holds a sight of.
    pub(super) in_sight: bool,
    /// Whether the sample starts anew on this tick (a new target or the start of a door step).
    pub(super) reset_sample: bool,
    /// Whether a block in its body held it where it was.
    pub(super) held: bool,
}

impl Sim {
    /// The state of the hunter `handle` after its step, its sample kept up with it: it has one only while it is
    /// trying to get on, so that it is stuck no sooner than `stuck_s` after it set off. One under or over its place
    /// but not at it is still trying, and is so only for as long as it is stuck. The sample also starts anew with a
    /// new target, when a step to a door begins, and on a change of tier (`walk_reduced_mobs`).
    pub(super) fn hunter_state(&mut self, handle: ActorHandle, stepped: &Stepped<'_>, tick_hz: u32) -> MobState {
        let sample = self.mobs.sample_mut(handle);
        if stepped.reset_sample {
            *sample = Sample::NONE;
        }
        let stood = sample.stood_for(&stepped.after.position, self.ran, stepped.hunt.stuck_m);
        let state = state_of(stepped, stood >= duration_ticks(stepped.hunt.stuck_s, tick_hz), &self.residency);
        let trying = match state {
            MobState::Blocked | MobState::StuckUnobstructed | MobState::OnItsWay => true,
            MobState::UnderOrOver => !across(&stepped.after.position, &stepped.place, stepped.hunt.arrive_m),
            _ => false,
        };
        if !trying {
            *sample = Sample::NONE;
        }
        state
    }

    /// Keeps what stands in the way of the hunter `handle`, where it is blocked and the tick is one on which the
    /// stages' log takes obstructions.
    pub(super) fn note_obstructions(
        &self,
        shared: &Shared,
        tick: u64,
        handle: ActorHandle,
        state: MobState,
        stepped: &Stepped<'_>,
    ) {
        if state == MobState::Blocked
            && tick.is_multiple_of(OBSTRUCTIONS_EVERY)
            && let Some(recording) = self.laps.recording()
        {
            let body = stepped.after.position;
            obstructions(stepped, &self.residency, |voxel| {
                shared.stats.keep_obstruction(recording, Obstruction { tick, mob: handle, voxel, body });
            });
        }
    }

    /// Counts where the mob `handle` stands on this tick. `stepped` is its state where the full tier stepped it as
    /// a hunter.
    pub(super) fn count_state(&mut self, handle: ActorHandle, stepped: Option<MobState>) {
        let Some(mob) = self.mobs.get(handle) else { return };
        let state = if mob.target().is_none() {
            MobState::WithoutTarget
        } else if mob.tier != Tier::Full {
            MobState::Far
        } else {
            // One whose eye is out of the world takes no step, and keeps after its target.
            stepped.unwrap_or(MobState::OnItsWay)
        };
        self.states.count(state);
    }
}

/// The first of the states that fits.
fn state_of(stepped: &Stepped<'_>, stuck: bool, ground: &Residency) -> MobState {
    let Stepped { habitus, hunt, after, place, in_sight, held, .. } = *stepped;
    if !after.grounded {
        return MobState::InAir;
    }
    let obstructed_at_reach =
        at_reach(stepped).then(|| in_line(habitus, &after, &place, ground).is_some() || ahead(stepped, ground));
    // Over an open way down it has not arrived: the question its walk asks.
    let open = over_an_open_way_down(habitus, hunt.arrive_m, &after.position, &place, ground);
    // One a block in its body holds cannot move at all, and hits that block with no wait.
    if !open
        && at_under_or_over(habitus, hunt.arrive_m, &after.position, &place)
        && (held || obstructed_at_reach != Some(false))
    {
        return MobState::UnderOrOver;
    }
    if open && held {
        return MobState::Blocked;
    }
    if obstructed_at_reach == Some(false) {
        return MobState::AtPlayer;
    }
    if !open && !in_sight && across(&after.position, &place, hunt.arrive_m) {
        return MobState::AtEmptyPlace;
    }
    if !stuck {
        MobState::OnItsWay
    } else if held || obstructed_at_reach.unwrap_or_else(|| ahead(stepped, ground)) {
        MobState::Blocked
    } else if near_under_or_over(habitus, &after.position, &place)
        && lies_between(habitus, &after.position, &place, ground)
    {
        MobState::UnderOrOver
    } else {
        MobState::StuckUnobstructed
    }
}

/// Calls `each` with what lies between a body of `habitus` at `at` and `place`: the blocks that body, set at the
/// place across, would meet in the first layer it cannot pass there. For a place below that is the layer it rests on,
/// and for one above the first from its head up, no higher than the place, of which the blocks within its reach of the
/// top of its head, and none where a lower block is over the middle of its head. Asked for a whole body where the
/// player stood, so that nothing is dug where the way is open, and that a pack goes on until a hole lets one through.
pub(super) fn between(
    habitus: &MorkHabitus,
    at: &MorkPosition,
    place: &MorkPosition,
    ground: &Residency,
    mut each: impl FnMut([i32; 3]),
) {
    let [dx, dy, dz] = at.to(place);
    let Some(there) = at.moved([dx, 0.0, dz]) else { return };
    let held = Held(ground);
    if dy <= 0.0 {
        bearing_voxels(habitus, &there, &held, each);
        return;
    }
    let Some(crown) = at.moved([0.0, habitus.height - SKIN, 0.0]) else { return };
    let [x, top, z] = crown.voxel();
    let rise = habitus.reach.min(dy - habitus.height);
    overhead_voxels(habitus, &there, rise, &held, |voxel| {
        let [cx, cy, cz] = at.to(&MorkPosition::of_voxel_centre(voxel));
        let apart = [cx, cy - habitus.height, cz].map(|metres| (metres.abs() - VOXEL_METRES / 2.0).max(0.0));
        let in_reach = apart.map(|metres| metres * metres).iter().sum::<f32>() <= habitus.reach * habitus.reach;
        if in_reach && !(top + 1..voxel[1]).any(|y| held.solid([x, y, z])) {
            each(voxel);
        }
    });
}

/// Whether anything lies `between`.
fn lies_between(habitus: &MorkHabitus, at: &MorkPosition, place: &MorkPosition, ground: &Residency) -> bool {
    let mut any = false;
    between(habitus, at, place, ground, |_| any = true);
    any
}

/// The held ground alone: what is not held stops an actor, and is no floor or ceiling to dig through.
struct Held<'a>(&'a Residency);

impl Solids for Held<'_> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        let [x, y, z] = voxel;
        self.0.voxel(VoxelPos::new(x, y, z)).is_some() && self.0.solid(voxel)
    }
}

impl Ladders for Held<'_> {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.0.ladder(voxel)
    }
}

/// Whether a body at `at` is within `arrive_m` of `place` across, as near as its kind walks to.
fn across(at: &MorkPosition, place: &MorkPosition, arrive_m: f32) -> bool {
    let [dx, _, dz] = at.to(place);
    dx * dx + dz * dz <= arrive_m * arrive_m
}

/// Whether a body of `habitus` at `at` is at `place` across (within `arrive_m`) and more than its step height below
/// or above it, so that walking takes it no nearer.
fn at_under_or_over(habitus: &MorkHabitus, arrive_m: f32, at: &MorkPosition, place: &MorkPosition) -> bool {
    across(at, place, arrive_m) && at.to(place)[1].abs() > habitus.step_height
}

/// Whether a body of `habitus` at `at` is within its reach of `place` across and more than its step height below or
/// above it: near enough to it that one its pack holds there is under or over it.
fn near_under_or_over(habitus: &MorkHabitus, at: &MorkPosition, place: &MorkPosition) -> bool {
    let [dx, dy, dz] = at.to(place);
    dy.abs() > habitus.step_height && dx * dx + dz * dz <= habitus.reach * habitus.reach
}

/// Whether a body at `at` is at `place` across (within `arrive_m`) and over it by more than its step height with
/// nothing between: the way down is open, and a hunter that stood here could be left on the rim of it for good
/// (slice/bashing, section 3).
fn over_an_open_way_down(
    habitus: &MorkHabitus,
    arrive_m: f32,
    at: &MorkPosition,
    place: &MorkPosition,
    ground: &Residency,
) -> bool {
    at_under_or_over(habitus, arrive_m, at, place) && at.to(place)[1] < 0.0 && !lies_between(habitus, at, place, ground)
}

/// Width of the braking band centred on `reach`: the greater of kinematic stopping distance `v² / (2a)` and one
/// tick's stride `v * dt`, capped at `2 * reach` so `reach` stays at the band's midpoint and distance-only braking
/// beyond `reach` gives at least half input (a straight walk's horizontal cap can be smaller, down to `1` outside
/// `arrive_m`).
fn brake_distance(habitus: &MorkHabitus, dt: f32) -> f32 {
    let stride = habitus.walk_speed * dt;
    let band = if habitus.ground_acceleration > 0.0 {
        (habitus.walk_speed * habitus.walk_speed / (2.0 * habitus.ground_acceleration)).max(stride)
    } else {
        stride
    };
    band.min(2.0 * habitus.reach)
}

/// Forward input across the braking band centred on `reach`. Walking straight when not over an open way down passes
/// `Some(horiz)` so an elevated target cannot induce horizontal hopping beneath it; a route or a hunter over an open
/// way down passes `None`, so neither is held back by a tiny horizontal offset.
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

/// The straight walk of a hunter in `state` to the `place` of a player in sight: ramps `forward` across the braking
/// band centred on `reach` so a hunter near its reach slows smoothly instead of stepping between full speed and rest.
/// Only a hunter under or over its target (within `arrive_m` across and past `step_height` vertically) with the way
/// closed stands for being there; over an open way down it keeps its facing when nearly aligned and walks off without
/// the horizontal braking cap holding it at the rim. Beyond `reach` and outside `arrive_m`, a straight hunter always
/// gets at least `1` forward input so a wide braking band cannot round its approach to rest before it arrives.
pub(super) fn straight_to_seen(
    habitus: &MorkHabitus,
    arrive_m: f32,
    dt: f32,
    state: &ActorState,
    place: &MorkPosition,
    ground: &Residency,
) -> MoveInput {
    let at = &state.position;
    let [dx, dy, dz] = at.to(place);
    let horiz_sq = dx * dx + dz * dz;
    let yaw = if horiz_sq > 1e-8 { yaw_from_radians(dx.atan2(dz)) } else { state.yaw };
    let open = over_an_open_way_down(habitus, arrive_m, at, place, ground);
    let forward = if at_under_or_over(habitus, arrive_m, at, place) && !open {
        0
    } else {
        let horiz = horiz_sq.sqrt();
        let dist = (horiz_sq + dy * dy).sqrt();
        let forward = braking_forward(dist, (!open).then_some(horiz), habitus, dt);
        if dist > habitus.reach && !across(at, place, arrive_m) { forward.max(1) } else { forward }
    };
    MoveInput { yaw, forward, ..MoveInput::default() }
}

/// Steers a hunter in `state` toward a seen player at `place`: within `reach` it takes no route, walking straight by
/// `straight_to_seen` (which slows over a braking band on both sides of `reach`, so it need not stand yet); beyond
/// `reach`, takes `route` when one exists and caps its `forward` by the distance-only braking share so a route away
/// from beneath an overhead target still leads on at pace; otherwise walks straight by `straight_to_seen`.
pub(super) fn steer_seen(
    habitus: &MorkHabitus,
    arrive_m: f32,
    dt: f32,
    state: &ActorState,
    place: &MorkPosition,
    ground: &Residency,
    route: impl FnOnce() -> Option<MoveInput>,
) -> MoveInput {
    let [dx, dy, dz] = state.position.to(place);
    let dist_sq = dx * dx + dy * dy + dz * dz;
    if dist_sq > habitus.reach * habitus.reach
        && let Some(via) = route()
    {
        let cap = braking_forward(dist_sq.sqrt(), None, habitus, dt);
        return MoveInput { forward: via.forward.min(cap), ..via };
    }
    straight_to_seen(habitus, arrive_m, dt, state, place, ground)
}

/// The straight walk of a hunter in `state` to the `place` it remembers, where it arrives within `arrive_m`. Over an
/// open way down to it, it walks on to the place itself.
pub(super) fn straight_to_remembered(
    habitus: &MorkHabitus,
    arrive_m: f32,
    state: &ActorState,
    place: &MorkPosition,
    ground: &Residency,
) -> MoveInput {
    let stop = if over_an_open_way_down(habitus, arrive_m, &state.position, place, ground) { 0.0 } else { arrive_m };
    steer_towards(&state.position, place, stop, state.yaw)
}

/// Whether the hunter is within reach of the remembered place of a player in sight.
pub(super) fn at_reach(stepped: &Stepped<'_>) -> bool {
    let [dx, dy, dz] = stepped.after.position.to(&stepped.place);
    stepped.in_sight && dx * dx + dy * dy + dz * dz <= stepped.habitus.reach * stepped.habitus.reach
}

/// The first solid block on the line from the middle of the body in `state` to the same height over `place`.
pub(super) fn in_line(
    habitus: &MorkHabitus,
    state: &ActorState,
    place: &MorkPosition,
    ground: &Residency,
) -> Option<VoxelPos> {
    #[allow(clippy::cast_precision_loss)] // a few voxels to a metre
    let per_metre = VOXELS_PER_METRE as f32;
    let [x, y, z] = state.position.offset;
    let from = [x, y + habitus.height / 2.0, z].map(|metres| metres * per_metre);
    let by = state.position.to(place);
    let to = std::array::from_fn(|axis| from[axis] + by[axis] * per_metre);
    let [x, y, z] = state.position.chunk;
    let mut first = None;
    line_of_sight_clear(ChunkPos::new(x, y, z), from, to, |voxel| {
        let solid = ground.solid([voxel.x, voxel.y, voxel.z]);
        if solid {
            first.get_or_insert(voxel);
        }
        solid
    });
    first
}

/// Each axis the step was stopped on, and where the body would be a voxel on along it: one where the speed it tried
/// goes along its wish and it ended the tick with none. A body that slows from, or still moves at, a speed against
/// its wish has not been stopped on the way it wishes to go.
pub(super) fn stopped_towards(stepped: &Stepped<'_>) -> impl Iterator<Item = (usize, MorkPosition)> {
    let Stepped { tried, after, intent, .. } = *stepped;
    let [wish_x, wish_z] = wish_direction(intent);
    [(0, wish_x), (2, wish_z)].into_iter().filter_map(move |(axis, wish)| {
        let mut by = [0.0; 3];
        by[axis] = VOXEL_METRES.copysign(wish);
        let halted = tried[axis] * wish > 0.0 && after.velocity[axis] == 0.0;
        halted.then(|| after.position.moved(by)).flatten().map(|there| (axis, there))
    })
}

/// Whether the body would enter a solid block within a voxel along an axis the step was stopped on.
fn ahead(stepped: &Stepped<'_>, ground: &Residency) -> bool {
    stopped_towards(stepped).any(|(_, there)| overlaps_solid(stepped.habitus, &there, ground))
}

/// The ground, telling `each` of the solid blocks asked about and answering that there is none, so that a probe
/// goes on to all of them.
struct Noting<'a, F> {
    ground: &'a Residency,
    each: RefCell<F>,
}

/// Calls `each` with the solid blocks the body of `habitus` overlaps at `there`, a block perhaps more than once.
pub(super) fn solids_in(habitus: &MorkHabitus, there: &MorkPosition, ground: &Residency, each: impl FnMut(VoxelPos)) {
    overlaps_solid(habitus, there, &Noting { ground, each: RefCell::new(each) });
}

impl<F: FnMut(VoxelPos)> Solids for Noting<'_, F> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        if self.ground.solid(voxel) {
            let [x, y, z] = voxel;
            (self.each.borrow_mut())(VoxelPos::new(x, y, z));
        }
        false
    }
}

/// Calls `each` with the blocks of a hunter's obstruction, a block perhaps more than once.
fn obstructions(stepped: &Stepped<'_>, ground: &Residency, mut each: impl FnMut(VoxelPos)) {
    if stepped.held {
        solids_in(stepped.habitus, &stepped.after.position, ground, &mut each);
    }
    for (_, there) in stopped_towards(stepped) {
        solids_in(stepped.habitus, &there, ground, &mut each);
    }
    if at_reach(stepped)
        && let Some(voxel) = in_line(stepped.habitus, &stepped.after, &stepped.place, ground)
    {
        each(voxel);
    }
}
