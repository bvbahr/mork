//! Map-driven faceted ground: squares on demand, corner depths, voxel mark decoding, shared
//! sliver ownership, and chunk/column generation from `world::map`.
//!
//! All arithmetic here is integer-only (`D-276Z5EFVMZJ73CIW`) and every square build stays off
//! the simulation and render/API threads: [`MapSquares::with_square`] never builds synchronously,
//! returning `None` immediately when a square is cold and recording it for a worker thread.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::sync::{Arc, Mutex, RwLock};

use super::block::{AIR, MorkBlockId, MorkBlockTable};
use super::chunk::Blocks;
use super::coords::{ChunkPos, EDGE, VoxelPos, local_xyz};
use super::light::NO_TOP;
use super::map::{List, Map, SQUARE, Square};
use super::voxel::{RampMode, Voxel};
use super::worldgen::MorkWorldgen;
use crate::movement::facets::{self, ChunkGround, Mark};

/// The six neighbour offsets in sliver-owner priority order:
/// below, `-x`, `+x`, `-z`, `+z`, above (`look-study`, DESIGN.md, "The ground").
pub const SLIVER_SIDES: [[i32; 3]; 6] = [[0, -1, 0], [-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1], [0, 1, 0]];

/// Stand-in building placed by a map square (either at a place or from a lone building plot).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct House {
    /// Low corner `[x, z]` in world voxels.
    pub min: [i32; 2],
    /// Footprint `[width, depth]` in voxels.
    pub size: [i32; 2],
    /// Floor slab height `y` in world voxels (ground before the door).
    pub base: i32,
    /// Storeys above the ground floor; `0` is a plain single-room shed with no shaft.
    pub storeys: i32,
    /// Door side (`0`: `-z`, `1`: `+z`, `2`: `-x`, `3`: `+x`).
    pub door: u8,
    /// Deterministic hash for wall material and ceiling lamp selection.
    pub hash: u64,
}

impl House {
    /// Whether world column `(x, z)` lies inside this house's footprint.
    pub const fn contains_column(&self, x: i32, z: i32) -> bool {
        x >= self.min[0] && x < self.min[0] + self.size[0] && z >= self.min[1] && z < self.min[1] + self.size[1]
    }
}

/// One built map square: its fixed-size map `List` paired with its deterministic stand-in houses.
#[derive(Clone, Debug)]
pub struct BuiltSquare {
    pub list: List,
    pub houses: Vec<House>,
}

struct Pending {
    queued: BTreeSet<Square>,
    order: VecDeque<Square>,
}

struct Inner {
    map: Arc<Map>,
    seed: u64,
    ready: RwLock<BTreeMap<Square, Arc<BuiltSquare>>>,
    pending: Mutex<Pending>,
}

/// Handle to a world's map squares, pairing the resolved [`Map`] with its terrain `seed`.
///
/// Cloning is cheap (`Arc` bump). Callers that generate map terrain ask `MapSquares` for both the
/// map and the seed. [`Self::with_square`] never builds synchronously: if `sq` is cold it queues
/// `sq` for a worker thread ([`Self::take_requested`] / [`Self::build_square`]) and returns `None`
/// immediately. [`Self::warm`] alone builds synchronously, for startup/spawn before tick 0.
#[derive(Clone)]
pub struct MapSquares {
    inner: Arc<Inner>,
}

impl fmt::Debug for MapSquares {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ready = self.inner.ready.read().map_or(0, |map| map.len());
        f.debug_struct("MapSquares").field("seed", &self.inner.seed).field("ready", &ready).finish_non_exhaustive()
    }
}

impl MapSquares {
    /// Creates an empty square store holding `map` and `seed` together.
    pub fn new(map: impl Into<Arc<Map>>, seed: u64) -> Self {
        Self {
            inner: Arc::new(Inner {
                map: map.into(),
                seed,
                ready: RwLock::new(BTreeMap::new()),
                pending: Mutex::new(Pending { queued: BTreeSet::new(), order: VecDeque::new() }),
            }),
        }
    }

    /// The resolved map held for this world.
    pub fn map(&self) -> &Map {
        &self.inner.map
    }

    /// The terrain seed (welcomed or saved) paired with this map.
    pub fn seed(&self) -> u64 {
        self.inner.seed
    }

    /// The map square containing chunk `pos` (each square spans `SQUARE` voxels = 128 chunks).
    pub fn square_of(pos: ChunkPos) -> Square {
        let low = pos.voxel(0);
        Self::square_of_voxel(low.x, low.z)
    }

