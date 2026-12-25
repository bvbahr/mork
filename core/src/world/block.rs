//! Block ids and what each block is. Content names the blocks (D-KXNRJ3JUHPPXMNEZ): a block's id
//! is one more than its rank among the loaded names, compared bytewise, and 0 is air, which the
//! mechanism keeps for empty space. `MorkBlockTable` is the palette by id.

use serde::Deserialize;

use super::light::MAX_LIGHT;
use crate::content::{between, within};

/// A block as the world holds it: an index into the palette (`MorkBlockTable::blocks`) and the
/// client's block colours (`MorkContent::block_colours`), below the palette's `kinds`; 0 is
/// air.
pub type MorkBlockId = u16;

/// Empty space: what light and sight pass through and nothing stands on.
pub const AIR: MorkBlockId = 0;

/// The most block ids a palette holds, air among them: a client draws each with a colour of its
/// own, which the terrain shader holds an array of.
pub const MORK_BLOCK_KINDS: usize = 64;

/// `MorkBlock::shape` of a cube.
pub const MORK_SHAPE_CUBE: u8 = 0;

/// `MorkBlock::shape` of a ladder facing 0; the other facings follow, to `MORK_SHAPE_LADDER_LAST`.
pub const MORK_SHAPE_LADDER_FIRST: u8 = 1;

/// `MorkBlock::shape` of a ladder facing 3.
pub const MORK_SHAPE_LADDER_LAST: u8 = 4;

/// `MorkBlock::shape` of a slanted block facing 0 (full vertical back on +z, slope down toward -z);
/// the other facings follow, to `MORK_SHAPE_SLANT_LAST`.
pub const MORK_SHAPE_SLANT_FIRST: u8 = 5;

/// `MorkBlock::shape` of a slanted block facing 3.
pub const MORK_SHAPE_SLANT_LAST: u8 = 8;

/// A ladder's facing: the way a climber on it faces, toward its wall, in quarter turns of yaw from +z toward +x.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facing(u8);

impl Facing {
    /// The facing of a block of shape `shape` (`MorkBlock::shape`), if it is a ladder.
    pub const fn of_shape(shape: u8) -> Option<Self> {
        if shape >= MORK_SHAPE_LADDER_FIRST && shape <= MORK_SHAPE_LADDER_LAST {
            Some(Self(shape - MORK_SHAPE_LADDER_FIRST))
        } else {
            None
        }
    }

    /// The facing of a block of shape `shape` (`MorkBlock::shape`), if it is a slanted block.
    pub const fn of_slant_shape(shape: u8) -> Option<Self> {
        if shape >= MORK_SHAPE_SLANT_FIRST && shape <= MORK_SHAPE_SLANT_LAST {
            Some(Self(shape - MORK_SHAPE_SLANT_FIRST))
        } else {
            None
        }
    }

    /// The shape of a ladder block of this facing (`MorkBlock::shape`).
    pub const fn shape(self) -> u8 {
        MORK_SHAPE_LADDER_FIRST + self.0
    }

    /// The shape of a slanted block of this facing (`MorkBlock::shape`).
    pub const fn slant_shape(self) -> u8 {
        MORK_SHAPE_SLANT_FIRST + self.0
    }

    /// Quarter turns of yaw from +z toward +x, 0 to 3.
    pub const fn index(self) -> u8 {
        self.0
    }

    /// The axis the facing lies along, x 0 or z 2, and whether it points the axis's positive way.
    pub const fn direction(self) -> (usize, bool) {
        (if self.0.is_multiple_of(2) { 2 } else { 0 }, self.0 < 2)
    }

    /// The yaw a climber on it faces (`ActorState::yaw`).
    pub const fn yaw(self) -> u16 {
        (self.0 as u16) << (u16::BITS - 2)
    }

    /// Every facing a ladder has.
    pub fn all() -> impl Iterator<Item = Self> {
        (MORK_SHAPE_LADDER_FIRST..=MORK_SHAPE_LADDER_LAST).filter_map(Self::of_shape)
    }
}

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
    /// `MORK_SHAPE_CUBE`, or a ladder's `MORK_SHAPE_LADDER_FIRST` to `MORK_SHAPE_LADDER_LAST`, which is the facing
    /// the climber takes, in quarter turns of yaw from +z, plus one.
    pub shape: u8,
}

