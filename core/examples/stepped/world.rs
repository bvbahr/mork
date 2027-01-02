//! A box of chunks with what is built in it: blocks, holes, gaps, stairs, roofs and ladders near its middle, where the
//! bodies go, and the plants that stand in it.

use mork_core::movement::Ladders;
use mork_core::movement::facets::{ChunkGround, Mark, NODES_A_SIDE};
use mork_core::world::block::Facing;
use mork_core::world::coords::EDGE;
use mork_core::world::plants::{ColumnPlants, PlantRules};
use mork_core::world::shape::SolidShape;
use mork_core::world::{ChunkPos, ColumnPos};

use super::planted::Planted;
use super::scene::{ORIGIN, Scene};
use super::{CHUNK_CELLS, Ground};
use crate::drawn::Rng;

const SIDE: i32 = EDGE as i32;

pub struct World {
    pub timed: bool,
    pub low: [i32; 3],
    pub size: [u8; 3],
    /// x fastest, then z, then y.
    pub chunks: Vec<Option<ChunkGround>>,
    pub ladders: Vec<([i32; 3], Facing)>,
    /// Where the bodies go, in voxels from the middle.
    pub about: [i32; 3],
    /// The gaps in the walls: the first voxel that is open over the floor, in voxels from the middle, the axis that the
    /// wall goes along, and the gap's width.
    pub gaps: Vec<([i32; 3], usize, i32)>,
    pub plants: Planted,
}

impl World {
    /// Where the chunk at `at` lies among `chunks`.
    fn number(&self, at: [i32; 3]) -> Option<usize> {
        let mut from = [0; 3];
        for i in 0..3 {
            from[i] = usize::try_from(i64::from(at[i]) - i64::from(self.low[i])).ok()?;
            if from[i] >= usize::from(self.size[i]) {
                return None;
            }
        }
        Some(from[0] + usize::from(self.size[0]) * (from[2] + usize::from(self.size[2]) * from[1]))
    }
}

impl Ground for World {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        self.chunks[self.number([at.x, at.y, at.z])?].as_ref()
    }

    fn plant_rules(&self) -> Option<&PlantRules> {
        self.plants.rules()
    }

    fn plant_column(&self, at: ColumnPos) -> Option<ColumnPlants> {
        self.plants.column(at)
    }
}

impl Ladders for World {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.ladders.iter().find(|(at, _)| *at == voxel).map(|&(_, facing)| facing)
    }
}

impl World {
    /// A scene with its middle somewhere in the world, and something built about a place near it. `fits` is the voxels
    /// that the body needs beside each other.
    pub fn drawn(r: &mut Rng, kind: usize, ladders: bool, fits: i32) -> Self {
        let scene = match kind {
            2 => {
                let of = r.to(2) as usize;
                Scene::drawn(r, of)
            }
            _ => Scene::drawn(r, kind),
        };
        let mut world = Self::about_a_corner(r, kind < 2, scene.chunks.into());
        if r.to(4) != 0 {
            world.build(r, ladders, fits);
        }
        world
    }

    /// Ground whose height at each corner of its cells is drawn by itself, with blocks strewn over it. Its sides shut
    /// bodies in, and turn a fall more often than it counts, both of which the patches' ground hardly does.
    pub fn steep(r: &mut Rng) -> Self {
        let chunks = Self::steep_chunks(r);
        let mut world = Self::about_a_corner(r, false, chunks);
        for _ in 0..r.to(12) {
            let low = [world.about[0] + r.within(-5, 4), r.within(-4, 5), world.about[2] + r.within(-5, 4)];
            let size = [r.within(1, 3), r.within(1, 4), r.within(1, 3)];
            for n in 0..size[0] * size[1] * size[2] {
                let in_it = [n % size[0], n / size[0] % size[1], n / size[0] / size[1]];
                world.set(std::array::from_fn(|i| low[i] + in_it[i]), Mark::Whole);
            }
        }
        world
    }

