//! The light natural ground is drawn in (`GroundLight`): the sim's, made soft.
//!
//! The sim's light falls in steps, a level or two at a voxel's edge on a slope, with shelves between. A picture of those
//! steps has hard edges, and one that blends them over a whole cell is darker than the sim beside a lamp or a wall. So
//! the light of a point is an average over the ground around it that is never under the light of the voxels at the point.

use std::cell::Cell;

use super::super::super::light::{CENTRE, Light, LightVolume, Store, volume_index};
use super::super::brighter;
use super::{CELL_VOXELS, CELLS, CHUNK_CELLS, cell_index};

/// How far from a point, along each axis, ground still lights it, in voxels: a dark place farther than this from
/// the lit ground stays dark.
///
/// A chunk's neighbourhood holds the sim's light only near the chunk: a light source past it is missed. At a voxel `REACH`
/// past a point on the chunk's border, the third outside, no more than level 1 is missed. `at` spreads no level 1, so the
/// chunks that meet at a point find one light there.
pub(super) const REACH: i32 = 2;

/// How near a voxel's side, in 1/64 voxels, a point counts as on it and so touches the voxel past it as well. Where the
/// ground is cut near a voxel's edge it leaves slivers with a corner on a side and one just off it. Told apart, the two
/// would have lights two levels apart: an edge in the picture.
const ON_SIDE: i32 = 24;

/// The most voxels the ground may step up or down from one column to the next and still be the same ground.
const MOST_STEP: i32 = 2;

/// The most steps from column to column that lead from the voxels at a point to ground that lights it: as many as lead over
/// open ground to the farthest within `REACH`. Ground beyond a wall is as near, and the way round the wall's end longer.
const MOST_WAY: u8 = 2 * REACH as u8;

/// The highest level that does not spread (`REACH`).
const UNSPREAD: u8 = 1;

/// The columns read of a chunk and past each side of it.
const PAST: i32 = REACH + 1;
const SPAN: usize = super::EDGE + 2 * PAST as usize;

/// The heights whose voxels a column's bits tell of: `LOWEST` is bit 0. Ground is looked for from `PAST` under the chunk,
/// and a voxel is ground's when the one under it is shut.
const LOWEST: i32 = -PAST - 1;
const HEIGHTS: usize = SPAN + 2;
const KNOWN: u32 = 1 << 31;
const _: () = assert!(HEIGHTS < 31);

/// The columns a point can be lit from, along one axis: two that touch it and `REACH` past each.
const WINDOW: usize = 2 + 2 * REACH as usize;

/// The bits of the heights in which a point looks for ground: `REACH` about its own, and the one under those.
const BAND: u32 = (1 << (2 * REACH + 2)) - 1;

/// The points whose light is held, by the low bits of a hash.
const HELD: usize = 2048;

/// The voxels a point is at, `low` to `high` along each axis, and whether the ground there leans out over what is under it
/// and so is seen from below.
#[derive(Clone, Copy)]
struct Meeting {
    low: [i32; 3],
    high: [i32; 3],
    hangs: bool,
}

impl Meeting {
    /// The lowest of the layers asked for: those of the point's voxels, and the one over them or, where the ground hangs,
    /// the one under them.
    fn bottom(self) -> i32 {
        self.low[1] - i32::from(self.hangs)
    }
}

pub(super) struct GroundLight<'a, S: Store> {
    volume: &'a LightVolume<S>,
    /// The cells with one light around them (`evenly_lit`).
    even: u64,
    /// The open voxels of each column, found when first asked for.
    open: [Cell<u32>; SPAN * SPAN],
    /// Lights found, each with the place it is of.
    held: [Cell<u64>; HELD],
}

fn at(x: i32, y: i32, z: i32) -> usize {
    let near = CENTRE as i32;
    volume_index((near + x) as usize, (near + y) as usize, (near + z) as usize)
}

/// The voxel a facet lies in at its point `p`, in 1/64 voxels, which it leaves the way `toward`.
fn own(p: [i32; 3], toward: [i32; 3]) -> [i32; 3] {
    [0, 1, 2].map(|k| (2 * p[k] + if toward[k] < 0 { -1 } else { 1 }).div_euclid(2 * 64))
}

