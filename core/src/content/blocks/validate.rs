use super::BlocksContent;
use crate::content::{Content, PeerShared, between, validate_entry_key};
use crate::world::block::{MORK_BLOCK_KINDS, MorkBlock};

impl Content for BlocksContent {
    const FILE: &'static str = "blocks.json";
    type Scope = PeerShared;

    fn validate(&self) -> Result<(), String> {
        self.blocks.keys().try_for_each(|name| validate_entry_key("block", name))?;
        // Air takes the one id left of the palette.
        between("blocks", self.blocks.len(), 0, MORK_BLOCK_KINDS - 1)?;
        // Of the table's checks, air is the mechanism's and the count is held above; what is left
        // is each block's, named by the key content was written with.
        self.in_id_order().try_for_each(|(name, block)| {
            MorkBlock::from(block).validate().map_err(|why| format!("block {name}: {why}"))
        })
    }
}
