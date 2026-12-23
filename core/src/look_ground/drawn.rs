//! The stage as the client takes it: its triangles, the ground map's columns, and where a figure stands.

use super::field::{BUMPS, CELL, Field, PUSH, Rough, STAGE_LOW, STAGE_SIZE};
use super::paint::{EARTH, EARTH_LEVEL, ROCK, Sky, TURF, TURF_LEVEL, drift, hash_at, hashed, paint, tone_of, unit};
use super::ramps::ramped;
use super::rules::Mark;
use super::shape::{Point, Shape, cross, long, sub};
use super::{Place, World, scenes, stage};
use crate::world::worldgen::mix;

/// How far a cut's corners move for the eye where it is rough-hewn: a tenth of a metre, in voxels.
const ROUGH: f64 = 0.2;
/// The word's bit for ground past the stage, where the map holds no shadow.
const PAST: u32 = 1 << 16;
/// The land drawn past the stage's rim, for the eye alone: how far, and its cells, in voxels.
const FAR: i32 = 512;
const WIDE: i32 = 8;
/// The side of a patch by which a place's triangles are found, in voxels.
const PATCH: i32 = 4;

/// By the ground map's order, each column at its place round the map's side.
#[derive(Default)]
pub struct Drawn {
    /// 16 floats a corner (`Painted::corners`).
    pub corners: Vec<f32>,
    /// The height of each column's drawn top, in voxels.
    pub heights: Vec<f32>,
    /// What the ground is made of at each column, 255 where a mark is near.
    pub grown: Vec<u8>,
    /// How the top's four corners lie from its low corner, as the tufts read them.
    pub moved: Vec<[u32; 4]>,
    sky: Option<Sky>,
    /// The triangles over each patch of `PATCH` columns a side, by the triangle's number.
    over: Vec<Vec<u32>>,
}

impl Drawn {
    /// `options` are words: `plain` for the untouched ground, `rough` for rough-hewn cuts, `ramps` for the same voxels
    /// as blocks with ramps, `push=` and `bumps=` for another throw of the noise and another share of the small bumps,
    /// and `mixed` for both by how steeply the land leans.
    pub fn new(options: &str) -> Self {
        let has = |word: &str| options.split_whitespace().any(|o| o == word);
        let value = |name: &str| options.split_whitespace().find_map(|o| o.strip_prefix(name)?.parse::<f64>().ok());
        let own;
        let world = if has("plain") || has("mixed") || value("push=").is_some() || value("bumps=").is_some() {
            let even = Rough::Even { push: value("push=").unwrap_or(PUSH), bumps: value("bumps=").unwrap_or(BUMPS) };
            let field = Field::by(super::SEED, if has("mixed") { Rough::Leaning } else { even });
            let acts = if has("plain") { Vec::new() } else { scenes::acts(&field) };
            own = World::new(field, &acts);
            &own
        } else {
            stage()
        };
        let shape = Shape::new(world, if has("rough") { ROUGH } else { 0.0 });
        let sides = (STAGE_SIZE[0] * STAGE_SIZE[2]) as usize;
        let mut out =
            Self { heights: vec![0.0; sides], grown: vec![255; sides], moved: vec![[0; 4]; sides], ..Self::default() };
        // By column, the drawn height at its middle and at its corners 00, 01, 10 and 11 by (x, z).
        let tops: Vec<(f64, [f64; 4])>;
        let (grown, sky) = if has("ramps") {
            let ramped = ramped(world, &shape);
            (out.corners, tops) = (ramped.corners, ramped.tops);
            (ramped.grown, ramped.sky)
        } else {
            let painted = paint(&world.field, &shape);
            out.corners = painted.corners;
            tops = columns(world, &shape, &painted.sky);
            (painted.grown, painted.sky)
        };
        for (own, (height, around)) in tops.into_iter().enumerate() {
            let (x, z) = (own as i32 % STAGE_SIZE[0] + STAGE_LOW[0], own as i32 / STAGE_SIZE[0] + STAGE_LOW[2]);
            let at = ((z & 511) * 512 + (x & 511)) as usize;
            let made = grown[own];
            out.heights[at] = height as f32;
            out.grown[at] = made;
            // The corners in the order of the map's: (z, x) 00, 10, 11, 01.
            for (k, c) in [0, 1, 3, 2].into_iter().enumerate() {
                let up = ((around[c] - height) * 128.0).round().clamp(-511.0, 511.0) as i32 as u32 & 1023;
                let bit = if k % 2 == 0 { made & 1 } else { made >> 1 & 1 };
                out.moved[at][k] = up << 10 | u32::from(bit) << 31;
            }
        }
        far(&world.field, &mut out.corners);
        out.sky = Some(sky);
        out.find();
        out
    }

