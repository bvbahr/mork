//! The cells a body's step reads, gathered once: a step makes many sweeps over the same few cells, and the store is
//! asked for each chunk once. What lies outside what was gathered, or in a chunk that is not held, counts as solid,
//! and is told apart from the ground.

use super::chunk::ChunkGround;
use super::depth::{Shape, filled, meeting};
use super::sweep::{Face, Limit};
use super::{Aabb, CELL, CHUNK_CELLS, Ground, VOXEL};
use crate::world::ChunkPos;

/// The most cells a box may take. A walking body's reach of 3 by 5 by 3 fits.
pub const MOST_CELLS: usize = 64;
/// The cap on a tick's sweeps, a look counted as one: the smallest round number ordinary ground does not reach.
pub(super) const CAP: u32 = 384;

const CELL_SPAN: i32 = CELL / VOXEL;
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "a handful of cells")]
const CHUNK_SPAN: i32 = CHUNK_CELLS as i32;

/// The bits of a cell's voxels from `first` to `last` along every axis, numbered as `dug` and `whole` have them.
#[inline]
fn voxels(first: [i32; 3], last: [i32; 3]) -> u64 {
    let run = |from: i32, to: i32| (u64::MAX >> (63 - to)) & (u64::MAX << from);
    let along_x = run(first[0], last[0]);
    let rows = run(4 * first[2], 4 * last[2] + 3) & 0x1111;
    let layers = run(16 * first[1], 16 * last[1] + 15) & 0x0001_0001_0001_0001;
    along_x * rows * layers
}

/// Whether every cell of the box asked for came from a chunk that is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gathered {
    Whole,
    Partly,
}

/// The box takes more cells than may be gathered. Nothing is held then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooLarge;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    Unread,
    Open,
    Solid,
    Mixed,
}

#[derive(Clone, Copy, Default)]
struct Cell {
    dug: u64,
    whole: u64,
    shape: Shape,
    kind: Kind,
}

/// A convex piece of what is solid, or for the field, a box in which the depth says what is solid.
pub(super) enum Piece<'a> {
    /// A box that is solid throughout.
    Block { low: [i32; 3], high: [i32; 3], face: Face },
    /// Natural ground. `clip` is the part of the asked region within `of`, the voxel or the cell that the ground is
    /// cut to; both are from `base`, the cell's low corner. `asks` has the tetrahedra in which the ground may share
    /// volume with `clip`, a bit each.
    Field { base: [i32; 3], shape: &'a Shape, clip: Aabb, of: Aabb, asks: u32 },
}

pub struct Cells {
    pub(super) limit: Limit,
    /// The first cell, in cells from the low corner of the chunk the places are measured from.
    low: [i32; 3],
    size: [i32; 3],
    held: [Cell; MOST_CELLS],
    /// What may be read of the ground: past it everything is solid to a sweep, gathered or not.
    pub(super) within: Aabb,
    /// How often a sweep or an overlap asked past it.
    pub(super) outside: core::cell::Cell<u32>,
    /// Sweeps and looks made since the last step or question began.
    pub(super) sweeps: core::cell::Cell<u32>,
    /// The cap on a tick's sweeps; tests may lift it to ask what happens without it.
    pub(super) cap: u32,
}

impl Cells {
    /// With nothing gathered. `limit` says which facets a sweep tells of first.
    #[must_use]
    pub fn new(limit: Limit) -> Self {
        let within = Aabb { low: [0; 3], high: [0; 3] };
        let outside = core::cell::Cell::new(0);
        let sweeps = core::cell::Cell::new(0);
        Self {
            limit,
            low: [0; 3],
            size: [0; 3],
            held: [Cell::default(); MOST_CELLS],
            within,
            outside,
            sweeps,
            cap: CAP,
        }
    }

    /// Lets nothing past `bounds`, which lie within what was gathered, be read until the next gathering.
    pub(super) fn confine(&mut self, bounds: Aabb) {
        self.within = bounds;
    }

    /// How many sweeps and overlaps asked past what may be read, ever: a step that does has declared too short a
    /// reach.
    #[must_use]
    pub fn outside(&self) -> u32 {
        self.outside.get()
    }