impl<'a, S: Store> GroundLight<'a, S> {
    pub(super) fn new(volume: &'a LightVolume<S>) -> Self {
        Self {
            volume,
            even: evenly_lit(volume),
            open: [const { Cell::new(0) }; SPAN * SPAN],
            held: [const { Cell::new(0) }; HELD],
        }
    }

    /// Whether all is lit alike in the cell `cell` and around it: there is nothing to make soft, and no blend of corners is
    /// darker than the sim.
    pub(super) fn is_even(&self, cell: [usize; 3]) -> bool {
        self.even >> cell_index(cell[0], cell[1], cell[2]) & 1 != 0
    }

    fn open(&self, x: i32, z: i32) -> u32 {
        let held = &self.open[(x + PAST) as usize + SPAN * (z + PAST) as usize];
        if held.get() == 0 {
            let bits = (0..HEIGHTS).filter(|&n| !self.volume.opaque(at(x, LOWEST + n as i32, z)));
            held.set(bits.fold(KNOWN, |all, n| all | 1 << n));
        }
        held.get() & !KNOWN
    }

    /// The open voxels at a point and those over them, or under them where the ground hangs, that one gets to from the voxel
    /// `own` over open ones among them, by `x`, then `z`, then `y`, up from the lowest layer. So light that meets the
    /// point only past two shut voxels is not at it. The ground fills some voxels in part and so shuts them: what shows
    /// in `own` then is seen from the one over it, for ground that hangs the one under it, or, where that is shut too,
    /// from those beside it. None where all of them are shut.
    fn reached(&self, at: Meeting, own: [i32; 3]) -> u32 {
        let Meeting { low, high, hangs } = at;
        let bottom = at.bottom();
        let layers = (1 << (high[1] - low[1] + 2)) - 1;
        let mut open = 0;
        for z in low[2]..=high[2] {
            for x in low[0]..=high[0] {
                let column = self.open(x, z) >> (bottom - LOWEST) & layers;
                let spaced = (0..3).fold(0, |all, y| all | (column >> y & 1) << (4 * y));
                open |= spaced << (x - low[0] + 2 * (z - low[2]));
            }
        }
        let beside = |at: u32| (at & 0x555) << 1 | at >> 1 & 0x555 | (at & 0x333) << 2 | at >> 2 & 0x333;
        let own = 1 << (own[0] - low[0] + 2 * (own[2] - low[2]) + 4 * (own[1] - bottom));
        let from = if hangs { [own, own >> 4, own >> 8] } else { [own, own << 4, own << 8] }.into_iter();
        let from = from.clone().chain(from.map(beside)).find(|from| from & open != 0);
        let mut reached = from.unwrap_or(0) & open;
        loop {
            let more = (reached | beside(reached) | reached << 4 | reached >> 4) & open;
            if more == reached {
                return reached;
            }
            reached = more;
        }
    }

    /// The light of the voxels `reached` at a point: of those it is at, and of one over them where it is over a shut one, for
    /// ground that hangs one under them where it is under a shut one. A mark that tells ground from a block is not asked for,
    /// as a chunk does not know those past its edges, and the two at an edge must find one light.
    fn touching(&self, place: Meeting, reached: u32) -> Light {
        let Meeting { low, high, hangs } = place;
        let end = if hangs { low[1] } else { high[1] };
        let mut light = 0;
        for n in (0..12).filter(|n| reached >> n & 1 != 0) {
            let [x, y, z] = [low[0] + (n & 1), place.bottom() + (n >> 2), low[2] + (n >> 1 & 1)];
            if (low[1]..=high[1]).contains(&y) || self.open(x, z) >> (end - LOWEST) & 1 == 0 {
                light = brighter(light, self.volume.light(at(x, y, z)));
            }
        }
        light
    }

