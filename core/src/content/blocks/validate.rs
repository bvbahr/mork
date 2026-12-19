use super::BlocksContent;
use crate::content::{Content, SharedFile, between, validate_entry_key};
use crate::world::block::{MORK_BLOCK_KINDS, MorkBlock};

impl Content for BlocksContent {
    const FILE: &'static str = "blocks.json";
    type Kind = SharedFile;

    fn validate(&self) -> Result<(), String> {
        // The written keys were held to their form by the expansion; a facing's suffix may still overrun the length.
        self.blocks.keys().try_for_each(|name| validate_entry_key("block", name))?;
        // Air takes the one id left of the palette, and a ladder takes four.
        between("blocks", self.blocks.len(), 0, MORK_BLOCK_KINDS - 1)?;
        // Of the table's checks, air is the mechanism's and the count is held above; what is left
        // is each block's, named by its key, which for a ladder's is that of the facing.
        self.in_id_order().try_for_each(|(name, block)| {
            MorkBlock::from(block).validate().map_err(|why| format!("block {name}: {why}"))
        })
    }
}
