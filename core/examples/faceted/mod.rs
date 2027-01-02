//! The Rust's cells and sweeps, taken in by their files, as the crate keeps to itself much of what a step asks of them,
//! and the scenes they are asked about.

#![allow(dead_code, unused_imports, reason = "a step asks more of it")]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "what is drawn is under its bound"
)]

#[path = "../../src/movement/facets/cells.rs"]
mod cells;
#[path = "../../src/movement/facets/chunk.rs"]
mod chunk;
#[path = "../../src/movement/facets/depth.rs"]
mod depth;
pub mod depths;
pub mod gathers;
mod planted;
mod scene;
#[path = "../../src/movement/facets/shapes.rs"]
mod shapes;
#[path = "../../src/movement/facets/sweep.rs"]
mod sweep;
pub mod sweeps;

use crate::world::plants::{ColumnPlants, PlantRules};
use crate::world::{ChunkPos, ColumnPos};
use cells::Cells;
use chunk::ChunkGround;
use mork_core::movement::facets::{Aabb, Axis, BodyBox, CELL, CELL_VOXELS, CHUNK_CELLS, METRE, R_PLANT_MAX, VOXEL};

/// `facets::Ground`, word for word, over the chunks of the file above.
pub trait Ground {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround>;

    fn plant_rules(&self) -> Option<&PlantRules> {
        None
    }

    fn plant_column(&self, _at: ColumnPos) -> Option<ColumnPlants> {
        Some(ColumnPlants::EMPTY)
    }
}
