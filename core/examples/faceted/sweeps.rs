//! Sweeps and overlaps over the cells that were gathered about one body in a scene. After the scene come what was
//! gathered and what of it may be read (2 × 6 × i32), the limit's squared tangent (u32) and `ASKS` questions, each a
//! byte for what is asked, 0 a sweep, 1 one with the feet drawn up, 2 an overlap and 3 which of three boxes are filled,
//! then the axis (u8), the way asked (i32) and three boxes (3 × 6 × i32), of which the others read the first.
//!
//! On ground the questions follow a body as it walks: each begins where the one before it got to.

use super::cells::Cells;
use super::gathers::about;
use super::scene::{ORIGIN, Scene, along, any_box, write_box};
use super::sweep::{Face, Limit, Sweep};
use super::{Aabb, Axis, METRE, VOXEL};
use crate::drawn::{Case, Rng, fold};

const ASKS: usize = 64;

pub struct Sweeps {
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

impl Case for Sweeps {
    const SEED: u64 = 0x7377_6565_7073;
    const AT_ONCE: usize = 1;

    fn drawn(r: &mut Rng, kind: usize) -> Self {
        let scene = Scene::drawn(r, kind);
        let limit = if scene.ground { 93_080 } else { r.one(&[0, 65_536, 93_080, Limit::MOST_SQUARED_TANGENT]) };
        let (rest, bounds) = if scene.ground || r.to(2) == 0 {
            let body = scene.resting(r);
            (body, about(r, &body))
        } else {
            let any = any_box(r, 6 * METRE, 7 * METRE);
            (any, any)
        };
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

    fn kinds(&self) -> Vec<(&'static str, usize)> {
        let answers: Vec<_> = self.asks.iter().map(|ask| (ask, ask.answer(&self.cells))).collect();
        let of = |name, is: fn(&Ask, i64, i64) -> bool| {
            (name, answers.iter().filter(|(ask, [out, face, ..])| is(ask, *out, *face)).count())
        };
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
        let mut words: Vec<i64> = self.asks.iter().flat_map(|ask| ask.answer(&cells)).collect();
        // Counted by the answers, so read after them.
        words.extend([i64::from(cells.outside()), i64::from(cells.sweeps())]);
        fold(words)
    }

    /// The questions alone.
    fn timed(&self) -> u64 {
        self.asks.iter().fold(0, |sum, ask| {
            let [moved, face, x, y, z] = ask.answer(&self.cells);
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
    fn answer(&self, cells: &Cells) -> [i64; 5] {
        let Self { kind, axis, by, boxes } = self;
        match kind {
            0 => told(cells.sweep(&boxes[0], *axis, *by)),
            1 => told(cells.sweep_raised(&boxes[0], 0, *axis, *by)),
            2 => [cells.overlaps(&boxes[0]).into(), 0, 0, 0, 0],
            _ => [cells.filled(boxes).into(), 0, 0, 0, 0],
        }
    }
}

fn told(sweep: Sweep) -> [i64; 5] {
    let (face, [x, y, z]) = match sweep.met {
        None => (0, [0; 3]),
        Some(Face::Unread) => (1, [0; 3]),
        Some(Face::Cut) => (2, [0; 3]),
        Some(Face::Cube(voxel)) => (3, voxel),
        Some(Face::Facet(grows)) => (4, grows),
        Some(Face::PlantTop | Face::PlantSide(..)) => unreachable!("a scene has no plants"),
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

impl Sweeps {
    /// What a walking body asks next: a way along, its rest on the floor, a step up with its feet drawn up, or a look
    /// at a slide.
    fn walked(&self, r: &mut Rng, rest: Aabb, body: &mut Aabb) -> Ask {
        let inside = (0..3).all(|i| self.within.low[i] < body.low[i] && body.high[i] < self.within.high[i]);
        if !inside || self.cells.overlaps(body) {
            *body = rest;
        }
        let stride = r.within(1, METRE / 4) * r.one(&[1, -1]);
        let level = r.one(&[Axis::X, Axis::Z]);
        let (kind, axis, by) = match r.to(16) {
            0..7 => (0, level, stride),
            7..10 => (0, Axis::Y, -r.one(&[1, 2, METRE / 64, METRE / 8, METRE / 2])),
            10 => (0, Axis::Y, r.within(1, METRE / 2)),
            11..14 => (1, level, stride),
            14 => (2, level, 0),
            _ => (3, level, stride),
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
            _ => {}
        }
        if kind == 0 {
            *body = body.moved(axis, self.cells.sweep(body, axis, by).moved);
        }
        Ask { kind, axis, by, boxes }
    }

    /// Anything, and often about the body or within what was gathered.
    fn any(&self, r: &mut Rng, rest: Aabb) -> Ask {
        let mut boxes = [rest; 3];
        for of in &mut boxes {
            *of = match r.to(4) {
                0 => any_box(r, 6 * METRE, 3 * METRE),
                1 => {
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
        Ask { kind: r.one(&[0, 0, 0, 0, 1, 1, 2, 3]), axis: r.one(&[Axis::X, Axis::Y, Axis::Z]), by, boxes }
    }
}
