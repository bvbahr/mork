//! mork's shared core: the rules the client and the server both need, behind a C API for the
//! client and plain Rust for the server. What the two threads share lives in a client-owned block,
//! networking runs on the core's own runtime, and the C side only pumps (D-WAITJHUJJGGWCIPM).

mod ffi;
pub mod net;
pub mod panic_hook;
pub mod protocol;
mod ring;
mod shared;
pub mod state;

pub use ffi::*;
