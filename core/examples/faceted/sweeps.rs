//! Sweeps and overlaps over the cells that were gathered about one body in a scene. After the scene come what was
//! gathered and what of it may be read (2 × 6 × i32), the limit's squared tangent (u32) and `ASKS` questions, each a
//! byte for what is asked, 0 a sweep, 1 one with the feet drawn up, 2 an overlap and 3 which of three boxes are filled,
//! then the axis (u8), the way asked (i32) and three boxes (3 × 6 × i32), of which the others read the first.
//!
//! Where plants are strewn over the scene, more is asked, of a body as round as the first box is wide along x: 4 a sweep
//! among plants, 5 an overlap with them, 6 the room over a head that rises by the way asked, in the first box, from the
//! middle of the second to that of the third, 7 whether the first box comes over a flat top, no higher over its feet than
//! the second box is high, and 8 whether it may meet a plant if it goes aside by the second box's low corner, between the
//! heights that the third box has.
//!
//! On ground the questions follow a body as it walks: each begins where the one before it got to.

use super::cells::Cells;
use super::gathers::about;
use super::planted::Planted;
use super::scene::{ORIGIN, Scene, along, any_box, write_box};
use super::sweep::{Face, Limit, Sweep};
use super::{Aabb, Axis, METRE, VOXEL};
use crate::drawn::{Case, Rng, fold};

const ASKS: usize = 64;

pub struct Sweeps<const PLANTED: bool> {
    scene: Scene,
    bounds: Aabb,
    within: Aabb,
    limit: u32,
    asks: Vec<Ask>,
    /// What was gathered, for the time of the sweeps alone.
    cells: Cells,
}

struct Ask {
    kind: u8,
    axis: Axis,
    by: i32,
    boxes: [Aabb; 3],
}

impl<const PLANTED: bool> Case for Sweeps<PLANTED> {
    const SEED: u64 = 0x7377_6565_7073;
    const AT_ONCE: usize = 1;

    fn drawn(r: &mut Rng, kind: usize) -> Self {
        let mut scene = if PLANTED { Scene::planted(r, kind) } else { Scene::drawn(r, kind) };
        let limit = if scene.ground { 93_080 } else { r.one(&[0, 65_536, 93_080, Limit::MOST_SQUARED_TANGENT]) };
        let (rest, bounds) = if scene.ground || r.to(2) == 0 {
            let body = scene.resting(r);
            let body = if PLANTED && !scene.ground { scene.beside(r, &body) } else { body };
            (body, about(r, &body))
        } else {
            let any = any_box(r, 6 * METRE, 7 * METRE);
            (any, any)
        };
        if PLANTED {
            scene.plant_by(r, &rest);
        }
        let mut case = Self {
            cells: gathered(&scene, &bounds, &bounds, limit),
            scene,
            bounds,
            within: bounds,
            limit,
            asks: Vec::with_capacity(ASKS),
        };
        if !case.scene.ground && r.to(2) == 0 {
            // What was gathered can be read to the end of its cells.
            case.within = case.cells.extent();
            case.cells = gathered(&case.scene, &case.bounds, &case.within, limit);
        }
        let mut body = rest;
        for _ in 0..ASKS {
            let ask = if case.scene.ground { case.walked(r, rest, &mut body) } else { case.any(r, rest) };
            case.asks.push(ask);
        }
        case
    }

    fn ground(&self) -> bool {
        self.scene.ground
    }

    fn write(&self, out: &mut Vec<u8>) {
        self.scene.write(out);
        write_box(&self.bounds, out);
        write_box(&self.within, out);
        out.extend(self.limit.to_le_bytes());
        for ask in &self.asks {
            out.extend([ask.kind, ask.axis as u8]);
            out.extend(ask.by.to_le_bytes());
            for of in &ask.boxes {
                write_box(of, out);
            }
        }
    }

    const ASKS: usize = ASKS;
    const RAREST: usize = if PLANTED { 2_500 } else { 200 };

