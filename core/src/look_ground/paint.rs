//! What each facet is made of, by the study's own rules (client/src/look_facets.c), and the light that reaches it:
//! the sky's by the sim's rule over the stage's voxels, and how open each corner is among the drawn shapes.

use std::collections::{HashMap, VecDeque};

use super::field::{CELL, Field, STAGE_LOW, STAGE_SIZE};
use super::rules::{Mark, Stuff};
use super::shape::{Kind, Point, Shape, cross, dot, long, sub};
use super::{Place, SIDES, add};

pub(super) const TURF: u8 = 0;
pub(super) const EARTH: u8 = 1;
pub(super) const ROCK: u8 = 2;

/// The study's numbers for the mood halfway between its two (halfway.tune).
pub(super) const TURF_LEVEL: f32 = 0.835;
pub(super) const EARTH_LEVEL: f32 = 0.735;
const BARE: f32 = 0.35;
const CREST: f32 = 0.10;
const PATCH_AT: f32 = 21.0;
const DRY_FROM: f32 = 0.56;
const LAND: usize = 22;

pub(super) fn hashed(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ x >> 16
}

pub(super) fn hash_at(p: Place) -> u32 {
    hashed(((p[0] & 511) as u32) + 512 * ((p[2] & 511) as u32) + 262_144 * ((p[1] & 4095) as u32))
}

pub(super) fn unit(h: u32) -> f32 {
    (h & 0xffff) as f32 / 65535.0
}

pub(super) fn drift(x: f32, y: f32) -> f32 {
    let (bx, by) = (x.floor(), y.floor());
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (smooth(x - bx), smooth(y - by));
    let v = |i: i32, j: i32| unit(hashed(((bx as i32 + i) & 63) as u32 + 64 * ((by as i32 + j) & 63) as u32 + 77));
    (v(0, 0) * (1.0 - fx) + v(1, 0) * fx) * (1.0 - fy) + (v(0, 1) * (1.0 - fx) + v(1, 1) * fx) * fy
}

/// A facet's coat, its tones near by and far off, and its own shifts of value and hue.
#[derive(Clone, Copy, Debug)]
pub struct Coat {
    pub made: u8,
    pub near: u8,
    pub off: u8,
    pub by: [f32; 2],
}

pub(super) fn tone_of(made: u8, pick: f32) -> u8 {
    let (full, half) = match made {
        TURF => (DRY_FROM, DRY_FROM - 0.14),
        EARTH => (0.55, 0.42),
        _ => (0.60, 0.45),
    };
    if pick > full { 2 } else { u8::from(pick > half) }
}

/// The coats of the untouched ground's facets: no dig changes one.
pub fn coats(field: &Field, shape: &Shape) -> Vec<Coat> {
    let facets = &shape.facets;
    let edges = |i: usize| facets[i].edges[..usize::from(facets[i].count)].iter().map(|&e| e as usize);
    let mut land: Vec<[f32; 2]> = facets.iter().map(|f| [f.level as f32, f.middle[1] as f32]).collect();
    for _ in 0..LAND {
        let mut sums = vec![[0.0f32; 3]; shape.crossings as usize];
        for (i, l) in land.iter().enumerate() {
            for e in edges(i) {
                sums[e] = [sums[e][0] + l[0], sums[e][1] + l[1], sums[e][2] + 1.0];
            }
        }
        for (i, l) in land.iter_mut().enumerate() {
            let count = f32::from(facets[i].count);
            *l = edges(i).fold([0.0; 2], |a, e| {
                [a[0] + sums[e][0] / sums[e][2] / count, a[1] + sums[e][1] / sums[e][2] / count]
            });
        }
    }
    let hash = |i: usize| {
        let cell = facets[i].cell.map(|c| c * CELL);
        hashed(hash_at(cell).wrapping_add(u32::from(facets[i].tetra) * 7919))
    };
    let mut made: Vec<u8> = (0..facets.len())
        .map(|i| {
            let f = &facets[i];
            let [x, y, z] = f.middle.map(|c| c as f32);
            let broad = 0.75 * drift(x / 60.0 + PATCH_AT, z / 60.0 + 4.0) + 0.25 * drift(x / 21.0, z / 21.0 + 31.0);
            let crest = (y - land[i][1]).max(0.0);
            let level = 0.75 * land[i][0] + 0.25 * f.level as f32 - CREST * crest
                + 0.16 * (broad - 0.5)
                + 0.02 * (unit(hashed(hash(i) ^ 23)) - 0.5);
            let under = field.relief(f.middle[0], f.middle[2]) - f.middle[1];
            if under > 4.5 || (level < EARTH_LEVEL && under < 2.0) {
                ROCK
            } else if under < 2.0 && level > TURF_LEVEL && broad > BARE {
                TURF
            } else {
                EARTH
            }
        })
        .collect();
    for _ in 0..5 {
        let mut near = vec![[0u32; 4]; shape.crossings as usize];
        for (i, &m) in made.iter().enumerate() {
            for e in edges(i) {
                near[e][usize::from(m)] += 1;
            }
        }
        for (i, m) in made.iter_mut().enumerate() {
            let mut of = [0u32; 4];
            for e in edges(i) {
                (0..4).for_each(|k| of[k] += near[e][k]);
            }
            for k in 0..4 {
                if of[k] > of[usize::from(*m)] {
                    *m = k as u8;
                }
            }
        }
    }
    (0..facets.len())
        .map(|i| {
            let round = |c: f64| c.rem_euclid(512.0) as f32;
            let (x, y, z) = (round(facets[i].middle[0]), facets[i].middle[1] as f32, round(facets[i].middle[2]));
            let broad = if made[i] == ROCK {
                drift(x / 46.0 + y / 26.0, z / 46.0 + y / 26.0)
            } else {
                drift(x / 26.0 + y / 40.0, z / 26.0 + y / 40.0)
            };
            let h = hash(i);
            let own = unit(hashed(h.wrapping_add(11)));
            Coat {
                made: made[i],
                near: tone_of(made[i], broad + 0.22 * (own - broad)),
                off: tone_of(made[i], broad + 0.08 * (own - broad)),
                by: [unit(h) * 2.0 - 1.0, unit(hashed(h.wrapping_add(5))) * 2.0 - 1.0],
            }
        })
        .collect()
}

