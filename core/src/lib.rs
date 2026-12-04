//! mork's shared core: the rules the client and the server both need, as plain Rust. The client
//! reaches it through the C API crate (`mork-capi`); the server links it directly. What the client's
//! two threads share lives in a client-owned block, networking runs on the core's own runtime, and
//! the C side only pumps (D-WAITJHUJJGGWCIPM).

pub mod content;
pub mod metrics;
pub mod net;
pub mod panic_hook;
pub mod protocol;
mod ring;
pub mod shared;
