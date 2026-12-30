//! The solids that are no cube and no ladder: the slant of a roof, the post and the panel. Which of them a block is
//! says the palette (`MorkBlock::shape`), and which way it lies the voxel's word (`RampMode::Faced`), so that a shape
//! takes one id however it is turned.
//!
//! With `u` the way uphill and `y` up, both from the voxel's low corner, a slant is solid where `y < u`: its bottom and
//! its back uphill are whole faces, its two sides triangles. A post is an upright bar in the middle of its voxel. A panel
//! is a board against the side it names.

use super::block::{Facing, MORK_SHAPE_CUBE, MORK_SHAPE_PANEL, MORK_SHAPE_POST, MORK_SHAPE_SLANT, MorkBlockTable};
use super::voxel::{RampMode, Voxel};

/// Where a post begins and ends across its voxel, in `PARTS` of its edge.
pub const POST_ACROSS: [i32; 2] = [5, 11];
/// A panel's thickness, in `PARTS` of a voxel's edge.
pub const PANEL_THICK: i32 = 2;
/// The parts of a voxel's edge that the shapes are measured in.
pub const PARTS: i32 = 16;

/// How much of one of its sides a voxel covers. The mesh leaves out what is covered whole, and a beam's box clears a
/// voxel the ground fills in part only where nothing is open at its buried sides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    Open,
    /// The half under a slope that rises the way given.
    Half(Facing),
    Whole,
}

/// cbindgen:ignore
impl Cover {
    /// What a voxel covers of its side `face`, its block being `opaque` and its solid `shape`: a cube the whole of each,
    /// a slant its bottom and its back whole, its two sides by half, its front and its top not, a post and a panel none.
    pub const fn of(opaque: bool, shape: Option<SolidShape>, face: usize) -> Self {
        match shape {
            Some(SolidShape::Slant(uphill)) => {
                let back = uphill.face();
                if face == 2 || face == back {
                    Self::Whole
                } else if face / 2 == 1 || face / 2 == back / 2 {
                    Self::Open
                } else {
                    Self::Half(uphill)
                }
            }
            None if opaque => Self::Whole,
            Some(SolidShape::Panel(_) | SolidShape::Post) | None => Self::Open,
        }
    }

    pub const fn is_whole(self) -> bool {
        matches!(self, Self::Whole)
    }
}

/// A shape as a voxel holds it, with the way it lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolidShape {
    /// Rises toward its facing.
    Slant(Facing),
    /// Stands against the side its facing points at.
    Panel(Facing),
    Post,
}

/// cbindgen:ignore
impl SolidShape {
    /// The bits `code` takes.
    pub const CODE_BITS: u32 = 4;

    /// The shape of `voxel` as `table` has its block; none for a cube, a ladder, and a word that is not legal
    /// (`Voxel::legal`).
    pub fn of(voxel: Voxel, table: &MorkBlockTable) -> Option<Self> {
        if !table.knows(voxel.block()) {
            return None;
        }
        Self::lying(table.shape(voxel.block()), voxel.mode())
    }

    /// The solid of `MorkBlock::shape` `shape` that lies as `mode` says.
    const fn lying(shape: u8, mode: RampMode) -> Option<Self> {
        match (shape, mode) {
            (MORK_SHAPE_SLANT, RampMode::Faced(uphill)) => Some(Self::Slant(uphill)),
            (MORK_SHAPE_PANEL, RampMode::Faced(backing)) => Some(Self::Panel(backing)),
            (MORK_SHAPE_POST, RampMode::Off) => Some(Self::Post),
            _ => None,
        }
    }

    /// The shape as the ground's marks keep it: 1 to 4 a slant, 5 to 8 a panel, 9 a post. 0 is no shape.
    pub const fn code(self) -> u8 {
        match self {
            Self::Slant(uphill) => 1 + uphill.turns(),
            Self::Panel(backing) => 5 + backing.turns(),
            Self::Post => 9,
        }
    }

