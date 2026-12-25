//! Throwaway 8-seed counter and verifier for task/woods-and-rocks (round 3, never merged).
//! Runs the exact rule of `mork_core::world::map::plants` on First round (`FIRST_WOODS`), Second round
//! (`WOODS`) and Round 3 (`ROUND3_WOODS`) over the design's 8 seeds x 2 regions of 3x3 squares (151.0 km^2).
#![allow(clippy::pedantic, clippy::float_arithmetic, reason = "throwaway counting tool on trial/woods")]

use std::collections::HashMap;
use std::path::Path;

use mork_core::content::SharedContent;
use mork_core::look_map;
use mork_core::world::map::plants::{
    CELL, FIRST_WOODS, PLANT_KINDS, Plant, PlantKind, ROUND3_WOODS, WOODS, Woods, wood,
};
use mork_core::world::map::{Builder, List, Map, NODE, Q, SQUARE, Square};

const CELLS: i64 = SQUARE / CELL;
const CELLS_A_HECTARE: f64 = 625.0;
const NAMES: [&str; 5] = ["crags", "farmland", "gullies", "mountains", "hills"];
const ORDER: [usize; 5] = [1, 4, 2, 0, 3]; // DESIGN.md table order: farmland, hills, gullies, crags, mountains
const SEEDS: [u64; 8] = [1_618_033_988_749, 5, 6, 7, 8, 9, 10, 11];
/// Two 3x3-square regions per seed (144 squares = 151.0 km^2), outside the 3 km start fade.
const REGIONS: [[i64; 2]; 2] = [[3, 3], [-6, -6]];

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
    /// Non-bough full-form triangles (trunk or rock body) in metres about the foot.
    solid_tris: Vec<[[f64; 3]; 3]>,
    full_tris: usize,
    far_tris: usize,
    /// Horizontal radius at eye height (1.4..1.8 m), 0 if below 1.55 m.
    eye_radius: f64,
    /// Maximum horizontal reach of non-bough parts.
    solid_reach: f64,
    /// Maximum height of non-bough parts.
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
            far_tris: 0,
            eye_radius: 0.0,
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
                    let r = p[0].hypot(p[2]);
                    m.solid_reach = m.solid_reach.max(r);
                    m.solid_height = m.solid_height.max(p[1]);
                }
                // Exact intersection of triangle edges with horizontal plane y = 1.6 m
                for (a, b) in [(pts[0], pts[1]), (pts[1], pts[2]), (pts[2], pts[0])] {
                    if (a[1] - 1.6) * (b[1] - 1.6) <= 0.0 && (a[1] - b[1]).abs() > 1e-9 {
                        let t = (1.6 - a[1]) / (b[1] - a[1]);
                        let x = a[0] + (b[0] - a[0]) * t;
                        let z = a[2] + (b[2] - a[2]) * t;
                        m.eye_radius = m.eye_radius.max(x.hypot(z));
                    }
                }
            }
        }
    }
    out
}

fn shares_of(m: &Map, seed: u64, x: i64, z: i64) -> ([i64; 5], i64, usize) {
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
    let mut shares = [0i64; 5];
    for i in 0..5 {
        shares[i] = (m.blend * Q - (away[i] - away[nearest])).max(0);
    }
    (shares, shares.iter().sum(), nearest)
}

/// Fast built square with cached node ground heights.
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
        Self { seed, square, list, nodes: vec![i64::MIN; NODES_SIDE * NODES_SIDE] }
    }

    fn node_ground(&mut self, nx: i64, nz: i64) -> i64 {
        let lx = ((nx - self.square[0] * SQUARE) / NODE) as usize;
        let lz = ((nz - self.square[1] * SQUARE) / NODE) as usize;
        let idx = lz * NODES_SIDE + lx;
        let v = self.nodes[idx];
        if v != i64::MIN {
            return v;
        }
        let g = self.list.foot(map(), self.seed, nx, nz).ground;
        self.nodes[idx] = g;
        g
    }

    fn facet(&mut self, at: [i64; 2]) -> (i64, i64) {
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

    fn height_m(&mut self, vx: i64, vz: i64) -> f64 {
        self.facet([vx * Q, vz * Q]).0 as f64 / 512.0
    }
}