    fn kinds(&self) -> Vec<(&'static str, usize)> {
        let answers: Vec<_> = self.asks.iter().map(|ask| (ask, ask.answer(&self.cells, &self.scene.plants))).collect();
        let of = |name, is: fn(&Ask, i64, i64) -> bool| {
            (name, answers.iter().filter(|(ask, [out, face, ..])| is(ask, *out, *face)).count())
        };
        if PLANTED {
            return vec![
                of("a sweep to its end", |ask, _, face| ask.kind == 4 && face == 0),
                of("a sweep to what is not held", |ask, _, face| ask.kind == 4 && face == 1),
                of("a sweep to the ground", |ask, _, face| ask.kind == 4 && matches!(face, 2..5)),
                of("a sweep to a flat top", |ask, _, face| ask.kind == 4 && face == 5),
                of("a sweep to a top that is none", |ask, _, face| ask.kind == 4 && face == 6 && ask.axis == Axis::Y),
                of("a sweep to a plant's side", |ask, out, face| {
                    ask.kind == 4 && face == 6 && ask.axis != Axis::Y && out != 0
                }),
                of("a sweep that a plant's side stops at once", |ask, out, face| {
                    ask.kind == 4 && face == 6 && ask.axis != Axis::Y && out == 0
                }),
                of("a raised sweep to a plant's side", |ask, _, face| ask.kind == 1 && face == 6),
                of("a raised sweep to anything else", |ask, _, face| ask.kind == 1 && face != 6),
                of("a body that overlaps", |ask, out, _| ask.kind == 5 && out == 1),
                of("a body that is clear", |ask, out, _| ask.kind == 5 && out == 0),
                of("room over the head", |ask, _, face| ask.kind == 6 && ask.by > 0 && face == 0),
                of("none over the head", |ask, _, face| ask.kind == 6 && ask.by > 0 && face != 0),
                of("a flat top on the way", |ask, out, _| ask.kind == 7 && out == 1),
                of("none on the way", |ask, out, _| ask.kind == 7 && out == 0),
                of("a plant about the way", |ask, out, _| ask.kind == 8 && out == 1),
                of("none about the way", |ask, out, _| ask.kind == 8 && out == 0),
            ];
        }
        vec![
            of("a sweep to its end", |ask, _, face| ask.kind == 0 && face == 0),
            of("a sweep to the end of what may be read", |ask, _, face| ask.kind == 0 && face == 1),
            of("a sweep to a cut", |ask, _, face| ask.kind == 0 && face == 2),
            of("a sweep to a cube", |ask, _, face| ask.kind == 0 && face == 3),
            of("a sweep to a facet", |ask, _, face| ask.kind == 0 && face == 4),
            of("a raised sweep to its end", |ask, _, face| ask.kind == 1 && face == 0),
            of("a raised sweep to a cube or a cut", |ask, _, face| ask.kind == 1 && matches!(face, 2 | 3)),
            of("a raised sweep to a facet", |ask, _, face| ask.kind == 1 && face == 4),
            of("a sweep that is stopped at once", |ask, out, face| ask.kind < 2 && face != 0 && out == 0),
            of("a sweep that is stopped on its way", |ask, out, face| ask.kind < 2 && face != 0 && out != 0),
            of("a sweep down", |ask, _, _| ask.kind < 2 && ask.axis == Axis::Y && ask.by < 0),
            of("a sweep up", |ask, _, _| ask.kind < 2 && ask.axis == Axis::Y && ask.by > 0),
            of("a box that overlaps", |ask, out, _| ask.kind == 2 && out == 1),
            of("a box that is clear", |ask, out, _| ask.kind == 2 && out == 0),
            of("a look at one that is filled", |ask, out, _| ask.kind == 3 && out != 0),
            of("a look at none", |ask, out, _| ask.kind == 3 && out == 0),
        ]
    }

    fn answer(&self) -> u64 {
        let cells = gathered(&self.scene, &self.bounds, &self.within, self.limit);
        let mut words: Vec<i64> = self.asks.iter().flat_map(|ask| ask.answer(&cells, &self.scene.plants)).collect();
        // Counted by the answers, so read after them.
        words.extend([i64::from(cells.outside()), i64::from(cells.sweeps())]);
        fold(words)
    }

