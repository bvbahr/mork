//! The authoritative server (D-B55FU43Y54ZJ5EEM), reshaped by D-NQZOY45L24TQMRQ7: a sim thread that
//! keeps the tick rate and alone touches the world, a fixed pool that generates chunks, and the
//! network runtime that carries bytes between the connections and each client's lane. Everything
//! the content's capacities size is allocated once, at start. Safe Rust only; the unsafe boundary
//! is the core's.

#![forbid(unsafe_code)]

// D-276Z5EFVMZJ73CIW: guard the tick and the systems it runs, not transport or scheduling.
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
mod actors;
mod block;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
mod characters;
mod desk;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
mod devtools;
mod gate;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
mod generation;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
mod handover;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
mod hearing;
mod lane;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
mod mobs;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
mod nav;
pub mod operator;
mod pacer;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
mod pilot;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
mod residency;
mod server;
mod session;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
mod sim;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
mod spacing;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
mod squares;
pub mod stages;
pub mod stats;
mod storage;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
mod told;

pub use actors::{ActorHandle, SearchTally};
#[cfg(feature = "test-hooks")]
pub use desk::TOPS_IN_A_ROW;
pub use desk::{DespawnMobError, EditAsked, PerceptionReply, PerceptionState, SpawnMobError, SpawnedMob};
pub use mobs::MobIdle;
#[cfg(feature = "test-hooks")]
pub use residency::recorder as residency_record;
pub use server::{Server, ServerOptions, block_bytes};
#[cfg(feature = "test-hooks")]
pub use sim::herds::bench as herd_bench;
#[cfg(feature = "test-hooks")]
pub use sim::reduced::bench as far_bench;
#[cfg(feature = "test-hooks")]
pub use sim::siege_bench;

/// The names of the threads the server starts, as prefixes: the generation and squares' threads are numbered.
/// A test that judges what each kind of thread allocates tells the allocator these.
pub mod threads {
    pub const WRITER: &str = "mork-save";
    pub const SAVE_LOG: &str = "mork-save-log";
    pub const SUPERVISOR: &str = "mork-watch";
    pub const SIM: &str = "mork-sim";
    pub const GENERATION: &str = "mork-gen";
    /// There only on new ground, and numbered as the generation's are.
    pub const SQUARES: &str = "mork-squares";
    /// Not the client core's runtime's name, so that a process that holds both can tell them apart.
    pub const NETWORK: &str = "mork-server-net";
}