/// A 3x3 region of squares built once for a seed, with precomputed plants for a Woods config.
struct Region {
    seed: u64,
    origin: [i64; 2], // low square [rx, rz]
    squares: Vec<BuiltSquare>, // 9 squares, dz*3 + dx
}

impl Region {
    fn new(seed: u64, origin: [i64; 2]) -> Self {
        let mut squares = Vec::with_capacity(9);
        for dz in 0..3 {
            for dx in 0..3 {
                squares.push(BuiltSquare::new(seed, [origin[0] + dx, origin[1] + dz]));
            }
        }
        Self { seed, origin, squares }
    }
}

/// All plants placed in one 3x3 region (768 x 768 cells), stored in a flat array.
struct RegionPlants {
    low_cell: [i64; 2],
    side: i64, // 3 * CELLS = 768
    cells: Vec<Option<Plant>>,
}

impl RegionPlants {
    fn get(&self, cell: [i64; 2]) -> Option<Plant> {
        let dx = cell[0] - self.low_cell[0];
        let dz = cell[1] - self.low_cell[1];
        if dx < 0 || dz < 0 || dx >= self.side || dz >= self.side {
            return None;
        }
        self.cells[(dz * self.side + dx) as usize]
    }
}

fn pierces(from: [f64; 3], to: [f64; 3], [a, b, c]: [[f64; 3]; 3]) -> bool {
    let sub = |p: [f64; 3], q: [f64; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let dot = |p: [f64; 3], q: [f64; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let cross = |p: [f64; 3], q: [f64; 3]| {
        [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]]
    };
    let (way, e1, e2) = (sub(to, from), sub(b, a), sub(c, a));
    let p = cross(way, e2);
    let whole = dot(e1, p);
    if whole.abs() < 1e-12 {
        return false;
    }
    let s = sub(from, a);
    let u = dot(s, p) / whole;
    let q = cross(s, e1);
    let v = dot(way, q) / whole;
    let t = dot(e2, q) / whole;
    u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0 && t < 1.0
}

fn off_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let long = d[0] * d[0] + d[1] * d[1];
    let t = if long == 0.0 { 0.0 } else { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / long).clamp(0.0, 1.0) };
    (p[0] - a[0] - t * d[0]).hypot(p[1] - a[1] - t * d[1])
}

/// Level-ground ray distance to first trunk or boulder (eye at 1.6 m), max 184 m.
/// Uses exact non-bough model triangles on flat y=0 ground (and skips plants overlapping the eye).
fn ray_first_hit(rp: &RegionPlants, models: &[ModelInfo], eye: [f64; 2], dir: [f64; 2], max_d: f64) -> f64 {
    let end = [eye[0] + dir[0] * max_d, eye[1] + dir[1] * max_d];
    let lo_x = ((eye[0].min(end[0]) - 2.0) / 4.0).floor() as i64;
    let hi_x = ((eye[0].max(end[0]) + 2.0) / 4.0).ceil() as i64;
    let lo_z = ((eye[1].min(end[1]) - 2.0) / 4.0).floor() as i64;
    let hi_z = ((eye[1].max(end[1]) + 2.0) / 4.0).ceil() as i64;
    let mut best = max_d;
    // DDA-like quick filter: iterate bounding box only for cells near the ray line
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
            let perp = (dx * dir[1] - dz * dir[0]).abs();
            if perp > 4.5 {
                continue;
            }
            let Some(p) = rp.get([cx, cz]) else { continue };
            let m = &models[p.kind as usize];
            if m.eye_radius <= 0.0 {
                continue;
            }
            let px = p.at[0] as f64 / 512.0;
            let pz = p.at[1] as f64 / 512.0;
            let size = 1.0 - 0.12 * f64::from(p.look & 63) / 63.0;
            let rad = m.eye_radius * size;
            let vx = px - eye[0];
            let vz = pz - eye[1];
            let proj = vx * dir[0] + vz * dir[1];
            if proj <= 0.0 || proj - rad >= best {
                continue;
            }
            let side = (vx * dir[1] - vz * dir[0]).abs();
            if side <= rad {
                let d = (proj - (rad * rad - side * side).sqrt()).max(0.0);
                if d > 0.3 && d < best {
                    best = d;
                }
            }
        }
    }
    best
}

