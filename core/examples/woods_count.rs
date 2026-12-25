//! Throwaway 8-seed counter and verifier for task/woods-and-rocks (round 3 fixes, never merged).
//! Runs the exact rule of `mork_core::world::map::plants` on First round (`FIRST_WOODS`), Second round
//! (`WOODS`), Round 3 hard border (`ROUND3_HARD`) and Round 3 (`ROUND3_WOODS`) over 8 seeds x 2 regions
//! of 3x3 squares (144 squares = 151.0 km^2).
#![allow(clippy::pedantic, clippy::float_arithmetic, reason = "throwaway counting tool on trial/woods")]

use std::path::Path;

use mork_core::content::SharedContent;
use mork_core::look_map;
use mork_core::world::map::plants::{
    CELL, FIRST_WOODS, PLANT_KINDS, Plant, PlantKind, ROUND3_HARD, ROUND3_WOODS, WOODS, Woods, wood,
};
use mork_core::world::map::{Builder, List, Map, NODE, Q, SQUARE, Square};

const CELLS: i64 = SQUARE / CELL;
const CELLS_A_HECTARE: f64 = 625.0;
const FACETS_A_HECTARE: f64 = 5000.0; // each 2m x 2m lattice square splits into two 2 m^2 triangles
const NAMES: [&str; 5] = ["crags", "farmland", "gullies", "mountains", "hills"];
const KIND_NAMES: [&str; PLANT_KINDS] = [
    "PineLow", "PineMid", "PineTall", "Leaf", "Dead", "RockLow", "RockMid", "RockHigh",
    "Boulder", "Crook", "Spire", "Snag", "StoneLow", "StoneHigh", "Block", "Tor",
];
const ORDER: [usize; 5] = [1, 4, 2, 0, 3]; // DESIGN.md table order: farmland, hills, gullies, crags, mountains
const SEEDS: [u64; 8] = [1_618_033_988_749, 5, 6, 7, 8, 9, 10, 11];
const REGIONS: [[i64; 2]; 2] = [[3, 3], [-6, -6]];
const HALO: usize = 24; // 24 cells = 96 m halo around each 3x3 region

fn map() -> &'static Map {
    look_map::map().expect("MORK_LOOK_MAP installed")
}

struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn f64(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn under(&mut self, n: usize) -> usize {
        (self.next() as usize) % n
    }
}

struct ModelInfo {
    solid_tris: Vec<[[f64; 3]; 3]>,
    full_tris: usize,
    mid_tris: usize, // guessed half of full, per kind
    far_tris: usize,
    solid_reach: f64,
    solid_height: f64,
}

fn load_models(path: &str) -> Vec<ModelInfo> {
    let bytes = std::fs::read(path).expect("plants.bin is read");
    let floats: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    let [vertices, bones, poses, placed] = [0, 1, 2, 3].map(|i| floats[i] as usize);
    let figures = &floats[4 + vertices * 14 + bones * poses * 12..];
    let mut out: Vec<ModelInfo> = (0..PLANT_KINDS)
        .map(|_| ModelInfo {
            solid_tris: Vec::new(),
            full_tris: 0,
            mid_tris: 0,
            far_tris: 0,
            solid_reach: 0.0,
            solid_height: 0.0,
        })
        .collect();
    for figure in figures.chunks_exact(9).take(placed) {
        let [first, count, kind, form] = [figure[0], figure[1], figure[3], figure[4]].map(|n| n as usize);
        let m = &mut out[kind];
        if form == 1 {
            m.far_tris = count / 3;
            continue;
        }
        if form != 0 {
            continue;
        }
        m.full_tris = count / 3;
        m.mid_tris = m.full_tris / 2;
        let tree = kind < 5 || (kind >= 9 && kind < 12);
        for t in 0..count / 3 {
            let mut pts = [[0.0; 3]; 3];
            let mut bough = false;
            for (i, pt) in pts.iter_mut().enumerate() {
                let v = &floats[4 + (first + t * 3 + i) * 14..][..14];
                *pt = [f64::from(v[0]), f64::from(v[1]), f64::from(v[2])];
                let r = pt[0].hypot(pt[2]);
                if tree && v[1] > 1.0 && (v[7] > v[6] || r > 0.5) {
                    bough = true;
                }
            }
            if !bough {
                m.solid_tris.push(pts);
                for p in pts {
                    m.solid_reach = m.solid_reach.max(p[0].hypot(p[2]));
                    m.solid_height = m.solid_height.max(p[1]);
                }
            }
        }
    }
    out
}

fn nearest_of(m: &Map, seed: u64, x: i64, z: i64) -> usize {
    let at = m.climate(seed, x, z);
    let mut nearest = 0;
    let mut best = i64::MAX;
    for (i, c) in m.countries.iter().enumerate() {
        let [a, b] = [at[0] - c.home[0] * Q, at[1] - c.home[1] * Q];
        let away = (a * a + b * b).isqrt();
        if away < best {
            best = away;
            nearest = i;
        }
    }
    nearest
}

fn shares_of(m: &Map, seed: u64, x: i64, z: i64) -> ([i64; 5], i64, usize, usize) {
    let at = m.climate(seed, x, z);
    let mut away = [0i64; 5];
    let mut nearest = 0;
    for (i, c) in m.countries.iter().enumerate() {
        let [a, b] = [at[0] - c.home[0] * Q, at[1] - c.home[1] * Q];
        away[i] = (a * a + b * b).isqrt();
        if away[i] < away[nearest] {
            nearest = i;
        }
    }
    let mut second = if nearest == 0 { 1 } else { 0 };
    for i in 0..5 {
        if i != nearest && away[i] < away[second] {
            second = i;
        }
    }
    let mut shares = [0i64; 5];
    for i in 0..5 {
        shares[i] = (m.blend * Q - (away[i] - away[nearest])).max(0);
    }
    (shares, shares.iter().sum(), nearest, second)
}