/// The coat of a face that a cut laid bare: earth in the ground's upper voxels and rock under them, flat to a voxel's
/// face, its tone by broad patches as the ground's is.
pub(super) fn cut_coat(field: &Field, solid: Place, side: Place) -> Coat {
    let made = if field.coat(solid) < 2 { EARTH } else { ROCK };
    let h = hashed(hash_at(solid).wrapping_add((side[0] + 3 * side[1] + 9 * side[2] + 13) as u32 * 7919));
    let own = unit(hashed(h.wrapping_add(11)));
    let [x, y, z] = solid.map(|c| c.rem_euclid(512) as f32);
    let broad = drift(x / 14.0 + y / 11.0, z / 14.0 + y / 11.0 + 9.0);
    let by = [unit(h) - 0.5, unit(hashed(h.wrapping_add(5))) - 0.5];
    let tone = |own_share: f32| tone_of(made, broad + own_share * (own - broad));
    Coat { made, near: tone(0.3), off: tone(0.1), by }
}

/// The coats of the untouched ground, found by the voxel under them.
pub(super) struct Tops<'a> {
    shape: &'a Shape,
    pub coats: Vec<Coat>,
    by_cell: HashMap<Place, Vec<u32>>,
}

impl<'a> Tops<'a> {
    pub fn new(field: &Field, shape: &'a Shape) -> Self {
        let mut by_cell: HashMap<Place, Vec<u32>> = HashMap::new();
        for (i, f) in shape.facets.iter().enumerate() {
            by_cell.entry(f.cell).or_default().push(i as u32);
        }
        Self { shape, coats: coats(field, shape), by_cell }
    }

    /// The coat of the facet nearest over a voxel, which its whole cube wears on top.
    pub fn over(&self, v: Place) -> Option<Coat> {
        let top = [f64::from(v[0]) + 0.5, f64::from(v[1]) + 1.0, f64::from(v[2]) + 0.5];
        let cell = v.map(|c| c.div_euclid(CELL));
        let far = |i: u32| long(sub(self.shape.facets[i as usize].middle, top));
        (-1..=1)
            .flat_map(|y| self.by_cell.get(&add(cell, [0, y, 0])).into_iter().flatten())
            .min_by(|&&a, &&b| far(a).total_cmp(&far(b)))
            .map(|&i| self.coats[i as usize])
    }
}

/// The sky's light over the stage's voxels: 15 above each column's topmost opaque voxel, and one less for each open
/// voxel from there.
pub struct Sky {
    pub tops: Vec<i32>,
    under: HashMap<Place, u8>,
}

/// How far under a column's ground the light is looked for.
const DEEP: i32 = 48;

pub fn column(x: i32, z: i32) -> usize {
    ((x - STAGE_LOW[0]).clamp(0, STAGE_SIZE[0] - 1) + STAGE_SIZE[0] * (z - STAGE_LOW[2]).clamp(0, STAGE_SIZE[2] - 1))
        as usize
}

