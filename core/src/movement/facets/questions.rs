//! Questions asked beside the facet step: whether a body overlaps or fits a new size, whether it rests or is borne in
//! its mode, which mode it steps in, how saved speeds and tried velocities are held, what ladder an onlooker sees, and
//! where a body can stand in a voxel column.

use std::ops::Range;

use super::climb;
use super::reach::Reach;
use super::step::{Aim, overlaps, rests_with_ladders};
use super::{BodyBox, Cells, Ground, VOXEL};
use crate::actors::position::MorkPosition;
use crate::content::MorkHabitus;
use crate::movement::{ActorState, Ladders, MorkMovementMode, MoveInput, held_to_speeds as movement_held_to_speeds};
use crate::world::block::Facing;

/// Whether the box of an actor of `habitus` at `position` overlaps solid ground, or ground that is not held.
/// Same question as [`super::overlaps`], under the name `movement::overlaps_solid`'s callers use.
#[must_use]
pub fn overlaps_solid(cells: &mut Cells, habitus: &MorkHabitus, position: &MorkPosition, ground: &impl Ground) -> bool {
    overlaps(cells, habitus, position, ground)
}

/// Whether an actor of `habitus` fits at `position` without overlapping solid ground (or unheld chunks): what a change
/// of size, such as crouch to stand, asks before taking the new box.
#[must_use]
pub fn fits(cells: &mut Cells, habitus: &MorkHabitus, position: &MorkPosition, ground: &impl Ground) -> bool {
    !overlaps(cells, habitus, position, ground)
}

/// Whether an actor of `reach`'s kind at `position` rests on solid bearing ground or a ladder run's top, as
/// [`super::step_actor`] would find it: `movement::rests_on` for faceted ground.
#[must_use]
pub fn rests(cells: &mut Cells, reach: &Reach, position: &MorkPosition, ground: &(impl Ground + Ladders)) -> bool {
    rests_with_ladders(cells, reach, position, ground)
}

/// Whether something bears an actor of `reach`'s kind in `state`: solid bearing ground or a ladder run's top when
/// walking, a ladder that still holds it (or ground under it) when climbing, and always when flying in a mode its kind
/// has. What a far mob's promotion to the full tier asks beside [`overlaps_solid`].
#[must_use]
pub fn bears(cells: &mut Cells, reach: &Reach, state: &ActorState, ground: &(impl Ground + Ladders)) -> bool {
    rests(cells, reach, &state.position, ground)
}

/// The mode an actor of `habitus` in `state`, asking for `asked`, steps in this tick: `movement::stepping_mode` for
/// faceted ground. A body in `FlyThrough` that overlaps solid ground stays in `FlyThrough` until clear; a climber
/// stays in `Climb` while `Walk` is asked; any other ask takes effect at once.
#[must_use]
pub fn stepping_mode(
    cells: &mut Cells,
    habitus: &MorkHabitus,
    state: &ActorState,
    asked: MorkMovementMode,
    ground: &impl Ground,
) -> MorkMovementMode {
    let held = match state.mode {
        MorkMovementMode::FlyThrough => {
            asked != state.mode && habitus.fly_through().is_some() && overlaps(cells, habitus, &state.position, ground)
        }
        MorkMovementMode::Climb => asked == MorkMovementMode::Walk,
        MorkMovementMode::Walk | MorkMovementMode::Fly => false,
    };
    if held { state.mode } else { asked }
}

/// `velocity` held, axis by axis, to the speeds `reach` allows on facets (including sideways slide speed up to half
/// `terminal_speed` off the ground): `movement::held_to_speeds` for a saved body restored after a retune.
#[must_use]
pub fn held_to_speeds(habitus: &MorkHabitus, velocity: [f32; 3]) -> [f32; 3] {
    movement_held_to_speeds(habitus, velocity)
}

/// The walking velocity [`super::step`] and [`super::step_actor`] try for `state` under `input` before any block is
/// met, held to `reach`'s bounds (`Aim::of`): what a hunter's stall check compares against the velocity after the step.
#[must_use]
pub fn tried(reach: &Reach, state: &ActorState, input: MoveInput) -> [f32; 3] {
    Aim::of(reach, state, input).velocity
}

/// The facing of the ladder an actor of `habitus` told as `state` climbs, read from `ladders` for an onlooker who is
/// told only its mode: `movement::ladder_seen` for faceted ground (no skin).
#[must_use]
pub fn ladder_seen(habitus: &MorkHabitus, state: &ActorState, ladders: &impl Ladders) -> Option<Facing> {
    climb::seen(habitus, state, ladders)
}

/// The voxel columns either side of its own that the box of an actor of `habitus` centred in a voxel column reaches
/// into, with no skin (touching does not overlap): `movement::reach_columns` for faceted ground.
#[must_use]
pub fn reach_columns(habitus: &MorkHabitus) -> i32 {
    let body = BodyBox::new(habitus.radius, habitus.height);
    let past = body.radius - VOXEL / 2;
    if past <= 0 { 0 } else { (past - 1) / VOXEL + 1 }
}

/// An actor of `reach`'s kind standing in the middle of voxel column `(x, z)`, on the highest clear place within
/// `y_voxels` (clamped to the world's `MIN_Y..MAX_Y`) that bears it as [`super::step_actor`] would find it:
/// `movement::stand` for faceted ground (spawn and rejoin). Returns `None` where no such place exists in `y_voxels`
/// (unheld chunks, steep ground past the limit, or no headroom).
#[must_use]
pub fn stand(
    _cells: &mut Cells,
    _reach: &Reach,
    _x: i32,
    _z: i32,
    _y_voxels: Range<i32>,
    _ground: &impl Ground,
) -> Option<ActorState> {
    None
}
