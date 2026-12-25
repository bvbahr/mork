//! The grids the terrain's shader reads to draw cracks (slice/bashing, section 6): of each chunk with a
//! cracked block, two bits a voxel, its stage. A face looks up the voxel its quad belongs to, and a
//! slope's quad belongs to the open voxel over its ground, so what is marked is cubes, not blocks: the
//! cracked block's, and the one above it while that is drawn as air.

use crate::cracks::{CRACKS_SHOWN, Crack};
use crate::predict::Builds;
use crate::replica::Replica;
use crate::world::block::AIR;
use crate::world::coords::VOLUME;
use crate::world::{ChunkPos, VoxelPos};

/// The most chunks with a grid: each crack's cube and the one above it, which may be in the next chunk.
pub const MORK_CRACKED_CHUNKS: usize = 128;
const _: () = assert!(MORK_CRACKED_CHUNKS == 2 * CRACKS_SHOWN);
/// The grids held: a cracked chunk's each, and before them grid 0, which stays empty, for a face of a
/// chunk with no crack.
pub const MORK_CRACK_GRIDS: usize = 129;
const _: () = assert!(MORK_CRACK_GRIDS == MORK_CRACKED_CHUNKS + 1);
/// The words of a grid: two bits a voxel, a chunk's voxels in their order, x fastest, then z, then y.
pub const MORK_CRACK_GRID_WORDS: usize = 256;
const _: () = assert!(MORK_CRACK_GRID_WORDS * 16 == VOLUME);

/// A chunk with a cracked voxel, and the number of its grid.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkCrackedChunk {
    pub chunk: [i32; 3],
    pub grid: u32,
}

/// The cracks to draw.
#[repr(C)]
pub struct MorkCrackGrids {
    /// The cracked blocks marked.
    pub cracks: u32,
    pub chunk_count: u32,
    /// The first `chunk_count`, in the order of their positions, x before y before z.
    pub chunks: [MorkCrackedChunk; MORK_CRACKED_CHUNKS],
    /// By number. Grid 0 is never written, so it is as empty as the caller made it; those past the
    /// chunks' are what an earlier filling left.
    pub grids: [[u32; MORK_CRACK_GRID_WORDS]; MORK_CRACK_GRIDS],
}

impl MorkCrackGrids {
    /// Fills the grids with the cracks `replica` shows under the builds `builds` predict.
    pub fn fill_from(&mut self, replica: &Replica, builds: &Builds) {
        self.fill(replica.cracks_shown(builds), |at| {
            let predicted = builds.written(at, || replica.heard_version(at.chunk()));
            predicted.or_else(|| replica.voxel(at)).is_some_and(|voxel| voxel.block() == AIR)
        });
    }