    /// Ground with plants on it, in any case where the world has some: the patches for kinds 0 and 1, steep ground, or
    /// that or noise.
    pub fn planted(r: &mut Rng, kind: usize, fits: i32) -> Self {
        let chunks = match kind {
            0 | 1 => Scene::drawn(r, kind).chunks.into(),
            3 if r.to(2) == 0 => Scene::drawn(r, kind).chunks.into(),
            _ => Self::steep_chunks(r),
        };
        let mut world = Self::about_a_corner(r, kind < 2, chunks);
        if world.low[0] > 1 << 27 && r.to(4) != 0 {
            // The world's last column with a chunk along x and along z, as a plant stands in no column past it.
            (world.low[0], world.low[2]) = ((1 << 26) - 1, -(1 << 26) - 1);
        }
        match r.to(8) {
            // Until there is a ladder, or so much that there is no more room for one.
            0..3 => (0..8).for_each(|_| {
                if world.ladders.is_empty() {
                    world.build(r, true, fits);
                }
            }),
            3 | 4 => world.build(r, false, fits),
            _ => {}
        }
        let middle = world.middle();
        let mut plants = Planted::strewn(r, middle, &world);
        // Some beside a ladder, where a climber is pulled against them.
        let low = [middle.x, middle.y, middle.z].map(|c| c.wrapping_mul(SIDE));
        for (voxel, facing) in &world.ladders {
            let away = facing.opposite().offset();
            let side = r.one(&[1, -1]) * r.within(128, 640);
            let at = |i: usize, out: i32| {
                let off = if away[i] == 0 { side } else { away[i] * out };
                voxel[i].wrapping_sub(low[i]) * 256 + 128 + off
            };
            let out = r.within(-64, 320);
            if r.to(2) == 0 {
                let (kind, _) = plants.any_kind(r);
                plants.put(r, middle, &world, [at(0, out), at(2, out)], kind);
            }
        }
        world.plants = plants;
        world
    }

    /// The chunk whose low corner is the middle.
    pub fn middle(&self) -> ChunkPos {
        let [x, y, z] = self.low.map(|c| c.wrapping_add(1));
        ChunkPos::new(x, y, z)
    }

    fn steep_chunks(r: &mut Rng) -> Vec<Option<ChunkGround>> {
        // In the depths' 256th of a voxel.
        let most = r.one(&[1, 2, 4, 6, 9]) * 128;
        let heights: [[i32; 2 * CHUNK_CELLS + 1]; 2 * CHUNK_CELLS + 1] =
            std::array::from_fn(|_| std::array::from_fn(|_| r.within(-most, most)));
        let chunk = |n: usize| {
            let [x, z, y] = [n % 2, n / 2 % 2, n / 4].map(|c| c * CHUNK_CELLS);
            ChunkGround::new(std::array::from_fn(|node| {
                let side = NODES_A_SIDE;
                let up = (y + node / side / side) as i32 - CHUNK_CELLS as i32;
                let depth = heights[x + node % side][z + node / side % side] - up * (SIDE / CHUNK_CELLS as i32) * 256;
                depth as i16
            }))
        };
        (0..8).map(|n| Some(chunk(n))).collect()
    }

    /// Two chunks each way about a middle somewhere in the world, where bodies go about a place near it.
    fn about_a_corner(r: &mut Rng, timed: bool, chunks: Vec<Option<ChunkGround>>) -> Self {
        // The world's top and bottom, where a flight through the ground ends, and chunks with the last numbers there are.
        let middle = r.one(&[
            [ORIGIN.x, ORIGIN.y, ORIGIN.z],
            [0, 0, 0],
            [3, 63, -70_000],
            [67_108_863, -64, -67_108_863],
            [i32::MAX, 5, i32::MIN + 1],
        ]);
        let mut world = Self {
            timed,
            low: middle.map(|c| c - 1),
            size: [2; 3],
            chunks,
            ladders: Vec::new(),
            about: [0; 3],
            gaps: Vec::new(),
            plants: Planted::none(),
        };
        for _ in 0..16 {
            let [x, z] = [r.within(-6, 6), r.within(-6, 6)];
            world.about = [x, world.top(x, z), z];
            // With room under it and over it in the chunks that are held.
            if (-10..=4).contains(&world.about[1]) {
                break;
            }
        }
        world
    }

    /// Voxels from the middle told from the world's first voxel.
    fn world_voxel(&self, [x, y, z]: [i32; 3]) -> [i32; 3] {
        let from = [x, y, z];
        std::array::from_fn(|i| self.low[i].wrapping_add(1).wrapping_mul(SIDE).wrapping_add(from[i]))
    }

    /// The chunk that the voxel, told from the middle, is in, and its place there.
    fn place(&self, voxel: [i32; 3]) -> Option<(usize, [usize; 3])> {
        let chunk =
            self.number(std::array::from_fn(|i| self.low[i].wrapping_add(1).wrapping_add(voxel[i].div_euclid(SIDE))))?;
        Some((chunk, voxel.map(|c| c.rem_euclid(SIDE) as usize)))
    }

    pub fn mark(&self, voxel: [i32; 3]) -> Option<Mark> {
        let (chunk, at) = self.place(voxel)?;
        self.chunks[chunk].as_ref()?.mark(at)
    }

    pub fn holds(&self, chunk: [i32; 3]) -> bool {
        self.number(chunk).is_some_and(|number| self.chunks[number].is_some())
    }

