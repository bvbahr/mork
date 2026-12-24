use super::{BlockContent, BlocksContent, ExpandedBlock};
use crate::world::block::{AIR, MorkBlock, MorkBlockTable};

impl BlocksContent {
    /// The palette by id; validation has held it to `MORK_BLOCK_KINDS`.
    pub fn table(&self) -> MorkBlockTable {
        let mut table = MorkBlockTable {
            kinds: u32::try_from(self.blocks.len() + 1).unwrap_or(u32::MAX),
            ..MorkBlockTable::default()
        };
        for (slot, (_, block)) in table.blocks.iter_mut().skip(usize::from(AIR) + 1).zip(self.in_id_order()) {
            *slot = MorkBlock::from(block);
        }
        for (slot, (_, block)) in table.finish.iter_mut().skip(usize::from(AIR) + 1).zip(self.in_id_order()) {
            *slot = block.block.finish.unwrap_or_default();
        }
        table
    }
}

/// The block as the world holds it: its flags, emission and shape; its colour is the client's.
impl From<&ExpandedBlock> for MorkBlock {
    fn from(expanded: &ExpandedBlock) -> Self {
        let ExpandedBlock { block: BlockContent { opaque, emission, solid, shape: _, colour: _, finish: _ }, shape } =
            *expanded;
        Self { opaque: u8::from(opaque), emission, solid: u8::from(solid), shape }
    }
}
