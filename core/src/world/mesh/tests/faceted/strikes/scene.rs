//! A scene: the drawn surface of each chunk as triangles, and the ground that judges.

use std::collections::BTreeMap;

use super::geom::{V, dot, sub};
use super::judge::Held;
use super::*;

/// A chunk's drawn surface, in metres.
#[derive(Clone, Default, PartialEq)]
pub(super) struct Triangles {
    pub(super) points: Vec<V>,
    pub(super) indices: Vec<[u32; 3]>,
}

impl Triangles {
    /// Of triangles in 64ths of a voxel, those without area left out.
    pub(super) fn of(tris: impl Iterator<Item = [[i32; 3]; 3]>) -> Self {
        let mut out = Self::default();
        let mut held: BTreeMap<[i32; 3], u32> = BTreeMap::new();
        for t in tris {
            let edge = |k: usize| [0, 1, 2].map(|i| i64::from(t[k][i] - t[0][i]));
            let (a, b) = (edge(1), edge(2));
            let cross = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
            if cross == [0; 3] {
                continue;
            }
            let corners = t.map(|p| {
                *held.entry(p).or_insert_with(|| {
                    out.points.push(p.map(|c| f64::from(c) / 128.0));
                    out.points.len() as u32 - 1
                })
            });
            out.indices.push(corners);
        }
        out
    }

    /// A level square of two triangles, `height` up, from `low` to `high` both ways.
    pub(super) fn plane(height: f64, low: f64, high: f64) -> Self {
        let points = vec![[low, height, low], [low, height, high], [high, height, high], [high, height, low]];
        Self { points, indices: vec![[0, 1, 2], [0, 2, 3]] }
    }

    /// All of `meshes` as one.
    fn joined<'a>(meshes: impl Iterator<Item = &'a Self>) -> Self {
        let mut out = Self::default();
        for mesh in meshes {
            let base = out.points.len() as u32;
            out.points.extend_from_slice(&mesh.points);
            out.indices.extend(mesh.indices.iter().map(|t| t.map(|i| i + base)));
        }
        out
    }

    /// The same triangles, whose corners are one point only across an edge that bends outward, or, with `none`, never.
    /// Points in one place are set apart by 1/65536 m each, as the engine makes one of those that are equal.
    pub(super) fn parted(&self, none: bool) -> Self {
        fn root(up: &mut [usize], mut i: usize) -> usize {
            while up[i] != i {
                up[i] = up[up[i]];
                i = up[i];
            }
            i
        }
        let at = |i: u32| self.points[i as usize];
        // By place, as the chunks of a joined mesh bring their own points.
        let key = |i: u32| at(i).map(|c| (c * 128.0).round() as i64);
        let mut up: Vec<usize> = (0..self.indices.len() * 3).collect();
        if !none {
            let mut edges: BTreeMap<[[i64; 3]; 2], Vec<[usize; 2]>> = BTreeMap::new();
            for (t, tri) in self.indices.iter().enumerate() {
                for k in 0..3 {
                    let next = (k + 1) % 3;
                    let (a, b) = (key(tri[k]), key(tri[next]));
                    let ends = if a < b { [t * 3 + k, t * 3 + next] } else { [t * 3 + next, t * 3 + k] };
                    edges.entry([a.min(b), a.max(b)]).or_default().push(ends);
                }
            }
            for beside in edges.values().filter(|b| b.len() == 2) {
                let [one, two] = [beside[0], beside[1]];
                let tri = self.indices[one[0] / 3].map(at);
                let (a, b) = (sub(tri[1], tri[0]), sub(tri[2], tri[0]));
                let normal = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
                let far = (0..3).map(|k| at(self.indices[two[0] / 3][k]));
                let above = far.map(|p| dot(sub(p, tri[0]), normal)).fold(f64::MIN, f64::max);
                if above <= 1e-9 {
                    for k in 0..2 {
                        let (a, b) = (root(&mut up, one[k]), root(&mut up, two[k]));
                        up[a] = b;
                    }
                }
            }
        }
        let mut here: BTreeMap<[i64; 3], u32> = BTreeMap::new();
        let mut made: BTreeMap<usize, u32> = BTreeMap::new();
        let mut out = Self::default();
        for (t, tri) in self.indices.iter().enumerate() {
            let corners = [0, 1, 2].map(|k| {
                let group = root(&mut up, t * 3 + k);
                *made.entry(group).or_insert_with(|| {
                    let nth = here.entry(key(tri[k])).or_default();
                    out.points.push(at(tri[k]).map(|c| c + f64::from(*nth) / 65536.0));
                    *nth += 1;
                    out.points.len() as u32 - 1
                })
            });
            out.indices.push(corners);
        }
        out
    }

    /// Without the triangles that lie wholly in the box.
    fn without(&self, low: V, high: V) -> Self {
        let inside = |p: V| (0..3).all(|k| p[k] >= low[k] - 1e-6 && p[k] <= high[k] + 1e-6);
        let indices = self.indices.iter().copied().filter(|t| !t.iter().all(|&i| inside(self.points[i as usize])));
        Self { points: self.points.clone(), indices: indices.collect() }
    }
}

