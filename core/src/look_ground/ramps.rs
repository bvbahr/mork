//! The same hill as mork's ramps would have it, for the comparison: the field's voxels as blocks, and on the natural
//! ones the slopes of slice/ramps. `Eased` is main's `core/src/world/slope/derive.rs` with one kind of ground and one
//! run in place of content's; the faces, the light and the coats are the trial's own.

use std::collections::HashMap;

use super::field::{STAGE_LOW, STAGE_SIZE};
use super::paint::{Coat, PLAIN, Sky, Tops, before, built, column, cut_coat, lay};
use super::rules::{Mark, Stuff};
use super::shape::{Point, Shape, cross, face, long, sub};
use super::{Place, SIDES, World, add};

/// The longest run: a block's rise over as many cells, 2.5 metres.
const RUN: i32 = 5;
const ONE: u32 = 64;
const CELL: u32 = 1024;
const SIDE: usize = 2 * RUN as usize + 1;

#[derive(Clone, Copy, PartialEq)]
enum Column {
    /// Solid with open air above, and whether it eases.
    Flat(bool),
    /// One block higher, open above that, and whether it is natural ground.
    Raised(bool),
    /// A drop, or a wall of two blocks or more.
    Bare,
}

/// What a slope is made of: whether a voxel is solid, and whether it is natural ground.
struct Eased<'a>(&'a dyn Fn(Place) -> (bool, bool));

fn touching(at: i32) -> std::ops::RangeInclusive<i32> {
    let column = at.div_euclid(2);
    (if at.rem_euclid(2) == 0 { column - 1 } else { column })..=column
}

fn gap(at: i32, column: i32) -> u32 {
    (2 * column - at).max(at - 2 * column - 2).max(0).unsigned_abs()
}

fn distance(squared: u32) -> u32 {
    ((u64::from(squared) * u64::from(CELL / 2).pow(2) * 4).isqrt().div_ceil(2)) as u32
}

impl Eased<'_> {
    fn classify(&self, v: Place) -> Column {
        let (solid, natural) = self.0(v);
        if !solid {
            return Column::Bare;
        }
        let (above, over) = (self.0(add(v, [0, 1, 0])), self.0(add(v, [0, 2, 0])));
        match (above.0, over.0) {
            (false, _) => Column::Flat(natural),
            (true, true) => Column::Bare,
            (true, false) => Column::Raised(above.1),
        }
    }

    /// How far the point at `at` half cells from the cell's low corner stands above the cell, in 64ths of a block.
    fn rise(window: &[[Column; SIDE]; SIDE], at: [i32; 2]) -> u32 {
        let column = |dx: i32, dz: i32| window[(dz + RUN) as usize][(dx + RUN) as usize];
        let mut ground = None;
        for (dx, dz) in touching(at[1]).flat_map(|dz| touching(at[0]).map(move |dx| (dx, dz))) {
            if let Column::Flat(eases) = column(dx, dz) {
                ground = Some(ground.unwrap_or(true) && eases);
            }
        }
        if ground != Some(true) {
            return 0;
        }
        let (mut raised, mut bare) = (u32::MAX, u32::MAX);
        for (dx, dz) in (-RUN..=RUN).flat_map(|dz| (-RUN..=RUN).map(move |dx| (dx, dz))) {
            let squared = gap(at[0], dx).pow(2) + gap(at[1], dz).pow(2);
            match column(dx, dz) {
                Column::Raised(true) => raised = raised.min(squared),
                Column::Flat(true) => {}
                _ => bare = bare.min(squared),
            }
        }
        if raised == u32::MAX {
            return 0;
        }
        if raised == 0 {
            return ONE;
        }
        let bare = if bare == u32::MAX { u32::MAX } else { distance(bare) };
        let run = (RUN as u32 * CELL).min(distance(raised).saturating_add(bare));
        let from = distance(raised);
        if from < run { (2 * ONE * (run - from) + run) / (2 * run) } else { 0 }
    }

    /// The rises of the cell's corners (0, 0), (0, 1), (1, 0) and (1, 1) by (x, z), and whether the crease joins the
    /// first and the last.
    fn slope(&self, v: Place) -> ([u32; 4], bool) {
        if self.classify(v) != Column::Flat(true) {
            return ([0; 4], true);
        }
        let mut window = [[Column::Bare; SIDE]; SIDE];
        for (dz, row) in window.iter_mut().enumerate() {
            for (dx, column) in row.iter_mut().enumerate() {
                *column = self.classify(add(v, [dx as i32 - RUN, 0, dz as i32 - RUN]));
            }
        }
        let rises = [[0, 0], [0, 2], [2, 0], [2, 2]].map(|at| Self::rise(&window, at));
        let middle = Self::rise(&window, [1, 1]) as i32;
        let chord = |a: u32, b: u32| (a as i32 + b as i32 - 2 * middle).abs();
        (rises, chord(rises[0], rises[3]) <= chord(rises[1], rises[2]))
    }
}

