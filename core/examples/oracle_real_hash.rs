//! Generated chunks with their hashes, as the Rust has them, for the port to Blood: `write FILE CHUNKS`.

use std::error::Error;

use mork_core::world::codec::chunk_hash;

mod real;

fn main() -> Result<(), Box<dyn Error>> {
    real::write(|chunk| chunk_hash(chunk.voxels.iter().copied()))
}
