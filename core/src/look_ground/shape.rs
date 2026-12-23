//! The drawn shape as polygons. An unmarked voxel draws what the field fills of its cube, a marked one a whole cube
//! or nothing, and what a mark lays bare is drawn as a face of the cube it lies on. `check` proves that they close:
//! every edge is walked once each way, which leaves no hole, and no face lies twice.

use std::collections::HashMap;

use super::field::{CELL, Field, STAGE_LOW, STAGE_SIZE, corners, normal_of};
use super::rules::{Mark, Stuff};
use super::{Place, SEED, SIDES, STAGE, World, add};
use crate::world::worldgen::plot_building;

pub type Point = [f64; 3];

/// Points nearer than this are one, in voxels.
const NEAR: f64 = 1e-4;

/// What a polygon is a piece of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The ground as it grew: a piece of a facet.
    Facet(u32),
    /// A face of a voxel of natural ground, laid bare by a cut or raised by a mark: the solid voxel and the side.
    Cut { solid: Place, side: Place, whole: bool },
    /// A face of a block that was built.
    Built { stuff: Stuff, solid: Place, side: Place },
}

/// A polygon, by its corners in `Shape::points`, seen from outside against the clock.
#[derive(Clone, Debug)]
pub struct Poly {
    pub kind: Kind,
    pub corners: Vec<u32>,
    /// Its corners' triangles.
    pub triangles: Vec<[u32; 3]>,
}

/// The ground's plane in one tetrahedron, whole: what its pieces take their colour from.
#[derive(Clone, Copy, Debug)]
pub struct Facet {
    pub cell: Place,
    pub tetra: u8,
    pub middle: Point,
    pub normal: Point,
    /// How level the land lies there without the noise.
    pub level: f64,
    /// The crossed edges it hangs between, as `Shape::crossings` counts them, and how many.
    pub edges: [u32; 4],
    pub count: u8,
}

#[derive(Default)]
pub struct Shape {
    pub points: Vec<Point>,
    /// The points as drawn: rough-hewn, or where they are.
    pub drawn: Vec<Point>,
    pub polys: Vec<Poly>,
    pub facets: Vec<Facet>,
    /// How many of the lattice's edges the surface crosses.
    pub crossings: u32,
    /// The stage's marks, those of its buildings among them.
    pub marks: HashMap<Place, Mark>,
}

