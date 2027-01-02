//! Two chunks each way about a corner that places are measured from. A scene of ground is cut from the patches where
//! their surface passes by that corner, half of them with the patches' marks. A scene of noise has depths of every size,
//! small ones among them so that much of the ground lies on a cell's corners and planes, any marks, and chunks that are
//! not held.
//!
//! It lies in a recording as a byte for whether it is ground, and for each chunk, x fastest, then z, then y, a byte for
//! whether it is held, and if so its depths (125 × i16), how many voxels are marked (u16) and each one's number (u16)
//! and mark (u8): 1 for nothing, 2 for whole, and 2 more than its code for a shape. Its plants follow (`planted`).

use std::sync::LazyLock;

use super::cells::Cells;
use super::chunk::{ChunkGround, Mark, NODES, NODES_A_SIDE};
use super::planted::{PART, Planted};
use super::sweep::Limit;
use super::{Aabb, Axis, BodyBox, CHUNK_CELLS, Ground, METRE, VOXEL};
use crate::drawn::{self, Rng};
use crate::world::coords::{EDGE, VOLUME, local_xyz};
use crate::world::plants::{ColumnPlants, PlantRules};
use crate::world::shape::SolidShape;
use crate::world::{ChunkPos, ColumnPos};

/// The chunk whose low corner is a scene's middle: a far one and another along each axis, as no chunk is held where a
/// gather loses it or mixes its axes.
pub const ORIGIN: ChunkPos = ChunkPos::new(-40_003, 57, 1_000_021);

pub struct Scene {
    pub ground: bool,
    /// x fastest, then z, then y.
    pub chunks: [Option<ChunkGround>; 8],
    pub plants: Planted,
}

impl Ground for Scene {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        let [x, y, z] =
            [at.x - ORIGIN.x, at.y - ORIGIN.y, at.z - ORIGIN.z].map(|c| usize::try_from(c + 1).ok().filter(|&c| c < 2));
        self.chunks[x? + 2 * (z? + 2 * y?)].as_ref()
    }

    fn plant_rules(&self) -> Option<&PlantRules> {
        self.plants.rules()
    }

    fn plant_column(&self, at: ColumnPos) -> Option<ColumnPlants> {
        self.plants.column(at)
    }
}

/// The chunks of a patch, its marks strewn over it or not: x fastest, then z, then y, from one under the patch to one
/// over it.
struct Patch {
    layers: usize,
    chunks: Vec<ChunkGround>,
}

/// Chunks along x and z of a patch.
const ACROSS: usize = (drawn::ALONG - 1) / CHUNK_CELLS;

static PATCHES: LazyLock<Vec<Patch>> = LazyLock::new(|| {
    let marks: [&[u8]; 2] = [
        include_bytes!("../../src/movement/facets/patches/rough.marks"),
        include_bytes!("../../src/movement/facets/patches/calm.marks"),
    ];
    (0..4)
        .map(|n| {
            let (nodes, strewn) = (drawn::PATCHES[n / 2], n % 2 == 1);
            let highest = drawn::layers(nodes) - 1;
            let layers = highest / CHUNK_CELLS + 2;
            let mut chunks: Vec<ChunkGround> = (0..layers * ACROSS * ACROSS)
                .map(|n| {
                    let [x, z, y] = [n % ACROSS, n / ACROSS % ACROSS, n / ACROSS / ACROSS].map(|c| c * CHUNK_CELLS);
                    ChunkGround::new(std::array::from_fn(|node| {
                        let side = NODES_A_SIDE;
                        // The chunks under the patch and over it carry its lowest and its highest layer on.
                        let up = (y + node / side / side).saturating_sub(CHUNK_CELLS).min(highest);
                        drawn::depth(nodes, [x + node % side, up, z + node / side % side])
                    }))
                })
                .collect();
            for &[x, y, z, mark] in marks[n / 2].as_chunks::<4>().0.iter().filter(|_| strewn) {
                let [x, y, z] = [x, y, z].map(usize::from);
                chunks[x / EDGE + ACROSS * (z / EDGE + ACROSS * (y / EDGE))].set_mark(
                    [x % EDGE, y % EDGE, z % EDGE],
                    Some(if mark == 1 { Mark::Nothing } else { Mark::Whole }),
                );
            }
            Patch { layers, chunks }
        })
        .collect()
});

impl Scene {
    pub fn drawn(r: &mut Rng, kind: usize) -> Self {
        let ground = kind < 2;
        Self { ground, chunks: if ground { Self::cut(r, kind) } else { Self::noise(r, kind) }, plants: Planted::none() }
    }

