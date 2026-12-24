use super::{BlockContent, BlocksContent, ExpandedBlock, SlopesFrom};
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
        table
    }
}

/// The block as the world holds it: its flags, emission, shape and ramp; its colour is the client's.
impl From<&ExpandedBlock> for MorkBlock {
    fn from(expanded: &ExpandedBlock) -> Self {
        let ExpandedBlock {
            block: BlockContent { opaque, emission, solid, shape: _, colour: _, ramp_length, slopes_from, toughness: _ },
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
