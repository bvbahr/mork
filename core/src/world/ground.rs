//! Map-driven faceted ground: squares on demand, corner depths, voxel mark decoding, shared
//! sliver ownership, and chunk/column generation from `world::map`.
//!
//! All arithmetic here is integer-only (`D-276Z5EFVMZJ73CIW`) and every square build stays off
//! the simulation and render/API threads: [`MapSquares::with_square`] never builds synchronously,
//! returning `None` immediately when a square is cold and recording it for a worker thread.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::sync::{Arc, Condvar, Mutex, RwLock};

use super::block::{AIR, MorkBlockId, MorkBlockTable};
use super::chunk::Blocks;
use super::coords::{ChunkPos, EDGE, MAX_Y, MIN_Y, VoxelPos, local_index, local_xyz};
use super::light::NO_TOP;
use super::map::{Builder, Foot, List, Map, OnRoad, Q, SQUARE, Square};
use super::voxel::{RampMode, Voxel};
use super::worldgen::{MorkWorldgen, mix};
use crate::movement::facets::{self, ChunkGround, Mark};

/// A lattice cell's edge in voxels and the parts of it a voxel's middle is counted in.
const CELL: i32 = facets::CELL_VOXELS as i32;
const EIGHTHS: i64 = 8;
/// A road's tread top lies within this many voxels of the road's height.
const TREAD_SPREAD: i64 = 3;
/// Widest half-width of a road tread in voxels.
const WIDEST: i64 = 7;
/// Clearance kept between a place building and a road tread's edge in voxels.
const CLEAR_OF_TREAD: i64 = 4;
/// Maximum ground height spread under a place building in voxels so its door meets the ground.
const BUILDING_RISE: i32 = 3;
/// Salt for stand-in building layout hashes (matches `look_map.rs`).
const SALT: u64 = 0x6d61_7077_616c_6b00;
/// Salt for stand-in ceiling lamps (matches `worldgen.rs`).
const SALT_LAMP: u64 = 10;
/// Axis ordering of the six cell tetrahedra (matches `movement::facets::depth`).
const FIRST: [usize; 6] = [0, 0, 2, 1, 1, 2];
const NEXT: [usize; 6] = [1, 2, 0, 0, 2, 1];

/// The material of the natural ground's skin, however steep: of every voxel that the ground's surface
/// cuts through ([`ColumnSampler::is_skin`]). The one place that chooses it.
const fn top_material(wg: &MorkWorldgen) -> MorkBlockId {
    wg.surface
}

/// Unbored ground height at integer cell-local corner `(px, pz) ∈ 0..=4`, in `Q/4`ths of a voxel,
/// bit-exact with tetrahedral interpolation of `Foot::ground`.
fn unbored_corner_g4(feet: &[Foot; 4], px: i64, pz: i64) -> i64 {
    let [g00, g10, g01, g11] = feet.map(|f| f.ground);
    if px >= pz { g00 * 4 + (g10 - g00) * px + (g11 - g10) * pz } else { g00 * 4 + (g01 - g00) * pz + (g11 - g01) * px }
}

/// Whether any tunnel bore in `feet` cuts into voxel row `y`.
fn feet_bore_cut(feet: &[Foot; 4], y: i32) -> bool {
    let (y0, y1) = (i64::from(y), i64::from(y) + 1);
    feet.iter().any(|f| f.has_bores() && (f.depth(y0) < f.ground - y0 * Q || f.depth(y1) < f.ground - y1 * Q))
}

/// One column of voxels in a 2 m cell, and where the ground's surface passes through it.
#[derive(Clone, Copy)]
struct Column {
    feet: [Foot; 4],
    /// The column within its cell.
    local: [usize; 2],
    /// Whether only the depths at its cell's corners tell where the ground is, and not the two rows below: a
    /// bore bends the ground in the rows asked about, or the cell is so sheer that its depths are cut off
    /// at what they can hold ([`clamp_depth`]).
    bent: bool,
    /// The lowest row the land leaves open at its middle, and the lowest that its surface cuts, both
    /// without the bores.
    open_from: i32,
    cut_from: i32,
}

impl Column {
    /// The column `at` a place counted from any corner of a cell, in the cell of these feet, whose ground a
    /// bore bends or not.
    fn new(feet: &[Foot; 4], at: [i32; 2], bored: bool) -> Self {
        let local = at.map(|n| n.rem_euclid(CELL) as usize);
        let [x0, z0] = local.map(|n| n as i64);
        // The lowest of the column's four corners, in `Q/4`ths of a voxel, and its middle, in `Q/8`ths.
        let corners = [[0, 0], [1, 0], [0, 1], [1, 1]].map(|[dx, dz]| unbored_corner_g4(feet, x0 + dx, z0 + dz));
        let lowest_g4 = corners.into_iter().fold(i64::MAX, i64::min);
        let ground = feet.map(|f| f.ground);
        let [g00, g10, g01, g11] = ground;
        let (fx, fz) = (2 * x0 + 1, 2 * z0 + 1);
        let centre_g8 = if x0 >= z0 {
            g00 * 8 + (g10 - g00) * fx + (g11 - g10) * fz
        } else {
            g00 * 8 + (g01 - g00) * fz + (g11 - g01) * fx
        };
        // The first row whose middle is not under the land's middle, and the first whose top is not under
        // the lowest corner.
        let ceil = |height: i64, row: i64| -(-height).div_euclid(row);
        let open_from = ceil(centre_g8 - 4 * Q, 8 * Q);
        let cut_from = (ceil(lowest_g4, 4 * Q) - 1).min(open_from - 1);
        // Up to this rise no depth in a cell that the surface passes through is more than one holds.
        let rise = ground.into_iter().fold(i64::MIN, i64::max) - ground.into_iter().fold(i64::MAX, i64::min);
        let bent = bored || rise > i64::from(i16::MAX) - i64::from(CELL) * Q;
        Self { feet: *feet, local, bent, open_from: open_from as i32, cut_from: cut_from as i32 }
    }

    /// The cell's depths round the voxel at `y`, and the voxel within the cell.
    fn within_cell(&self, y: i32) -> ([i16; 8], [usize; 3]) {
        let [lx, lz] = self.local;
        (cell_corners_from_feet(&self.feet, y.div_euclid(CELL) * CELL), [lx, y.rem_euclid(CELL) as usize, lz])
    }

    /// Whether the ground fills the voxel at `y`.
    fn filled(&self, y: i32) -> bool {
        if self.bent {
            let (corners, voxel) = self.within_cell(y);
            cell_filled(corners, voxel)
        } else {
            y < self.open_from
        }
    }

    /// Whether the ground's surface cuts the filled voxel at `y`, or lies on it. Next to a bore the
    /// surface is not the land's own: a cell with a bore under it has its whole surface drawn in.
    fn surface_cuts(&self, y: i32) -> bool {
        if self.bent {
            let (corners, voxel) = self.within_cell(y);
            !self.filled(y + 1)
                || (0..8).any(|k| {
                    let corner = [0, 1, 2].map(|axis| 2 * (voxel[axis] as i64 + (k >> axis & 1)));
                    cell_depth(corners, corner) <= 0
                })
        } else {
            y >= self.cut_from
        }
    }
}

/// Whether a block in this cell, or beside it, can own a sliver at its side though the surface does not
/// cut the block. The land must be sheer for it: the whole edge the two share is a voxel and a half
/// over the middle of the sliver's column, so the cell rises three voxels in one. Little but the walls
/// of a tunnel's mouth does. A bore bends the ground as steeply whatever the land does.
fn bares_sides(feet: &[Foot; 4], bored: bool) -> bool {
    let [g00, g10, g01, g11] = feet.map(|f| f.ground);
    bored || [g10 - g00, g11 - g10, g11 - g01, g01 - g00].iter().any(|rise| rise.abs() >= 3 * i64::from(CELL) * Q)
}

/// The sides of a column of voxels, as steps along `x` and `z`.
const SIDES: [[i32; 2]; 4] = [[-1, 0], [1, 0], [0, -1], [0, 1]];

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

    const fn overlaps_chunk(&self, low_x: i32, low_z: i32) -> bool {
        let edge = EDGE as i32;
        self.min[0] < low_x + edge
            && self.min[0] + self.size[0] > low_x
            && self.min[1] < low_z + edge
            && self.min[1] + self.size[1] > low_z
    }

    const fn roof(&self, wg: &MorkWorldgen) -> i32 {
        let storeys = if self.storeys > 1 { self.storeys } else { 1 };
        self.base + storeys * wg.shape.storey
    }

    const fn top(&self, wg: &MorkWorldgen) -> i32 {
        let roof = self.roof(wg);
        if self.storeys == 0 { roof } else { roof + wg.shape.roof_wall_rise }
    }

    fn wall(&self, wg: &MorkWorldgen) -> MorkBlockId {
        let kinds = u64::from(wg.wall_kinds.max(1));
        wg.walls[((self.hash >> 56) % kinds) as usize]
    }

    /// Block placed by this house at `v` (assumed inside its XZ footprint), or `None` where it
    /// leaves natural ground alone.
    fn block(&self, wg: &MorkWorldgen, seed: u64, v: VoxelPos) -> Option<MorkBlockId> {
        let roof = self.roof(wg);
        let top = self.top(wg);
        if v.y < self.base - wg.shape.foundation || v.y > top {
            return None;
        }
        let [min_x, min_z] = self.min;
        let [max_x, max_z] = [min_x + self.size[0], min_z + self.size[1]];
        let wall = self.wall(wg);
        let ry = v.y - self.base;

        if self.storeys == 0 {
            if ry <= 0 || v.y == roof {
                return Some(wg.slab);
            }
            let west = v.x == min_x;
            let east = v.x == max_x - 1;
            let low = v.z == min_z;
            let high = v.z == max_z - 1;
            if !(west || east || low || high) {
                return Some(AIR);
            }
            let mid = |from: i32, to: i32, at: i32| ((from + to) / 2 - 1..=(from + to) / 2).contains(&at);
            let in_door = match self.door {
                0 => low && mid(min_x, max_x, v.x),
                1 => high && mid(min_x, max_x, v.x),
                2 => west && mid(min_z, max_z, v.z),
                _ => east && mid(min_z, max_z, v.z),
            };
            return Some(if in_door && ry <= wg.shape.door_height { AIR } else { wall });
        }

        if v.y > roof {
            let in_roof_wall = v.x >= max_x - 3 && v.z >= max_z - 3 && (v.x == max_x - 1 || v.z == max_z - 1);
            return in_roof_wall.then_some(wall);
        }
        let in_hatch = (max_x - 3..max_x - 1).contains(&v.x) && (max_z - 3..max_z - 1).contains(&v.z);
        if ry > 0 && in_hatch {
            return Some(if v.z == max_z - 2 { wg.ladder } else { AIR });
        }
        let storey = wg.shape.storey;
        if ry < 0 || ry % storey == 0 {
            return Some(wg.slab);
        }
        let on_x = v.x == min_x || v.x == max_x - 1;
        let on_z = v.z == min_z || v.z == max_z - 1;
        let in_storey = ry % storey;
        if on_x || on_z {
            if on_x && on_z {
                return Some(wall);
            }
            let along = if on_x { v.z - min_z } else { v.x - min_x };
            let door_x = (min_x + max_x) / 2;
            if v.z == min_z && (1..=wg.shape.door_height).contains(&ry) && (door_x - 1..=door_x).contains(&v.x) {
                return Some(AIR);
            }
            if (3..=5).contains(&in_storey) && along % 4 != 0 && along % 4 != 3 {
                return Some(wg.window);
            }
            return Some(wall);
        }
        let centre = v.x == (min_x + max_x) / 2 && v.z == (min_z + max_z) / 2;
        if centre && in_storey == storey - 1 && mix(seed, SALT_LAMP, self.hash as i32, ry / storey, 0) & 1 == 0 {
            return Some(wg.lamp);
        }
        Some(AIR)
    }
}

/// One built map square: its fixed-size map `List` paired with its deterministic stand-in houses.
#[derive(Clone, Debug)]
pub struct BuiltSquare {
    pub list: List,
    pub houses: Vec<House>,
}

struct Pending {
    /// Squares asked for or currently building; kept until published in `ready`.
    reserved: BTreeSet<Square>,
    /// FIFO queue of requested squares not yet picked up by a worker.
    order: VecDeque<Square>,
    /// Squares actively executing `Builder::build`.
    building: BTreeSet<Square>,
}

struct Inner {
    map: Arc<Map>,
    seed: u64,
    ready: RwLock<BTreeMap<Square, Arc<BuiltSquare>>>,
    pending: Mutex<Pending>,
    built: Condvar,
}

struct BuildGuard<'a> {
    inner: &'a Inner,
    sq: Square,
    published: bool,
}