    /// The least light of a facet that faces down at the point `p` of the chunk, in 1/64 voxels, which it leaves the way
    /// `toward`: where it shuts the voxel it lies in there, that of the one over it, as the sim lights ground whichever way
    /// it faces. That one may be a hollow with a crust of ground under it, so it counts for no other voxel at the point.
    pub(super) fn over(&self, p: [i32; 3], toward: [i32; 3]) -> Light {
        let [x, y, z] = own(p, toward);
        if self.open(x, z) >> (y - LOWEST) & 0b11 == 0b10 { self.volume.light(at(x, y + 1, z)) } else { 0 }
    }

    /// The light of the ground at the point `p` of the chunk, in 1/64 voxels, that is in or on the cell `cell`, on the side
    /// one sees it from: that of the voxel a facet lies in at the point, which it leaves the way `toward`. `hangs` says
    /// that the facet faces down. None where all is shut there.
    ///
    /// A point is at each voxel it is in, on or no more than `ON_SIDE` from, as far as one gets to them (`reached`). Never
    /// under the light of a voxel at the point, and never over the brightest of the ground within `REACH` of it that one
    /// gets to over open ground: not through a wall, nor past its shut corner, and not over a step of more than
    /// `MOST_STEP`.
    pub(super) fn at(&self, cell: [usize; 3], p: [i32; 3], toward: [i32; 3], hangs: bool) -> Option<Light> {
        let [low, high] = [-ON_SIDE, ON_SIDE - 1].map(|past| p.map(|c| (c + past).div_euclid(64)));
        let meeting = Meeting { low, high, hangs };
        let reached = self.reached(meeting, own(p, toward));
        if reached == 0 {
            return None;
        }
        if self.is_even(cell) {
            return Some(self.touching(meeting, reached));
        }
        // Points between the same voxels have the same light on one side, which all of its voxels tell: two sides may share
        // some.
        let place = [0, 1, 2].iter().fold(1u32, |all, &k| all << 6 | (low[k] + high[k] + 1) as u32);
        let place = (u64::from(place) << 1 | u64::from(hangs)) << 12 | u64::from(reached);
        let held = &self.held[(place.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (64 - HELD.ilog2())) as usize];
        if held.get() >> 8 != place {
            held.set(place << 8 | u64::from(self.find(meeting, reached)));
        }
        Some(held.get() as u8)
    }

    fn find(&self, at: Meeting, reached: u32) -> Light {
        let Meeting { low, high, .. } = at;
        let touching = self.touching(at, reached);
        if touching == 0 {
            return 0;
        }
        let near = self.around(at, reached);
        let most = near.iter().flatten().fold(touching, |most, &light| brighter(most, light));
        let columns = [(high[0] - low[0]) as usize, (high[2] - low[2]) as usize];
        let channel = |shift: u8| {
            let [least, most] = [touching, most].map(|light| light >> shift & 15);
            (if most > least { soft(&near, columns, least, shift) } else { least }) << shift
        };
        channel(4) | channel(0)
    }

