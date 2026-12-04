//! Server (spike): links the core and prints the worldgen digest the client must agree with.

use mork_core::{panic_hook, worldgen};

/// Shared with the client on purpose: one seed, one digest.
const SEED: u64 = 0x6d6f_726b;
const DIGEST_EDGE: u32 = 8;

fn main() {
    panic_hook::install();
    let digest = worldgen::block_digest(SEED, DIGEST_EDGE).expect("digest edge is in range");
    println!("worldgen-digest 0x{digest:016x}");
}
