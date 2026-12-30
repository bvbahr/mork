//! What the ground keeps of a chunk: the depths at the corners of its cells, its borders' among them, so that a cell
//! never waits for a neighbour, and the marks of its voxels. An edit marks voxels and never changes a depth, so the
//! copies of a border's depths cannot drift apart.

use super::depth;
use super::{CELL_VOXELS, CHUNK_CELLS, VOXEL};
use crate::world::shape::SolidShape;

/// The nodes along one side of a chunk (`CHUNK_CELLS + 1 = 5`).
pub const NODES_A_SIDE: usize = CHUNK_CELLS + 1;
/// The depths a chunk keeps: x varies fastest, then z, then y, as the voxels of a chunk do.
pub const NODES: usize = NODES_A_SIDE * NODES_A_SIDE * NODES_A_SIDE;
/// The cells of a chunk, numbered in the same order (`4×4×4 = 64`).
pub const CELLS: usize = CHUNK_CELLS * CHUNK_CELLS * CHUNK_CELLS;

const _: () = assert!(CELLS <= 64 && CELL_VOXELS.pow(3) <= 64, "a bit for each cell and for each voxel of one");
const _: () = assert!((CELL_VOXELS + 1).pow(3) <= 128, "a cell's voxel corners fit a u128");

const CORNERS_A_SIDE: usize = CELL_VOXELS + 1;
/// The 8 corners of voxel `(0, 0, 0)` in a cell's 5×5×5 corner lattice (`px + 5 * (pz + 5 * py)`).
const VOXEL_CORNERS: u128 = 1 | (1 << 1) | (1 << 5) | (1 << 6) | (1 << 25) | (1 << 26) | (1 << 30) | (1 << 31);
/// The five non-top neighbours (`-y`, `-x`, `+x`, `-z`, `+z`), matching [`CellCorners::buried_faces`].
pub const BURIED_NEIGHBOURS: [[isize; 3]; 5] = [[0, -1, 0], [-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1]];
/// The four corners of each face in [`BURIED_NEIGHBOURS`] on voxel `(0, 0, 0)`.
const BURIED_FACES: [u128; 5] = [
    1 | (1 << 1) | (1 << 5) | (1 << 6),          // -y
    1 | (1 << 5) | (1 << 25) | (1 << 30),        // -x
    (1 << 1) | (1 << 6) | (1 << 26) | (1 << 31), // +x
    1 | (1 << 1) | (1 << 25) | (1 << 26),        // -z
    (1 << 5) | (1 << 6) | (1 << 30) | (1 << 31), // +z
];

/// Sign bits (`depth >= 0` and `depth > 0`) at all 125 voxel corners of one `4×4×4` cell, computed
/// once per mixed cell when building a beam's opacity box.
#[derive(Clone, Copy, Debug)]
pub struct CellCorners {
    ge0: u128,
    gt0: u128,
}

impl CellCorners {
    /// Whether natural ground fills all of voxel `sub` (`0..CELL_VOXELS` on each axis).
    #[must_use]
    pub const fn wholly_ground(&self, sub: [usize; 3]) -> bool {
        let shift = sub[0] + CORNERS_A_SIDE * (sub[2] + CORNERS_A_SIDE * sub[1]);
        ((self.ge0 >> shift) & VOXEL_CORNERS) == VOXEL_CORNERS && ((self.gt0 >> shift) & VOXEL_CORNERS) != 0
    }

    /// Bitmask over [`BURIED_NEIGHBOURS`] of the non-top faces of voxel `sub` whose four corners
    /// all have `depth >= 0` (the face lies wholly underground).
    #[must_use]
    pub fn buried_faces(&self, sub: [usize; 3]) -> u8 {
        let shift = sub[0] + CORNERS_A_SIDE * (sub[2] + CORNERS_A_SIDE * sub[1]);
        let bits = self.ge0 >> shift;
        let mut mask = 0_u8;
        for (face, &corners) in BURIED_FACES.iter().enumerate() {
            if (bits & corners) == corners {
                mask |= 1_u8 << face;
            }
        }
        mask
    }
}