/// Whether a person at `person` (0.4 m wide, 0.1..1.75 m tall) is wholly hidden on level ground from `eye` (1.6 m)
/// by non-bough triangles (trunks and rocks) alone. Returns None if a solid body stands on eye or person.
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
            if off_segment(at, eye, person) < m.solid_reach + 0.3 {
                let turn = f64::from(p.look >> 6) / 1024.0 * std::f64::consts::TAU;
                let size = 1.0 - 0.12 * f64::from(p.look & 63) / 63.0;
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

fn eval_round(name: &str, woods: &Woods, regions: &mut [Region], models: &[ModelInfo]) {
    let m = map();
    let side = 3 * CELLS;
    println!("\n================================================================");
    println!("ROUND: {name}");
    println!("================================================================");

    // Build all plants for all 16 regions using List::plant directly!
    let mut reg_plants: Vec<RegionPlants> = Vec::with_capacity(regions.len());
    let mut cells_by = [[0u64; 2]; 5]; // [country][under_wood]
    let mut trees_by = [[0u64; 2]; 5];
    let mut dead_by = [0u64; 5];
    let mut srock_by = [0u64; 5];
    let mut lrock_by = [0u64; 5];
    // Mountains treeline bins: <85m, 85-115m, >=115m AND <100m, >=100m
    let mut mtn_band_cells = [0u64; 3];
    let mut mtn_band_trees = [0u64; 3];
    let mut mtn_band_rocks = [0u64; 3];
    let mut mtn_100_cells = [0u64; 2];
    let mut mtn_100_trees = [0u64; 2];
    let mut mtn_100_rocks = [0u64; 2];
    // Crags & mountains facet slope bins: <8°, 25-45°
    let mut cf_cells = [0u64; 2];
    let mut cf_lrock = [0u64; 2];
    let mut cf_srock = [0u64; 2];
    let mut mf_cells = [0u64; 2];
    let mut mf_lrock = [0u64; 2];
    // Hills >=64m spill check: actual vs hills-own numbers on exact same cells
    let mut h64_cells = [0u64; 2]; // [0]=all >=64m, [1]=>=64m & crag>0
    let mut h64_srock = [0u64; 2];
    let mut h64_lrock = [0u64; 2];
    let mut h64_own_srock = [0u64; 2];
    let mut h64_own_lrock = [0u64; 2];
    let mut hills_own_woods = if woods.mended { ROUND3_WOODS } else { WOODS };
    hills_own_woods.grow = woods.grow;
    for g in &mut hills_own_woods.grow {
        g.rock = woods.grow[4].rock;
        g.steep = woods.grow[4].steep;
        g.line = woods.grow[4].line;
    }
    let mut lone_total = 0usize;

    // Wood chord widths (for farmland and hills)
    let mut wood_chords: [Vec<f64>; 5] = Default::default();
    let mut open_chords: [Vec<f64>; 5] = Default::default();
    // Ramp widths (steps from 0 to 256)
    let mut ramp_widths: Vec<f64> = Vec::new();

    for reg in regions.iter_mut() {
        let low_cell = reg.origin.map(|n| n * CELLS);
        let mut cells = vec![None; (side * side) as usize];
        // Also track under_wood per cell in this region for sampling & chords
        let mut uw_grid = vec![false; (side * side) as usize];
        let mut country_grid = vec![0u8; (side * side) as usize];

        for sq in &mut reg.squares {
            lone_total += sq.list.lone_buildings(m).len();
            let sq_low = sq.square.map(|n| n * CELLS);
            for dz in 0..CELLS {
                for dx in 0..CELLS {
                    let cell = [sq_low[0] + dx, sq_low[1] + dz];
                    let [cx, cz] = [cell[0] * CELL + CELL / 2, cell[1] * CELL + CELL / 2];
                    let (sh, wh, c) = shares_of(m, sq.seed, cx, cz);
                    let edge = if woods.mended {
                        map().grows_mended(sq.seed, &woods.grow, cx, cz).1.edge
                    } else {
                        map().grows(sq.seed, &woods.grow, cx, cz).1.edge
                    };
                    let under = wood(sq.seed, cx, cz) >= edge * Q + 128 * 8;
                    let rdx = cell[0] - low_cell[0];
                    let rdz = cell[1] - low_cell[1];
                    let ridx = (rdz * side + rdx) as usize;
                    uw_grid[ridx] = under;
                    country_grid[ridx] = c as u8;

                    let placed = sq.list.plant(m, sq.seed, woods, cell);
                    cells[ridx] = placed;

                    let u = usize::from(under);
                    cells_by[c][u] += 1;
                    if let Some(p) = placed {
                        if p.kind.is_tree() {
                            trees_by[c][u] += 1;
                            if matches!(p.kind, PlantKind::Dead | PlantKind::Snag) {
                                dead_by[c] += 1;
                            }
                        } else if p.large {
                            lrock_by[c] += 1;
                        } else {
                            srock_by[c] += 1;
                        }
                    }

                    if c == 0 || c == 3 {
                        let (h, steep) = if let Some(p) = placed {
                            (p.height, sq.facet(p.at).1)
                        } else {
                            sq.facet([cx * Q, cz * Q])
                        };
                        if c == 0 {
                            if steep < 144 {
                                cf_cells[0] += 1;
                                if let Some(p) = placed && !p.kind.is_tree() {
                                    if p.large { cf_lrock[0] += 1; } else { cf_srock[0] += 1; }
                                }
                            } else if (477..=1024).contains(&steep) {
                                cf_cells[1] += 1;
                                if let Some(p) = placed && !p.kind.is_tree() {
                                    if p.large { cf_lrock[1] += 1; } else { cf_srock[1] += 1; }
                                }
                            }
                        } else {
                            if steep < 144 {
                                mf_cells[0] += 1;
                                if let Some(p) = placed && !p.kind.is_tree() && p.large { mf_lrock[0] += 1; }
                            } else if (477..=1024).contains(&steep) {
                                mf_cells[1] += 1;
                                if let Some(p) = placed && !p.kind.is_tree() && p.large { mf_lrock[1] += 1; }
                            }
                            let band = if h < 170 * Q { 0 } else if h < 230 * Q { 1 } else { 2 };
                            mtn_band_cells[band] += 1;
                            let h100 = usize::from(h >= 200 * Q);
                            mtn_100_cells[h100] += 1;
                            if let Some(p) = placed {
                                if p.kind.is_tree() {
                                    mtn_band_trees[band] += 1;
                                    mtn_100_trees[h100] += 1;
                                } else {
                                    mtn_band_rocks[band] += 1;
                                    mtn_100_rocks[h100] += 1;
                                }
                            }
                        }
                    } else if c == 4 && sh[4] * 2 >= wh {
                        let ok64 = [[128, 0], [-128, 0], [0, 128], [0, -128], [91, 91], [-91, 91], [91, -91], [-91, -91]]
                            .into_iter()
                            .all(|[ox, oz]| {
                                let (s2, w2, _) = shares_of(m, sq.seed, cx + ox, cz + oz);
                                s2[4] * 2 >= w2
                            });
                        if ok64 {
                            let is_s = u64::from(placed.is_some_and(|p| !p.kind.is_tree() && !p.large));
                            let is_l = u64::from(placed.is_some_and(|p| !p.kind.is_tree() && p.large));
                            let own = sq.list.plant(m, sq.seed, &hills_own_woods, cell);
                            let os = u64::from(own.is_some_and(|p| !p.kind.is_tree() && !p.large));
                            let ol = u64::from(own.is_some_and(|p| !p.kind.is_tree() && p.large));
                            h64_cells[0] += 1; h64_srock[0] += is_s; h64_lrock[0] += is_l;
                            h64_own_srock[0] += os; h64_own_lrock[0] += ol;
                            if sh[0] > 0 {
                                h64_cells[1] += 1; h64_srock[1] += is_s; h64_lrock[1] += is_l;
                                h64_own_srock[1] += os; h64_own_lrock[1] += ol;
                            }
                        }
                    }
                }
            }
        }

        // Chords along rows (every 8th row = 32 m) inside same country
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
                // Only interior runs (bounded on both sides by same country, not region edge)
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

        // Sample ramp width along horizontal lines at 1 m resolution (2 voxels)
        for rdz in (64..side - 64).step_by(64) {
            let vz = (low_cell[1] + rdz) * CELL + 4;
            let mut prev_r = -1i64;
            let mut in_ramp = 0i64;
            for step in 0..(side * 4) {
                let vx = low_cell[0] * CELL + step * 2;
                let edge = if woods.mended {
                    map().grows_mended(reg.seed, &woods.grow, vx, vz).1.edge
                } else {
                    map().grows(reg.seed, &woods.grow, vx, vz).1.edge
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

        reg_plants.push(RegionPlants { low_cell, side, cells });
    }

    let ha = |n: u64, d: u64| n as f64 / (d.max(1) as f64 / CELLS_A_HECTARE);

    // Crags 11-13 deg 64m patches (mark 1b)
    let (mut p11_cells, mut p11_lrock, mut p11_count) = (0u64, 0u64, 0usize);
    for (ri, reg) in regions.iter_mut().enumerate() {
        let rp = &reg_plants[ri];
        for sq in &mut reg.squares {
            let low_v = sq.square.map(|n| n * SQUARE);
            for pz in (128..SQUARE - 128).step_by(128) {
                for px in (128..SQUARE - 128).step_by(128) {
                    let (vx, vz) = (low_v[0] + px, low_v[1] + pz);
                    if m.country(sq.seed, vx, vz).nearest != 0 { continue; }
                    if [[-64, -64], [64, -64], [-64, 64], [64, 64]].into_iter().any(|[ox, oz]| m.country(sq.seed, vx + ox, vz + oz).nearest != 0) { continue; }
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

    // Collect interior cells (margin 50 cells = 200 m) per country & under_wood for fast balanced sampling.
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
                    m.grows_mended(reg.seed, &woods.grow, vx, vz).1.edge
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

    // One look (inside / outside) & How well a wood hides (15, 25, 40 m) on level ground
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
                look_in[c].push(ray_first_hit(&reg_plants[ri], models, [ex, ez], [ang.cos(), ang.sin()], 184.0));
            }
            if !out_spots[c].is_empty() {
                let (ri, cell) = out_spots[c][dice.under(out_spots[c].len())];
                let ex = (cell[0] as f64 + dice.f64()) * 4.0;
                let ez = (cell[1] as f64 + dice.f64()) * 4.0;
                let ang = dice.f64() * std::f64::consts::TAU;
                look_out[c].push(ray_first_hit(&reg_plants[ri], models, [ex, ez], [ang.cos(), ang.sin()], 184.0));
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
                        m.grows_mended(reg.seed, &woods.grow, pvx, pvz).1.edge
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

    // Thickest view of each country: 102 deg horizontal FOV (+/- 51 deg), hills hiding nothing.
    // Sample viewpoints every 64 m inside the central square of each 3x3 region (so 184 m circle fits inside 3x3).
    let cos51 = 51.0f64.to_radians().cos();
    let dirs: Vec<[f64; 2]> = (0..12).map(|k| {
        let a = (k as f64) * 30.0f64.to_radians();
        [a.cos(), a.sin()]
    }).collect();
    // Per country: best (tris_184_actual, tris_128_actual, tris_184_unif, tris_128_unif, counts[4], tris_360_trial)
    let mut best_view = [(0usize, 0usize, 0usize, 0usize, [0usize; 4]); 5];
    let mut best_360 = [0usize; 5];
    for (ri, reg) in regions.iter().enumerate() {
        let rp = &reg_plants[ri];
        // Center square cells: CELLS..2*CELLS, step 16 cells = 64 m
        for rdz in (CELLS..2 * CELLS).step_by(16) {
            for rdx in (CELLS..2 * CELLS).step_by(16) {
                let cell = [rp.low_cell[0] + rdx, rp.low_cell[1] + rdz];
                let vx = cell[0] * CELL + 4;
                let vz = cell[1] * CELL + 4;
                let c = m.country(reg.seed, vx, vz).nearest;
                let ex = vx as f64 * 0.5;
                let ez = vz as f64 * 0.5;
                // Gather plants within 184 m (46 cells)
                let mut near: Vec<(f64, f64, f64, PlantKind)> = Vec::with_capacity(4096);
                let mut t360 = 0usize;
                for dz in -47..=47 {
                    for dx in -47..=47 {
                        if let Some(p) = rp.get([cell[0] + dx, cell[1] + dz]) {
                            let ox = p.at[0] as f64 / 512.0 - ex;
                            let oz = p.at[1] as f64 / 512.0 - ez;
                            let d2 = ox * ox + oz * oz;
                            if d2 <= 184.0 * 184.0 {
                                let d = d2.sqrt();
                                let mi = &models[p.kind as usize];
                                t360 += if d <= 24.0 { mi.full_tris } else { mi.far_tris };
                                near.push((ox, oz, d, p.kind));
                            }
                        }
                    }
                }
                if t360 > best_360[c] {
                    best_360[c] = t360;
                }
                for &[fx, fz] in &dirs {
                    let mut cnt = [0usize; 4]; // <=24, <=60, <=128, <=184
                    let (mut a128, mut a184, mut u128, mut u184) = (0usize, 0usize, 0usize, 0usize);
                    for &(ox, oz, d, kind) in &near {
                        if d > 0.001 && (ox * fx + oz * fz) < d * cos51 {
                            continue;
                        }
                        let mi = &models[kind as usize];
                        let mid = if kind.is_tree() { 100 } else { 30 };
                        if d <= 24.0 {
                            cnt[0] += 1; cnt[1] += 1; cnt[2] += 1; cnt[3] += 1;
                            a128 += mi.full_tris; a184 += mi.full_tris;
                            u128 += 350; u184 += 350;
                        } else if d <= 60.0 {
                            cnt[1] += 1; cnt[2] += 1; cnt[3] += 1;
                            a128 += mid; a184 += mid;
                            u128 += 100; u184 += 100;
                        } else if d <= 128.0 {
                            cnt[2] += 1; cnt[3] += 1;
                            a128 += mi.far_tris; a184 += mi.far_tris;
                            u128 += 24; u184 += 24;
                        } else {
                            cnt[3] += 1;
                            a184 += mi.far_tris;
                            u184 += 24;
                        }
                    }
                    if u184 > best_view[c].2 {
                        best_view[c] = (a184, a128, u184, u128, cnt);
                    }
                }
            }
        }
    }

    // Print Section 1 table
    println!("\nSection 1 table (8 seeds x 2 regions = 151.0 km^2):");
    println!("{:10} | {:>5} | {:>7} | {:>14} | {:>7} | {:>7} | {:>13} | {:>5}",
        "Country", "Wood%", "Tr/ha", "Every m (stp)", "LookIn", "LookOut", "Rocks s / l", "Dead%");
    for &c in &ORDER {
        let all = cells_by[c][0] + cells_by[c][1];
        let uw = 100.0 * cells_by[c][1] as f64 / all as f64;
        let tr_in = ha(trees_by[c][1], cells_by[c][1]);
        let sp = 100.0 / tr_in.max(0.01).sqrt();
        let steps = sp / 0.75;
        let lin = median(&mut look_in[c]);
        let lout = median(&mut look_out[c]);
        let sr = ha(srock_by[c], all);
        let lr = ha(lrock_by[c], all);
        let tr_all = trees_by[c][0] + trees_by[c][1];
        let dead_p = 100.0 * dead_by[c] as f64 / tr_all.max(1) as f64;
        println!(
            "{:10} | {:4.1}% | {:7.1} | {:4.1}m ({:4.1}st) | {:6.1}m | {:6.1}m | {:5.1} / {:5.1} | {:4.1}%",
            NAMES[c], uw, tr_in, sp, steps, lin, lout, sr, lr, dead_p
        );
    }

    // Chords & ramp & lone buildings
    println!(
        "\nChords: farmland wood med {:.0}m open med {:.0}m | hills wood med {:.0}m p90 {:.0}m open med {:.0}m | ramp med {:.1}m mean {:.1}m | lone buildings {}",
        median(&mut wood_chords[1]), median(&mut open_chords[1]),
        median(&mut wood_chords[4]), pct(&mut wood_chords[4], 0.9), median(&mut open_chords[4]),
        median(&mut ramp_widths),
        ramp_widths.iter().sum::<f64>() / ramp_widths.len().max(1) as f64,
        lone_total
    );

    // Mountains treeline
    println!(
        "Mountains treeline: <85m {:.1} tr/ha {:.1} rk/ha | 85-115m {:.1} tr/ha {:.1} rk/ha | >=115m {:.1} tr/ha {:.1} rk/ha",
        ha(mtn_band_trees[0], mtn_band_cells[0]), ha(mtn_band_rocks[0], mtn_band_cells[0]),
        ha(mtn_band_trees[1], mtn_band_cells[1]), ha(mtn_band_rocks[1], mtn_band_cells[1]),
        ha(mtn_band_trees[2], mtn_band_cells[2]), ha(mtn_band_rocks[2], mtn_band_cells[2]),
    );
    println!(
        "Mountains <100m / >=100m: {:.1} / {:.1} tr/ha, {:.1} / {:.1} rk/ha",
        ha(mtn_100_trees[0], mtn_100_cells[0]), ha(mtn_100_trees[1], mtn_100_cells[1]),
        ha(mtn_100_rocks[0], mtn_100_cells[0]), ha(mtn_100_rocks[1], mtn_100_cells[1]),
    );

    // Hiding table
    println!("\nHow well a wood hides wholly on level ground (eye 1.6m):");
    for &c in &ORDER {
        println!(
            "  {:10}: 15m {:4.1}% ({}/{}) | 25m {:4.1}% ({}/{}) | 40m {:4.1}% ({}/{})",
            NAMES[c],
            100.0 * f64::from(hide_yes[c][0]) / f64::from(hide_n[c][0].max(1)), hide_yes[c][0], hide_n[c][0],
            100.0 * f64::from(hide_yes[c][1]) / f64::from(hide_n[c][1].max(1)), hide_yes[c][1], hide_n[c][1],
            100.0 * f64::from(hide_yes[c][2]) / f64::from(hide_n[c][2].max(1)), hide_yes[c][2], hide_n[c][2],
        );
    }

    // Section 4 thickest view
    println!("\nSection 4 thickest view (102 deg FOV, plus 360 deg trial 2-form max):");
    for &c in &ORDER {
        let (a184, a128, u184, u128, cnt) = best_view[c];
        println!(
            "  {:10}: plants {:2}/{:3}/{:3}/{:4} | unif-tree tris 128m {:6} 184m {:6} | actual-kind 3-form 128m {:6} 184m {:6} | trial-360 {:6}",
            NAMES[c], cnt[0], cnt[1], cnt[2], cnt[3], u128, u184, a128, a184, best_360[c]
        );
    }

    // Falsification marks
    let (cf0, cf1) = (ha(cf_lrock[0], cf_cells[0]), ha(cf_lrock[1], cf_cells[1]));
    let (mf0, mf1) = (ha(mf_lrock[0], mf_cells[0]), ha(mf_lrock[1], mf_cells[1]));
    let p11_l = ha(p11_lrock, p11_cells);
    println!("\nFalsification marks:");
    println!(
        "  Mark 1a (crags 25-45° / <8° >= 3x): <8° {:.1}s/{:.1}l vs 25-45° {:.1}s/{:.1}l => ratio {:.2}x (mtn {:.2}x: {:.1} vs {:.1})",
        ha(cf_srock[0], cf_cells[0]), cf0, ha(cf_srock[1], cf_cells[1]), cf1, cf1 / cf0.max(0.01),
        mf1 / mf0.max(0.01), mf0, mf1
    );
    println!(
        "  Mark 1b (crags 11-13° large every <=20m): {} patches, {:.1} large/ha => every {:.1} m",
        p11_count, p11_l, 100.0 / p11_l.max(0.01).sqrt()
    );
    let (hs0, hl0) = (ha(h64_srock[0], h64_cells[0]), ha(h64_lrock[0], h64_cells[0]));
    let (os0, ol0) = (ha(h64_own_srock[0], h64_cells[0]), ha(h64_own_lrock[0], h64_cells[0]));
    let (hs1, hl1) = (ha(h64_srock[1], h64_cells[1]), ha(h64_lrock[1], h64_cells[1]));
    let (os1, ol1) = (ha(h64_own_srock[1], h64_cells[1]), ha(h64_own_lrock[1], h64_cells[1]));
    println!(
        "  Mark 2 (hills >=64m within +10% of own): all {:.2}/{:.2} vs own {:.2}/{:.2} ({:+.1}%/{:+.1}%) | near-crag {:.2}/{:.2} vs own {:.2}/{:.2} ({:+.1}%/{:+.1}%)",
        hs0, hl0, os0, ol0, 100.0 * (hs0 / os0.max(0.001) - 1.0), 100.0 * (hl0 / ol0.max(0.001) - 1.0),
        hs1, hl1, os1, ol1, 100.0 * (hs1 / os1.max(0.001) - 1.0), 100.0 * (hl1 / ol1.max(0.001) - 1.0),
    );
}

/// Cross-check against count-of-round-2.txt (seed 1618033988749, spread 40 squares) and verify ROUND3_WOODS spacing & corners.
fn crosscheck_and_verify() {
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
    println!("\n=== Cross-check: seed 1618033988749, 40 spread squares (same as count-of-round-2.txt) ===");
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
                        m.grows_mended(seed, &woods.grow, x, z).1.edge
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

    // Verify ROUND3_WOODS spacing across square borders and corner consistency
    let (mut pairs, mut close) = (0u64, 0u64);
    let mut least = [f64::INFINITY; 2];
    let mut corner_differ = 0u32;
    let mut corner_cells = 0u32;
    for &sq in squares.iter().take(10) {
        let mut list = Box::new(List::new());
        let mut b = Box::new(Builder::new());
        b.build(m, seed, sq, &mut list);
        let low = sq.map(|n| n * CELLS);
        let mut map_p: HashMap<[i64; 2], Plant> = HashMap::new();
        for dz in 0..CELLS {
            for dx in 0..CELLS {
                let cell = [low[0] + dx, low[1] + dz];
                if let Some(p) = list.plant(m, seed, &ROUND3_WOODS, cell) {
                    map_p.insert(cell, p);
                }
            }
        }
        for (&cell, &p) in &map_p {
            for dz in -2..=2i64 {
                for dx in -2..=2i64 {
                    if (dx, dz) == (0, 0) { continue; }
                    if let Some(&o) = map_p.get(&[cell[0] + dx, cell[1] + dz]) {
                        let d = ((p.at[0] - o.at[0]) as f64 / 512.0).hypot((p.at[1] - o.at[1]) as f64 / 512.0);
                        let large = p.large || o.large;
                        let req = if large { 4.0 } else { 2.0 };
                        pairs += 1;
                        least[usize::from(large)] = least[usize::from(large)].min(d);
                        if d < req { close += 1; }
                    }
                }
            }
        }
    }
    for [sx, sz] in [[0, 0], [1, 0], [0, 1], [-1, -1], [4, 4], [-4, 4], [8, -4], [1, -8]] {
        for [qx, qz] in [[0, 0], [-1, 0], [0, -1], [-1, -1]] {
            let sq = [sx + qx, sz + qz];
            let col = [sx * SQUARE / 16 + qx, sz * SQUARE / 16 + qz];
            let mut list = Box::new(List::new());
            let mut b = Box::new(Builder::new());
            b.build(m, seed, sq, &mut list);
            let with = list.column_plants(m, seed, &ROUND3_WOODS, col);
            for i in 0..4 {
                let cell = [col[0] * 2 + i as i64 % 2, col[1] * 2 + i as i64 / 2];
                let alone = list.plant(m, seed, &ROUND3_WOODS, cell);
                corner_cells += 1;
                if alone != with[i] { corner_differ += 1; }
            }
        }
    }
    println!(
        "\nROUND3_WOODS checks: {pairs} pairs ({close} too close; min small {:.2} m, large {:.2} m) | corners: {corner_cells} cells, {corner_differ} differ",
        least[0], least[1]
    );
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
            "  kind {:2}: full {:3} tris, far {:2} tris, solid_h {:.2} m, solid_r {:.2} m, eye_r {:.2} m",
            k, mi.full_tris, mi.far_tris, mi.solid_height, mi.solid_reach, mi.eye_radius
        );
    }

    let mut regions: Vec<Region> = Vec::with_capacity(SEEDS.len() * REGIONS.len());
    for &seed in &SEEDS {
        for &origin in &REGIONS {
            regions.push(Region::new(seed, origin));
        }
    }
    println!("Built {} regions ({} squares = {:.1} km^2)", regions.len(), regions.len() * 9, regions.len() as f64 * 9.0 * 1.024 * 1.024);

    eval_round("First round", &FIRST_WOODS, &mut regions, &models);
    eval_round("Second round", &WOODS, &mut regions, &models);
    eval_round("Round 3 (mended)", &ROUND3_WOODS, &mut regions, &models);
    crosscheck_and_verify();
}
