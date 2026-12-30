//! The world: what the server generates from the terrain seed and edits, and what a client holds
//! of it. Chunk and block types here are shared by both; the server's store is `store`.

// Voxel and noise arithmetic is integer-only and moves between signed coordinates, unsigned hashes
// and indices by design; every such cast is bounded by the chunk and world sizes, and the tests pin
// the results. Spelling each one out would bury the arithmetic.
//
// Worldgen must give every machine the same chunk, which floating point does not promise.
#![deny(clippy::float_arithmetic)]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::many_single_char_names,
    clippy::manual_midpoint
)]

pub mod block;
pub mod buildings;
pub mod chunk;
pub mod codec;
pub mod cone;
pub mod coords;
pub mod day;
pub mod finish;
pub mod ground;
pub mod hash;
pub(crate) mod lent;
pub mod light;
pub mod map;
pub mod mesh;
pub mod perception;
/// cbindgen:ignore
pub mod plants;
pub mod shape;
pub mod sim_thread;
pub mod sky;
pub mod slope;
pub mod square_tally;
pub mod store;
pub mod table;
pub mod voxel;
pub mod worldgen;

pub use chunk::Blocks;
pub use coords::{ChunkPos, ColumnPos, VoxelPos};