    /// Lists the stage's triangles by the patches they lie over.
    fn find(&mut self) {
        let wide = STAGE_SIZE[0] / PATCH;
        self.over = vec![Vec::new(); (wide * wide) as usize];
        for (i, t) in self.corners.as_chunks::<48>().0.iter().enumerate() {
            let span = |k: usize| {
                let of = [t[k], t[k + 16], t[k + 32]].map(|c| (c as f64 - f64::from(STAGE_LOW[k])) / f64::from(PATCH));
                let low = of.iter().copied().fold(f64::MAX, f64::min) - 1e-3;
                let high = of.iter().copied().fold(f64::MIN, f64::max) + 1e-3;
                (low.floor() as i32).max(0)..=(high.floor() as i32).min(wide - 1)
            };
            for (z, x) in span(2).flat_map(|z| span(0).map(move |x| (z, x))) {
                self.over[(z * wide + x) as usize].push(i as u32);
            }
        }
    }

    /// The highest drawn floor of the stage at a place that is not above `from`, all in voxels.
    pub fn floor(&self, x: f64, z: f64, from: f64) -> f64 {
        let mut best = f64::NEG_INFINITY;
        let patch = |c: f64, k: usize| (c.floor() as i32 - STAGE_LOW[k]).clamp(0, STAGE_SIZE[k] - 1) / PATCH;
        let triangles = self.corners.as_chunks::<48>().0;
        for &i in &self.over[(patch(z, 2) * (STAGE_SIZE[0] / PATCH) + patch(x, 0)) as usize] {
            let t = &triangles[i as usize];
            let p = [0, 1, 2].map(|k| [0, 1, 2].map(|i| f64::from(t[k * 16 + i])));
            let whole = (p[1][0] - p[0][0]) * (p[2][2] - p[0][2]) - (p[2][0] - p[0][0]) * (p[1][2] - p[0][2]);
            // Seen from above, what faces up goes round this way.
            if whole > -1e-9 {
                continue;
            }
            let b = ((x - p[0][0]) * (p[2][2] - p[0][2]) - (p[2][0] - p[0][0]) * (z - p[0][2])) / whole;
            let c = ((p[1][0] - p[0][0]) * (z - p[0][2]) - (x - p[0][0]) * (p[1][2] - p[0][2])) / whole;
            if b < -1e-6 || c < -1e-6 || b + c > 1.0 + 1e-6 {
                continue;
            }
            let y = p[0][1] + b * (p[1][1] - p[0][1]) + c * (p[2][1] - p[0][1]);
            if y <= from && y > best {
                best = y;
            }
        }
        best
    }

    /// The sky's light in the air at a place, 0 to 15.
    pub fn sky(&self, p: Point) -> f32 {
        self.sky.as_ref().map_or(15.0, |s| s.on(p, [0.0, 0.0, 0.0]))
    }
}

/// The facets' tops by column: the height drawn over its middle, and at its corners.
fn columns(world: &World, shape: &Shape, sky: &Sky) -> Vec<(f64, [f64; 4])> {
    let (sx, sz) = (STAGE_SIZE[0], STAGE_SIZE[2]);
    (0..sz)
        .flat_map(|z| (0..sx).map(move |x| (x + STAGE_LOW[0], z + STAGE_LOW[2])))
        .map(|(x, z)| {
            let top = sky.top([x, 0, z]);
            if let Some(Mark::Whole(_)) = shape.marks.get(&[x, top, z]) {
                return (f64::from(top) + 1.0, [f64::from(top) + 1.0; 4]);
            }
            let at = |dx: f64, dz: f64, from| surface(&world.field, [f64::from(x) + dx, f64::from(z) + dz], from);
            let low = f64::from(top) - 3.0;
            (
                at(0.5, 0.5, f64::from(top) + 0.5),
                [at(0.0, 0.0, low), at(0.0, 1.0, low), at(1.0, 0.0, low), at(1.0, 1.0, low)],
            )
        })
        .collect()
}

