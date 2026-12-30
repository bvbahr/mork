//! A voxel as the world keeps it: its block and the player's ramp mode on it, in one 16-bit word.
//! One word and not two arrays, so that no copy of a voxel can keep the block and forget the mode;
//! a mode of `Default` is the bare block id, so ground nobody marked keeps its bytes and its hash.
//!
//! | Bits | Hold |
//! |---|---|
//! | 0 to 10 | the block id |
//! | 11 to 15 | the mode: 0 default, 1 off, `n + 1` on with a run of `n`, 17 to 20 off with a facing; past that is no mode |
//!
//! A word is made only by the checked constructors, and nothing masks an id or a mode into range.
//! A word says nothing of the palette: an id from outside is judged by it before it is packed, and a word by
//! `Voxel::legal`.

use super::block::{
    AIR, Facing, MORK_BLOCK_KINDS, MORK_SHAPE_PANEL, MORK_SHAPE_POST, MORK_SHAPE_SLANT, MorkBlockId, MorkBlockTable,
};
use super::slope::MAX_RUN;

const ID_BITS: u32 = 11;
const IDS: u16 = 1 << ID_BITS;
const OFF_CODE: u16 = 1;
/// The longest run a mode names.
const LONGEST_ON: u8 = 15;
const LAST_ON: u16 = OFF_CODE + LONGEST_ON as u16;
const FIRST_FACED: u16 = LAST_ON + 1;
const LAST_CODE: u16 = LAST_ON + Facing::COUNT as u16;

const _: () = assert!(MORK_BLOCK_KINDS <= IDS as usize, "every block of a palette has a word");
const _: () = assert!(LONGEST_ON == MAX_RUN, "a mode names every run a mesh holds, and no other");
const _: () = assert!(LAST_CODE < 1 << (u16::BITS - ID_BITS), "every mode fits the bits above the id");

/// The mode a player's digging and placing leave: what a player made stays as it was made, whatever
/// the content runs over that block. One constant for the server's build, the client's prediction and
/// the desk's block edit, which would disagree about a voxel if each had its own.
pub const PLAYER_WORK: RampMode = RampMode::Off;

/// A voxel's ramp mode, the player's say in its slopes (the slice's DESIGN, "Ramp modes, per voxel").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RampMode {
    /// Never set: the content's run for the block decides.
    #[default]
    Default,
    /// Held square, whatever the block says.
    Off,
    /// Eases over a run of this many cells, whatever the block says. One longer than the loaded
    /// content's cap (`slope::reach::run_allowed`) is kept, and drawn at the cap.
    On(u8),
    /// Held square as `Off`, of a block whose shape lies one of four ways (`world::shape`): uphill for a slant, and
    /// the side it stands against for a panel.
    Faced(Facing),
}

impl RampMode {
    /// Whether the voxel is held square whatever the block says, so that on faceted ground it is a mark.
    pub const fn is_off(self) -> bool {
        matches!(self, Self::Off | Self::Faced(_))
    }

    /// The mode a word's mode bits name (`Voxel::code_of`); `None` where they name none.
    pub const fn of_code(code: u8) -> Option<Self> {
        match code as u16 {
            0 => Some(Self::Default),
            OFF_CODE => Some(Self::Off),
            on @ ..=LAST_ON => Some(Self::On((on - OFF_CODE) as u8)),
            faced => match Facing::of_turns((faced - FIRST_FACED) as u8) {
                Some(facing) => Some(Self::Faced(facing)),
                None => None,
            },
        }
    }
}

/// A block and the ramp mode on it. The default is bare air.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(transparent)]
pub struct Voxel(u16);

impl Voxel {
    /// The word of `block` in `mode`; `None` for an id the word has no room for, or a run that is
    /// none or longer than a mode names.
    pub const fn new(block: MorkBlockId, mode: RampMode) -> Option<Self> {
        let code = match mode {
            RampMode::Default => 0,
            RampMode::Off => OFF_CODE,
            RampMode::On(run @ 1..=LONGEST_ON) => OFF_CODE + run as u16,
            RampMode::On(_) => return None,
            RampMode::Faced(facing) => FIRST_FACED + facing.turns() as u16,
        };
        if block < IDS { Some(Self(code << ID_BITS | block)) } else { None }
    }

    /// Air held square: on faceted ground a hole, where a bare word's air is only what the ground left open.
    pub const CLEARED: Self = Self::square(AIR).expect("air fits a word");

    /// The word of `block` held square as a cube or a post is, or `None` past the word's ids.
    pub const fn square(block: MorkBlockId) -> Option<Self> {
        Self::new(block, RampMode::Off)
    }

    /// The word of a block nobody marked.
    pub const fn bare(block: MorkBlockId) -> Option<Self> {
        Self::new(block, RampMode::Default)
    }

    /// A stored or received word; `None` where its mode bits name no mode.
    pub const fn from_bits(bits: u16) -> Option<Self> {
        if bits >> ID_BITS <= LAST_CODE { Some(Self(bits)) } else { None }
    }

    pub const fn bits(self) -> u16 {
        self.0
    }

    pub const fn block(self) -> MorkBlockId {
        Self::block_of(self.0)
    }

    /// The block of a stored word, its mode neither read nor judged, so it makes no `Voxel`.
    pub const fn block_of(bits: u16) -> MorkBlockId {
        bits % IDS
    }