impl Drop for BuildGuard<'_> {
    fn drop(&mut self) {
        if !self.published {
            let mut pending = self.inner.pending.lock().expect("pending lock");
            pending.building.remove(&self.sq);
            pending.reserved.remove(&self.sq);
            self.inner.built.notify_all();
        }
    }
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
                pending: Mutex::new(Pending {
                    reserved: BTreeSet::new(),
                    order: VecDeque::new(),
                    building: BTreeSet::new(),
                }),
                built: Condvar::new(),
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

    /// Records `sq` as needed by a worker thread if it is not already ready, queued, or in flight.
    pub fn request(&self, sq: Square) {
        if self.inner.ready.read().expect("squares lock").contains_key(&sq) {
            return;
        }
        let mut pending = self.inner.pending.lock().expect("pending lock");
        if self.inner.ready.read().expect("squares lock").contains_key(&sq) {
            return;
        }
        if pending.reserved.insert(sq) {
            pending.order.push_back(sq);
        }
    }

    /// Pops one requested square for a worker thread to build via [`Self::build_square`], or
    /// `None` when the queue is empty.
    ///
    /// Keeps `sq` reserved until [`Self::build_square`] publishes its result so a concurrent miss
    /// does not enqueue a duplicate build for another worker.
    pub fn take_requested(&self) -> Option<Square> {
        let mut pending = self.inner.pending.lock().expect("pending lock");
        while let Some(sq) = pending.order.pop_front() {
            if self.inner.ready.read().expect("squares lock").contains_key(&sq) {
                pending.reserved.remove(&sq);
                continue;
            }
            if pending.building.contains(&sq) {
                continue;
            }
            return Some(sq);
        }
        None
    }

    /// Builds `sq` synchronously if not yet cached. Startup/spawn before tick 0 only.
    pub fn warm(&self, sq: Square) {
        self.build_square(sq);
    }

    /// Builds `sq` on a worker thread (or startup via [`Self::warm`]) and caches the result.
    ///
    /// At most one thread builds a given `sq`; concurrent builders wait for publication.
    pub fn build_square(&self, sq: Square) {
        if self.inner.ready.read().expect("squares lock").contains_key(&sq) {
            return;
        }
        {
            let mut pending = self.inner.pending.lock().expect("pending lock");
            loop {
                if self.inner.ready.read().expect("squares lock").contains_key(&sq) {
                    pending.reserved.remove(&sq);
                    return;
                }
                if !pending.building.contains(&sq) {
                    pending.building.insert(sq);
                    pending.reserved.insert(sq);
                    break;
                }
                pending = self.inner.built.wait(pending).expect("pending lock");
            }
        }
        let mut guard = BuildGuard { inner: &self.inner, sq, published: false };
        // Heap-box `Builder` (~61 KiB) and `List` (~7 KiB) so worker stacks stay small.
        let mut list = Box::new(List::new());
        let mut builder = Box::new(Builder::new());
        builder.build(&self.inner.map, self.inner.seed, sq, &mut list);
        let houses = build_houses(&self.inner.map, self.inner.seed, &list, sq);
        let built = Arc::new(BuiltSquare { list: *list, houses });
        let mut pending = self.inner.pending.lock().expect("pending lock");
        self.inner.ready.write().expect("squares lock").entry(sq).or_insert(built);
        pending.building.remove(&sq);
        pending.reserved.remove(&sq);
        guard.published = true;
        self.inner.built.notify_all();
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
/// block is `AIR`, evaluates `fallback_surface` lazily so a visible sliver is never discarded
/// merely because its own voxel sample is air.
pub fn sliver_block_or_else(
    owner: SliverOwner,
    read_block: impl FnOnce(VoxelPos) -> Option<MorkBlockId>,
    fallback_surface: impl FnOnce() -> MorkBlockId,
) -> MorkBlockId {
    match owner {
        SliverOwner::Owned(at) => read_block(at).filter(|&b| b != AIR).unwrap_or_else(fallback_surface),
        SliverOwner::Unloaded(_) => fallback_surface(),
    }
}

/// Chooses the drawn block id for a natural sliver triangle from its resolved [`SliverOwner`] with
/// an eager fallback block id.
pub fn sliver_block(
    owner: SliverOwner,
    read_block: impl FnOnce(VoxelPos) -> Option<MorkBlockId>,
    fallback_surface: MorkBlockId,
) -> MorkBlockId {
    sliver_block_or_else(owner, read_block, || fallback_surface)
}

fn clamp_depth(depth: i64) -> i16 {
    depth.clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16
}

fn tetra(within: [i64; 3]) -> usize {
    if within[0] >= within[1] {
        if within[1] >= within[2] {
            0
        } else if within[0] >= within[2] {
            1
        } else {
            2
        }
    } else if within[0] >= within[2] {
        3
    } else if within[1] >= within[2] {
        4
    } else {
        5
    }
}

/// Evaluates whether the clamped 8-corner cell `corners` fills voxel `local` (`0..4` per axis) at
/// its middle. Bit-exact with `ChunkGround::filled`.
fn cell_filled(corners: [i16; 8], local: [usize; 3]) -> bool {
    cell_depth(corners, local.map(|n| 2 * (n as i64) + 1)) > 0
}

/// The depth, times `EIGHTHS`, at the place `within` the clamped 8-corner cell `corners`, counted in
/// halves of a voxel from its low corner.
fn cell_depth(corners: [i16; 8], within: [i64; 3]) -> i64 {
    let t = tetra(within);
    let (first, next) = (FIRST[t], NEXT[t]);
    let (a, b, c) = (within[first], within[next], within[3 - first - next]);
    let n0 = i64::from(corners[0]);
    let n1 = i64::from(corners[1 << first]);
    let n2 = i64::from(corners[(1 << first) | (1 << next)]);
    let n3 = i64::from(corners[7]);
    n0 * (EIGHTHS - a) + n1 * (a - b) + n2 * (b - c) + n3 * c
}

fn cell_corners_from_feet(feet: &[Foot; 4], y_low: i32) -> [i16; 8] {
    let (y0, y1) = (i64::from(y_low), i64::from(y_low + CELL));
    [
        clamp_depth(feet[0].depth(y0)),
        clamp_depth(feet[1].depth(y0)),
        clamp_depth(feet[0].depth(y1)),
        clamp_depth(feet[1].depth(y1)),
        clamp_depth(feet[2].depth(y0)),
        clamp_depth(feet[3].depth(y0)),
        clamp_depth(feet[2].depth(y1)),
        clamp_depth(feet[3].depth(y1)),
    ]
}

/// The foot at `[x, z]`, a node of a cell of `square` or of one beside such a cell. The square's list does
/// not tell the ground past the square's border, so there it counts as level from the border on: a column
/// of such ground is open only where the surface cuts the block on this side of the border anyway.
fn foot_near(map: &Map, list: &List, seed: u64, square: Square, [x, z]: [i32; 2]) -> Foot {
    let [x, z] = [(x, square[0]), (z, square[1])]
        .map(|(at, square)| i64::from(at).clamp(square * SQUARE, (square + 1) * SQUARE));
    list.foot(map, seed, x, z)
}

/// The feet of the cell round the column `at` a place in `square` or beside it ([`foot_near`]).
fn cell_feet(map: &Map, list: &List, seed: u64, square: Square, at: [i32; 2]) -> [Foot; 4] {
    let [low_x, low_z] = at.map(|n| n.div_euclid(CELL) * CELL);
    [[0, 0], [CELL, 0], [0, CELL], [CELL, CELL]]
        .map(|[dx, dz]| foot_near(map, list, seed, square, [low_x + dx, low_z + dz]))
}

/// The feet of the cell round the column at `x`, `z`, in the list's own square.
fn column_feet(map: &Map, list: &List, seed: u64, x: i32, z: i32) -> [Foot; 4] {
    cell_feet(map, list, seed, MapSquares::square_of_voxel(x, z), [x, z])
}

fn chunk_feet(map: &Map, sq: &BuiltSquare, seed: u64, pos: ChunkPos) -> [Foot; 25] {
    let low = pos.voxel(0);
    let first = sq.list.foot(map, seed, i64::from(low.x), i64::from(low.z));
    let mut feet = [first; 25];
    for iz in 0..facets::NODES_A_SIDE {
        let nz = i64::from(low.z + (iz as i32) * CELL);
        for ix in 0..facets::NODES_A_SIDE {
            if ix == 0 && iz == 0 {
                continue;
            }
            let nx = i64::from(low.x + (ix as i32) * CELL);
            feet[ix + facets::NODES_A_SIDE * iz] = sq.list.foot(map, seed, nx, nz);
        }
    }
    feet
}

/// The feet at the nodes of a chunk's cells and of the cells beside its sides, fetched once for the whole
/// chunk, and what is known of the ground in the rows that its voxels are told by.
struct NearFeet {
    feet: [Foot; Self::A_SIDE * Self::A_SIDE],
    /// Whether a bore bends the ground at the node in those rows. Most tunnels that a foot has a bore of
    /// pass by far off or at another depth.
    bored: [bool; Self::A_SIDE * Self::A_SIDE],
    /// Whether the ground reaches over all those rows at every node.
    buried: bool,
}

impl NearFeet {
    /// The chunk's own nodes, and one past them on every side.
    const A_SIDE: usize = facets::NODES_A_SIDE + 2;

    /// Round the chunk whose lowest voxel is `low` and whose own nodes have the feet `own`, for subsoil
    /// `subsoil_depth` rows deep. `past` gives the foot at a node past the chunk's sides.
    fn around(low: VoxelPos, own: &[Foot; 25], past: impl Fn([i32; 2]) -> Foot, subsoil_depth: i32) -> Self {
        let last = Self::A_SIDE - 1;
        // A voxel's block goes by the skin over it, as far up as the subsoil goes, and that by one row more;
        // and by whether anything lies under a sliver beside it, which for the lowest row is a row less.
        let over = low.y + EDGE as i32 + subsoil_depth + 1;
        let levels = (low.y - CELL..over + CELL).step_by(CELL as usize).map(i64::from);
        let mut near = Self { feet: [own[0]; _], bored: [false; _], buried: true };
        for iz in 0..=last {
            for ix in 0..=last {
                // No cell beside a side has a node past a corner.
                let outer = [ix, iz].map(|i| i == 0 || i == last);
                if outer == [true; 2] {
                    continue;
                }
                let foot = if outer == [false; 2] {
                    own[ix - 1 + facets::NODES_A_SIDE * (iz - 1)]
                } else {
                    past([(low.x, ix), (low.z, iz)].map(|(low, i)| low + (i as i32 - 1) * CELL))
                };
                let i = ix + Self::A_SIDE * iz;
                near.feet[i] = foot;
                near.bored[i] = foot.has_bores() && levels.clone().any(|y| foot.depth(y) < foot.ground - y * Q);
                near.buried &= levels.clone().all(|y| foot.depth(y) > 0);
            }
        }
        near
    }

    /// The feet of the chunk's cell `[cx, cz]`, or of one beside it, and whether a bore bends its ground.
    fn cell(&self, [cx, cz]: [i32; 2]) -> ([Foot; 4], bool) {
        let at = (cx + 1) as usize + Self::A_SIDE * (cz + 1) as usize;
        let nodes = [at, at + 1, at + Self::A_SIDE, at + Self::A_SIDE + 1];
        (nodes.map(|i| self.feet[i]), nodes.iter().any(|&i| self.bored[i]))
    }

    /// Whether the chunk's cell `[cx, cz]`, or one at its sides, [`bares_sides`].
    fn bares_sides(&self, [cx, cz]: [i32; 2]) -> bool {
        [[0, 0], [-1, 0], [1, 0], [0, -1], [0, 1]].iter().any(|[dx, dz]| {
            let (feet, bored) = self.cell([cx + dx, cz + dz]);
            bares_sides(&feet, bored)
        })
    }

    /// The columns at the sides of the chunk's column `[x, z]`, in the order of [`SIDES`].
    fn columns_beside(&self, at: [i32; 2]) -> [Column; 4] {
        SIDES.map(|side| {
            let [x, z] = [0, 1].map(|axis| at[axis] + side[axis]);
            let (feet, bored) = self.cell([x, z].map(|n| n.div_euclid(CELL)));
            Column::new(&feet, [x, z], bored)
        })
    }
}

fn nodes_from_feet(feet: &[Foot; 25], low_y: i32) -> [i16; facets::NODES] {
    let mut nodes = [0i16; facets::NODES];
    for iy in 0..facets::NODES_A_SIDE {
        let ny = i64::from(low_y + (iy as i32) * CELL);
        let plane = iy * facets::NODES_A_SIDE * facets::NODES_A_SIDE;
        for (i, foot) in feet.iter().enumerate() {
            nodes[plane + i] = clamp_depth(foot.depth(ny));
        }
    }
    nodes
}

fn above_cell_corners(nodes: &[i16; facets::NODES], above: &[i16; 25], cx: usize, cz: usize) -> [i16; 8] {
    let base = 4 * facets::NODES_A_SIDE * facets::NODES_A_SIDE;
    let i00 = cx + facets::NODES_A_SIDE * cz;
    let i10 = i00 + 1;
    let i01 = i00 + facets::NODES_A_SIDE;
    let i11 = i01 + 1;
    [
        nodes[base + i00],
        nodes[base + i10],
        above[i00],
        above[i10],
        nodes[base + i01],
        nodes[base + i11],
        above[i01],
        above[i11],
    ]
}

#[derive(Clone, Copy)]
enum TreadCache {
    Unchecked,
    Checked(Option<OnRoad>),
}

impl TreadCache {
    fn resolve(&mut self, list: &List, map: &Map, x: i32, z: i32) -> Option<OnRoad> {
        match *self {
            Self::Unchecked => {
                let road = list.tread(map, i64::from(x), i64::from(z));
                *self = Self::Checked(road);
                road
            }
            Self::Checked(road) => road,
        }
    }
}

struct ColumnSampler<'a> {
    wg: &'a MorkWorldgen,
    map: &'a Map,
    sq: &'a BuiltSquare,
    seed: u64,
    x: i32,
    z: i32,
    column: Column,
    /// The columns at its [`SIDES`], once a voxel asks for them.
    beside: Option<[Column; 4]>,
    /// Whether its cell or one at its sides may be one that [`bares_sides`]. Where none is, the columns
    /// beside have no say in what the skin is.
    may_bare_sides: bool,
    /// The row asked last, and how many rows it lies under the skin.
    last: Option<(i32, i32)>,
    tread: TreadCache,
}

