//! Steps of bodies over the ground, as the crate makes them, and the places they are made in. Each step is asked from
//! the whole state it begins with, so that one that differs is told by itself and not by what it leads to. The rays that
//! are cast over the same ground are by themselves (`rays`).
//!
//! A case lies in a recording as its world, its kind and its steps.
//! - The world: a byte for whether it is timed, the first chunk of its box (3 × i32) and the chunks along each axis
//!   (3 × u8), the chunks as a scene has them (`faceted/scene.rs`), its ladders' count (u16) and each one's world voxel
//!   (3 × i32) and facing in quarter turns (u8), and its plants (`faceted/planted.rs`).
//! - The kind: its habitus, field by field (f32, and u8 for `able`), its tick rate (u32) and the limit's squared tangent
//!   (u32).
//! - The steps, their count (u16) first. Each is what is asked (u8, `Ask::kind`), the sweeps that it may make (u32), the
//!   state it begins with, its input, and the Rust's answer, `ANSWER` words (i32).

#![allow(dead_code, reason = "each oracle draws what it needs")]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "what is drawn is under its bound"
)]

mod bodies;
pub mod cases;
mod given;
#[path = "../faceted/planted.rs"]
mod planted;
pub mod rays;
#[path = "../faceted/scene.rs"]
mod scene;
mod world;

/// What a scene asks of the file above it, here the crate's own.
mod cells {
    pub use mork_core::movement::facets::Cells;
}
mod chunk {
    pub use mork_core::movement::facets::{ChunkGround, Mark, NODES, NODES_A_SIDE};
}
mod sweep {
    pub use mork_core::movement::facets::Limit;
}
use mork_core::movement::facets::{Aabb, Axis, BodyBox, CHUNK_CELLS, Ground, METRE, VOXEL};
