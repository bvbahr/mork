//! Voxel and chunk coordinates. A voxel is half a metre. The chunk edge is a compile-time
//! constant (feature `edge32`), so the 16 and 32 builds run the same code.
//!
//! Inside a chunk, a voxel's index is `x | z << SHIFT | y << 2 * SHIFT`: x varies fastest, and the
//! low `2 * SHIFT` bits are the voxel's column, which indexes the column summary.

#[cfg(not(feature = "edge32"))]
pub const SHIFT: u32 = 4;
#[cfg(feature = "edge32")]
pub const SHIFT: u32 = 5;

pub const EDGE: usize = 1 << SHIFT;
pub const AREA: usize = EDGE * EDGE;
pub const VOLUME: usize = AREA * EDGE;
pub const MASK: i32 = EDGE as i32 - 1;

/// The world's vertical range in voxels, `MIN_Y..MAX_Y` (D-NSOU4ADVCOQXUYOB): 1024 m, from 512 m
/// below sea level to 512 m above, chunk-aligned for both edges. Above it is open sky and below it
/// solid floor, both as facts, so a column scan always ends. Heights fit an i16.
pub const MIN_Y: i32 = -1024;
pub const MAX_Y: i32 = 1024;
/// The sky height of a column with nothing opaque in range: the floor under the world.
pub const FLOOR_HEIGHT: i32 = MIN_Y - 1;
/// The chunk rows inside the range, `MIN_CHUNK_Y..MAX_CHUNK_Y`.
pub const MIN_CHUNK_Y: i32 = MIN_Y >> SHIFT;
pub const MAX_CHUNK_Y: i32 = MAX_Y >> SHIFT;

/// Index steps for one voxel along x, z and y.
pub const STEP_X: usize = 1;
pub const STEP_Z: usize = EDGE;
pub const STEP_Y: usize = AREA;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChunkPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VoxelPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

/// A chunk column: every chunk sharing (x, z).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ColumnPos {
    pub x: i32,
    pub z: i32,
}

/// The six face directions, in the order of a chunk's neighbour table.
pub const DIRS: [[i32; 3]; 6] = [[-1, 0, 0], [1, 0, 0], [0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1]];

pub const fn opposite(dir: usize) -> usize {
    dir ^ 1
}

impl ChunkPos {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    pub const fn column(self) -> ColumnPos {
        ColumnPos { x: self.x, z: self.z }
    }

    pub const fn offset(self, d: [i32; 3]) -> Self {
        Self::new(self.x + d[0], self.y + d[1], self.z + d[2])
    }

    /// World position of the voxel at local `index`.
    pub const fn voxel(self, index: usize) -> VoxelPos {
        let (x, y, z) = local_xyz(index);
        VoxelPos {
            x: (self.x << SHIFT) + x as i32,
            y: (self.y << SHIFT) + y as i32,
            z: (self.z << SHIFT) + z as i32,
        }
    }

    pub const fn min_y(self) -> i32 {
        self.y << SHIFT
    }

    /// Inside the vertical range.
    pub const fn in_world(self) -> bool {
        self.y >= MIN_CHUNK_Y && self.y < MAX_CHUNK_Y
    }
}

impl VoxelPos {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    pub const fn chunk(self) -> ChunkPos {
        // Arithmetic shift floors, so negative coordinates land in the right chunk.
        ChunkPos::new(self.x >> SHIFT, self.y >> SHIFT, self.z >> SHIFT)
    }

    pub const fn index(self) -> usize {
        local_index((self.x & MASK) as usize, (self.y & MASK) as usize, (self.z & MASK) as usize)
    }

    pub const fn column(self) -> ColumnPos {
        ColumnPos { x: self.x >> SHIFT, z: self.z >> SHIFT }
    }

    /// The voxel's column inside its chunk column.
    pub const fn column_index(self) -> usize {
        column_index((self.x & MASK) as usize, (self.z & MASK) as usize)
    }

