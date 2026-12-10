//! The C API of mork: what the C client links, the one Rust staticlib of its binary
//! (D-25NNWIRHCCKJBMSL). `ffi` is the exported surface; `state` is the core's process state behind
//! it, which Rust tests drive through the same calls the client makes. The header lists only what
//! this crate exports.

pub mod actors;
mod ffi;
pub mod lights;
pub mod profile;
mod remotes;
pub mod settings;
pub mod sky;
pub mod state;
pub mod timings;

pub use ffi::*;