/// The height the field ends at over a place, going up from `from`, which it fills.
fn surface(field: &Field, at: [f64; 2], from: f64) -> f64 {
    let depth = |y: f64| field.at([at[0], y, at[1]]);
    let mut low = from;
    while depth(low) <= 0.0 {
        low -= 0.5;
    }
    let mut high = low + 0.5;
    while depth(high) > 0.0 {
        (low, high) = (high, high + 0.5);
    }
    for _ in 0..14 {
        let mid = (low + high) / 2.0;
        if depth(mid) > 0.0 { low = mid } else { high = mid }
    }
    high
}

/// The land past the stage's rim, as a coarse skin of its relief: what stands on the horizon.
fn far(field: &Field, out: &mut Vec<f32>) {
    let low = [STAGE_LOW[0], STAGE_LOW[2]];
    let size = STAGE_SIZE[0];
    let inside = |x: i32, z: i32, by: i32| {
        (low[0] + by..=low[0] + size - by).contains(&x) && (low[1] + by..=low[1] + size - by).contains(&z)
    };
    let height = |x: i32, z: i32| field.relief(f64::from(x), f64::from(z));
    let node = |x: i32, z: i32| -> Point {
        let noise = (mix(super::SEED, 78, x, 0, z) & 1023) as f64 / 511.5 - 1.0;
        // It dips under the stage's own ground along the rim.
        [f64::from(x), height(x, z) + 0.8 * noise - if inside(x, z, 0) { 3.0 } else { 0.0 }, f64::from(z)]
    };
    let cells = (size + 2 * FAR) / WIDE;
    for (i, j) in (0..cells).flat_map(|j| (0..cells).map(move |i| (i, j))) {
        let (x, z) = (low[0] - FAR + i * WIDE, low[1] - FAR + j * WIDE);
        if inside(x, z, WIDE) && inside(x + WIDE, z + WIDE, WIDE) {
            continue;
        }
        let p = [node(x, z), node(x, z + WIDE), node(x + WIDE, z + WIDE), node(x + WIDE, z)];
        for (half, t) in [[p[0], p[1], p[2]], [p[0], p[2], p[3]]].into_iter().enumerate() {
            let around = cross(sub(t[1], t[0]), sub(t[2], t[0]));
            let normal = around.map(|c| c / long(around));
            let middle = [0, 1, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0);
            let (mx, mz) = (middle[0] as i32, middle[2] as i32);
            let slope = [height(mx + 10, mz) - height(mx - 10, mz), height(mx, mz + 10) - height(mx, mz - 10)]
                .map(|d| d / 20.0);
            let level = (1.0 / (1.0 + slope[0] * slope[0] + slope[1] * slope[1]).sqrt()) as f32;
            let place: Place = [x + half as i32, 0, z];
            let h = hashed(hash_at(place));
            let broad = drift(middle[0] as f32 / 26.0, middle[2] as f32 / 26.0);
            let level = level + 0.12 * (broad - 0.5);
            let made = match level {
                l if l < EARTH_LEVEL => ROCK,
                l if l > TURF_LEVEL && broad > 0.35 => TURF,
                _ => EARTH,
            };
            let tone = u32::from(tone_of(made, broad));
            let word = u32::from(made) | tone << 2 | tone << 4 | 3 << 8 | PAST;
            for c in t {
                out.extend([c, normal, middle].concat().into_iter().map(|v| v as f32));
                out.extend([15.0, 3.0, word as f32, unit(h) * 2.0 - 1.0, unit(hashed(h ^ 5)) * 2.0 - 1.0, 0.0, 0.0]);
            }
        }
    }
    const { assert!(WIDE % CELL == 0) };
}