    /// The light of the ground in the columns around a point, by `z` then `x`, 0 where one does not get to it from the
    /// voxels `reached` at the point.
    fn around(&self, place: Meeting, reached: u32) -> [[Light; WINDOW]; WINDOW] {
        let Meeting { low, high, .. } = place;
        let (x0, z0) = (low[0] - REACH, low[2] - REACH);
        let wide = [(high[0] + REACH + 1 - x0) as usize, (high[2] + REACH + 1 - z0) as usize];
        // The heights the ground is looked for at, `REACH` about the point's, are bits 1 and on: bit 0 is the one under.
        let bottom = high[1] - REACH - 1;
        let mut open = [[0u32; WINDOW]; WINDOW];
        for (z, row) in open.iter_mut().enumerate().take(wide[1]) {
            for (x, open) in row.iter_mut().enumerate().take(wide[0]) {
                *open = self.open(x0 + x as i32, z0 + z as i32) >> (bottom - LOWEST) & BAND;
            }
        }
        // The open voxel right over ground in a column that is nearest in height to the one at `y`.
        let ground = |x: usize, z: usize, y: i32| {
            let ground = open[z][x] & !(open[z][x] << 1) & !1;
            (0..=MOST_STEP).flat_map(|step| [y + step, y - step]).find(|&y| y > 0 && ground >> y & 1 != 0)
        };
        let mut near = [[0; WINDOW]; WINDOW];
        let mut seen = [[false; WINDOW]; WINDOW];
        let mut queue = [(0u8, 0u8, 0u8, 0u8); WINDOW * WINDOW];
        let (mut next, mut end) = (0, 0);
        for (z, seen) in seen.iter_mut().enumerate().take(wide[1] - REACH as usize).skip(REACH as usize) {
            for (x, seen) in seen.iter_mut().enumerate().take(wide[0] - REACH as usize).skip(REACH as usize) {
                // The column's open voxels in one with those reached at the point.
                let at_point = reached >> (x - REACH as usize + 2 * (z - REACH as usize));
                let layers = (0..3).fold(0, |all, y| all | (at_point >> (4 * y) & 1) << y);
                let mut run = layers << (place.bottom() - bottom);
                for _ in 0..=MOST_STEP {
                    run |= (run << 1 | run >> 1) & open[z][x];
                }
                if let Some(y) = ground(x, z, REACH + 1).filter(|y| run >> y & 1 != 0) {
                    *seen = true;
                    queue[end] = (x as u8, y as u8, z as u8, 0);
                    end += 1;
                }
            }
        }
        while next < end {
            let (x, y, z, way) = queue[next];
            let (x, y, z) = (usize::from(x), i32::from(y), usize::from(z));
            next += 1;
            let light = self.volume.light(at(x0 + x as i32, bottom + y, z0 + z as i32));
            let spread = |level: u8| if level > UNSPREAD { level } else { 0 };
            near[z][x] = spread(light >> 4) << 4 | spread(light & 15);
            if way == MOST_WAY {
                continue;
            }
            for (x1, z1) in [(x.wrapping_sub(1), z), (x + 1, z), (x, z.wrapping_sub(1)), (x, z + 1)] {
                if x1 >= wide[0] || z1 >= wide[1] || seen[z1][x1] {
                    continue;
                }
                let Some(y1) = ground(x1, z1, y) else { continue };
                // The lower of the two columns is open up to the ground of the higher.
                let lower = if y1 > y { open[z][x] } else { open[z1][x1] };
                let between = (2 << y.max(y1)) - (1 << y.min(y1));
                if lower & between == between {
                    seen[z1][x1] = true;
                    queue[end] = (x1 as u8, y1 as u8, z1 as u8, way + 1);
                    end += 1;
                }
            }
        }
        near
    }
}

/// One channel, `shift` up in `near`, averaged about a point that `columns` + 1 columns touch along each axis: the
/// brightest within a voxel of the point and of the eight a voxel from it, the point's own weighing most. Each of the nine
/// takes in all that touches the point, so the average is not under them but for rounding, which `least` mends.
fn soft(near: &[[Light; WINDOW]; WINDOW], columns: [usize; 2], least: u8, shift: u8) -> u8 {
    const WEIGHT: [u32; 3] = [1, 2, 1];
    let level = |light: Light| u32::from(light >> shift & 15);
    let mut rows = [[0; WINDOW]; 3];
    for (o, row) in rows.iter_mut().enumerate() {
        for (most, line) in row.iter_mut().zip(near) {
            *most = line[o..=o + 2 + columns[0]].iter().map(|&light| level(light)).max().unwrap_or(0);
        }
    }
    let mut sum = 0;
    for (row, across) in rows.iter().zip(WEIGHT) {
        for (o, along) in WEIGHT.into_iter().enumerate() {
            sum += across * along * row[o..=o + 2 + columns[1]].iter().max().unwrap_or(&0);
        }
    }
    ((sum / 16) as u8).max(least)
}

