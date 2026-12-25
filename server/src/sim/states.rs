//! Where each mob stands on a tick (slice/tiers, DESIGN-straight section 5), counted and read by `bashing` (`Blocked`).
//! An obstruction is read from the held blocks on the tick that asks, and the line it is looked for on runs to the
//! remembered place, so that a hunter knows no more than it saw.

use std::cell::RefCell;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{HuntContent, MorkHabitus};
use mork_core::movement::{ActorState, MoveInput, Solids, duration_ticks, overlaps_solid, wish_direction};
use mork_core::world::cone::line_of_sight_clear;
use mork_core::world::coords::{VOXEL_METRES, VOXELS_PER_METRE};
use mork_core::world::{ChunkPos, VoxelPos};

use crate::actors::ActorHandle;
use crate::block::Shared;
use crate::mobs::{LAST_SEEN_ARRIVAL_M, Sample, Tier};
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
    /// trying to get on, so that it is stuck no sooner than `stuck_s` after it set off. The sample also starts anew
    /// with a new target, when a step to a door begins, and on a change of tier (`walk_reduced_mobs`).
    pub(super) fn hunter_state(&mut self, handle: ActorHandle, stepped: &Stepped<'_>, tick_hz: u32) -> MobState {
        let sample = self.mobs.sample_mut(handle);
        if stepped.reset_sample {
            *sample = Sample::NONE;
        }
        let stood = sample.stood_for(&stepped.after.position, self.ran, stepped.hunt.stuck_m);
        let state = state_of(stepped, stood >= duration_ticks(stepped.hunt.stuck_s, tick_hz), &self.residency);
        if !matches!(state, MobState::Blocked | MobState::HeldByPack | MobState::OnItsWay) {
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
    let Stepped { habitus, after, place, in_sight, held, .. } = *stepped;
    if !after.grounded {
        return MobState::InAir;
    }
    let [dx, dy, dz] = after.position.to(&place);
    let across_it = dx * dx + dz * dz <= LAST_SEEN_ARRIVAL_M * LAST_SEEN_ARRIVAL_M;
    if across_it && dy.abs() > habitus.step_height {
        return MobState::UnderOrOver;
    }
    let obstructed_at_reach =
        at_reach(stepped).then(|| in_line(habitus, &after, &place, ground).is_some() || ahead(stepped, ground));
    if obstructed_at_reach == Some(false) {
        return MobState::AtPlayer;
    }
    if !in_sight && across_it {
        return MobState::AtEmptyPlace;
    }
    if !stuck {
        MobState::OnItsWay
    } else if held || obstructed_at_reach.unwrap_or_else(|| ahead(stepped, ground)) {
        MobState::Blocked
    } else {
        MobState::HeldByPack
    }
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
