//! Block ids as worldgen places them. Until loaded content names the blocks (slice 5), worldgen's
//! own table is the world's palette: ids are dense from zero and `KINDS` is how many there are.

use super::light::MAX_LIGHT;

pub type BlockId = u16;

pub const AIR: BlockId = 0;
pub const STONE: BlockId = 1;
pub const DIRT: BlockId = 2;
pub const GRASS: BlockId = 3;
pub const BRICK: BlockId = 4;
pub const CONCRETE: BlockId = 5;
pub const GLASS: BlockId = 6;
/// Placed by worldgen inside buildings; the ids between `GLASS` and it are the spawn kit's.
pub const LAMP: BlockId = 8;

/// Whether a block stops an actor walking. Every block but air does, until content says which
/// blocks are what (slice 5b).
pub const fn is_solid(block: BlockId) -> bool {
    block != AIR
}

/// The number of block ids worldgen and edits may use.
pub const KINDS: u32 = 9;

/// Whether an actor may place `block`: one the world has, that fills its voxel.
pub fn placeable(block: BlockId) -> bool {
    u32::from(block) < KINDS && is_solid(block)
}

/// `KINDS`, by the name the C API's header gives it.
pub const MORK_BLOCK_KINDS: usize = KINDS as usize;

/// What each id is called, which the content identity covers: two palettes of the same size whose
/// ids mean other blocks are other worlds. Slice 5b replaces it with the names content gives.
pub const NAMES: [&str; KINDS as usize] =
    ["air", "stone", "dirt", "grass", "brick", "concrete", "glass", "spawn-kit", "lamp"];

/// What light makes of one block, as content says (`content::BlocksContent`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkBlockLight {
    /// Stops light, and hides the faces of the blocks behind it.
    pub opaque: bool,
    /// The block-light level at the block itself; 0 for none.
    pub emission: u8,
}

/// What light makes of every block id, indexed by id: plain data, so that it crosses the C API
/// from the client's content to the session that lights its chunks.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkBlockTable {
    pub blocks: [MorkBlockLight; MORK_BLOCK_KINDS],
}

impl MorkBlockTable {
    pub fn opaque(&self, id: BlockId) -> bool {
        self.blocks[usize::from(id)].opaque
    }

    pub fn emission(&self, id: BlockId) -> u8 {
        self.blocks[usize::from(id)].emission
    }

    /// Why a table cannot light a world, if it cannot: a level past the brightest, light shut
    /// inside an opaque block, or air that is not what light and sight pass through, which the
    /// mesher and the column tops take it to be.
    pub fn fault(&self) -> Option<String> {
        if self.blocks[usize::from(AIR)] != MorkBlockLight::default() {
            return Some("air must be neither opaque nor emitting".to_owned());
        }
        self.blocks.iter().zip(NAMES).find_map(|(block, name)| {
            if block.emission > MAX_LIGHT {
                Some(format!("{name}'s emission {} is past {MAX_LIGHT}", block.emission))
            } else if block.opaque && block.emission > 0 {
                Some(format!("{name} is opaque, so its emission would never leave it"))
            } else {
                None
            }
        })
    }
}