    /// The questions alone.
    fn timed(&self) -> u64 {
        self.asks.iter().fold(0, |sum, ask| {
            let [moved, face, x, y, z] = ask.answer(&self.cells, &self.scene.plants);
            sum.wrapping_add((moved ^ face ^ x ^ y ^ z).cast_unsigned())
        })
    }
}

fn gathered(scene: &Scene, bounds: &Aabb, within: &Aabb, limit: u32) -> Cells {
    let mut cells = Cells::new(Limit::new(limit).expect("no steeper than the steepest"));
    // Where that is too much, everything is out of reach, which is asked as well.
    if cells.gather(scene, ORIGIN, bounds).is_ok() {
        cells.confine(*within);
    }
    cells
}

impl Ask {
    fn answer(&self, cells: &Cells, plants: &Planted) -> [i64; 5] {
        let Self { kind, axis, by, boxes } = self;
        let [of, second, third] = boxes;
        let (radius, by) = (radius(of), *by);
        match kind {
            0 => told(cells.sweep(of, *axis, by), plants),
            1 => told(cells.sweep_raised(of, radius, *axis, by), plants),
            2 => [cells.overlaps(of).into(), 0, 0, 0, 0],
            3 => [cells.filled(boxes).into(), 0, 0, 0, 0],
            4 => told(cells.sweep_actor(of, radius, *axis, by), plants),
            5 => [cells.overlaps_actor(of, radius).into(), 0, 0, 0, 0],
            6 => told(cells.headroom_sweep(of, self::radius(second), middle(second), middle(third), by), plants),
            7 => {
                let (feet, step) = (of.low[1], second.high[1] - second.low[1]);
                [cells.has_plant_top(of, radius, *axis, by, feet, feet + step).into(), 0, 0, 0, 0]
            }
            _ => {
                let (across, heights) = ([second.low[0], second.low[2]], [third.low[1], third.high[1]]);
                [cells.has_plant_in_footprint(of, radius, across, heights).into(), 0, 0, 0, 0]
            }
        }
    }
}

/// Half the width of `body`, as a radius that a body can have.
fn radius(body: &Aabb) -> i32 {
    ((body.high[0] - body.low[0]) / 2).clamp(0, 2 * METRE)
}

fn middle(body: &Aabb) -> [i32; 2] {
    [0, 2].map(|i| i32::midpoint(body.low[i], body.high[i]))
}

fn told(sweep: Sweep, plants: &Planted) -> [i64; 5] {
    let (face, [x, y, z]) = match sweep.met {
        None => (0, [0; 3]),
        Some(Face::Unread) => (1, [0; 3]),
        Some(Face::Cut) => (2, [0; 3]),
        Some(Face::Cube(voxel)) => (3, voxel),
        Some(Face::Facet(grows)) => (4, grows),
        Some(Face::PlantTop) => (5, [0; 3]),
        Some(Face::PlantSide(id, [x, z])) => (6, [plants.word(Some(id)), x, z]),
    };
    [sweep.moved.into(), face, x.into(), y.into(), z.into()]
}

/// The space that `body` enters along `axis`, as a look asks it.
fn ahead(body: &Aabb, axis: Axis, by: i32) -> Aabb {
    let a = axis as usize;
    let mut out = *body;
    if by > 0 {
        (out.low[a], out.high[a]) = (body.high[a], body.high[a] + by);
    } else {
        (out.low[a], out.high[a]) = (body.low[a] + by, body.low[a]);
    }
    out
}