    /// `drawn`, with plants strewn over it.
    pub fn planted(r: &mut Rng, kind: usize) -> Self {
        let mut scene = Self::drawn(r, kind);
        scene.plants = Planted::strewn(r, ORIGIN, &scene);
        scene
    }

    /// Puts some plants within a few steps of `body`, clear of it.
    pub fn plant_by(&mut self, r: &mut Rng, body: &Aabb) {
        let mut plants = std::mem::replace(&mut self.plants, Planted::none());
        for _ in 0..r.within(1, 5) {
            let (kind, radius) = plants.any_kind(r);
            let gap = r.one(&[METRE / 256, METRE / 64, METRE / 8, METRE / 2]);
            let aside = about_by(r, radius + (body.high[0] - body.low[0]) / 2 + gap);
            let at = [0, 1].map(|i| (i32::midpoint(body.low[2 * i], body.high[2 * i]) + aside[i]) / PART);
            plants.put(r, ORIGIN, self, at, kind);
        }
        self.plants = plants;
    }

    /// `body` taken to one of the plants about it, where it may touch that, over it or under it too.
    pub fn beside(&self, r: &mut Rng, body: &Aabb) -> Aabb {
        let middle = [0, 2].map(|i| i64::from(i32::midpoint(body.low[i], body.high[i])));
        let mut trunks = self.plants.trunks([ORIGIN.x, ORIGIN.y, ORIGIN.z]);
        trunks.retain(|trunk| (0..2).all(|i| (trunk.centre[i] - middle[i]).abs() < 3 * i64::from(METRE)));
        if trunks.is_empty() {
            return *body;
        }
        let trunk = trunks[r.to(trunks.len() as i32) as usize];
        let (wide, tall) = ((body.high[0] - body.low[0]) / 2, body.high[1] - body.low[1]);
        let far = trunk.radius as i32 + wide + r.one(&[-METRE / 2, -METRE / 4, -METRE / 8, -1, 0, 1, METRE / 8]);
        let [x, z] = about_by(r, far.abs());
        let height = r.one(&[trunk.top, trunk.top, trunk.ground, trunk.base - i64::from(tall)]) as i32;
        let feet = [trunk.centre[0] as i32 + x, height + r.one(&[0, 1, -1, METRE / 8]), trunk.centre[1] as i32 + z];
        BodyBox { radius: wide, height: tall }.at(feet)
    }

    fn cut(r: &mut Rng, kind: usize) -> [Option<ChunkGround>; 8] {
        loop {
            let patch = &PATCHES[2 * r.to(2) as usize + kind];
            let [x, z, y] = [ACROSS, ACROSS, patch.layers].map(|chunks| r.to(chunks as i32 - 1) as usize);
            let chunk = |n: usize| patch.chunks[x + n % 2 + ACROSS * (z + n / 2 % 2 + ACROSS * (y + n / 4))].clone();
            // From the ground at the foot of the scene's middle to the open at its head.
            if chunk(3).filled([0; 3]) && !chunk(7).filled([0, EDGE - 1, 0]) {
                return std::array::from_fn(|n| Some(chunk(n)));
            }
        }
    }

