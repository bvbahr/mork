//! mork shared core (worker spike): state lives in client-owned blocks, the API is C-callable,
//! and the core's own worker threads write chunk and mesh output into client-owned slots.

mod alloc_track;
mod cache_line;
mod clock;
mod ffi;
pub mod panic_hook;
pub mod payload;
mod pool;
mod session;
pub mod state;

pub use ffi::*;