impl Sky {
    pub fn new(field: &Field, marks: &HashMap<Place, Mark>) -> Self {
        let solid = |v: Place| match marks.get(&v) {
            Some(Mark::Whole(stuff)) => *stuff != Stuff::Window,
            Some(Mark::Nothing) => false,
            None => field.filled(v),
        };
        let mut highest: HashMap<(i32, i32), i32> = HashMap::new();
        for v in marks.keys() {
            let y = highest.entry((v[0], v[2])).or_insert(v[1]);
            *y = v[1].max(*y);
        }
        let mut tops = vec![0; (STAGE_SIZE[0] * STAGE_SIZE[2]) as usize];
        let mut under = HashMap::new();
        for (c, top) in tops.iter_mut().enumerate() {
            let (x, z) = (c as i32 % STAGE_SIZE[0] + STAGE_LOW[0], c as i32 / STAGE_SIZE[0] + STAGE_LOW[2]);
            let ground = field.surface(x, z);
            let mut y = ground.max(highest.get(&(x, z)).copied().unwrap_or(i32::MIN)) + 1;
            while !solid([x, y, z]) {
                y -= 1;
            }
            *top = y;
            for y in ground - DEEP..y {
                if !solid([x, y, z]) {
                    under.insert([x, y, z], 0u8);
                }
            }
        }
        let mut sky = Self { tops, under };
        let mut queue = VecDeque::new();
        let mut first: Vec<Place> = sky.under.keys().copied().collect();
        first.sort_unstable();
        for v in first {
            if SIDES.iter().any(|&s| add(v, s)[1] > sky.top(add(v, s))) {
                sky.under.insert(v, 14);
                queue.push_back(v);
            }
        }
        while let Some(v) = queue.pop_front() {
            let level = sky.under[&v];
            for n in SIDES.map(|s| add(v, s)) {
                if let Some(at) = sky.under.get_mut(&n)
                    && *at + 1 < level
                {
                    *at = level - 1;
                    queue.push_back(n);
                }
            }
        }
        sky
    }

    pub fn top(&self, v: Place) -> i32 {
        self.tops[column(v[0], v[2])]
    }

    /// The level in an open voxel, or none in a solid one.
    pub fn level(&self, v: Place) -> Option<u8> {
        if v[1] > self.top(v) { Some(15) } else { self.under.get(&v).copied() }
    }

    /// The light on a surface at `p` that faces `n`: of the open voxels round the place before it, by how near.
    pub fn on(&self, p: Point, n: Point) -> f32 {
        for out in [0.35, 0.8, 1.3] {
            let q = [0, 1, 2].map(|i| p[i] + n[i] * out - 0.5);
            let low = q.map(|c| c.floor() as i32);
            let (mut sum, mut weight) = (0.0, 0.0);
            for k in 0..8 {
                let step = [k & 1, k >> 1 & 1, k >> 2];
                let share: f64 = (0..3)
                    .map(|i| {
                        let f = q[i] - f64::from(low[i]);
                        if step[i] == 1 { f } else { 1.0 - f }
                    })
                    .product();
                if let Some(level) = self.level(add(low, step)) {
                    sum += share * f64::from(level);
                    weight += share;
                }
            }
            if weight > 0.05 {
                return (sum / weight) as f32;
            }
        }
        0.0
    }
}

/// How open the surface at `p`, facing `n`, is among the drawn shapes: 3 where nothing stands before it, 0 shut in.
fn open(solid_at: &impl Fn(Point) -> bool, p: Point, n: Point) -> f32 {
    let from = [0, 1, 2].map(|i| p[i] + n[i] * 0.06);
    let (mut free, mut all) = (0.0, 0.0);
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                let way = [f64::from(x), f64::from(y), f64::from(z)];
                let length = long(way);
                if length == 0.0 || dot(way, n) / length < 0.15 {
                    continue;
                }
                let share = dot(way, n) / length;
                for (reach, much) in [(0.6, 0.6), (1.3, 0.4)] {
                    let at = [0, 1, 2].map(|i| from[i] + way[i] / length * reach);
                    all += share * much;
                    free += if solid_at(at) { 0.0 } else { share * much };
                }
            }
        }
    }
    (3.0 * free / all) as f32
}

/// The stage as the client draws it.
pub struct Painted {
    /// 16 floats to a corner, three corners to a triangle: its place, what it faces, the middle its sun is asked at,
    /// the sky's light, how open it is, a word of what it is made of, its shifts of value and hue, two spare.
    pub corners: Vec<f32>,
    pub sky: Sky,
    /// What the ground is made of at each column, 255 where a mark is near.
    pub grown: Vec<u8>,
}

