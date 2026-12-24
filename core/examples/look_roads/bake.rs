//! A field given at the nodes of the 2 m lattice, as triangles: linear between the nodes in each of a cell's six
//! tetrahedra, the surface where it is nought. The winding is the stage's (`look_ground::shape`): out of the ground.

use mork_core::look_ground::field::{CELL, corners, normal_of};

use crate::ground::{Triangle, VOXEL};

/// The triangles of the surface in one cell, `depth` being a node's in 256ths of a voxel (above 0 in the ground) and
/// nodes counted in cells.
pub fn cell(cell: [i32; 3], depth: &impl Fn([i32; 3]) -> i64, out: &mut Vec<Triangle>) {
    let first = depth(cell) > 0;
    if (1..8).all(|k| (depth([cell[0] + (k & 1), cell[1] + (k >> 1 & 1), cell[2] + (k >> 2)]) > 0) == first) {
        return;
    }
    for t in 0..6 {
        let nodes = corners(cell, t);
        let value = nodes.map(|n| depth(n) as f64);
        let (ground, air): (Vec<usize>, Vec<usize>) = (0..4).partition(|&i| value[i] > 0.0);
        let pairs: Vec<(usize, usize)> = match (ground.len(), air.len()) {
            (1, 3) | (3, 1) => ground.iter().flat_map(|&g| air.iter().map(move |&a| (g, a))).collect(),
            (2, 2) => vec![(ground[0], air[0]), (ground[0], air[1]), (ground[1], air[1]), (ground[1], air[0])],
            _ => continue,
        };
        let mut poly: Vec<[f64; 3]> = pairs
            .iter()
            .map(|&(a, b)| {
                let (a, b) = (a.min(b), a.max(b));
                let (p, q) = (nodes[a].map(|c| f64::from(c * CELL)), nodes[b].map(|c| f64::from(c * CELL)));
                let at = value[a] / (value[a] - value[b]);
                [0, 1, 2].map(|i| (p[i] + (q[i] - p[i]) * at) * VOXEL)
            })
            .collect();
        // Newell's sum, so that a polygon with three corners in a line still says which way it winds.
        let mut around = [0.0; 3];
        for i in 0..poly.len() {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            around[0] += (p[1] - q[1]) * (p[2] + q[2]);
            around[1] += (p[2] - q[2]) * (p[0] + q[0]);
            around[2] += (p[0] - q[0]) * (p[1] + q[1]);
        }
        let normal = normal_of(value, t);
        if (0..3).map(|i| around[i] * normal[i]).sum::<f64>() < 0.0 {
            poly.reverse();
        }
        for i in 1..poly.len() - 1 {
            out.push([poly[0], poly[i], poly[i + 1]]);
        }
    }
}

/// A sheet of the same lattice whose height in voxels is `height` of x and z in voxels, its nodes' depths cut to
/// 256ths as the map's ground is. It reaches over `x` and `z`, counted in cells.
pub fn surface(
    x: std::ops::Range<i32>,
    z: std::ops::Range<i32>,
    height: impl Fn(f64, f64) -> f64,
) -> crate::ground::Ground {
    let at = |n: i32| f64::from(n * CELL);
    let top = |i: i32, k: i32| (height(at(i), at(k)) * 256.0).floor() as i64;
    let mut out = Vec::new();
    for k in z {
        for i in x.clone() {
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| top(i + a, k + b));
            let low = four.iter().min().copied().unwrap_or(0).div_euclid(256 * i64::from(CELL)) - 1;
            let high = four.iter().max().copied().unwrap_or(0).div_euclid(256 * i64::from(CELL)) + 1;
            let depth = |n: [i32; 3]| top(n[0], n[2]) - i64::from(n[1] * CELL) * 256;
            for j in low..=high {
                cell([i, j as i32, k], &depth, &mut out);
            }
        }
    }
    crate::ground::Ground::new(out)
}