/// The stage with ramps, as `Drawn` takes it: the triangles, and each column's height and its corners' over it.
pub struct Ramped {
    pub corners: Vec<f32>,
    /// By column of the stage: the drawn height at its middle, and at its corners 00, 01, 10 and 11 by (x, z).
    pub tops: Vec<(f64, [f64; 4])>,
    /// What the ground is made of at each column, 255 where a mark is near.
    pub grown: Vec<u8>,
    pub sky: Sky,
}

pub fn ramped(world: &World, shape: &Shape) -> Ramped {
    let field = &world.field;
    let sky = Sky::new(field, &shape.marks);
    let coats = Tops::new(field, shape);
    let voxel = |v: Place| match shape.marks.get(&v) {
        Some(Mark::Whole(_)) => (true, false),
        Some(Mark::Nothing) => (false, false),
        None => (field.filled(v), true),
    };
    let eased = Eased(&voxel);
    // Every solid voxel with an open side: the ground's by its columns, a building's by its marks.
    let mut solid: Vec<Place> =
        shape.marks.iter().filter(|(_, m)| matches!(m, Mark::Whole(_))).map(|(&v, _)| v).collect();
    for z in STAGE_LOW[2]..STAGE_LOW[2] + STAGE_SIZE[2] {
        for x in STAGE_LOW[0]..STAGE_LOW[0] + STAGE_SIZE[0] {
            let top = field.surface(x, z);
            solid.extend(
                (top - 40..=top).map(|y| [x, y, z]).filter(|v| !shape.marks.contains_key(v) && field.filled(*v)),
            );
        }
    }
    solid.sort_unstable();
    let mut slopes: HashMap<Place, ([u32; 4], bool)> = HashMap::new();
    for &v in &solid {
        if voxel(v).1 && !voxel(add(v, [0, 1, 0])).0 {
            slopes.insert(v, eased.slope(v));
        }
    }
    let height = |v: Place, at: [f64; 2]| {
        let (r, main) = slopes[&v];
        let r = r.map(|c| f64::from(c) / f64::from(ONE));
        let [u, w] = at;
        match main {
            true if w >= u => r[0] + (r[3] - r[1]) * u + (r[1] - r[0]) * w,
            true => r[0] + (r[2] - r[0]) * u + (r[3] - r[2]) * w,
            false if u + w <= 1.0 => r[0] + (r[2] - r[0]) * u + (r[1] - r[0]) * w,
            false => r[1] + r[2] - r[3] + (r[3] - r[1]) * u + (r[3] - r[2]) * w,
        }
    };
    let solid_at = |p: Point| {
        let v = p.map(|c| c.floor() as i32);
        let under = add(v, [0, -1, 0]);
        let at = [p[0] - f64::from(v[0]), p[2] - f64::from(v[2])];
        voxel(v).0 || (slopes.contains_key(&under) && height(under, at) > p[1] - f64::from(v[1]))
    };
    let mut corners = Vec::new();
    let mut put = |t: [Point; 3], centre: Point, coat: Coat, stuff: u32| {
        let around = cross(sub(t[1], t[0]), sub(t[2], t[0]));
        if long(around) > 1e-9 {
            lay(&sky, &solid_at, t, around.map(|c| c / long(around)), centre, coat, stuff, &mut corners);
        }
    };
    for &v in &solid {
        let low = v.map(f64::from);
        let made_of = match shape.marks.get(&v) {
            Some(Mark::Whole(Stuff::Ground)) => Some(1),
            Some(&Mark::Whole(stuff)) => Some(built(stuff)),
            _ => None,
        };
        for side in SIDES {
            let beside = add(v, side);
            let outside = (0..3).step_by(2).any(|i| !(0..STAGE_SIZE[i]).contains(&(beside[i] - STAGE_LOW[i])));
            if outside || voxel(beside).0 {
                continue;
            }
            let centre = before(v, side);
            if side == [0, 1, 0] && made_of.is_none() {
                let (r, main) = slopes[&v];
                let at = |u: usize, w: usize| {
                    [low[0] + u as f64, low[1] + 1.0 + f64::from(r[2 * u + w]) / f64::from(ONE), low[2] + w as f64]
                };
                let [a, b, c, d] = [at(0, 0), at(0, 1), at(1, 1), at(1, 0)];
                let coat = coats.over(v).unwrap_or_else(|| cut_coat(field, v, side));
                let halves = if main { [[a, b, c], [a, c, d]] } else { [[a, b, d], [b, c, d]] };
                for t in halves {
                    put(t, [0, 1, 2].map(|i| (t[0][i] + t[1][i] + t[2][i]) / 3.0), coat, 0);
                }
                // Where nothing eases beside a raised edge, the edge's upright side is seen.
                for (from, to, out) in [(b, a, [-1, 0, 0]), (d, c, [1, 0, 0]), (a, d, [0, 0, -1]), (c, b, [0, 0, 1])] {
                    let n = add(v, out);
                    if slopes.contains_key(&n) || voxel(add(n, [0, 1, 0])).0 {
                        continue;
                    }
                    let foot = |p: Point| [p[0], low[1] + 1.0, p[2]];
                    let coat = cut_coat(field, v, out);
                    let centre = before(v, out);
                    put([from, to, foot(to)], centre, coat, 1);
                    put([from, foot(to), foot(from)], centre, coat, 1);
                }
                continue;
            }
            // A slope that comes up to the block's whole edge hides its side.
            let ends = match side {
                [-1, 0, 0] => [2, 3],
                [1, 0, 0] => [0, 1],
                [0, 0, -1] => [1, 3],
                _ => [0, 2],
            };
            let up = slopes.get(&add(beside, [0, -1, 0]));
            if side[1] == 0 && up.is_some_and(|(r, _)| ends.iter().all(|&i| r[i] == ONE)) {
                continue;
            }
            let quad = face(v, side).0.map(|p| p.map(f64::from));
            let stuff = made_of.unwrap_or(1);
            let coat = if stuff > 1 { PLAIN } else { cut_coat(field, v, side) };
            put([quad[0], quad[1], quad[2]], centre, coat, stuff);
            put([quad[0], quad[2], quad[3]], centre, coat, stuff);
        }
    }
    let mut tops = Vec::new();
    let mut grown = Vec::new();
    for z in STAGE_LOW[2]..STAGE_LOW[2] + STAGE_SIZE[2] {
        for x in STAGE_LOW[0]..STAGE_LOW[0] + STAGE_SIZE[0] {
            let v = [x, sky.top([x, 0, z]), z];
            let flat = f64::from(v[1]) + 1.0;
            tops.push(match slopes.get(&v) {
                Some((r, _)) => (flat + height(v, [0.5, 0.5]), r.map(|c| flat + f64::from(c) / f64::from(ONE))),
                None => (flat, [flat; 4]),
            });
            grown.push(coats.over(v).map_or(255, |c| c.made));
        }
    }
    for v in shape.marks.keys() {
        for (dx, dz) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (dx, dz))) {
            grown[column(v[0] + dx, v[2] + dz)] = 255;
        }
    }
    Ramped { corners, tops, grown, sky }
}
