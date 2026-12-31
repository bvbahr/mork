//! Questions asked beside the facet step: whether a body overlaps or fits a new size, whether it rests or is borne in
//! its mode, which mode it steps in, how saved speeds and tried velocities are held, what ladder an onlooker sees, and
//! where a body can stand in a voxel column.

use std::ops::Range;

use super::climb;
use super::reach::{Reach, level_speed};
use super::step::{Aim, CHUNK, overlaps, rests_on, rests_with_ladders, step_actor};
use super::{Aabb, Axis, BodyBox, CELL, Cells, Face, Ground, METRE, MOST_CELLS, VOXEL};
use crate::actors::position::MorkPosition;
use crate::content::MorkHabitus;
use crate::movement::{ActorState, Ladders, MorkMovementMode, MoveInput, fastest_down, fastest_up};
use crate::world::ChunkPos;
use crate::world::block::Facing;
use crate::world::coords::{EDGE, MAX_Y, MIN_Y};

#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "a chunk is a handful of voxels")]
const CHUNK_VOXELS: i32 = EDGE as i32;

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
    let habitus = reach.habitus();
    match state.mode {
        MorkMovementMode::Walk
        | MorkMovementMode::LyingDown
        | MorkMovementMode::Prone
        | MorkMovementMode::GettingUp => rests(cells, reach, &state.position, ground),
        MorkMovementMode::Fly => habitus.flight().is_some() || rests(cells, reach, &state.position, ground),
        MorkMovementMode::FlyThrough => habitus.fly_through().is_some() || rests(cells, reach, &state.position, ground),
        MorkMovementMode::Climb => {
            let next = step_actor(cells, reach, state, MoveInput::neutral(), ground).state;
            next.mode == MorkMovementMode::Climb || rests(cells, reach, &state.position, ground)
        }
    }
}

/// The mode an actor of `habitus` in `state`, asking for `asked`, steps in this tick: `movement::stepping_mode` for
/// faceted ground. A body in `FlyThrough` that overlaps solid ground stays in `FlyThrough` until clear; a climber
/// stays in `Climb`, and one who lies or is on the way in its mode, while `Walk` is asked; any other ask takes effect
/// at once.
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
        MorkMovementMode::Climb
        | MorkMovementMode::LyingDown
        | MorkMovementMode::Prone
        | MorkMovementMode::GettingUp => asked == MorkMovementMode::Walk,
        MorkMovementMode::Walk | MorkMovementMode::Fly => false,
    };
    if held { state.mode } else { asked }
}

/// `velocity` held, axis by axis, to the speeds `reach` allows on facets (including sideways slide speed up to half
/// `terminal_speed` off the ground): `movement::held_to_speeds` for a saved body restored after a retune.
#[must_use]
pub fn held_to_speeds(habitus: &MorkHabitus, velocity: [f32; 3]) -> [f32; 3] {
    let across = level_speed(habitus);
    let (up, down) = (fastest_up(habitus), fastest_down(habitus));
    let [x, y, z] = velocity;
    [x.clamp(-across, across), y.clamp(-down, up), z.clamp(-across, across)]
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
    BodyBox::new(habitus.radius, habitus.height).reach_columns()
}

/// Horizontal column coordinates and vertical gather window for [`stand`].
struct Column {
    chunk_x: i32,
    chunk_z: i32,
    low_x: i32,
    high_x: i32,
    low_z: i32,
    high_z: i32,
    fx: i32,
    fz: i32,
    radius: i32,
    step_h: i64,
}

