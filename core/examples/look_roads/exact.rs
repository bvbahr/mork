//! Whether a road's baked ground is the map's: the field worked out apart from the bake, from lists built here, as
//! `look_map`'s own check does, at random places on the ground and at voxels' middles beside it.

use std::collections::HashMap;

use mork_core::look_map;
use mork_core::world::coords::VoxelPos;
use mork_core::world::map::{Builder, Foot, List, SQUARE, Square};

use crate::course::dice;
use crate::ground::{Ground, VOXEL};
use crate::map::{self, Road};

struct Own {
    seed: u64,
    builder: Box<Builder>,
    lists: HashMap<Square, Box<List>>,
    feet: HashMap<(i32, i32), Foot>,
}

impl Own {
    fn foot(&mut self, x: i32, z: i32) -> Foot {
        if let Some(foot) = self.feet.get(&(x, z)) {
            return *foot;
        }
        let square = [x, z].map(|c| i64::from(c).div_euclid(SQUARE));
        let map = look_map::map().expect("the map is installed");
        let (builder, seed) = (&mut self.builder, self.seed);
        let list = self.lists.entry(square).or_insert_with(|| {
            let mut list = Box::new(List::new());
            builder.build(map, seed, square, &mut list);
            list
        });
        let foot = list.foot(map, seed, x.into(), z.into());
        self.feet.insert((x, z), foot);
        foot
    }

    /// The field at a point in voxels, in 256ths: the weights are those of the simplex that sorting the point's
    /// place in its cell gives.
    fn field(&mut self, p: [f64; 3]) -> f64 {
        let at = p.map(|c| c / 4.0);
        let mut node = at.map(|c| c.floor() as i32);
        let within: [f64; 3] = std::array::from_fn(|i| at[i] - at[i].floor());
        let mut order = [0, 1, 2];
        order.sort_by(|&a, &b| within[b].total_cmp(&within[a]));
        let weights = [
            1.0 - within[order[0]],
            within[order[0]] - within[order[1]],
            within[order[1]] - within[order[2]],
            within[order[2]],
        ];
        let mut value = 0.0;
        for (i, weight) in weights.into_iter().enumerate() {
            if i > 0 {
                node[order[i - 1]] += 1;
            }
            let [x, y, z] = node.map(|n| n * 4);
            value += weight * self.foot(x, z).depth(y.into()) as f64;
        }
        value
    }
}

/// How many of the baked surfaces lie over a point, floors and roofs alike; a place where the line meets two
/// triangles' shared edge counts once.
fn surfaces(ground: &Ground, p: [f64; 3]) -> usize {
    let own = [p[0], p[2]].map(|c| (c / 8.0).floor() as i32);
    let Some(column) = ground.columns.get(&(own[0], own[1])) else { return 0 };
    let (x, z) = (p[0] - f64::from(own[0] * 8), p[2] - f64::from(own[1] * 8));
    let mut hits: Vec<f64> = Vec::new();
    for t in &column.triangles {
        let q = t.map(|i| column.points[i as usize]);
        let (u, v) = ([0, 1, 2].map(|i| q[1][i] - q[0][i]), [0, 1, 2].map(|i| q[2][i] - q[0][i]));
        let whole = u[0] * v[2] - v[0] * u[2];
        if whole.abs() < 1e-12 {
            continue;
        }
        let (dx, dz) = (x - q[0][0], z - q[0][2]);
        let (b, c) = ((dx * v[2] - v[0] * dz) / whole, (u[0] * dz - dx * u[2]) / whole);
        if b < -1e-9 || c < -1e-9 || b + c > 1.0 + 1e-9 {
            continue;
        }
        let y = q[0][1] + b * u[1] + c * v[1];
        if y > p[1] && !hits.iter().any(|h| (h - y).abs() < 1e-7) {
            hits.push(y);
        }
    }
    hits.len()
}

#[derive(Default)]
pub struct Found {
    /// Points on the baked triangles, and the farthest the field there is from nought, in 256ths of a voxel.
    pub points: u64,
    pub farthest: f64,
    /// Voxel middles about the road, those the field has exactly nought at, and those the baked ground and the
    /// generator's own answer place otherwise.
    pub voxels: u64,
    pub on: u64,
    pub differ: u64,
    pub in_tunnel: u64,
}

pub fn check(road: &Road, ground: &Ground, count: u32, found: &mut Found) {
    let mut own =
        Own { seed: road.seed, builder: Box::new(Builder::new()), lists: HashMap::new(), feet: HashMap::new() };
    let mut dice = dice(road.seed ^ road.ends[0][0] as u64 ^ (road.ends[1][1] as u64) << 8);
    let line = map::Line::new(road.stretch());
    let columns: Vec<_> = ground.columns.iter().filter(|(_, c)| !c.triangles.is_empty()).collect();
    for _ in 0..count {
        // Any point of any triangle.
        let (key, column) = columns[(dice() * columns.len() as f64) as usize];
        let t = column.triangles[(dice() * column.triangles.len() as f64) as usize].map(|i| column.points[i as usize]);
        let (mut a, mut b) = (dice(), dice());
        if a + b > 1.0 {
            (a, b) = (1.0 - a, 1.0 - b);
        }
        let low = [f64::from(key.0 * 8), 0.0, f64::from(key.1 * 8)];
        let p: [f64; 3] =
            std::array::from_fn(|i| (low[i] + t[0][i] + a * (t[1][i] - t[0][i]) + b * (t[2][i] - t[0][i])) / VOXEL);
        found.points += 1;
        found.farthest = found.farthest.max(own.field(p).abs());

        // A voxel about the road, its tunnel's room and the rock round it: in the ground where an odd number of
        // the baked surfaces lies over its middle.
        let here = line.points[(dice() * line.points.len() as f64) as usize];
        let side = [(dice() - 0.5) * 24.0, (dice() - 0.5) * 24.0];
        let v = [
            ((here.at[0] + side[0]) / VOXEL).floor() as i32,
            ((here.height + dice() * 12.0 - 4.0) / VOXEL).floor() as i32,
            ((here.at[1] + side[1]) / VOXEL).floor() as i32,
        ];
        let middle = v.map(|c| (f64::from(c) + 0.5) * VOXEL);
        let over = surfaces(ground, middle);
        found.voxels += 1;
        found.in_tunnel += u64::from(here.tunnel);
        if own.field(v.map(|c| f64::from(c) + 0.5)) == 0.0 {
            found.on += 1;
        } else {
            found.differ += u64::from((over % 2 == 1) != look_map::solid(road.seed, VoxelPos::new(v[0], v[1], v[2])));
        }
    }
}
