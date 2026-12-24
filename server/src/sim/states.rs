//! Where each mob stands on a tick (slice/tiers, DESIGN-straight section 5), counted and nothing more: no mob acts on
//! its state. An obstruction is read from the held blocks on the tick that asks, and the line it is looked for on runs
//! to the remembered place, so that a hunter knows no more than it saw.

use mork_core::actors::position::MorkPosition;
use mork_core::content::{HuntContent, MorkHabitus};
use mork_core::movement::{ActorState, MoveInput, Solids, duration_ticks, overlaps_solid, wish_direction};
use mork_core::world::ChunkPos;
use mork_core::world::cone::line_of_sight_clear;
use mork_core::world::coords::{VOXEL_METRES, VOXELS_PER_METRE};

use crate::actors::ActorHandle;
use crate::mobs::{LAST_SEEN_ARRIVAL_M, Sample, Tier};
use crate::residency::Residency;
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
    /// Whether it took the target up on this tick.
    pub(super) new_target: bool,
    /// Whether a block in its body held it where it was.
    pub(super) held: bool,
}

impl Sim {
    /// The state of the hunter `handle` after its step, its sample kept up with it: it has one only while it is
    /// trying to get on, so that it is stuck no sooner than `stuck_s` after it set off. The sample also starts anew
    /// with a new target, and on a change of tier (`walk_reduced_mobs`).
    pub(super) fn hunter_state(&mut self, handle: ActorHandle, stepped: &Stepped<'_>, tick_hz: u32) -> MobState {
        let sample = self.mobs.sample_mut(handle);
        if stepped.new_target {
            *sample = Sample::NONE;
        }
        let stood = sample.stood_for(&stepped.after.position, self.ran, stepped.hunt.stuck_m);
        let state = state_of(stepped, stood >= duration_ticks(stepped.hunt.stuck_s, tick_hz), &self.residency);
        if !matches!(state, MobState::Blocked | MobState::HeldByPack | MobState::OnItsWay) {
            *sample = Sample::NONE;
        }
        state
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
    let at_reach = in_sight && dx * dx + dy * dy + dz * dz <= habitus.reach * habitus.reach;
    let obstructed_at_reach = at_reach.then(|| !clear_to(habitus, &after, &place, ground) || ahead(stepped, ground));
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

/// Whether no solid block is on the line from the middle of the body in `state` to the same height over `place`.
fn clear_to(habitus: &MorkHabitus, state: &ActorState, place: &MorkPosition, ground: &Residency) -> bool {
    #[allow(clippy::cast_precision_loss)] // a few voxels to a metre
    let per_metre = VOXELS_PER_METRE as f32;
    let [x, y, z] = state.position.offset;
    let from = [x, y + habitus.height / 2.0, z].map(|metres| metres * per_metre);
    let by = state.position.to(place);
    let to = std::array::from_fn(|axis| from[axis] + by[axis] * per_metre);
    let [x, y, z] = state.position.chunk;
    line_of_sight_clear(ChunkPos::new(x, y, z), from, to, |voxel| ground.solid([voxel.x, voxel.y, voxel.z]))
}

/// Whether the body would enter a solid block within a voxel along an axis the step was stopped on: one where the
/// speed it tried goes along its wish and it ended the tick with none. A body that slows from, or still moves at, a
/// speed against its wish has not been stopped on the way it wishes to go.
fn ahead(stepped: &Stepped<'_>, ground: &Residency) -> bool {
    let Stepped { habitus, tried, after, intent, .. } = *stepped;
    let [wish_x, wish_z] = wish_direction(intent);
    [(0, wish_x), (2, wish_z)].into_iter().any(|(axis, wish)| {
        let mut by = [0.0; 3];
        by[axis] = VOXEL_METRES.copysign(wish);
        tried[axis] * wish > 0.0
            && after.velocity[axis] == 0.0
            && after.position.moved(by).is_some_and(|there| overlaps_solid(habitus, &there, ground))
    })
}
