//! What a placed building has in one column of the world. What holds for the whole column is worked out once: how the
//! plan is turned and stretched there, which cell of it the column goes through, its porch, its chimney and its roof's
//! heights. Then each row is asked with little work. A single voxel is a column asked one row.

use super::compile::{
    CompiledBulkhead, CompiledLayout, CompiledLibrary, CompiledLoftWin, CompiledPlan, CompiledRoof, widen,
};
use super::outworks::{Outworks, OutworksColumn};
use super::{PlacedBuilding, inverse_xz, pitched_roof_h, pitched_roof_low, stretch_anchor, unstretch_coord};
use crate::content::{Axis, Dir, GableEnd};
use crate::world::block::{Facing, MorkBlockId};
use crate::world::voxel::{RampMode, Voxel};

/// Stretch bands of one axis as `(from, width, repeats)`.
type Bands<'a> = &'a [(i32, i32, i32)];

/// One column of a building, for the rows it was made for. Rows are counted from the building's floor.
pub struct BuildingColumn<'a> {
    plan: &'a CompiledPlan,
    layout: &'a CompiledLayout,
    placed: &'a PlacedBuilding,
    look: usize,
    /// The rows `from..to` asked for in which the building may have anything.
    from: i32,
    to: i32,
    /// The lowest row that its foundation fills here.
    lowest: i32,
    /// Whether the column goes through its walls or what they hold.
    within: bool,
    /// Outside its walls alone: its porch and its chimney, which goes through the roof's overhang.
    outworks: Option<OutworksColumn>,
    /// The cell of the plan's storeys that the column goes through, where it is within.
    cell: usize,
    /// The storey asked last: its rows and the letter of the column's cell in it.
    storey: Storey,
    roof: RoofColumn<'a>,
}

#[derive(Clone, Copy)]
struct Storey {
    from: i32,
    to: i32,
    letter: usize,
}

/// The roof over one column.
enum RoofColumn<'a> {
    /// None of it, or none in the rows asked for.
    None,
    Flat {
        /// The letter of the bulkhead's grid, over so many rows as a storey has.
        bulkhead: Option<usize>,
        /// The rows below this one are the parapet's.
        parapet_to: i32,
        parapet: MorkBlockId,
    },
    Pitched {
        /// The rows of the roof's course, both within it.
        course: [i32; 2],
        cover: Voxel,
        under: UnderRoof<'a>,
    },
}

/// What lies below a pitched roof's course, from the walls' top up.
enum UnderRoof<'a> {
    /// The open air under the overhang.
    Outside,
    Loft,
    Eave(MorkBlockId),
    Gable {
        windows: &'a [CompiledLoftWin],
        wall: MorkBlockId,
        end: GableEnd,
        ridge_along: Axis,
        /// How far the column lies across the ridge, in the stretched plan.
        across: i32,
    },
}

#[inline]
const fn square(block: MorkBlockId) -> Voxel {
    Voxel::square(block).expect("a palette's block fits a word")
}

impl CompiledLibrary {
    /// The column `[x, z]` of `pb` for the rows of the world from `first` up, `count` of them, against natural ground
    /// `col_ground`; or `None` where the building has nothing in any of them.
    #[inline]
    pub fn column<'a>(
        &'a self,
        pb: &'a PlacedBuilding,
        [x, z]: [i32; 2],
        [first, count]: [i32; 2],
        col_ground: i32,
    ) -> Option<BuildingColumn<'a>> {
        let floor = i64::from(pb.origin[1]);
        let min_found = -(i64::from(pb.slab_depth) + i64::from(pb.foundation_max_depth));
        let first = i64::from(first) - floor;
        let (from, to) = (first.max(min_found), (first + i64::from(count)).min(i64::from(pb.roof_max_y)));
        if from >= to {
            return None;
        }
        let plan = &self.plans[usize::from(pb.plan_idx)];
        let layout = &plan.layouts[usize::from(pb.layout_idx)];
        // Without a porch or a chimney nothing of the building itself goes past its roof's overhang.
        let has_outworks = layout.porch.is_some() || plan.chimney.is_some();
        let [x0, x1, z0, z1] = if has_outworks { pb.envelope_pad.map(i64::from) } else { [i64::from(pb.overhang); 4] };
        let (lx, lz) = (i64::from(x) - i64::from(pb.origin[0]), i64::from(z) - i64::from(pb.origin[2]));
        if lx < -x0 || lx >= i64::from(pb.out_w) + x1 || lz < -z0 || lz >= i64::from(pb.out_d) + z1 {
            return None;
        }
        let lowest = i32::try_from((i64::from(col_ground) - floor).max(min_found)).unwrap_or(i32::MAX);
        BuildingColumn::new(plan, layout, pb, [lx as i32, lz as i32], [from as i32, to as i32], lowest)
    }
}

