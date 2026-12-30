//! Voxel and chunk coordinates. Chunks are cubes of `EDGE` voxels and the world is `MAX_Y - MIN_Y`
//! voxels tall (D-SFT73DWJCAWLJOYP, D-BRJGP6EVDI7UABQI).
//!
//! Inside a chunk, a voxel's index is `x | z << SHIFT | y << 2 * SHIFT`: x varies fastest.

pub const SHIFT: u32 = 4;
pub const EDGE: usize = 1 << SHIFT;
pub const AREA: usize = EDGE * EDGE;
pub const VOLUME: usize = AREA * EDGE;
const MASK: i32 = EDGE as i32 - 1;

/// Voxels to a metre: the one fact every conversion between voxels and metres rests on.
pub const VOXELS_PER_METRE: u32 = 2;
/// A voxel's edge in metres, skelly's block size (D-IBHNQ4KHH6FS5FEP): the scale the actor rigs
/// are authored at.
#[allow(clippy::cast_precision_loss)] // 2
pub const VOXEL_METRES: f32 = 1.0 / VOXELS_PER_METRE as f32;

/// A chunk's edge in metres.
pub const CHUNK_EDGE_METRES: u32 = EDGE as u32 / VOXELS_PER_METRE;

/// The world spans `MIN_Y..MAX_Y` voxels, chunk-aligned at both ends.
pub const MIN_Y: i32 = -1024;
pub const MAX_Y: i32 = 1024;

/// The world's height in metres (D-IBHNQ4KHH6FS5FEP). No distance content gives may be longer:
/// a view distance, the sim's reach, an actor's interest or the fog.
pub const WORLD_HEIGHT_METRES: u32 = MAX_Y.abs_diff(MIN_Y) / VOXELS_PER_METRE;
pub(crate) const MIN_CHUNK_Y: i32 = MIN_Y >> SHIFT;
pub(crate) const MAX_CHUNK_Y: i32 = MAX_Y >> SHIFT;
/// Horizontally the world is unbounded for any walker; this is the edge of the arithmetic, a
/// thousand million voxels out.
pub const MAX_CHUNK_XZ: u32 = 1 << 26;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChunkPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

/// A chunk column: the chunks that share an `x` and a `z`, whose voxel columns have one summary of
/// their heights (`sky`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ColumnPos {
    pub x: i32,
    pub z: i32,
}