impl Column {
    fn new(x: i32, z: i32, radius: i32) -> Option<Self> {
        let chunk_x = x.div_euclid(CHUNK_VOXELS);
        let chunk_z = z.div_euclid(CHUNK_VOXELS);
        let fx = x.rem_euclid(CHUNK_VOXELS) * VOXEL + VOXEL / 2;
        let fz = z.rem_euclid(CHUNK_VOXELS) * VOXEL + VOXEL / 2;
        let (low_x, high_x) = (fx - radius, fx + radius);
        let (low_z, high_z) = (fz - radius, fz + radius);
        let nx = ((high_x - 1).div_euclid(CELL) - low_x.div_euclid(CELL) + 1).max(1);
        let nz = ((high_z - 1).div_euclid(CELL) - low_z.div_euclid(CELL) + 1).max(1);
        let area = usize::try_from(nx).ok()?.checked_mul(usize::try_from(nz).ok()?)?;
        let max_cells_y = i32::try_from(MOST_CELLS / area).ok()?;
        if max_cells_y < 2 {
            return None;
        }
        let step_h = i64::from(max_cells_y - 1) * i64::from(CELL) - 1;
        Some(Self { chunk_x, chunk_z, low_x, high_x, low_z, high_z, fx, fz, radius, step_h })
    }

    #[allow(clippy::cast_precision_loss, reason = "offset within a chunk is at most 2^23 units, exact in f32")]
    fn position(&self, world_y: i64) -> Option<MorkPosition> {
        let chunk_span = i64::from(CHUNK);
        let chunk_y = i32::try_from(world_y.div_euclid(chunk_span)).ok()?;
        let off_y = world_y.rem_euclid(chunk_span) as f32 / METRE as f32;
        Some(MorkPosition {
            chunk: [self.chunk_x, chunk_y, self.chunk_z],
            offset: [self.fx as f32 / METRE as f32, off_y, self.fz as f32 / METRE as f32],
        })
    }

    fn slab_clear(&self, cells: &mut Cells, world_y: i64, ground: &impl Ground) -> bool {
        let chunk_span = i64::from(CHUNK);
        let Ok(cy) = i32::try_from(world_y.div_euclid(chunk_span)) else {
            return false;
        };
        let Ok(rel_y) = i32::try_from(world_y - i64::from(cy) * chunk_span) else {
            return false;
        };
        let slab = Aabb { low: [self.low_x, rel_y, self.low_z], high: [self.high_x, rel_y + 1, self.high_z] };
        let origin = ChunkPos::new(self.chunk_x, cy, self.chunk_z);
        if cells.gather(ground, origin, &slab).is_err() {
            return false;
        }
        cells.confine(slab);
        !cells.overlaps_actor(&slab, self.radius)
    }

    /// Sweeps the clear slab `[probe_y, probe_y + 1]` upward up to `target_top` and returns the highest clear Y.
    fn sweep_up(&self, cells: &mut Cells, probe_y: i64, target_top: i64, ground: &impl Ground) -> i64 {
        let chunk_span = i64::from(CHUNK);
        let mut top = probe_y + 1;
        while top < target_top {
            let Ok(want) = i32::try_from((target_top - top).min(self.step_h)) else {
                break;
            };
            let Ok(cy) = i32::try_from((top - 1).div_euclid(chunk_span)) else {
                break;
            };
            let Ok(rel_low) = i32::try_from((top - 1) - i64::from(cy) * chunk_span) else {
                break;
            };
            let slab = Aabb { low: [self.low_x, rel_low, self.low_z], high: [self.high_x, rel_low + 1, self.high_z] };
            let bounds =
                Aabb { low: [self.low_x, rel_low, self.low_z], high: [self.high_x, rel_low + 1 + want, self.high_z] };
            let origin = ChunkPos::new(self.chunk_x, cy, self.chunk_z);
            if cells.gather(ground, origin, &bounds).is_err() {
                break;
            }
            cells.confine(bounds);
            let found = cells.sweep_actor(&slab, self.radius, Axis::Y, want);
            top += i64::from(found.moved);
            if found.met.is_some() {
                break;
            }
        }
        top
    }