impl<'a> ColumnSampler<'a> {
    fn new(
        wg: &'a MorkWorldgen,
        map: &'a Map,
        sq: &'a BuiltSquare,
        seed: u64,
        [x, z]: [i32; 2],
        column: Column,
    ) -> Self {
        Self {
            wg,
            map,
            sq,
            seed,
            x,
            z,
            column,
            beside: None,
            may_bare_sides: true,
            last: None,
            tread: TreadCache::Unchecked,
        }
    }

    /// Of the column `at` a place in the world, for a voxel or a few that are asked for alone.
    fn alone(wg: &'a MorkWorldgen, map: &'a Map, sq: &'a BuiltSquare, seed: u64, at: [i32; 2]) -> Self {
        let feet = column_feet(map, &sq.list, seed, at[0], at[1]);
        let bored = feet.iter().any(|foot| foot.has_bores());
        Self::new(wg, map, sq, seed, at, Column::new(&feet, at, bored))
    }

    fn is_bore_cut(&self, y: i32) -> bool {
        self.column.bent && feet_bore_cut(&self.column.feet, y)
    }

    fn columns_beside(&mut self) -> &[Column; 4] {
        let (map, list, seed, at) = (self.map, &self.sq.list, self.seed, [self.x, self.z]);
        self.beside.get_or_insert_with(|| {
            let square = MapSquares::square_of_voxel(at[0], at[1]);
            SIDES.map(|side| {
                let beside = [0, 1].map(|axis| at[axis] + side[axis]);
                let feet = cell_feet(map, list, seed, square, beside);
                Column::new(&feet, beside, feet.iter().any(|foot| foot.has_bores()))
            })
        })
    }

    /// Whether the filled voxel at `y` is of the ground's skin: the surface cuts the voxel itself, or a
    /// sliver beside it, which shows the voxel's block when no block lies under it ([`sliver_owner`]).
    fn is_skin(&mut self, y: i32) -> bool {
        self.column.surface_cuts(y)
            || (self.may_bare_sides
                && self.columns_beside().iter().any(|column| !column.filled(y) && !column.filled(y - 1)))
    }

    /// How many rows the filled voxel at `y` lies under the ground's skin, 0 in it, or any number past the
    /// subsoil's depth for one under that. Counted from the skin itself, which on sheer ground reaches far
    /// below the column's middle; round a bore it has gaps, so every row on the way up is asked. A caller
    /// that goes down a column row by row has each asked once.
    fn rows_under_skin(&mut self, y: i32) -> i32 {
        let deepest = self.wg.shape.subsoil_depth + 1;
        let under = if self.is_skin(y) {
            0
        } else if let Some((_, under)) = self.last.filter(|&(row, _)| row == y + 1) {
            under + 1
        } else {
            (1..deepest).find(|up| self.is_skin(y + up)).unwrap_or(deepest)
        };
        self.last = Some((y, under));
        under
    }

    fn natural_block(&mut self, y: i32, open: bool) -> MorkBlockId {
        if open
            && let Some(road) = self.tread.resolve(&self.sq.list, self.map, self.x, self.z)
            && ((i64::from(y) + 1) * Q - road.height).abs() <= TREAD_SPREAD * Q
        {
            return self.map.roads[road.kind].surface;
        }
        if self.is_bore_cut(y) {
            return self.wg.rock;
        }
        match self.rows_under_skin(y) {
            0 => top_material(self.wg),
            under if under <= self.wg.shape.subsoil_depth => self.wg.subsoil,
            _ => self.wg.rock,
        }
    }

    fn sample(&mut self, house: Option<&House>, y: i32) -> Voxel {
        let v = VoxelPos::new(self.x, y, self.z);
        if let Some(block) = house.and_then(|h| h.block(self.wg, self.seed, v)) {
            return Voxel::new(block, RampMode::Off).expect("house block fits in voxel word");
        }
        if !self.column.filled(y) {
            return Voxel::default();
        }
        let block = self.natural_block(y, !self.column.filled(y + 1));
        Voxel::bare(block).expect("worldgen block fits in voxel word")
    }
}

/// Deterministic stand-in houses for one built map square: place houses (classified by level
/// radius) followed by lone-building sheds.
fn build_houses(map: &Map, seed: u64, list: &List, of: Square) -> Vec<House> {
    let mut houses = Vec::new();
    let mut feet_cache: BTreeMap<(i32, i32), Foot> = BTreeMap::new();
    let sq_min = [of[0] * SQUARE, of[1] * SQUARE];
    let sq_max = [sq_min[0] + SQUARE, sq_min[1] + SQUARE];

    if let Some(place) = list.own_place().filter(|place| !place.crossroads) {
        let centre = [place.at[0] as i32, place.at[1] as i32];
        let radius = place.level_radius as i32;
        let draw = |k: i32, salt: u64| mix(seed, SALT + salt, of[0] as i32, k, of[1] as i32);
        let mut plots = Plots { map, seed, list, centre, radius, sq_min, sq_max, feet_cache: &mut feet_cache };
        if place.level_radius >= 180 {
            plots.fill(&mut houses, 36, usize::MAX, |k, out| {
                let h = draw(k, 1);
                let tall = if out < radius / 3 { 4 } else { 2 };
                let size = [14 + (h % 12) as i32, 14 + ((h >> 8) & 0xff) as i32 % 12];
                (size, tall + (h >> 16) as i32 % 4, h)
            });
        } else if place.level_radius >= 80 {
            plots.fill(&mut houses, 36, 11, |k, _| {
                let h = draw(k, 2);
                let size = [12 + (h % 7) as i32, 12 + ((h >> 8) & 0xff) as i32 % 5];
                (size, 1 + (h >> 16) as i32 % 2, h)
            });
        } else if place.level_radius >= 24 {
            plots.fill(&mut houses, 24, 2, |k, _| (if k == 0 { [18, 16] } else { [10, 14] }, 0, draw(k, 3)));
            if let Some(house) = houses.first_mut() {
                house.storeys = 2;
            }
        }
    }

    for (k, lone) in list.lone_buildings(map).enumerate() {
        let min = [lone.at[0] as i32, lone.at[1] as i32];
        let size = [lone.sides[0] as i32, lone.sides[1] as i32];
        let before = [lone.before[0] as i32, lone.before[1] as i32];
        let base = cached_ground_top(&mut feet_cache, map, list, seed, before[0], before[1]);
        houses.push(House {
            min,
            size,
            base,
            storeys: 0,
            door: lone.door,
            hash: mix(seed, SALT + 4, of[0] as i32, k as i32, of[1] as i32),
        });
    }
    houses
}

fn cached_foot(cache: &mut BTreeMap<(i32, i32), Foot>, map: &Map, list: &List, seed: u64, x: i32, z: i32) -> Foot {
    *cache.entry((x, z)).or_insert_with(|| list.foot(map, seed, i64::from(x), i64::from(z)))
}

fn cached_ground_top(cache: &mut BTreeMap<(i32, i32), Foot>, map: &Map, list: &List, seed: u64, x: i32, z: i32) -> i32 {
    let low_x = x.div_euclid(CELL) * CELL;
    let low_z = z.div_euclid(CELL) * CELL;
    let feet = [(0, 0), (CELL, 0), (0, CELL), (CELL, CELL)]
        .map(|(dx, dz)| cached_foot(cache, map, list, seed, low_x + dx, low_z + dz));
    let lx = x.rem_euclid(CELL) as usize;
    let lz = z.rem_euclid(CELL) as usize;
    let most = feet.iter().map(|f| f.ground).max().unwrap_or(0);
    let mut y = (most.div_euclid(Q) as i32 + 1).min(MAX_Y - 1);
    while y > MIN_Y {
        let y_low = y.div_euclid(CELL) * CELL;
        let ly = y.rem_euclid(CELL) as usize;
        if cell_filled(cell_corners_from_feet(&feet, y_low), [lx, ly, lz]) {
            break;
        }
        y -= 1;
    }
    y
}

struct Plots<'a> {
    map: &'a Map,
    seed: u64,
    list: &'a List,
    centre: [i32; 2],
    radius: i32,
    sq_min: [i64; 2],
    sq_max: [i64; 2],
    feet_cache: &'a mut BTreeMap<(i32, i32), Foot>,
}

impl Plots<'_> {
    fn fill(
        &mut self,
        houses: &mut Vec<House>,
        step: i32,
        most: usize,
        what: impl Fn(i32, i32) -> ([i32; 2], i32, u64),
    ) {
        let reach = self.radius / step + 1;
        let mut plots: Vec<[i32; 2]> = (-reach..=reach).flat_map(|z| (-reach..=reach).map(move |x| [x, z])).collect();
        plots.sort_by_key(|&[x, z]| (x * x + z * z, x, z));
        for [px, pz] in plots {
            if houses.len() >= most {
                return;
            }
            let (size, storeys, hash) = what(houses.len() as i32, (px.abs() + pz.abs()) * step);
            for nudge in 0..5 {
                let [jx, jz] = [(hash >> (20 + 4 * nudge)) as i32 & 7, (hash >> (24 + 4 * nudge)) as i32 & 7];
                let min = [
                    self.centre[0] + px * step - size[0] / 2 + jx - 4 + [0, 8, -8, 0, 0][nudge],
                    self.centre[1] + pz * step - size[1] / 2 + jz - 4 + [0, 0, 0, 8, -8][nudge],
                ];
                if let Some(base) = self.room(houses, min, size) {
                    houses.push(House { min, size, base, storeys, door: 0, hash });
                    break;
                }
            }
        }
    }

    fn room(&mut self, houses: &[House], [x0, z0]: [i32; 2], [w, d]: [i32; 2]) -> Option<i32> {
        if i64::from(x0) < self.sq_min[0]
            || i64::from(x0 + w) >= self.sq_max[0]
            || i64::from(z0 - 3) < self.sq_min[1]
            || i64::from(z0 + d) >= self.sq_max[1]
        {
            return None;
        }
        let [cx, cz] = self.centre;
        let far = |x: i32, z: i32| {
            let (dx, dz) = (i64::from(x - cx), i64::from(z - cz));
            dx * dx + dz * dz > i64::from(self.radius) * i64::from(self.radius)
        };
        if far(x0, z0) || far(x0 + w, z0) || far(x0, z0 + d) || far(x0 + w, z0 + d) {
            return None;
        }
        let meets = |h: &House| {
            x0 < h.min[0] + h.size[0] + 4
                && h.min[0] < x0 + w + 4
                && z0 < h.min[1] + h.size[1] + 4
                && h.min[1] < z0 + d + 4
        };
        if houses.iter().any(meets) {
            return None;
        }
        let on_road = |x: i32, z: i32| {
            self.list
                .nearest_road(i64::from(x), i64::from(z), WIDEST + CLEAR_OF_TREAD)
                .is_some_and(|near| near.away < (self.map.roads[near.kind].half_width + CLEAR_OF_TREAD) * Q)
        };
        let spread = |from: i32, len: i32| (0..len).step_by(3).chain([len - 1]).map(move |i| from + i);
        if spread(x0, w).any(|x| spread(z0 - 3, d + 3).any(|z| on_road(x, z))) {
            return None;
        }
        let base = cached_ground_top(self.feet_cache, self.map, self.list, self.seed, x0 + w / 2, z0 - 2);
        for x in spread(x0, w).step_by(2) {
            for z in spread(z0 - 2, d + 2).step_by(2) {
                let top = cached_ground_top(self.feet_cache, self.map, self.list, self.seed, x, z);
                if (top - base).abs() > BUILDING_RISE {
                    return None;
                }
            }
        }
        Some(base)
    }
}

/// Computes the 125 (`facets::NODES`) corner depths of chunk `pos` in `Q`ths of a voxel (clamped
/// to `i16`), ordered `x` fastest, then `z`, then `y`.
pub fn chunk_nodes(map: &Map, sq: &BuiltSquare, seed: u64, pos: ChunkPos) -> [i16; facets::NODES] {
    let feet = chunk_feet(map, sq, seed, pos);
    nodes_from_feet(&feet, pos.voxel(0).y)
}

struct ChunkHouses {
    indices: [usize; 16],
    len: usize,
    overflow: bool,
}

impl ChunkHouses {
    fn collect(houses: &[House], low_x: i32, low_z: i32) -> Self {
        let mut out = Self { indices: [0; 16], len: 0, overflow: false };
        for (idx, house) in houses.iter().enumerate() {
            if house.overlaps_chunk(low_x, low_z) {
                if out.len < out.indices.len() {
                    out.indices[out.len] = idx;
                    out.len += 1;
                } else {
                    out.overflow = true;
                }
            }
        }
        out
    }

    fn at<'a>(&self, houses: &'a [House], x: i32, z: i32) -> Option<&'a House> {
        if self.len == 0 {
            None
        } else if self.overflow {
            houses.iter().find(|h| h.contains_column(x, z))
        } else {
            self.indices[..self.len].iter().map(|&idx| &houses[idx]).find(|h| h.contains_column(x, z))
        }
    }
}

