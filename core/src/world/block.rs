//! Block ids as worldgen places them. Until loaded content names the blocks (slice 5), worldgen's
//! own table is the world's palette: ids are dense from zero and `KINDS` is how many there are.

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

/// What each id is called, which the content identity covers: two palettes of the same size whose
/// ids mean other blocks are other worlds. Slice 5b replaces it with the names content gives.
pub const NAMES: [&str; KINDS as usize] =
    ["air", "stone", "dirt", "grass", "brick", "concrete", "glass", "spawn-kit", "lamp"];
