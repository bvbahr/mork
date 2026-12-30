//! Zero-allocation faceted-ground mesher (`Mesher::mesh_faceted`).
//!
//! Matches `core/src/movement/facets/{depth,chunk}.rs` identically: the same 6 Kuhn tetrahedra per
//! 4×4×4 cell, the same `depth > 0` inside / `depth <= 0` open tie, and pure integer edge crossings
//! quantized to 1/64 voxel (`0..=256` cell-relative). Every shared vertex across natural facets,
//! clipped cut faces, built cubes, split/unsplit cell borders, and chunk borders is computed from
//! the exact same canonical integer voxel-corner pair `(A, B)` and integer depths `(d_a, d_b)`,
//! eliminating T-junctions and rounding cracks without welding tables or heap allocations.

#![allow(clippy::float_arithmetic, clippy::cast_precision_loss)]

use std::cmp::Ordering;

mod ground_light;
mod shapes;

use super::super::block::{AIR, MorkBlockId};
use super::super::coords::{ChunkPos, EDGE, VOLUME, VoxelPos, local_xyz};
use super::super::ground::{AdjacentGround, HeldSide, HeldSides, sliver_block, sliver_owner};
use super::super::light::{CENTRE, Gather, LightVolume, Store, volume_index};
use super::{AXES, Cell, Grid, Mesher, Quad, STEP, brighter, corners, face_light};
use crate::movement::facets::{CELL_VOXELS, CELLS, CHUNK_CELLS, ChunkGround, Mark};
use ground_light::GroundLight;
use shapes::{covers_whole, face_corners, front_light, shows_whole};
pub(crate) use shapes::{face_seen, slant_light, slope_seen};

/// The axis along which each Kuhn tetrahedron's first and second edges run from the cell low corner.
const FIRST: [usize; 6] = [0, 0, 2, 1, 1, 2];
const NEXT: [usize; 6] = [1, 2, 0, 0, 2, 1];

/// The six face offsets in `-x, +x, -y, +y, -z, +z` order (matching `Quad::face` and `adj`).
const FACE_DIR: [[i32; 3]; 6] = [[-1, 0, 0], [1, 0, 0], [0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1]];

/// A cell-tet or unit-polyhedron crossing vertex: exact 1/64-voxel quantized coords + exact `f64`
/// coords for deterministic convex polygon ordering.
#[derive(Clone, Copy)]
struct Vert {
    q: [u16; 3],
    f: [f64; 3],
}

/// Fixed-size stack polygon of at most `MOST` corners.
struct Poly<const MOST: usize = 32> {
    verts: [Vert; MOST],
    len: usize,
}

/// What a plane cuts out of a unit cube, or of a part of one: it crosses each of at most six sides once, so it has at
/// most as many corners.
type Slice = Poly<6>;

impl<const MOST: usize> Poly<MOST> {
    const fn empty() -> Self {
        Self { verts: [Vert { q: [0; 3], f: [0.0; 3] }; MOST], len: 0 }
    }

    fn push_unique(&mut self, v: Vert) {
        if self.verts[..self.len].iter().any(|e| e.q == v.q) {
            return;
        }
        debug_assert!(self.len < self.verts.len());
        if self.len < self.verts.len() {
            self.verts[self.len] = v;
            self.len += 1;
        }
    }

    fn push(&mut self, v: Vert) {
        if self.len > 0 && self.verts[self.len - 1].q == v.q {
            return;
        }
        debug_assert!(self.len < self.verts.len());
        if self.len < self.verts.len() {
            self.verts[self.len] = v;
            self.len += 1;
        }
    }
}

#[inline]
const fn tet_axes(t: usize) -> [usize; 3] {
    [FIRST[t], NEXT[t], 3 - FIRST[t] - NEXT[t]]
}

#[inline]
const fn tet_corners(t: usize) -> [usize; 4] {
    [0, 1 << FIRST[t], (1 << FIRST[t]) | (1 << NEXT[t]), 7]
}

#[inline]
const fn cell_corner_pos(k: usize) -> [i32; 3] {
    [(k & 1) as i32 * 4, ((k >> 1) & 1) as i32 * 4, ((k >> 2) & 1) as i32 * 4]
}

#[inline]
fn tet_gradient(d: &[i16; 8], t: usize) -> [i32; 3] {
    let [c0, c1, c2, c3] = tet_corners(t);
    let [a, b, c] = tet_axes(t);
    let mut g = [0i32; 3];
    g[a] = i32::from(d[c1]) - i32::from(d[c0]);
    g[b] = i32::from(d[c2]) - i32::from(d[c1]);
    g[c] = i32::from(d[c3]) - i32::from(d[c2]);
    g
}

/// Exact linear depth (times 4) in tet `t` at integer voxel corner `p` (`0..=4` each axis).
#[inline]
fn tet_depth(d0: i16, g: [i32; 3], p: [i32; 3]) -> i64 {
    i64::from(d0) * 4
        + i64::from(g[0]) * i64::from(p[0])
        + i64::from(g[1]) * i64::from(p[1])
        + i64::from(g[2]) * i64::from(p[2])
}

/// Exact piecewise-linear depth (times 4) at integer voxel corner `p` (`0..=4`) inside `d`.
#[inline]
fn corner_depth(d: &[i16; 8], p: [i32; 3]) -> i64 {
    let t = (0..6)
        .find(|&t| {
            let [a, b, c] = tet_axes(t);
            p[a] >= p[b] && p[b] >= p[c]
        })
        .expect("every point lies in a Kuhn tetrahedron");
    tet_depth(d[0], tet_gradient(d, t), p)
}

/// Pure-integer canonical crossing along segment `(a, b)` where `(da > 0) != (db > 0)`.
///
/// Sorting `(a, b)` canonically guarantees that cell edges `(0, 4)`, unit edges `(j, j+1)`,
/// diagonals, cut faces, and adjacent chunks quantize every shared vertex to the exact same `u16`.
fn cross_int(mut a: [i32; 3], mut da: i64, mut b: [i32; 3], mut db: i64) -> Vert {
    if b < a {
        std::mem::swap(&mut a, &mut b);
        std::mem::swap(&mut da, &mut db);
    }
    let num = da.unsigned_abs();
    let den = (da - db).unsigned_abs();
    let t = da as f64 / (da - db) as f64;
    let mut q = [0u16; 3];
    let mut f = [0.0f64; 3];
    for k in 0..3 {
        let diff = b[k] - a[k];
        f[k] = f64::from(a[k]) + f64::from(diff) * t;
        let base = u64::try_from(a[k]).expect("0..=4") * 64;
        let coord = match diff.cmp(&0) {
            Ordering::Equal => base,
            Ordering::Greater => {
                let span = u64::try_from(diff).expect("positive") * 64;
                base + (num * span + (den >> 1)) / den
            }
            Ordering::Less => {
                let span = u64::try_from(-diff).expect("positive") * 64;
                base - (num * span + (den >> 1)) / den
            }
        };
        q[k] = u16::try_from(coord).expect("0..=256");
    }
    Vert { q, f }
}

/// Exact integer voxel corner (`0..=4`) as a `Vert`.
#[inline]
fn corner_vert(p: [i32; 3]) -> Vert {
    Vert { q: [0, 1, 2].map(|k| u16::try_from(p[k] * 64).expect("0..=256")), f: [0, 1, 2].map(|k| f64::from(p[k])) }
}

/// Cross product of two quantized edges `(v1 - v0) × (v2 - v0)` in exact `i64`.
#[inline]
fn tri_cross(v0: [u16; 3], v1: [u16; 3], v2: [u16; 3]) -> [i64; 3] {
    let e1 = [0, 1, 2].map(|k| i64::from(v1[k]) - i64::from(v0[k]));
    let e2 = [0, 1, 2].map(|k| i64::from(v2[k]) - i64::from(v0[k]));
    [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]]
}

#[inline]
fn dot_i64(a: [i64; 3], b: [i64; 3]) -> i64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Dominant cardinal face (`0..6`) for outward normal `n` (tie-break prefers y, then x, then z).
#[inline]
fn dominant_face(n: [i64; 3]) -> usize {
    let ax = n[0].abs();
    let ay = n[1].abs();
    let az = n[2].abs();
    let axis = if ay >= ax && ay >= az {
        1
    } else if ax >= az {
        0
    } else {
        2
    };
    2 * axis + usize::from(n[axis] > 0)
}

/// Sorts `poly` vertices counter-clockwise around outward normal `normal` using exact `f64` coords.
fn sort_ccw<const MOST: usize>(poly: &mut Poly<MOST>, normal: [i32; 3]) {
    if poly.len < 3 {
        return;
    }
    let inv = 1.0 / poly.len as f64;
    let mut centre = [0.0f64; 3];
    for v in &poly.verts[..poly.len] {
        for (c, &x) in centre.iter_mut().zip(&v.f) {
            *c += x * inv;
        }
    }
    let n = [f64::from(normal[0]), f64::from(normal[1]), f64::from(normal[2])];
    // Pick an axis least aligned with `n` to form a right-handed tangent basis `(u, v)` with `u × v || n`.
    let seed = if n[0].abs() <= n[1].abs() && n[0].abs() <= n[2].abs() {
        [1.0, 0.0, 0.0]
    } else if n[1].abs() <= n[2].abs() {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let u = [seed[1] * n[2] - seed[2] * n[1], seed[2] * n[0] - seed[0] * n[2], seed[0] * n[1] - seed[1] * n[0]];
    let v = [n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0]];
    let mut angles = [0.0f64; MOST];
    for (i, vert) in poly.verts[..poly.len].iter().enumerate() {
        let d = [vert.f[0] - centre[0], vert.f[1] - centre[1], vert.f[2] - centre[2]];
        let du = d[0] * u[0] + d[1] * u[1] + d[2] * u[2];
        let dv = d[0] * v[0] + d[1] * v[1] + d[2] * v[2];
        angles[i] = dv.atan2(du);
    }
    // Insertion sort (len <= 6).
    for i in 1..poly.len {
        let key_v = poly.verts[i];
        let key_a = angles[i];
        let mut j = i;
        while j > 0 && angles[j - 1] > key_a {
            poly.verts[j] = poly.verts[j - 1];
            angles[j] = angles[j - 1];
            j -= 1;
        }
        poly.verts[j] = key_v;
        angles[j] = key_a;
    }
}

