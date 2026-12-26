//! The grids the terrain's shader reads to draw cracks (slice/bashing, section 6): of each chunk with a
//! cracked block, two bits a voxel, its stage. A face looks up the voxel its quad belongs to, and a
//! slope's quad belongs to the open voxel over its ground, so what is marked is cubes, not blocks: the
//! cracked block's, and on legacy slopes the one above it while that is drawn as air, or on faceted
//! ground the cracked block together with its owning block (if a sliver) and every owned unmarked
//! natural sliver (`expand_dig_faceted`).

use crate::build::MAX_EDIT_VOXELS;
use crate::cracks::{CRACKS_SHOWN, Crack};
use crate::movement::facets::{self, ChunkGround, Mark};
use crate::predict::Builds;
use crate::replica::Replica;
use crate::world::block::{AIR, MorkBlockTable};
use crate::world::coords::{VOLUME, local_xyz};
use crate::world::ground::{self, SLIVER_SIDES, SliverOwner};
use crate::world::voxel::Voxel;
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

/// Thin `facets::Ground` adapter over a `Replica` for crack expansion.
struct ReplicaGround<'a>(&'a Replica);

impl facets::Ground for ReplicaGround<'_> {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        self.0.chunk_ground(at)
    }
}

fn local_of(at: VoxelPos) -> [usize; 3] {
    let (x, y, z) = local_xyz(at.index());
    [x, y, z]
}

impl MorkCrackGrids {
    /// Fills the grids with the cracks `replica` shows under the builds `builds` predict.
    pub fn fill_from(&mut self, replica: &Replica, builds: &Builds) {
        if replica.is_faceted() {
            self.fill_faceted(replica.cracks_shown(builds), replica.table(), &ReplicaGround(replica), |at| {
                builds.written(at, || replica.heard_version(at.chunk())).or_else(|| replica.voxel(at))
            });
            return;
        }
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
        self.write_sorted(taken, &mut cubes[..marked]);
    }

    /// Fills the grids on faceted ground: marks each cracked voxel, its solid owner when the crack
    /// sits on an unmarked natural sliver, and every unmarked natural sliver owned by that block
    /// (`SLIVER_SIDES`, `sliver_owner`), so cut faces and owned slivers carry the owner's cracks
    /// while adjacent marked blocks (such as a wooden wall) do not bleed across.
    pub fn fill_faceted(
        &mut self,
        cracks: impl Iterator<Item = Crack>,
        table: &MorkBlockTable,
        ground: &impl facets::Ground,
        voxel: impl Fn(VoxelPos) -> Option<Voxel>,
    ) {
        let mut cubes = [([0i32; 3], 0usize, 0u8); CRACKS_SHOWN * MAX_EDIT_VOXELS];
        let (mut marked, mut taken) = (0usize, 0u32);
        let unmarked_sliver = |at: VoxelPos| -> bool {
            let Some(v) = voxel(at) else { return false };
            let Some(chunk) = ground.chunk(at.chunk()) else { return false };
            ground::voxel_mark(v, table).is_none() && chunk.sliver(local_of(at))
        };
        let is_solid = |at: VoxelPos| -> bool {
            let Some(v) = voxel(at) else { return false };
            let Some(chunk) = ground.chunk(at.chunk()) else { return false };
            match ground::voxel_mark(v, table) {
                Some(Mark::Whole) => true,
                Some(Mark::Nothing) => false,
                None => chunk.filled(local_of(at)),
            }
        };
        for crack in cracks.take(CRACKS_SHOWN) {
            let at = crack.at;
            let mut push = |cube: VoxelPos| {
                let ChunkPos { x, y, z } = cube.chunk();
                cubes[marked] = ([x, y, z], cube.index(), crack.stage);
                marked += 1;
            };
            push(at);
            let dug = if unmarked_sliver(at) {
                match ground::sliver_owner(ground, at) {
                    SliverOwner::Owned(owner) if owner != at && is_solid(owner) => {
                        push(owner);
                        owner
                    }
                    SliverOwner::Owned(_) | SliverOwner::Unloaded(_) => at,
                }
            } else {
                at
            };
            if let Some(dug_chunk) = ground.chunk(dug.chunk())
                && dug_chunk.filled(local_of(dug))
            {
                for side in SLIVER_SIDES {
                    let n = VoxelPos::new(
                        dug.x.wrapping_add(side[0]),
                        dug.y.wrapping_add(side[1]),
                        dug.z.wrapping_add(side[2]),
                    );
                    if n != at
                        && n.chunk().in_world()
                        && unmarked_sliver(n)
                        && ground::sliver_owner(ground, n) == SliverOwner::Owned(dug)
                    {
                        push(n);
                    }
                }
            }
            taken += 1;
        }
        self.write_sorted(taken, &mut cubes[..marked]);
    }