struct ChunkFill<'a> {
    table: &'a MorkBlockTable,
    low_y: i32,
    ground: &'a mut ChunkGround,
    out: &'a mut Blocks,
}

impl ChunkFill<'_> {
    fn fill_column(
        &mut self,
        sampler: &mut ColumnSampler<'_>,
        house: Option<&House>,
        cell_xz: [usize; 2],
        local_xz: [usize; 2],
        top_corners: [i16; 8],
    ) {
        let [cx, cz] = cell_xz;
        let [lx, lz] = local_xz;
        let x = cx * facets::CELL_VOXELS + lx;
        let z = cz * facets::CELL_VOXELS + lz;
        let open_cells = self.ground.open_cells();
        let solid_cells = self.ground.solid_cells();

        // From the top down, as the sampler wants it.
        for cy in (0..facets::CHUNK_CELLS).rev() {
            let cell_idx = cx + facets::CHUNK_CELLS * (cz + facets::CHUNK_CELLS * cy);
            let is_open = (open_cells >> cell_idx) & 1 != 0;
            let is_solid = (solid_cells >> cell_idx) & 1 != 0;
            let corners = if is_open || is_solid { [0; 8] } else { self.ground.cell_depths(cell_idx) };

            for ly in (0..facets::CELL_VOXELS).rev() {
                let y = cy * facets::CELL_VOXELS + ly;
                let wy = self.low_y + y as i32;
                let idx = local_index(x, y, z);

                if let Some(block) =
                    house.and_then(|h| h.block(sampler.wg, sampler.seed, VoxelPos::new(sampler.x, wy, sampler.z)))
                {
                    let voxel = Voxel::new(block, RampMode::Off).expect("house block fits in voxel word");
                    self.out[idx] = voxel;
                    if let Some(mark) = voxel_mark(voxel, self.table) {
                        self.ground.set_mark([x, y, z], Some(mark));
                    }
                    continue;
                }

                let filled = if is_open {
                    false
                } else if is_solid {
                    true
                } else {
                    cell_filled(corners, [lx, ly, lz])
                };
                if !filled {
                    self.out[idx] = Voxel::default();
                    continue;
                }

                let above_filled = if ly < facets::CELL_VOXELS - 1 {
                    if is_open {
                        false
                    } else if is_solid {
                        true
                    } else {
                        cell_filled(corners, [lx, ly + 1, lz])
                    }
                } else if cy < facets::CHUNK_CELLS - 1 {
                    let next_cell = cx + facets::CHUNK_CELLS * (cz + facets::CHUNK_CELLS * (cy + 1));
                    if (open_cells >> next_cell) & 1 != 0 {
                        false
                    } else if (solid_cells >> next_cell) & 1 != 0 {
                        true
                    } else {
                        cell_filled(self.ground.cell_depths(next_cell), [lx, 0, lz])
                    }
                } else {
                    cell_filled(top_corners, [lx, 0, lz])
                };

                let block = sampler.natural_block(wy, !above_filled);
                self.out[idx] = Voxel::bare(block).expect("worldgen block fits in voxel word");
            }
        }
    }
}

/// Generates sampled chunk voxels into `out` and returns the matching [`ChunkGround`] (depths +
/// marks decoded with `table` via [`voxel_mark`]) for map square `sq` at chunk `pos`.
pub fn generate_map_chunk(
    wg: &MorkWorldgen,
    table: &MorkBlockTable,
    map: &Map,
    sq: &BuiltSquare,
    seed: u64,
    pos: ChunkPos,
    out: &mut Blocks,
) -> ChunkGround {
    let low = pos.voxel(0);
    let feet = chunk_feet(map, sq, seed, pos);
    let nodes = nodes_from_feet(&feet, low.y);
    let mut ground = ChunkGround::new(nodes);
    let houses = ChunkHouses::collect(&sq.houses, low.x, low.z);

    if houses.len == 0 && ground.open_cells() == u64::MAX {
        out.fill(Voxel::default());
        return ground;
    }

    let past = |node| foot_near(map, &sq.list, seed, MapSquares::square_of(pos), node);
    let near = NearFeet::around(low, &feet, past, wg.shape.subsoil_depth);
    if houses.len == 0 && near.buried {
        out.fill(Voxel::bare(wg.rock).expect("rock block fits in voxel word"));
        return ground;
    }

    let above_y = i64::from(low.y + (facets::NODES_A_SIDE as i32) * CELL);
    let mut above_nodes = [0i16; 25];
    for (i, foot) in feet.iter().enumerate() {
        above_nodes[i] = clamp_depth(foot.depth(above_y));
    }

    let mut fill = ChunkFill { table, low_y: low.y, ground: &mut ground, out };
    for cz in 0..facets::CHUNK_CELLS {
        for cx in 0..facets::CHUNK_CELLS {
            let cell = [cx, cz].map(|c| c as i32);
            let (c_feet, bored) = near.cell(cell);
            let bares_sides = near.bares_sides(cell);
            let top_corners = above_cell_corners(&nodes, &above_nodes, cx, cz);

            for lz in 0..facets::CELL_VOXELS {
                let wz = low.z + (cz * facets::CELL_VOXELS + lz) as i32;
                for lx in 0..facets::CELL_VOXELS {
                    let wx = low.x + (cx * facets::CELL_VOXELS + lx) as i32;
                    let house = houses.at(&sq.houses, wx, wz);
                    let column = Column::new(&c_feet, [lx, lz].map(|n| n as i32), bored);
                    let mut sampler = ColumnSampler::new(wg, map, sq, seed, [wx, wz], column);
                    sampler.may_bare_sides = bares_sides;
                    if bares_sides {
                        sampler.beside = Some(near.columns_beside([wx - low.x, wz - low.z]));
                    }
                    fill.fill_column(&mut sampler, house, [cx, cz], [lx, lz], top_corners);
                }
            }
        }
    }
    ground
}

/// What the generated ground's skin is of at voxel `v`: a road's tread, the rock round a tunnel, else
/// the top material. `mesh_faceted` asks it only for a sliver that no block owns, or air, or none in a
/// chunk held.
pub fn cell_surface_block(wg: &MorkWorldgen, map: &Map, sq: &BuiltSquare, seed: u64, v: VoxelPos) -> MorkBlockId {
    if let Some(road) = sq.list.tread(map, i64::from(v.x), i64::from(v.z))
        && ((i64::from(v.y) + 1) * Q - road.height).abs() <= TREAD_SPREAD * Q
    {
        return map.roads[road.kind].surface;
    }
    if sq.list.cell_near_bore(i64::from(v.x), i64::from(v.z)) {
        let feet = column_feet(map, &sq.list, seed, v.x, v.z);
        if feet_bore_cut(&feet, v.y) {
            return wg.rock;
        }
    }
    top_material(wg)
}

/// Samples the generated [`Voxel`] (block and ramp mode) at world voxel `v` inside built square
/// `sq`, matching [`generate_map_chunk`].
pub(crate) fn map_voxel_at(wg: &MorkWorldgen, map: &Map, sq: &BuiltSquare, seed: u64, v: VoxelPos) -> Voxel {
    let house = sq.houses.iter().find(|h| h.contains_column(v.x, v.z));
    if let Some(block) = house.and_then(|h| h.block(wg, seed, v)) {
        return Voxel::new(block, RampMode::Off).expect("house block fits in voxel word");
    }
    ColumnSampler::alone(wg, map, sq, seed, [v.x, v.z]).sample(None, v.y)
}

/// Samples the generated block at world voxel `v` inside built square `sq`, matching
/// [`generate_map_chunk`].
pub fn map_block_at(wg: &MorkWorldgen, map: &Map, sq: &BuiltSquare, seed: u64, v: VoxelPos) -> MorkBlockId {
    map_voxel_at(wg, map, sq, seed, v).block()
}

