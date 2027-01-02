//! What a chunk's ground answers, as the Rust has it, for the port to Blood: `write FILE CHUNKS` writes chunks, each
//! with a digest of every question asked of every voxel, and of its cells' bits.

use std::error::Error;

use mork_core::movement::facets::{CELLS, ChunkGround};
use mork_core::world::coords::VOLUME;
use mork_core::world::hash::{OFFSET_BASIS, fnv1a_step};

mod recorded;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.split_first() {
        Some((what, rest)) if what == "write" => recorded::write(rest, |chunk| answers(&chunk.ground)),
        _ => Err("usage: oracle_facets write FILE CHUNKS".into()),
    }
}

fn answers(ground: &ChunkGround) -> u64 {
    let masks = (0..CELLS).flat_map(|cell| [ground.dug_mask(cell), ground.whole_mask(cell)]);
    let mut digest = [ground.solid_cells(), ground.open_cells()]
        .into_iter()
        .chain(masks)
        .flat_map(u64::to_le_bytes)
        .fold(OFFSET_BASIS, fnv1a_step);
    for voxel in (0..VOLUME).map(recorded::place) {
        let told = u8::from(ground.filled(voxel))
            | u8::from(ground.holds_ground(voxel)) << 1
            | u8::from(ground.wholly_ground(voxel)) << 2
            | u8::from(ground.sliver(voxel)) << 3;
        digest = fnv1a_step(digest, told);
        for toward in [[-1, 0, 0], [1, 0, 0], [0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1]] {
            digest = ground.reach_into(voxel, toward).to_bits().to_le_bytes().into_iter().fold(digest, fnv1a_step);
        }
    }
    digest
}