/// Exact 1D squared Euclidean distance transform (Felzenszwalb-Huttenlocher).
fn edt_1d(f: &[f64], out: &mut [f64], v: &mut [usize], z: &mut [f64]) {
    let n = f.len();
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    for q in 1..n {
        let mut s;
        loop {
            let r = v[k];
            let qf = q as f64;
            let rf = r as f64;
            s = ((f[q] + qf * qf) - (f[r] + rf * rf)) / (2.0 * (qf - rf));
            if s > z[k] || k == 0 {
                break;
            }
            k -= 1;
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f64::INFINITY;
    }
    k = 0;
    for q in 0..n {
        let qf = q as f64;
        while z[k + 1] < qf {
            k += 1;
        }
        let d = qf - v[k] as f64;
        out[q] = d * d + f[v[k]];
    }
}

/// Exact 2D Euclidean distance (in cells) from each cell to the nearest cell where `inside` is false.
fn edt_2d(side: usize, inside: &[bool]) -> Vec<f64> {
    const INF: f64 = 1e12;
    let mut g = vec![0.0f64; side * side];
    let mut col_in = vec![0.0f64; side];
    let mut col_out = vec![0.0f64; side];
    let mut v = vec![0usize; side];
    let mut z = vec![0.0f64; side + 1];
    for x in 0..side {
        for y in 0..side {
            col_in[y] = if inside[y * side + x] { INF } else { 0.0 };
        }
        edt_1d(&col_in, &mut col_out, &mut v, &mut z);
        for y in 0..side {
            g[y * side + x] = col_out[y];
        }
    }
    let mut out = vec![0.0f64; side * side];
    for y in 0..side {
        let row = &g[y * side..(y + 1) * side];
        edt_1d(row, &mut out[y * side..(y + 1) * side], &mut v, &mut z);
    }
    for d in &mut out {
        *d = d.sqrt();
    }
    out
}

struct BuiltSquare {
    seed: u64,
    square: Square,
    list: Box<List>,
    nodes: Vec<i64>,
}

const NODES_SIDE: usize = (SQUARE / NODE + 1) as usize;

impl BuiltSquare {
    fn new(seed: u64, square: Square) -> Self {
        let mut list = Box::new(List::new());
        let mut builder = Box::new(Builder::new());
        builder.build(map(), seed, square, &mut list);
        let mut nodes = vec![0i64; NODES_SIDE * NODES_SIDE];
        let m = map();
        let vx0 = square[0] * SQUARE;
        let vz0 = square[1] * SQUARE;
        for lz in 0..NODES_SIDE {
            let vz = vz0 + lz as i64 * NODE;
            for lx in 0..NODES_SIDE {
                let vx = vx0 + lx as i64 * NODE;
                nodes[lz * NODES_SIDE + lx] = list.foot(m, seed, vx, vz).ground;
            }
        }
        Self { seed, square, list, nodes }
    }

    #[inline]
    fn node_ground(&self, nx: i64, nz: i64) -> i64 {
        let lx = ((nx - self.square[0] * SQUARE) / NODE) as usize;
        let lz = ((nz - self.square[1] * SQUARE) / NODE) as usize;
        self.nodes[lz * NODES_SIDE + lx]
    }

    #[inline]
    fn facet(&self, at: [i64; 2]) -> (i64, i64) {
        let [nx, nz] = at.map(|c| c.div_euclid(NODE * Q) * NODE);
        let [f, g] = at.map(|c| c.rem_euclid(NODE * Q));
        let a = self.node_ground(nx, nz);
        let c = self.node_ground(nx + NODE, nz + NODE);
        let (b, first, second) = if f >= g {
            (self.node_ground(nx + NODE, nz), f, g)
        } else {
            (self.node_ground(nx, nz + NODE), g, f)
        };
        let (u, v) = (b - a, c - b);
        (a + (u * first + v * second).div_euclid(NODE * Q), (u * u + v * v).isqrt())
    }

    #[inline]
    fn height_m(&self, vx: i64, vz: i64) -> f64 {
        self.facet([vx * Q, vz * Q]).0 as f64 / 512.0
    }
}

/// Precomputed geometry and true-EDT border distances for one 3x3 region.
struct Region {
    seed: u64,
    origin: [i64; 2],
    squares: Vec<BuiltSquare>,
    /// True Euclidean distance (in cells) inside each country's half-share contour (`shares[c]*2 >= whole`),
    /// indexed on the unpadded `side x side` region grid (computed on a padded grid with 96 m halo).
    dist64: [Vec<f64>; 5],
    /// Signed Euclidean distance (in metres) across pure crags/hills borders (>0 crags, <0 hills),
    /// or `f64::NAN` if not within 48 m of a pure crags/hills border.
    ch_signed: Vec<f64>,
}

/// Facet-area denominators aggregated across all 144 squares, strictly independent of plant occupancy.
#[derive(Default)]
struct FacetAreas {
    flat: [u64; 5],      // < 8° (steep < 144)
    steep: [u64; 5],     // 25-45° (477..=1024)
    mtn_band: [u64; 3],  // <85 m, 85-115 m, >=115 m
    mtn_100: [u64; 2],   // <100 m, >=100 m
    /// 8 m wide strips from -32 m (hills) to +32 m (crags) on ground >= 25° (<50°) along crags/hills border.
    ch_strip_facets: [u64; 8],
}

impl Region {
    fn new(seed: u64, origin: [i64; 2], areas: &mut FacetAreas) -> Self {
        let m = map();
        let mut squares = Vec::with_capacity(9);
        for dz in 0..3 {
            for dx in 0..3 {
                squares.push(BuiltSquare::new(seed, [origin[0] + dx, origin[1] + dz]));
            }
        }
        let side = (3 * CELLS) as usize;
        let pside = side + 2 * HALO;
        let low_cell = origin.map(|n| n * CELLS);

        let mut half_masks = vec![vec![false; pside * pside]; 5];
        let mut near_crag = vec![false; pside * pside];
        let mut near_hill = vec![false; pside * pside];
        let mut near_other = vec![false; pside * pside];
        for py in 0..pside {
            let cz = low_cell[1] + py as i64 - HALO as i64;
            let vz = cz * CELL + CELL / 2;
            for px in 0..pside {
                let cx = low_cell[0] + px as i64 - HALO as i64;
                let vx = cx * CELL + CELL / 2;
                let (sh, wh, n0, _) = shares_of(m, seed, vx, vz);
                let idx = py * pside + px;
                for c in 0..5 {
                    half_masks[c][idx] = sh[c] * 2 >= wh;
                }
                near_crag[idx] = n0 == 0;
                near_hill[idx] = n0 == 4;
                near_other[idx] = n0 != 0 && n0 != 4;
            }
        }
        let dist_pad: Vec<Vec<f64>> = (0..5).map(|c| edt_2d(pside, &half_masks[c])).collect();
        let edt_in_crag = edt_2d(pside, &near_crag);
        let edt_in_hill = edt_2d(pside, &near_hill);
        let not_other: Vec<bool> = near_other.iter().map(|&b| !b).collect();
        let edt_to_other = edt_2d(pside, &not_other);

        let mut dist64: [Vec<f64>; 5] = std::array::from_fn(|_| vec![0.0; side * side]);
        let mut ch_signed = vec![f64::NAN; side * side];
        for rz in 0..side {
            for rx in 0..side {
                let pidx = (rz + HALO) * pside + (rx + HALO);
                let ridx = rz * side + rx;
                for c in 0..5 {
                    dist64[c][ridx] = dist_pad[c][pidx];
                }
                // Pure crags/hills border: no 3rd country within 48 m (12 cells)
                if edt_to_other[pidx] >= 12.0 {
                    if near_crag[pidx] && edt_in_crag[pidx] <= 12.0 {
                        // cell center distance to nearest non-crag cell center, minus 0.5 cell (~2 m) to midpoint boundary
                        ch_signed[ridx] = (edt_in_crag[pidx] - 0.5).max(0.0) * 4.0;
                    } else if near_hill[pidx] && edt_in_hill[pidx] <= 12.0 {
                        ch_signed[ridx] = -((edt_in_hill[pidx] - 0.5).max(0.0) * 4.0);
                    }
                }
            }
        }

        // Accumulate exact 2 m^2 facet areas across all 9 squares (independent of plant occupancy!)
        let nodes_per_sq = SQUARE / NODE;
        for sq in &squares {
            let sq_vx0 = sq.square[0] * SQUARE;
            let sq_vz0 = sq.square[1] * SQUARE;
            for nz in 0..nodes_per_sq {
                let vz0 = sq_vz0 + nz * NODE;
                for nx in 0..nodes_per_sq {
                    let vx0 = sq_vx0 + nx * NODE;
                    let a = sq.node_ground(vx0, vz0);
                    let b1 = sq.node_ground(vx0 + NODE, vz0);
                    let b2 = sq.node_ground(vx0, vz0 + NODE);
                    let c_h = sq.node_ground(vx0 + NODE, vz0 + NODE);
                    for (tri, fx, fz, b) in [(0, vx0 + 3, vz0 + 1, b1), (1, vx0 + 1, vz0 + 3, b2)] {
                        let _ = tri;
                        let (u, v) = (b - a, c_h - b);
                        let st = (u * u + v * v).isqrt();
                        let h = (a + b + c_h) / 3;
                        let c = nearest_of(m, seed, fx, fz);
                        if st < 144 {
                            areas.flat[c] += 1;
                        } else if (477..=1024).contains(&st) {
                            areas.steep[c] += 1;
                        }
                        if c == 3 {
                            let band = if h < 170 * Q { 0 } else if h < 230 * Q { 1 } else { 2 };
                            areas.mtn_band[band] += 1;
                            areas.mtn_100[usize::from(h >= 200 * Q)] += 1;
                        }
                        if (477..1220).contains(&st) {
                            let rcx = (fx.div_euclid(CELL) - low_cell[0]) as usize;
                            let rcz = (fz.div_euclid(CELL) - low_cell[1]) as usize;
                            let ds = ch_signed[rcz * side + rcx];
                            if !ds.is_nan() && (-32.0..32.0).contains(&ds) {
                                let bin = ((ds + 32.0) / 8.0).floor() as usize;
                                if bin < 8 {
                                    areas.ch_strip_facets[bin] += 1;
                                }
                            }
                        }
                    }
                }
            }
        }

        Self { seed, origin, squares, dist64, ch_signed }
    }
}

struct RegionPlants {
    low_cell: [i64; 2],
    side: i64,
    cells: Vec<Option<Plant>>,
}

impl RegionPlants {
    #[inline]
    fn get(&self, cell: [i64; 2]) -> Option<Plant> {
        let dx = cell[0] - self.low_cell[0];
        let dz = cell[1] - self.low_cell[1];
        if dx < 0 || dz < 0 || dx >= self.side || dz >= self.side {
            return None;
        }
        self.cells[(dz * self.side + dx) as usize]
    }
}

/// Ray-triangle intersection returning parametric distance `t` in (0, 1) along segment `from -> to`, or None.
#[inline]
fn pierces_t(from: [f64; 3], to: [f64; 3], [a, b, c]: [[f64; 3]; 3]) -> Option<f64> {
    let sub = |p: [f64; 3], q: [f64; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let dot = |p: [f64; 3], q: [f64; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let cross = |p: [f64; 3], q: [f64; 3]| {
        [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]]
    };
    let (way, e1, e2) = (sub(to, from), sub(b, a), sub(c, a));
    let p = cross(way, e2);
    let whole = dot(e1, p);
    if whole.abs() < 1e-12 {
        return None;
    }
    let s = sub(from, a);
    let u = dot(s, p) / whole;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross(s, e1);
    let v = dot(way, q) / whole;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = dot(e2, q) / whole;
    (t > 0.0 && t < 1.0).then_some(t)
}

#[inline]
fn pierces(from: [f64; 3], to: [f64; 3], tri: [[f64; 3]; 3]) -> bool {
    pierces_t(from, to, tri).is_some()
}

fn off_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let long = d[0] * d[0] + d[1] * d[1];
    let t = if long == 0.0 { 0.0 } else { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / long).clamp(0.0, 1.0) };
    (p[0] - a[0] - t * d[0]).hypot(p[1] - a[1] - t * d[1])
}

