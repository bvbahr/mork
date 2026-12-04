//! The world: what the server generates from the terrain seed and edits, and what a client holds
//! of it. Chunk and block types here are shared by both; the server's store is `store`.

pub mod block;
pub mod chunk;
pub mod codec;
pub mod coords;
pub mod hash;
pub mod store;
pub mod worldgen;

pub use chunk::{Blocks, VoxelWidth};
pub use coords::{ChunkPos, VoxelPos};