/// Cell index `cx + 4*(cz + 4*cy)` matching `ChunkGround`.
#[inline]
const fn cell_index(cx: usize, cy: usize, cz: usize) -> usize {
    cx + CHUNK_CELLS * (cz + CHUNK_CELLS * cy)
}

/// Reads the mark at chunk-relative voxel `[x, y, z]` (`-1..=16`, at most one axis outside `0..16`).
fn mark_at(ground: &ChunkGround, adj: &[Option<&ChunkGround>; 6], p: [i32; 3]) -> (bool, Option<Mark>) {
    if (0..16).contains(&p[0]) && (0..16).contains(&p[1]) && (0..16).contains(&p[2]) {
        return (true, ground.mark([p[0] as usize, p[1] as usize, p[2] as usize]));
    }
    let face = if p[0] < 0 {
        0
    } else if p[0] >= 16 {
        1
    } else if p[1] < 0 {
        2
    } else if p[1] >= 16 {
        3
    } else if p[2] < 0 {
        4
    } else {
        5
    };
    let local = [p[0].rem_euclid(16) as usize, p[1].rem_euclid(16) as usize, p[2].rem_euclid(16) as usize];
    match adj[face] {
        Some(ag) => (true, ag.mark(local)),
        None => (false, None),
    }
}

/// Context shared across all helpers in one `mesh_faceted` call.
struct Ctx<'a, S: Store, F: Fn(VoxelPos, &HeldSides<'_>) -> MorkBlockId> {
    centre: ChunkPos,
    volume: &'a LightVolume<S>,
    ground: &'a ChunkGround,
    adj: [Option<&'a ChunkGround>; 6],
    adj_ground: AdjacentGround<'a>,
    surface_at: F,
    /// The light of natural ground.
    ground_light: GroundLight<'a, S>,
}

impl<S: Store, F: Fn(VoxelPos, &HeldSides<'_>) -> MorkBlockId> Ctx<'_, S, F> {
    fn read_volume_block(&self, pos: VoxelPos) -> Option<MorkBlockId> {
        let base = self.centre.voxel(0);
        let [rx, ry, rz] = [pos.x - base.x, pos.y - base.y, pos.z - base.z];
        if !(-1..=16).contains(&rx) || !(-1..=16).contains(&ry) || !(-1..=16).contains(&rz) {
            return None;
        }
        let vx = (CENTRE as i32 + rx) as usize;
        let vy = (CENTRE as i32 + ry) as usize;
        let vz = (CENTRE as i32 + rz) as usize;
        Some(self.volume.id(volume_index(vx, vy, vz)))
    }

    /// The block that unmarked natural ground at local voxel `v = [lx, ly, lz]` is drawn as: the one
    /// there, or for a sliver the one that owns it, wherever that lies. `surface_at` stands in only
    /// where that is not told at once: the chunk of a voxel that may own the sliver is not held, no block
    /// owns it, or the owner is air. It is given what is held of the voxels beside the sliver. A dig
    /// leaves no sliver whose owner is air, as it clears all that its block owns; the doorway of a house
    /// built into sheer ground may, and so may an edit that goes by no dig's rule.
    fn natural_block(&self, v: [usize; 3]) -> MorkBlockId {
        let base = self.centre.voxel(0);
        let world_v = VoxelPos::new(base.x + v[0] as i32, base.y + v[1] as i32, base.z + v[2] as i32);
        if self.ground.filled(v) {
            let id = self.volume.id(volume_index(CENTRE + v[0], CENTRE + v[1], CENTRE + v[2]));
            debug_assert_ne!(id, AIR, "ground that is dug or built on has a mark, at {world_v:?}");
            return id;
        }
        let owner = sliver_owner(&self.adj_ground, world_v);
        sliver_block(owner, |at| self.read_volume_block(at)).unwrap_or_else(|| {
            (self.surface_at)(world_v, &|at| HeldSide::of(&self.adj_ground, at, |at| self.read_volume_block(at)))
        })
    }

    /// Smooth vertex light for a natural facet at chunk-local quantized point `q` (`0..=256` inside
    /// `cell`) with outward normal `normal`. It goes by the place and by whether the facet faces down (`GroundLight`), so
    /// that all that meet at a point on one side of what stands there have one light, floor, wall and brow: `toward` is
    /// the way from the point to the facet's middle. Where all is shut there, it is that of the open voxels on the visible
    /// side of the facet's plane, so sealed tunnels and rooms never leak light. A facet that faces down is lit in its own
    /// voxel at least as the sim lights that (`GroundLight::over`).
    fn facet_light(&self, cell: [usize; 3], q: [u16; 3], toward: [i32; 3], normal: [i64; 3]) -> u8 {
        let p = [0, 1, 2].map(|k| (cell[k] * 4 * 64) as i32 + i32::from(q[k]));
        let hangs = normal[1] < 0;
        let least = if hangs { self.ground_light.over(p, toward) } else { 0 };
        if let Some(light) = self.ground_light.at(cell, p, toward, hangs) {
            return brighter(light, least);
        }
        let pf = p.map(|c| f64::from(c) / 64.0);
        let nf = [normal[0] as f64, normal[1] as f64, normal[2] as f64];
        let nlen = (nf[0] * nf[0] + nf[1] * nf[1] + nf[2] * nf[2]).sqrt();
        let nhat = if nlen > 0.0 { nf.map(|c| c / nlen) } else { [0.0; 3] };
        let front_side = |vx: i32, vy: i32, vz: i32, min_dot: f64| -> bool {
            if nlen == 0.0 {
                return true;
            }
            let d = [f64::from(vx) + 0.5 - pf[0], f64::from(vy) + 0.5 - pf[1], f64::from(vz) + 0.5 - pf[2]];
            d[0] * nhat[0] + d[1] * nhat[1] + d[2] * nhat[2] > min_dot
        };
        let sample = |vx: i32, vy: i32, vz: i32, light: &mut u8| {
            if !(-1..=16).contains(&vx) || !(-1..=16).contains(&vy) || !(-1..=16).contains(&vz) {
                return;
            }
            let idx = volume_index(
                (CENTRE as i32 + vx) as usize,
                (CENTRE as i32 + vy) as usize,
                (CENTRE as i32 + vz) as usize,
            );
            if !self.volume.opaque(idx) {
                *light = brighter(*light, self.volume.light(idx));
            }
        };
        let mut light = 0u8;
        let lo = p.map(|c| (c - 1).div_euclid(64));
        let hi = p.map(|c| c.div_euclid(64));
        for vy in lo[1]..=hi[1] {
            for vz in lo[2]..=hi[2] {
                for vx in lo[0]..=hi[0] {
                    if front_side(vx, vy, vz, -0.05) {
                        sample(vx, vy, vz, &mut light);
                    }
                }
            }
        }
        if nlen > 0.0 {
            let out_half = [0, 1, 2].map(|k| (pf[k] + nhat[k] * 0.5).floor() as i32);
            sample(out_half[0], out_half[1], out_half[2], &mut light);
            if light == 0 {
                let out_one = [0, 1, 2].map(|k| (pf[k] + nhat[k]).floor() as i32);
                sample(out_one[0], out_one[1], out_one[2], &mut light);
            }
            if light == 0 {
                // Concave crease (cliff base, overhanging portal brow): check the 3×3×3 around
                // `out_half`, strictly on the visible side of the facet plane (`dot > 0.15`).
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        for dx in -1..=1 {
                            let (vx, vy, vz) = (out_half[0] + dx, out_half[1] + dy, out_half[2] + dz);
                            if front_side(vx, vy, vz, 0.15) {
                                sample(vx, vy, vz, &mut light);
                            }
                        }
                    }
                }
            }
        }
        brighter(light, least)
    }

    /// Smooth vertex light for a clipped cut face on voxel `v`'s face `face`, matching `corners`
    /// at integer voxel corners and falling back to open neighbours on the front plane when `front`
    /// is an opaque natural voxel whose near side has `depth <= 0` (never peeking behind the wall). Such a voxel is seen
    /// in the light over it, where that is open.
    fn cut_vert_light(&self, v: [usize; 3], face: usize, cell: [usize; 3], q: [u16; 3]) -> u8 {
        let axis = face / 2;
        let positive = face % 2 == 1;
        let (_, ua, va) = AXES[axis];
        let vol_v = volume_index(CENTRE + v[0], CENTRE + v[1], CENTRE + v[2]);
        let normal_step = if positive { STEP[axis] } else { -STEP[axis] };
        let front = vol_v.wrapping_add_signed(normal_step);
        let du = STEP[ua];
        let dv = STEP[va];
        let pu = (cell[ua] * 4 * 64) as i32 + i32::from(q[ua]);
        let pv = (cell[va] * 4 * 64) as i32 + i32::from(q[va]);
        let u_min = (v[ua] * 64) as i32;
        let v_min = (v[va] * 64) as i32;
        let cu: isize = isize::from(pu == u_min + 64) - isize::from(pu == u_min);
        let cv: isize = isize::from(pv == v_min + 64) - isize::from(pv == v_min);
        let mut beside = v.map(|at| at as i32);
        beside[axis] += if positive { 1 } else { -1 };
        let over = front.wrapping_add_signed(STEP[1]);
        let own = front_light(self.volume, front).or_else(|| {
            let ground = mark_at(self.ground, &self.adj, beside) == (true, None);
            (ground && !self.volume.opaque(over)).then(|| self.volume.light(over))
        });
        let front_opaque = own.is_none();
        let mut light = own.unwrap_or(0);
        let side_u = front.wrapping_add_signed(cu * du);
        let side_v = front.wrapping_add_signed(cv * dv);
        let ou = cu != 0 && self.volume.opaque(side_u);
        let ov = cv != 0 && self.volume.opaque(side_v);
        if cu != 0 && !ou {
            light = brighter(light, self.volume.light(side_u));
        }
        if cv != 0 && !ov {
            light = brighter(light, self.volume.light(side_v));
        }
        if cu != 0 && cv != 0 && !(ou && ov) {
            let diag = side_u.wrapping_add_signed(cv * dv);
            if !self.volume.opaque(diag) {
                light = brighter(light, self.volume.light(diag));
            }
        }
        if front_opaque && light == 0 {
            // Exposed wall face whose `front` voxel is solid-centred natural ground cut by the
            // slope: take the brightest open voxel in the 3×3 stencil on the front side of the
            // wall (never behind the wall, so dark rooms/caves never leak light).
            for iv in -1isize..=1 {
                for iu in -1isize..=1 {
                    let s = front.wrapping_add_signed(iu * du + iv * dv);
                    if !self.volume.opaque(s) {
                        light = brighter(light, self.volume.light(s));
                    }
                }
            }
            if light == 0 {
                let outer = front.wrapping_add_signed(normal_step);
                if !self.volume.opaque(outer) {
                    light = brighter(light, self.volume.light(outer));
                }
            }
        }
        light
    }

