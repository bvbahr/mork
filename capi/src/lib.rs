//! The C API of mork: what the C client links, the one Rust staticlib of its binary
//! (D-25NNWIRHCCKJBMSL). `ffi` is the exported surface; `state` is the core's process state behind
//! it, which Rust tests drive through the same calls the client makes. A single-player build can
//! link the server into this crate; the header lists only what this crate exports.

pub mod actors;
mod ffi;
mod remotes;
pub mod settings;
pub mod state;
pub mod timings;

pub use ffi::*;