impl<'a> BuildingColumn<'a> {
    fn new(
        plan: &'a CompiledPlan,
        layout: &'a CompiledLayout,
        placed: &'a PlacedBuilding,
        [lx, lz]: [i32; 2],
        [from, to]: [i32; 2],
        lowest: i32,
    ) -> Option<Self> {
        let look = usize::from(placed.look_idx);
        let (w, d) = (i32::from(placed.stretched_w), i32::from(placed.stretched_d));
        let (sx, sz) = inverse_xz(lx, lz, w, d, placed.mirror_x, placed.turn);
        let within = sx >= 0 && sx < w && sz >= 0 && sz < d;
        let (xb, zb) = (placed.x_bands.map(widen), placed.z_bands.map(widen));
        let xb = &xb[..usize::from(placed.x_band_count)];
        let zb = &zb[..usize::from(placed.z_band_count)];

        let outworks = if within || (layout.porch.is_none() && plan.chimney.is_none()) {
            None
        } else {
            let outworks = Outworks { porch: layout.porch.as_ref(), chimney: plan.chimney.as_ref(), placed, xb, zb };
            outworks.column([sx, sz], lowest, plan.look_foundation[look])
        };
        let top = i32::from(placed.top_y);
        let roof =
            if to > top { RoofColumn::new(layout, placed, [sx, sz], within, [xb, zb]) } else { RoofColumn::None };
        if !within && outworks.is_none() && matches!(roof, RoofColumn::None) {
            return None;
        }
        let has_storeys = within && to > 0 && from < top;
        let cell =
            if has_storeys { unstretch_coord(sz, zb) * plan.base_w + unstretch_coord(sx, xb) } else { 0 } as usize;
        let storey = Storey { from: 0, to: 0, letter: 0 };
        Some(Self { plan, layout, placed, look, from, to, lowest, within, outworks, cell, storey, roof })
    }

    /// What the building has in row `y` of the world: the word of a built block, [`Voxel::CLEARED`] for the air of
    /// its rooms, loft and roof, and `None` where it has no say, so that the land there stays as it is: over its roof,
    /// under its eaves outside the walls, below its foundation, and in rows it was not made for.
    #[inline]
    pub fn at(&mut self, y: i32) -> Option<Voxel> {
        let row = y.wrapping_sub(self.placed.origin[1]);
        if row < self.from || row >= self.to {
            return None;
        }
        if let Some(voxel) = self.outworks.as_ref().and_then(|outworks| outworks.at(row)) {
            return Some(voxel);
        }
        if row >= i32::from(self.placed.top_y) {
            return self.roof_at(row);
        }
        if !self.within {
            return None;
        }
        if row >= 0 {
            return Some(self.storey_at(row));
        }
        if row >= -i32::from(self.placed.slab_depth) {
            return Some(square(self.plan.look_slab[self.look]));
        }
        (row >= self.lowest).then(|| square(self.plan.look_foundation[self.look]))
    }

    #[inline]
    fn storey_at(&mut self, row: i32) -> Voxel {
        if row < self.storey.from || row >= self.storey.to {
            let height = self.plan.storey_height;
            let at = row / height;
            let letters = &self.plan.storeys[self.layout.storey_indices[at as usize]];
            self.storey = Storey { from: at * height, to: (at + 1) * height, letter: usize::from(letters[self.cell]) };
        }
        self.letter_block(self.storey.letter, row - self.storey.from)
    }

    /// What `letter` has `up` rows over its storey's floor.
    #[inline]
    fn letter_block(&self, letter: usize, up: i32) -> Voxel {
        let (plan, look) = (self.plan, self.look);
        square(if let Some(facing) = plan.letter_ladder_facing[letter] {
            let facing = Dir::from_index(usize::from(facing)).transform(self.placed.mirror_x, self.placed.turn);
            plan.look_ladder_blocks[look * plan.num_letters + letter][facing.to_index()]
        } else {
            plan.block_lut[(look * plan.storey_height as usize + up as usize) * plan.num_letters + letter]
        })
    }

    fn roof_at(&self, row: i32) -> Option<Voxel> {
        let up = row - i32::from(self.placed.top_y);
        match self.roof {
            RoofColumn::None => None,
            RoofColumn::Flat { bulkhead: Some(letter), .. } if up < self.plan.storey_height => {
                Some(self.letter_block(letter, up))
            }
            RoofColumn::Flat { parapet_to, parapet, .. } => {
                Some(if row < parapet_to { square(parapet) } else { Voxel::CLEARED })
            }
            RoofColumn::Pitched { course: [_, high], .. } if row > high => None,
            RoofColumn::Pitched { course: [low, _], cover, .. } if row >= low => Some(cover),
            RoofColumn::Pitched { ref under, .. } => match *under {
                UnderRoof::Outside => None,
                UnderRoof::Loft => Some(Voxel::CLEARED),
                UnderRoof::Eave(block) => Some(square(block)),
                UnderRoof::Gable { windows, wall, end, ridge_along, across } => {
                    let window = windows.iter().filter(|w| w.end == end).find_map(|w| {
                        let [from, to] = w.span.map(|edge| self.across_stretched(ridge_along, edge));
                        if !(from..to).contains(&across) {
                            return None;
                        }
                        let [sill_to, to] = w.dy;
                        let glass = (sill_to..to).contains(&up).then(|| w.block_per_look[self.look]);
                        glass.or_else(|| w.sill_per_look[self.look].filter(|_| up < sill_to))
                    });
                    Some(square(window.unwrap_or(wall)))
                }
            },
        }
    }

