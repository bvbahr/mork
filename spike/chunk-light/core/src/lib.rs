//! Chunk and light spike core: a cubic chunk store with a compile-time edge, integer worldgen,
//! two-channel voxel light with replicated column summaries for the sky, a sim light query, and
//! a mesher producing neutral vertex data.

pub mod blocks;
pub mod coords;
#[cfg(not(feature = "edge32"))]
pub mod ffi;
pub mod hash;
mod light;
pub mod mesh;
pub mod palette;
pub mod sim;
pub mod stream;
pub mod world;
pub mod worldgen;

#[cfg(test)]
mod tests;