    /// How many sweeps the last step or question made, a look counted as one.
    #[must_use]
    pub fn sweeps(&self) -> u32 {
        self.sweeps.get()
    }

    #[cfg(test)]
    pub(super) fn set_cap(&mut self, cap: u32) {
        self.cap = cap;
    }

    /// Gathers the cells that `bounds`, measured from chunk `origin`, takes a part of.
    ///
    /// # Errors
    ///
    /// `TooLarge` where they are more than `MOST_CELLS`.
    pub fn gather(&mut self, ground: &impl Ground, origin: ChunkPos, bounds: &Aabb) -> Result<Gathered, TooLarge> {
        self.size = [0; 3];
        self.within = Aabb { low: [0; 3], high: [0; 3] };
        let low = bounds.low.map(|c| c.div_euclid(CELL));
        let high = bounds.high.map(|c| (c - 1).div_euclid(CELL));
        let mut size = [0; 3];
        let mut count = 1_i64;
        for i in 0..3 {
            size[i] = (high[i] - low[i] + 1).max(0);
            count = count.saturating_mul(i64::from(size[i]));
        }
        if count > i64::try_from(MOST_CELLS).expect("a few") {
            return Err(TooLarge);
        }
        (self.low, self.size) = (low, size);
        self.within = self.extent();
        let mut whole = Gathered::Whole;
        // A chunk at a time, so that the store is asked for each once.
        let chunks = |i: usize| low[i].div_euclid(CHUNK_SPAN)..=high[i].div_euclid(CHUNK_SPAN);
        for cy in chunks(1) {
            for cz in chunks(2) {
                for cx in chunks(0) {
                    let held = ground.chunk(ChunkPos::new(origin.x + cx, origin.y + cy, origin.z + cz));
                    if held.is_none() {
                        whole = Gathered::Partly;
                    }
                    self.copy([cx, cy, cz].map(|c| c * CHUNK_SPAN), held);
                }
            }
        }
        Ok(whole)
    }

    /// Takes over the gathered cells of the chunk whose first cell is `first`.
    fn copy(&mut self, first: [i32; 3], held: Option<&ChunkGround>) {
        let from: [i32; 3] = std::array::from_fn(|i| self.low[i].max(first[i]));
        let to: [i32; 3] = std::array::from_fn(|i| (self.low[i] + self.size[i]).min(first[i] + CHUNK_SPAN));
        for y in from[1]..to[1] {
            for z in from[2]..to[2] {
                for x in from[0]..to[0] {
                    let slot = self.slot([x, y, z]);
                    let cell = &mut self.held[slot];
                    let Some(chunk) = held else {
                        *cell = Cell::default();
                        continue;
                    };
                    #[allow(clippy::cast_sign_loss, reason = "within the chunk")]
                    let [x, y, z] = [x - first[0], y - first[1], z - first[2]].map(|c| c as usize);
                    let n = x + CHUNK_CELLS * (z + CHUNK_CELLS * y);
                    (cell.dug, cell.whole) = (chunk.dug[n], chunk.whole[n]);
                    cell.kind = if chunk.solid >> n & 1 != 0 {
                        Kind::Solid
                    } else if chunk.open >> n & 1 != 0 {
                        Kind::Open
                    } else {
                        cell.shape = Shape::of(&chunk.cell(n));
                        Kind::Mixed
                    };
                }
            }
        }
    }

    #[inline]
    fn slot(&self, cell: [i32; 3]) -> usize {
        let [x, y, z] = std::array::from_fn(|i| cell[i] - self.low[i]);
        #[allow(clippy::cast_sign_loss, reason = "a gathered cell")]
        let slot = (x + self.size[0] * (y + self.size[1] * z)) as usize;
        slot
    }

    /// The space the gathered cells fill.
    pub(super) fn extent(&self) -> Aabb {
        Aabb { low: self.low.map(|c| c * CELL), high: std::array::from_fn(|i| (self.low[i] + self.size[i]) * CELL) }
    }