impl ColumnPos {
    pub const fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }

    /// Whether the column is one a chunk of the world is lit from: a chunk is lit from the columns
    /// around its own, so the ring just outside the chunks the world spans counts too.
    pub const fn in_world(self) -> bool {
        self.x.unsigned_abs() <= MAX_CHUNK_XZ + 1 && self.z.unsigned_abs() <= MAX_CHUNK_XZ + 1
    }

    /// Whether the column holds chunks of the world (excluding the outer lighting ring).
    pub const fn in_chunk_world(self) -> bool {
        self.x.unsigned_abs() <= MAX_CHUNK_XZ && self.z.unsigned_abs() <= MAX_CHUNK_XZ
    }

    /// The column as a table key: the positions tables are keyed by are chunks'.
    pub const fn key(self) -> ChunkPos {
        ChunkPos::new(self.x, 0, self.z)
    }

    /// The world `x` and `z` of the voxel column at `index` among the column's `AREA`.
    pub const fn voxel_column(self, index: usize) -> (i32, i32) {
        let (x, _, z) = local_xyz(index);
        ((self.x << SHIFT) + x as i32, (self.z << SHIFT) + z as i32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VoxelPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl ChunkPos {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// The world position of the voxel at local `index`.
    pub const fn voxel(self, index: usize) -> VoxelPos {
        let (x, y, z) = local_xyz(index);
        VoxelPos { x: (self.x << SHIFT) + x as i32, y: (self.y << SHIFT) + y as i32, z: (self.z << SHIFT) + z as i32 }
    }

    pub const fn column(self) -> ColumnPos {
        ColumnPos::new(self.x, self.z)
    }

    /// Whether the chunk lies inside the world: within its vertical range, and within the span
    /// horizontally that keeps every voxel coordinate, and the worldgen arithmetic on it, in `i32`.
    pub const fn in_world(self) -> bool {
        self.y >= MIN_CHUNK_Y
            && self.y < MAX_CHUNK_Y
            && self.x.unsigned_abs() <= MAX_CHUNK_XZ
            && self.z.unsigned_abs() <= MAX_CHUNK_XZ
    }

    /// How many chunks of the box reaching `horizontal` and `vertical` chunks each way around this
    /// one lie inside the world, counted without being looked at.
    pub fn chunks_in_world_around(self, horizontal: i32, vertical: i32) -> u32 {
        let (edge, (low, high)) = (i64::from(MAX_CHUNK_XZ), (i64::from(MIN_CHUNK_Y), i64::from(MAX_CHUNK_Y) - 1));
        let span = |at: i32, reach: i32, least: i64, most: i64| {
            let (from, to) =
                ((i64::from(at) - i64::from(reach)).max(least), (i64::from(at) + i64::from(reach)).min(most));
            u64::try_from(to - from + 1).unwrap_or(0)
        };
        let chunks = span(self.x, horizontal, -edge, edge)
            * span(self.y, vertical, low, high)
            * span(self.z, horizontal, -edge, edge);
        u32::try_from(chunks).unwrap_or(u32::MAX)
    }
}

impl VoxelPos {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    pub const fn chunk(self) -> ChunkPos {
        // An arithmetic shift floors, so negative coordinates land in the right chunk.
        ChunkPos::new(self.x >> SHIFT, self.y >> SHIFT, self.z >> SHIFT)
    }

    /// The index of the voxel's column among its chunk column's `AREA`.
    pub const fn column_index(self) -> usize {
        column_index((self.x & MASK) as usize, (self.z & MASK) as usize)
    }

    /// The voxel's index inside its chunk.
    pub const fn index(self) -> usize {
        local_index((self.x & MASK) as usize, (self.y & MASK) as usize, (self.z & MASK) as usize)
    }
}

pub const fn local_index(x: usize, y: usize, z: usize) -> usize {
    x | z << SHIFT | y << (2 * SHIFT)
}

pub const fn local_xyz(index: usize) -> (usize, usize, usize) {
    (index & (EDGE - 1), index >> (2 * SHIFT), (index >> SHIFT) & (EDGE - 1))
}

/// The index of voxel column (`x`, `z`) among a chunk's `AREA` columns.
pub const fn column_index(x: usize, z: usize) -> usize {
    x | z << SHIFT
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
    fn the_world_is_a_whole_number_of_chunks_tall() {
        assert!(ChunkPos::new(0, MIN_CHUNK_Y, 0).in_world());
        assert!(!ChunkPos::new(0, MIN_CHUNK_Y - 1, 0).in_world());
        assert!(ChunkPos::new(0, MAX_CHUNK_Y - 1, 0).in_world());
        assert!(!ChunkPos::new(0, MAX_CHUNK_Y, 0).in_world());
        assert!(ChunkPos::new(-(MAX_CHUNK_XZ as i32), 0, MAX_CHUNK_XZ as i32).in_world());
        assert!(!ChunkPos::new(MAX_CHUNK_XZ as i32 + 1, 0, 0).in_world());
        assert!(!ChunkPos::new(0, 0, i32::MIN).in_world());
        assert_eq!(MIN_Y % EDGE as i32, 0);
        assert_eq!(MAX_Y % EDGE as i32, 0);
    }

    #[test]
    fn the_chunks_of_a_box_in_the_world_are_those_a_walk_of_it_finds() {
        let edge = MAX_CHUNK_XZ as i32;
        for (centre, horizontal, vertical) in [
            (ChunkPos::new(0, 0, 0), 2, 1),
            (ChunkPos::new(edge, MIN_CHUNK_Y, -edge), 2, 3),
            (ChunkPos::new(5, MAX_CHUNK_Y - 1, 1), 0, 2),
            (ChunkPos::new(0, MAX_CHUNK_Y + 10, 0), 1, 1),
        ] {
            let reach = |r: i32| -r..=r;
            let walked = reach(horizontal)
                .flat_map(|x| reach(vertical).flat_map(move |y| reach(horizontal).map(move |z| (x, y, z))))
                .filter(|&(x, y, z)| ChunkPos::new(centre.x + x, centre.y + y, centre.z + z).in_world())
                .count();
            assert_eq!(centre.chunks_in_world_around(horizontal, vertical) as usize, walked, "around {centre:?}");
        }
    }
}