    fn noise(r: &mut Rng, kind: usize) -> [Option<ChunkGround>; 8] {
        // A plane with some roughness, or nothing but that.
        let falls = if kind == 2 { [0; 3].map(|_: i32| r.within(-1200, 1200)) } else { [0; 3] };
        let rough = r.one(&[0, 1, 2, 300, 2000, i32::from(i16::MAX)]);
        let of = r.one(&[1, 1, 256, 500]);
        // Each corner of the scene has one depth, whichever chunk asks.
        let seed = r.next();
        let depth = |at: [usize; 3]| {
            let mut own =
                Rng((seed ^ (at[0] + 9 * (at[1] + 9 * at[2])) as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
            own.next();
            let plane: i32 = (0..3).map(|i| falls[i] * (at[i] as i32 - 4)).sum();
            (plane + own.within(-rough, rough) / of * of).clamp(i16::MIN.into(), i16::MAX.into()) as i16
        };
        std::array::from_fn(|n| {
            let marked = r.one(&[0, 0, 1, 20, 100]);
            if r.to(16) == 0 {
                return None;
            }
            let from = [n % 2, n / 4, n / 2 % 2].map(|c| c * CHUNK_CELLS);
            let nodes: [i16; NODES] = std::array::from_fn(|node| {
                let side = NODES_A_SIDE;
                depth([from[0] + node % side, from[1] + node / side / side, from[2] + node / side % side])
            });
            let mut chunk = ChunkGround::new(nodes);
            for index in 0..VOLUME {
                if r.to(100) < marked {
                    chunk.set_mark(place(index), Some(mark(r)));
                }
            }
            Some(chunk)
        })
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        out.push(self.ground.into());
        for chunk in &self.chunks {
            write_chunk(chunk.as_ref(), out);
        }
        self.plants.write(out);
    }

    /// A body of one of the base set's kinds where it comes to rest within a few metres of the scene's middle, of some
    /// tries the last if none does.
    pub fn resting(&self, r: &mut Rng) -> Aabb {
        let [radius, height] = r.one(&[[0.3, 1.8], [0.35, 1.8], [0.5, 2.2], [0.35, 1.48]]);
        let mut cells = Cells::new(Limit::LEVEL);
        let mut at = Aabb { low: [0; 3], high: [0; 3] };
        for _ in 0..20 {
            let [x, z] = [0; 2].map(|_: i32| r.within(-5 * METRE, 5 * METRE));
            at = BodyBox::new(radius, height).at([x, 5 * METRE, z]);
            let bounds = Aabb { low: at.moved(Axis::Y, -11 * METRE).low, ..at };
            if cells.gather(self, ORIGIN, &bounds).is_err() {
                continue;
            }
            let fall = cells.sweep(&at, Axis::Y, -11 * METRE);
            at = at.moved(Axis::Y, fall.moved);
            if fall.moved < 0 && fall.met.is_some() {
                break;
            }
        }
        at
    }
}

/// Writes a chunk as a recording has it: whether it is held, its nodes, and its marks' count and each one's place and
/// code.
pub fn write_chunk(chunk: Option<&ChunkGround>, out: &mut Vec<u8>) {
    out.push(chunk.is_some().into());
    let Some(chunk) = chunk else { return };
    out.extend(chunk.nodes().iter().flat_map(|depth| depth.to_le_bytes()));
    let marks = (0..VOLUME).filter_map(|index| {
        let code = match chunk.mark(place(index))? {
            Mark::Nothing => 1,
            Mark::Whole => 2,
            Mark::Shaped(shape) => 2 + shape.code(),
        };
        let [low, high] = (index as u16).to_le_bytes();
        Some([low, high, code])
    });
    let marks: Vec<[u8; 3]> = marks.collect();
    out.extend((marks.len() as u16).to_le_bytes());
    out.extend(marks.as_flattened());
}

/// The voxel's place within its chunk.
fn place(index: usize) -> [usize; 3] {
    let (x, y, z) = local_xyz(index);
    [x, y, z]
}

fn mark(r: &mut Rng) -> Mark {
    match r.to(12) {
        0..3 => Mark::Nothing,
        3..6 => Mark::Whole,
        _ => SolidShape::of_code(1 + r.to(9) as u8).map_or(Mark::Whole, Mark::Shaped),
    }
}

/// A place along an axis: often on a voxel's side, or a unit beside one, or a part of one.
pub fn along(r: &mut Rng, within: i32) -> i32 {
    let place = r.within(-within, within);
    let part = r.one(&[1, 1, VOXEL / 4, VOXEL, VOXEL]);
    place.div_euclid(part) * part + r.one(&[0, 0, 0, 1, -1])
}

/// A way of length `far` along x and z, in any direction.
fn about_by(r: &mut Rng, far: i32) -> [i32; 2] {
    // A box may be turned inside out, and then `far` is as likely below zero.
    let x = r.within(-far.abs(), far.abs());
    [x, (i64::from(far).pow(2) - i64::from(x).pow(2)).isqrt() as i32 * r.one(&[1, -1])]
}

/// A box with sides of up to `most`, somewhere within `within` of the middle.
pub fn any_box(r: &mut Rng, within: i32, most: i32) -> Aabb {
    let low = [0; 3].map(|_: i32| along(r, within));
    let side = r.one(&[1, VOXEL, most, most]);
    let high = low.map(|low| {
        let far = low + r.to(side + 1);
        if r.to(2) == 0 { far.div_euclid(VOXEL) * VOXEL } else { far }
    });
    Aabb { low, high }
}

pub fn write_box(of: &Aabb, out: &mut Vec<u8>) {
    out.extend(of.low.iter().chain(&of.high).flat_map(|c| c.to_le_bytes()));
}