    pub const fn of_code(code: u8) -> Option<Self> {
        match code {
            1..=4 => match Facing::of_turns(code - 1) {
                Some(uphill) => Some(Self::Slant(uphill)),
                None => None,
            },
            5..=8 => match Facing::of_turns(code - 5) {
                Some(backing) => Some(Self::Panel(backing)),
                None => None,
            },
            9 => Some(Self::Post),
            _ => None,
        }
    }

    /// The thin box of a post or a panel in its voxel, its low and its high corner in `PARTS` of the voxel's edge; none
    /// for a slant.
    pub const fn thin(self) -> Option<[[i32; 3]; 2]> {
        let (mut low, mut high) = ([0; 3], [PARTS; 3]);
        match self {
            Self::Slant(_) => return None,
            Self::Post => {
                [low[0], high[0]] = POST_ACROSS;
                [low[2], high[2]] = POST_ACROSS;
            }
            Self::Panel(backing) => {
                let (axis, positive) = backing.direction();
                if positive {
                    low[axis] = PARTS - PANEL_THICK;
                } else {
                    high[axis] = PANEL_THICK;
                }
            }
        }
        Some([low, high])
    }

    /// Every shape, every way it can lie.
    pub fn all() -> impl Iterator<Item = Self> {
        (1..1 << Self::CODE_BITS).filter_map(Self::of_code)
    }
}

/// A voxel's `MorkBlock::shape` and its mode's bits in one byte, read only where the shape is asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackedShape(u8);

const SHAPE_BITS: u32 = 3;
const _: () = assert!(MORK_SHAPE_PANEL < 1 << SHAPE_BITS, "every shape leaves the mode its five bits");

/// cbindgen:ignore
impl PackedShape {
    pub const CUBE: Self = Self(MORK_SHAPE_CUBE);

    /// The shape of a block whose `MorkBlock::shape` is `shape`, in the stored word `word`.
    pub const fn new(shape: u8, word: u16) -> Self {
        Self(shape | Voxel::code_of(word) << SHAPE_BITS)
    }

    const fn shape(self) -> u8 {
        self.0 & ((1 << SHAPE_BITS) - 1)
    }

    /// The facing of the ladder it is, if it is one.
    pub const fn ladder(self) -> Option<Facing> {
        Facing::of_shape(self.shape())
    }

    /// The solid it is, as `SolidShape::of` has it.
    pub const fn solid(self) -> Option<SolidShape> {
        match RampMode::of_code(self.0 >> SHAPE_BITS) {
            // Most voxels are cubes, whose mode is nobody's concern here.
            Some(mode) if self.shape() >= MORK_SHAPE_SLANT => SolidShape::lying(self.shape(), mode),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::block::MORK_BLOCK_KINDS;
    use super::*;

    /// Every shape in every mode, by the byte and by the word.
    #[test]
    fn a_packed_shape_is_the_one_its_word_says() {
        let mut table = MorkBlockTable { kinds: 8, ..MorkBlockTable::default() };
        const { assert!(MORK_BLOCK_KINDS > 8) };
        for shape in 0..=MORK_SHAPE_PANEL {
            table.blocks[usize::from(shape)].shape = shape;
        }
        let mut solids = 0;
        for word in (0..1u16 << 5).flat_map(|code| (0..8).map(move |block| code << 11 | block)) {
            let Some(voxel) = Voxel::from_bits(word) else { continue };
            let packed = PackedShape::new(table.shape(voxel.block()), word);
            assert_eq!(packed.solid(), SolidShape::of(voxel, &table), "{voxel:?}");
            assert_eq!(packed.ladder(), Facing::of_shape(table.shape(voxel.block())), "{voxel:?}");
            solids += usize::from(packed.solid().is_some());
        }
        assert_eq!(solids, 9);
    }

    #[test]
    fn every_shape_has_a_code_of_its_own_and_reads_back() {
        let codes: Vec<u8> = SolidShape::all().map(SolidShape::code).collect();
        assert_eq!(codes, (1..=9).collect::<Vec<u8>>());
        for code in [0, 10, 15, u8::MAX] {
            assert_eq!(SolidShape::of_code(code), None, "code {code}");
        }
    }
}
