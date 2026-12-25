//! What the ground keeps of a chunk: the depths at the corners of its cells, its borders' among them, so that a cell
//! never waits for a neighbour, and the marks of its voxels. An edit marks voxels and never changes a depth, so the
//! copies of a border's depths cannot drift apart.

use super::depth;
use super::{CELL_VOXELS, CHUNK_CELLS, VOXEL};

/// The nodes along one side of a chunk (`CHUNK_CELLS + 1 = 5`).
pub const NODES_A_SIDE: usize = CHUNK_CELLS + 1;
/// The depths a chunk keeps: x varies fastest, then z, then y, as the voxels of a chunk do.
pub const NODES: usize = NODES_A_SIDE * NODES_A_SIDE * NODES_A_SIDE;
/// The cells of a chunk, numbered in the same order (`4×4×4 = 64`).
pub const CELLS: usize = CHUNK_CELLS * CHUNK_CELLS * CHUNK_CELLS;

const _: () = assert!(CELLS <= 64 && CELL_VOXELS.pow(3) <= 64, "a bit for each cell and for each voxel of one");

/// What a voxel is instead of what the ground's depth makes of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Nothing,
    Whole,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkGround {
    nodes: [i16; NODES],
    /// The voxels marked in each cell, a bit each, x fastest.
    pub(super) dug: [u64; CELLS],
    pub(super) whole: [u64; CELLS],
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
        let mut out = Self { nodes, dug: [0; CELLS], whole: [0; CELLS], solid: 0, open: 0 };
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
        match mark {
            Some(Mark::Nothing) => self.dug[cell] |= 1 << bit,
            Some(Mark::Whole) => self.whole[cell] |= 1 << bit,
            None => {}
        }
    }

    /// The voxel's mark, at its place within the chunk.
    #[must_use]
    pub fn mark(&self, voxel: [usize; 3]) -> Option<Mark> {
        let (cell, bit) = places(voxel);
        if self.dug[cell] >> bit & 1 != 0 {
            Some(Mark::Nothing)
        } else {
            (self.whole[cell] >> bit & 1 != 0).then_some(Mark::Whole)
        }
    }

    /// Whether the depth fills the voxel's middle, whatever its mark.
    #[must_use]
    pub fn filled(&self, voxel: [usize; 3]) -> bool {
        let (cell, _) = places(voxel);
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
        let depths = self.cell(cell).map(i32::from);
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "within a cell")]
        let base = voxel.map(|c| (c % CELL_VOXELS) as i32);
        (0..8).any(|k| {
            let corner = [0, 1, 2].map(|axis| (base[axis] + (k >> axis & 1)) * VOXEL);
            depth::at(&depths, corner) > 0
        })
    }

    /// Whether natural ground enters `voxel`'s cube (`holds_ground`) though its middle is open
    /// (`!filled`), regardless of mark.
    #[must_use]
    pub fn sliver(&self, voxel: [usize; 3]) -> bool {
        !self.filled(voxel) && self.holds_ground(voxel)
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

    /// Bitmask of voxels in `cell` (`0..CELLS`) marked `Mark::Whole`, bit `lx + 4*(lz + 4*ly)`.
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