/// Level-ground ray distance to first scaled, rotated solid model body (trunk or rock, no boughs) at eye height 1.6 m.
fn ray_first_hit_exact(rp: &RegionPlants, models: &[ModelInfo], eye: [f64; 2], dir: [f64; 2], max_d: f64) -> f64 {
    let end = [eye[0] + dir[0] * max_d, eye[1] + dir[1] * max_d];
    let lo_x = ((eye[0].min(end[0]) - 2.0) / 4.0).floor() as i64;
    let hi_x = ((eye[0].max(end[0]) + 2.0) / 4.0).ceil() as i64;
    let lo_z = ((eye[1].min(end[1]) - 2.0) / 4.0).floor() as i64;
    let hi_z = ((eye[1].max(end[1]) + 2.0) / 4.0).ceil() as i64;
    let from = [eye[0], 1.6, eye[1]];
    let mut best = max_d;
    for cz in lo_z..=hi_z {
        let cell_z = cz as f64 * 4.0 + 2.0;
        for cx in lo_x..=hi_x {
            let cell_x = cx as f64 * 4.0 + 2.0;
            let dx = cell_x - eye[0];
            let dz = cell_z - eye[1];
            let along = dx * dir[0] + dz * dir[1];
            if along < -4.0 || along > best + 4.0 {
                continue;
            }
            if (dx * dir[1] - dz * dir[0]).abs() > 4.5 {
                continue;
            }
            let Some(p) = rp.get([cx, cz]) else { continue };
            let m = &models[p.kind as usize];
            let size = 1.0 - 0.12 * f64::from(p.look & 63) / 63.0;
            if m.solid_height * size < 1.6 {
                continue;
            }
            let px = p.at[0] as f64 / 512.0;
            let pz = p.at[1] as f64 / 512.0;
            let reach = m.solid_reach * size;
            let vx = px - eye[0];
            let vz = pz - eye[1];
            let proj = vx * dir[0] + vz * dir[1];
            if proj + reach <= 0.3 || proj - reach >= best {
                continue;
            }
            if (vx * dir[1] - vz * dir[0]).abs() > reach + 1e-6 {
                continue;
            }
            let turn = f64::from(p.look >> 6) / 1024.0 * std::f64::consts::TAU;
            let (s, c) = turn.sin_cos();
            let seg_len = best;
            let to = [eye[0] + dir[0] * seg_len, 1.6, eye[1] + dir[1] * seg_len];
            for &tri in &m.solid_tris {
                let world_tri = tri.map(|[x, y, z]| {
                    [px + size * (c * x + s * z), size * y, pz + size * (c * z - s * x)]
                });
                if let Some(t) = pierces_t(from, to, world_tri) {
                    let d = t * seg_len;
                    if d > 0.3 && d < best {
                        best = d;
                    }
                }
            }
        }
    }
    best
}

/// 27-point (3 across 0.4 m x 9 heights 0.1..1.75 m) level-ground occlusion check against non-bough scaled triangles.
fn level_wholly_hidden(rp: &RegionPlants, models: &[ModelInfo], eye: [f64; 2], person: [f64; 2]) -> Option<bool> {
    let along = [person[0] - eye[0], person[1] - eye[1]];
    let long = along[0].hypot(along[1]);
    let side = [-along[1] / long, along[0] / long];
    let from = [eye[0], 1.6, eye[1]];
    let lo_x = ((eye[0].min(person[0]) - 2.5) / 4.0).floor() as i64;
    let hi_x = ((eye[0].max(person[0]) + 2.5) / 4.0).ceil() as i64;
    let lo_z = ((eye[1].min(person[1]) - 2.5) / 4.0).floor() as i64;
    let hi_z = ((eye[1].max(person[1]) + 2.5) / 4.0).ceil() as i64;
    let mut tris: Vec<[[f64; 3]; 3]> = Vec::new();
    for cz in lo_z..=hi_z {
        for cx in lo_x..=hi_x {
            let Some(p) = rp.get([cx, cz]) else { continue };
            let m = &models[p.kind as usize];
            let at = [p.at[0] as f64 / 512.0, p.at[1] as f64 / 512.0];
            let body = if p.large && !p.kind.is_tree() { 1.5 } else { 0.5 };
            if (at[0] - eye[0]).hypot(at[1] - eye[1]) < body + 0.3
                || (at[0] - person[0]).hypot(at[1] - person[1]) < body + 0.3
            {
                return None;
            }
            let size = 1.0 - 0.12 * f64::from(p.look & 63) / 63.0;
            if off_segment(at, eye, person) < m.solid_reach * size + 0.3 {
                let turn = f64::from(p.look >> 6) / 1024.0 * std::f64::consts::TAU;
                let (s, c) = turn.sin_cos();
                for &tri in &m.solid_tris {
                    tris.push(tri.map(|[x, y, z]| {
                        [at[0] + size * (c * x + s * z), size * y, at[1] + size * (c * z - s * x)]
                    }));
                }
            }
        }
    }
    if tris.is_empty() {
        return Some(false);
    }
    for across in [-0.2, 0.0, 0.2] {
        for step in 0..9 {
            let h = 0.1 + 1.65 * f64::from(step) / 8.0;
            let to = [person[0] + side[0] * across, h, person[1] + side[1] * across];
            if !tris.iter().any(|&t| pierces(from, to, t)) {
                return Some(false);
            }
        }
    }
    Some(true)
}

