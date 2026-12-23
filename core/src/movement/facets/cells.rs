//! The cells a body's step reads, gathered once: a step makes many sweeps over the same few cells, and the store is
//! asked for each chunk once. What lies outside what was gathered, or in a chunk that is not held, counts as solid,
//! and is told apart from the ground.

use super::chunk::ChunkGround;
use super::depth::{filled, meeting};
use super::sweep::{Face, Limit};
use super::{Aabb, CELL, CHUNK_CELLS, Ground, VOXEL};
use crate::world::ChunkPos;

/// The most cells a box may take. A walking body's reach of 3 by 5 by 3 fits.
pub const MOST_CELLS: usize = 64;

const CELL_SPAN: i32 = CELL / VOXEL;
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "a handful of cells")]
const CHUNK_SPAN: i32 = CHUNK_CELLS as i32;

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
    nodes: [i16; 8],
    kind: Kind,
}

/// A convex piece of what is solid, or for the field, a box in which the depth says what is solid.
pub(super) enum Piece {
    /// A box that is solid throughout.
    Block { low: [i32; 3], high: [i32; 3], face: Face },
    /// Natural ground. `clip` is the part of the asked region within `of`, the voxel or the cell that the ground is
    /// cut to; both are from `base`, the cell's low corner. `asks` has the tetrahedra in which the ground may share
    /// volume with `clip`, a bit each.
    Field { base: [i32; 3], nodes: [i32; 8], clip: Aabb, of: Aabb, asks: u32 },
}

pub struct Cells {
    pub(super) limit: Limit,
    /// The first cell, in cells from the low corner of the chunk the places are measured from.
    low: [i32; 3],
    size: [i32; 3],
    held: [Cell; MOST_CELLS],
}

impl Cells {
    /// With nothing gathered. `limit` says which facets a sweep tells of first.
    #[must_use]
    pub fn new(limit: Limit) -> Self {
        Self { limit, low: [0; 3], size: [0; 3], held: [Cell::default(); MOST_CELLS] }
    }

    /// Gathers the cells that `bounds`, measured from chunk `origin`, takes a part of.
    ///
    /// # Errors
    ///
    /// `TooLarge` where they are more than `MOST_CELLS`.
    pub fn gather(&mut self, ground: &impl Ground, origin: ChunkPos, bounds: &Aabb) -> Result<Gathered, TooLarge> {
        self.size = [0; 3];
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
                        cell.nodes = chunk.cell(n);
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
    pub(super) fn each_piece(&self, region: &Aabb, mut f: impl FnMut(Piece)) {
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
    fn cell_pieces(&self, at: [i32; 3], region: &Aabb, f: &mut impl FnMut(Piece)) {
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
        let nodes = if cell.kind == Kind::Mixed { cell.nodes.map(i32::from) } else { [0; 8] };
        if !marked {
            if cell.kind == Kind::Solid {
                // Natural ground met from outside of it: something was dug away in front of it.
                f(block(base, CELL, Face::Cut));
            } else {
                f(Piece::Field { base, nodes, clip, of: Aabb { low: [0; 3], high: [CELL; 3] }, asks: meeting(&clip) });
            }
            return;
        }
        // The natural ground of the cell's voxels is part of the whole cell's, which is asked once, for all of them.
        let mut filling = None;
        let first = clip.low.map(|c| c / VOXEL);
        let last = clip.high.map(|c| (c - 1) / VOXEL);
        for k in first[2]..=last[2] {
            for j in first[1]..=last[1] {
                for i in first[0]..=last[0] {
                    let bit = i + CELL_SPAN * (k + CELL_SPAN * j);
                    let from = [i, j, k].map(|c| c * VOXEL);
                    let corner: [i32; 3] = std::array::from_fn(|a| base[a] + from[a]);
                    if cell.whole >> bit & 1 != 0 {
                        let voxel = [at[0] * CELL_SPAN + i, at[1] * CELL_SPAN + j, at[2] * CELL_SPAN + k];
                        f(block(corner, VOXEL, Face::Cube(voxel)));
                    } else if cell.dug >> bit & 1 != 0 || cell.kind == Kind::Open {
                    } else if cell.kind == Kind::Solid {
                        f(block(corner, VOXEL, Face::Cut));
                    } else {
                        let of = Aabb { low: from, high: from.map(|c| c + VOXEL) };
                        let whole_clip = clip;
                        let clip = Aabb {
                            low: std::array::from_fn(|a| clip.low[a].max(of.low[a])),
                            high: std::array::from_fn(|a| clip.high[a].min(of.high[a])),
                        };
                        let asks = *filling.get_or_insert_with(|| filled(&nodes, &whole_clip)) & meeting(&clip);
                        if asks != 0 {
                            f(Piece::Field { base, nodes, clip, of, asks });
                        }
                    }
                }
            }
        }
    }
}
