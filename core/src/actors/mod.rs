//! Humanoid actors: skelly's composer ported to Rust, held to skelly-assets' own JavaScript by the
//! conformance fixtures (D-BRIC4XEFD4VCJ7SO), and skelly-assets' player doll, its parts assembled on
//! its rig (D-L5Z3CAXLHO5IQNRE). Rigs and their meshes are loaded into the content block, the live actors are a table in the session block (D-VJ4AJBXXRDPTBKNA), and a pump
//! composes every actor into a palette of rigid bone transforms that the client draws instanced.

// The arithmetic is written as skelly-assets' JavaScript writes it, so that it rounds the same: its
// short names (x, y, z, w, r, t) are kept, since renaming them would hide the correspondence.
#![allow(clippy::many_single_char_names, clippy::similar_names)]

// World storage and actor coordinates are shared with the sim, unlike the renderer.
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
pub mod arena;
pub mod assemble;
pub mod compose;
pub mod doll;
pub mod figure;
pub mod files;
pub mod glb;
pub mod layers;
pub mod lod;
pub mod manifest;
pub mod math;
pub mod motion;
pub mod pose;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
pub mod position;
mod raw;
pub mod rig;
pub mod rigs;
pub mod stamp;
pub mod table;
