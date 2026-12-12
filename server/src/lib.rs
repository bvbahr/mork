//! The authoritative server (D-B55FU43Y54ZJ5EEM), reshaped by D-NQZOY45L24TQMRQ7: a sim thread that
//! keeps the tick rate and alone touches the world, a fixed pool that generates chunks, and the
//! network runtime that carries bytes between the connections and each client's lane. Everything
//! the content's capacities size is allocated once, at start. Safe Rust only; the unsafe boundary
//! is the core's.

#![forbid(unsafe_code)]

mod actors;
mod block;
mod characters;
mod desk;
mod devtools;
mod gate;
mod generation;
mod lane;
mod mobs;
mod pacer;
mod pilot;
mod residency;
mod server;
mod session;
mod sim;
pub mod stats;

pub use actors::SearchTally;
pub use desk::{ActorHandle, DespawnMobError, PerceptionReply, PerceptionState, SpawnMobError, SpawnedMob};
pub use mobs::LAST_SEEN_ARRIVAL_M;
pub use server::{Server, ServerOptions, block_bytes};

/// The names of the threads the server starts, as prefixes: the generation threads are numbered.
/// A test that judges what each kind of thread allocates tells the allocator these.
pub mod threads {
    pub const SIM: &str = "mork-sim";
    pub const GENERATION: &str = "mork-gen";
    /// Not the client core's runtime's name, so that a process that holds both can tell them apart.
    pub const NETWORK: &str = "mork-server-net";
}
