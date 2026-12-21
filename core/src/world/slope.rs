//! The slope model (slice ramps, skelly's ADR 0013 ported as reference): a one-block rise of
//! ground eases into a slope over the flat cells before it, and every system that meets ground
//! meets that one surface. Slopes are derived from the blocks and the ramp modes around a cell and
//! never stored, so no copy of them can drift.
//!
//! A cell slopes when it is flat ground (solid, with open air above), has a run, and a raised
//! column (one block higher, solid, open above) lies within that run, of a block whose slopes the
//! ground takes. The shorter run governs, shortened by the flat stretch to the nearest column that
//! bears no ramp, so terraces meet flush. A rise of two blocks or more stays a wall, and where a rise
//! and a drop meet at a corner a step of up to a block remains.
//!
//! Precision: a corner's rise is a whole number of `RISE_ONE`ths of a block, rounded to the nearest
//! once, from distances rounded to the nearest 1024th of a cell (`derive`). Everything after is exact:
//! a point is in `POINT_ONE`ths of a voxel, and heights in `HEIGHT_ONE`ths, products of the two. So a
//! server and a client of different builds read one surface from the canonical corners, and a
//! caller with a float position floors it to a point first (to negative infinity), which is the
//! query rounding. The arithmetic is integer, as the world's is (`world`).
//!
//! What the ground does not hold is `Unknown`, never flat: an answer is a `Result` whose error says
//! the blocks it needs are not there, so a caller cannot take unknown ground for open or for level.

use std::ops::RangeInclusive;

use super::block::{MorkBlockId, MorkBlockTable};
use super::coords::VoxelPos;

mod derive;
pub mod reach;
mod shape;

pub use reach::MAX_RUN;
pub use shape::{Diagonal, Plane, Slope, row_top};

/// A block's full rise, the height of one voxel, in the units a corner is kept in.
pub const RISE_ONE: i32 = 64;
/// A voxel's width in the units a query point is given in.
pub const POINT_ONE: i32 = 64;
/// A voxel's height in the units a surface height is answered in: a corner's rise times a point.
pub const HEIGHT_ONE: i32 = RISE_ONE * POINT_ONE;

/// A voxel's ramp mode, the player's say in its slopes (the slice's DESIGN, "Ramp modes, per voxel").
/// It is stored per voxel by a later task; until then every voxel's mode is `Default`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RampMode {
    /// Never set: the content's run for the block decides.
    #[default]
    Default,
    /// Held square, whatever the block says.
    Off,
    /// Eases over a run of this many cells, whatever the block says, within the loaded content's cap
    /// (`reach::run_allowed`).
    On(u8),
}

/// What the ground holds at a voxel: the block, and the mode set on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Voxel {
    pub block: MorkBlockId,
    pub mode: RampMode,
}

/// The blocks a slope would be made of are not all held: the answer is not known, and neither flat
/// nor open ground may be taken for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unknown;

/// What the model reads of the world.
pub trait Ground {
    /// The voxel at `at`; `None` where it is not held: a chunk that is not resident, or the world's
    /// edge, which the model does not take for air or for ground.
    fn voxel(&self, at: VoxelPos) -> Option<Voxel>;
}

/// A rectangle on the ground plane, in `POINT_ONE`ths of a voxel from the world's origin; its low
/// edge is inclusive and its high edge is where it ends, so one that ends on a cell's edge reaches
/// nothing of the cell beyond.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Footprint {
    pub low: [i64; 2],
    pub high: [i64; 2],
}

/// The slopes over some ground, as the blocks of `table` and the modes on the voxels make them.
pub struct Ramps<'a, G> {
    ground: &'a G,
    table: &'a MorkBlockTable,
    /// The longest run any voxel may have, which sets how far a slope reads (`reach`).
    longest: u8,
}