impl<const PLANTED: bool> Sweeps<PLANTED> {
    /// What a walking body asks next: a way along, its rest on the floor, a step up with its feet drawn up, or a look
    /// at a slide.
    fn walked(&self, r: &mut Rng, rest: Aabb, body: &mut Aabb) -> Ask {
        if PLANTED && r.to(4) == 0 {
            *body = self.scene.beside(r, &rest);
        }
        let inside = (0..3).all(|i| self.within.low[i] < body.low[i] && body.high[i] < self.within.high[i]);
        if !inside || self.cells.overlaps_actor(body, radius(body)) {
            *body = rest;
        }
        let stride = r.within(1, METRE / 4) * r.one(&[1, -1]);
        let level = r.one(&[Axis::X, Axis::Z]);
        let (sweep, overlap) = if PLANTED { (4, 5) } else { (0, 2) };
        let (kind, axis, by) = match r.to(if PLANTED { 20 } else { 16 }) {
            0..7 => (sweep, level, stride),
            7..10 => (sweep, Axis::Y, -r.one(&[1, 2, METRE / 64, METRE / 8, METRE / 2])),
            10 => (sweep, Axis::Y, r.within(1, METRE / 2)),
            11..14 => (1, level, stride),
            14 => (overlap, level, 0),
            15 => (3, level, stride),
            16 => (6, level, r.within(1, METRE)),
            17 => (7, level, stride),
            _ => (8, level, stride),
        };
        let mut boxes = [*body; 3];
        match kind {
            1 => {
                // Feet drawn up by a step, which is no more than half of a body's height.
                boxes[0].low[1] += r.within(1, METRE * 3 / 5);
            }
            3 => {
                let first = body.moved(axis, by);
                let other = if axis == Axis::X { Axis::Z } else { Axis::X };
                let across = r.within(-METRE / 64, METRE / 64);
                let drop = r.within(1, METRE / 64);
                let end = first.moved(other, across);
                boxes = [ahead(body, axis, by), ahead(&first, other, across), ahead(&end, Axis::Y, -drop)];
            }
            6 => {
                // The head's layer all along the way.
                boxes[0].low[1] = body.high[1] - 1;
                boxes[0].low[axis as usize] += stride.min(0);
                boxes[0].high[axis as usize] += stride.max(0);
                boxes[2] = body.moved(axis, stride);
            }
            7 => boxes[1].high[1] = body.low[1] + r.within(1, METRE),
            8 => {
                // What a look at a slide asks of.
                boxes[1].low = [0; 3].map(|_: i32| r.within(-METRE / 64, METRE / 64));
                boxes[2].low[1] -= METRE / 64;
            }
            _ => {}
        }
        if kind == sweep {
            *body = body.moved(axis, self.cells.sweep_actor(body, radius(body), axis, by).moved);
        }
        Ask { kind, axis, by, boxes }
    }

    /// Anything, and often about the body or within what was gathered.
    fn any(&self, r: &mut Rng, rest: Aabb) -> Ask {
        let mut boxes = [rest; 3];
        for of in &mut boxes {
            // More of them by the plants, where there are some.
            *of = match r.to(if PLANTED { 12 } else { 4 }) {
                0 => any_box(r, 6 * METRE, 3 * METRE),
                1 | 4.. => {
                    let mut near = rest;
                    for axis in [Axis::X, Axis::Y, Axis::Z] {
                        near = near.moved(axis, r.one(&[0, 1, -1, VOXEL, -VOXEL / 2, METRE / 8]));
                    }
                    near
                }
                _ => {
                    let mut part = self.within;
                    for i in 0..3 {
                        let from = along(r, 8 * METRE).max(part.low[i]).min(part.high[i]);
                        let side = r.one(&[1, VOXEL / 2, VOXEL, 2 * METRE]);
                        (part.low[i], part.high[i]) = (from, (from + side).min(part.high[i]));
                    }
                    part
                }
            };
        }
        let by = r.one(&[1, 2, VOXEL / 2, VOXEL, METRE, 4 * METRE, 16 * METRE]);
        let by = r.within(by / 2, by) * r.one(&[1, -1]);
        let kind = r.one(if PLANTED { &[4, 4, 4, 1, 5, 6, 7, 8] } else { &[0, 0, 0, 0, 1, 1, 2, 3] });
        // A flat top is asked for on a level way alone.
        let axis = if kind == 7 { r.one(&[Axis::X, Axis::Z]) } else { r.one(&[Axis::X, Axis::Y, Axis::Z]) };
        Ask { kind, axis, by, boxes }
    }
}