/// An upright cylinder of its own collider: where it stands, from its foot up.
#[derive(Clone, Copy)]
pub(super) struct Trunk {
    pub(super) centre: [f64; 2],
    pub(super) radius: f64,
    pub(super) low: f64,
    pub(super) high: f64,
}

impl Trunk {
    pub(super) fn holds(&self, p: V) -> bool {
        p[1] > self.low && p[1] < self.high && (p[0] - self.centre[0]).hypot(p[2] - self.centre[1]) < self.radius
    }
}

/// The ground as a case writes it down, by world voxel.
pub(super) struct Design {
    pub(super) depth: Box<dyn Fn(i32, i32, i32) -> i16 + Sync + Send>,
    pub(super) voxel: Box<dyn Fn(i32, i32, i32) -> Option<Voxel> + Sync + Send>,
}

/// The depth of natural ground whose surface is `height` voxels up.
pub(super) fn under(height: f64, y: i32) -> i16 {
    ((height - f64::from(y)) * f64::from(Q)).round().clamp(-20_000.0, 20_000.0) as i16
}

impl Design {
    /// Open all over, but for the voxels `voxel` names.
    pub(super) fn open(voxel: impl Fn(i32, i32, i32) -> Option<Voxel> + Sync + Send + 'static) -> Self {
        Self { depth: Box::new(|_, _, _| -20_000), voxel: Box::new(voxel) }
    }

    /// Natural ground up to `height` voxels by place, but for the voxels `voxel` names.
    pub(super) fn natural(
        height: impl Fn(i32, i32) -> f64 + Sync + Send + 'static,
        voxel: impl Fn(i32, i32, i32) -> Option<Voxel> + Sync + Send + 'static,
    ) -> Self {
        Self { depth: Box::new(move |x, y, z| under(height(x, z), y)), voxel: Box::new(voxel) }
    }
}

pub(super) struct Scene {
    pub(super) chunks: BTreeMap<ChunkPos, Triangles>,
    pub(super) ground: Held,
    pub(super) trunks: Vec<Trunk>,
    /// Where a body may get, in metres: the meshes and the ground reach 8 m past it.
    pub(super) room: [V; 2],
}

/// Past every place a body can get.
const PAST: f64 = 8.0;

impl Scene {
    pub(super) fn new(design: &Design, room: [V; 2]) -> Self {
        let depth = |x, y, z| (design.depth)(x, y, z);
        let voxel = |x, y, z| (design.voxel)(x, y, z);
        let block = |_, _, _| GRASS;
        let land = Land::new(&depth, &block, &voxel);
        let chunk = |m: f64| (m / 8.0).floor() as i32;
        let [low, high] = [room[0].map(|m| chunk(m - PAST)), room[1].map(|m| chunk(m + PAST))];
        let around = |by: i32| {
            (low[1] - by..=high[1] + by).flat_map(move |y| {
                (low[2] - by..=high[2] + by)
                    .flat_map(move |z| (low[0] - by..=high[0] + by).map(move |x| ChunkPos::new(x, y, z)))
            })
        };
        // The judge gathers a block of cells round a place, which may reach into the next chunk.
        let ground = Held(around(1).map(|at| (at, land.chunk(at).ground.clone())).collect());
        let wanted: Vec<ChunkPos> = around(0).collect();
        let drawn = land.mesh(&wanted, 0);
        let chunks = drawn
            .per_chunk
            .iter()
            .map(|(at, quads)| (*at, Triangles::of(world_triangles(*at, quads).into_iter())))
            .filter(|(_, mesh)| !mesh.indices.is_empty())
            .collect();
        Self { chunks, ground, trunks: Vec::new(), room }
    }

    /// The same meshes as one.
    pub(super) fn joined(&self) -> Triangles {
        Triangles::joined(self.chunks.values())
    }

    /// The meshes without what lies in the box, the judge as it was.
    pub(super) fn meshes_without(&self, low: V, high: V) -> BTreeMap<ChunkPos, Triangles> {
        let left = self.chunks.iter().map(|(&at, mesh)| (at, mesh.without(low, high)));
        left.filter(|(_, mesh)| !mesh.indices.is_empty()).collect()
    }
}