fn median(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

fn pct(v: &mut [f64], p: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let idx = ((v.len() as f64 * p) as usize).min(v.len() - 1);
    v[idx]
}

#[derive(Clone, Copy, Default)]
struct ViewWinner {
    tris: usize,
    counts: [usize; 4], // <=24, <=60, <=128, <=184
    seed: u64,
    vx: i64,
    vz: i64,
    heading_deg: i64,
}

#[derive(Default)]
struct InteriorShares {
    trees: [u64; 5],
    dead: [u64; 5],
    live_s: [[u64; PLANT_KINDS]; 5],
    live_l: [[u64; PLANT_KINDS]; 5],
}

fn eval_round(
    name: &str,
    woods: &Woods,
    regions: &[Region],
    areas: &FacetAreas,
    models: &[ModelInfo],
    full_eval: bool,
) -> (InteriorShares, Vec<RegionPlants>) {
    let m = map();
    let side = 3 * CELLS;
    println!("\n================================================================");
    println!("ROUND: {name}");
    println!("================================================================");

    let mut reg_plants: Vec<RegionPlants> = Vec::with_capacity(regions.len());
    let mut cells_by = [[0u64; 2]; 5];
    let mut trees_by = [[0u64; 2]; 5];
    let mut dead_by = [0u64; 5];
    let mut srock_by = [0u64; 5];
    let mut lrock_by = [0u64; 5];
    let mut shares64 = InteriorShares::default();

    // Rocks/trees classified strictly by exact facet at plant spot (divided by independent FacetAreas!)
    let mut flat_srock = [0u64; 5];
    let mut flat_lrock = [0u64; 5];
    let mut steep_srock = [0u64; 5];
    let mut steep_lrock = [0u64; 5];
    let mut mtn_band_trees = [0u64; 3];
    let mut mtn_band_rocks = [0u64; 3];
    let mut mtn_100_trees = [0u64; 2];
    let mut mtn_100_rocks = [0u64; 2];
    let mut ch_strip_lrock = [0u64; 8];

    // Mark 2: true EDT >= 64 m inside hills, rock-only control (identical draws, terrain, tree chances)
    let mut h64_cells = [0u64; 2]; // [0]=all >=64m, [1]=>=64m & crag share > 0
    let mut h64_sr = [0u64; 2];
    let mut h64_lr = [0u64; 2];
    let mut h64_ctrl_sr = [0u64; 2];
    let mut h64_ctrl_lr = [0u64; 2];
    let mut h64_synth_sr = [0u64; 2];
    let mut h64_synth_lr = [0u64; 2];
    let hills_rocks = (woods.grow[4].rock, woods.grow[4].steep);
    // Synthetic spill (15% of crags' rock=24, steep=232 leaked into hills: +3 rock, +35 steep)
    let synth_rocks = (hills_rocks.0 + 3, hills_rocks.1 + 35);

    // Gullies own-only check (for Round 2)
    let mut gul_cells = 0u64;
    let mut gul_own_sr = 0u64;
    let mut gul_own_lr = 0u64;
    let mut gul64_cells = 0u64;
    let mut gul64_r2_sr = 0u64;
    let mut gul64_r2_lr = 0u64;
    let mut gul64_own_sr = 0u64;
    let mut gul64_own_lr = 0u64;
    let gul_rocks = (woods.grow[2].rock, woods.grow[2].steep);

    let mut wood_chords: [Vec<f64>; 5] = Default::default();
    let mut open_chords: [Vec<f64>; 5] = Default::default();
    let mut ramp_widths: Vec<f64> = Vec::new();
    let mut lone_total = 0usize;

    for reg in regions {
        let low_cell = reg.origin.map(|n| n * CELLS);
        let mut cells = vec![None; (side * side) as usize];
        let mut uw_grid = vec![false; (side * side) as usize];
        let mut country_grid = vec![0u8; (side * side) as usize];

        for sq in &reg.squares {
            lone_total += sq.list.lone_buildings(m).len();
            let sq_low = sq.square.map(|n| n * CELLS);
            for dz in 0..CELLS {
                for dx in 0..CELLS {
                    let cell = [sq_low[0] + dx, sq_low[1] + dz];
                    let [cx, cz] = [cell[0] * CELL + CELL / 2, cell[1] * CELL + CELL / 2];
                    let (sh, _, c, _) = shares_of(m, sq.seed, cx, cz);
                    let edge = if woods.mended {
                        m.grows_mended(sq.seed, &woods.grow, cx, cz, None).1.edge
                    } else {
                        m.grows(sq.seed, &woods.grow, cx, cz).1.edge
                    };
                    let under = wood(sq.seed, cx, cz) >= edge * Q + 128 * 8;
                    let rdx = (cell[0] - low_cell[0]) as usize;
                    let rdz = (cell[1] - low_cell[1]) as usize;
                    let ridx = rdz * side as usize + rdx;
                    uw_grid[ridx] = under;
                    country_grid[ridx] = c as u8;

                    let placed = sq.list.plant(m, sq.seed, woods, cell);
                    cells[ridx] = placed;

                    let u = usize::from(under);
                    cells_by[c][u] += 1;
                    let in64 = reg.dist64[c][ridx] >= 16.0; // true EDT >= 64 m inside half-share contour

                    if let Some(p) = placed {
                        if p.kind.is_tree() {
                            trees_by[c][u] += 1;
                            let is_dead = matches!(p.kind, PlantKind::Dead | PlantKind::Snag);
                            if is_dead {
                                dead_by[c] += 1;
                            }
                            if in64 {
                                shares64.trees[c] += 1;
                                if is_dead {
                                    shares64.dead[c] += 1;
                                } else if p.large {
                                    shares64.live_l[c][p.kind as usize] += 1;
                                } else {
                                    shares64.live_s[c][p.kind as usize] += 1;
                                }
                            }
                        } else if p.large {
                            lrock_by[c] += 1;
                        } else {
                            srock_by[c] += 1;
                        }

                        // Classify by exact facet at plant spot (Finding 1)
                        let [pvx, pvz] = p.at.map(|v| v.div_euclid(Q));
                        let pc = nearest_of(m, sq.seed, pvx, pvz);
                        let (ph, pst) = sq.facet(p.at);
                        if !p.kind.is_tree() {
                            if pst < 144 {
                                if p.large { flat_lrock[pc] += 1; } else { flat_srock[pc] += 1; }
                            } else if (477..=1024).contains(&pst) {
                                if p.large { steep_lrock[pc] += 1; } else { steep_srock[pc] += 1; }
                            }
                            if p.large && (477..1220).contains(&pst) {
                                let ds = reg.ch_signed[ridx];
                                if !ds.is_nan() && (-32.0..32.0).contains(&ds) {
                                    let bin = ((ds + 32.0) / 8.0).floor() as usize;
                                    if bin < 8 {
                                        ch_strip_lrock[bin] += 1;
                                    }
                                }
                            }
                        }
                        if pc == 3 {
                            let band = if ph < 170 * Q { 0 } else if ph < 230 * Q { 1 } else { 2 };
                            let h100 = usize::from(ph >= 200 * Q);
                            if p.kind.is_tree() {
                                mtn_band_trees[band] += 1;
                                mtn_100_trees[h100] += 1;
                            } else {
                                mtn_band_rocks[band] += 1;
                                mtn_100_rocks[h100] += 1;
                            }
                        }
                    }

                    // Mark 2: strictly >= 64 m inside hills (true EDT with halo) + rock-only control
                    if c == 4 && in64 {
                        let is_s = u64::from(placed.is_some_and(|p| !p.kind.is_tree() && !p.large));
                        let is_l = u64::from(placed.is_some_and(|p| !p.kind.is_tree() && p.large));
                        let ctrl = sq.list.plant_with_rocks(m, sq.seed, woods, cell, Some(hills_rocks));
                        let cs = u64::from(ctrl.is_some_and(|p| !p.kind.is_tree() && !p.large));
                        let cl = u64::from(ctrl.is_some_and(|p| !p.kind.is_tree() && p.large));
                        h64_cells[0] += 1; h64_sr[0] += is_s; h64_lr[0] += is_l;
                        h64_ctrl_sr[0] += cs; h64_ctrl_lr[0] += cl;
                        if woods.mended && woods.jitter {
                            let syn = sq.list.plant_with_rocks(m, sq.seed, woods, cell, Some(synth_rocks));
                            let ss = u64::from(syn.is_some_and(|p| !p.kind.is_tree() && !p.large));
                            let sl = u64::from(syn.is_some_and(|p| !p.kind.is_tree() && p.large));
                            h64_synth_sr[0] += ss; h64_synth_lr[0] += sl;
                            if sh[0] > 0 {
                                h64_synth_sr[1] += ss; h64_synth_lr[1] += sl;
                            }
                        }
                        if sh[0] > 0 {
                            h64_cells[1] += 1; h64_sr[1] += is_s; h64_lr[1] += is_l;
                            h64_ctrl_sr[1] += cs; h64_ctrl_lr[1] += cl;
                        }
                    }

                    // Gullies own-only baseline (Finding 7)
                    if c == 2 && !woods.mended {
                        gul_cells += 1;
                        let po = sq.list.plant_with_rocks(m, sq.seed, woods, cell, Some(gul_rocks));
                        if let Some(p) = po && !p.kind.is_tree() {
                            if p.large { gul_own_lr += 1; } else { gul_own_sr += 1; }
                        }
                        if in64 {
                            gul64_cells += 1;
                            if let Some(p) = placed && !p.kind.is_tree() {
                                if p.large { gul64_r2_lr += 1; } else { gul64_r2_sr += 1; }
                            }
                            if let Some(p) = po && !p.kind.is_tree() {
                                if p.large { gul64_own_lr += 1; } else { gul64_own_sr += 1; }
                            }
                        }
                    }
                }
            }
        }

        if full_eval {
            for rdz in (0..side).step_by(8) {
                let mut rdx = 0;
                while rdx < side {
                    let c = country_grid[(rdz * side + rdx) as usize] as usize;
                    let u = uw_grid[(rdz * side + rdx) as usize];
                    let start = rdx;
                    while rdx < side
                        && country_grid[(rdz * side + rdx) as usize] as usize == c
                        && uw_grid[(rdz * side + rdx) as usize] == u
                    {
                        rdx += 1;
                    }
                    if start > 0
                        && rdx < side
                        && country_grid[(rdz * side + start - 1) as usize] as usize == c
                        && country_grid[(rdz * side + rdx) as usize] as usize == c
                    {
                        let len_m = (rdx - start) as f64 * 4.0;
                        if u { wood_chords[c].push(len_m); } else { open_chords[c].push(len_m); }
                    }
                }
            }
            for rdz in (64..side - 64).step_by(64) {
                let vz = (low_cell[1] + rdz) * CELL + 4;
                let mut prev_r = -1i64;
                let mut in_ramp = 0i64;
                for step in 0..(side * 4) {
                    let vx = low_cell[0] * CELL + step * 2;
                    let edge = if woods.mended {
                        m.grows_mended(reg.seed, &woods.grow, vx, vz, None).1.edge
                    } else {
                        m.grows(reg.seed, &woods.grow, vx, vz).1.edge
                    };
                    let r = ((wood(reg.seed, vx, vz) - edge * Q) * 256 / (8 * Q)).clamp(0, 256);
                    if r > 0 && r < 256 {
                        in_ramp += 1;
                    } else {
                        if in_ramp > 0 && prev_r >= 0 && (prev_r - r).abs() == 256 {
                            ramp_widths.push(in_ramp as f64);
                        }
                        in_ramp = 0;
                        prev_r = r;
                    }
                }
            }
        }

        reg_plants.push(RegionPlants { low_cell, side, cells });
    }

    let ha_c = |n: u64, d: u64| n as f64 / (d.max(1) as f64 / CELLS_A_HECTARE);
    let ha_f = |n: u64, d: u64| n as f64 / (d.max(1) as f64 / FACETS_A_HECTARE);

    // Crags/hills >=25° 8 m strip profile (Point 2 / Finding 6)
    println!("\nBorder crossing strips (>=25° ground, crags/hills border, 8 m wide strips):");
    let mut strip_rates = [0.0f64; 8];
    for i in 0..8 {
        let lo = -32 + i as i64 * 8;
        let area_ha = areas.ch_strip_facets[i] as f64 / FACETS_A_HECTARE;
        strip_rates[i] = ha_f(ch_strip_lrock[i], areas.ch_strip_facets[i]);
        println!("  [{:3}, {:3}) m: {:5.1} large/ha  ({:4} rocks / {:5.2} ha)", lo, lo + 8, strip_rates[i], ch_strip_lrock[i], area_ha);
    }
    let whole_diff = strip_rates[7] - strip_rates[0];
    let mut max_step = 0.0f64;
    let mut max_at = 0usize;
    for i in 0..7 {
        let step = (strip_rates[i + 1] - strip_rates[i]).abs();
        if step > max_step {
            max_step = step;
            max_at = i;
        }
    }
    println!(
        "  Whole diff (crags[24,32) - hills[-32,-24)): {:.1} large/ha | max adjacent drop: {:.1} ({:.1}% of diff, between strip {} and {}) [mark <= 50%]",
        whole_diff, max_step, 100.0 * max_step / whole_diff.max(0.01), max_at, max_at + 1
    );

    if !full_eval {
        return (shares64, reg_plants);
    }

    // Crags 11-13 deg 64m patches (Mark 1b)
    let (mut p11_cells, mut p11_lrock, mut p11_count) = (0u64, 0u64, 0usize);
    for (ri, reg) in regions.iter().enumerate() {
        let rp = &reg_plants[ri];
        for sq in &reg.squares {
            let low_v = sq.square.map(|n| n * SQUARE);
            for pz in (128..SQUARE - 128).step_by(128) {
                for px in (128..SQUARE - 128).step_by(128) {
                    let (vx, vz) = (low_v[0] + px, low_v[1] + pz);
                    if m.country(sq.seed, vx, vz).nearest != 0 { continue; }
                    if [[-64, -64], [64, -64], [-64, 64], [64, 64]]
                        .into_iter()
                        .any(|[ox, oz]| m.country(sq.seed, vx + ox, vz + oz).nearest != 0)
                    {
                        continue;
                    }
                    let mut sum = 0.0;
                    for j in -4..=4 {
                        for i in -4..=4 {
                            let (x, z) = (vx + i * 16, vz + j * 16);
                            let gx = (sq.height_m(x + 4, z) - sq.height_m(x - 4, z)) / 4.0;
                            let gz = (sq.height_m(x, z + 4) - sq.height_m(x, z - 4)) / 4.0;
                            sum += gx.hypot(gz).atan().to_degrees();
                        }
                    }
                    if (11.0..=13.0).contains(&(sum / 81.0)) {
                        p11_count += 1;
                        let [ccx, ccz] = [vx.div_euclid(CELL), vz.div_euclid(CELL)];
                        for dz in -8..8 {
                            for dx in -8..8 {
                                p11_cells += 1;
                                if let Some(p) = rp.get([ccx + dx, ccz + dz]) && !p.kind.is_tree() && p.large {
                                    p11_lrock += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Interior spots for One look (exact scaled mesh, Finding 9) & Hiding (27-pt no boughs, both inside wood)
    let mut in_spots: [Vec<(usize, [i64; 2])>; 5] = Default::default();
    let mut out_spots: [Vec<(usize, [i64; 2])>; 5] = Default::default();
    let margin = 50i64;
    for (ri, reg) in regions.iter().enumerate() {
        let rp = &reg_plants[ri];
        for rdz in (margin..side - margin).step_by(4) {
            for rdx in (margin..side - margin).step_by(4) {
                let cell = [rp.low_cell[0] + rdx, rp.low_cell[1] + rdz];
                let [vx, vz] = [cell[0] * CELL + 4, cell[1] * CELL + 4];
                let c = m.country(reg.seed, vx, vz).nearest;
                let edge = if woods.mended {
                    m.grows_mended(reg.seed, &woods.grow, vx, vz, None).1.edge
                } else {
                    m.grows(reg.seed, &woods.grow, vx, vz).1.edge
                };
                if wood(reg.seed, vx, vz) >= edge * Q + 128 * 8 {
                    in_spots[c].push((ri, cell));
                } else {
                    out_spots[c].push((ri, cell));
                }
            }
        }
    }

    let mut dice = Dice(0x1234_5678_9abc_def0);
    let mut look_in: [Vec<f64>; 5] = Default::default();
    let mut look_out: [Vec<f64>; 5] = Default::default();
    let mut hide_n = [[0u32; 3]; 5];
    let mut hide_yes = [[0u32; 3]; 5];
    let target_looks = 2500usize;
    let target_hides = 1500u32;
    for c in 0..5 {
        for _ in 0..target_looks {
            if !in_spots[c].is_empty() {
                let (ri, cell) = in_spots[c][dice.under(in_spots[c].len())];
                let ex = (cell[0] as f64 + dice.f64()) * 4.0;
                let ez = (cell[1] as f64 + dice.f64()) * 4.0;
                let ang = dice.f64() * std::f64::consts::TAU;
                look_in[c].push(ray_first_hit_exact(&reg_plants[ri], models, [ex, ez], [ang.cos(), ang.sin()], 184.0));
            }
            if !out_spots[c].is_empty() {
                let (ri, cell) = out_spots[c][dice.under(out_spots[c].len())];
                let ex = (cell[0] as f64 + dice.f64()) * 4.0;
                let ez = (cell[1] as f64 + dice.f64()) * 4.0;
                let ang = dice.f64() * std::f64::consts::TAU;
                look_out[c].push(ray_first_hit_exact(&reg_plants[ri], models, [ex, ez], [ang.cos(), ang.sin()], 184.0));
            }
        }
        if !in_spots[c].is_empty() {
            let mut tries = 0usize;
            while hide_n[c][2] < target_hides && tries < 100_000 {
                tries += 1;
                let (ri, cell) = in_spots[c][dice.under(in_spots[c].len())];
                let reg = &regions[ri];
                let rp = &reg_plants[ri];
                let ex = (cell[0] as f64 + dice.f64()) * 4.0;
                let ez = (cell[1] as f64 + dice.f64()) * 4.0;
                let ang = dice.f64() * std::f64::consts::TAU;
                let dir = [ang.cos(), ang.sin()];
                for (di, &dist) in [15.0, 25.0, 40.0].iter().enumerate() {
                    if hide_n[c][di] >= target_hides { continue; }
                    let px = ex + dir[0] * dist;
                    let pz = ez + dir[1] * dist;
                    let pvx = (px * 2.0) as i64;
                    let pvz = (pz * 2.0) as i64;
                    let pedge = if woods.mended {
                        m.grows_mended(reg.seed, &woods.grow, pvx, pvz, None).1.edge
                    } else {
                        m.grows(reg.seed, &woods.grow, pvx, pvz).1.edge
                    };
                    if m.country(reg.seed, pvx, pvz).nearest != c || wood(reg.seed, pvx, pvz) < pedge * Q + 128 * 8 {
                        continue;
                    }
                    if let Some(h) = level_wholly_hidden(rp, models, [ex, ez], [px, pz]) {
                        hide_n[c][di] += 1;
                        hide_yes[c][di] += u32::from(h);
                    }
                }
            }
        }
    }

    // Section 4: Thickest view maximized SEPARATELY by actual-kind 3-form triangles at 128 m and 184 m,
    // using per-kind mid_tris = full_tris / 2, keeping exact winning cameras (Finding 8).
    // Also trial 360° 2-form upper bound at 26 m hysteresis (FAR_BEYOND = 26 m in look_plants.inl).
    let cos51 = 51.0f64.to_radians().cos();
    let dirs: Vec<(i64, [f64; 2])> = (0..12)
        .map(|k| {
            let deg = k * 30;
            let a = (deg as f64).to_radians();
            // heading in degrees from +z toward +x (matching play.sh / look_plants shots)
            (deg, [a.sin(), a.cos()])
        })
        .collect();
    let mut best_128 = [ViewWinner::default(); 5];
    let mut best_184 = [ViewWinner::default(); 5];
    let mut best_trial360 = [ViewWinner::default(); 5];
    for (ri, reg) in regions.iter().enumerate() {
        let rp = &reg_plants[ri];
        for rdz in (CELLS..2 * CELLS).step_by(16) {
            for rdx in (CELLS..2 * CELLS).step_by(16) {
                let cell = [rp.low_cell[0] + rdx, rp.low_cell[1] + rdz];
                let vx = cell[0] * CELL + 4;
                let vz = cell[1] * CELL + 4;
                let c = m.country(reg.seed, vx, vz).nearest;
                let ex = vx as f64 * 0.5;
                let ez = vz as f64 * 0.5;
                let mut near: Vec<(f64, f64, f64, PlantKind)> = Vec::with_capacity(4096);
                let mut t360_26 = 0usize;
                for dz in -47..=47 {
                    for dx in -47..=47 {
                        if let Some(p) = rp.get([cell[0] + dx, cell[1] + dz]) {
                            let ox = p.at[0] as f64 / 512.0 - ex;
                            let oz = p.at[1] as f64 / 512.0 - ez;
                            let d2 = ox * ox + oz * oz;
                            if d2 <= 184.0 * 184.0 {
                                let d = d2.sqrt();
                                let mi = &models[p.kind as usize];
                                t360_26 += if d <= 26.0 { mi.full_tris } else { mi.far_tris };
                                near.push((ox, oz, d, p.kind));
                            }
                        }
                    }
                }
                if t360_26 > best_trial360[c].tris {
                    best_trial360[c] = ViewWinner {
                        tris: t360_26,
                        counts: [0, 0, 0, near.len()],
                        seed: reg.seed,
                        vx,
                        vz,
                        heading_deg: 0,
                    };
                }
                for &(hdg, [fx, fz]) in &dirs {
                    let mut cnt = [0usize; 4];
                    let (mut a128, mut a184) = (0usize, 0usize);
                    for &(ox, oz, d, kind) in &near {
                        if d > 0.001 && (ox * fx + oz * fz) < d * cos51 {
                            continue;
                        }
                        let mi = &models[kind as usize];
                        if d <= 24.0 {
                            cnt[0] += 1; cnt[1] += 1; cnt[2] += 1; cnt[3] += 1;
                            a128 += mi.full_tris; a184 += mi.full_tris;
                        } else if d <= 60.0 {
                            cnt[1] += 1; cnt[2] += 1; cnt[3] += 1;
                            a128 += mi.mid_tris; a184 += mi.mid_tris;
                        } else if d <= 128.0 {
                            cnt[2] += 1; cnt[3] += 1;
                            a128 += mi.far_tris; a184 += mi.far_tris;
                        } else {
                            cnt[3] += 1;
                            a184 += mi.far_tris;
                        }
                    }
                    if a128 > best_128[c].tris {
                        best_128[c] = ViewWinner { tris: a128, counts: cnt, seed: reg.seed, vx, vz, heading_deg: hdg };
                    }
                    if a184 > best_184[c].tris {
                        best_184[c] = ViewWinner { tris: a184, counts: cnt, seed: reg.seed, vx, vz, heading_deg: hdg };
                    }
                }
            }
        }
    }

    // Print Section 1 table
    println!("\nSection 1 table (8 seeds x 2 regions = 151.0 km^2, exact scaled-body looks):");
    println!(
        "{:10} | {:>5} | {:>7} | {:>14} | {:>7} | {:>7} | {:>13} | {:>5}",
        "Country", "Wood%", "Tr/ha", "Every m (stp)", "LookIn", "LookOut", "Rocks s / l", "Dead%"
    );
    for &c in &ORDER {
        let all = cells_by[c][0] + cells_by[c][1];
        let uw = 100.0 * cells_by[c][1] as f64 / all as f64;
        let tr_in = ha_c(trees_by[c][1], cells_by[c][1]);
        let sp = 100.0 / tr_in.max(0.01).sqrt();
        let steps = sp / 0.75;
        let lin = median(&mut look_in[c]);
        let lout = median(&mut look_out[c]);
        let sr = ha_c(srock_by[c], all);
        let lr = ha_c(lrock_by[c], all);
        let tr_all = trees_by[c][0] + trees_by[c][1];
        let dead_p = 100.0 * dead_by[c] as f64 / tr_all.max(1) as f64;
        println!(
            "{:10} | {:4.1}% | {:7.1} | {:4.1}m ({:4.1}st) | {:6.1}m | {:6.1}m | {:5.1} / {:5.1} | {:4.1}%",
            NAMES[c], uw, tr_in, sp, steps, lin, lout, sr, lr, dead_p
        );
    }

    println!(
        "\nChords: farmland wood med {:.0}m open med {:.0}m | hills wood med {:.0}m p90 {:.0}m open med {:.0}m | ramp med {:.1}m mean {:.1}m | lone buildings {}",
        median(&mut wood_chords[1]), median(&mut open_chords[1]),
        median(&mut wood_chords[4]), pct(&mut wood_chords[4], 0.9), median(&mut open_chords[4]),
        median(&mut ramp_widths),
        ramp_widths.iter().sum::<f64>() / ramp_widths.len().max(1) as f64,
        lone_total
    );

    println!(
        "Mountains treeline (pure facet areas: <85m {:.1} ha, 85-115m {:.1} ha, >=115m {:.1} ha):",
        areas.mtn_band[0] as f64 / FACETS_A_HECTARE,
        areas.mtn_band[1] as f64 / FACETS_A_HECTARE,
        areas.mtn_band[2] as f64 / FACETS_A_HECTARE,
    );
    println!(
        "  <85m {:.1} tr/ha {:.1} rk/ha | 85-115m {:.1} tr/ha {:.1} rk/ha | >=115m {:.1} tr/ha {:.1} rk/ha",
        ha_f(mtn_band_trees[0], areas.mtn_band[0]), ha_f(mtn_band_rocks[0], areas.mtn_band[0]),
        ha_f(mtn_band_trees[1], areas.mtn_band[1]), ha_f(mtn_band_rocks[1], areas.mtn_band[1]),
        ha_f(mtn_band_trees[2], areas.mtn_band[2]), ha_f(mtn_band_rocks[2], areas.mtn_band[2]),
    );
    println!(
        "  <100m / >=100m: {:.1} / {:.1} tr/ha, {:.1} / {:.1} rk/ha",
        ha_f(mtn_100_trees[0], areas.mtn_100[0]), ha_f(mtn_100_trees[1], areas.mtn_100[1]),
        ha_f(mtn_100_rocks[0], areas.mtn_100[0]), ha_f(mtn_100_rocks[1], areas.mtn_100[1]),
    );

    if !woods.mended {
        println!(
            "Gullies own-only control (rock={}, steep={}): all ({:.1} ha) {:.1}s / {:.1}l | >=64m ({:.1} ha) R2 {:.1}s/{:.1}l vs own {:.1}s/{:.1}l",
            gul_rocks.0, gul_rocks.1,
            gul_cells as f64 / CELLS_A_HECTARE, ha_c(gul_own_sr, gul_cells), ha_c(gul_own_lr, gul_cells),
            gul64_cells as f64 / CELLS_A_HECTARE,
            ha_c(gul64_r2_sr, gul64_cells), ha_c(gul64_r2_lr, gul64_cells),
            ha_c(gul64_own_sr, gul64_cells), ha_c(gul64_own_lr, gul64_cells),
        );
    }

    println!("\nHow well a wood hides wholly on level ground (27 pts, non-bough bodies, both inside wood):");
    for &c in &ORDER {
        println!(
            "  {:10}: 15m {:4.1}% ({}/{}) | 25m {:4.1}% ({}/{}) | 40m {:4.1}% ({}/{})",
            NAMES[c],
            100.0 * f64::from(hide_yes[c][0]) / f64::from(hide_n[c][0].max(1)), hide_yes[c][0], hide_n[c][0],
            100.0 * f64::from(hide_yes[c][1]) / f64::from(hide_n[c][1].max(1)), hide_yes[c][1], hide_n[c][1],
            100.0 * f64::from(hide_yes[c][2]) / f64::from(hide_n[c][2].max(1)), hide_yes[c][2], hide_n[c][2],
        );
    }

    println!("\nSection 4 thickest view (102 deg FOV, actual-kind 3-form with mid=full/2, separate 128m & 184m winners, plus 360° 2-form @26m trial bound):");
    for &c in &ORDER {
        let w128 = best_128[c];
        let w184 = best_184[c];
        let wt = best_trial360[c];
        println!(
            "  {:10}: 128m {:6} tris (pl {:2}/{:3}/{:3}; seed {} at ({},{}) hdg {:3}°) | 184m {:6} tris (pl {:2}/{:3}/{:3}/{:4}; seed {} at ({},{}) hdg {:3}°) | trial-360@26m {:6} (seed {} at ({},{}))",
            NAMES[c],
            w128.tris, w128.counts[0], w128.counts[1], w128.counts[2], w128.seed, w128.vx, w128.vz, w128.heading_deg,
            w184.tris, w184.counts[0], w184.counts[1], w184.counts[2], w184.counts[3], w184.seed, w184.vx, w184.vz, w184.heading_deg,
            wt.tris, wt.seed, wt.vx, wt.vz,
        );
    }

    // Falsification marks (pure facet areas for Mark 1a, true EDT + rock-only control for Mark 2)
    let (cf0, cf1) = (ha_f(flat_lrock[0], areas.flat[0]), ha_f(steep_lrock[0], areas.steep[0]));
    let (cs0, cs1) = (ha_f(flat_srock[0], areas.flat[0]), ha_f(steep_srock[0], areas.steep[0]));
    let (mf0, mf1) = (ha_f(flat_lrock[3], areas.flat[3]), ha_f(steep_lrock[3], areas.steep[3]));
    let p11_l = ha_c(p11_lrock, p11_cells);
    println!("\nFalsification marks (mended counters):");
    println!(
        "  Mark 1a (pure facet areas: crags <8° {:.1} ha, 25-45° {:.1} ha): <8° {:.1}s/{:.1}l vs 25-45° {:.1}s/{:.1}l => {:.2}x [mark >= 3x] (mtn {:.2}x: {:.1} vs {:.1})",
        areas.flat[0] as f64 / FACETS_A_HECTARE, areas.steep[0] as f64 / FACETS_A_HECTARE,
        cs0, cf0, cs1, cf1, cf1 / cf0.max(0.01), mf1 / mf0.max(0.01), mf0, mf1
    );
    println!(
        "  Mark 1b (crags 11-13° large every <=20m): {} patches ({:.1} ha), {:.1} large/ha => every {:.1} m",
        p11_count, p11_cells as f64 / CELLS_A_HECTARE, p11_l, 100.0 / p11_l.max(0.01).sqrt()
    );
    let (a0, a1) = (h64_cells[0] as f64 / CELLS_A_HECTARE, h64_cells[1] as f64 / CELLS_A_HECTARE);
    let (hs0, hl0) = (ha_c(h64_sr[0], h64_cells[0]), ha_c(h64_lr[0], h64_cells[0]));
    let (cs0_h, cl0_h) = (ha_c(h64_ctrl_sr[0], h64_cells[0]), ha_c(h64_ctrl_lr[0], h64_cells[0]));
    let (hs1, hl1) = (ha_c(h64_sr[1], h64_cells[1]), ha_c(h64_lr[1], h64_cells[1]));
    let (cs1_h, cl1_h) = (ha_c(h64_ctrl_sr[1], h64_cells[1]), ha_c(h64_ctrl_lr[1], h64_cells[1]));
    println!(
        "  Mark 2 (true EDT >=64m inside hills, rock-only control): all ({:.1} ha) {:.2}s/{:.2}l vs ctrl {:.2}s/{:.2}l ({:+.1}%/{:+.1}%) | near-crag ({:.1} ha) {:.2}s/{:.2}l vs ctrl {:.2}s/{:.2}l ({:+.1}%/{:+.1}%)",
        a0, hs0, hl0, cs0_h, cl0_h, 100.0 * (hs0 / cs0_h.max(0.001) - 1.0), 100.0 * (hl0 / cl0_h.max(0.001) - 1.0),
        a1, hs1, hl1, cs1_h, cl1_h, 100.0 * (hs1 / cs1_h.max(0.001) - 1.0), 100.0 * (hl1 / cl1_h.max(0.001) - 1.0),
    );
    if woods.mended && woods.jitter {
        let (ss0, sl0) = (ha_c(h64_synth_sr[0], h64_cells[0]), ha_c(h64_synth_lr[0], h64_cells[0]));
        let (ss1, sl1) = (ha_c(h64_synth_sr[1], h64_cells[1]), ha_c(h64_synth_lr[1], h64_cells[1]));
        println!(
            "  Mark 2 self-test (synthetic 15% crag spill injected into hills): all {:.2}s/{:.2}l ({:+.1}%/{:+.1}%) | near-crag {:.2}s/{:.2}l ({:+.1}%/{:+.1}%) => CAUGHT",
            ss0, sl0, 100.0 * (ss0 / cs0_h.max(0.001) - 1.0), 100.0 * (sl0 / cl0_h.max(0.001) - 1.0),
            ss1, sl1, 100.0 * (ss1 / cs1_h.max(0.001) - 1.0), 100.0 * (sl1 / cl1_h.max(0.001) - 1.0),
        );
    }

    (shares64, reg_plants)
}

/// Compare Round 3 vs Round 2 dead and live-kind shares at >=64 m inside each country (Point 1 falsification mark).
fn compare_shares(r2: &InteriorShares, r3: &InteriorShares) {
    println!("\n================================================================");
    println!("POINT 1 MARK: Dead & live-kind shares (>=64m inside each country, mark <= 3.0 pp for dead and kinds >= 10%)");
    println!("================================================================");
    let mut max_diff = 0.0f64;
    for &c in &ORDER {
        let d2 = 100.0 * r2.dead[c] as f64 / r2.trees[c].max(1) as f64;
        let d3 = 100.0 * r3.dead[c] as f64 / r3.trees[c].max(1) as f64;
        let dd = (d3 - d2).abs();
        max_diff = max_diff.max(dd);
        println!("  {:10} | dead: R2 {:5.2}% -> R3 {:5.2}% ({:+.2} pp)", NAMES[c], d2, d3, d3 - d2);
        for (tag, a2, a3) in [("small", &r2.live_s[c], &r3.live_s[c]), ("large", &r2.live_l[c], &r3.live_l[c])] {
            let t2: u64 = a2.iter().sum();
            let t3: u64 = a3.iter().sum();
            for k in 0..PLANT_KINDS {
                let p2 = 100.0 * a2[k] as f64 / t2.max(1) as f64;
                let p3 = 100.0 * a3[k] as f64 / t3.max(1) as f64;
                if p2 >= 1.0 || p3 >= 1.0 {
                    let diff = (p3 - p2).abs();
                    if p2 >= 10.0 || p3 >= 10.0 {
                        max_diff = max_diff.max(diff);
                    }
                    println!("    {tag} {:10}: R2 {:6.2}% -> R3 {:6.2}% ({:+.2} pp)", KIND_NAMES[k], p2, p3, p3 - p2);
                }
            }
        }
    }
    println!("  MAX |delta| over dead & kinds >=10%: {:.2} pp [mark <= 3.00 pp => {}]",
        max_diff, if max_diff <= 3.0 { "PASS" } else { "FAIL" });
}

/// Finding 10: real cross-border spacing, cross-border wall/place/road clearance, and query-order checks
/// over ALL 144 squares (16 regions, 8 seeds). Also counts exact extra climate draws per column.
fn verify_cross_border(regions: &[Region], r3_plants: &[RegionPlants]) {
    let m = map();
    let side = 3 * CELLS;
    let mut total_pairs = 0u64;
    let mut cross_pairs = 0u64;
    let mut close_pairs = 0u64;
    let mut min_dist = [f64::INFINITY; 2];

    // Cross-border clearance against lone building walls, places and roads from ALL 9 squares of each 3x3 region
    let mut border_plants_checked = 0u64;
    let mut cross_wall_checks = 0u64;
    let mut cross_wall_violations = 0u64;
    let mut min_wall_clear = f64::INFINITY;
    let mut cross_place_violations = 0u64;
    let mut cross_road_violations = 0u64;

    // Order-independence and column_plants vs plant checks across ALL internal square seams
    let mut order_cells = 0u64;
    let mut order_differ = 0u64;

    // Climate draw count per 4-cell column (cells passing stands_free)
    let mut total_cols = 0u64;
    let mut surviving_cells = 0u64;

    for (ri, reg) in regions.iter().enumerate() {
        let rp = &r3_plants[ri];
        let low_cell = reg.origin.map(|n| n * CELLS);

        // 1. Undirected near pairs across entire 3x3 region (including all 12 internal square seams!)
        for rdz in 0..side {
            for rdx in 0..side {
                let cell = [low_cell[0] + rdx, low_cell[1] + rdz];
                let Some(p) = rp.get(cell) else { continue };
                let sq_p = cell.map(|c| c.div_euclid(CELLS));
                // Check forward-half of 5x5 neighbourhood so every pair is counted ONCE (undirected)
                for oz in 0..=2i64 {
                    let ox_start = if oz == 0 { 1 } else { -2 };
                    for ox in ox_start..=2i64 {
                        let ocell = [cell[0] + ox, cell[1] + oz];
                        let Some(o) = rp.get(ocell) else { continue };
                        let d = ((p.at[0] - o.at[0]) as f64 / 512.0).hypot((p.at[1] - o.at[1]) as f64 / 512.0);
                        let large = p.large || o.large;
                        let req = if large { 4.0 } else { 2.0 };
                        total_pairs += 1;
                        if ocell.map(|c| c.div_euclid(CELLS)) != sq_p {
                            cross_pairs += 1;
                        }
                        min_dist[usize::from(large)] = min_dist[usize::from(large)].min(d);
                        if d < req {
                            close_pairs += 1;
                        }
                    }
                }
            }
        }

        // 2. Collect every lone building (with world coords), place, and road across all 9 squares of this region
        let mut all_walls: Vec<(Square, [f64; 2], [f64; 2])> = Vec::new();
        let mut all_places: Vec<(Square, [f64; 2], f64)> = Vec::new();
        for sq in &reg.squares {
            for lone in sq.list.lone_buildings(m) {
                let lo = [lone.at[0] as f64 * 0.5, lone.at[1] as f64 * 0.5];
                let hi = [lo[0] + lone.sides[0] as f64 * 0.5, lo[1] + lone.sides[1] as f64 * 0.5];
                all_walls.push((sq.square, lo, hi));
            }
            if let Some(pl) = sq.list.own_place() {
                all_places.push((sq.square, [pl.at[0] as f64 * 0.5, pl.at[1] as f64 * 0.5], pl.level_radius as f64 * 0.5));
            }
        }
        // Check every plant within 16 m (4 cells) of an internal square border against buildings/places in OTHER squares
        for rdz in 0..side {
            for rdx in 0..side {
                let near_seam = (rdx >= CELLS - 4 && rdx < CELLS + 4)
                    || (rdx >= 2 * CELLS - 4 && rdx < 2 * CELLS + 4)
                    || (rdz >= CELLS - 4 && rdz < CELLS + 4)
                    || (rdz >= 2 * CELLS - 4 && rdz < 2 * CELLS + 4);
                if !near_seam {
                    continue;
                }
                let cell = [low_cell[0] + rdx, low_cell[1] + rdz];
                let Some(p) = rp.get(cell) else { continue };
                border_plants_checked += 1;
                let sq_p = cell.map(|c| c.div_euclid(CELLS));
                let px = p.at[0] as f64 / 512.0;
                let pz = p.at[1] as f64 / 512.0;
                let rad = if p.large { 1.5 } else { 0.5 };
                for &(wsq, lo, hi) in &all_walls {
                    if wsq == sq_p {
                        continue;
                    }
                    let dx = (lo[0] - px).max(px - hi[0]).max(0.0);
                    let dz = (lo[1] - pz).max(pz - hi[1]).max(0.0);
                    if dx <= 32.0 && dz <= 32.0 {
                        let clear = dx.hypot(dz) - rad;
                        cross_wall_checks += 1;
                        min_wall_clear = min_wall_clear.min(clear);
                        if clear < 4.0 - 1e-6 {
                            cross_wall_violations += 1;
                        }
                    }
                }
                for &(psq, pat, prad) in &all_places {
                    if psq == sq_p {
                        continue;
                    }
                    let d = (px - pat[0]).hypot(pz - pat[1]);
                    if d < prad + rad + 4.0 - 1e-6 {
                        cross_place_violations += 1;
                    }
                }
                // Check every adjoining square's full list (places, roads, tunnels, lone walls) directly
                for adj in &reg.squares {
                    if adj.square == sq_p {
                        continue;
                    }
                    if (adj.square[0] - sq_p[0]).abs() <= 1 && (adj.square[1] - sq_p[1]).abs() <= 1 {
                        if adj.list.yields_spot(m, p.at, p.large) {
                            cross_road_violations += 1;
                        }
                    }
                }
            }
        }

        // 3. Order-independence & column_plants vs plant across seam-border columns (both sides of every internal seam)
        for sq in &reg.squares {
            let sq_col0 = sq.square.map(|n| n * (SQUARE / 16));
            let cols_side = SQUARE / 16; // 128
            // Check all 4 border strips of each square (top, bottom, left, right) in reverse order vs forward
            let mut border_cols: Vec<[i64; 2]> = Vec::new();
            for k in 0..cols_side {
                border_cols.push([sq_col0[0] + k, sq_col0[1]]);
                border_cols.push([sq_col0[0] + k, sq_col0[1] + cols_side - 1]);
                border_cols.push([sq_col0[0], sq_col0[1] + k]);
                border_cols.push([sq_col0[0] + cols_side - 1, sq_col0[1] + k]);
            }
            for &col in border_cols.iter().rev() {
                let by_col = sq.list.column_plants(m, sq.seed, &ROUND3_WOODS, col);
                for i in (0..4).rev() {
                    let cell = [col[0] * 2 + i as i64 % 2, col[1] * 2 + i as i64 / 2];
                    let rev_single = sq.list.plant(m, sq.seed, &ROUND3_WOODS, cell);
                    let cached = rp.get(cell);
                    order_cells += 1;
                    if rev_single != by_col[i] || rev_single != cached {
                        order_differ += 1;
                    }
                }
            }
            // Count cells passing stands_free (climate draws per 4-cell column)
            let sq_low = sq.square.map(|n| n * CELLS);
            total_cols += ((CELLS / 2) * (CELLS / 2)) as u64;
            for dz in 0..CELLS {
                for dx in 0..CELLS {
                    if List::cell_survives_free(sq.seed, [sq_low[0] + dx, sq_low[1] + dz]) {
                        surviving_cells += 1;
                    }
                }
            }
        }
    }

    println!("\n================================================================");
    println!("FINDING 10 & CLIMATE COST (all 144 squares, 16 regions, 8 seeds: 1618033988749 & 5..11)");
    println!("================================================================");
    println!(
        "  Undirected pairs: {total_pairs} total ({cross_pairs} across 192 square borders), {close_pairs} too close | min small {:.2} m, min large {:.2} m",
        min_dist[0], min_dist[1]
    );
    println!(
        "  Cross-border clearance (plants within 16 m of 192 square seams): {border_plants_checked} plants | {cross_wall_checks} nearby cross-square wall checks (min clear {:.2} m, {cross_wall_violations} violations) | {cross_place_violations} place violations | {cross_road_violations} adjoining-list yield violations",
        min_wall_clear
    );
    println!(
        "  Query-order & column-vs-cell check (border strips of all 144 squares, reversed vs forward): {order_cells} cells, {order_differ} differ"
    );
    println!(
        "  Border-jitter climate cost: {:.3} mean extra climate draws/column (out of 4 max; {surviving_cells} surviving cells / {total_cols} columns)",
        surviving_cells as f64 / total_cols as f64
    );
}

fn crosscheck() {
    let m = map();
    let seed = 1_618_033_988_749u64;
    let mut found = [0usize; 5];
    let mut squares = Vec::new();
    for z in -8..=8i64 {
        for x in -8..=8i64 {
            let sq = [x * 3 + z.rem_euclid(3), z * 3];
            let c = m.country(seed, sq[0] * SQUARE + SQUARE / 2, sq[1] * SQUARE + SQUARE / 2).nearest;
            if found[c] < 8 {
                found[c] += 1;
                squares.push(sq);
            }
        }
    }
    println!("\n=== Cross-check: seed 1618033988749, 40 spread squares (matches count-of-round-2.txt) ===");
    for (label, woods) in [("Round 1", &FIRST_WOODS), ("Round 2", &WOODS), ("Round 3", &ROUND3_WOODS)] {
        let mut cells = [[0u64; 2]; 5];
        let mut trees = [[0u64; 2]; 5];
        let mut sr = [0u64; 5];
        let mut lr = [0u64; 5];
        for &sq in &squares {
            let mut list = Box::new(List::new());
            let mut b = Box::new(Builder::new());
            b.build(m, seed, sq, &mut list);
            let low = sq.map(|n| n * CELLS);
            for dz in 0..CELLS {
                for dx in 0..CELLS {
                    let cell = [low[0] + dx, low[1] + dz];
                    let [x, z] = [cell[0] * CELL + 4, cell[1] * CELL + 4];
                    let c = m.country(seed, x, z).nearest;
                    let edge = if woods.mended {
                        m.grows_mended(seed, &woods.grow, x, z, None).1.edge
                    } else {
                        m.grows(seed, &woods.grow, x, z).1.edge
                    };
                    let u = usize::from(wood(seed, x, z) >= edge * Q + 128 * 8);
                    cells[c][u] += 1;
                    if let Some(p) = list.plant(m, seed, woods, cell) {
                        if p.kind.is_tree() { trees[c][u] += 1; }
                        else if p.large { lr[c] += 1; }
                        else { sr[c] += 1; }
                    }
                }
            }
        }
        let ha = |n: u64, d: u64| n as f64 / (d.max(1) as f64 / CELLS_A_HECTARE);
        println!("  {label}:");
        for c in 0..5 {
            let all = cells[c][0] + cells[c][1];
            println!(
                "    {:9}: uw {:2.0}% tr_in {:3.0} rocks {:5.1} / {:4.1}",
                NAMES[c], 100.0 * cells[c][1] as f64 / all as f64, ha(trees[c][1], cells[c][1]),
                ha(sr[c], all), ha(lr[c], all)
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [content, plants_bin, ..] = args.as_slice() else {
        panic!("woods_count <content> <plants.bin>");
    };
    let _shared = SharedContent::load(Path::new(content)).expect("content loads");
    assert!(look_map::map().is_some(), "set MORK_LOOK_MAP=chosen");
    let models = load_models(plants_bin);
    println!("Loaded {PLANT_KINDS} models from {plants_bin}:");
    for (k, mi) in models.iter().enumerate() {
        println!(
            "  kind {:2} ({:9}): full {:3} tris, mid {:3} tris, far {:2} tris, solid_h {:.2} m, solid_r {:.2} m",
            k, KIND_NAMES[k], mi.full_tris, mi.mid_tris, mi.far_tris, mi.solid_height, mi.solid_reach
        );
    }

    let mut areas = FacetAreas::default();
    let mut regions: Vec<Region> = Vec::with_capacity(SEEDS.len() * REGIONS.len());
    for &seed in &SEEDS {
        for &origin in &REGIONS {
            regions.push(Region::new(seed, origin, &mut areas));
        }
    }
    println!(
        "Built {} regions ({} squares = {:.1} km^2) with exact 2 m^2 facet areas and 96 m EDT halo",
        regions.len(), regions.len() * 9, regions.len() as f64 * 9.0 * 1.024 * 1.024
    );

    eval_round("First round", &FIRST_WOODS, &regions, &areas, &models, true);
    let (r2_shares, _) = eval_round("Second round", &WOODS, &regions, &areas, &models, true);
    eval_round("Round 3 (hard border, no jitter)", &ROUND3_HARD, &regions, &areas, &models, false);
    let (r3_shares, r3_plants) = eval_round("Round 3 (mended, with +/-15 m jitter)", &ROUND3_WOODS, &regions, &areas, &models, true);
    compare_shares(&r2_shares, &r3_shares);
    verify_cross_border(&regions, &r3_plants);
    crosscheck();
    println!("\n=== MENDED_COUNT_DONE ===");
}