    fn write_sorted(&mut self, taken: u32, cubes: &mut [([i32; 3], usize, u8)]) {
        self.cracks = taken;
        cubes.sort_unstable();
        let mut chunks = 0;
        for &(chunk, index, stage) in &*cubes {
            if chunks == 0 || self.chunks[chunks - 1].chunk != chunk {
                if chunks == MORK_CRACKED_CHUNKS {
                    continue;
                }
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
    use std::collections::BTreeMap;

    use super::*;
    use crate::content::tests_support::{test_block, test_shared};
    use crate::movement::facets::{CELL_VOXELS, NODES, NODES_A_SIDE};
    use crate::world::chunk::{Blocks, air};
    use crate::world::ground::chunk_ground_from;
    use crate::world::voxel::{PLAYER_WORK, RampMode};
    use mork_test_support::thread_allocations;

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

    struct TestGround {
        chunks: BTreeMap<ChunkPos, (ChunkGround, Box<Blocks>)>,
        table: MorkBlockTable,
    }

    impl TestGround {
        fn new(table: &MorkBlockTable) -> Self {
            Self { chunks: BTreeMap::new(), table: *table }
        }

        fn add(
            &mut self,
            pos: ChunkPos,
            block: crate::world::block::MorkBlockId,
            depth: impl Fn(i32, i32, i32) -> i32,
        ) {
            let base = pos.voxel(0);
            let mut nodes = [0i16; NODES];
            for y in 0..NODES_A_SIDE {
                for z in 0..NODES_A_SIDE {
                    for x in 0..NODES_A_SIDE {
                        let wx = base.x + i32::try_from(x * CELL_VOXELS).expect("cell offset fits");
                        let wy = base.y + i32::try_from(y * CELL_VOXELS).expect("cell offset fits");
                        let wz = base.z + i32::try_from(z * CELL_VOXELS).expect("cell offset fits");
                        nodes[x + NODES_A_SIDE * (z + NODES_A_SIDE * y)] =
                            i16::try_from(depth(wx, wy, wz).clamp(i32::from(i16::MIN), i32::from(i16::MAX)))
                                .expect("clamped depth fits i16");
                    }
                }
            }
            let raw = ChunkGround::new(nodes);
            let mut blocks = air();
            for i in 0..VOLUME {
                let (lx, ly, lz) = local_xyz(i);
                if raw.filled([lx, ly, lz]) {
                    blocks[i] = Voxel::new(block, RampMode::Default).unwrap();
                }
            }
            let cg = chunk_ground_from(nodes, &blocks, &self.table);
            self.chunks.insert(pos, (cg, blocks));
        }

        fn set(&mut self, at: VoxelPos, voxel: Voxel) {
            let (cg, blocks) = self.chunks.get_mut(&at.chunk()).expect("chunk held");
            blocks[at.index()] = voxel;
            cg.set_mark(local_of(at), ground::voxel_mark(voxel, &self.table));
        }

        fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
            self.chunks.get(&at.chunk()).map(|(_, blocks)| blocks[at.index()])
        }
    }

    impl facets::Ground for TestGround {
        fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
            self.chunks.get(&at).map(|(cg, _)| cg)
        }
    }

    #[test]
    fn faceted_crack_grids_mark_owned_side_and_cross_chunk_slivers_without_bleeding_onto_walls() {
        let table = test_shared().table();
        let stone = test_block("stone");
        let brick = test_block("brick");
        let mut world = TestGround::new(&table);
        // Ridge crest at x=16.15, y=4.15: `[15, 3, 4]` is filled and owns both top sliver
        // `[15, 4, 4]` and cross-chunk `+x` side sliver `[16, 3, 4]` (while `[16, 2, 4]` below is
        // not filled, so `SLIVER_SIDES` resolves `[16, 3, 4]` to `[15, 3, 4]`).
        let depth = |x: i32, y: i32, _z: i32| (256 * (16 - x) + 40).min(256 * (4 - y) + 40);
        world.add(ChunkPos::new(0, 0, 0), stone, depth);
        world.add(ChunkPos::new(1, 0, 0), stone, depth);

        let owner = VoxelPos::new(15, 3, 4);
        let top_sliver = VoxelPos::new(15, 4, 4);
        let side_sliver = VoxelPos::new(16, 3, 4);
        assert!(world.chunks[&ChunkPos::new(0, 0, 0)].0.filled(local_of(owner)));
        assert!(world.chunks[&ChunkPos::new(0, 0, 0)].0.sliver(local_of(top_sliver)));
        assert!(world.chunks[&ChunkPos::new(1, 0, 0)].0.sliver(local_of(side_sliver)));
        assert_eq!(ground::sliver_owner(&world, top_sliver), SliverOwner::Owned(owner));
        assert_eq!(ground::sliver_owner(&world, side_sliver), SliverOwner::Owned(owner));

        // Place a wooden/brick wall in open air right next to the slope; it must not inherit ground cracks
        // and damaging the wall must not bleed cracks onto neighbouring ground slivers.
        let wall = VoxelPos::new(16, 4, 4);
        world.set(wall, Voxel::new(brick, PLAYER_WORK).unwrap());

        let mut grids = empty();
        let allocs_before = thread_allocations();
        grids.fill_faceted([crack(15, 3, 4, 2)].into_iter(), &table, &world, |p| world.voxel(p));
        let allocs_after = thread_allocations();
        assert_eq!(allocs_after, allocs_before, "fill_faceted allocates nothing");
        assert_eq!(read(&grids, owner), 2, "damaged natural block marked");
        assert_eq!(read(&grids, top_sliver), 2, "owned top sliver carries owner's crack");
        assert_eq!(read(&grids, side_sliver), 2, "owned cross-chunk side sliver carries owner's crack");
        assert_eq!(read(&grids, wall), 0, "marked wall beside slope does not inherit ground crack");

        // Damaging the sliver directly also marks its owner and sibling slivers.
        grids.fill_faceted([crack(16, 3, 4, 3)].into_iter(), &table, &world, |p| world.voxel(p));
        assert_eq!(read(&grids, side_sliver), 3);
        assert_eq!(read(&grids, owner), 3, "sliver damage marks owner");
        assert_eq!(read(&grids, top_sliver), 3, "sliver damage marks sibling sliver");

        // Damaging the wall marks only the wall (not adjacent ground or slivers).
        grids.fill_faceted([crack(16, 4, 4, 1)].into_iter(), &table, &world, |p| world.voxel(p));
        assert_eq!(read(&grids, wall), 1, "wall itself is cracked");
        assert_eq!(read(&grids, owner), 0);
        assert_eq!(read(&grids, top_sliver), 0);
        assert_eq!(read(&grids, side_sliver), 0);
    }

    /// The voxels `grids` mark.
    fn marked(grids: &[[u32; MORK_CRACK_GRID_WORDS]]) -> u32 {
        grids.iter().flatten().map(|word| ((word | word >> 1) & 0x5555_5555).count_ones()).sum()
    }
}
