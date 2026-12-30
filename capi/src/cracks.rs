//! What crosses the C API about cracks in damaged blocks and plants: the grids the terrain's shader draws them from
//! (`mork_core::crack_grids`), and the damage a measurement gives the client's table itself.

use mork_core::crack_grids::MORK_CRACKED_CHUNKS as CRACKED_CHUNKS;
use mork_core::crack_grids::{MORK_CRACK_GRID_WORDS as GRID_WORDS, MORK_CRACK_GRIDS as GRIDS};
use mork_core::cracks::CRACKS_SHOWN;
use mork_core::protocol::PLANT_SIDES;

// Named again here because the header takes constants from this crate alone, and as literals.
pub const MORK_CRACKS_SHOWN: usize = 64;
pub const MORK_PLANT_SIDES: usize = 8;
pub const MORK_CRACKED_CHUNKS: usize = 128;
pub const MORK_CRACK_GRIDS: usize = 129;
pub const MORK_CRACK_GRID_WORDS: usize = 256;
const _: () = {
    assert!(MORK_CRACKS_SHOWN == CRACKS_SHOWN);
    assert!(MORK_PLANT_SIDES == PLANT_SIDES as usize);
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

/// A damaged plant as a run or a shot states it: its chunk column and cell in that, and the stage and
/// the side it shows (`MorkPlantInstance`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkStruckPlant {
    pub cx: i32,
    pub cz: i32,
    pub cell: u8,
    pub stage: u8,
    pub side: u8,
}