    /// Emits triangles for a convex CCW natural facet polygon `poly` in `cell` via zero-alloc
    /// ear clipping. Uses exact `f64` ear and remainder areas so an apex opposite a collinear
    /// border-split edge is never clipped off (which would leave a zero-area collinear sliver).
    fn emit_natural_poly<const MOST: usize>(
        &self,
        cell: [usize; 3],
        poly: &Poly<MOST>,
        expected_normal: [i32; 3],
        block: MorkBlockId,
        out: &mut impl Gather<Quad>,
    ) {
        if poly.len < 3 {
            return;
        }
        let exp = [i64::from(expected_normal[0]), i64::from(expected_normal[1]), i64::from(expected_normal[2])];
        let exp_f = [f64::from(expected_normal[0]), f64::from(expected_normal[1]), f64::from(expected_normal[2])];
        let tri_area_f = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| -> f64 {
            let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let cx = e1[1] * e2[2] - e1[2] * e2[1];
            let cy = e1[2] * e2[0] - e1[0] * e2[2];
            let cz = e1[0] * e2[1] - e1[1] * e2[0];
            cx * exp_f[0] + cy * exp_f[1] + cz * exp_f[2]
        };
        let mut ring = [[0u16; 3]; MOST];
        let mut rf = [[0.0f64; 3]; MOST];
        let mut lights = [0u8; MOST];
        let mut n_ring = poly.len;
        // The way to the polygon's middle from a corner of it.
        let sums = [0, 1, 2].map(|k| poly.verts[..poly.len].iter().map(|vert| i32::from(vert.q[k])).sum::<i32>());
        for (i, vert) in poly.verts[..poly.len].iter().enumerate() {
            ring[i] = vert.q;
            rf[i] = vert.f;
            lights[i] = self.facet_light(
                cell,
                vert.q,
                [0, 1, 2].map(|k| sums[k] - poly.len as i32 * i32::from(vert.q[k])),
                exp,
            );
        }
        let mut total_f = 0.0f64;
        for j in 1..(n_ring - 1) {
            total_f += tri_area_f(rf[0], rf[j], rf[j + 1]);
        }
        if total_f <= 1e-9 {
            return;
        }
        while n_ring > 3 {
            let eps = total_f * 1e-6;
            let mut best_signed: Option<(usize, f64, f64)> = None;
            let mut best_any: Option<(usize, f64, f64)> = None;
            for i in 0..n_ring {
                let prev = (i + n_ring - 1) % n_ring;
                let next = (i + 1) % n_ring;
                let ear_f = tri_area_f(rf[prev], rf[i], rf[next]);
                let rest_f = total_f - ear_f;
                if ear_f <= eps || rest_f <= eps {
                    continue;
                }
                let score = ear_f.min(rest_f);
                let n_ear = tri_cross(ring[prev], ring[i], ring[next]);
                let signed_ok = dot_i64(n_ear, exp) > 0
                    && (n_ring != 4 || {
                        let opp = (i + 2) % 4;
                        dot_i64(tri_cross(ring[next], ring[opp], ring[prev]), exp) > 0
                    });
                if signed_ok && best_signed.is_none_or(|(_, bs, _)| score > bs) {
                    best_signed = Some((i, score, ear_f));
                }
                // Fallback when 1/64 quantization tilts a thin border sliver past 90 deg from
                // `exp`: still triangulate the convex `f64` polygon so the main remainder is never
                // discarded (leaving a hole). Prefer ears whose quantized area is non-zero.
                let any_score = if n_ear == [0, 0, 0] { score * 1e-3 } else { score };
                if best_any.is_none_or(|(_, bs, _)| any_score > bs) {
                    best_any = Some((i, any_score, ear_f));
                }
            }
            let Some((ear, _, ear_f)) = best_signed.or(best_any) else {
                return;
            };
            let prev = (ear + n_ring - 1) % n_ring;
            let next = (ear + 1) % n_ring;
            let n = tri_cross(ring[prev], ring[ear], ring[next]);
            if n != [0, 0, 0] {
                let face = dominant_face(if dot_i64(n, exp) > 0 { n } else { exp });
                out.push(Quad::facet(
                    cell,
                    [ring[prev], ring[ear], ring[next]],
                    block,
                    face,
                    [lights[prev], lights[ear], lights[next]],
                    false,
                ));
            }
            for j in ear..(n_ring - 1) {
                ring[j] = ring[j + 1];
                rf[j] = rf[j + 1];
                lights[j] = lights[j + 1];
            }
            n_ring -= 1;
            total_f -= ear_f;
        }
        let n = tri_cross(ring[0], ring[1], ring[2]);
        if n != [0, 0, 0] {
            let face = dominant_face(if dot_i64(n, exp) > 0 { n } else { exp });
            out.push(Quad::facet(
                cell,
                [ring[0], ring[1], ring[2]],
                block,
                face,
                [lights[0], lights[1], lights[2]],
                false,
            ));
        }
    }

    /// Emits natural facets for a single voxel-split cell `(cx, cy, cz)`.
    fn emit_split_cell(&self, cell_pos: [usize; 3], d: &[i16; 8], out: &mut impl Gather<Quad>) {
        let [cx, cy, cz] = cell_pos;
        let ci = cell_index(cx, cy, cz);
        let marked = self.ground.dug_mask(ci) | self.ground.whole_mask(ci);
        let mut grads = [[0i32; 3]; 6];
        for (t, g) in grads.iter_mut().enumerate() {
            *g = tet_gradient(d, t);
        }
        for ly in 0..CELL_VOXELS {
            for lz in 0..CELL_VOXELS {
                for lx in 0..CELL_VOXELS {
                    let bit = lx + CELL_VOXELS * (lz + CELL_VOXELS * ly);
                    if marked >> bit & 1 != 0 {
                        continue;
                    }
                    let local_v = [cx * 4 + lx, cy * 4 + ly, cz * 4 + lz];
                    let l = [lx as i32, ly as i32, lz as i32];
                    let mut block: Option<MorkBlockId> = None;
                    for (t, &g) in grads.iter().enumerate() {
                        let [a, b, c] = tet_axes(t);
                        if l[a] < l[b] || l[b] < l[c] || !crosses_voxel(d[0], g, l) {
                            continue;
                        }
                        let poly = slice_voxel_tet(d[0], g, l, [a, b, c]);
                        if poly.len < 3 {
                            continue;
                        }
                        let normal = [-g[0], -g[1], -g[2]];
                        if self.coplanar_hidden_by_whole(local_v, &poly, normal) {
                            continue;
                        }
                        let blk = *block.get_or_insert_with(|| self.natural_block(local_v));
                        self.emit_natural_poly(cell_pos, &poly, normal, blk, out);
                    }
                }
            }
        }
    }

