use super::{BlockContent, BlockShape, BlocksContent};
use crate::content::{Content, SharedFile, between, validate_entry_key};
use crate::world::block::{MAX_SLIDE_MM, MORK_BLOCK_KINDS, MorkBlock};

/// Only a whole, opaque cube or slanted half-cube has faces to finish; the sizes are blocks of one chunk.
fn finish(block: &BlockContent) -> Result<(), String> {
    let Some(finish) = block.finish else { return Ok(()) };
    if !block.opaque || !matches!(block.shape, BlockShape::Cube | BlockShape::Slant) {
        return Err("only a whole, opaque cube may state a finish".to_owned());
    }
    for (name, [least, most]) in [("finish panel", finish.panel), ("finish rows", finish.rows)] {
        between(name, least, 1, most)?;
        between(name, most, least, 16)?;
    }
    between("finish upright", finish.upright, 0, 1)?;
    between("finish tone_percent", finish.tone_percent, 0, 50)?;
    between("finish dirt_percent", finish.dirt_percent, 0, 100)?;
    between("finish slide_mm", finish.slide_mm, 0, MAX_SLIDE_MM)
}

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
            MorkBlock::from(block).validate().map_err(|why| format!("block {name}: {why}"))?;
            finish(&block.block).map_err(|why| format!("block {name}: {why}"))
        })
    }
}
