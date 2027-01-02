//! What a chunk's ground answers, as the Rust has it, for the port to Blood: `write FILE CHUNKS` writes chunks, each
//! with a digest of every question asked of every voxel, and of its cells' bits.

use std::error::Error;

mod recorded;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.split_first() {
        Some((what, rest)) if what == "write" => recorded::write(rest, |chunk| recorded::answers(&chunk.ground)),
        _ => Err("usage: oracle_facets write FILE CHUNKS".into()),
    }
}