    /// The map square containing world voxel column `(x, z)`.
    pub fn square_of_voxel(x: i32, z: i32) -> Square {
        [i64::from(x).div_euclid(SQUARE), i64::from(z).div_euclid(SQUARE)]
    }

    /// Borrows `sq` without cloning its `List` if already built.
    ///
    /// Never builds on the caller's thread: when `sq` is absent, queues `sq` for a worker thread
    /// and returns `None` immediately.
    pub fn with_square<R>(&self, sq: Square, f: impl FnOnce(&BuiltSquare) -> R) -> Option<R> {
        let built = self.inner.ready.read().expect("squares lock").get(&sq).cloned();
        if let Some(built) = built {
            return Some(f(&built));
        }
        self.request(sq);
        None
    }

    /// Records `sq` as needed by a worker thread if it is not already ready or queued.
    pub fn request(&self, sq: Square) {
        if self.inner.ready.read().expect("squares lock").contains_key(&sq) {
            return;
        }
        let mut pending = self.inner.pending.lock().expect("pending lock");
        if pending.queued.insert(sq) {
            pending.order.push_back(sq);
        }
    }

    /// Pops one requested square for a worker thread to build via [`Self::build_square`], or
    /// `None` when the queue is empty.
    pub fn take_requested(&self) -> Option<Square> {
        let mut pending = self.inner.pending.lock().expect("pending lock");
        while let Some(sq) = pending.order.pop_front() {
            pending.queued.remove(&sq);
            if !self.inner.ready.read().expect("squares lock").contains_key(&sq) {
                return Some(sq);
            }
        }
        None
    }

    /// Builds `sq` synchronously if not yet cached. Startup/spawn before tick 0 only.
    pub fn warm(&self, sq: Square) {
        self.build_square(sq);
    }

    /// Builds `sq` on a worker thread (or startup via [`Self::warm`]) and caches the result.
    ///
    /// Commit 0 stub: caches an empty `BuiltSquare` without running `map::Builder`; A1 replaces it.
    pub fn build_square(&self, sq: Square) {
        if self.inner.ready.read().expect("squares lock").contains_key(&sq) {
            return;
        }
        let built = Arc::new(BuiltSquare { list: List::new(), houses: Vec::new() });
        self.inner.ready.write().expect("squares lock").entry(sq).or_insert(built);
    }
}

/// Decodes a 16-bit [`Voxel`] word and block `table` into its faceted-ground [`Mark`]:
/// - `RampMode::Default` and `RampMode::On(_)` leave natural ground unmarked (`None`).
/// - `RampMode::Off` with a solid block fills the voxel's cube (`Some(Mark::Whole)`).
/// - `RampMode::Off` with a non-solid block (air, ladders, non-solid lamps, etc.) clears natural
///   ground (`Some(Mark::Nothing)`) while leaving the voxel word intact for drawing and climbing.
///
/// Every place that converts stored or edited voxels into `ChunkGround` marks calls this function.
pub fn voxel_mark(voxel: Voxel, table: &MorkBlockTable) -> Option<Mark> {
    match voxel.mode() {
        RampMode::Off => Some(if table.solid(voxel.block()) { Mark::Whole } else { Mark::Nothing }),
        RampMode::Default | RampMode::On(_) => None,
    }
}

/// Builds a [`ChunkGround`] from its 125 corner depths (`nodes`) and chunk voxels (`blocks`),
/// decoding every voxel's mark through [`voxel_mark`] using `table`.
pub fn chunk_ground_from(nodes: [i16; facets::NODES], blocks: &Blocks, table: &MorkBlockTable) -> ChunkGround {
    let mut ground = ChunkGround::new(nodes);
    for (i, &voxel) in blocks.iter().enumerate() {
        if let Some(mark) = voxel_mark(voxel, table) {
            let (x, y, z) = local_xyz(i);
            ground.set_mark([x, y, z], Some(mark));
        }
    }
    ground
}

/// Result of resolving which voxel owns a natural sliver (`SLIVER_SIDES` order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliverOwner {
    /// The owner voxel: first in-world neighbour whose natural depth fills its middle, or the
    /// sliver voxel itself if every in-world neighbour is held and none is filled.
    Owned(VoxelPos),
    /// A higher-priority neighbour ahead of any filled neighbour lies in an in-world chunk that
    /// the ground view does not hold.
    Unloaded(VoxelPos),
}

