use super::{BlockContent, BlockFinish, BlocksContent, ExpandedBlock, SlopesFrom, Toughness};
use crate::world::block::{AIR, MORK_BLOCK_KINDS, MorkBlock, MorkBlockTable, MorkFinish};

/// Each block's toughness by id, `None` for one nothing damages: what only the server reads of a block, so it is
/// no part of the palette peers hand each other.
pub type ToughnessTable = [Option<Toughness>; MORK_BLOCK_KINDS];

impl BlocksContent {
    pub fn toughness_table(&self) -> ToughnessTable {
        let mut table = [None; MORK_BLOCK_KINDS];
        for (slot, (_, block)) in table.iter_mut().skip(usize::from(AIR) + 1).zip(self.in_id_order()) {
            *slot = block.block.toughness;
        }
        table
    }

    /// The palette by id; validation has held it to `MORK_BLOCK_KINDS`.
    pub fn table(&self) -> MorkBlockTable {
        let mut table = MorkBlockTable {
            kinds: u32::try_from(self.blocks.len() + 1).unwrap_or(u32::MAX),
            ..MorkBlockTable::default()
        };
        for ((slot, finish), (_, block)) in
            table.blocks.iter_mut().zip(&mut table.finish).skip(usize::from(AIR) + 1).zip(self.in_id_order())
        {
            *slot = MorkBlock::from(block);
            *finish = block.block.finish.map(MorkFinish::from).unwrap_or_default();
        }
        table
    }
}

impl From<BlockFinish> for MorkFinish {
    fn from(finish: BlockFinish) -> Self {
        let BlockFinish { panel, rows, upright, tone_percent, dirt_colour, dirt_percent, slide_mm } = finish;
        Self { panel, rows, upright: u8::from(upright), tone_percent, dirt_colour, dirt_percent, slide_mm }
    }
}

/// The block as the world holds it: its flags, emission, shape and ramp; its colour is the client's.
impl From<&ExpandedBlock> for MorkBlock {
    fn from(expanded: &ExpandedBlock) -> Self {
        let ExpandedBlock {
            block:
                BlockContent {
                    opaque,
                    emission,
                    solid,
                    shape: _,
                    colour: _,
                    ramp_length,
                    slopes_from,
                    toughness: _,
                    finish: _,
                },
            shape,
        } = *expanded;
        Self {
            opaque: u8::from(opaque),
            emission,
            solid: u8::from(solid),
            shape,
            ramp_length,
            own_slopes: u8::from(slopes_from == SlopesFrom::Own),
        }
    }
}
