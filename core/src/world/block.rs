//! Block ids and what each block is. Content names the blocks (D-KXNRJ3JUHPPXMNEZ): a block's id
//! is one more than its rank among the loaded names, compared bytewise, and 0 is air, which the
//! mechanism keeps for empty space. `MorkBlockTable` is the palette by id.

use super::light::MAX_LIGHT;
use crate::content::{between, within};

/// A block as the world holds it: an index into the palette (`MorkBlockTable::blocks`) and the
/// client's block colours (`MorkViewSettings::block_colours`), below the palette's `kinds`; 0 is
/// air.
pub type MorkBlockId = u16;

/// Empty space: what light and sight pass through and nothing stands on.
pub const AIR: MorkBlockId = 0;

/// The most block ids a palette holds, air among them: a client draws each with a colour of its
/// own, which the terrain shader holds an array of.
pub const MORK_BLOCK_KINDS: usize = 64;

/// What one block is, as content says (`content::BlocksContent`). The flags are 0 or 1, as no
/// `bool` crosses the C API; `MorkBlock::validate` refuses any other value.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkBlock {
    /// 1 when it stops light and hides the faces of the blocks behind it, else 0.
    pub opaque: u8,
    /// The block-light level at the block itself; 0 for none.
    pub emission: u8,
    /// 1 when it stops an actor walking and is what a placed block rests against, else 0.
    pub solid: u8,
}

impl MorkBlock {
    /// Fails with the reason when the block cannot be in a world: a flag that is neither 0 nor 1,
    /// a level past the brightest, or light shut inside an opaque block. The reason names the
    /// block's fields alone; the caller names the block, by its id or by its content key.
    pub fn validate(&self) -> Result<(), String> {
        let Self { opaque, emission, solid } = *self;
        if opaque > 1 || solid > 1 {
            return Err(format!("flags are opaque {opaque} and solid {solid}, where each is 0 or 1"));
        }
        between("emission", emission, 0, MAX_LIGHT)?;
        if opaque != 0 && emission > 0 {
            return Err(format!("emission {emission} would never leave it, as it is opaque"));
        }
        Ok(())
    }
}

/// What every block id is, indexed by id: plain data, so that it crosses the C API from the
/// client's content to the session that lights its chunks.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkBlockTable {
    /// How many ids the palette uses, air included: those past it are no block.
    pub kinds: u32,
    pub blocks: [MorkBlock; MORK_BLOCK_KINDS],
}

/// Air alone: a palette with nothing in it, which nothing loaded has replaced.
impl Default for MorkBlockTable {
    fn default() -> Self {
        Self { kinds: 1, blocks: [MorkBlock::default(); MORK_BLOCK_KINDS] }
    }
}

impl MorkBlockTable {
    pub fn opaque(&self, id: MorkBlockId) -> bool {
        self.blocks[usize::from(id)].opaque != 0
    }

    pub fn emission(&self, id: MorkBlockId) -> u8 {
        self.blocks[usize::from(id)].emission
    }

    /// Whether the block stops an actor; an id past the palette is no block and stops nothing.
    pub fn solid(&self, id: MorkBlockId) -> bool {
        self.knows(id) && self.blocks[usize::from(id)].solid != 0
    }

    /// Whether `id` is one of the palette's blocks, air included.
    pub fn knows(&self, id: MorkBlockId) -> bool {
        u32::from(id) < self.kinds
    }

    /// Whether a player may place the block: one of the palette's, and one that is something to
    /// stand on and rest others against, which air is not.
    pub fn placeable(&self, id: MorkBlockId) -> bool {
        id != AIR && self.solid(id)
    }

    /// Fails with the reason when the table cannot make a world: a palette of no kinds or of more
    /// than the code holds, a block that cannot be in one (`MorkBlock::validate`), named by its id, or air that
    /// is not what light, sight and actors pass through, which the mesher, the column tops and
    /// movement take it to be.
    pub fn validate(&self) -> Result<(), String> {
        let kinds = usize::try_from(self.kinds).unwrap_or(usize::MAX);
        within("kinds", kinds, MORK_BLOCK_KINDS)?;
        if self.blocks[usize::from(AIR)] != MorkBlock::default() {
            return Err("air must be neither opaque, emitting nor solid".to_owned());
        }
        self.blocks[..kinds]
            .iter()
            .enumerate()
            .try_for_each(|(id, block)| block.validate().map_err(|why| format!("block {id}: {why}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A palette of air and one stone, which `change` alters.
    fn with_stone(change: impl Fn(&mut MorkBlock)) -> Result<(), String> {
        let mut table = MorkBlockTable { kinds: 2, ..MorkBlockTable::default() };
        table.blocks[1] = MorkBlock { opaque: 1, emission: 0, solid: 1 };
        change(&mut table.blocks[1]);
        table.validate()
    }

    #[test]
    fn a_palette_counts_its_kinds_from_one_to_what_the_code_holds() {
        for kinds in [0, MORK_BLOCK_KINDS + 1] {
            let table = MorkBlockTable { kinds: u32::try_from(kinds).expect("a u32"), ..MorkBlockTable::default() };
            assert_eq!(table.validate(), Err(format!("kinds {kinds} is outside 1..={MORK_BLOCK_KINDS}")));
        }
    }

    #[test]
    fn a_block_that_cannot_be_is_named_by_its_id() {
        assert_eq!(with_stone(|_| {}), Ok(()));
        let faults: [fn(&mut MorkBlock); 3] = [
            |stone| stone.solid = 2,
            |stone| {
                stone.opaque = 0;
                stone.emission = MAX_LIGHT + 1;
            },
            |stone| stone.emission = 1,
        ];
        for fault in faults {
            let refused = with_stone(fault).expect_err("a block that cannot be");
            assert!(refused.starts_with("block 1: "), "the block is named by its id: {refused}");
        }
        let brighter = with_stone(|stone| {
            stone.opaque = 0;
            stone.emission = MAX_LIGHT + 1;
        });
        assert_eq!(brighter, Err(format!("block 1: emission {} is outside 0..={MAX_LIGHT}", MAX_LIGHT + 1)));
    }
}