/// Lightweight [`facets::Ground`] adapter over a centre chunk and its six face-adjacent neighbours
/// in `-x, +x, -y, +y, -z, +z` order (the order `Mesher::mesh_faceted` takes).
pub struct AdjacentGround<'a> {
    pub centre: ChunkPos,
    pub ground: &'a ChunkGround,
    pub adj: [Option<&'a ChunkGround>; 6],
}

impl facets::Ground for AdjacentGround<'_> {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        let [dx, dy, dz] = [at.x - self.centre.x, at.y - self.centre.y, at.z - self.centre.z];
        match [dx, dy, dz] {
            [0, 0, 0] => Some(self.ground),
            [-1, 0, 0] => self.adj[0],
            [1, 0, 0] => self.adj[1],
            [0, -1, 0] => self.adj[2],
            [0, 1, 0] => self.adj[3],
            [0, 0, -1] => self.adj[4],
            [0, 0, 1] => self.adj[5],
            _ => None,
        }
    }
}

/// Resolves which voxel owns a natural sliver at `v`: the first neighbour in [`SLIVER_SIDES`]
/// order (below, `-x`, `+x`, `-z`, `+z`, above) whose natural depth fills its middle
/// (`ChunkGround::filled`).
///
/// Used by mesh colouring, ray targeting, and dig/place rules so all three agree on sliver
/// ownership. Returns [`SliverOwner::Unloaded`] if a candidate ahead of any filled neighbour lies
/// in an in-world chunk not held by `ground`.
pub fn sliver_owner(ground: &impl facets::Ground, v: VoxelPos) -> SliverOwner {
    for [dx, dy, dz] in SLIVER_SIDES {
        let n = VoxelPos::new(v.x.wrapping_add(dx), v.y.wrapping_add(dy), v.z.wrapping_add(dz));
        let chunk_pos = n.chunk();
        if !chunk_pos.in_world() {
            continue;
        }
        let Some(chunk) = ground.chunk(chunk_pos) else {
            return SliverOwner::Unloaded(n);
        };
        let (lx, ly, lz) = local_xyz(n.index());
        if chunk.filled([lx, ly, lz]) {
            return SliverOwner::Owned(n);
        }
    }
    SliverOwner::Owned(v)
}

/// Chooses the drawn block id for a natural sliver triangle from its resolved [`SliverOwner`].
///
/// Reads the owner's sampled block when held; if the owner's chunk is unloaded or its sampled
/// block is `AIR`, falls back to `fallback_surface` (typically `worldgen.surface`) so a visible
/// sliver is never discarded merely because its own voxel sample is air.
pub fn sliver_block(
    owner: SliverOwner,
    read_block: impl FnOnce(VoxelPos) -> Option<MorkBlockId>,
    fallback_surface: MorkBlockId,
) -> MorkBlockId {
    match owner {
        SliverOwner::Owned(at) => read_block(at).filter(|&b| b != AIR).unwrap_or(fallback_surface),
        SliverOwner::Unloaded(_) => fallback_surface,
    }
}

/// Computes the 125 (`facets::NODES`) corner depths of chunk `pos` in `Q`ths of a voxel (clamped
/// to `i16`), ordered `x` fastest, then `z`, then `y`.
///
/// Commit 0 stub: returns all-zero (open) nodes; A1 implements the 5×5 `Foot` cache.
pub fn chunk_nodes(_map: &Map, _sq: &BuiltSquare, _seed: u64, _pos: ChunkPos) -> [i16; facets::NODES] {
    [0; facets::NODES]
}

/// Generates sampled chunk voxels into `out` and returns the matching [`ChunkGround`] (depths +
/// marks decoded with `table` via [`voxel_mark`]) for map square `sq` at chunk `pos`.
///
/// Commit 0 stub: clears `out` to bare air and returns open ground; A1 implements full generation.
pub fn generate_map_chunk(
    _wg: &MorkWorldgen,
    table: &MorkBlockTable,
    map: &Map,
    sq: &BuiltSquare,
    seed: u64,
    pos: ChunkPos,
    out: &mut Blocks,
) -> ChunkGround {
    out.fill(Voxel::default());
    let nodes = chunk_nodes(map, sq, seed, pos);
    chunk_ground_from(nodes, out, table)
}

