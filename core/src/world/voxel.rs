//! A voxel as the world keeps it: its block and the player's ramp mode on it, in one 16-bit word.
//! One word and not two arrays, so that no copy of a voxel can keep the block and forget the mode;
//! a mode of `Default` is the bare block id, so ground nobody marked keeps its bytes and its hash.
//!
//! | Bits | Hold |
//! |---|---|
//! | 0 to 10 | the block id |
//! | 11 to 15 | the mode: 0 default, 1 off, `n + 1` on with a run of `n`; past that is no mode |
//!
//! A word is made only by the checked constructors, and nothing masks an id or a mode into range.
//! A word says nothing of the palette: an id from outside is judged by it before it is packed.

use super::block::{MORK_BLOCK_KINDS, MorkBlockId};
use super::slope::MAX_RUN;

const ID_BITS: u32 = 11;
const IDS: u16 = 1 << ID_BITS;
const OFF_CODE: u16 = 1;
/// The longest run a mode names.
const LONGEST_ON: u8 = 15;
const LAST_CODE: u16 = OFF_CODE + LONGEST_ON as u16;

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
        };
        if block < IDS { Some(Self(code << ID_BITS | block)) } else { None }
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

    pub const fn mode(self) -> RampMode {
        match self.0 >> ID_BITS {
            0 => RampMode::Default,
            OFF_CODE => RampMode::Off,
            // `from_bits` and `new` let no code past `LAST_CODE` in, which a byte holds.
            code => RampMode::On((code - OFF_CODE) as u8),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modes() -> impl Iterator<Item = RampMode> {
        [RampMode::Default, RampMode::Off].into_iter().chain((1..=15).map(RampMode::On))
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
}
