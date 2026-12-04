//! mork shared core (spike): state lives in a client-owned block, the API is C-callable.

mod ffi;
pub mod hash;
pub mod panic_hook;
pub mod state;
pub mod worldgen;

pub use ffi::*;
