//! The form a building's trim has in a page (`buildings::trim`): a triangle of its own, in the 128 bits of a quad.
//!
//! The first three words hold a corner each, 9 bits an axis in 64ths of a voxel from 4 voxels under the least corner
//! of the voxel that draws it, and in their high five bits together that voxel's place in its chunk, 4 bits an axis,
//! and the tone. The fourth holds the colour, the light, whether the triangle shows its voxel's cracks, how far off
//! it is drawn, and the voxel that distance is told from, 4 bits an axis from 8 voxels under its own. The client's vertex stage reads the same bits (`client/src/terrain.c`, `TERRAIN_VS_TRIM`).

use super::Quad;

const COORD_BITS: u32 = 9;
const SPARE_SHIFT: u32 = 3 * COORD_BITS;
const SPARE_BITS: u32 = u32::BITS - SPARE_SHIFT;
const CELL_BITS: u32 = 4;
const TONE_SHIFT: u32 = 3 * CELL_BITS;
const LIGHT_SHIFT: u32 = 6;
const CRACKED: u32 = 1 << 14;
const REACH_SHIFT: u32 = 15;
const REACH_BITS: u32 = 3;
const CENTRE_SHIFT: u32 = REACH_SHIFT + REACH_BITS;
/// How many voxels under its own a triangle's `centre` may lie, and one more than it may lie over.
pub const CENTRE_REACH: i32 = 8;
/// How many colours trim may name.
pub const TRIM_COLOURS: usize = 1 << LIGHT_SHIFT;

const _: () = assert!(TONE_SHIFT + 3 == 3 * SPARE_BITS, "the corners' words hold the voxel and the tone");
const _: () = assert!(crate::world::coords::EDGE == 1 << CELL_BITS);

/// How far off a triangle is drawn: as far as its narrow side is about a pixel and a half wide in a picture of 720
/// lines over 70 degrees, where a side of a metre is 514 pixels a metre off. What is narrower comes and goes from one
/// row of pixels to the next, and crawls as one walks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// As far as trim is drawn at all.
    All,
    /// A slate's lip and sides, 4 cm, with more slate under them.
    Edge,
    /// Window bars, the edges of boards and what shows of a board over the roof behind it, 6 to 7 cm.
    Fine,
    /// Window frames and sills, 10 to 13 cm.
    Small,
    /// Lintels and gutters, over 20 cm, and the slates' lip over a gutter.
    Wide,
    /// Only from where `Fine` ends: what stands for the pieces drawn up to there.
    PastFine,
}

impl Reach {
    const EVERY: [Self; 6] = [Self::All, Self::Edge, Self::Fine, Self::Small, Self::Wide, Self::PastFine];
}

/// The distances of the reaches from `Edge` to `Wide`, in metres.
pub const TRIM_REACH_METRES: [u32; 4] = [15, 24, 40, 80];

/// One triangle of trim, its corners counter-clockwise as it is seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrimTriangle {
    /// From 4 voxels under the least corner of `cell`, in 64ths of a voxel, below 512.
    pub corners: [[u16; 3]; 3],
    pub cell: [u8; 3],
    pub colour: u8,
    /// Of eight steps, from the darkest.
    pub tone: u8,
    /// The sky's level in the high half and the blocks' in the low.
    pub light: u8,
    /// Whether it lies on its voxel's face and shows its cracks.
    pub is_cracked: bool,
    pub reach: Reach,
    /// The voxel its distance is told from, from its own: the middle of what comes and goes as one thing.
    pub centre: [i8; 3],
}

impl TrimTriangle {
    pub fn pack(&self) -> Quad {
        debug_assert!(self.corners.as_flattened().iter().all(|&at| at < 1 << COORD_BITS), "{self:?}");
        debug_assert!(usize::from(self.colour) < TRIM_COLOURS && self.tone < 8, "{self:?}");
        let centre = self.centre.map(|at| i32::from(at) + CENTRE_REACH);
        debug_assert!(centre.iter().all(|at| (0..2 * CENTRE_REACH).contains(at)), "{self:?}");
        let [x, y, z] = self.cell.map(u32::from);
        let spare = x | y << CELL_BITS | z << (2 * CELL_BITS) | u32::from(self.tone) << TONE_SHIFT;
        let word = |n: usize| {
            let [x, y, z] = self.corners[n].map(u32::from);
            let part = spare >> (SPARE_BITS * n as u32) & ((1 << SPARE_BITS) - 1);
            x | y << COORD_BITS | z << (2 * COORD_BITS) | part << SPARE_SHIFT
        };
        let cracked = if self.is_cracked { CRACKED } else { 0 };
        let last = u32::from(self.colour) | u32::from(self.light) << LIGHT_SHIFT | cracked;
        let centre = centre.into_iter().rev().fold(0, |bits, at| bits << CELL_BITS | at.unsigned_abs());
        Quad([word(0), word(1), word(2), last | (self.reach as u32) << REACH_SHIFT | centre << CENTRE_SHIFT])
    }

    pub fn unpack(Quad([a, b, c, rest]): Quad) -> Self {
        let coord = |word: u32, axis: u32| (word >> (axis * COORD_BITS) & ((1 << COORD_BITS) - 1)) as u16;
        let spare = a >> SPARE_SHIFT | b >> SPARE_SHIFT << SPARE_BITS | c >> SPARE_SHIFT << (2 * SPARE_BITS);
        Self {
            corners: [a, b, c].map(|word| [0, 1, 2].map(|axis| coord(word, axis))),
            cell: [0, 1, 2].map(|axis| (spare >> (axis * CELL_BITS) & ((1 << CELL_BITS) - 1)) as u8),
            colour: (rest & ((1 << LIGHT_SHIFT) - 1)) as u8,
            tone: (spare >> TONE_SHIFT) as u8,
            light: (rest >> LIGHT_SHIFT) as u8,
            is_cracked: rest & CRACKED != 0,
            reach: Reach::EVERY[(rest >> REACH_SHIFT & ((1 << REACH_BITS) - 1)) as usize],
            centre: [0, 1, 2].map(|axis| {
                let at = rest >> (CENTRE_SHIFT + axis * CELL_BITS) & ((1 << CELL_BITS) - 1);
                (at as i32 - CENTRE_REACH) as i8
            }),
        }
    }

    /// Its outward normal, of no set length.
    pub fn normal(&self) -> [i32; 3] {
        let [a, b, c] = self.corners.map(|corner| corner.map(i32::from));
        let (p, q) = ([0, 1, 2].map(|i| b[i] - a[i]), [0, 1, 2].map(|i| c[i] - a[i]));
        [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]]
    }

    /// The faces it is seen from, a bit each (`Quad::facings`).
    pub fn facings(&self) -> u32 {
        super::facings_of(self.normal())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_triangle_read_back_is_the_one_packed() {
        for (n, reach) in (0..).zip(Reach::EVERY) {
            let triangle = TrimTriangle {
                corners: [[0, 511, 1 + n], [256, 300 + n, 511], [511, 0, 77]],
                cell: [15, 0, 9 + n as u8],
                colour: TRIM_COLOURS as u8 - 1,
                tone: 7 - n as u8,
                light: 0xf0 | n as u8,
                is_cracked: n % 2 == 1,
                reach,
                centre: [-8, n as i8, 7],
            };
            assert_eq!(TrimTriangle::unpack(triangle.pack()), triangle);
        }
    }
}