    /// Sweeps the clear slab `[probe_y, probe_y + 1]` downward toward `stop_y` (one unit below `low_y`, so a flat
    /// floor right at `low_y` reports contact) and returns `(landed_y, met)`.
    fn sweep_down(&self, cells: &mut Cells, probe_y: i64, stop_y: i64, ground: &impl Ground) -> (i64, Option<Face>) {
        let chunk_span = i64::from(CHUNK);
        let mut cur = probe_y;
        while cur > stop_y {
            let Ok(want) = i32::try_from((cur - stop_y).min(self.step_h)) else {
                return (cur, Some(Face::Unread));
            };
            let Ok(cy) = i32::try_from((cur - i64::from(want)).div_euclid(chunk_span)) else {
                return (cur, Some(Face::Unread));
            };
            let Ok(rel_cur) = i32::try_from(cur - i64::from(cy) * chunk_span) else {
                return (cur, Some(Face::Unread));
            };
            let slab = Aabb { low: [self.low_x, rel_cur, self.low_z], high: [self.high_x, rel_cur + 1, self.high_z] };
            let bounds =
                Aabb { low: [self.low_x, rel_cur - want, self.low_z], high: [self.high_x, rel_cur + 1, self.high_z] };
            let origin = ChunkPos::new(self.chunk_x, cy, self.chunk_z);
            if cells.gather(ground, origin, &bounds).is_err() {
                return (cur, Some(Face::Unread));
            }
            cells.confine(bounds);
            let found = cells.sweep_actor(&slab, self.radius, Axis::Y, -want);
            cur += i64::from(found.moved);
            if found.met.is_some() {
                return (cur, found.met);
            }
        }
        (cur, None)
    }
}

/// An actor of `reach`'s kind standing in the middle of voxel column `(x, z)`, on the highest clear place within
/// `y_voxels` (clamped to the world's `MIN_Y..MAX_Y`) that bears it as [`super::step_actor`] would find it:
/// `movement::stand` for faceted ground (spawn and rejoin). Returns `None` where no such place exists in `y_voxels`
/// (unheld chunks, steep ground past the limit, or no headroom).
#[must_use]
pub fn stand(
    cells: &mut Cells,
    reach: &Reach,
    x: i32,
    z: i32,
    y_voxels: Range<i32>,
    ground: &impl Ground,
) -> Option<ActorState> {
    stand_where(cells, reach, x, z, y_voxels, ground, Some)
}

/// [`stand`], asking `next` before each probe for the highest feet at or under the probe's height where nothing it knows
/// of is in the body's way, in units from the world's y 0. The probe moves there, and none is left where `next` says
/// none. It must claim only what `ground` has as solid, so that no place [`stand`] would give is passed over.
#[must_use]
pub fn stand_where(
    cells: &mut Cells,
    reach: &Reach,
    x: i32,
    z: i32,
    y_voxels: Range<i32>,
    ground: &impl Ground,
    mut next: impl FnMut(i64) -> Option<i64>,
) -> Option<ActorState> {
    let habitus = reach.habitus();
    let body = BodyBox::new(habitus.radius, habitus.height);
    let height = i64::from(body.height);
    if height < 2 {
        return None;
    }
    let y_start = y_voxels.start.max(MIN_Y);
    let y_end = y_voxels.end.min(MAX_Y);
    if y_start >= y_end {
        return None;
    }
    let low_y = i64::from(y_start) * i64::from(VOXEL);
    let high_y = i64::from(y_end) * i64::from(VOXEL);
    if high_y - low_y < height {
        return None;
    }
    let col = Column::new(x, z, body.radius)?;

    // Pigeonhole scan from the highest possible feet height downward in steps of `height`: every cavity of height
    // `>= height` strictly below the last obstruction contains the next probe, so zero-spare cavities are never missed.
    let mut probe = high_y - height;
    while probe >= low_y {
        probe = next(probe)?;
        if probe < low_y {
            return None;
        }
        if !col.slab_clear(cells, probe, ground) {
            probe -= height;
            continue;
        }
        let ceiling = col.sweep_up(cells, probe, (probe + height).min(high_y), ground);
        let (floor, met) = col.sweep_down(cells, probe, low_y - 1, ground);
        if met.is_none() || floor < low_y {
            return None;
        }
        if ceiling - floor >= height
            && !matches!(met, Some(Face::Unread | Face::PlantSide(_, _)))
            && let Some(pos) = col.position(floor)
            && !overlaps(cells, habitus, &pos, ground)
            && rests_on(cells, reach, &pos, ground)
        {
            return Some(ActorState { position: pos, grounded: true, ..ActorState::default() });
        }
        probe = floor - height;
    }
    None
}
