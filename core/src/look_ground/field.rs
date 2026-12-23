//! The ground as one field: how deep a point lies under it, in voxels, above zero in the ground. It is asked at the
//! nodes of a lattice of 4 voxels alone, where all of its parts are joined, and is linear between them in each of
//! the six tetrahedra of a cell, every cell split the same way.

use super::{Place, SIDES, add};
use crate::world::worldgen::mix;

/// A lattice cell's edge, in voxels.
pub const CELL: i32 = 4;
/// The stage: what the client draws, round the ground map's side of 512 voxels.
pub const STAGE_LOW: Place = [-152, -128, 124];
pub const STAGE_SIZE: Place = [512, 256, 512];
/// How far the noise at the nodes moves the ground, in voxels. The study pushed a corner 0.9 sideways and 0.45 up; the
/// field has the one number for both, and at 0.45 its hills look smoothed beside the study's.
pub const PUSH: f64 = 0.9;
/// The share of the generator's small bumps that is left.
pub const BUMPS: f64 = 1.0 / 3.0;

/// `Rough::Leaning`: the push where the land is gentle, none of the small bumps being left there, and the lean in
/// degrees up to which it is that and from which it is `PUSH` and `BUMPS`.
pub const GENTLE_PUSH: f64 = 0.3;
pub const GENTLE: f64 = 12.0;
pub const STEEP: f64 = 28.0;

/// How far the noise moves the ground and what share of the small bumps is left.
#[derive(Clone, Copy, Debug)]
pub enum Rough {
    /// The same everywhere.
    Even { push: f64, bumps: f64 },
    /// By how steeply the land leans before either: calm where it is gentle, with an even passage to the whole.
    Leaning,
}

/// The steps from a cell's low corner to its high one in each of its tetrahedra.
pub const FIRST: [usize; 6] = [0, 0, 2, 1, 1, 2];
pub const NEXT: [usize; 6] = [1, 2, 0, 0, 2, 1];

/// The tetrahedron that the place `f` in a cell, each axis 0 to 1, lies in.
pub fn tetra(f: [f64; 3]) -> usize {
    if f[0] >= f[1] {
        if f[1] >= f[2] {
            0
        } else if f[0] >= f[2] {
            1
        } else {
            2
        }
    } else if f[0] >= f[2] {
        3
    } else if f[1] >= f[2] {
        4
    } else {
        5
    }
}

/// The nodes of tetrahedron `t` of the cell whose low node is `n`, from the low corner to the high one.
pub fn corners(n: Place, t: usize) -> [Place; 4] {
    let mut second = n;
    second[FIRST[t]] += 1;
    let mut third = second;
    third[NEXT[t]] += 1;
    [n, second, third, [n[0] + 1, n[1] + 1, n[2] + 1]]
}

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// The generator's 2D noise, 0 to 255, on the same lattice but not cut to whole numbers: a mountain's field times
/// one and a half would climb in steps.
fn noise(seed: u64, salt: u64, x: f64, z: f64, shift: u32) -> f64 {
    let size = f64::from(1 << shift);
    let (cx, cz) = ((x / size).floor(), (z / size).floor());
    let (fx, fz) = (smooth(x / size - cx), smooth(z / size - cz));
    let l = |dx, dz| (mix(seed, salt, cx as i32 + dx, 0, cz as i32 + dz) & 0xff) as f64;
    let (a, b) = (l(0, 0) * (1.0 - fx) + l(1, 0) * fx, l(0, 1) * (1.0 - fx) + l(1, 1) * fx);
    a * (1.0 - fz) + b * fz
}

/// A passage carved out of the ground: a line between two places and how far round it, in voxels.
#[derive(Clone, Copy, Debug)]
pub struct Bore {
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub round: f64,
}

impl Bore {
    /// How far the point lies outside of the passage.
    fn past(&self, p: [f64; 3]) -> f64 {
        let along = [0, 1, 2].map(|i| self.to[i] - self.from[i]);
        let out = [0, 1, 2].map(|i| p[i] - self.from[i]);
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let t = (dot(out, along) / dot(along, along)).clamp(0.0, 1.0);
        let off = [0, 1, 2].map(|i| out[i] - along[i] * t);
        dot(off, off).sqrt() - self.round
    }
}

/// Ground levelled at a height, with none of the noise: the stage's stand for the rules' corners.
#[derive(Clone, Copy, Debug)]
pub struct Flat {
    pub middle: [f64; 2],
    /// How far it reaches along x and along z.
    pub half: [f64; 2],
    /// Its height on the low side of its middle along x, and on the high one.
    pub height: [f64; 2],
}