    /// Returns true if a voxel-local natural facet lies coplanar on one of `local_v`'s 6 integer
    /// faces facing into an adjacent marked voxel that covers that face (buried solid-against-solid interface).
    fn coplanar_hidden_by_whole(&self, local_v: [usize; 3], poly: &Slice, normal: [i32; 3]) -> bool {
        for axis in 0..3 {
            if normal[axis] == 0 {
                continue;
            }
            let target =
                if normal[axis] > 0 { ((local_v[axis] % 4) + 1) as u16 * 64 } else { (local_v[axis] % 4) as u16 * 64 };
            if poly.verts[..poly.len].iter().all(|v| v.q[axis] == target) {
                let mut beside = [local_v[0] as i32, local_v[1] as i32, local_v[2] as i32];
                beside[axis] += if normal[axis] > 0 { 1 } else { -1 };
                if let (true, Some(Mark::Whole | Mark::Shaped(_))) = mark_at(self.ground, &self.adj, beside) {
                    let front_vol = volume_index(
                        (CENTRE as i32 + beside[0]) as usize,
                        (CENTRE as i32 + beside[1]) as usize,
                        (CENTRE as i32 + beside[2]) as usize,
                    );
                    if covers_whole(self.volume, front_vol, 2 * axis + usize::from(normal[axis] > 0)) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Emits natural facets at cell resolution for an unsplit cell `(cx, cy, cz)`, splitting any
    /// polygon edge lying on a face whose neighbour cell is voxel-split (or on a chunk border) at
    /// exact unit-voxel crossings so T-junctions cannot form.
    fn emit_unsplit_cell(
        &self,
        cell_pos: [usize; 3],
        d: &[i16; 8],
        block: MorkBlockId,
        split_faces: u8,
        out: &mut impl Gather<Quad>,
    ) {
        for t in 0..6 {
            if let Some((poly, normal)) = unsplit_poly(d, t, split_faces) {
                self.emit_natural_poly(cell_pos, &poly, normal, block, out);
            }
        }
    }

    /// Whether the unsplit cell at `cell`, blending the lights of its corners over up to four voxels, is drawn darker
    /// somewhere than the sim: than the light of the voxel shown there or, where the ground shuts that, of the one over it.
    /// Such a cell is split, as a facet in one voxel is never under that voxel's light.
    fn blends_too_dark(&self, cell: [usize; 3], d: &[i16; 8], split_faces: u8) -> bool {
        (0..6).any(|t| {
            let Some((poly, normal)) = unsplit_poly(d, t, split_faces) else { return false };
            let mut drawn = Drawn { quads: [Quad::default(); MOST_TRIANGLES], len: 0 };
            self.emit_natural_poly(cell, &poly, normal, AIR, &mut drawn);
            let drawn = &drawn.quads[..drawn.len];
            let least = |a: u8, b: u8| (a & 15).min(b & 15) | (a >> 4).min(b >> 4) << 4;
            let Some(least) = drawn.iter().flat_map(|quad| quad.facet_lights()).reduce(least) else { return false };
            let (g, axes) = (normal.map(|c| -c), tet_axes(t));
            // The triangles and the voxels' slices are of one plane: seen along the axis it faces most, neither is edge-on.
            let across = dominant_face(normal.map(i64::from)) / 2;
            let flat = [(across + 1) % 3, (across + 2) % 3];
            (0..CELL_VOXELS.pow(3)).any(|n| {
                let [x, y, z] = [n % CELL_VOXELS, n / (CELL_VOXELS * CELL_VOXELS), n / CELL_VOXELS % CELL_VOXELS];
                let l = [x as i32, y as i32, z as i32];
                if l[axes[0]] < l[axes[1]] || l[axes[1]] < l[axes[2]] || !crosses_voxel(d[0], g, l) {
                    return false;
                }
                let at = volume_index(CENTRE + cell[0] * 4 + x, CENTRE + cell[1] * 4 + y, CENTRE + cell[2] * 4 + z);
                let seen = [at, at.wrapping_add_signed(STEP[1])].into_iter().find(|&v| !self.volume.opaque(v));
                let sim = seen.map_or(0, |v| self.volume.light(v));
                if brighter(sim, least) == least {
                    return false;
                }
                let slice = slice_voxel_tet(d[0], g, l, axes);
                let corner = |n: usize| flat.map(|k| slice.verts[n % slice.len].f[k] * 64.0);
                slice.len >= 3
                    && (0..slice.len)
                        .any(|n| drawn.iter().any(|&quad| passes_under(quad, flat, [corner(n), corner(n + 1)], sim)))
            })
        })
    }

    /// Whether unmarked natural ground shows its cut side toward the voxel beside it, which has the mark
    /// `beside`: it is dug, or what stands there does not cover the side, by `covered`. That is a block one sees
    /// through, such as a window, and near by a shape too. The one rule for it near by and far away.
    fn shows_a_cut(beside: Option<Mark>, covered: impl FnOnce() -> bool) -> bool {
        match beside {
            Some(Mark::Nothing) => true,
            Some(Mark::Whole | Mark::Shaped(_)) => !covered(),
            None => false,
        }
    }

    /// Emits all fine voxel faces for `Mark::Whole`, the solids of `Mark::Shaped`, natural-vs-`Mark::Nothing` (and non-opaque
    /// `Mark::Whole`) cut faces, and non-air `Mark::Nothing` blocks (e.g. non-solid lamps).
    fn emit_fine_faces(&self, out: &mut impl Gather<Quad>) {
        for cy in 0..CHUNK_CELLS {
            for cz in 0..CHUNK_CELLS {
                for cx in 0..CHUNK_CELLS {
                    let ci = cell_index(cx, cy, cz);
                    let cell_d = self.ground.cell_depths(ci);
                    for ly in 0..CELL_VOXELS {
                        for lz in 0..CELL_VOXELS {
                            for lx in 0..CELL_VOXELS {
                                let v = [cx * 4 + lx, cy * 4 + ly, cz * 4 + lz];
                                let vol_v = volume_index(CENTRE + v[0], CENTRE + v[1], CENTRE + v[2]);
                                if self.volume.ladder(vol_v).is_some() {
                                    continue;
                                }
                                let own = self.ground.mark(v);
                                self.emit_voxel_faces([cx, cy, cz], &cell_d, v, vol_v, own, out);
                            }
                        }
                    }
                }
            }
        }
    }

    fn emit_voxel_faces(
        &self,
        cell_pos: [usize; 3],
        cell_d: &[i16; 8],
        v: [usize; 3],
        vol_v: usize,
        own: Option<Mark>,
        out: &mut impl Gather<Quad>,
    ) {
        if let Some(Mark::Shaped(shape)) = own {
            return self.emit_shape(cell_pos, cell_d, (v, vol_v), shape, out);
        }
        for (face, dir) in FACE_DIR.iter().enumerate() {
            let axis = face / 2;
            let positive = face % 2 == 1;
            let front = vol_v.wrapping_add_signed(if positive { STEP[axis] } else { -STEP[axis] });
            match own {
                Some(Mark::Whole | Mark::Shaped(_)) => self.emit_whole(cell_pos, cell_d, (v, vol_v), face, out),
                None => {
                    let beside = [v[0] as i32 + dir[0], v[1] as i32 + dir[1], v[2] as i32 + dir[2]];
                    let (_, beside_mark) = mark_at(self.ground, &self.adj, beside);
                    if Self::shows_a_cut(beside_mark, || covers_whole(self.volume, front, face)) {
                        let block = self.natural_block(v);
                        if block != AIR {
                            self.emit_clipped_face(cell_pos, cell_d, v, vol_v, face, block, true, out);
                        }
                    }
                }
                Some(Mark::Nothing) => {
                    if shows_whole(self.volume, vol_v, front, face) {
                        self.emit_marked_face(cell_pos, cell_d, v, front, face, self.volume.id(vol_v), out);
                    }
                }
            }
        }
    }

    /// Emits a whole face of the marked voxel `v`, at `vol_v` in the volume, where it is seen.
    fn emit_whole(
        &self,
        cell_pos: [usize; 3],
        cell_d: &[i16; 8],
        (v, vol_v): ([usize; 3], usize),
        face: usize,
        out: &mut impl Gather<Quad>,
    ) {
        let dir = FACE_DIR[face];
        let (beside_loaded, beside_mark) = mark_at(self.ground, &self.adj, [0, 1, 2].map(|k| v[k] as i32 + dir[k]));
        let block = self.volume.id(vol_v);
        if !beside_loaded || beside_mark.is_some() {
            let step = STEP[face / 2];
            let front = vol_v.wrapping_add_signed(if face % 2 == 1 { step } else { -step });
            if shows_whole(self.volume, vol_v, front, face) {
                self.emit_marked_face(cell_pos, cell_d, v, front, face, block, out);
            }
        } else {
            // Meeting unmarked natural ground: keep the `depth <= 0` open part.
            self.emit_clipped_face(cell_pos, cell_d, v, vol_v, face, block, false, out);
        }
    }

    /// Emits a full marked voxel face (`Mark::Whole` or non-air `Mark::Nothing` meeting a marked or
    /// unloaded neighbour). Uses one `Quad::new` whenever no face edge crosses `depth == 0`, and
    /// splits straddling edges at their canonical `cross_int` vertex so doorways/walls cutting
    /// through a natural hillside stay strictly watertight with zero T-junctions.
    #[allow(clippy::too_many_arguments)]
    fn emit_marked_face(
        &self,
        cell_pos: [usize; 3],
        cell_d: &[i16; 8],
        v: [usize; 3],
        front: usize,
        face: usize,
        block: MorkBlockId,
        out: &mut impl Gather<Quad>,
    ) {
        let axis = face / 2;
        let (_, ua, va) = AXES[axis];
        let dir = FACE_DIR[face];
        let quad_pts = face_quad_pts(v, face);
        let depths = quad_pts.map(|p| corner_depth(cell_d, p));
        let all_pos = depths.iter().all(|&d| d > 0);
        let all_nonpos = depths.iter().all(|&d| d <= 0);
        if !all_pos && !all_nonpos {
            let lv = [(v[0] % 4) as i32, (v[1] % 4) as i32, (v[2] % 4) as i32];
            let beside = [v[0] as i32 + dir[0], v[1] as i32 + dir[1], v[2] as i32 + dir[2]];
            let is_unmarked_or_corner = |p: [i32; 3]| {
                let outside = (0..3).filter(|&k| !(0..16).contains(&p[k])).count();
                if outside > 1 {
                    return true;
                }
                matches!(mark_at(self.ground, &self.adj, p), (true, None))
            };
            let mut poly = <Poly>::empty();
            let mut first_mid: Option<usize> = None;
            for i in 0..4 {
                let j = (i + 1) % 4;
                poly.push(corner_vert(quad_pts[i]));
                if (depths[i] > 0) != (depths[j] > 0) {
                    // Only split an edge that physically touches an unmarked natural voxel (the
                    // only case where a neighbouring natural facet or clipped cut can place a
                    // `cross_int` vertex on this edge). Faces surrounded by marked voxels stay
                    // `Quad::new` with full corner AO.
                    let e_ax = if quad_pts[i][ua] == quad_pts[j][ua] { ua } else { va };
                    let step = if quad_pts[i][e_ax] == lv[e_ax] { -1 } else { 1 };
                    let mut sv = [v[0] as i32, v[1] as i32, v[2] as i32];
                    let mut sf = beside;
                    sv[e_ax] += step;
                    sf[e_ax] += step;
                    if is_unmarked_or_corner(sv) || is_unmarked_or_corner(sf) {
                        let prev_len = poly.len;
                        poly.push(cross_int(quad_pts[i], depths[i], quad_pts[j], depths[j]));
                        if poly.len > prev_len && poly.verts[prev_len].q != corner_vert(quad_pts[j]).q {
                            first_mid.get_or_insert(prev_len);
                        }
                    }
                }
            }
            if poly.len > 1 && poly.verts[poly.len - 1].q == poly.verts[0].q {
                poly.len -= 1;
            }
            if let Some(pivot) = first_mid.filter(|&p| p < poly.len && poly.len > 4) {
                let v0 = poly.verts[pivot].q;
                let l0 = self.cut_vert_light(v, face, cell_pos, v0);
                let mut prev_v = poly.verts[(pivot + 1) % poly.len].q;
                let mut prev_l = self.cut_vert_light(v, face, cell_pos, prev_v);
                for step in 2..poly.len {
                    let cur_v = poly.verts[(pivot + step) % poly.len].q;
                    let cur_l = self.cut_vert_light(v, face, cell_pos, cur_v);
                    out.push(Quad::facet(cell_pos, [v0, prev_v, cur_v], block, face, [l0, prev_l, cur_l], true));
                    prev_v = cur_v;
                    prev_l = cur_l;
                }
                return;
            }
        }
        let lit = face_corners(self.volume, front, (STEP[ua], STEP[va]));
        out.push(Quad::new(Grid::FINE, v, face, block, lit));
    }

    /// Emits either one `Quad::new` (when the whole voxel face is kept) or clipped `Quad::facet`
    /// triangles (`cut = true`) for voxel `v`'s face `face`.
    /// `keep_filled`: `true` keeps `depth > 0` (natural ground cut), `false` keeps `depth <= 0`
    /// (`Mark::Whole` face exposed against unmarked natural ground).
    #[allow(clippy::too_many_arguments)]
    fn emit_clipped_face(
        &self,
        cell_pos: [usize; 3],
        cell_d: &[i16; 8],
        v: [usize; 3],
        vol_v: usize,
        face: usize,
        block: MorkBlockId,
        keep_filled: bool,
        out: &mut impl Gather<Quad>,
    ) {
        let axis = face / 2;
        let positive = face % 2 == 1;
        let (b_ax, c_ax) = ((axis + 1) % 3, (axis + 2) % 3);
        let lv = [(v[0] % 4) as i32, (v[1] % 4) as i32, (v[2] % 4) as i32];
        let quad_pts = face_quad_pts(v, face);
        let depths = quad_pts.map(|p| corner_depth(cell_d, p));
        let all_pos = depths.iter().all(|&d| d > 0);
        let all_nonpos = depths.iter().all(|&d| d <= 0);
        if (keep_filled && all_nonpos) || (!keep_filled && all_pos) {
            return;
        }
        let whole_face = if keep_filled {
            all_pos
        } else {
            all_nonpos
                && (depths.iter().any(|&d| d != 0) || !beside_solid_at_zero(self.ground, &self.adj, v, face, &quad_pts))
        };
        let front = vol_v.wrapping_add_signed(if positive { STEP[axis] } else { -STEP[axis] });
        // Where the ground shuts the voxel before it and yet is under all of it, the face goes out as a cut one, which the
        // client lights from over the ground.
        let over_shut = whole_face && !keep_filled && front_light(self.volume, front).is_none();
        if whole_face && !over_shut {
            let (_, ua, va) = AXES[axis];
            let lit = if front_light(self.volume, front).is_none() {
                let mut base_p = lv;
                base_p[axis] += i32::from(positive);
                [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(du, dv)| {
                    let mut p = base_p;
                    p[ua] += du;
                    p[va] += dv;
                    let light = self.cut_vert_light(v, face, cell_pos, corner_vert(p).q);
                    super::Corner { light, ao: 3 }
                })
            } else {
                face_corners(self.volume, front, (STEP[ua], STEP[va]))
            };
            out.push(Quad::new(Grid::FINE, v, face, block, lit));
            return;
        }
        let halves: [&[usize]; 2] = if lv[b_ax] == lv[c_ax] { [&[0, 1, 2], &[0, 2, 3]] } else { [&[0, 1, 2, 3], &[]] };
        for half in halves.into_iter().filter(|h| !h.is_empty()) {
            if !keep_filled && !whole_face && half.iter().all(|&i| depths[i] == 0) {
                let mut pts_arr = [[0i32; 3]; 4];
                for (k, &i) in half.iter().enumerate() {
                    pts_arr[k] = quad_pts[i];
                }
                if beside_solid_at_zero(self.ground, &self.adj, v, face, &pts_arr[..half.len()]) {
                    continue;
                }
            }
            let poly = clip_face_half(&quad_pts, &depths, half, keep_filled);
            if poly.len < 3 {
                continue;
            }
            let mut exp = [0i64; 3];
            exp[axis] = if positive { 1 } else { -1 };
            let at = |k: usize| poly.verts[k % poly.len].q;
            let faces_out = |a, b, c| dot_i64(tri_cross(a, b, c), exp) > 0;
            // Where a crossing rounds onto a corner, three of the corners can lie in one line. The triangles then go
            // round from one that leaves none of them empty: a triangle left out takes the corner on its edge along,
            // and the face beside, which has that corner, no longer meets this one.
            let start = (0..poly.len)
                .find(|&s| (s + 1..s + poly.len - 1).all(|k| faces_out(at(s), at(k), at(k + 1))))
                .unwrap_or(0);
            let v0 = at(start);
            let l0 = self.cut_vert_light(v, face, cell_pos, v0);
            let mut prev_v = at(start + 1);
            let mut prev_l = self.cut_vert_light(v, face, cell_pos, prev_v);
            for k in start + 2..start + poly.len {
                let cur_v = at(k);
                let cur_l = self.cut_vert_light(v, face, cell_pos, cur_v);
                if faces_out(v0, prev_v, cur_v) {
                    out.push(Quad::facet(cell_pos, [v0, prev_v, cur_v], block, face, [l0, prev_l, cur_l], true));
                }
                prev_v = cur_v;
                prev_l = cur_l;
            }
        }
    }

    /// Whether `v`'s `+y` top face is completely covered or coplanar with solid unmarked natural
    /// ground in the voxel above `v` (even if `above` is a sliver whose sampled block is air).
    fn above_covered_by_natural(&self, v: [usize; 3]) -> bool {
        let above = [v[0] as i32, v[1] as i32 + 1, v[2] as i32];
        if !matches!(mark_at(self.ground, &self.adj, above), (true, None)) {
            return false;
        }
        let cell_d = self.ground.cell_depths(cell_index(v[0] / 4, v[1] / 4, v[2] / 4));
        let quad_pts = face_quad_pts(v, 3);
        let depths = quad_pts.map(|p| corner_depth(&cell_d, p));
        depths.iter().all(|&d| d > 0)
            || (depths.iter().all(|&d| d >= 0) && beside_solid_at_zero(self.ground, &self.adj, v, 3, &quad_pts))
    }

    /// Emits all ladder quads for this chunk on faceted ground, suppressing
    /// top faces that would lie buried inside or coplanar with unmarked natural ground above.
    fn emit_ladders(&self, out: &mut impl Gather<Quad>) {
        for i in 0..VOLUME {
            let (x, y, z) = local_xyz(i);
            let voxel = volume_index(CENTRE + x, CENTRE + y, CENTRE + z);
            let Some(facing) = self.volume.ladder(voxel) else {
                continue;
            };
            let block = self.volume.id(voxel);
            let (axis, toward_wall) = facing.direction();
            let (_, ua, va) = AXES[axis];
            let face = 2 * axis + usize::from(!toward_wall);
            let lit = corners(self.volume, voxel, (STEP[ua], STEP[va]));
            let across = STEP[super::rungs_axis(facing)];
            let joined =
                [-across, across].map(|step| self.volume.ladder(voxel.wrapping_add_signed(step)) == Some(facing));
            out.push(Quad::new(Grid::FINE, [x, y, z], face, block, lit).of_ladder(facing, joined));
            let above = voxel.wrapping_add_signed(STEP[1]);
            if self.volume.ladder(above) != Some(facing)
                && !self.volume.opaque(above)
                && !self.above_covered_by_natural([x, y, z])
            {
                let (axis, ua, va) = AXES[1];
                let lit = corners(self.volume, above, (STEP[ua], STEP[va]));
                out.push(Quad::new(Grid::FINE, [x, y, z], 2 * axis + 1, block, lit).of_ladder(facing, joined));
            }
        }
    }

    /// Emits natural-ground cut faces at coarse levels so dug holes stay watertight from afar, and ground
    /// behind a window doesn't go missing.
    fn emit_coarse_cuts(&self, out: &mut impl Gather<Quad>) {
        for cy in 0..CHUNK_CELLS {
            for cz in 0..CHUNK_CELLS {
                for cx in 0..CHUNK_CELLS {
                    let ci = cell_index(cx, cy, cz);
                    let cell_d = self.ground.cell_depths(ci);
                    for ly in 0..CELL_VOXELS {
                        for lz in 0..CELL_VOXELS {
                            for lx in 0..CELL_VOXELS {
                                let v = [cx * 4 + lx, cy * 4 + ly, cz * 4 + lz];
                                if self.ground.mark(v).is_some() {
                                    continue;
                                }
                                let vol_v = volume_index(CENTRE + v[0], CENTRE + v[1], CENTRE + v[2]);
                                for (face, dir) in FACE_DIR.iter().enumerate() {
                                    let beside = [v[0] as i32 + dir[0], v[1] as i32 + dir[1], v[2] as i32 + dir[2]];
                                    let (_, beside_mark) = mark_at(self.ground, &self.adj, beside);
                                    let step = STEP[face / 2];
                                    let front = vol_v.wrapping_add_signed(if face % 2 == 1 { step } else { -step });
                                    // A shape is drawn far away as the cube it replaces.
                                    if Self::shows_a_cut(beside_mark, || self.volume.opaque(front)) {
                                        let blk = self.natural_block(v);
                                        if blk != AIR {
                                            self.emit_clipped_face(
                                                [cx, cy, cz],
                                                &cell_d,
                                                v,
                                                vol_v,
                                                face,
                                                blk,
                                                true,
                                                out,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The 4 cell-local integer corners (`0..=4`) of voxel `v`'s face `face`, ordered CCW from outside.
fn face_quad_pts(v: [usize; 3], face: usize) -> [[i32; 3]; 4] {
    let axis = face / 2;
    let positive = face % 2 == 1;
    let (b_ax, c_ax) = ((axis + 1) % 3, (axis + 2) % 3);
    let mut base = [(v[0] % 4) as i32, (v[1] % 4) as i32, (v[2] % 4) as i32];
    base[axis] += i32::from(positive);
    let at = |i: i32, j: i32| {
        let mut p = base;
        p[b_ax] += i;
        p[c_ax] += j;
        p
    };
    if positive { [at(0, 0), at(1, 0), at(1, 1), at(0, 1)] } else { [at(0, 0), at(0, 1), at(1, 1), at(1, 0)] }
}

/// Returns whether the unmarked natural voxel across `face` from `v` is solid (`depth > 0`) just
/// inside the face at the centroid of `tri_pts` (breaks exact `depth == 0` coplanar ties).
fn beside_solid_at_zero(
    ground: &ChunkGround,
    adj: &[Option<&ChunkGround>; 6],
    v: [usize; 3],
    face: usize,
    tri_pts: &[[i32; 3]],
) -> bool {
    let axis = face / 2;
    let positive = face % 2 == 1;
    let mut beside_v = [v[0] as i32, v[1] as i32, v[2] as i32];
    beside_v[axis] += if positive { 1 } else { -1 };
    let Some(bg) = ground_at(ground, adj, beside_v) else { return false };
    let bc = [
        beside_v[0].rem_euclid(16) as usize / 4,
        beside_v[1].rem_euclid(16) as usize / 4,
        beside_v[2].rem_euclid(16) as usize / 4,
    ];
    let mut mid = [0i32; 3];
    for p in tri_pts {
        for k in 0..3 {
            mid[k] += p[k];
        }
    }
    let unit = crate::movement::facets::VOXEL;
    let n_pts = tri_pts.len() as i32;
    let mut place = [0i32; 3];
    for k in 0..3 {
        place[k] = if k == axis {
            beside_v[axis].rem_euclid(4) * unit + if positive { unit / 4 } else { (3 * unit) / 4 }
        } else {
            (mid[k] * unit) / n_pts
        };
    }
    bg.depth_at(cell_index(bc[0], bc[1], bc[2]), place) > 0
}

/// Clips one face half (`half` indices into `quad_pts`) against `depth > 0` or `depth <= 0`.
fn clip_face_half(quad_pts: &[[i32; 3]; 4], depths: &[i64; 4], half: &[usize], keep_filled: bool) -> Poly {
    let mut poly = Poly::empty();
    for idx in 0..half.len() {
        let i = half[idx];
        let j = half[(idx + 1) % half.len()];
        let in_i = if keep_filled { depths[i] > 0 } else { depths[i] <= 0 };
        let in_j = if keep_filled { depths[j] > 0 } else { depths[j] <= 0 };
        if in_i {
            poly.push(corner_vert(quad_pts[i]));
        }
        if in_i != in_j {
            poly.push(cross_int(quad_pts[i], depths[i], quad_pts[j], depths[j]));
        }
    }
    if poly.len > 1 && poly.verts[poly.len - 1].q == poly.verts[0].q {
        poly.len -= 1;
    }
    poly
}

/// Returns the `ChunkGround` holding chunk-relative voxel `p` (`-1..=16`, at most one axis outside).
fn ground_at<'a>(ground: &'a ChunkGround, adj: &[Option<&'a ChunkGround>; 6], p: [i32; 3]) -> Option<&'a ChunkGround> {
    if (0..16).contains(&p[0]) && (0..16).contains(&p[1]) && (0..16).contains(&p[2]) {
        return Some(ground);
    }
    let face = if p[0] < 0 {
        0
    } else if p[0] >= 16 {
        1
    } else if p[1] < 0 {
        2
    } else if p[1] >= 16 {
        3
    } else if p[2] < 0 {
        4
    } else {
        5
    };
    adj[face]
}

/// Whether the plane of the ground in a tetrahedron of gradient `g` passes through the unit cube at `l`: where it does not,
/// `slice_voxel_tet` finds nothing.
#[inline]
fn crosses_voxel(d0: i16, g: [i32; 3], l: [i32; 3]) -> bool {
    let low = tet_depth(d0, g, l) + g.iter().map(|&g| i64::from(g.min(0))).sum::<i64>();
    let high = low + g.iter().map(|&g| i64::from(g.abs())).sum::<i64>();
    low <= 0 && high > 0
}

/// Intersects the plane `tet_depth == 0` with the convex polyhedron `(cell tet t) ∩ (unit voxel l)`.
///
/// Because `tet t` (`p[a] >= p[b] >= p[c]`) intersected with a unit voxel box `[lx..lx+1]×...` is
/// always a unit cube (12 edges), a triangular prism (9 edges), or a mini-tetrahedron (6 edges)
/// whose vertices are integer voxel corners, every crossing is computed canonically via `cross_int`.
fn slice_voxel_tet(d0: i16, g: [i32; 3], l: [i32; 3], axes: [usize; 3]) -> Slice {
    let [a, b, c] = axes;
    let mut edges = [([0i32; 3], [0i32; 3]); 12];
    let n_edges: usize;
    let pt = |da: i32, db: i32, dc: i32| {
        let mut p = l;
        p[a] += da;
        p[b] += db;
        p[c] += dc;
        p
    };
    if l[a] > l[b] && l[b] > l[c] {
        // Whole unit cube: 12 axis-aligned edges.
        let c000 = pt(0, 0, 0);
        let c100 = pt(1, 0, 0);
        let c010 = pt(0, 1, 0);
        let c110 = pt(1, 1, 0);
        let c001 = pt(0, 0, 1);
        let c101 = pt(1, 0, 1);
        let c011 = pt(0, 1, 1);
        let c111 = pt(1, 1, 1);
        edges = [
            (c000, c100),
            (c010, c110),
            (c001, c101),
            (c011, c111),
            (c000, c010),
            (c100, c110),
            (c001, c011),
            (c101, c111),
            (c000, c001),
            (c100, c101),
            (c010, c011),
            (c110, c111),
        ];
        n_edges = 12;
    } else if l[a] == l[b] && l[b] > l[c] {
        // Triangular prism extruded along `c`: base triangle (a, b) ∈ {(0,0), (1,0), (1,1)}.
        let p000 = pt(0, 0, 0);
        let p100 = pt(1, 0, 0);
        let p110 = pt(1, 1, 0);
        let p001 = pt(0, 0, 1);
        let p101 = pt(1, 0, 1);
        let p111 = pt(1, 1, 1);
        edges[..9].copy_from_slice(&[
            (p000, p100),
            (p100, p110),
            (p000, p110),
            (p001, p101),
            (p101, p111),
            (p001, p111),
            (p000, p001),
            (p100, p101),
            (p110, p111),
        ]);
        n_edges = 9;
    } else if l[a] > l[b] && l[b] == l[c] {
        // Triangular prism extruded along `a`: base triangle (b, c) ∈ {(0,0), (1,0), (1,1)}.
        let p000 = pt(0, 0, 0);
        let p010 = pt(0, 1, 0);
        let p011 = pt(0, 1, 1);
        let p100 = pt(1, 0, 0);
        let p110 = pt(1, 1, 0);
        let p111 = pt(1, 1, 1);
        edges[..9].copy_from_slice(&[
            (p000, p010),
            (p010, p011),
            (p000, p011),
            (p100, p110),
            (p110, p111),
            (p100, p111),
            (p000, p100),
            (p010, p110),
            (p011, p111),
        ]);
        n_edges = 9;
    } else {
        // Mini-tetrahedron: (0,0,0), (1,0,0), (1,1,0), (1,1,1).
        let p0 = pt(0, 0, 0);
        let p1 = pt(1, 0, 0);
        let p2 = pt(1, 1, 0);
        let p3 = pt(1, 1, 1);
        edges[..6].copy_from_slice(&[(p0, p1), (p0, p2), (p0, p3), (p1, p2), (p1, p3), (p2, p3)]);
        n_edges = 6;
    }

    let mut poly = Slice::empty();
    for &(u, v) in &edges[..n_edges] {
        let du = tet_depth(d0, g, u);
        let dv = tet_depth(d0, g, v);
        if (du > 0) != (dv > 0) {
            poly.push_unique(cross_int(u, du, v, dv));
        }
    }
    if poly.len >= 3 {
        sort_ccw(&mut poly, [-g[0], -g[1], -g[2]]);
    }
    poly
}

/// Collects intermediate unit-voxel crossings along edge `(a, b)` on one flagged outer `face`.
fn collect_face_edge_splits(
    a: Vert,
    b: Vert,
    d: &[i16; 8],
    g: [i32; 3],
    axes: [usize; 3],
    face: usize,
    add_mid: &mut impl FnMut(Vert),
) {
    let face_axis = face / 2;
    let bound_q = if face % 2 == 1 { 256u16 } else { 0u16 };
    if a.q[face_axis] != bound_q || b.q[face_axis] != bound_q {
        return;
    }
    let bound = if face % 2 == 1 { 4i32 } else { 0i32 };
    let (u_ax, v_ax) = ((face_axis + 1) % 3, (face_axis + 2) % 3);
    let u_pos = axes.iter().position(|&ax| ax == u_ax).expect("axis");
    let v_pos = axes.iter().position(|&ax| ax == v_ax).expect("axis");
    let in_tet_face = |u: i32, v: i32| {
        let mut p = [0i32; 3];
        p[face_axis] = bound;
        p[u_ax] = u;
        p[v_ax] = v;
        p[axes[0]] >= p[axes[1]] && p[axes[1]] >= p[axes[2]] && (if u_pos < v_pos { u >= v } else { v >= u })
    };
    for k in 1..4i32 {
        for step in 0..4i32 {
            if in_tet_face(k, step) && in_tet_face(k, step + 1) {
                let mut p0 = [0; 3];
                p0[face_axis] = bound;
                p0[u_ax] = k;
                p0[v_ax] = step;
                let mut p1 = p0;
                p1[v_ax] = step + 1;
                let (d0_v, d1_v) = (tet_depth(d[0], g, p0), tet_depth(d[0], g, p1));
                if (d0_v > 0) != (d1_v > 0) {
                    add_mid(cross_int(p0, d0_v, p1, d1_v));
                }
            }
            if in_tet_face(step, k) && in_tet_face(step + 1, k) {
                let mut p0 = [0; 3];
                p0[face_axis] = bound;
                p0[u_ax] = step;
                p0[v_ax] = k;
                let mut p1 = p0;
                p1[u_ax] = step + 1;
                let (d0_v, d1_v) = (tet_depth(d[0], g, p0), tet_depth(d[0], g, p1));
                if (d0_v > 0) != (d1_v > 0) {
                    add_mid(cross_int(p0, d0_v, p1, d1_v));
                }
            }
        }
    }
    // Also handle edges lying strictly along a `depth == 0` cell edge or diagonal.
    if a.q[u_ax].is_multiple_of(64)
        && a.q[v_ax].is_multiple_of(64)
        && b.q[u_ax].is_multiple_of(64)
        && b.q[v_ax].is_multiple_of(64)
    {
        let (au, av) = (i32::from(a.q[u_ax] / 64), i32::from(a.q[v_ax] / 64));
        let (du, dv) = (i32::from(b.q[u_ax] / 64) - au, i32::from(b.q[v_ax] / 64) - av);
        let steps = du.abs().max(dv.abs());
        if steps > 1 && (du == 0 || dv == 0 || du.abs() == dv.abs()) {
            let (su, sv) = (du.signum(), dv.signum());
            for s in 1..steps {
                let mut p = [0i32; 3];
                p[face_axis] = bound;
                p[u_ax] = au + s * su;
                p[v_ax] = av + s * sv;
                if tet_depth(d[0], g, p) == 0 {
                    add_mid(corner_vert(p));
                }
            }
        }
    }
}

/// The most triangles one polygon is cut into: two fewer than its corners.
const MOST_TRIANGLES: usize = 30;

/// How far under the sim's level a blend may come out by rounding alone: a corner lies on a 1/64 grid, off the plane it is
/// of. Far less than the check of a picture lets pass.
const ROUNDING: f64 = 0.02;

/// The triangles one polygon is drawn as.
struct Drawn {
    quads: [Quad; MOST_TRIANGLES],
    len: usize,
}

impl Gather<Quad> for Drawn {
    fn clear(&mut self) {
        self.len = 0;
    }

    fn push(&mut self, quad: Quad) {
        self.quads[self.len] = quad;
        self.len += 1;
    }
}

/// Whether the triangle `quad` is drawn darker than `sim` somewhere on the line `ends` in its plane, seen along the axes
/// `flat`. Over a voxel's slice a blend is least on the slice's edge, where the edge starts, ends, or goes from one triangle
/// to the next, as no corner of a triangle inside it is under the voxel's light.
#[allow(clippy::suboptimal_flops)]
fn passes_under(quad: Quad, flat: [usize; 2], ends: [[f64; 2]; 2], sim: u8) -> bool {
    let corners = quad.facet_verts().map(|v| flat.map(|k| f64::from(v[k])));
    let twice = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let area = twice(corners[0], corners[1], corners[2]);
    if area == 0.0 {
        return false;
    }
    // Each corner's share of the light at the two ends; between them it goes straight.
    let shares = [0, 1, 2].map(|k| ends.map(|p| twice(p, corners[(k + 1) % 3], corners[(k + 2) % 3]) / area));
    // The part of the line in the triangle, or by rounding beside it.
    let (mut from, mut to) = (0.0f64, 1.0f64);
    for [start, end] in shares.map(|share| share.map(|share| share + ROUNDING)) {
        match (start >= 0.0, end >= 0.0) {
            (true, true) => {}
            (false, false) => return false,
            (false, true) => from = from.max(start / (start - end)),
            (true, false) => to = to.min(start / (start - end)),
        }
    }
    let lights = quad.facet_lights();
    from <= to
        && [from, to].into_iter().any(|along| {
            [4, 0].into_iter().any(|shift| {
                let level = |light: u8| f64::from(light >> shift & 15);
                let drawn: f64 =
                    (0..3).map(|k| level(lights[k]) * (shares[k][0] + along * (shares[k][1] - shares[k][0]))).sum();
                drawn < level(sim) - 2.0 * ROUNDING
            })
        })
}

/// The polygon of the ground in tetrahedron `t` of an unsplit cell, and the way it faces: its edges on the faces in
/// `split_faces` cut at each voxel.
fn unsplit_poly(d: &[i16; 8], t: usize, split_faces: u8) -> Option<(Poly, [i32; 3])> {
    let normal = tet_gradient(d, t).map(|c| -c);
    let corners = tet_corners(t);
    let mut poly = Poly::empty();
    for i in 0..4 {
        for j in (i + 1)..4 {
            let (ca, cb) = (corners[i], corners[j]);
            let (da, db) = (i64::from(d[ca]) * 4, i64::from(d[cb]) * 4);
            if (da > 0) != (db > 0) {
                poly.push_unique(cross_int(cell_corner_pos(ca), da, cell_corner_pos(cb), db));
            }
        }
    }
    if poly.len < 3 {
        return None;
    }
    sort_ccw(&mut poly, normal);
    Some((if split_faces != 0 { split_cell_poly_on_faces(&poly, d, t, split_faces) } else { poly }, normal))
}

/// The faces of the cell `cell` whose edges are cut at each voxel: those on the chunk's border, so that they meet the
/// next chunk's whatever is split there, and those of a cell in `split_mask`.
fn split_faces(cell: [usize; 3], split_mask: u64) -> u8 {
    let mut faces = 0;
    for (face, dir) in FACE_DIR.iter().enumerate() {
        let beside = [0, 1, 2].map(|k| cell[k] as i32 + dir[k]);
        let on_border = beside.iter().any(|c| !(0..CHUNK_CELLS as i32).contains(c));
        let [x, y, z] = beside.map(|c| c as usize);
        faces |= u8::from(on_border || split_mask >> cell_index(x, y, z) & 1 != 0) << face;
    }
    faces
}

/// Inserts exact unit-voxel grid crossings along any edge of an unsplit cell polygon that lies on
/// a face marked in `split_faces` (bit `face` in `0..6`).
fn split_cell_poly_on_faces(poly: &Poly, d: &[i16; 8], t: usize, split_faces: u8) -> Poly {
    let g = tet_gradient(d, t);
    let axes = tet_axes(t);
    let mut out = Poly::empty();
    for i in 0..poly.len {
        let a = poly.verts[i];
        let b = poly.verts[(i + 1) % poly.len];
        out.push(a);
        let mut mids: [(f64, Vert); 12] = [(0.0, a); 12];
        let mut n_mids = 0usize;
        let dir = [b.f[0] - a.f[0], b.f[1] - a.f[1], b.f[2] - a.f[2]];
        let len2 = dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2];
        if len2 > 1e-12 {
            let mut add_mid = |v: Vert| {
                if v.q == a.q || v.q == b.q || mids[..n_mids].iter().any(|(_, m)| m.q == v.q) {
                    return;
                }
                let delta = [v.f[0] - a.f[0], v.f[1] - a.f[1], v.f[2] - a.f[2]];
                let param = (delta[0] * dir[0] + delta[1] * dir[1] + delta[2] * dir[2]) / len2;
                if param <= 1e-9 || param >= 1.0 - 1e-9 {
                    return;
                }
                // Only insert crossings that actually lie on the exact segment `a -> b`.
                let rx = delta[0] - param * dir[0];
                let ry = delta[1] - param * dir[1];
                let rz = delta[2] - param * dir[2];
                if rx * rx + ry * ry + rz * rz > 1e-12 * len2 {
                    return;
                }
                if n_mids < mids.len() {
                    mids[n_mids] = (param, v);
                    n_mids += 1;
                }
            };
            for face in 0..6 {
                if split_faces >> face & 1 != 0 {
                    collect_face_edge_splits(a, b, d, g, axes, face, &mut add_mid);
                }
            }
            for k in 1..n_mids {
                let item = mids[k];
                let mut j = k;
                while j > 0 && mids[j - 1].0 > item.0 {
                    mids[j] = mids[j - 1];
                    j -= 1;
                }
                mids[j] = item;
            }
            for &(_, m) in &mids[..n_mids] {
                out.push(m);
            }
        }
    }
    if out.len > 1 && out.verts[out.len - 1].q == out.verts[0].q {
        out.len -= 1;
    }
    out
}

/// Returns true if any cell-level Kuhn tetrahedron crossing quantizes onto a cell outer face
/// (`0` or `256`) that it does not lie on in exact arithmetic, or collides with another crossing
/// of the same tetrahedron. Such a grazing cell must be voxel-split so a collapsed tetrahedron
/// cannot expose an unsplit interior edge across a split neighbour or chunk border.
fn has_quantized_boundary_snap(d: &[i16; 8]) -> bool {
    for t in 0..6 {
        let corners = tet_corners(t);
        let mut qs = [[0u16; 3]; 6];
        let mut n = 0usize;
        for i in 0..4 {
            for j in (i + 1)..4 {
                let (ca, cb) = (corners[i], corners[j]);
                let (da, db) = (i64::from(d[ca]) * 4, i64::from(d[cb]) * 4);
                if (da > 0) == (db > 0) {
                    continue;
                }
                let pa = cell_corner_pos(ca);
                let pb = cell_corner_pos(cb);
                let v = cross_int(pa, da, pb, db);
                for k in 0..3 {
                    let on_lo = (pa[k] == 0 && (pb[k] == 0 || da == 0)) || (pb[k] == 0 && db == 0);
                    let on_hi = (pa[k] == 4 && (pb[k] == 4 || da == 0)) || (pb[k] == 4 && db == 0);
                    if (v.q[k] == 0 && !on_lo) || (v.q[k] == 256 && !on_hi) {
                        return true;
                    }
                }
                if da != 0 && db != 0 && qs[..n].contains(&v.q) {
                    return true;
                }
                qs[n] = v.q;
                n += 1;
            }
        }
    }
    false
}

/// Checks whether a mixed unmarked cell has a uniform surface block (returning `Some(block)` if it
/// can stay at cell resolution, or `None` if it must split to unit voxels because multiple block
/// IDs appear on its surface, a crossing snaps onto an outer face under quantization, or a flat
/// `depth == 0` outer face touches a `Mark::Whole` neighbour).
fn uniform_cell_block<S: Store, F: Fn(VoxelPos, &HeldSides<'_>) -> MorkBlockId>(
    ctx: &Ctx<'_, S, F>,
    cell_pos: [usize; 3],
    d: &[i16; 8],
) -> Option<MorkBlockId> {
    const FACE_CORNERS: [[usize; 4]; 6] =
        [[0, 2, 4, 6], [1, 3, 5, 7], [0, 1, 4, 5], [2, 3, 6, 7], [0, 1, 2, 3], [4, 5, 6, 7]];
    let [cx, cy, cz] = cell_pos;
    let ci = cell_index(cx, cy, cz);
    if ctx.ground.dug_mask(ci) != 0 || ctx.ground.whole_mask(ci) != 0 || has_quantized_boundary_snap(d) {
        return None;
    }
    // If any outer face of the cell is an exact flat `depth == 0` plane, check whether the cell
    // across that face has any `Mark::Whole` voxel that could partially cover it.
    for (face, corners) in FACE_CORNERS.iter().enumerate() {
        if corners.iter().all(|&c| d[c] == 0) {
            let dir = FACE_DIR[face];
            let adj_c = [cx as i32 + dir[0], cy as i32 + dir[1], cz as i32 + dir[2]];
            let adj_whole = if (0..4).contains(&adj_c[0]) && (0..4).contains(&adj_c[1]) && (0..4).contains(&adj_c[2]) {
                ctx.ground.whole_mask(cell_index(adj_c[0] as usize, adj_c[1] as usize, adj_c[2] as usize)) != 0
            } else if let Some(ag) = ctx.adj[face] {
                let wc =
                    [adj_c[0].rem_euclid(4) as usize, adj_c[1].rem_euclid(4) as usize, adj_c[2].rem_euclid(4) as usize];
                ag.whole_mask(cell_index(wc[0], wc[1], wc[2])) != 0
            } else {
                false
            };
            if adj_whole {
                return None;
            }
        }
    }
    // Precompute the 5×5×5 = 125 voxel-corner depths in this cell once.
    let mut vd = [0i64; 125];
    for y in 0..5 {
        for z in 0..5 {
            for x in 0..5 {
                vd[x + 5 * (z + 5 * y)] = corner_depth(d, [x as i32, y as i32, z as i32]);
            }
        }
    }
    let mut found: Option<MorkBlockId> = None;
    for ly in 0..CELL_VOXELS {
        for lz in 0..CELL_VOXELS {
            for lx in 0..CELL_VOXELS {
                let base = lx + 5 * (lz + 5 * ly);
                let mut any_pos = false;
                let mut any_nonpos = false;
                for dy in 0..2 {
                    for dz in 0..2 {
                        for dx in 0..2 {
                            if vd[base + dx + 5 * (dz + 5 * dy)] > 0 {
                                any_pos = true;
                            } else {
                                any_nonpos = true;
                            }
                        }
                    }
                }
                if !(any_pos && any_nonpos) {
                    continue;
                }
                let blk = ctx.natural_block([cx * 4 + lx, cy * 4 + ly, cz * 4 + lz]);
                match found {
                    None => found = Some(blk),
                    Some(prev) if prev == blk => {}
                    Some(_) => return None,
                }
            }
        }
    }
    found
}

/// Coarse `Mark::Whole` building cell sampler (ignoring unmarked natural ground and ladders, which
/// are drawn by the natural facets at cell resolution). A cell of another chunk is asked with `toward`, its voxels' face
/// toward this one: that chunk may be drawn fine, so a shape there is full only where it covers that face whole, and the
/// face it leaves open is seen in the light over it.
fn whole_cell<S: Store>(
    volume: &LightVolume<S>,
    ground: &ChunkGround,
    adj: &[Option<&ChunkGround>; 6],
    spans: [std::ops::Range<usize>; 3],
    toward: Option<usize>,
) -> Cell {
    let mut cell = Cell { block: AIR, uniform: true, full: true, light: 0 };
    let mut first: Option<MorkBlockId> = None;
    let mut topmost_opaque = None;
    let mut topmost = None;
    let [xs, ys, zs] = spans;
    for y in ys.rev() {
        for z in zs.clone() {
            for x in xs.clone() {
                let voxel = volume_index(x, y, z);
                let rel = [x as i32 - CENTRE as i32, y as i32 - CENTRE as i32, z as i32 - CENTRE as i32];
                let is_whole = matches!(mark_at(ground, adj, rel), (true, Some(Mark::Whole | Mark::Shaped(_))));
                let block = if is_whole && volume.ladder(voxel).is_none() { volume.id(voxel) } else { AIR };
                let opaque = is_whole && volume.opaque(voxel);
                let f = *first.get_or_insert(block);
                let open = volume.shape(voxel).is_some()
                    && toward.is_some_and(|face| !shapes::cover(volume, voxel, face).is_whole());
                cell.uniform &= block == f && !open;
                cell.full &= opaque && !open;
                if open && let Some(light) = shapes::front_light(volume, voxel) {
                    cell.light = brighter(cell.light, light);
                }
                if !volume.opaque(voxel) {
                    cell.light = brighter(cell.light, volume.light(voxel));
                }
                if block != AIR {
                    topmost = topmost.or(Some(block));
                    topmost_opaque = topmost_opaque.or(opaque.then_some(block));
                }
            }
        }
    }
    cell.block = topmost_opaque.or(topmost).unwrap_or(AIR);
    cell
}

/// Emits coarse `Grid::coarse(level)` quads for `Mark::Whole` buildings in the chunk, reusing
/// `mesher.cells` with zero allocations.
fn emit_coarse_buildings<S: Store>(
    mesher: &mut Mesher<S>,
    volume: &LightVolume<S>,
    ground: &ChunkGround,
    adj: &[Option<&ChunkGround>; 6],
    level: usize,
    out: &mut impl Gather<Quad>,
) {
    if (0..CELLS).all(|c| ground.whole_mask(c) == 0) {
        return;
    }
    let grid = Grid::coarse(level);
    mesher.cells.clear();
    let around = grid.cells + 2;
    let span = |cell: usize| match cell {
        0 => CENTRE - 1..CENTRE,
        last if last == around - 1 => CENTRE + EDGE..CENTRE + EDGE + 1,
        own => CENTRE + (own - 1) * grid.edge..CENTRE + own * grid.edge,
    };
    // A cell past this chunk's side is drawn against, and past two or three of them only darkens.
    let toward = |at: [usize; 3]| {
        let mut faces = (0..3).filter(|&k| at[k] == 0 || at[k] == around - 1).map(|k| 2 * k + usize::from(at[k] == 0));
        faces.next().filter(|_| faces.next().is_none())
    };
    for y in 0..around {
        for z in 0..around {
            for x in 0..around {
                let cell = whole_cell(volume, ground, adj, [span(x), span(y), span(z)], toward([x, y, z]));
                mesher.cells.push(cell);
            }
        }
    }
    let step = [1, around * around, around].map(usize::cast_signed);
    for (axis, ua, va) in AXES {
        for positive in [false, true] {
            let face = 2 * axis + usize::from(positive);
            let normal = if positive { step[axis] } else { -step[axis] };
            let (du, dv) = (step[ua], step[va]);
            for layer in 0..grid.cells {
                let front_is_outside = layer == if positive { grid.cells - 1 } else { 0 };
                for v in 0..grid.cells {
                    for u in 0..grid.cells {
                        let mut c = [1; 3];
                        c[axis] += layer;
                        c[ua] += u;
                        c[va] += v;
                        let own_at = c[0] + around * (c[2] + around * c[1]);
                        let front_at = own_at.wrapping_add_signed(normal);
                        let (own, front) = (mesher.cells[own_at], mesher.cells[front_at]);
                        let hidden = if front_is_outside { front.hides(own.block) } else { front.block != AIR };
                        if own.block == AIR || hidden {
                            continue;
                        }
                        let mut lit = front.light;
                        if !own.full && brighter(own.light, lit) != lit {
                            let cell = [c[0] - 1, c[1] - 1, c[2] - 1];
                            lit = brighter(lit, face_light(volume, grid, cell, (axis, ua, va), positive));
                        }
                        let corner = |(cu, cv): (isize, isize)| {
                            let side_u = mesher.cells[front_at.wrapping_add_signed(cu * du)];
                            let side_v = mesher.cells[front_at.wrapping_add_signed(cv * dv)];
                            let diagonal = mesher.cells[front_at.wrapping_add_signed(cu * du + cv * dv)];
                            let (ou, ov, od) = (side_u.block != AIR, side_v.block != AIR, diagonal.block != AIR);
                            let ao = if ou && ov { 0 } else { 3 - u8::from(ou) - u8::from(ov) - u8::from(od) };
                            let seen = [(side_u, !ou), (side_v, !ov), (diagonal, !(od || ou && ov))];
                            let light = seen
                                .into_iter()
                                .filter(|(_, open)| *open)
                                .fold(lit, |light, (q, _)| brighter(light, q.light));
                            super::Corner { light, ao }
                        };
                        let quad_corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(corner);
                        let at = grid.cell_low(axis, layer, (ua, u), (va, v));
                        out.push(Quad::new(grid, at, face, own.block, quad_corners));
                    }
                }
            }
        }
    }
}

/// Entry point called by `Mesher::mesh_faceted`.
pub(super) fn mesh<S: Store>(
    mesher: &mut Mesher<S>,
    volume: &LightVolume<S>,
    ground: &ChunkGround,
    adj: [Option<&ChunkGround>; 6],
    surface_at: impl Fn(VoxelPos, &HeldSides<'_>) -> MorkBlockId,
    level: usize,
    out: &mut impl Gather<Quad>,
) {
    out.clear();
    let centre = volume.centre();
    let adj_ground = AdjacentGround { centre, ground, adj };
    let ctx = Ctx { centre, volume, ground, adj, adj_ground, surface_at, ground_light: GroundLight::new(volume) };

    // Pass 1: classify each mixed cell as unsplit (uniform block, unmarked) or voxel-split.
    let mixed = !(ground.solid_cells() | ground.open_cells());
    let mut split_mask = 0u64;
    let mut uniform_blocks = [AIR; CELLS];
    for cy in 0..CHUNK_CELLS {
        for cz in 0..CHUNK_CELLS {
            for cx in 0..CHUNK_CELLS {
                let ci = cell_index(cx, cy, cz);
                if mixed >> ci & 1 == 0 {
                    continue;
                }
                let d = ground.cell_depths(ci);
                if let Some(blk) = uniform_cell_block(&ctx, [cx, cy, cz], &d) {
                    uniform_blocks[ci] = blk;
                } else {
                    split_mask |= 1 << ci;
                }
            }
        }
    }

    // Then split those that would be drawn darker than the sim. That cuts the edges of the cells beside them, which may
    // darken one in turn: go on until none is left.
    let mut tried = [0u8; CELLS];
    let mut again = true;
    while again {
        again = false;
        for ci in (0..CELLS).filter(|ci| mixed >> ci & 1 != 0) {
            let cell = [ci % CHUNK_CELLS, ci / (CHUNK_CELLS * CHUNK_CELLS), ci / CHUNK_CELLS % CHUNK_CELLS];
            if ctx.ground_light.is_even(cell) {
                continue;
            }
            // A cell whose faces are as they were when it was tried stays as it is; bit 6 tells that it was.
            let faces = split_faces(cell, split_mask);
            if split_mask >> ci & 1 != 0 || tried[ci] == faces | 1 << 6 {
                continue;
            }
            tried[ci] = faces | 1 << 6;
            if ctx.blends_too_dark(cell, &ground.cell_depths(ci), faces) {
                split_mask |= 1 << ci;
                again = true;
            }
        }
    }

    // Pass 2: emit natural facets for all mixed cells.
    for cy in 0..CHUNK_CELLS {
        for cz in 0..CHUNK_CELLS {
            for cx in 0..CHUNK_CELLS {
                let ci = cell_index(cx, cy, cz);
                if mixed >> ci & 1 == 0 {
                    continue;
                }
                let d = ground.cell_depths(ci);
                if split_mask >> ci & 1 != 0 {
                    ctx.emit_split_cell([cx, cy, cz], &d, out);
                } else {
                    let blk = uniform_blocks[ci];
                    if blk == AIR {
                        continue;
                    }
                    let faces = split_faces([cx, cy, cz], split_mask);
                    ctx.emit_unsplit_cell([cx, cy, cz], &d, blk, faces, out);
                }
            }
        }
    }

    // Pass 3: fine voxel faces (built cubes, cut faces, lamps) at level 0, or coarse buildings +
    // dug cut faces at level > 0.
    if level == 0 {
        ctx.emit_fine_faces(out);
        // Ladders come LAST so `session::paged` separates them onto `PAGE_LADDERS`.
        ctx.emit_ladders(out);
    } else {
        ctx.emit_coarse_cuts(out);
        emit_coarse_buildings(mesher, volume, ground, &adj, level, out);
    }
}