impl<'a, G: Ground> Ramps<'a, G> {
    /// The model over `ground`, whose blocks and marks run no longer than `longest` cells, which
    /// is at most what a chunk's mesh holds (`MAX_RUN`). A longer run is one that validation
    /// refuses, so it is a defect here.
    pub fn new(ground: &'a G, table: &'a MorkBlockTable, longest: u8) -> Self {
        assert!(longest <= MAX_RUN, "a run of {longest} reads past a chunk's mesh, which holds {MAX_RUN}");
        Self { ground, table, longest }
    }

    /// The highest surface a body standing over `footprint` meets among the ground in `rows`, as a
    /// height from the world's zero in `HEIGHT_ONE`ths of a voxel: of each column, its highest solid
    /// voxel in the rows, raised by the slope on it where it has one. `None` where no column has a
    /// solid voxel there. `Unknown` where any needed block is not held, since unheld ground may be the
    /// highest.
    pub fn highest_surface(&self, footprint: Footprint, rows: &RangeInclusive<i32>) -> Result<Option<i32>, Unknown> {
        let mut highest = None;
        for z in cells(footprint.low[1], footprint.high[1]) {
            for x in cells(footprint.low[0], footprint.high[0]) {
                let Some(ground) = self.support([x, z], rows)? else { continue };
                let rise = match self.slope(ground)? {
                    Some(slope) => slope.highest_over(local(footprint.low, [x, z]), local(footprint.high, [x, z])),
                    None => 0,
                };
                highest = highest.max(Some(row_top(ground.y) + rise));
            }
        }
        Ok(highest)
    }

    /// The surface under the point `at`, in `POINT_ONE`ths of a voxel from the world's origin, among
    /// the ground in `rows`: its height from the world's zero in `HEIGHT_ONE`ths and the normal there
    /// (`Plane`); `None` where the column has no solid voxel in the rows, and `Unknown` where a block
    /// needed is not held. A point on the edge between cells belongs to the cell above it on each axis,
    /// and one on a slope's diagonal to its first triangle (`Slope::plane_at`).
    pub fn plane_at(&self, at: [i64; 2], rows: &RangeInclusive<i32>) -> Result<Option<Plane>, Unknown> {
        let column = [at[0].div_euclid(i64::from(POINT_ONE)), at[1].div_euclid(i64::from(POINT_ONE))];
        let column = column.map(|cell| i32::try_from(cell).expect("a point in the world"));
        let Some(ground) = self.support(column, rows)? else { return Ok(None) };
        let [u, v] = local(at, column);
        let plane = match self.slope(ground)? {
            Some(slope) => slope.plane_at(u, v),
            None => Plane { height: 0, normal: [0, RISE_ONE, 0] },
        };
        Ok(Some(Plane { height: row_top(ground.y) + plane.height, ..plane }))
    }

    /// The highest solid voxel of the column in `rows`, if it has one.
    fn support(&self, [x, z]: [i32; 2], rows: &RangeInclusive<i32>) -> Result<Option<VoxelPos>, Unknown> {
        for y in rows.clone().rev() {
            let at = VoxelPos::new(x, y, z);
            if self.table.solid(self.ground.voxel(at).ok_or(Unknown)?.block) {
                return Ok(Some(at));
            }
        }
        Ok(None)
    }
}

/// The columns a span from `low` to `high` in `POINT_ONE`ths covers: those it overlaps, and the one a
/// span of no width lies in.
fn cells(low: i64, high: i64) -> RangeInclusive<i32> {
    let one = i64::from(POINT_ONE);
    let first = low.div_euclid(one);
    let last = (high.div_euclid(one) - i64::from(high.rem_euclid(one) == 0)).max(first);
    let cell = |at: i64| i32::try_from(at).expect("a point in the world");
    cell(first)..=cell(last)
}

/// `point` within the column `column`, in `POINT_ONE`ths from its low corner, held to the column: a
/// footprint's edge past it is the column's own.
fn local(point: [i64; 2], column: [i32; 2]) -> [i32; 2] {
    let one = i64::from(POINT_ONE);
    let across = |axis: usize| {
        i32::try_from((point[axis] - i64::from(column[axis]) * one).clamp(0, one)).expect("within a voxel")
    };
    [across(0), across(1)]
}

#[cfg(test)]
mod tests;