    /// Where `edge` of a loft window lies in the stretched plan, across a ridge that goes along `ridge_along`.
    fn across_stretched(&self, ridge_along: Axis, edge: i32) -> i32 {
        let (bands, count) = match ridge_along {
            Axis::X => (&self.placed.z_bands, self.placed.z_band_count),
            Axis::Z => (&self.placed.x_bands, self.placed.x_band_count),
        };
        stretch_anchor(edge, &bands.map(widen)[..usize::from(count)])
    }
}

impl<'a> RoofColumn<'a> {
    /// The roof over the column `[sx, sz]` of the plan as it is stretched but not turned.
    fn new(
        layout: &'a CompiledLayout,
        placed: &PlacedBuilding,
        [sx, sz]: [i32; 2],
        within: bool,
        [xb, zb]: [Bands<'_>; 2],
    ) -> Self {
        let look = usize::from(placed.look_idx);
        let (w, d) = (i32::from(placed.stretched_w), i32::from(placed.stretched_d));
        let top = i32::from(placed.top_y);
        match &layout.roof {
            CompiledRoof::Flat { .. } if !within => Self::None,
            CompiledRoof::Flat { parapet_height, parapet_per_look, bulkhead } => {
                let at_edge = sx == 0 || sx == w - 1 || sz == 0 || sz == d - 1;
                Self::Flat {
                    bulkhead: bulkhead.as_ref().and_then(|bulkhead| bulkhead_letter(bulkhead, [sx, sz], [xb, zb])),
                    parapet_to: if at_edge { top + parapet_height } else { top },
                    parapet: parapet_per_look[look],
                }
            }
            CompiledRoof::Pitched {
                ridge_along,
                rise,
                run,
                overhang,
                slants,
                roof_per_look,
                gable_per_look,
                eave_per_look,
                loft_windows,
            } => {
                let (along, across, length, width) = match ridge_along {
                    Axis::X => (sx, sz, w, d),
                    Axis::Z => (sz, sx, d, w),
                };
                let reach = |n: i32, of: i32| (-*overhang..of + *overhang).contains(&n);
                if !reach(along, length) || !reach(across, width) {
                    return Self::None;
                }
                let inset = across.min(width - 1 - across);
                let cover = roof_per_look[look];
                let under = if !within {
                    UnderRoof::Outside
                } else if inset == 0 {
                    UnderRoof::Eave(eave_per_look[look])
                } else if along == 0 || along == length - 1 {
                    UnderRoof::Gable {
                        windows: loft_windows,
                        wall: gable_per_look[look],
                        end: if along == 0 { GableEnd::Low } else { GableEnd::High },
                        ridge_along: *ridge_along,
                        across,
                    }
                } else {
                    UnderRoof::Loft
                };
                Self::Pitched {
                    course: [
                        pitched_roof_low(top, inset, *overhang, *rise, *run),
                        pitched_roof_h(top, inset, *overhang, *rise, *run),
                    ],
                    cover: if *slants {
                        let uphill = uphill(*ridge_along, across == inset, placed.mirror_x, placed.turn);
                        Voxel::new(cover, RampMode::Faced(uphill)).expect("a palette's block fits a word")
                    } else {
                        square(cover)
                    },
                    under,
                }
            }
        }
    }
}

/// The letter of the bulkhead over the column `[sx, sz]`, if it stands there.
fn bulkhead_letter(bulkhead: &CompiledBulkhead, [sx, sz]: [i32; 2], [xb, zb]: [Bands<'_>; 2]) -> Option<usize> {
    let (x, z) = (sx - stretch_anchor(bulkhead.x, xb), sz - stretch_anchor(bulkhead.z, zb));
    ((0..bulkhead.w).contains(&x) && (0..bulkhead.d).contains(&z))
        .then(|| usize::from(bulkhead.grid[(z * bulkhead.w + x) as usize]))
}

/// The way uphill of a roof's course that lies on the ridge's low or high side in the plan, in the placed building.
fn uphill(ridge_along: Axis, low_side: bool, mirror_x: bool, turn: u8) -> Facing {
    let in_plan = match (ridge_along, low_side) {
        (Axis::X, true) => Dir::Pz,
        (Axis::X, false) => Dir::Nz,
        (Axis::Z, true) => Dir::Px,
        (Axis::Z, false) => Dir::Nx,
    };
    in_plan.transform(mirror_x, turn).into()
}