/// Gives `out` a triangle in the client's form: lit by the sky and by how open its corners are, its sun asked at
/// `centre`.
#[allow(clippy::too_many_arguments, reason = "a triangle's own parts")]
pub(super) fn lay(
    sky: &Sky,
    solid_at: &impl Fn(Point) -> bool,
    at: [Point; 3],
    normal: Point,
    centre: Point,
    coat: Coat,
    stuff: u32,
    out: &mut Vec<f32>,
) {
    let before = [0, 1, 2].map(|i| (centre[i] + normal[i] * 0.4).floor() as i32);
    let roofed = f64::from(sky.top(before)) > centre[1] + 1.2;
    let axis = (0..3).fold(0, |m, i| if normal[i].abs() > normal[m].abs() { i } else { m });
    let face = 2 * axis as u32 + u32::from(normal[axis] > 0.0);
    let word = u32::from(coat.made)
        | u32::from(coat.near) << 2
        | u32::from(coat.off) << 4
        | u32::from(roofed) << 6
        | face << 8
        | stuff << 12;
    for p in at {
        out.extend([p, normal, centre].concat().into_iter().map(|c| c as f32));
        out.extend([sky.on(p, normal), open(solid_at, p, normal), word as f32]);
        out.extend([coat.by[0], coat.by[1], 0.0, 0.0]);
    }
}

/// What a built block is made of, as the client's word has it.
pub(super) fn built(stuff: Stuff) -> u32 {
    2 + match stuff {
        Stuff::Slab | Stuff::Wall(1) => 3,
        Stuff::Wall(_) => 4,
        Stuff::Window => 9,
        Stuff::Lamp | Stuff::Ground => 5,
    }
}

/// Built blocks take their colour from their stuff.
pub(super) const PLAIN: Coat = Coat { made: 0, near: 0, off: 0, by: [0.0; 2] };

/// A place just off the middle of a voxel's face, where the light on it is asked.
pub(super) fn before(solid: Place, side: Place) -> Point {
    [0, 1, 2].map(|i| f64::from(solid[i]) + 0.5 + 0.8 * f64::from(side[i]))
}

pub fn paint(field: &Field, shape: &Shape) -> Painted {
    let tops = Tops::new(field, shape);
    let coats = &tops.coats;
    let sky = Sky::new(field, &shape.marks);
    let solid_at = |p: Point| match shape.marks.get(&p.map(|c| c.floor() as i32)) {
        Some(Mark::Whole(_)) => true,
        Some(Mark::Nothing) => false,
        None => field.at(p) > 0.0,
    };
    let mut corners = Vec::new();
    for poly in &shape.polys {
        let (coat, stuff, centre) = match poly.kind {
            Kind::Facet(i) => (coats[i as usize], 0, shape.facets[i as usize].middle),
            Kind::Cut { solid, side, whole } => {
                let mut coat = cut_coat(field, solid, side);
                if whole && side == [0, 1, 0] && field.coat(solid) == 0 {
                    coat = tops.over(solid).map_or(coat, |c| Coat { by: coat.by, ..c });
                }
                (coat, 1, before(solid, side))
            }
            Kind::Built { stuff, solid, side } => (PLAIN, built(stuff), before(solid, side)),
        };
        for t in &poly.triangles {
            let at = t.map(|i| shape.drawn[i as usize]);
            let around = cross(sub(at[1], at[0]), sub(at[2], at[0]));
            if long(around) < 1e-9 {
                continue;
            }
            let normal = match poly.kind {
                Kind::Facet(i) => shape.facets[i as usize].normal,
                _ => around.map(|c| c / long(around)),
            };
            lay(&sky, &solid_at, at, normal, centre, coat, stuff, &mut corners);
        }
    }
    let mut grown = vec![255; (STAGE_SIZE[0] * STAGE_SIZE[2]) as usize];
    for (i, f) in shape.facets.iter().enumerate() {
        // Every column whose middle the facet lies over.
        let [x, _, z] = f.cell.map(|c| c * CELL);
        for (dx, dz) in (0..CELL).flat_map(|dx| (0..CELL).map(move |dz| (dx, dz))) {
            let at = [f64::from(x + dx) + 0.5, f64::from(z + dz) + 0.5];
            let fall = (at[0] - f.middle[0]) * f.normal[0] + (at[1] - f.middle[2]) * f.normal[2];
            let y = f.middle[1] - fall / f.normal[1].max(0.05);
            let p = [at[0], y, at[1]].map(|c| c / f64::from(CELL));
            let inside = p.map(|c| c.floor() as i32) == f.cell
                && super::field::tetra([0, 1, 2].map(|i| p[i] - f64::from(f.cell[i]))) == usize::from(f.tetra);
            if inside && f.normal[1] > 0.05 && y + 1.5 > f64::from(sky.top([x + dx, 0, z + dz])) {
                grown[column(x + dx, z + dz)] = coats[i].made;
            }
        }
    }
    for v in shape.marks.keys() {
        for (dx, dz) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (dx, dz))) {
            grown[column(v[0] + dx, v[2] + dz)] = 255;
        }
    }
    Painted { corners, sky, grown }
}