pub struct Field {
    seed: u64,
    rough: Rough,
    bores: Vec<Bore>,
    flats: Vec<Flat>,
    /// The stage's nodes, and the same without the noise.
    nodes: Vec<f64>,
    calm: Vec<f64>,
}

const NODES: [usize; 3] =
    [(STAGE_SIZE[0] / CELL) as usize + 1, (STAGE_SIZE[1] / CELL) as usize + 1, (STAGE_SIZE[2] / CELL) as usize + 1];

fn slot(n: Place) -> Option<usize> {
    let at = [0, 1, 2].map(|i| n[i] - STAGE_LOW[i] / CELL);
    (0..3)
        .all(|i| at[i] >= 0 && (at[i] as usize) < NODES[i])
        .then(|| at[0] as usize + NODES[0] * (at[1] as usize + NODES[1] * at[2] as usize))
}

impl Field {
    pub fn new(seed: u64) -> Self {
        Self::with(seed, PUSH, BUMPS)
    }

    /// The field with another throw of its noise and another share of the generator's small bumps.
    pub fn with(seed: u64, push: f64, bumps: f64) -> Self {
        Self::by(seed, Rough::Even { push, bumps })
    }

    pub fn by(seed: u64, rough: Rough) -> Self {
        let (bores, flats) = super::scenes::carved();
        let mut field = Self { seed, rough, bores, flats, nodes: Vec::new(), calm: Vec::new() };
        let low = STAGE_LOW.map(|c| c / CELL);
        let mut nodes = Vec::with_capacity(NODES.iter().product());
        let mut calm = Vec::with_capacity(NODES.iter().product());
        for k in 0..NODES[2] as i32 {
            for j in 0..NODES[1] as i32 {
                for i in 0..NODES[0] as i32 {
                    let (with, without) = field.ask(add(low, [i, j, k]));
                    nodes.push(with);
                    calm.push(without);
                }
            }
        }
        (field.nodes, field.calm) = (nodes, calm);
        field
    }

    /// The height of the land before the noise and before anything is carved out of it.
    pub fn relief(&self, x: f64, z: f64) -> f64 {
        let small = (noise(self.seed, 3, x, z, 3) - 128.0) / 20.0;
        self.land(x, z) + small * self.rough_at(x, z).1
    }

    /// The land without the small bumps.
    fn land(&self, x: f64, z: f64) -> f64 {
        let part = |salt, shift| noise(self.seed, salt, x, z, shift) - 128.0;
        let mountain = (part(4, 8) - 22.0).max(0.0) * 1.5;
        part(1, 7) / 4.0 + part(2, 5) / 7.0 + mountain + 1.0
    }

    /// How steeply the land leans without the small bumps, in degrees.
    pub fn lean(&self, x: f64, z: f64) -> f64 {
        let along = (self.land(x + 1.0, z) - self.land(x - 1.0, z)) / 2.0;
        let across = (self.land(x, z + 1.0) - self.land(x, z - 1.0)) / 2.0;
        along.hypot(across).atan().to_degrees()
    }

    /// The push and the share of the small bumps at a place.
    fn rough_at(&self, x: f64, z: f64) -> (f64, f64) {
        match self.rough {
            Rough::Even { push, bumps } => (push, bumps),
            Rough::Leaning => {
                let t = ((self.lean(x, z) - GENTLE) / (STEEP - GENTLE)).clamp(0.0, 1.0);
                (GENTLE_PUSH + (PUSH - GENTLE_PUSH) * t, BUMPS * t)
            }
        }
    }

    /// The node's depth, and the same without the noise.
    fn ask(&self, n: Place) -> (f64, f64) {
        let p = n.map(|c| f64::from(c * CELL));
        let mut depth = self.relief(p[0], p[2]) - p[1];
        for bore in &self.bores {
            depth = depth.min(bore.past(p));
        }
        let push = self.rough_at(p[0], p[2]).0;
        let noise = push * ((mix(self.seed, 77, n[0], n[1], n[2]) & 1023) as f64 / 511.5 - 1.0);
        let (mut with, mut without) = (depth + noise, depth);
        for flat in &self.flats {
            let out = (0..2)
                .map(|i| ((p[2 * i] - flat.middle[i]).abs() - flat.half[i]).max(0.0) / 16.0)
                .fold(0.0, f64::max)
                .min(1.0);
            let level = flat.height[usize::from(p[0] >= flat.middle[0])] - p[1];
            with = with * out + level * (1.0 - out);
            without = without * out + level * (1.0 - out);
        }
        (exact(with), exact(without))
    }

    pub fn node(&self, n: Place) -> f64 {
        slot(n).map_or_else(|| self.ask(n).0, |s| self.nodes[s])
    }