/// Returns the topmost generated voxel `y` in world column `(x, z)` inside built square `sq` for
/// which `opaque(block)` is true, or `NO_TOP` if none exists.
pub fn map_column_top(
    wg: &MorkWorldgen,
    map: &Map,
    sq: &BuiltSquare,
    seed: u64,
    x: i32,
    z: i32,
    opaque: impl Fn(MorkBlockId) -> bool,
) -> i32 {
    let house = sq.houses.iter().find(|h| h.contains_column(x, z));
    let mut sampler = ColumnSampler::alone(wg, map, sq, seed, [x, z]);
    let most = sampler.column.feet.iter().map(|f| f.ground).max().unwrap_or(0);
    let over_y = most.div_euclid(Q) as i32 + 1;
    let start_y = over_y.max(house.map_or(MIN_Y - 1, |h| h.top(wg))).min(MAX_Y - 1);
    for y in (MIN_Y..=start_y).rev() {
        if opaque(sampler.sample(house, y).block()) {
            return y;
        }
    }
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

    const TEST_SEED: u64 = 1_618_033_988_749;

    fn base_squares() -> (MorkWorldgen, MorkBlockTable, MapSquares) {
        let shared = base_shared();
        let mut wg = shared.worldgen();
        wg.faceted = 1;
        let table = base_blocks();
        let map = shared.map().expect("base content has a map");
        (wg, table, MapSquares::new(map, TEST_SEED))
    }

    #[test]
    fn chunk_nodes_matches_foot_depth_across_chunk_and_square_borders() {
        let (_, _, squares) = base_squares();
        squares.warm([0, 0]);
        squares.warm([-1, 0]);
        let map = squares.map();

        let origin = ChunkPos::new(0, 0, 0);
        let origin_nodes = squares.with_square([0, 0], |sq| {
            let nodes = chunk_nodes(map, sq, TEST_SEED, origin);
            let low = origin.voxel(0);
            let mut non_zero = false;
            for iy in 0..facets::NODES_A_SIDE {
                for iz in 0..facets::NODES_A_SIDE {
                    for ix in 0..facets::NODES_A_SIDE {
                        let nx = i64::from(low.x + (ix * facets::CELL_VOXELS) as i32);
                        let ny = i64::from(low.y + (iy * facets::CELL_VOXELS) as i32);
                        let nz = i64::from(low.z + (iz * facets::CELL_VOXELS) as i32);
                        let expected =
                            sq.list
                                .foot(map, TEST_SEED, nx, nz)
                                .depth(ny)
                                .clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16;
                        let idx = ix + facets::NODES_A_SIDE * (iz + facets::NODES_A_SIDE * iy);
                        assert_eq!(nodes[idx], expected, "node ({ix},{iy},{iz})");
                        non_zero |= nodes[idx] != 0;
                    }
                }
            }
            assert!(non_zero, "origin chunk nodes should reflect real ground depths");
            nodes
        });
        let origin_nodes = origin_nodes.expect("square [0, 0] is warm");

        // Intra-square +x, +y, +z chunk borders match bit-for-bit.
        squares.with_square([0, 0], |sq| {
            let plus_x = chunk_nodes(map, sq, TEST_SEED, ChunkPos::new(1, 0, 0));
            let plus_y = chunk_nodes(map, sq, TEST_SEED, ChunkPos::new(0, 1, 0));
            let plus_z = chunk_nodes(map, sq, TEST_SEED, ChunkPos::new(0, 0, 1));
            let n = facets::NODES_A_SIDE;
            for a in 0..n {
                for b in 0..n {
                    assert_eq!(origin_nodes[(n - 1) + n * (a + n * b)], plus_x[n * (a + n * b)]);
                    assert_eq!(origin_nodes[a + n * (b + n * (n - 1))], plus_y[a + n * b]);
                    assert_eq!(origin_nodes[a + n * ((n - 1) + n * b)], plus_z[a + n * (n * b)]);
                }
            }
        });

        // Cross-square x = 0 border between chunk (-1, 0, 0) in [-1, 0] and (0, 0, 0) in [0, 0].
        let minus_x = squares
            .with_square([-1, 0], |sq| chunk_nodes(map, sq, TEST_SEED, ChunkPos::new(-1, 0, 0)))
            .expect("square [-1, 0] is warm");
        let n = facets::NODES_A_SIDE;
        for iy in 0..n {
            for iz in 0..n {
                assert_eq!(
                    minus_x[(n - 1) + n * (iz + n * iy)],
                    origin_nodes[n * (iz + n * iy)],
                    "cross-square x=0 plane at ({iy},{iz})"
                );
            }
        }
    }

    #[test]
    fn tunnel_bore_is_open_and_house_interior_and_ladder_decode_to_nothing() {
        let (wg, table, squares) = base_squares();
        let map = squares.map();

        // Square [-1, 2] holds a road tunnel ~40-70 m ahead of (-477, 4204) along heading 46 deg.
        let tunnel_sq = MapSquares::square_of_voxel(-477, 4204);
        squares.warm(tunnel_sq);
        let bore_found = squares
            .with_square(tunnel_sq, |sq| {
                for step in (76..=156).step_by(4) {
                    let (cx, cz) = (-477 + step * 72 / 100, 4204 + step * 69 / 100);
                    for off in [-4, 0, 4] {
                        let (x, z) = (cx + off, cz - off);
                        let foot = sq.list.foot(map, TEST_SEED, i64::from(x), i64::from(z));
                        let surf = foot.ground.div_euclid(Q) as i32;
                        // A tunnel bore cuts well below `foot.ground`: check `Foot::depth` first.
                        let Some(bore_y) = ((surf - 40)..(surf - 4)).find(|&y| foot.depth(i64::from(y)) <= 0) else {
                            continue;
                        };
                        let v = VoxelPos::new(x, bore_y, z);
                        let mut blocks = air();
                        let ground = generate_map_chunk(&wg, &table, map, sq, TEST_SEED, v.chunk(), &mut blocks);
                        let (lx, ly, lz) = local_xyz(v.index());
                        let roof_solid = map_block_at(&wg, map, sq, TEST_SEED, VoxelPos::new(x, surf - 2, z)) != AIR;
                        let floor_solid = (1..=14)
                            .any(|d| map_block_at(&wg, map, sq, TEST_SEED, VoxelPos::new(x, bore_y - d, z)) != AIR);
                        if !ground.filled([lx, ly, lz])
                            && ground.mark([lx, ly, lz]).is_none()
                            && blocks[v.index()] == Voxel::default()
                            && roof_solid
                            && floor_solid
                        {
                            return true;
                        }
                    }
                }
                false
            })
            .expect("tunnel square is warm");
        assert!(bore_found, "expected an open tunnel bore with natural floor and rock roof");

        // Square [-1, 0] holds a village with multi-storey stand-in houses (ladder shafts).
        let village_sq = MapSquares::square_of_voxel(-692, 316);
        squares.warm(village_sq);
        squares
            .with_square(village_sq, |sq| {
                let house = sq
                    .houses
                    .iter()
                    .find(|h| h.storeys > 0)
                    .expect("village square should contain a multi-storey stand-in house");
                let slab_v = VoxelPos::new(house.min[0] + 2, house.base, house.min[1] + 2);
                let interior_v = VoxelPos::new(house.min[0] + 2, house.base + 1, house.min[1] + 2);
                let ladder_v =
                    VoxelPos::new(house.min[0] + house.size[0] - 2, house.base + 1, house.min[1] + house.size[1] - 2);
                for (v, expected_block, expected_mark) in [
                    (slab_v, wg.slab, Some(Mark::Whole)),
                    (interior_v, AIR, Some(Mark::Nothing)),
                    (ladder_v, wg.ladder, Some(Mark::Nothing)),
                ] {
                    let mut blocks = air();
                    let ground = generate_map_chunk(&wg, &table, map, sq, TEST_SEED, v.chunk(), &mut blocks);
                    let (lx, ly, lz) = local_xyz(v.index());
                    assert_eq!(blocks[v.index()], Voxel::new(expected_block, RampMode::Off).unwrap(), "at {v:?}");
                    assert_eq!(ground.mark([lx, ly, lz]), expected_mark, "mark at {v:?}");
                }
            })
            .expect("village square is warm");
    }

    #[test]
    fn map_squares_dedupes_until_published_and_chunk_matches_samplers() {
        use crate::world::sky::SkyStore;
        use crate::world::store::ChunkStore;
        use crate::world::worldgen::PointReader;

        let (wg, table, squares) = base_squares();
        let sq = MapSquares::square_of_voxel(-692, 316);

        // Cold miss queues once, never builds synchronously, and stays reserved until publication.
        assert!(squares.with_square(sq, |_| ()).is_none());
        assert!(squares.with_square(sq, |_| ()).is_none());
        assert_eq!(squares.take_requested(), Some(sq));
        assert_eq!(squares.take_requested(), None);
        assert!(squares.with_square(sq, |_| ()).is_none(), "still not published");
        assert_eq!(squares.take_requested(), None, "still reserved while in flight; no duplicate dispatch");

        // Publish on worker path.
        squares.build_square(sq);
        let map = squares.map();

        // PointReader::try_block returns None on a cold square without building it.
        let mut reader = PointReader::with_squares(wg, squares.clone());
        let cold_v = VoxelPos::new(2500, 10, 2500);
        let cold_sq = MapSquares::square_of_voxel(cold_v.x, cold_v.z);
        assert_eq!(reader.try_block(cold_v), None);
        assert_eq!(squares.take_requested(), Some(cold_sq));

        // Pick a surface chunk containing a house or road in `sq` and verify full agreement.
        let store = ChunkStore::with_squares(TEST_SEED, wg, table.kinds, 8, Some(squares.clone()));
        let mut sky = SkyStore::new(TEST_SEED, wg, table, 8);
        let mut store_mut = ChunkStore::with_squares(TEST_SEED, wg, table.kinds, 8, Some(squares.clone()));

        squares
            .with_square(sq, |built| {
                let sample_col = built.houses.first().map_or((-692, 316), |h| (h.min[0] + 1, h.min[1] + 1));
                let top_y = map_column_top(&wg, map, built, TEST_SEED, sample_col.0, sample_col.1, |b| table.opaque(b));
                assert_ne!(top_y, NO_TOP, "sampled column should have opaque ground or house");
                let pos = VoxelPos::new(sample_col.0, top_y, sample_col.1).chunk();
                let mut blocks = air();
                let ground = generate_map_chunk(&wg, &table, map, built, TEST_SEED, pos, &mut blocks);
                let low = pos.voxel(0);
                for (idx, &vox) in blocks.iter().enumerate() {
                    let (lx, ly, lz) = local_xyz(idx);
                    let v = VoxelPos::new(low.x + lx as i32, low.y + ly as i32, low.z + lz as i32);
                    assert_eq!(map_block_at(&wg, map, built, TEST_SEED, v), vox.block(), "map_block_at at {v:?}");
                    assert_eq!(store.voxel(v), vox, "ChunkStore::voxel at {v:?}");
                    assert_eq!(reader.try_block(v), Some(vox.block()), "PointReader::try_block at {v:?}");
                    assert_eq!(ground.mark([lx, ly, lz]), voxel_mark(vox, &table), "mark at {v:?}");
                }
                // Verify map_column_top matches ChunkStore::seed_top and SkyStore::edit restores it.
                assert_eq!(store.seed_top(sample_col.0, sample_col.1, |b| table.opaque(b)), top_y);
                let roof = VoxelPos::new(sample_col.0, top_y + 20, sample_col.1);
                let old = store_mut.voxel(roof).block();
                store_mut
                    .edit(roof, wg.slab, RampMode::Off, |b| {
                        generate_map_chunk(&wg, &table, map, built, TEST_SEED, roof.chunk(), b);
                    })
                    .expect("room")
                    .expect("roof placed");
                let raised = sky.edit(roof, old, wg.slab, &store_mut).expect("sky raised");
                assert_eq!(raised.top, roof.y);
                store_mut.edit(roof, AIR, RampMode::Off, |_| unreachable!()).expect("room").expect("roof removed");
                let lowered = sky.edit(roof, wg.slab, AIR, &store_mut).expect("sky lowered back to map_column_top");
                assert_eq!(lowered.top, top_y);
            })
            .expect("sq is built");
    }

    #[test]
    fn new_ground_set_spawns_on_open_road_clear_of_houses() {
        use crate::content::{ServerLocal, SharedContent};

        let folder = mork_test_support::content::compiled("new-ground");
        let shared = SharedContent::load(&folder).expect("new-ground shared content loads");
        let local = ServerLocal::load(&folder, &shared).expect("new-ground server content loads");
        let wg = shared.worldgen();
        assert!(wg.is_faceted(), "new-ground must enable faceted ground");
        let map = shared.map().expect("new-ground keeps the map");
        let table = shared.table();
        let seed = local.server.world.terrain_seed;
        let squares = MapSquares::new(map.clone(), seed);
        let players = &local.server.players;
        assert!(!local.mob_spawns.is_empty(), "new-ground places mobs ahead of spawn");

        let mut cols = vec![
            ("seat 0", players.spawn_x, players.spawn_z),
            ("seat 1", players.spawn_x + players.spawn_spacing_voxels, players.spawn_z),
        ];
        for mob in &local.mob_spawns {
            cols.push(("mob", mob.x, mob.z));
        }
        for (label, x, z) in cols {
            let sq = MapSquares::square_of_voxel(x, z);
            squares.warm(sq);
            squares
                .with_square(sq, |built| {
                    let in_house = built.houses.iter().any(|h| {
                        (h.min[0] - 1..=h.min[0] + h.size[0]).contains(&x)
                            && (h.min[1] - 1..=h.min[1] + h.size[1]).contains(&z)
                    });
                    assert!(!in_house, "{label} at ({x}, {z}) overlaps a stand-in house");
                    if label == "seat 0" {
                        assert!(built.list.tread(&map, i64::from(x), i64::from(z)).is_some(), "seat 0 sits on a road");
                    }
                    let top = map_column_top(&wg, &map, built, seed, x, z, |b| table.solid(b));
                    assert_ne!(top, NO_TOP, "{label} at ({x}, {z}) has solid ground");
                    for dy in 1..=4 {
                        assert_eq!(
                            map_block_at(&wg, &map, built, seed, VoxelPos::new(x, top + dy, z)),
                            AIR,
                            "{label} headroom at ({x}, {}, {z})",
                            top + dy
                        );
                    }
                })
                .expect("square warmed");
        }
    }

    /// Four feet of ground without bores, at these heights in voxels.
    fn feet_at(built: &BuiltSquare, map: &Map, heights: [i64; 4]) -> [Foot; 4] {
        let foot = built.list.foot(map, TEST_SEED, 0, 0);
        assert!(!foot.has_bores(), "no tunnel at the world's middle");
        heights.map(|height| {
            let mut foot = foot;
            foot.ground = height * Q;
            foot
        })
    }

    /// A column says of its rows what the depths the mesh is drawn from say, on any land.
    #[test]
    fn a_column_is_as_the_depths_at_its_cells_corners_say_however_steep() {
        let (_, _, squares) = base_squares();
        squares.warm([0, 0]);
        let map = squares.map();
        squares
            .with_square([0, 0], |built| {
                for rise in [0, 3, 12, 60, 120, 125, 130, 400, 1500] {
                    for heights in [[0, 0, rise, rise], [rise, 0, 0, 0], [0, rise, rise, 0], [rise, rise, 0, rise]] {
                        let feet = feet_at(built, map, heights);
                        for local in (0..4).flat_map(|z| (0..4).map(move |x| [x, z])) {
                            let column = Column::new(&feet, local, false);
                            for y in -2..rise as i32 + 2 {
                                let (corners, voxel) = column.within_cell(y);
                                let filled = cell_filled(corners, voxel);
                                assert_eq!(column.filled(y), filled, "row {y} of {local:?} of {heights:?}");
                                let cut = voxel_straddles_surface(corners, voxel[0], voxel[1], voxel[2]);
                                assert!(
                                    !filled || column.surface_cuts(y) >= cut,
                                    "row {y} of {local:?} of {heights:?}"
                                );
                            }
                        }
                    }
                }
            })
            .expect("square warm");
    }

    /// The land between a cell's corners goes by its two triangles, and the skin with it. On a saddle that
    /// is far from the mean of the four corners, on one diagonal above it and on the other below.
    #[test]
    fn subsoil_lies_right_under_the_skin_of_a_saddle_as_deep_as_anywhere() {
        let (wg, _, squares) = base_squares();
        squares.warm([0, 0]);
        let map = squares.map();
        squares
            .with_square([0, 0], |built| {
                for heights in [[32, 0, 0, 32], [0, 32, 32, 0], [32, 32, 32, 32]] {
                    let feet = feet_at(built, map, heights);
                    // The columns whose neighbours are of the same cell.
                    for local in [[1, 1], [2, 1], [1, 2], [2, 2]] {
                        let column = Column::new(&feet, local, false);
                        let mut sampler = ColumnSampler::new(&wg, map, built, TEST_SEED, local, column);
                        let top = (-1..=32).rev().find(|&y| sampler.column.filled(y)).expect("ground");
                        let mut layers: Vec<(MorkBlockId, i32)> = Vec::new();
                        for y in (top - 40..=top).rev() {
                            let block = sampler.natural_block(y, y == top);
                            match layers.last_mut() {
                                Some((last, rows)) if *last == block => *rows += 1,
                                _ => layers.push((block, 1)),
                            }
                        }
                        let [(skin, _), (under, rows), (last, _)] = layers[..] else {
                            panic!("three layers at {local:?} of {heights:?}, not {layers:?}");
                        };
                        assert_eq!([skin, under, last], [wg.surface, wg.subsoil, wg.rock], "{local:?} of {heights:?}");
                        assert_eq!(rows, wg.shape.subsoil_depth, "rows of subsoil at {local:?} of {heights:?}");
                    }
                }
            })
            .expect("square warm");
    }

    /// The ground past a square's border counts as level, which shows no block that is not in the skin
    /// without it: the skin of a column at the border is as its own cell says.
    #[test]
    fn level_ground_beside_a_column_bares_nothing_that_its_own_surface_does_not_cut() {
        let (_, _, squares) = base_squares();
        // Feet of a tunnel's mouth, bored and not, any four of which may make a cell.
        squares.warm([-1, 2]);
        let map = squares.map();
        let feet: Vec<Foot> = squares
            .with_square([-1, 2], |built| {
                let nodes = (0..12).flat_map(|z| (0..12).map(move |x| [-440 + CELL * x, 4240 + CELL * z]));
                nodes.map(|[x, z]| built.list.foot(map, TEST_SEED, x.into(), z.into())).collect()
            })
            .expect("square warm");
        let bored = |feet: &[Foot; 4]| feet.iter().any(|foot| foot.has_bores());
        let (mut open_beside, mut bored_beside) = (0, 0);
        for i in 0..feet.len() {
            let [a, b, c, d] = [0, 7, 40, 95].map(|k| feet[(i + k) % feet.len()]);
            let own = [a, b, c, d];
            // Past each of the cell's four sides: a place there, the one on this side, and the level cell.
            for (out, at, beyond) in [
                ([-1, 0], [0, 0], [a, a, c, c]),
                ([4, 0], [3, 0], [b, b, d, d]),
                ([0, -1], [0, 0], [a, b, a, b]),
                ([0, 4], [0, 3], [c, d, c, d]),
            ] {
                let grounds = own.map(|foot| foot.ground.div_euclid(Q) as i32);
                let [low, high] = [grounds.iter().min(), grounds.iter().max()].map(|g| *g.expect("four"));
                for along in 0..CELL {
                    let place = |[x, z]: [i32; 2]| if out[0] == at[0] { [x + along, z] } else { [x, z + along] };
                    let column = Column::new(&own, place(at), bored(&own));
                    let beside = Column::new(&beyond, place(out), bored(&beyond));
                    for y in (low - 40..=high + 1).filter(|&y| column.filled(y)) {
                        if !beside.filled(y) && !beside.filled(y - 1) {
                            assert!(column.surface_cuts(y), "row {y} of {own:?} at {:?}", place(at));
                            open_beside += 1;
                            bored_beside += usize::from(beside.bent);
                        }
                    }
                }
            }
        }
        assert!(open_beside > 100 && bored_beside > 100, "{open_beside} slivers beside, {bored_beside} by a bore");
    }

    /// Whether a chunk is all rock is not for its own nodes to tell: where the land falls away right beside
    /// it, the blocks at its side are the ground's skin, however deep the chunk lies under its own land.
    #[test]
    fn a_chunk_beside_a_sheer_fall_is_not_all_rock() {
        let (wg, _, squares) = base_squares();
        squares.warm([0, 0]);
        let map = squares.map();
        let low = ChunkPos::new(0, 0, 0).voxel(0);
        squares
            .with_square([0, 0], |built| {
                let [land, fallen, _, _] = feet_at(built, map, [24, -600, 0, 0]);
                for (side, falls) in SIDES.into_iter().flat_map(|side| [(side, true), (side, false)]) {
                    let past = |node: [i32; 2]| {
                        let out = [0, 1].map(|axis| (node[axis] - 8) * side[axis]);
                        if falls && out.contains(&12) { fallen } else { land }
                    };
                    let near = NearFeet::around(low, &[land; 25], past, wg.shape.subsoil_depth);
                    assert_eq!(near.buried, !falls, "at {side:?}, falling away: {falls}");
                    // The middle of the chunk's side, where the block is seen from beside.
                    let at: [i32; 2] = side.map(|step| [0, 8, 15][(step + 1) as usize]);
                    let (feet, bored) = near.cell(at.map(|n| n.div_euclid(CELL)));
                    let column = Column::new(&feet, at, bored);
                    let mut sampler = ColumnSampler::new(&wg, map, built, TEST_SEED, at, column);
                    sampler.may_bare_sides = near.bares_sides(at.map(|n| n.div_euclid(CELL)));
                    sampler.beside = Some(near.columns_beside(at));
                    let block = sampler.natural_block(8, false);
                    assert_eq!(block, if falls { wg.surface } else { wg.rock }, "at {side:?}, falling away: {falls}");
                }
            })
            .expect("square warm");
    }

    /// Deep under sheer ground and under a tunnel a chunk is rock unasked, as it is under any other, and
    /// from there up to the surface each voxel is what it is when it is asked for alone.
    #[test]
    fn chunks_under_sheer_ground_and_tunnels_are_as_their_voxels_asked_alone() {
        let (wg, table, squares) = base_squares();
        squares.warm([-1, 2]);
        let map = squares.map();
        let edge = EDGE as i32;
        let ring = |n: i32| (0..edge).flat_map(move |i| [[i, n], [n, i]]);
        let columns: Vec<[i32; 2]> = [0, 5, edge - 1].into_iter().flat_map(ring).collect();
        let (mut buried_sheer, mut buried_bored, mut asked) = (0, 0, 0);
        squares
            .with_square([-1, 2], |built| {
                for [cx, cz] in (263..=271).flat_map(|cz| (-28..=-22).map(move |cx| [cx, cz])) {
                    let near = |cy: i32| {
                        let pos = ChunkPos::new(cx, cy, cz);
                        let own = chunk_feet(map, built, TEST_SEED, pos);
                        let past = |node| foot_near(map, &built.list, TEST_SEED, [-1, 2], node);
                        (pos, NearFeet::around(pos.voxel(0), &own, past, wg.shape.subsoil_depth))
                    };
                    let (_, any) = near(0);
                    let bored = any.feet.iter().any(|foot| foot.has_bores());
                    let sheer = (0..4).any(|z| (0..4).any(|x| bares_sides(&any.cell([x, z]).0, false)));
                    if !bored && !sheer {
                        continue;
                    }
                    let grounds = any.feet.map(|foot| foot.ground.div_euclid(Q) as i32);
                    let [low, high] = [grounds.iter().min(), grounds.iter().max()].map(|g| *g.expect("nodes"));
                    let mut found = false;
                    for cy in (low.div_euclid(edge) - 5..=high.div_euclid(edge)).rev() {
                        let (pos, near) = near(cy);
                        let mut chunk = air();
                        generate_map_chunk(&wg, &table, map, built, TEST_SEED, pos, &mut chunk);
                        if near.buried {
                            assert!(chunk.iter().all(|voxel| voxel.block() == wg.rock), "{pos:?} is all rock");
                            found = true;
                        }
                        for &[x, z] in &columns {
                            for y in 0..edge {
                                let index = local_index(x as usize, y as usize, z as usize);
                                let v = pos.voxel(index);
                                let alone = map_voxel_at(&wg, map, built, TEST_SEED, v);
                                assert_eq!(chunk[index], alone, "{v:?}");
                                asked += 1;
                            }
                        }
                    }
                    assert!(found, "no chunk under [{cx}, {cz}] is told to be all rock");
                    buried_bored += usize::from(bored);
                    buried_sheer += usize::from(sheer);
                }
            })
            .expect("square warm");
        assert!(buried_sheer > 2 && buried_bored > 10, "{buried_sheer} sheer and {buried_bored} bored, {asked} voxels");
    }

    /// A chunk is filled with rock unasked only where no row of it is subsoil: at the depth where that
    /// begins, and a row over and under it, every voxel is what it is when it is asked for alone. Content
    /// may set the subsoil's depth, and how near the ground such a chunk lies goes by it.
    #[test]
    fn a_chunk_just_deep_enough_to_be_all_rock_is_as_its_voxels_asked_alone() {
        let (mut wg, table, squares) = base_squares();
        squares.warm([0, 0]);
        let map = squares.map();
        let depths = [wg.shape.subsoil_depth, 4, 9];
        let mut seen = [[0; 2]; 3];
        squares
            .with_square([0, 0], |built| {
                for (cx, cz) in (0..64).flat_map(|cz| (0..64).map(move |cx| (cx, cz))) {
                    let feet = chunk_feet(map, built, TEST_SEED, ChunkPos::new(cx, 0, cz));
                    let lowest = feet.iter().map(|foot| foot.ground).min().expect("feet").div_euclid(Q) as i32;
                    for (depth, seen) in depths.into_iter().zip(&mut seen) {
                        wg.shape.subsoil_depth = depth;
                        // The low row of a chunk with its top row where the subsoil may just reach to.
                        let deep = lowest - depth - EDGE as i32;
                        let Some(low_y) = (deep - 1..=deep + 1).find(|low_y| low_y.rem_euclid(EDGE as i32) == 0) else {
                            continue;
                        };
                        let pos = ChunkPos::new(cx, low_y / EDGE as i32, cz);
                        let mut blocks = air();
                        generate_map_chunk(&wg, &table, map, built, TEST_SEED, pos, &mut blocks);
                        for (i, &voxel) in blocks.iter().enumerate() {
                            // Under the top two rows it is rock either way, and asking takes long.
                            if local_xyz(i).1 >= EDGE - 2 {
                                let alone = map_voxel_at(&wg, map, built, TEST_SEED, pos.voxel(i));
                                assert_eq!(voxel, alone, "{:?}, subsoil {depth} deep", pos.voxel(i));
                            }
                        }
                        seen[usize::from(blocks.iter().any(|voxel| voxel.block() == wg.subsoil))] += 1;
                    }
                }
            })
            .expect("square warm");
        assert!(seen.as_flattened().iter().all(|&chunks| chunks > 20), "all rock, and with subsoil: {seen:?}");
    }

    /// Whether a 2 m cell is steeper than a walker takes on the steeper of its two sides:
    /// `Limit::walk()` = 50 degrees -> squared tangent `93_080` in 65536ths over a 2 m cell.
    fn too_steep_to_walk(feet: &[Foot; 4]) -> bool {
        let [g00, g10, g01, g11] = feet.map(|f| f.ground);
        let sq = |east: i64, south: i64| east * east + south * south;
        sq(g10 - g00, g11 - g10).max(sq(g11 - g01, g01 - g00)) > 93_080 * 16
    }

    /// Evaluates whether unit voxel `(lx, ly, lz)` inside a 2 m cell straddles the ground surface
    /// (matching `mesh/facets.rs`).
    fn voxel_straddles_surface(corners: [i16; 8], lx: usize, ly: usize, lz: usize) -> bool {
        let corner_d = |p: [i32; 3]| -> i64 {
            let t = tetra(p.map(i64::from));
            let (first, next) = (FIRST[t], NEXT[t]);
            let third = 3 - first - next;
            let n0 = i64::from(corners[0]);
            let n1 = i64::from(corners[1 << first]);
            let n2 = i64::from(corners[(1 << first) | (1 << next)]);
            let n3 = i64::from(corners[7]);
            n0 * 4 + (n1 - n0) * i64::from(p[first]) + (n2 - n1) * i64::from(p[next]) + (n3 - n2) * i64::from(p[third])
        };
        let (mut any_pos, mut any_nonpos) = (false, false);
        for dy in 0..=1 {
            for dz in 0..=1 {
                for dx in 0..=1 {
                    if corner_d([lx as i32 + dx, ly as i32 + dy, lz as i32 + dz]) > 0 {
                        any_pos = true;
                    } else {
                        any_nonpos = true;
                    }
                }
            }
        }
        any_pos && any_nonpos
    }

    #[derive(Default)]
    struct BankAudit {
        total_cells: usize,
        walkable_cells: usize,
        steep_cells: usize,
        skin_not_top: Vec<(VoxelPos, MorkBlockId)>,
        over_bore_checked: usize,
        tunnel_wall_checked: usize,
        tunnel_roof_checked: usize,
        tunnel_non_rock: usize,
        road_voxels_checked: usize,
        house_voxels_checked: usize,
        gentle_dig_checked: usize,
        steep_dig_checked: usize,
        layers_out_of_order: Vec<(VoxelPos, Vec<MorkBlockId>)>,
    }

    struct AuditEnv<'a> {
        wg: &'a MorkWorldgen,
        map: &'a Map,
        built: &'a BuiltSquare,
        seed: u64,
    }

    /// What the block at `at` must be of once it shows on the ground's skin: the rock round a tunnel, else
    /// the top material.
    fn block_of_skin(env: &AuditEnv<'_>, at: VoxelPos) -> MorkBlockId {
        let feet = column_feet(env.map, &env.built.list, env.seed, at.x, at.z);
        if feet_bore_cut(&feet, at.y) { env.wg.rock } else { env.wg.surface }
    }

    /// The voxel whose block unmarked natural ground at `wv` is of, and that block: its own, or its
    /// owner's for a sliver.
    fn block_of_ground(
        chunks: &BTreeMap<ChunkPos, (Box<Blocks>, ChunkGround)>,
        adj_ground: &AdjacentGround<'_>,
        wv: VoxelPos,
    ) -> (VoxelPos, MorkBlockId) {
        let block_at = |at: VoxelPos| (at, chunks[&at.chunk()].0[at.index()].block());
        let (lx, ly, lz) = local_xyz(wv.index());
        if adj_ground.ground.filled([lx, ly, lz]) {
            return block_at(wv);
        }
        match sliver_owner(adj_ground, wv) {
            SliverOwner::Owned(owner) => block_at(owner),
            SliverOwner::Unloaded(at) => panic!("the audit holds every chunk round {wv:?}, not {at:?}"),
        }
    }

    fn cell_has_house_or_road(
        env: &AuditEnv<'_>,
        houses: &ChunkHouses,
        origin: [i32; 2],
        audit: &mut BankAudit,
    ) -> bool {
        let mut found = false;
        for lz in 0..facets::CELL_VOXELS {
            for lx in 0..facets::CELL_VOXELS {
                let wx = origin[0] + lx as i32;
                let wz = origin[1] + lz as i32;
                if let Some(h) = houses.at(&env.built.houses, wx, wz) {
                    found = true;
                    if audit.house_voxels_checked < 32 {
                        for wy in [h.base, h.base + 1] {
                            let hv = VoxelPos::new(wx, wy, wz);
                            assert_eq!(
                                map_block_at(env.wg, env.map, env.built, env.seed, hv),
                                h.block(env.wg, env.seed, hv).expect("house defines slab and wall row"),
                                "house keeps material at {hv:?}"
                            );
                            audit.house_voxels_checked += 1;
                        }
                    }
                }
                if let Some(r) = env.built.list.tread(env.map, i64::from(wx), i64::from(wz)) {
                    found = true;
                    if audit.road_voxels_checked < 16 {
                        let ry = r.height.div_euclid(Q) as i32 - 1;
                        let on_road = (ry - 2..=ry + 2).any(|y| {
                            map_block_at(env.wg, env.map, env.built, env.seed, VoxelPos::new(wx, y, wz))
                                == env.map.roads[r.kind].surface
                        });
                        assert!(on_road, "road keeps material at ({wx},{ry},{wz})");
                        audit.road_voxels_checked += 1;
                    }
                }
            }
        }
        found
    }

    /// Digs straight down from the top of a column of natural ground: the top material first, then
    /// subsoil, then rock, however steep the cell is. A tunnel under the column would come between.
    fn audit_dig_column(env: &AuditEnv<'_>, [wx, wz]: [i32; 2], cell_steep: bool, audit: &mut BankAudit) {
        let feet = column_feet(env.map, &env.built.list, env.seed, wx, wz);
        if feet.iter().any(|foot| foot.has_bores()) {
            return;
        }
        let top = map_column_top(env.wg, env.map, env.built, env.seed, wx, wz, |b| b != AIR);
        let mut layers = Vec::new();
        for y in (top - 24..=top).rev() {
            layers.push(map_block_at(env.wg, env.map, env.built, env.seed, VoxelPos::new(wx, y, wz)));
        }
        layers.dedup();
        if layers != [env.wg.surface, env.wg.subsoil, env.wg.rock] {
            audit.layers_out_of_order.push((VoxelPos::new(wx, top, wz), layers));
        }
        if cell_steep {
            audit.steep_dig_checked += 1;
        } else {
            audit.gentle_dig_checked += 1;
        }
    }

    fn audit_seed_patch(
        wg: &MorkWorldgen,
        table: &MorkBlockTable,
        map: &Map,
        seed: u64,
        [cxs, czs]: [std::ops::RangeInclusive<i32>; 2],
        require_steep: bool,
        audit: &mut BankAudit,
    ) {
        let (before_walkable, before_steep) = (audit.walkable_cells, audit.steep_cells);
        let squares = MapSquares::new(map.clone(), seed);
        let mut sqs = BTreeSet::new();
        for cz in czs.clone() {
            for cx in cxs.clone() {
                sqs.insert(MapSquares::square_of(ChunkPos::new(cx, 0, cz)));
            }
        }
        for &sq in &sqs {
            squares.warm(sq);
        }

        let mut chunks: BTreeMap<ChunkPos, (Box<Blocks>, ChunkGround)> = BTreeMap::new();
        let mut y_bands: BTreeMap<(i32, i32), (i32, i32)> = BTreeMap::new();
        for cz in czs.clone() {
            for cx in cxs.clone() {
                let sq = MapSquares::square_of(ChunkPos::new(cx, 0, cz));
                squares
                    .with_square(sq, |built| {
                        let feet = chunk_feet(map, built, seed, ChunkPos::new(cx, 0, cz));
                        let (mut min_y, mut max_y) = (i32::MAX, i32::MIN);
                        for f in feet {
                            let gy = f.ground.div_euclid(Q) as i32;
                            min_y = min_y.min(gy - 16);
                            max_y = max_y.max(gy + 4);
                            if f.has_bores() {
                                for y in ((gy - 128)..gy).step_by(2) {
                                    if f.depth(i64::from(y)) <= 0 {
                                        min_y = min_y.min(y - 4);
                                        break;
                                    }
                                }
                            }
                        }
                        let (low_x, low_z) = (cx * EDGE as i32, cz * EDGE as i32);
                        for h in &built.houses {
                            if h.overlaps_chunk(low_x, low_z) {
                                min_y = min_y.min(h.base - wg.shape.foundation);
                                max_y = max_y.max(h.top(wg) + 2);
                            }
                        }
                        let (cy_lo, cy_hi) = (min_y.div_euclid(EDGE as i32), max_y.div_euclid(EDGE as i32));
                        y_bands.insert((cx, cz), (cy_lo, cy_hi));
                        for cy in cy_lo..=cy_hi {
                            let pos = ChunkPos::new(cx, cy, cz);
                            let mut blk = air();
                            let g = generate_map_chunk(wg, table, map, built, seed, pos, &mut blk);
                            chunks.insert(pos, (blk, g));
                        }
                    })
                    .expect("square warm");
            }
        }

        for cz in (czs.start() + 1)..*czs.end() {
            for cx in (cxs.start() + 1)..*cxs.end() {
                let sq = MapSquares::square_of(ChunkPos::new(cx, 0, cz));
                let (cy_lo, cy_hi) = y_bands[&(cx, cz)];
                squares
                    .with_square(sq, |built| {
                        let env = AuditEnv { wg, map, built, seed };
                        audit_chunk_column(&env, [cx, cz], cy_lo..=cy_hi, &chunks, audit);
                    })
                    .expect("square warm");
            }
        }
        if require_steep {
            assert!(audit.walkable_cells - before_walkable > 100, "seed {seed} should cover walkable cells");
            assert!(audit.steep_cells - before_steep > 0, "seed {seed} should cover steep cells");
        }
    }

    struct AuditChunk<'a> {
        houses: &'a ChunkHouses,
        chunks: &'a BTreeMap<ChunkPos, (Box<Blocks>, ChunkGround)>,
        adj_ground: &'a AdjacentGround<'a>,
        low: [i32; 3],
    }

    fn audit_bored_cell(
        env: &AuditEnv<'_>,
        chunk: &AuditChunk<'_>,
        cell_base: [usize; 3],
        c_feet: &[Foot; 4],
        corners: &[i16; 8],
        audit: &mut BankAudit,
    ) {
        let filled_at = |wv: VoxelPos| {
            let (lx, ly, lz) = local_xyz(wv.index());
            chunk.chunks.get(&wv.chunk()).is_some_and(|(_, ag)| ag.filled([lx, ly, lz]))
        };
        for ly in 0..4 {
            for lz in 0..4 {
                for lx in 0..4 {
                    if !voxel_straddles_surface(*corners, lx, ly, lz) {
                        continue;
                    }
                    let v = [cell_base[0] + lx, cell_base[1] + ly, cell_base[2] + lz];
                    let wv = VoxelPos::new(
                        chunk.low[0] + v[0] as i32,
                        chunk.low[1] + v[1] as i32,
                        chunk.low[2] + v[2] as i32,
                    );
                    if chunk
                        .houses
                        .at(&env.built.houses, wv.x, wv.z)
                        .and_then(|h| h.block(env.wg, env.seed, wv))
                        .is_some()
                    {
                        continue;
                    }
                    let on_road_tread = env
                        .built
                        .list
                        .tread(env.map, i64::from(wv.x), i64::from(wv.z))
                        .is_some_and(|r| ((i64::from(wv.y) + 1) * Q - r.height).abs() <= TREAD_SPREAD * Q);
                    if on_road_tread {
                        continue;
                    }
                    let (of, id) = block_of_ground(chunk.chunks, chunk.adj_ground, wv);
                    if id == AIR {
                        continue;
                    }
                    if !feet_bore_cut(c_feet, wv.y) {
                        audit.over_bore_checked += 1;
                        if id != block_of_skin(env, of) {
                            audit.skin_not_top.push((wv, id));
                        }
                        continue;
                    }
                    let below_filled = filled_at(VoxelPos::new(wv.x, wv.y - 1, wv.z));
                    let above_filled = filled_at(VoxelPos::new(wv.x, wv.y + 1, wv.z));
                    if !below_filled && above_filled {
                        audit.tunnel_roof_checked += 1;
                    } else {
                        audit.tunnel_wall_checked += 1;
                    }
                    if id != env.wg.rock {
                        audit.tunnel_non_rock += 1;
                    }
                }
            }
        }
    }

    fn audit_chunk_column(
        env: &AuditEnv<'_>,
        cxz: [i32; 2],
        cys: std::ops::RangeInclusive<i32>,
        chunks: &BTreeMap<ChunkPos, (Box<Blocks>, ChunkGround)>,
        audit: &mut BankAudit,
    ) {
        let [cx, cz] = cxz;
        let feet = chunk_feet(env.map, env.built, env.seed, ChunkPos::new(cx, 0, cz));
        let (low_x, low_z) = (cx * EDGE as i32, cz * EDGE as i32);
        let houses = ChunkHouses::collect(&env.built.houses, low_x, low_z);

        for cy in cys {
            let pos = ChunkPos::new(cx, cy, cz);
            let (_, ref g) = chunks[&pos];
            let low_y = cy * EDGE as i32;
            let adj = [
                chunks.get(&ChunkPos::new(cx - 1, cy, cz)).map(|(_, ag)| ag),
                chunks.get(&ChunkPos::new(cx + 1, cy, cz)).map(|(_, ag)| ag),
                chunks.get(&ChunkPos::new(cx, cy - 1, cz)).map(|(_, ag)| ag),
                chunks.get(&ChunkPos::new(cx, cy + 1, cz)).map(|(_, ag)| ag),
                chunks.get(&ChunkPos::new(cx, cy, cz - 1)).map(|(_, ag)| ag),
                chunks.get(&ChunkPos::new(cx, cy, cz + 1)).map(|(_, ag)| ag),
            ];
            let adj_ground = AdjacentGround { centre: pos, ground: g, adj };
            let mixed = !(g.solid_cells() | g.open_cells());

            for cell_z in 0..facets::CHUNK_CELLS {
                for cell_x in 0..facets::CHUNK_CELLS {
                    let f00 = cell_x + facets::NODES_A_SIDE * cell_z;
                    let c_feet = [
                        feet[f00],
                        feet[f00 + 1],
                        feet[f00 + facets::NODES_A_SIDE],
                        feet[f00 + facets::NODES_A_SIDE + 1],
                    ];
                    let cell_steep = too_steep_to_walk(&c_feet);
                    let origin = [low_x + (cell_x * 4) as i32, low_z + (cell_z * 4) as i32];
                    let has_house_or_road = cell_has_house_or_road(env, &houses, origin, audit);

                    for cell_y in 0..facets::CHUNK_CELLS {
                        let ci = cell_x + facets::CHUNK_CELLS * (cell_z + facets::CHUNK_CELLS * cell_y);
                        if mixed >> ci & 1 == 0 {
                            continue;
                        }
                        let corners = g.cell_depths(ci);
                        let y0 = i64::from(low_y + (cell_y * 4) as i32);
                        let y1 = y0 + i64::from(CELL);
                        let is_bored =
                            c_feet.iter().any(|f| f.depth(y0) < f.ground - y0 * Q || f.depth(y1) < f.ground - y1 * Q);

                        if is_bored {
                            let chunk = AuditChunk {
                                houses: &houses,
                                chunks,
                                adj_ground: &adj_ground,
                                low: [low_x, low_y, low_z],
                            };
                            audit_bored_cell(
                                env,
                                &chunk,
                                [cell_x * 4, cell_y * 4, cell_z * 4],
                                &c_feet,
                                &corners,
                                audit,
                            );
                            continue;
                        }
                        if has_house_or_road {
                            continue;
                        }

                        audit.total_cells += 1;
                        if cell_steep {
                            audit.steep_cells += 1;
                        } else {
                            audit.walkable_cells += 1;
                        }
                        for ly in 0..4 {
                            for lz in 0..4 {
                                for lx in 0..4 {
                                    if !voxel_straddles_surface(corners, lx, ly, lz) {
                                        continue;
                                    }
                                    let v = [cell_x * 4 + lx, cell_y * 4 + ly, cell_z * 4 + lz];
                                    let wv =
                                        VoxelPos::new(low_x + v[0] as i32, low_y + v[1] as i32, low_z + v[2] as i32);
                                    let (of, id) = block_of_ground(chunks, &adj_ground, wv);
                                    if id != AIR && id != block_of_skin(env, of) {
                                        audit.skin_not_top.push((wv, id));
                                    }
                                }
                            }
                        }
                        for k in 0..CELL {
                            audit_dig_column(env, [origin[0] + k, origin[1] + k], cell_steep, audit);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn layers_decide_what_ground_is_of_however_steep_across_three_seeds() {
        let shared = base_shared();
        let table = base_blocks();
        let mut wg = shared.worldgen();
        wg.faceted = 1;
        let map = shared.map().expect("base content has a map");

        let seeds = [
            (1_618_033_988_749u64, -28..=-22, 263..=271),
            (42u64, -97..=-91, 365..=371),
            (77_777u64, 478..=484, 261..=267),
        ];
        let mut audit = BankAudit::default();
        for (seed, cxs, czs) in seeds {
            audit_seed_patch(&wg, &table, &map, seed, [cxs, czs], true, &mut audit);
        }

        // Also audit a 3x3 chunk patch over a populated village house on `TEST_SEED`.
        let house_squares = MapSquares::new(map.clone(), TEST_SEED);
        let house_sq = [-1, 0];
        house_squares.warm(house_sq);
        let (hcx, hcz) = house_squares
            .with_square(house_sq, |built| {
                let h = built.houses.first().expect("village square [-1, 0] has a house");
                ((h.min[0] + h.size[0] / 2).div_euclid(EDGE as i32), (h.min[1] + h.size[1] / 2).div_euclid(EDGE as i32))
            })
            .expect("house square warm");
        audit_seed_patch(
            &wg,
            &table,
            &map,
            TEST_SEED,
            [(hcx - 1)..=(hcx + 1), (hcz - 1)..=(hcz + 1)],
            false,
            &mut audit,
        );

        assert!(audit.total_cells >= 1000, "expected >= 1000 cells, got {}", audit.total_cells);
        assert!(audit.steep_cells > 50, "expected steep cells across 3 seeds, got {}", audit.steep_cells);
        assert!(audit.walkable_cells > 500, "expected walkable cells across 3 seeds, got {}", audit.walkable_cells);
        assert!(audit.road_voxels_checked > 0, "expected road voxels checked");
        assert!(audit.house_voxels_checked > 0, "expected house voxels checked");
        assert!(audit.tunnel_wall_checked > 0, "expected tunnel wall voxels checked");
        assert!(audit.tunnel_roof_checked > 0, "expected tunnel roof voxels checked");
        assert_eq!(audit.skin_not_top, [], "the ground's whole skin is of the top material, steep or not");
        assert!(audit.over_bore_checked > 100, "expected skin over tunnels' mouths, got {}", audit.over_bore_checked);
        assert_eq!(audit.tunnel_non_rock, 0, "tunnel bore walls and roof must stay rock");
        assert!(
            audit.gentle_dig_checked > 100 && audit.steep_dig_checked > 50,
            "both kinds of cell are dug: {} {}",
            audit.gentle_dig_checked,
            audit.steep_dig_checked
        );
        assert_eq!(audit.layers_out_of_order, [], "a dig meets the top material, then subsoil, then rock");
    }

    #[test]
    fn cell_surface_block_is_as_the_feet_of_the_column_say() {
        let shared = base_shared();
        let mut wg = shared.worldgen();
        wg.faceted = 1;
        let map = shared.map().expect("base content has a map");
        let squares = MapSquares::new(map.clone(), TEST_SEED);
        let sq = MapSquares::square_of_voxel(-420, 4259);
        squares.warm(sq);
        let reference = |built: &BuiltSquare, v: VoxelPos| -> MorkBlockId {
            if let Some(road) = built.list.tread(&map, i64::from(v.x), i64::from(v.z))
                && ((i64::from(v.y) + 1) * Q - road.height).abs() <= TREAD_SPREAD * Q
            {
                return map.roads[road.kind].surface;
            }
            let feet = column_feet(&map, &built.list, TEST_SEED, v.x, v.z);
            if feet_bore_cut(&feet, v.y) {
                return wg.rock;
            }
            wg.surface
        };
        let (mut unbored_cells, mut bore_cells, mut road_cells) = (0usize, 0usize, 0usize);
        squares
            .with_square(sq, |built| {
                for cz in 263..=271 {
                    for cx in -28..=-22 {
                        let feet = chunk_feet(&map, built, TEST_SEED, ChunkPos::new(cx, 0, cz));
                        let (low_x, low_z) = (cx * EDGE as i32, cz * EDGE as i32);
                        for cell_z in 0..facets::CHUNK_CELLS {
                            for cell_x in 0..facets::CHUNK_CELLS {
                                let f00 = cell_x + facets::NODES_A_SIDE * cell_z;
                                let c_feet = [
                                    feet[f00],
                                    feet[f00 + 1],
                                    feet[f00 + facets::NODES_A_SIDE],
                                    feet[f00 + facets::NODES_A_SIDE + 1],
                                ];
                                let wx = low_x + (cell_x * 4 + 1) as i32;
                                let wz = low_z + (cell_z * 4 + 1) as i32;
                                let gy = c_feet[0].ground.div_euclid(Q) as i32;
                                let near_bore = built.list.cell_near_bore(i64::from(wx), i64::from(wz));
                                for dy in [-32, -16, -4, 0] {
                                    let wy = gy + dy;
                                    let v = VoxelPos::new(wx, wy, wz);
                                    assert_eq!(
                                        cell_surface_block(&wg, &map, built, TEST_SEED, v),
                                        reference(built, v),
                                        "mismatch at {v:?}"
                                    );
                                    if !near_bore {
                                        unbored_cells += 1;
                                    } else if feet_bore_cut(&c_feet, wy) {
                                        bore_cells += 1;
                                    }
                                    if built.list.tread(&map, i64::from(wx), i64::from(wz)).is_some() {
                                        road_cells += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            })
            .expect("sq warm");
        assert!(
            unbored_cells > 100 && bore_cells > 0 && road_cells > 0,
            "coverage unbored={unbored_cells} bore={bore_cells} road={road_cells}"
        );
    }

    fn verify_border_chunk_meshes(
        wg: &MorkWorldgen,
        table: &MorkBlockTable,
        map: &Map,
        built: &BuiltSquare,
        pos: ChunkPos,
        chunks: &BTreeMap<ChunkPos, (Box<Blocks>, ChunkGround)>,
        tops_map: &BTreeMap<(i32, i32), [i32; crate::world::coords::AREA]>,
    ) {
        use crate::world::coords::AREA;
        use crate::world::light::{LightVolume, NEIGHBOUR_COLUMNS, neighbour};
        use crate::world::mesh::Mesher;

        let mut col_tops = [[NO_TOP; AREA]; NEIGHBOUR_COLUMNS];
        for dz in -1i32..=1 {
            for dx in -1i32..=1 {
                col_tops[((dz + 1) * 3 + (dx + 1)) as usize] = tops_map[&(pos.x + dx, pos.z + dz)];
            }
        }
        let mut volume = LightVolume::new();
        volume.begin(pos, col_tops.each_ref());
        for dy in -1i32..=1 {
            for dz in -1i32..=1 {
                for dx in -1i32..=1 {
                    let np = ChunkPos::new(pos.x + dx, pos.y + dy, pos.z + dz);
                    if let Some((nb, _)) = chunks.get(&np) {
                        volume.lay(neighbour(dx, dy, dz), nb.iter().map(|v| v.block()), table);
                    }
                }
            }
        }
        volume.flood(table);
        let adj = [
            chunks.get(&ChunkPos::new(pos.x - 1, pos.y, pos.z)).map(|(_, ag)| ag),
            chunks.get(&ChunkPos::new(pos.x + 1, pos.y, pos.z)).map(|(_, ag)| ag),
            chunks.get(&ChunkPos::new(pos.x, pos.y - 1, pos.z)).map(|(_, ag)| ag),
            chunks.get(&ChunkPos::new(pos.x, pos.y + 1, pos.z)).map(|(_, ag)| ag),
            chunks.get(&ChunkPos::new(pos.x, pos.y, pos.z - 1)).map(|(_, ag)| ag),
            chunks.get(&ChunkPos::new(pos.x, pos.y, pos.z + 1)).map(|(_, ag)| ag),
        ];
        let mut mesher = Mesher::new();
        let (mut fine, mut coarse) = (Vec::new(), Vec::new());
        let g = &chunks[&pos].1;
        mesher.mesh_faceted(&volume, g, adj, |v| cell_surface_block(wg, map, built, TEST_SEED, v), 0, &mut fine);
        mesher.mesh_faceted(&volume, g, adj, |v| cell_surface_block(wg, map, built, TEST_SEED, v), 1, &mut coarse);
        let fine_facets: Vec<_> = fine.iter().filter(|q| q.is_facet()).map(|q| q.block()).collect();
        let coarse_facets: Vec<_> = coarse.iter().filter(|q| q.is_facet()).map(|q| q.block()).collect();
        assert_eq!(fine_facets, coarse_facets, "fine and coarse facets agree at {pos:?}");
    }

    fn check_steep_border_cells(
        wg: &MorkWorldgen,
        map: &Map,
        built: &BuiltSquare,
        pos: ChunkPos,
        feet_here: &[Foot; 25],
        blk: &Blocks,
    ) -> bool {
        let low = pos.voxel(0);
        let mut has_steep = false;
        for cell_z in 0..facets::CHUNK_CELLS {
            for cell_x in 0..facets::CHUNK_CELLS {
                if cell_x != 0 && cell_x != 3 && cell_z != 0 && cell_z != 3 {
                    continue;
                }
                let f00 = cell_x + facets::NODES_A_SIDE * cell_z;
                let c_feet = [
                    feet_here[f00],
                    feet_here[f00 + 1],
                    feet_here[f00 + facets::NODES_A_SIDE],
                    feet_here[f00 + facets::NODES_A_SIDE + 1],
                ];
                if !too_steep_to_walk(&c_feet) {
                    continue;
                }
                has_steep = true;
                for ly in 0..EDGE {
                    for lz in 0..facets::CELL_VOXELS {
                        for lx in 0..facets::CELL_VOXELS {
                            let (vx, vz) = (cell_x * 4 + lx, cell_z * 4 + lz);
                            let v = VoxelPos::new(low.x + vx as i32, low.y + ly as i32, low.z + vz as i32);
                            let chunk_b = blk[local_index(vx, ly, vz)].block();
                            assert_eq!(chunk_b, map_block_at(wg, map, built, TEST_SEED, v));
                            let above = VoxelPos::new(v.x, v.y + 1, v.z);
                            if chunk_b != AIR
                                && map_block_at(wg, map, built, TEST_SEED, above) == AIR
                                && !feet_bore_cut(&c_feet, v.y)
                                && built.list.tread(map, i64::from(v.x), i64::from(v.z)).is_none()
                            {
                                assert_eq!(chunk_b, wg.surface, "the top of a steep border column at {v:?}");
                            }
                        }
                    }
                }
            }
        }
        has_steep
    }

    #[test]
    fn adjacent_chunks_and_coarse_meshes_agree_on_steep_border() {
        use crate::world::coords::{AREA, column_index};
        use crate::world::light::ColumnTops;

        let (wg, table, squares) = base_squares();
        let map = squares.map();

        let sq = MapSquares::square_of_voxel(-420, 4259);
        squares.warm(sq);
        let mut steep_border_chunks_checked = 0usize;
        squares
            .with_square(sq, |built| {
                let mut chunks: BTreeMap<ChunkPos, (Box<Blocks>, ChunkGround)> = BTreeMap::new();
                let mut tops_map: BTreeMap<(i32, i32), ColumnTops> = BTreeMap::new();
                for cy in 3..=6 {
                    for cz in 264..=268 {
                        for cx in -28..=-23 {
                            let pos = ChunkPos::new(cx, cy, cz);
                            let mut blk = air();
                            let g = generate_map_chunk(&wg, &table, map, built, TEST_SEED, pos, &mut blk);
                            let entry = tops_map.entry((cx, cz)).or_insert([NO_TOP; AREA]);
                            for (i, &vox) in blk.iter().enumerate() {
                                if table.opaque(vox.block()) {
                                    let (lx, ly, lz) = local_xyz(i);
                                    let ci = column_index(lx, lz);
                                    entry[ci] = entry[ci].max(cy * EDGE as i32 + ly as i32);
                                }
                            }
                            chunks.insert(pos, (blk, g));
                        }
                    }
                }

                for cy in 4..=5 {
                    for cz in 265..=267 {
                        for cx in -27..=-24 {
                            let pos = ChunkPos::new(cx, cy, cz);
                            let feet_here = chunk_feet(map, built, TEST_SEED, pos);
                            let feet_east = chunk_feet(map, built, TEST_SEED, ChunkPos::new(cx + 1, cy, cz));
                            let feet_south = chunk_feet(map, built, TEST_SEED, ChunkPos::new(cx, cy, cz + 1));
                            for iz in 0..facets::NODES_A_SIDE {
                                assert_eq!(
                                    feet_here[(facets::NODES_A_SIDE - 1) + facets::NODES_A_SIDE * iz].ground,
                                    feet_east[facets::NODES_A_SIDE * iz].ground
                                );
                            }
                            for ix in 0..facets::NODES_A_SIDE {
                                assert_eq!(
                                    feet_here[ix + facets::NODES_A_SIDE * (facets::NODES_A_SIDE - 1)].ground,
                                    feet_south[ix].ground
                                );
                            }
                            if check_steep_border_cells(&wg, map, built, pos, &feet_here, &chunks[&pos].0) {
                                steep_border_chunks_checked += 1;
                                verify_border_chunk_meshes(&wg, &table, map, built, pos, &chunks, &tops_map);
                            }
                        }
                    }
                }
            })
            .expect("square warmed");
        assert!(steep_border_chunks_checked > 0, "expected steep border chunks");

        squares.warm([-1, 0]);
        squares.warm([0, 0]);
        for (sq_id, pos) in [([-1, 0], ChunkPos::new(-1, 0, 0)), ([0, 0], ChunkPos::new(0, 0, 0))] {
            squares
                .with_square(sq_id, |built| {
                    let mut blk = air();
                    generate_map_chunk(&wg, &table, map, built, TEST_SEED, pos, &mut blk);
                    let low = pos.voxel(0);
                    let border_x = if pos.x < 0 { EDGE - 1 } else { 0 };
                    for ly in 0..EDGE {
                        for lz in 0..EDGE {
                            let v = VoxelPos::new(low.x + border_x as i32, low.y + ly as i32, low.z + lz as i32);
                            assert_eq!(
                                blk[local_index(border_x, ly, lz)].block(),
                                map_block_at(&wg, map, built, TEST_SEED, v)
                            );
                        }
                    }
                })
                .expect("square warm");
        }
    }
}