    pub const fn offset(self, d: [i32; 3]) -> Self {
        Self::new(self.x + d[0], self.y + d[1], self.z + d[2])
    }
}

/// A point: its chunk, and an offset inside it in voxels, each in `0..EDGE`
/// (D-NSOU4ADVCOQXUYOB). Precision is the same everywhere in the world; arithmetic across chunks
/// goes through these helpers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldPos {
    pub chunk: ChunkPos,
    pub offset: [f32; 3],
}

impl WorldPos {
    /// `chunk` plus `offset`, renormalised so the offset lies inside the chunk.
    pub fn new(chunk: ChunkPos, offset: [f32; 3]) -> Self {
        let mut c = [chunk.x, chunk.y, chunk.z];
        let mut o = offset;
        for k in 0..3 {
            let whole = (o[k] / EDGE as f32).floor();
            c[k] += whole as i32;
            o[k] -= whole * EDGE as f32;
            // Rounding can leave exactly EDGE.
            if o[k] >= EDGE as f32 {
                c[k] += 1;
                o[k] -= EDGE as f32;
            }
        }
        Self { chunk: ChunkPos::new(c[0], c[1], c[2]), offset: o }
    }

    /// The centre of voxel `v`.
    pub fn voxel_centre(v: VoxelPos) -> Self {
        let i = v.index();
        let (x, y, z) = local_xyz(i);
        Self { chunk: v.chunk(), offset: [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5] }
    }

    pub fn voxel(self) -> VoxelPos {
        let o = self.offset.map(|o| (o.floor() as i32).clamp(0, MASK));
        VoxelPos::new((self.chunk.x << SHIFT) + o[0], (self.chunk.y << SHIFT) + o[1], (self.chunk.z << SHIFT) + o[2])
    }

    /// This point in the frame of chunk `origin`: exact chunk difference, then one f32 step.
    pub fn relative_to(self, origin: ChunkPos) -> [f32; 3] {
        let d = [self.chunk.x - origin.x, self.chunk.y - origin.y, self.chunk.z - origin.z];
        [0, 1, 2].map(|k| (d[k] * EDGE as i32) as f32 + self.offset[k])
    }

    pub fn translated(self, by: [f32; 3]) -> Self {
        Self::new(self.chunk, [0, 1, 2].map(|k| self.offset[k] + by[k]))
    }
}

pub const fn local_index(x: usize, y: usize, z: usize) -> usize {
    x | z << SHIFT | y << (2 * SHIFT)
}

pub const fn local_xyz(index: usize) -> (usize, usize, usize) {
    (index & (EDGE - 1), index >> (2 * SHIFT), (index >> SHIFT) & (EDGE - 1))
}

pub const fn column_index(x: usize, z: usize) -> usize {
    x | z << SHIFT
}

/// The column part of a local voxel index.
pub const fn column_of(index: usize) -> usize {
    index & (AREA - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_voxels_floor_into_their_chunk() {
        let v = VoxelPos::new(-1, -(EDGE as i32), EDGE as i32);
        assert_eq!(v.chunk(), ChunkPos::new(-1, -1, 1));
        assert_eq!(local_xyz(v.index()), (EDGE - 1, 0, 0));
        assert_eq!(v.chunk().voxel(v.index()), v);
    }

    #[test]
    fn world_positions_renormalise_across_chunks() {
        let p = WorldPos::new(ChunkPos::new(0, 0, 0), [-0.5, EDGE as f32 + 1.0, 2.0]);
        assert_eq!(p.chunk, ChunkPos::new(-1, 1, 0));
        assert_eq!(p.voxel(), VoxelPos::new(-1, EDGE as i32 + 1, 2));
        assert_eq!(p.relative_to(ChunkPos::new(0, 0, 0)), [-0.5, EDGE as f32 + 1.0, 2.0]);
    }
}