/// Samples the generated block at world voxel `v` inside built square `sq`, matching
/// [`generate_map_chunk`].
///
/// Commit 0 stub: returns `AIR`; A1 implements the exact map + house sampler.
pub fn map_block_at(_wg: &MorkWorldgen, _map: &Map, _sq: &BuiltSquare, _seed: u64, _v: VoxelPos) -> MorkBlockId {
    let _ = EDGE;
    AIR
}

/// Returns the topmost generated voxel `y` in world column `(x, z)` inside built square `sq` for
/// which `opaque(block)` is true, or `NO_TOP` if none exists.
///
/// Commit 0 stub: returns `NO_TOP`; A1 implements the column scan.
pub fn map_column_top(
    _wg: &MorkWorldgen,
    _map: &Map,
    _sq: &BuiltSquare,
    _seed: u64,
    _x: i32,
    _z: i32,
    _opaque: impl Fn(MorkBlockId) -> bool,
) -> i32 {
    NO_TOP
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::tests_support::{base_blocks, base_shared};
    use crate::world::chunk::air;
    use crate::world::coords::local_index;

    #[test]
    fn voxel_mark_clears_non_solid_off_and_fills_solid_off() {
        let shared = base_shared();
        let table = base_blocks();
        let wg = shared.worldgen();
        assert_eq!(voxel_mark(Voxel::bare(wg.surface).unwrap(), &table), None);
        assert_eq!(voxel_mark(Voxel::bare(AIR).unwrap(), &table), None);
        assert_eq!(voxel_mark(Voxel::new(wg.surface, RampMode::On(3)).unwrap(), &table), None);
        assert_eq!(voxel_mark(Voxel::new(wg.slab, RampMode::Off).unwrap(), &table), Some(Mark::Whole));
        assert_eq!(voxel_mark(Voxel::new(AIR, RampMode::Off).unwrap(), &table), Some(Mark::Nothing));
        // A ladder is non-solid, so (ladder, Off) clears natural ground without filling the cube.
        assert!(!table.solid(wg.ladder));
        assert_eq!(voxel_mark(Voxel::new(wg.ladder, RampMode::Off).unwrap(), &table), Some(Mark::Nothing));

        let mut blocks = air();
        blocks[local_index(2, 3, 4)] = Voxel::new(wg.ladder, RampMode::Off).unwrap();
        blocks[local_index(5, 6, 7)] = Voxel::new(wg.slab, RampMode::Off).unwrap();
        let ground = chunk_ground_from([100; facets::NODES], &blocks, &table);
        assert_eq!(ground.mark([2, 3, 4]), Some(Mark::Nothing));
        assert_eq!(ground.mark([5, 6, 7]), Some(Mark::Whole));
        assert_eq!(ground.mark([0, 0, 0]), None);
    }

    #[test]
    fn sliver_owner_follows_priority_and_reports_unloaded_neighbour() {
        let open = ChunkGround::new([-256; facets::NODES]);
        let solid = ChunkGround::new([256; facets::NODES]);
        let centre = ChunkPos::new(0, 0, 0);
        // Voxel at bottom face (y = 0): below is in chunk (0, -1, 0).
        let v = VoxelPos::new(4, 0, 4);
        let unloaded = AdjacentGround { centre, ground: &open, adj: [None; 6] };
        assert_eq!(sliver_owner(&unloaded, v), SliverOwner::Unloaded(VoxelPos::new(4, -1, 4)));
        assert_eq!(sliver_block(sliver_owner(&unloaded, v), |_| Some(AIR), 7), 7);

        // Below is solid -> owned by below.
        let below_solid = AdjacentGround { centre, ground: &open, adj: [None, None, Some(&solid), None, None, None] };
        assert_eq!(sliver_owner(&below_solid, v), SliverOwner::Owned(VoxelPos::new(4, -1, 4)));

        // Below open, -x solid -> owned by -x.
        let vx = VoxelPos::new(0, 0, 4);
        let minus_x =
            AdjacentGround { centre, ground: &open, adj: [Some(&solid), None, Some(&open), None, None, None] };
        assert_eq!(sliver_owner(&minus_x, vx), SliverOwner::Owned(VoxelPos::new(-1, 0, 4)));
        assert_eq!(sliver_block(SliverOwner::Owned(VoxelPos::new(-1, 0, 4)), |_| Some(AIR), 9), 9);
        assert_eq!(sliver_block(SliverOwner::Owned(VoxelPos::new(-1, 0, 4)), |_| Some(3), 9), 3);
    }
}