/// What a voxel is instead of what the ground's depth makes of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Nothing,
    Whole,
    /// A solid that does not fill the voxel. The rest of the voxel is open, whatever the depth.
    Shaped(SolidShape),
}

impl Mark {
    /// Whether a solid block stands in the voxel, of whatever shape.
    #[must_use]
    pub const fn is_built(self) -> bool {
        matches!(self, Self::Whole | Self::Shaped(_))
    }
}

/// The shapes of a cell's voxels: bit `n` of every voxel's code (`SolidShape::code`) in word `n`.
pub(super) type Shapes = [u64; SolidShape::CODE_BITS as usize];

/// The shape of the voxel numbered `bit` in its cell, if it has one.
#[inline]
pub(super) fn shape_in(shapes: &Shapes, bit: usize) -> Option<SolidShape> {
    let code = shapes.iter().enumerate().fold(0, |code, (n, word)| code | ((word >> bit & 1) as u8) << n);
    SolidShape::of_code(code)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkGround {
    nodes: [i16; NODES],
    /// The voxels marked in each cell, a bit each, x fastest.
    pub(super) dug: [u64; CELLS],
    /// Those a solid block stands in, a shaped one too: a shape is only where this has its bit.
    pub(super) whole: [u64; CELLS],
    pub(super) shapes: [Shapes; CELLS],
    /// The cells with a shape in them, a bit each, so that the others' `shapes` need not be read.
    pub(super) shaped: u64,
    /// The cells whose depths say they are all ground, and all open, a bit each.
    pub(super) solid: u64,
    pub(super) open: u64,
}

/// The number of a voxel within its cell and that cell's within the chunk.
fn places([x, y, z]: [usize; 3]) -> (usize, usize) {
    let number = |x: usize, y: usize, z: usize, side: usize| x + side * (z + side * y);
    let cell = number(x / CELL_VOXELS, y / CELL_VOXELS, z / CELL_VOXELS, CHUNK_CELLS);
    (cell, number(x % CELL_VOXELS, y % CELL_VOXELS, z % CELL_VOXELS, CELL_VOXELS))
}

impl ChunkGround {
    #[must_use]
    pub fn new(nodes: [i16; NODES]) -> Self {
        let mut out = Self {
            nodes,
            dug: [0; CELLS],
            whole: [0; CELLS],
            shapes: [Shapes::default(); CELLS],
            shaped: 0,
            solid: 0,
            open: 0,
        };
        for cell in 0..CELLS {
            let depths = out.cell(cell);
            out.solid |= u64::from(depths.iter().all(|&d| d > 0)) << cell;
            out.open |= u64::from(depths.iter().all(|&d| d <= 0)) << cell;
        }
        out
    }

    /// Marks the voxel, at its place within the chunk, or takes its mark away.
    pub fn set_mark(&mut self, voxel: [usize; 3], mark: Option<Mark>) {
        let (cell, bit) = places(voxel);
        self.dug[cell] &= !(1 << bit);
        self.whole[cell] &= !(1 << bit);
        self.shapes[cell].iter_mut().for_each(|word| *word &= !(1 << bit));
        match mark {
            Some(Mark::Nothing) => self.dug[cell] |= 1 << bit,
            Some(Mark::Whole) => self.whole[cell] |= 1 << bit,
            Some(Mark::Shaped(shape)) => {
                self.whole[cell] |= 1 << bit;
                for (n, word) in self.shapes[cell].iter_mut().enumerate() {
                    *word |= u64::from(shape.code() >> n & 1) << bit;
                }
            }
            None => {}
        }
        self.shaped &= !(1 << cell);
        self.shaped |= u64::from(self.shapes[cell] != Shapes::default()) << cell;
    }

    /// The voxel's mark, at its place within the chunk.
    #[must_use]
    pub fn mark(&self, voxel: [usize; 3]) -> Option<Mark> {
        let (cell, bit) = places(voxel);
        if self.dug[cell] >> bit & 1 != 0 {
            Some(Mark::Nothing)
        } else {
            (self.whole[cell] >> bit & 1 != 0)
                .then(|| shape_in(&self.shapes[cell], bit).map_or(Mark::Whole, Mark::Shaped))
        }
    }

    /// Whether every place of the cell is under ground, or none is, where its corners say so: the depth at a place lies
    /// between those at the corners.
    #[inline]
    fn all_one(&self, cell: usize) -> Option<bool> {
        let solid = self.solid >> cell & 1 != 0;
        (solid || self.open >> cell & 1 != 0).then_some(solid)
    }

    /// Whether the depth fills the voxel's middle, whatever its mark.
    #[must_use]
    pub fn filled(&self, voxel: [usize; 3]) -> bool {
        let (cell, _) = places(voxel);
        if let Some(solid) = self.all_one(cell) {
            return solid;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "within a cell")]
        let middle = voxel.map(|c| (c % CELL_VOXELS) as i32 * VOXEL + VOXEL / 2);
        depth::at(&self.cell(cell).map(i32::from), middle) > 0
    }

    /// Whether any point of the voxel's cube has natural depth above zero, whatever its mark.
    /// The field is piecewise linear on tetrahedra whose planes meet unit voxel cubes only at
    /// voxel corners, so the maximum over the cube lies at one of its 8 corners.
    #[must_use]
    pub fn holds_ground(&self, voxel: [usize; 3]) -> bool {
        let (cell, _) = places(voxel);
        if let Some(solid) = self.all_one(cell) {
            return solid;
        }
        let depths = self.cell(cell).map(i32::from);
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "within a cell")]
        let base = voxel.map(|c| (c % CELL_VOXELS) as i32);
        (0..8).any(|k| {
            let corner = [0, 1, 2].map(|axis| (base[axis] + (k >> axis & 1)) * VOXEL);
            depth::at(&depths, corner) > 0
        })
    }

    /// How far natural ground reaches into `voxel`'s cube toward its side `toward` (a unit way along one
    /// axis), from the side opposite, whatever its mark: from 0 to 1 voxel. Where more than one plane
    /// bounds the ground there it may be said to reach farther than it does, never less far.
    #[must_use]
    pub fn reach_into(&self, voxel: [usize; 3], toward: [i32; 3]) -> f32 {
        let (cell, _) = places(voxel);
        if let Some(solid) = self.all_one(cell) {
            return if solid { 1.0 } else { 0.0 };
        }
        let depths = self.cell(cell).map(i32::from);
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "within a cell")]
        let base = voxel.map(|c| (c % CELL_VOXELS) as i32);
        // The greatest depths at the corners of the side opposite, and of the side `toward`.
        let (mut from, mut to) = (i64::MIN, i64::MIN);
        for k in 0..8 {
            let high = [0, 1, 2].map(|axis| k >> axis & 1);
            let depth = depth::at(&depths, [0, 1, 2].map(|axis| (base[axis] + high[axis]) * VOXEL));
            let greatest = if (0..3).any(|axis| toward[axis] == 2 * high[axis] - 1) { &mut to } else { &mut from };
            *greatest = depth.max(*greatest);
        }
        #[allow(clippy::cast_precision_loss, reason = "a share of two depths, for the eye")]
        match (from > 0, to > 0) {
            (_, true) => 1.0,
            (false, false) => 0.0,
            (true, false) => from as f32 / (from - to) as f32,
        }
    }

    /// Whether natural ground enters `voxel`'s cube (`holds_ground`) though its middle is open
    /// (`!filled`), regardless of mark.
    #[must_use]
    pub fn sliver(&self, voxel: [usize; 3]) -> bool {
        !self.filled(voxel) && self.holds_ground(voxel)
    }

    /// Whether natural ground fills all of `voxel`'s cube (`depth >= 0` at all 8 corners and
    /// `depth > 0` at least once), whatever its mark. The field is piecewise linear on tetrahedra
    /// whose planes meet unit voxel cubes only at voxel corners, so both extremes over the cube
    /// lie at its 8 corners.
    #[must_use]
    pub fn wholly_ground(&self, voxel: [usize; 3]) -> bool {
        let (cell, _) = places(voxel);
        if let Some(solid) = self.all_one(cell) {
            return solid;
        }
        let depths = self.cell(cell).map(i32::from);
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "within a cell")]
        let base = voxel.map(|c| (c % CELL_VOXELS) as i32);
        let mut any_pos = false;
        for k in 0..8 {
            let corner = [0, 1, 2].map(|axis| (base[axis] + (k >> axis & 1)) * VOXEL);
            let d = depth::at(&depths, corner);
            if d < 0 {
                return false;
            }
            any_pos |= d > 0;
        }
        any_pos
    }

    /// Sign bits (`depth >= 0` and `depth > 0`) at all 125 voxel corners of `cell` (`0..CELLS`).
    #[must_use]
    pub fn cell_corners(&self, cell: usize) -> CellCorners {
        if self.solid >> cell & 1 != 0 {
            return CellCorners { ge0: u128::MAX, gt0: u128::MAX };
        }
        let shape = depth::Shape::of(&self.cell(cell));
        let (mut ge0, mut gt0) = (0_u128, 0_u128);
        for py in 0..=CELL_VOXELS {
            for pz in 0..=CELL_VOXELS {
                for px in 0..=CELL_VOXELS {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "0..=4")]
                    let place = [px as i32 * VOXEL, py as i32 * VOXEL, pz as i32 * VOXEL];
                    let d = depth::of(&shape, place);
                    let bit = 1_u128 << (px + CORNERS_A_SIDE * (pz + CORNERS_A_SIDE * py));
                    if d >= 0 {
                        ge0 |= bit;
                        if d > 0 {
                            gt0 |= bit;
                        }
                    }
                }
            }
        }
        CellCorners { ge0, gt0 }
    }

    /// All `NODES` (125) corner depths in `Q`ths of a voxel, `x` fastest, then `z`, then `y`.
    #[must_use]
    pub const fn nodes(&self) -> &[i16; NODES] {
        &self.nodes
    }

    /// The depths at `cell`'s 8 corners (`cell` in `0..CELLS`): bit 0 is x, bit 1 y, bit 2 z.
    #[must_use]
    pub fn cell_depths(&self, cell: usize) -> [i16; 8] {
        self.cell(cell)
    }

    /// The natural depth (times `CELL`) at `place` (in movement units `0..=CELL` from `cell`'s low
    /// corner) inside `cell` (`0..CELLS`). Above 0 is inside ground.
    #[must_use]
    pub fn depth_at(&self, cell: usize, place: [i32; 3]) -> i64 {
        depth::at(&self.cell(cell).map(i32::from), place)
    }

    /// Bitmask of voxels in `cell` (`0..CELLS`) marked `Mark::Nothing`, bit `lx + 4*(lz + 4*ly)`.
    #[must_use]
    pub const fn dug_mask(&self, cell: usize) -> u64 {
        self.dug[cell]
    }

    /// Bitmask of voxels in `cell` (`0..CELLS`) with a solid block in them (`Mark::is_built`), bit `lx + 4*(lz + 4*ly)`.
    #[must_use]
    pub const fn whole_mask(&self, cell: usize) -> u64 {
        self.whole[cell]
    }

    /// Bitmask of cells (`0..CELLS`) whose 8 corners all have natural depth above zero.
    #[must_use]
    pub const fn solid_cells(&self) -> u64 {
        self.solid
    }

    /// Bitmask of cells (`0..CELLS`) whose 8 corners all have natural depth at or below zero.
    #[must_use]
    pub const fn open_cells(&self) -> u64 {
        self.open
    }

    /// The depths at a cell's corners: bit 0 of a corner's number is x, bit 1 y, bit 2 z.
    pub(super) fn cell(&self, cell: usize) -> [i16; 8] {
        let (x, z, y) = (cell % CHUNK_CELLS, cell / CHUNK_CELLS % CHUNK_CELLS, cell / CHUNK_CELLS / CHUNK_CELLS);
        let low = x + NODES_A_SIDE * (z + NODES_A_SIDE * y);
        let (up, along) = (NODES_A_SIDE * NODES_A_SIDE, NODES_A_SIDE);
        [0, 1, up, up + 1, along, along + 1, along + up, along + up + 1].map(|step| self.nodes[low + step])
    }
}