    /// Fills the grids with `cracks`, at most `CRACKS_SHOWN` of them and no two of one block, where
    /// `air` says which voxels hold no block.
    pub fn fill(&mut self, cracks: impl Iterator<Item = Crack>, air: impl Fn(VoxelPos) -> bool) {
        let mut cubes = [([0; 3], 0, 0); MORK_CRACKED_CHUNKS];
        let (mut marked, mut taken) = (0, 0);
        for crack in cracks.take(CRACKS_SHOWN) {
            let at = crack.at;
            let above = at.y.checked_add(1).map(|y| VoxelPos::new(at.x, y, at.z)).filter(|&above| air(above));
            for cube in [Some(at), above].into_iter().flatten() {
                let ChunkPos { x, y, z } = cube.chunk();
                cubes[marked] = ([x, y, z], cube.index(), crack.stage);
                marked += 1;
            }
            taken += 1;
        }
        self.cracks = taken;
        let cubes = &mut cubes[..marked];
        cubes.sort_unstable();
        let mut chunks = 0;
        for &(chunk, index, stage) in &*cubes {
            if chunks == 0 || self.chunks[chunks - 1].chunk != chunk {
                chunks += 1;
                self.chunks[chunks - 1] = MorkCrackedChunk { chunk, grid: u32::try_from(chunks).expect("at most 128") };
                self.grids[chunks] = [0; MORK_CRACK_GRID_WORDS];
            }
            // Were one voxel marked twice, the larger stage, sorted after the smaller, would stand.
            let (word, shift) = (&mut self.grids[chunks][index / 16], index % 16 * 2);
            *word = *word & !(3 << shift) | u32::from(stage & 3) << shift;
        }
        self.chunk_count = u32::try_from(chunks).expect("at most 128");
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn crack(x: i32, y: i32, z: i32, stage: u8) -> Crack {
        Crack { at: VoxelPos { x, y, z }, stage, tick: 0 }
    }

    /// Grids never filled, as the client's zeroed block holds them.
    #[allow(clippy::large_stack_arrays)] // A test's thread holds them; the client's are in its own block.
    pub(crate) fn empty() -> Box<MorkCrackGrids> {
        Box::new(MorkCrackGrids {
            cracks: 0,
            chunk_count: 0,
            chunks: [MorkCrackedChunk::default(); MORK_CRACKED_CHUNKS],
            grids: [[0; MORK_CRACK_GRID_WORDS]; MORK_CRACK_GRIDS],
        })
    }

    /// The stage `grids` holds of the voxel at `at`, as a face of it reads it.
    pub(crate) fn read(grids: &MorkCrackGrids, at: VoxelPos) -> u32 {
        let ChunkPos { x, y, z } = at.chunk();
        let listed = &grids.chunks[..grids.chunk_count as usize];
        let grid = listed.iter().find(|listed| listed.chunk == [x, y, z]).map_or(0, |listed| listed.grid);
        let index = at.index();
        grids.grids[grid as usize][index / 16] >> (index % 16 * 2) & 3
    }

    #[test]
    fn a_grid_marks_a_cracked_block_and_the_open_voxel_over_it_in_whichever_chunk() {
        let at = VoxelPos::new;
        let mut grids = empty();
        // A block under a block, one with open air over it, as under a slope, and one at its chunk's
        // top, whose cube above is in the next chunk; the last chunk lies before the first.
        let open = [at(5, 3, 2), at(1, 16, 1), at(-1, 8, 0)];
        let cracks = [crack(1, 3, 2, 1), crack(5, 2, 2, 2), crack(1, 15, 1, 3), crack(-1, 7, 0, 1)];
        grids.fill(cracks.into_iter(), |voxel| open.contains(&voxel));

        assert_eq!((grids.cracks, grids.chunk_count), (4, 3));
        assert_eq!((read(&grids, at(1, 3, 2)), read(&grids, at(1, 4, 2))), (1, 0), "a block under a block");
        assert_eq!((read(&grids, at(5, 2, 2)), read(&grids, at(5, 3, 2))), (2, 2), "one under a slope");
        assert_eq!((read(&grids, at(1, 15, 1)), read(&grids, at(1, 16, 1))), (3, 3), "one at a chunk's top");
        assert_eq!((read(&grids, at(-1, 7, 0)), read(&grids, at(-1, 8, 0))), (1, 1), "one in a chunk before");
        let listed: Vec<_> = grids.chunks[..3].iter().map(|chunk| (chunk.chunk, chunk.grid)).collect();
        assert_eq!(listed, [([-1, 0, 0], 1), ([0, 0, 0], 2), ([0, 1, 0], 3)], "in the positions' order");
        assert_eq!(grids.grids[0], [0; MORK_CRACK_GRID_WORDS], "the empty grid");
        assert_eq!(marked(&grids.grids[1..4]), 7, "nothing else is marked");

        // Filled anew, a grid holds nothing of what it held.
        grids.fill([crack(1, 3, 2, 2)].into_iter(), |_| false);
        assert_eq!((grids.cracks, grids.chunk_count, marked(&grids.grids[1..2])), (1, 1, 1));
    }

    /// The voxels `grids` mark.
    fn marked(grids: &[[u32; MORK_CRACK_GRID_WORDS]]) -> u32 {
        grids.iter().flatten().map(|word| ((word | word >> 1) & 0x5555_5555).count_ones()).sum()
    }
}