impl MorkBlock {
    /// Whether the block is a ladder, whatever its facing.
    pub fn is_ladder(&self) -> bool {
        Facing::of_shape(self.shape).is_some()
    }

    /// Whether the block is a slanted half-cube, whatever its facing.
    pub fn is_slant(&self) -> bool {
        Facing::of_slant_shape(self.shape).is_some()
    }

    /// Fails with the reason when the block cannot be in a world: a flag that is neither 0 nor 1,
    /// a level past the brightest, light shut inside an opaque block, a shape that is none, or a ladder
    /// that is solid or opaque, as the climber has to enter its voxel and light and sight pass through it. The reason names the
    /// block's fields alone; the caller names the block, by its id or by its content key.
    pub fn validate(&self) -> Result<(), String> {
        let Self { opaque, emission, solid, shape } = *self;
        if opaque > 1 || solid > 1 {
            return Err(format!("flags are opaque {opaque} and solid {solid}, where each is 0 or 1"));
        }
        between("emission", emission, 0, MAX_LIGHT)?;
        if opaque != 0 && emission > 0 {
            return Err(format!("emission {emission} would never leave it, as it is opaque"));
        }
        between("shape", shape, MORK_SHAPE_CUBE, MORK_SHAPE_SLANT_LAST)?;
        if self.is_ladder() && (opaque != 0 || solid != 0) {
            return Err(format!(
                "a ladder must be neither opaque nor solid, and this is opaque {opaque}, solid {solid}"
            ));
        }
        Ok(())
    }
}

/// The finish a whole, opaque cube may state for its faces (`world::finish`). `panel` all zero states none, and
/// the block is drawn as one that says nothing.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MorkFinish {
    /// A panel's shortest and longest length, in blocks, along its course.
    pub panel: [u8; 2],
    /// A course's lowest and highest height, in blocks.
    pub rows: [u8; 2],
    /// 1 for panels that stand: one block wide and `panel` high.
    pub upright: u8,
    /// How far panels' tones differ from the block's colour, in percent either way.
    pub tone_percent: u8,
    /// What a soiled panel goes toward, sRGB.
    pub dirt_colour: [u8; 3],
    /// The share of panels that are soiled, in percent.
    pub dirt_percent: u8,
    /// How far a corner of the face may slide along the surface: it slides in whole steps of a third of
    /// `MAX_SLIDE_MM`, never past this.
    pub slide_mm: u8,
}

impl MorkFinish {
    pub fn is_stated(&self) -> bool {
        self.panel[0] != 0
    }
}

/// The farthest a corner slides, which a face's codes are steps of.
pub const MAX_SLIDE_MM: u8 = 70;

/// What every block id is, indexed by id: plain data, so that it crosses the C API from the
/// client's content to the session that lights its chunks.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkBlockTable {
    /// How many ids the palette uses, air included: those past it are no block.
    pub kinds: u32,
    pub blocks: [MorkBlock; MORK_BLOCK_KINDS],
    pub finish: [MorkFinish; MORK_BLOCK_KINDS],
}

/// Air alone: a palette with nothing in it, which nothing loaded has replaced.
impl Default for MorkBlockTable {
    fn default() -> Self {
        Self {
            kinds: 1,
            blocks: [MorkBlock::default(); MORK_BLOCK_KINDS],
            finish: [MorkFinish::default(); MORK_BLOCK_KINDS],
        }
    }
}

impl MorkBlockTable {
    pub fn opaque(&self, id: MorkBlockId) -> bool {
        self.blocks[usize::from(id)].opaque != 0
    }

    pub fn emission(&self, id: MorkBlockId) -> u8 {
        self.blocks[usize::from(id)].emission
    }

    /// `MorkBlock::shape`.
    pub fn shape(&self, id: MorkBlockId) -> u8 {
        self.blocks[usize::from(id)].shape
    }

    /// The facing of the block if it is a ladder; an id past the palette is no block and no ladder.
    pub fn ladder(&self, id: MorkBlockId) -> Option<Facing> {
        self.knows(id).then(|| Facing::of_shape(self.shape(id))).flatten()
    }

    /// The facing of the block if it is a slanted half-cube; an id past the palette is no block.
    pub fn slant(&self, id: MorkBlockId) -> Option<Facing> {
        self.knows(id).then(|| Facing::of_slant_shape(self.shape(id))).flatten()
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
        table.blocks[1] = MorkBlock { opaque: 1, emission: 0, solid: 1, shape: MORK_SHAPE_CUBE };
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
