//! Block ids and what each block is. Content names the blocks (D-KXNRJ3JUHPPXMNEZ): a block's id
//! is one more than its rank among the loaded names, compared bytewise, and 0 is air, which the
//! mechanism keeps for empty space. `MorkBlockTable` is the palette by id.

use super::light::MAX_LIGHT;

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
/// `bool` crosses the C API; `MorkBlockTable::validate` refuses any other value.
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

    /// Fails with the reason when the table cannot make a world: a palette past what the code
    /// holds, a level past the brightest, light shut inside an opaque block, or air that is not
    /// what light, sight and actors pass through, which the mesher, the column tops and movement
    /// take it to be.
    pub fn validate(&self) -> Result<(), String> {
        let kinds = usize::try_from(self.kinds).unwrap_or(usize::MAX);
        if !(1..=MORK_BLOCK_KINDS).contains(&kinds) {
            return Err(format!("{} kinds of block are outside 1..={MORK_BLOCK_KINDS}", self.kinds));
        }
        if self.blocks[usize::from(AIR)] != MorkBlock::default() {
            return Err("air must be neither opaque, emitting nor solid".to_owned());
        }
        self.blocks[..kinds].iter().enumerate().try_for_each(|(id, block)| {
            if block.opaque > 1 || block.solid > 1 {
                Err(format!(
                    "block {id}'s flags are opaque {} and solid {}, where each is 0 or 1",
                    block.opaque, block.solid
                ))
            } else if block.emission > MAX_LIGHT {
                Err(format!("block {id}'s emission {} is past {MAX_LIGHT}", block.emission))
            } else if block.opaque != 0 && block.emission > 0 {
                Err(format!("block {id} is opaque, so its emission would never leave it"))
            } else {
                Ok(())
            }
        })
    }
}
