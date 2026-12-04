//! mork shared core (spike): state lives in client-owned blocks, the API is C-callable, and
//! networking runs on the core's own fixed async runtime.

mod alloc_track;
mod ffi;
pub mod hash;
pub mod net;
pub mod panic_hook;
mod protocol;
mod ring;
mod session;
mod shared;
pub mod state;
pub mod worldgen;

pub use ffi::*;
