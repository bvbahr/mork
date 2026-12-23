//! Two patches of the trial's ground, for tests and the bench, and a store to hold chunks of ground in.
//!
//! The files were written once by `/scratch/agent1/mork/facet-body/U-DTHOFXEEUHXOL5IO-step1-patches`, from the trial's
//! field with the seed 1618033988749: a `.nodes` file holds the depths at the cells' corners as little-endian `i16`, x
//! fastest, then z, then y; a `.marks` file holds four bytes a marked voxel, its place x, y, z and 1 for empty or 2 for
//! whole, y counted from a chunk under the patch. The marks are those of 312 acts, as thick as 20,000 on 512 by 512
//! columns, strewn with the seed 3: blocks, blocks two high, digs and pits.

use super::{CELL_VOXELS, CHUNK_CELLS, ChunkGround, Ground, Mark, NODES};
use crate::world::ChunkPos;
use crate::world::coords::EDGE;
use crate::world::table::PosTable;

/// Voxels along x and along z of a patch.
pub const WIDTH: i32 = 64;
const CHUNK: i32 = 16;
const _: () = assert!(EDGE == 16, "the patches are cut into chunks of sixteen");
const NODES_ALONG: usize = WIDTH as usize / CELL_VOXELS + 1;

/// Chunks held where a server holds them: an index from a chunk's place to where it lies.
pub struct Store {
    index: PosTable<u32>,
    places: Vec<ChunkGround>,
}

impl Store {
    #[must_use]
    pub fn new(chunks: usize) -> Self {
        Self { index: PosTable::new(chunks), places: Vec::with_capacity(chunks) }
    }

    /// Holds the chunk, which was not held before.
    ///
    /// # Panics
    ///
    /// Past the chunks the store was made for.
    pub fn insert(&mut self, at: ChunkPos, chunk: ChunkGround) {
        let place = u32::try_from(self.places.len()).expect("a few chunks");
        self.index.insert(at, place).expect("the store was made for them");
        self.places.push(chunk);
    }

    pub fn chunk_mut(&mut self, at: ChunkPos) -> Option<&mut ChunkGround> {
        self.index.get(at).map(|place| &mut self.places[place as usize])
    }

    /// Marks the voxel at its place in the world, where its chunk is held.
    pub fn set_mark(&mut self, voxel: [i32; 3], mark: Option<Mark>) {
        let [x, y, z] = voxel.map(|c| c.div_euclid(CHUNK));
        let within = voxel.map(|c| usize::try_from(c.rem_euclid(CHUNK)).expect("within a chunk"));
        if let Some(chunk) = self.chunk_mut(ChunkPos::new(x, y, z)) {
            chunk.set_mark(within, mark);
        }
    }
}

impl Ground for Store {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        self.index.get(at).map(|place| &self.places[place as usize])
    }
}

/// The depths of a chunk whose corners `depth` gives, by their places in cells from the world's origin.
pub fn chunk_of(at: ChunkPos, depth: impl Fn([i32; 3]) -> i16) -> ChunkGround {
    let side = CHUNK_CELLS + 1;
    let first = [at.x, at.y, at.z].map(|c| c * i32::try_from(CHUNK_CELLS).expect("a few cells"));
    let nodes: [i16; NODES] = std::array::from_fn(|n| {
        let [x, z, y] = [n % side, n / side % side, n / side / side].map(|c| i32::try_from(c).expect("a few cells"));
        depth([first[0] + x, first[1] + y, first[2] + z])
    });
    ChunkGround::new(nodes)
}

pub struct Patch {
    pub name: &'static str,
    /// The patch's low corner in the world, in voxels: a chunk's own.
    pub origin: [i32; 3],
    /// Voxels from the lowest layer of corners, all in the ground, to the highest, all in the open.
    pub height: i32,
    nodes: &'static [u8],
    marks: &'static [u8],
}

/// The rough field where the cave's mouth opens in a hillside.
pub const ROUGH: Patch = Patch {
    name: "rough",
    origin: [32, -32, 368],
    height: 48,
    nodes: include_bytes!("patches/rough.nodes"),
    marks: include_bytes!("patches/rough.marks"),
};

/// The calm field where a hillside is undercut along its foot.
pub const CALM: Patch = Patch {
    name: "calm",
    origin: [112, -48, 416],
    height: 64,
    nodes: include_bytes!("patches/calm.nodes"),
    marks: include_bytes!("patches/calm.marks"),
};

impl Patch {
    /// The patch's chunks, with a chunk of the ground carried on under it and one of the open over it, untouched or
    /// with the marks strewn on it.
    #[must_use]
    pub fn store(&self, strewn: bool) -> Store {
        let layers = usize::try_from(self.height).expect("a height") / CELL_VOXELS + 1;
        assert_eq!(self.nodes.len(), NODES_ALONG * NODES_ALONG * layers * 2, "the file holds the patch");
        let cell = i32::try_from(CELL_VOXELS).expect("a few voxels");
        let low = self.origin.map(|c| c / cell);
        let depth = |node: [i32; 3]| {
            let [x, y, z] = std::array::from_fn(|i| node[i] - low[i]);
            let y = y.clamp(0, i32::try_from(layers - 1).expect("a few layers"));
            let [x, y, z] = [x, y, z].map(|c| usize::try_from(c).expect("within the patch"));
            let at = 2 * (x + NODES_ALONG * (z + NODES_ALONG * y));
            i16::from_le_bytes([self.nodes[at], self.nodes[at + 1]])
        };
        let first = self.origin.map(|c| c / CHUNK);
        let across = WIDTH / CHUNK;
        let up = self.height / CHUNK;
        let mut store = Store::new(usize::try_from(across * across * (up + 2)).expect("a few chunks"));
        for y in -1..=up {
            for z in 0..across {
                for x in 0..across {
                    let at = ChunkPos::new(first[0] + x, first[1] + y, first[2] + z);
                    store.insert(at, chunk_of(at, depth));
                }
            }
        }
        if strewn {
            for &[x, y, z, mark] in self.marks.as_chunks::<4>().0 {
                let [x, y, z] = [x, y, z].map(i32::from);
                let mark = if mark == 1 { Mark::Nothing } else { Mark::Whole };
                let [ox, oy, oz] = self.origin;
                store.set_mark([ox + x, oy - CHUNK + y, oz + z], Some(mark));
            }
        }
        store
    }
}