    fn set(&mut self, voxel: [i32; 3], mark: Mark) {
        if let Some((number, at)) = self.place(voxel)
            && let Some(chunk) = &mut self.chunks[number]
        {
            chunk.set_mark(at, Some(mark));
        }
    }

    /// The highest voxel of the column that is solid at its middle, or the lowest there is.
    fn top(&self, x: i32, z: i32) -> i32 {
        let solid = |y: i32| {
            self.place([x, y, z]).is_some_and(|(number, at)| {
                self.chunks[number].as_ref().is_some_and(|chunk| match chunk.mark(at) {
                    None => chunk.filled(at),
                    Some(mark) => mark != Mark::Nothing,
                })
            })
        };
        (-SIDE..SIDE).rev().find(|&y| solid(y)).unwrap_or(-SIDE)
    }

    fn build(&mut self, r: &mut Rng, ladders: bool, fits: i32) {
        let [x, y, z] = self.about;
        let half = r.within(3, 7);
        let across = |r: &mut Rng| r.within(-half, half);
        // A floor of blocks with the open over it, as high as the ground in its middle, or the ground as it lies.
        if r.to(3) != 0 {
            for dx in -half..=half {
                for dz in -half..=half {
                    for dy in -2..8 {
                        self.set([x + dx, y + dy, z + dz], if dy <= 0 { Mark::Whole } else { Mark::Nothing });
                    }
                }
            }
        }
        let along = |axis: usize, far: i32, side: i32, up: i32| {
            let mut at = [x, y + up, z];
            at[axis] += far;
            at[2 - axis] += side;
            at
        };
        for _ in 0..r.within(1, 5) {
            let axis = r.one(&[0, 2]);
            let (at, high) = (across(r), r.within(1, 5));
            match r.to(if ladders { 8 } else { 6 }) {
                // A wall with a gap of some blocks, and at times another behind it.
                0 | 1 => {
                    let (gap, wide) = (across(r), r.one(&[fits, fits, fits, 1, 3]));
                    let behind = r.one(&[0, 0, 0, 2, 3]);
                    self.gaps.push((along(axis, gap, at, 1), axis, wide));
                    for far in -half..=half {
                        for up in 1..=high {
                            if far < gap || far >= gap + wide {
                                self.set(along(axis, far, at, up), Mark::Whole);
                            }
                            if behind != 0 {
                                self.set(along(axis, far, at + behind, up), Mark::Whole);
                            }
                        }
                    }
                }
                // Stairs.
                2 => {
                    for up in 1..=r.within(1, 4) {
                        for far in at + up..=half {
                            for side in -1..=1 {
                                self.set(along(axis, far, side, up), Mark::Whole);
                            }
                        }
                    }
                }
                // A hole.
                3 => {
                    let (deep, wide, side) = (r.within(1, 3), r.within(1, 4), across(r));
                    for far in at..at + wide {
                        for side in side..side + wide {
                            for down in 0..deep {
                                self.set(along(axis, far, side, -down), Mark::Nothing);
                            }
                        }
                    }
                }
                // A roof.
                4 => {
                    for far in -half..=at {
                        for side in -half..=half {
                            self.set(along(axis, far, side, high.max(3)), Mark::Whole);
                        }
                    }
                }
                // Things strewn about.
                5 => {
                    for _ in 0..r.within(1, 20) {
                        let (far, side, up) = (across(r), across(r), r.one(&[0, 1, 1, 1, 2]));
                        let shape = SolidShape::of_code(1 + r.to(9) as u8).map_or(Mark::Whole, Mark::Shaped);
                        self.set(along(axis, far, side, up), r.one(&[Mark::Whole, Mark::Nothing, shape, shape]));
                    }
                }
                // A ladder on a wall, one to three rungs across.
                _ => {
                    let facing = Facing::all().nth(r.to(4) as usize).expect("one of four");
                    let (face, positive) = facing.direction();
                    let wall = if positive { 1 } else { -1 };
                    let (high, wide) = (r.within(2, 7), r.within(1, 3));
                    for side in -half..=half {
                        for up in 1..=high {
                            self.set(along(face, at + wall, side, up), Mark::Whole);
                        }
                    }
                    let from = across(r);
                    for side in from..from + wide {
                        for up in r.one(&[1, 1, 2])..=high + r.one(&[0, 0, 0, -1, 1]) {
                            let rung = along(face, at, side, up);
                            self.set(rung, Mark::Nothing);
                            let voxel = self.world_voxel(rung);
                            if self.ladder(voxel).is_none() {
                                self.ladders.push((voxel, facing));
                            }
                        }
                    }
                }
            }
        }
    }
}
