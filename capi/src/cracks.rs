//! What crosses the C API about cracks in damaged blocks: the grids the terrain's shader draws them from
//! (`mork_core::crack_grids`), and a crack a measurement gives the client's table itself.

use mork_core::crack_grids::MORK_CRACKED_CHUNKS as CRACKED_CHUNKS;
use mork_core::crack_grids::{MORK_CRACK_GRID_WORDS as GRID_WORDS, MORK_CRACK_GRIDS as GRIDS};
use mork_core::cracks::CRACKS_SHOWN;

// Named again here because the header takes constants from this crate alone, and as literals.
pub const MORK_CRACKS_SHOWN: usize = 64;
pub const MORK_CRACKED_CHUNKS: usize = 128;
pub const MORK_CRACK_GRIDS: usize = 129;
pub const MORK_CRACK_GRID_WORDS: usize = 256;
const _: () = {
    assert!(MORK_CRACKS_SHOWN == CRACKS_SHOWN);
    assert!(MORK_CRACKED_CHUNKS == CRACKED_CHUNKS);
    assert!(MORK_CRACK_GRIDS == GRIDS);
    assert!(MORK_CRACK_GRID_WORDS == GRID_WORDS);
};

/// A crack as a run or a shot states it: the block and the stage it shows.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkCrack {
    pub voxel: [i32; 3],
    pub stage: u8,
}