/// The cells of a chunk around which all open voxels have one light, as far as a cell past each side.
fn evenly_lit<S: Store>(volume: &LightVolume<S>) -> u64 {
    const AROUND: usize = CHUNK_CELLS + 2;
    const MIXED: u16 = 1 << 8;
    const ONE: u16 = 1 << 9;
    let meet = |a: u16, b: u16| {
        if a == 0 || a == b {
            b
        } else if b == 0 {
            a
        } else {
            MIXED
        }
    };
    let from = CENTRE - CELL_VOXELS;
    let mut cells = [0u16; AROUND * AROUND * AROUND];
    for y in 0..AROUND * CELL_VOXELS {
        for z in 0..AROUND * CELL_VOXELS {
            for x in 0..AROUND {
                let cell = &mut cells[x + AROUND * (z / CELL_VOXELS + AROUND * (y / CELL_VOXELS))];
                let row = volume_index(from + x * CELL_VOXELS, from + y, from + z);
                for v in (row..row + CELL_VOXELS).filter(|&v| !volume.opaque(v)) {
                    *cell = meet(*cell, ONE | u16::from(volume.light(v)));
                }
            }
        }
    }
    // Three cells along each axis in turn.
    for step in [1, AROUND, AROUND * AROUND] {
        for n in 0..cells.len() - 2 * step {
            cells[n] = meet(meet(cells[n], cells[n + step]), cells[n + 2 * step]);
        }
    }
    let mut even = 0;
    for ci in 0..CELLS {
        let (x, z, y) = (ci % CHUNK_CELLS, ci / CHUNK_CELLS % CHUNK_CELLS, ci / (CHUNK_CELLS * CHUNK_CELLS));
        debug_assert_eq!(cell_index(x, y, z), ci);
        even |= u64::from(cells[x + AROUND * (z + AROUND * y)] != MIXED) << ci;
    }
    even
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::light::{Heap, LightVolume};
    use crate::world::shape::PackedShape;

    const LAMP: Light = 13;

    /// Level ground that ends in the voxels 7, and blocks two high in two columns that meet at the corner at `[x, z]`. Of
    /// the two columns beside them one is shut in with a lamp and the other is open and dark.
    fn two_sides([x, z]: [i32; 2]) -> LightVolume {
        let mut volume = LightVolume::new();
        for (x, z) in (-PAST..EDGE + PAST).flat_map(|x| (-PAST..EDGE + PAST).map(move |z| (x, z))) {
            for y in LOWEST..=7 {
                volume.set(at(x, y, z), PackedShape::CUBE, true, 0);
            }
        }
        for (x, z) in [(x - 1, z - 1), (x, z)] {
            for y in [8, 9] {
                volume.set(at(x, y, z), PackedShape::CUBE, true, 0);
            }
        }
        volume.set(at(x - 1, 8, z), PackedShape::CUBE, false, LAMP);
        volume
    }

    const EDGE: i32 = super::super::EDGE as i32;

    /// What the point over the corner `[x, z]` is lit in, seen from the column under the shut one, from which one gets to
    /// both sides, and from the dark one.
    fn seen(light: &GroundLight<Heap>, [x, z]: [i32; 2], order: [usize; 2]) -> [Option<Light>; 2] {
        let mut out = [None; 2];
        for which in order {
            let toward = [[-1, 0, -1], [1, 0, -1]][which];
            let cell = [x, 7, z].map(|c| (c / 4).min(3) as usize);
            out[which] = light.at(cell, [x * 64, 7 * 64 + 48, z * 64], toward, false);
        }
        out
    }

    /// Two sides of a point that share a voxel have a light each, whichever is asked for first, and in the chunk past the
    /// border they lie on it is the same.
    #[test]
    fn a_side_s_light_is_not_the_one_held_of_another_with_a_voxel_of_it() {
        for z in [6, 0, EDGE] {
            for corners in [[[6, z]; 2], [[EDGE, z], [0, z]]] {
                for corner in corners {
                    let volume = two_sides(corner);
                    for order in [[0, 1], [1, 0]] {
                        let sides = seen(&GroundLight::new(&volume), corner, order);
                        assert_eq!(sides, [Some(LAMP), Some(0)], "{corner:?} by {order:?}");
                    }
                }
            }
        }
    }
}