    /// The mode of a stored word as its bits have it, for `RampMode::of_code`; neither read nor judged.
    pub const fn code_of(bits: u16) -> u8 {
        (bits >> ID_BITS) as u8
    }

    pub const fn mode(self) -> RampMode {
        // `from_bits` and `new` let no code past `LAST_CODE` in.
        RampMode::of_code(Self::code_of(self.0)).expect("a word's mode bits name a mode")
    }

    /// Whether the voxel may be in a world of `table`'s palette: the one question every way into a world asks. Its
    /// block is known; a slant or a panel lies one of the four ways, a post stands as `Off`, and no other block has a
    /// facing. The three shapes are for faceted ground alone.
    pub fn legal(self, table: &MorkBlockTable, faceted: bool) -> bool {
        table.knows(self.block())
            && match (table.shape(self.block()), self.mode()) {
                (MORK_SHAPE_SLANT | MORK_SHAPE_PANEL, RampMode::Faced(_)) | (MORK_SHAPE_POST, RampMode::Off) => faceted,
                (MORK_SHAPE_SLANT | MORK_SHAPE_PANEL | MORK_SHAPE_POST, _) | (_, RampMode::Faced(_)) => false,
                _ => true,
            }
    }
}

/// Whether every one of `voxels` is legal in the world (`Voxel::legal`). A chunk is mostly runs of one word, which is
/// asked about once a run.
pub fn all_legal(voxels: &[Voxel], table: &MorkBlockTable, faceted: bool) -> bool {
    let mut last = None;
    voxels.iter().all(|&voxel| {
        let known = last == Some(voxel);
        last = Some(voxel);
        known || voxel.legal(table, faceted)
    })
}

#[cfg(test)]
mod tests {
    use super::super::block::{MORK_SHAPE_LADDER_FIRST, MorkBlock};
    use super::super::shape::SolidShape;
    use super::*;

    fn modes() -> impl Iterator<Item = RampMode> {
        [RampMode::Default, RampMode::Off]
            .into_iter()
            .chain((1..=15).map(RampMode::On))
            .chain(Facing::all().map(RampMode::Faced))
    }

    #[test]
    fn every_id_and_mode_that_fits_reads_back_and_default_is_the_bare_id() {
        let mut words = std::collections::BTreeSet::new();
        for block in 0..2048 {
            for mode in modes() {
                let voxel = Voxel::new(block, mode).expect("it fits");
                assert_eq!((voxel.block(), voxel.mode()), (block, mode));
                assert_eq!(Voxel::from_bits(voxel.bits()), Some(voxel));
                assert!(words.insert(voxel.bits()), "{block} {mode:?} has a word of its own");
            }
            assert_eq!(Voxel::new(block, RampMode::Default).expect("it fits").bits(), block);
        }
        assert_eq!(words.len(), 2048 * 21);
        for bits in 0..=u16::MAX {
            assert_eq!(Voxel::from_bits(bits).is_some(), words.contains(&bits), "word {bits:#06x}");
        }
    }

    #[test]
    fn an_id_past_the_words_bits_is_refused_and_not_cut() {
        for block in [0x0800, 0x0801, MorkBlockId::MAX] {
            assert_eq!(Voxel::new(block, RampMode::Default), None, "id {block:#06x}");
        }
    }

    #[test]
    fn a_run_of_none_or_past_fifteen_is_refused() {
        for run in [0, 16, u8::MAX] {
            assert_eq!(Voxel::new(1, RampMode::On(run)), None, "run {run}");
        }
        for run in [1, 15] {
            assert_eq!(Voxel::new(1, RampMode::On(run)).map(Voxel::mode), Some(RampMode::On(run)));
        }
    }

    #[test]
    fn a_word_is_legal_where_its_mode_is_its_shapes_and_the_ground_can_hold_it() {
        let mut table = MorkBlockTable { kinds: 9, ..MorkBlockTable::default() };
        let cube = MorkBlock { opaque: 1, solid: 1, ..MorkBlock::default() };
        let thin = MorkBlock { opaque: 0, ..cube };
        for (id, block) in [cube, thin, MorkBlock { solid: 0, ..thin }].into_iter().enumerate() {
            table.blocks[id + 1] = block;
        }
        table.blocks[4] = MorkBlock { shape: MORK_SHAPE_LADDER_FIRST, ..MorkBlock::default() };
        table.blocks[5] = MorkBlock { shape: MORK_SHAPE_SLANT, ..cube };
        table.blocks[6] = MorkBlock { shape: MORK_SHAPE_PANEL, ..thin };
        table.blocks[7] = MorkBlock { shape: MORK_SHAPE_POST, ..thin };
        table.blocks[8] = cube;
        assert_eq!(table.validate(), Ok(()));
        for faceted in [false, true] {
            for mode in modes() {
                let faced = matches!(mode, RampMode::Faced(_));
                for block in 0..16 {
                    let legal = match block {
                        5 | 6 => faceted && faced,
                        7 => faceted && mode == RampMode::Off,
                        0..9 => !faced,
                        _ => false,
                    };
                    let voxel = Voxel::new(block, mode).expect("it fits");
                    assert_eq!(voxel.legal(&table, faceted), legal, "{block} {mode:?} faceted {faceted}");
                    // What the marks make a shape of is legal, and each legal word of a shape's block is one.
                    let shaped = SolidShape::of(voxel, &table).is_some();
                    assert_eq!(shaped && faceted, legal && (5..=7).contains(&block), "{block} {mode:?}");
                }
            }
        }
    }
}
