//! mork's shared core: the rules the client and the server both need, as plain Rust. The client
//! reaches it through the C API crate (`mork-capi`); the server links it directly. What the client's
//! two threads share lives in a client-owned block, networking runs on the core's own runtime, and
//! the C side only pumps (D-WAITJHUJJGGWCIPM).

pub mod actors;
pub mod announcement;
pub mod build;
pub mod clock;
pub mod content;
mod fifo;
pub mod folders;
pub mod identity;
mod inbox;
pub mod metrics;
pub mod movement;
pub mod net;
pub mod pages;
pub mod panic_hook;
pub mod placing;
pub mod protocol;
pub mod replica;
pub mod ring;
pub mod session;
pub mod shared;
pub mod stack;
pub mod thread_cpu;
pub mod workers;
pub mod world;
