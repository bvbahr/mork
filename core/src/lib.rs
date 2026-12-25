//! mork's shared core: the rules the client and the server both need, as plain Rust. The client
//! reaches it through the C API crate (`mork-capi`); the server links it directly. What the client's
//! two threads share lives in a client-owned block, networking runs on the core's own runtime, and
//! the C side only pumps (D-WAITJHUJJGGWCIPM).

// D-276Z5EFVMZJ73CIW: shared rules must replay; the surrounding client and network need clocks.
pub mod actors;
pub mod announcement;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
pub mod build;
pub mod clock;
pub mod content;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
pub mod crack_grids;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
pub mod cracks;
mod draft;
mod fifo;
pub mod fixed_text;
pub mod folders;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
pub mod held;
pub mod identity;
mod inbox;
pub mod machine;
pub mod metrics;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
pub mod movement;
pub mod net;
pub mod pages;
pub mod panic_hook;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
pub mod predict;
pub mod protocol;
pub mod publication;
pub mod replica;
pub mod ring;
pub mod session;
pub mod shared;
pub mod stack;
pub mod thread_cpu;
pub mod told;
pub mod view_choice;
pub mod workers;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
pub mod world;

// The lib tests count what their stretches of code allocate on their own thread, which other tests
// running meanwhile do not touch (the allocation tests of `replica` and `world::light`).
#[cfg(test)]
#[global_allocator]
static COUNTING: mork_test_support::CountingAllocator = mork_test_support::CountingAllocator;
