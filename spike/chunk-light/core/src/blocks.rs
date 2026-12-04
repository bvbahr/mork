//! Block definitions. In the game these are loaded content; the spike fixes a small table that
//! covers what lighting cares about: opaque or not, and how strongly a block emits.

pub type BlockId = u16;

pub const MAX_LIGHT: u8 = 15;

pub struct BlockDef {
    pub name: &'static str,
    pub opaque: bool,
    /// Block-light level at the block itself; 0 for none.
    pub emission: u8,
}

pub const AIR: BlockId = 0;
pub const STONE: BlockId = 1;
pub const DIRT: BlockId = 2;
pub const GRASS: BlockId = 3;
pub const BRICK: BlockId = 4;
pub const CONCRETE: BlockId = 5;
pub const GLASS: BlockId = 6;
/// The spawn kit's light: weak, so it lights a room, not a street.
pub const GLOWSTICK: BlockId = 7;
pub const LAMP: BlockId = 8;

pub const BLOCKS: [BlockDef; 9] = [
    BlockDef { name: "air", opaque: false, emission: 0 },
    BlockDef { name: "stone", opaque: true, emission: 0 },
    BlockDef { name: "dirt", opaque: true, emission: 0 },
    BlockDef { name: "grass", opaque: true, emission: 0 },
    BlockDef { name: "brick", opaque: true, emission: 0 },
    BlockDef { name: "concrete", opaque: true, emission: 0 },
    BlockDef { name: "glass", opaque: false, emission: 0 },
    BlockDef { name: "glowstick", opaque: false, emission: 10 },
    BlockDef { name: "lamp", opaque: false, emission: 14 },
];

pub fn def(id: BlockId) -> &'static BlockDef {
    &BLOCKS[id as usize]
}

pub fn is_opaque(id: BlockId) -> bool {
    def(id).opaque
}

pub fn emission(id: BlockId) -> u8 {
    def(id).emission
}
