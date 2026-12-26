use super::{BlocksContent, Toughness};
use crate::content::{Content, SharedFile, between, validate_entry_key, within};
use crate::world::block::{MORK_BLOCK_KINDS, MorkBlock, MorkFinish};
use crate::world::slope::reach::RampCap;

/// Whether content may give a block a ramp. Closed until the slice's tracer, which opens it once
/// every consumer of the ground (drawing, movement, rays, sight) meets slopes: a slope that is drawn
/// but not walked is worse than none, so neither content nor a mod may draw one before then.
/// A player's ramp mode needs no content, so until then a client draws no mark's slope either
/// (`Replica`). Fixtures that exercise the model build their blocks directly and are not held to it.
pub(crate) const RAMPS_OPEN: bool = false;

/// The most a block's threshold or durability may be: far past any game's use, and low enough that
/// damage summed in a `u32` cannot overflow before it breaks the block.
pub(crate) const MAX_TOUGHNESS: u32 = 1_000_000;

impl Toughness {
    fn validate(self) -> Result<(), String> {
        between("toughness.threshold", self.threshold, 0, MAX_TOUGHNESS)?;
        within("toughness.durability", self.durability, MAX_TOUGHNESS)
    }
}

impl BlocksContent {
    /// Fails with the reason when a block's ramp runs further than the loaded actor kinds leave
    /// (`ActorsContent::ramp_cap`); the first such block is named by its key.
    pub(crate) fn validate_against_ramp_cap(&self, cap: &RampCap<'_>) -> Result<(), String> {
        let RampCap { cells, kind, consumer } = *cap;
        self.in_id_order().try_for_each(|(name, block)| {
            let ramp_length = block.block.ramp_length;
            if ramp_length > cells {
                return Err(format!(
                    "block {name}: ramp_length {ramp_length} is past the cap of {cells} cells, which the {consumer} of actor kind {kind} binds"
                ));
            }
            Ok(())
        })
    }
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
            let ramp_length = block.block.ramp_length;
            if ramp_length > 0 && !RAMPS_OPEN {
                return Err(format!(
                    "block {name}: ramp_length {ramp_length} is not open yet, as no slope is drawn before every consumer meets it",
                ));
            }
            let mork_block = MorkBlock::from(block);
            mork_block
                .validate()
                .and_then(|()| block.block.toughness.map_or(Ok(()), Toughness::validate))
                .and_then(|()| {
                    block.block.finish.map_or(Ok(()), |finish| MorkFinish::from(finish).validate_stated(&mork_block))
                })
                .map_err(|why| format!("block {name}: {why}"))
        })
    }
}