    /// Calls `f` with every piece that `region` may share volume with. The region lies within the gathered space.
    #[inline]
    pub(super) fn each_piece<'a>(&'a self, region: &Aabb, mut f: impl FnMut(Piece<'a>)) {
        if (0..3).any(|i| region.high[i] <= region.low[i]) {
            return;
        }
        let low = region.low.map(|c| c.div_euclid(CELL));
        let high = region.high.map(|c| (c - 1).div_euclid(CELL));
        for z in low[2]..=high[2] {
            for y in low[1]..=high[1] {
                for x in low[0]..=high[0] {
                    self.cell_pieces([x, y, z], region, &mut f);
                }
            }
        }
    }

    #[inline]
    fn cell_pieces<'a>(&'a self, at: [i32; 3], region: &Aabb, f: &mut impl FnMut(Piece<'a>)) {
        let cell = &self.held[self.slot(at)];
        let marked = cell.dug | cell.whole != 0;
        if cell.kind == Kind::Open && !marked {
            return;
        }
        let base = at.map(|c| c * CELL);
        let block = |low: [i32; 3], edge: i32, face: Face| Piece::Block { low, high: low.map(|c| c + edge), face };
        if cell.kind == Kind::Unread {
            f(block(base, CELL, Face::Unread));
            return;
        }
        let clip = Aabb {
            low: std::array::from_fn(|i| (region.low[i] - base[i]).max(0)),
            high: std::array::from_fn(|i| (region.high[i] - base[i]).min(CELL)),
        };
        if !marked {
            if cell.kind == Kind::Solid {
                // Natural ground met from outside of it: something was dug away in front of it.
                f(block(base, CELL, Face::Cut));
            } else {
                let asks = meeting(&clip) & cell.shape.holds;
                f(Piece::Field { base, shape: &cell.shape, clip, of: Aabb { low: [0; 3], high: [CELL; 3] }, asks });
            }
            return;
        }
        Self::voxel_pieces(cell, at, clip, f);
    }

    /// The pieces of a cell with voxels marked in it, voxel by voxel. Kept apart, as among the code for the other cells
    /// it slows them.
    #[inline(never)]
    fn voxel_pieces<'a>(cell: &'a Cell, at: [i32; 3], clip: Aabb, f: &mut impl FnMut(Piece<'a>)) {
        let base = at.map(|c| c * CELL);
        let block = |low: [i32; 3], edge: i32, face: Face| Piece::Block { low, high: low.map(|c| c + edge), face };
        let first = clip.low.map(|c| c / VOXEL);
        let last = clip.high.map(|c| (c - 1) / VOXEL);
        let touched = voxels(first, last);
        let natural = if cell.kind == Kind::Open { 0 } else { !(cell.dug | cell.whole) & touched };
        // The natural ground of the voxels is part of the whole cell's, which is asked once, for all of them.
        let filling = if cell.kind == Kind::Mixed && natural != 0 { filled(&cell.shape, &clip) } else { 0 };
        let mut left = cell.whole & touched;
        if cell.kind == Kind::Solid || filling != 0 {
            left |= natural;
        }
        if left == 0 {
            return;
        }
        for k in first[2]..=last[2] {
            for j in first[1]..=last[1] {
                for i in first[0]..=last[0] {
                    let bit = i + CELL_SPAN * (k + CELL_SPAN * j);
                    if left >> bit & 1 == 0 {
                        continue;
                    }
                    let from = [i, j, k].map(|c| c * VOXEL);
                    let corner: [i32; 3] = std::array::from_fn(|a| base[a] + from[a]);
                    if cell.whole >> bit & 1 != 0 {
                        let voxel = [at[0] * CELL_SPAN + i, at[1] * CELL_SPAN + j, at[2] * CELL_SPAN + k];
                        f(block(corner, VOXEL, Face::Cube(voxel)));
                    } else if cell.kind == Kind::Solid {
                        f(block(corner, VOXEL, Face::Cut));
                    } else {
                        let of = Aabb { low: from, high: from.map(|c| c + VOXEL) };
                        let clip = Aabb {
                            low: std::array::from_fn(|a| clip.low[a].max(of.low[a])),
                            high: std::array::from_fn(|a| clip.high[a].min(of.high[a])),
                        };
                        let asks = filling & meeting(&clip);
                        if asks != 0 {
                            f(Piece::Field { base, shape: &cell.shape, clip, of, asks });
                        }
                    }
                }
            }
        }
    }
}