pub fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: Point, b: Point) -> Point {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn long(a: Point) -> f64 {
    dot(a, a).sqrt()
}
fn between(a: Point, b: Point, t: f64) -> Point {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}
fn point(p: Place) -> Point {
    p.map(f64::from)
}

/// The part of the polygon where `depth`, given at its corners, is above zero.
fn cut(poly: &[Point], depth: &[f64]) -> Vec<Point> {
    let mut out = Vec::with_capacity(poly.len() + 1);
    for i in 0..poly.len() {
        let j = (i + 1) % poly.len();
        if depth[i] > 0.0 {
            out.push(poly[i]);
        }
        if (depth[i] > 0.0) != (depth[j] > 0.0) {
            out.push(between(poly[i], poly[j], depth[i] / (depth[i] - depth[j])));
        }
    }
    out
}

/// The polygon's part on the low (`sign` -1) or the high (1) side of a plane across `axis`.
fn slice(poly: &[Point], axis: usize, at: f64, sign: f64) -> Vec<Point> {
    let depth: Vec<f64> = poly.iter().map(|p| (p[axis] - at) * sign).collect();
    cut(poly, &depth)
}

/// The welded points, found by place.
#[derive(Default)]
struct Weld {
    slots: HashMap<Place, Vec<u32>>,
}

impl Weld {
    fn slot(p: Point) -> Place {
        p.map(|c| (c * 8.0).floor() as i32)
    }

    fn add(&mut self, points: &mut Vec<Point>, p: Point) -> u32 {
        let low = Self::slot(p.map(|c| c - NEAR));
        let high = Self::slot(p.map(|c| c + NEAR));
        for x in low[0]..=high[0] {
            for y in low[1]..=high[1] {
                for z in low[2]..=high[2] {
                    for &i in self.slots.get(&[x, y, z]).into_iter().flatten() {
                        if long(sub(points[i as usize], p)) < NEAR {
                            return i;
                        }
                    }
                }
            }
        }
        points.push(p);
        self.slots.entry(Self::slot(p)).or_default().push(points.len() as u32 - 1);
        points.len() as u32 - 1
    }
}

/// The untouched ground's facets, every one of the stage.
fn facets(field: &Field) -> (Vec<Facet>, Vec<Vec<Point>>, u32) {
    let (low, size) = (STAGE_LOW.map(|c| c / CELL), STAGE_SIZE.map(|c| c / CELL));
    let mut edges: HashMap<(Place, Place), u32> = HashMap::new();
    let (mut out, mut polys) = (Vec::new(), Vec::new());
    for z in 0..size[2] {
        for x in 0..size[0] {
            for y in 0..size[1] {
                let cell = add(low, [x, y, z]);
                let first = field.node(cell) > 0.0;
                if (1..8).all(|k| (field.node(add(cell, [k & 1, k >> 1 & 1, k >> 2])) > 0.0) == first) {
                    continue;
                }
                for t in 0..6 {
                    let nodes = corners(cell, t);
                    let depth = nodes.map(|n| field.node(n));
                    let (ground, air): (Vec<usize>, Vec<usize>) = (0..4).partition(|&i| depth[i] > 0.0);
                    let pairs: Vec<(usize, usize)> = match (ground.len(), air.len()) {
                        (1, 3) | (3, 1) => ground.iter().flat_map(|&g| air.iter().map(move |&a| (g, a))).collect(),
                        (2, 2) => {
                            vec![(ground[0], air[0]), (ground[0], air[1]), (ground[1], air[1]), (ground[1], air[0])]
                        }
                        _ => continue,
                    };
                    let mut poly = Vec::new();
                    let mut hung = [0; 4];
                    for (i, &(a, b)) in pairs.iter().enumerate() {
                        let (a, b) = (a.min(b), a.max(b));
                        let count = edges.len() as u32;
                        hung[i] = *edges.entry((nodes[a], nodes[b])).or_insert(count);
                        let place = |n: usize| point(nodes[n].map(|c| c * CELL));
                        poly.push(between(place(a), place(b), depth[a] / (depth[a] - depth[b])));
                    }
                    let normal = normal_of(depth, t);
                    let around = cross(sub(poly[1], poly[0]), sub(poly[2], poly[0]));
                    if dot(around, normal) < 0.0 {
                        poly.reverse();
                    }
                    let mut middle = [0.0; 3];
                    for p in &poly {
                        middle = [0, 1, 2].map(|i| middle[i] + p[i] / poly.len() as f64);
                    }
                    let level = normal_of(nodes.map(|n| field.calm_node(n)), t)[1];
                    out.push(Facet {
                        cell,
                        tetra: t as u8,
                        middle,
                        normal,
                        level,
                        edges: hung,
                        count: poly.len() as u8,
                    });
                    polys.push(poly);
                }
            }
        }
    }
    (out, polys, edges.len() as u32)
}

/// The marks of the stage, those of its buildings among them.
fn marks(world: &World) -> HashMap<Place, Mark> {
    let mut out = HashMap::new();
    for pz in STAGE_LOW[2] >> 7..=(STAGE_LOW[2] + STAGE_SIZE[2]) >> 7 {
        for px in STAGE_LOW[0] >> 7..=(STAGE_LOW[0] + STAGE_SIZE[0]) >> 7 {
            let Some(b) = plot_building(&STAGE, SEED, px, pz) else { continue };
            for y in b.base - STAGE.shape.foundation..=b.top {
                for z in b.min_z..b.max_z {
                    for x in b.min_x..b.max_x {
                        if let Some(mark) = world.mark([x, y, z]) {
                            out.insert([x, y, z], mark);
                        }
                    }
                }
            }
        }
    }
    out.extend(world.marks.iter().map(|(&v, &m)| (v, m)));
    out.retain(|v, _| (0..3).step_by(2).all(|i| (0..STAGE_SIZE[i]).contains(&(v[i] - STAGE_LOW[i]))));
    out
}

/// Gives `out` the pieces of a polygon that lie in unmarked voxels of the box, halving it where it is mixed.
fn unmarked(marks: &HashMap<Place, Mark>, poly: Vec<Point>, low: Place, size: Place, out: &mut Vec<Vec<Point>>) {
    if poly.len() < 3 {
        return;
    }
    let all = (size[0] * size[1] * size[2]) as usize;
    let mut marked = 0;
    for z in 0..size[2] {
        for y in 0..size[1] {
            marked += (0..size[0]).filter(|&x| marks.contains_key(&add(low, [x, y, z]))).count();
        }
    }
    if marked == 0 {
        out.push(poly);
    } else if marked < all {
        let axis = (0..3).fold(0, |m, i| if size[i] > size[m] { i } else { m });
        let mut half = size;
        half[axis] /= 2;
        let mut upper = low;
        upper[axis] += half[axis];
        let at = f64::from(upper[axis]);
        unmarked(marks, slice(&poly, axis, at, -1.0), low, half, out);
        unmarked(marks, slice(&poly, axis, at, 1.0), upper, half, out);
    }
}

/// The face of voxel `v` toward `side`, seen from there, and which of its corners the field's cut turns at: the
/// field is linear over the face, or over each half of it along the diagonal from its low corner.
pub(super) fn face(v: Place, side: Place) -> ([Place; 4], bool) {
    let a = side.iter().position(|&c| c != 0).unwrap_or(0);
    let (b, c) = ((a + 1) % 3, (a + 2) % 3);
    let mut base = v;
    base[a] += i32::from(side[a] > 0);
    let at = |i: i32, j: i32| {
        let mut p = base;
        p[b] += i;
        p[c] += j;
        p
    };
    let halved = v[b].rem_euclid(CELL) == v[c].rem_euclid(CELL);
    (
        if side[a] > 0 { [at(0, 0), at(1, 0), at(1, 1), at(0, 1)] } else { [at(0, 0), at(0, 1), at(1, 1), at(1, 0)] },
        halved,
    )
}

/// The part of the face of `v` toward `side` that the field fills, or that it leaves open.
fn face_part(field: &Field, v: Place, side: Place, filled: bool) -> Vec<Vec<Point>> {
    let (at, halved) = face(v, side);
    let at = at.map(point);
    let depth = at.map(|p| if filled { field.at(p) } else { -field.at(p) });
    if depth.iter().all(|&d| d > 0.0) {
        return vec![at.to_vec()];
    }
    let halves: &[&[usize]] = if halved { &[&[0, 1, 2], &[0, 2, 3]] } else { &[&[0, 1, 2, 3]] };
    halves
        .iter()
        .map(|half| {
            let poly: Vec<Point> = half.iter().map(|&i| at[i]).collect();
            cut(&poly, &half.iter().map(|&i| depth[i]).collect::<Vec<_>>())
        })
        .filter(|p| p.len() > 2)
        .collect()
}

impl Shape {
    /// The stage as drawn. `rough` is how far a cut's corners are moved for the eye, in voxels.
    pub fn new(world: &World, rough: f64) -> Self {
        let marks = marks(world);
        let (facets, base, crossings) = facets(&world.field);
        let mut touched: HashMap<Place, ()> = HashMap::new();
        for v in marks.keys() {
            touched.insert(v.map(|c| c.div_euclid(CELL)), ());
        }
        let mut loose: Vec<(Kind, Vec<Point>)> = Vec::new();
        for (i, poly) in base.into_iter().enumerate() {
            let (kind, cell) = (Kind::Facet(i as u32), facets[i].cell);
            if touched.contains_key(&cell) {
                let mut pieces = Vec::new();
                unmarked(&marks, poly, cell.map(|c| c * CELL), [CELL; 3], &mut pieces);
                loose.extend(pieces.into_iter().map(|p| (kind, p)));
            } else {
                loose.push((kind, poly));
            }
        }
        let mut order: Vec<Place> = marks.keys().copied().collect();
        order.sort_unstable();
        for v in order {
            for side in SIDES {
                let beside = add(v, side);
                let kind = |stuff, solid, side, whole| match stuff {
                    Stuff::Ground => Kind::Cut { solid, side, whole },
                    stuff => Kind::Built { stuff, solid, side },
                };
                let outside = (0..3).step_by(2).any(|i| !(0..STAGE_SIZE[i]).contains(&(beside[i] - STAGE_LOW[i])));
                match (marks[&v], marks.get(&beside)) {
                    _ if outside => {}
                    (Mark::Whole(stuff), Some(Mark::Nothing)) => {
                        loose.push((kind(stuff, v, side, true), face(v, side).0.map(point).to_vec()));
                    }
                    (Mark::Whole(stuff), None) => {
                        let parts = face_part(&world.field, v, side, false);
                        loose.extend(parts.into_iter().map(|p| (kind(stuff, v, side, true), p)));
                    }
                    (Mark::Nothing, None) => {
                        let back = side.map(|c| -c);
                        let parts = face_part(&world.field, beside, back, true);
                        loose.extend(parts.into_iter().map(|p| (kind(Stuff::Ground, beside, back, false), p)));
                    }
                    _ => {}
                }
            }
        }
        let mut shape = Self { facets, crossings, ..Self::default() };
        shape.weld(loose, &touched);
        shape.roughen(&world.field, rough);
        shape.triangulate();
        shape.marks = marks;
        shape
    }

    /// Joins the polygons' corners into points, and gives each edge the points that others end on it.
    fn weld(&mut self, loose: Vec<(Kind, Vec<Point>)>, touched: &HashMap<Place, ()>) {
        let mut weld = Weld::default();
        // The points near a mark, by voxel: only there does one polygon's edge end on another's.
        let mut near: HashMap<Place, Vec<u32>> = HashMap::new();
        let mut added = Vec::new();
        for (kind, poly) in loose {
            let mut around: Vec<u32> = Vec::with_capacity(poly.len());
            for p in poly {
                let i = weld.add(&mut self.points, p);
                if added.len() <= i as usize {
                    added.push(());
                    near.entry(p.map(|c| c.floor() as i32)).or_default().push(i);
                }
                if around.last() != Some(&i) && around.first() != Some(&i) {
                    around.push(i);
                }
            }
            if around.len() > 2 {
                self.polys.push(Poly { kind, corners: around, triangles: Vec::new() });
            }
        }
        let calm = |a: Point, b: Point| {
            let low = [0, 1, 2].map(|i| ((a[i].min(b[i]) - NEAR) / f64::from(CELL)).floor() as i32);
            let high = [0, 1, 2].map(|i| ((a[i].max(b[i]) + NEAR) / f64::from(CELL)).floor() as i32);
            (low[0]..=high[0])
                .all(|x| (low[1]..=high[1]).all(|y| (low[2]..=high[2]).all(|z| !touched.contains_key(&[x, y, z]))))
        };
        for poly in &mut self.polys {
            let mut with = Vec::with_capacity(poly.corners.len());
            for i in 0..poly.corners.len() {
                let (from, to) = (poly.corners[i], poly.corners[(i + 1) % poly.corners.len()]);
                let (a, b) = (self.points[from as usize], self.points[to as usize]);
                with.push(from);
                if calm(a, b) {
                    continue;
                }
                let way = sub(b, a);
                let length = long(way);
                let mut on: Vec<(f64, u32)> = Vec::new();
                let low = [0, 1, 2].map(|i| (a[i].min(b[i]) - NEAR).floor() as i32);
                let high = [0, 1, 2].map(|i| (a[i].max(b[i]) + NEAR).floor() as i32);
                for x in low[0]..=high[0] {
                    for y in low[1]..=high[1] {
                        for z in low[2]..=high[2] {
                            for &q in near.get(&[x, y, z]).into_iter().flatten() {
                                let out = sub(self.points[q as usize], a);
                                let t = dot(out, way) / (length * length);
                                if q != from
                                    && q != to
                                    && t > 0.0
                                    && t < 1.0
                                    && long(sub(out, way.map(|c| c * t))) < NEAR
                                {
                                    on.push((t, q));
                                }
                            }
                        }
                    }
                }
                on.sort_by(|a, b| a.0.total_cmp(&b.0));
                with.extend(on.into_iter().map(|(_, q)| q));
            }
            poly.corners = with;
        }
    }

    /// Moves each corner of a cut's voxels by a hash of its place, for the eye alone: none that a built block
    /// shares, and less the nearer it lies to the ground's own surface, so that no cut pokes through the turf.
    fn roughen(&mut self, field: &Field, by: f64) {
        self.drawn = self.points.clone();
        if by <= 0.0 {
            return;
        }
        let mut moves = vec![0u8; self.points.len()];
        for poly in &self.polys {
            for &c in &poly.corners {
                match poly.kind {
                    Kind::Cut { .. } => moves[c as usize] |= 1,
                    Kind::Built { .. } => moves[c as usize] |= 2,
                    Kind::Facet(_) => {}
                }
            }
        }
        for (i, p) in self.points.iter().enumerate() {
            let whole = p.map(f64::round);
            if moves[i] != 1 || long(sub(whole, *p)) > NEAR {
                continue;
            }
            let share = by * (field.at(*p).abs() / 0.5).min(1.0);
            let hash = crate::world::worldgen::mix(SEED, 91, whole[0] as i32, whole[1] as i32, whole[2] as i32);
            for axis in 0..3 {
                self.drawn[i][axis] += share * ((hash >> (16 * axis) & 1023) as f64 / 511.5 - 1.0);
            }
        }
    }

    /// Cuts each polygon into triangles, the broadest first, none without breadth.
    fn triangulate(&mut self) {
        let points = &self.points;
        for poly in &mut self.polys {
            let mut left = poly.corners.clone();
            let at = |i: u32| points[i as usize];
            let breadth = |a: u32, b: u32, c: u32| {
                let (ab, ac, bc) = (sub(at(b), at(a)), sub(at(c), at(a)), sub(at(c), at(b)));
                long(cross(ab, ac)) / long(ab).max(long(ac)).max(long(bc)).powi(2)
            };
            while left.len() > 3 {
                let n = left.len();
                // The ear whose taking leaves the broadest of the two: itself, or the next at its place.
                let quality = |i: usize| {
                    let (a, b, c) = (left[(i + n - 1) % n], left[i], left[(i + 1) % n]);
                    let own = breadth(a, b, c);
                    let rest: Vec<u32> = (0..n).filter(|&j| j != i).map(|j| left[j]).collect();
                    let most = (1..rest.len() - 1).map(|j| breadth(rest[0], rest[j], rest[j + 1])).fold(0.0, f64::max);
                    if most < 1e-7 { 0.0 } else { own }
                };
                let best = (0..n).max_by(|&i, &j| quality(i).total_cmp(&quality(j))).unwrap_or(0);
                let (a, b, c) = (left[(best + n - 1) % n], left[best], left[(best + 1) % n]);
                poly.triangles.push([a, b, c]);
                left.remove(best);
            }
            poly.triangles.push([left[0], left[1], left[2]]);
        }
    }

    /// What is wrong with the shape: how many edges are not walked as often one way as the other, how many
    /// triangles lie on another, and how many have no breadth. The stage's own rim is left out.
    pub fn check(&self) -> Check {
        let mut walked: HashMap<(u32, u32), i32> = HashMap::new();
        let mut twice: HashMap<[u32; 3], u32> = HashMap::new();
        let mut out = Check::default();
        for poly in &self.polys {
            for t in &poly.triangles {
                out.triangles += 1;
                for i in 0..3 {
                    let (a, b) = (t[i], t[(i + 1) % 3]);
                    *walked.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
                }
                let mut sorted = *t;
                sorted.sort_unstable();
                *twice.entry(sorted).or_default() += 1;
                let [a, b, c] = t.map(|i| self.points[i as usize]);
                out.thin += u32::from(long(cross(sub(b, a), sub(c, a))) < 1e-9);
            }
        }
        out.polygons = self.polys.len() as u32;
        out.twice = twice.values().filter(|&&n| n > 1).count() as u32;
        let rim = |p: Point| {
            (0..3).step_by(2).any(|i| {
                (p[i] - f64::from(STAGE_LOW[i])).abs() < NEAR
                    || (p[i] - f64::from(STAGE_LOW[i] + STAGE_SIZE[i])).abs() < NEAR
            })
        };
        for (&(a, b), &way) in &walked {
            let (p, q) = (self.points[a as usize], self.points[b as usize]);
            if way != 0 && !(rim(p) && rim(q)) {
                out.open += 1;
                if out.where_open.len() < 8 {
                    out.where_open.push((p, q));
                }
            }
        }
        out
    }
}

#[derive(Debug, Default)]
pub struct Check {
    pub polygons: u32,
    pub triangles: u32,
    pub open: u32,
    pub twice: u32,
    pub thin: u32,
    pub where_open: Vec<(Point, Point)>,
}