    pub fn calm_node(&self, n: Place) -> f64 {
        slot(n).map_or_else(|| self.ask(n).1, |s| self.calm[s])
    }

    /// The depth of a point, in voxels.
    pub fn at(&self, p: [f64; 3]) -> f64 {
        let cell = p.map(|c| (c / f64::from(CELL)).floor() as i32);
        let f = [0, 1, 2].map(|i| p[i] / f64::from(CELL) - f64::from(cell[i]));
        let t = tetra(f);
        let nodes = corners(cell, t);
        let (a, b) = (f[FIRST[t]], f[NEXT[t]]);
        let c = f[3 - FIRST[t] - NEXT[t]];
        self.node(nodes[0]) * (1.0 - a)
            + self.node(nodes[1]) * (a - b)
            + self.node(nodes[2]) * (b - c)
            + self.node(nodes[3]) * c
    }

    /// Whether the voxel is solid as generated: its middle lies in the ground.
    pub fn filled(&self, v: Place) -> bool {
        self.at(v.map(|c| f64::from(c) + 0.5)) > 0.0
    }

    /// Whether any ground lies in the voxel's cube. The field is linear in pieces that end at the cube's corners, so
    /// it is most at one of them.
    pub fn holds_ground(&self, v: Place) -> bool {
        (0..8).any(|k| self.at([0, 1, 2].map(|i| f64::from(v[i] + (k >> i & 1)))) > 0.0)
    }

    /// Whether ground lies in the voxel though its middle is open.
    pub fn sliver(&self, v: Place) -> bool {
        !self.filled(v) && self.holds_ground(v)
    }

    /// The voxel that a sliver belongs to: the first of those below it, at -x, +x, -z and +z of it and above it whose
    /// middle the field fills, else the sliver's own.
    pub fn owner(&self, v: Place) -> Place {
        SIDES.iter().map(|&s| add(v, s)).find(|&n| self.filled(n)).unwrap_or(v)
    }

    /// The side of the voxel that the ground's plane at its middle faces most.
    pub fn faces(&self, v: Place) -> Place {
        let n = self.normal_at(v.map(|c| f64::from(c) + 0.5));
        let most = (0..3).fold(1, |m, i| if n[i].abs() > n[m].abs() { i } else { m });
        let mut side = [0; 3];
        side[most] = if n[most] < 0.0 { -1 } else { 1 };
        side
    }

    /// What the ground's plane faces in the tetrahedron that holds the point.
    pub fn normal_at(&self, p: [f64; 3]) -> [f64; 3] {
        let cell = p.map(|c| (c / f64::from(CELL)).floor() as i32);
        self.normal(cell, tetra([0, 1, 2].map(|i| p[i] / f64::from(CELL) - f64::from(cell[i]))))
    }

    /// What the ground's plane faces in a tetrahedron.
    pub fn normal(&self, cell: Place, t: usize) -> [f64; 3] {
        normal_of(corners(cell, t).map(|n| self.node(n)), t)
    }

    /// The natural block of a solid voxel, by how deep it lies under the land: 0 the surface's, 1 the subsoil's, 2 rock.
    pub fn coat(&self, v: Place) -> u8 {
        let depth = self.relief(f64::from(v[0]) + 0.5, f64::from(v[2]) + 0.5) - f64::from(v[1]) - 0.5;
        if depth < 1.0 || (depth < 2.5 && !self.filled(add(v, [0, 1, 0]))) {
            0
        } else if depth < 4.0 {
            1
        } else {
            2
        }
    }

    /// The y of the column's highest solid voxel, as generated.
    pub fn surface(&self, x: i32, z: i32) -> i32 {
        // What is levelled may stand above the relief.
        let land = self.relief(f64::from(x) + 0.5, f64::from(z) + 0.5);
        let high = self.flats.iter().flat_map(|f| f.height).fold(land, f64::max);
        let mut y = high.ceil() as i32 + 3;
        while !self.filled([x, y, z]) {
            y -= 1;
        }
        y
    }
}

/// What a tetrahedron's plane faces, of the depths at its nodes: out of the ground.
pub fn normal_of(depths: [f64; 4], t: usize) -> [f64; 3] {
    let mut n = [0.0; 3];
    n[FIRST[t]] = depths[0] - depths[1];
    n[NEXT[t]] = depths[1] - depths[2];
    n[3 - FIRST[t] - NEXT[t]] = depths[2] - depths[3];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
    n.map(|c| c / length)
}

/// In 256ths of a voxel and a little over, so that no voxel's middle and no voxel's corner, whose shares of the
/// nodes are eighths, ever lies in the surface itself.
fn exact(depth: f64) -> f64 {
    (depth * 256.0).floor() / 256.0 + 1.0 / 4096.0
}
