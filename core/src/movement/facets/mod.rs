//! A body's box on faceted ground (D-BBQJOQ6UQIO44Q34): what of the ground is solid, whether a box overlaps it and
//! how far a box gets along an axis before it would. Everything is in whole numbers, so that the order of the
//! arithmetic cannot matter and no tolerance is needed (D-276Z5EFVMZJ73CIW), and nothing here allocates
//! (D-PSG42SGCEEZ762OS).
//!
//! A voxel marked whole is its cube, one marked empty is nothing, and an unmarked voxel is the part of its cube where
//! the ground's depth is above zero. A voxel marked with a shape is that shape (`world::shape`) and nothing else. The
//! depth is given at the corners of cells and is linear in each of a cell's six
//! tetrahedra. A depth of zero is open, and touching is not overlapping.
//!
//! Lengths and places are in units of 2^-20 m, measured from the low corner of a chunk that the caller names, the
//! body's own. Depths are in 256ths of a voxel.

use crate::world::coords::{EDGE, VOXELS_PER_METRE};
use crate::world::plants::{ColumnPlants, PlantRules};
use crate::world::{ChunkPos, ColumnPos};

mod along;
#[cfg(test)]
mod along_tests;
#[cfg(test)]
mod cap_tests;
mod cells;
mod chunk;
mod climb;
#[cfg(test)]
mod climb_tests;
mod depth;
#[cfg(test)]
mod fall_tests;
mod flight;
#[cfg(test)]
mod flight_tests;
#[cfg(test)]
mod pairs;
#[cfg(any(test, feature = "test-hooks"))]
pub mod patches;
#[cfg(test)]
mod pinned_tests;
#[cfg(test)]
mod plants_tests;
#[cfg(test)]
mod port_tests;
#[cfg(test)]
mod prone_tests;
mod questions;
#[cfg(test)]
mod questions_tests;
#[cfg(test)]
mod raised_tests;
pub mod ray;
#[cfg(test)]
mod ray_tests;
mod reach;
#[cfg(test)]
mod reach_tests;
#[cfg(test)]
mod shape_step_tests;
mod shapes;
mod slide;
mod step;
#[cfg(test)]
mod step_tests;
mod sweep;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod today;
#[cfg(test)]
mod turn_tests;
#[cfg(test)]
mod walk_door;
#[cfg(test)]
mod walk_tests;
mod walls;

pub use along::Along;
pub use cells::{Cells, Gathered, MOST_CELLS, REPLAY_SWEEPS, TooLarge};
pub use chunk::{BURIED_NEIGHBOURS, CELLS, CellCorners, ChunkGround, Mark, NODES, NODES_A_SIDE};
pub use questions::{
    bears, fits, held_to_speeds, ladder_seen, overlaps_solid, reach_columns, rests, stand, stand_where, stepping_mode,
    tried,
};
pub use reach::{Ray, Reach, Room, least_speed, walks_on_facets};
#[cfg(feature = "test-hooks")]
pub use step::gather_step;
pub use step::{
    Purpose, Refused, Replay, StepResult, Watch, feet_of, jump_clears, overlaps, position_of, replay, replay_actor,
    rests_on, step, step_actor, step_jumping, step_jumping_actor,
};
pub use sweep::{Face, Limit, Sweep};
#[cfg(test)]
pub use walk_door::{DoorWalkTarget, door_walkable, walks_straight};

/// Units to a metre.
pub const METRE: i32 = 1 << 20;
/// A voxel's edge.
#[allow(clippy::cast_possible_wrap, reason = "two voxels to a metre")]
pub const VOXEL: i32 = METRE / VOXELS_PER_METRE as i32;
/// Greatest radius of a standing plant (`1.50 m = 3` voxels, `DESIGN-obstacles.md` §1): sweep and
/// preparation queries widen horizontal column lookups by this much.
pub const R_PLANT_MAX: i32 = 3 * VOXEL;
/// The voxels along the edge of a cell of the ground's depths.
pub const CELL_VOXELS: usize = 4;
/// A cell's edge.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "a handful of voxels")]
pub const CELL: i32 = VOXEL * CELL_VOXELS as i32;
/// The cells along a chunk's edge: a cell lies within one chunk.
pub const CHUNK_CELLS: usize = EDGE / CELL_VOXELS;

const _: () = assert!(EDGE.is_multiple_of(CELL_VOXELS), "a cell lies within one chunk");

/// The ground, as a store of chunks holds it.
pub trait Ground {
    /// The chunk's ground, or none where it is not held.
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround>;

    /// Resolved plant rules for this world, or `None` when plants are inactive (non-faceted
    /// worlds, bare-ground tests, or callers not colliding with plants).
    fn plant_rules(&self) -> Option<&PlantRules> {
        None
    }

    /// Standing plants owned by chunk column `at`, or `None` when the column's map square is cold
    /// or unheld. Only called when [`Self::plant_rules`] returns `Some`.
    fn plant_column(&self, _at: ColumnPos) -> Option<ColumnPlants> {
        Some(ColumnPlants::EMPTY)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// A box with its sides along the axes. It is open: what it only touches it does not overlap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aabb {
    pub low: [i32; 3],
    pub high: [i32; 3],
}

impl Aabb {
    /// The box, moved `by` along `axis`.
    #[must_use]
    pub fn moved(mut self, axis: Axis, by: i32) -> Self {
        self.low[axis as usize] += by;
        self.high[axis as usize] += by;
        self
    }
}

/// The size of a kind's box, rounded once from what content says, so that everything that asks of the body asks of
/// the same box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyBox {
    pub radius: i32,
    pub height: i32,
}

impl BodyBox {
    /// Of a radius and a height in metres, each to the nearest unit.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, reason = "content holds a body to a few metres")]
    #[allow(clippy::cast_precision_loss, reason = "2^20 is exact in f32")]
    pub fn new(radius_m: f32, height_m: f32) -> Self {
        let units = |m: f32| (m * METRE as f32).round() as i32;
        Self { radius: units(radius_m), height: units(height_m) }
    }

    /// The box of a body whose feet are at `feet`.
    #[must_use]
    pub fn at(self, [x, y, z]: [i32; 3]) -> Aabb {
        let Self { radius, height } = self;
        Aabb { low: [x - radius, y, z - radius], high: [x + radius, y + height, z + radius] }
    }

    /// The voxel columns either side of its own that the box reaches into from the middle of a voxel column, with no
    /// skin (touching does not overlap).
    #[must_use]
    pub const fn reach_columns(self) -> i32 {
        let past = self.radius - VOXEL / 2;
        if past <= 0 { 0 } else { (past - 1) / VOXEL + 1 }
    }
}
