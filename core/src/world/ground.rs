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
    let within = [
        i64::from(2 * (local[0] as i32) + 1),
        i64::from(2 * (local[1] as i32) + 1),
        i64::from(2 * (local[2] as i32) + 1),
    ];
    let t = tetra(within);
    let (first, next) = (FIRST[t], NEXT[t]);
    let (a, b, c) = (within[first], within[next], within[3 - first - next]);
    let n0 = i64::from(corners[0]);
    let n1 = i64::from(corners[1 << first]);
    let n2 = i64::from(corners[(1 << first) | (1 << next)]);
    let n3 = i64::from(corners[7]);
    n0 * (EIGHTHS - a) + n1 * (a - b) + n2 * (b - c) + n3 * c > 0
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

fn column_ground_y(feet: &[Foot; 4], lx: usize, lz: usize) -> i64 {
    let fx = i64::from(2 * (lx as i32) + 1);
    let fz = i64::from(2 * (lz as i32) + 1);
    let near = feet[0].ground * (EIGHTHS - fx) + feet[1].ground * fx;
    let far = feet[2].ground * (EIGHTHS - fx) + feet[3].ground * fx;
    (near * (EIGHTHS - fz) + far * fz).div_euclid(EIGHTHS * EIGHTHS * Q)
}

fn column_feet(map: &Map, list: &List, seed: u64, x: i32, z: i32) -> ([Foot; 4], usize, usize) {
    let low_x = x.div_euclid(CELL) * CELL;
    let low_z = z.div_euclid(CELL) * CELL;
    let feet = [(0, 0), (CELL, 0), (0, CELL), (CELL, CELL)]
        .map(|(dx, dz)| list.foot(map, seed, i64::from(low_x + dx), i64::from(low_z + dz)));
    (feet, x.rem_euclid(CELL) as usize, z.rem_euclid(CELL) as usize)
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
    col_ground: i64,
    tread: TreadCache,
}

impl<'a> ColumnSampler<'a> {
    fn new(
        wg: &'a MorkWorldgen,
        map: &'a Map,
        sq: &'a BuiltSquare,
        seed: u64,
        x: i32,
        z: i32,
        col_ground: i64,
    ) -> Self {
        Self { wg, map, sq, seed, x, z, col_ground, tread: TreadCache::Unchecked }
    }

    fn natural_block(&mut self, y: i32, open: bool) -> MorkBlockId {
        if open
            && let Some(road) = self.tread.resolve(&self.sq.list, self.map, self.x, self.z)
            && ((i64::from(y) + 1) * Q - road.height).abs() <= TREAD_SPREAD * Q
        {
            return self.map.roads[road.kind].surface;
        }
        let depth = self.col_ground - i64::from(y);
        if open && depth <= 2 {
            self.wg.surface
        } else if (0..=i64::from(self.wg.shape.subsoil_depth)).contains(&depth) {
            self.wg.subsoil
        } else {
            self.wg.rock
        }
    }

    fn sample_with_feet(&mut self, house: Option<&House>, feet: &[Foot; 4], cell_xz: [usize; 2], y: i32) -> Voxel {
        let v = VoxelPos::new(self.x, y, self.z);
        if let Some(block) = house.and_then(|h| h.block(self.wg, self.seed, v)) {
            return Voxel::new(block, RampMode::Off).expect("house block fits in voxel word");
        }
        let y_low = y.div_euclid(CELL) * CELL;
        let ly = y.rem_euclid(CELL) as usize;
        let corners = cell_corners_from_feet(feet, y_low);
        if !cell_filled(corners, [cell_xz[0], ly, cell_xz[1]]) {
            return Voxel::default();
        }
        let above_filled = if ly < facets::CELL_VOXELS - 1 {
            cell_filled(corners, [cell_xz[0], ly + 1, cell_xz[1]])
        } else {
            cell_filled(cell_corners_from_feet(feet, y_low + CELL), [cell_xz[0], 0, cell_xz[1]])
        };
        let block = self.natural_block(y, !above_filled);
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

        for cy in 0..facets::CHUNK_CELLS {
            let cell_idx = cx + facets::CHUNK_CELLS * (cz + facets::CHUNK_CELLS * cy);
            let is_open = (open_cells >> cell_idx) & 1 != 0;
            let is_solid = (solid_cells >> cell_idx) & 1 != 0;
            let corners = if is_open || is_solid { [0; 8] } else { self.ground.cell_depths(cell_idx) };

            for ly in 0..facets::CELL_VOXELS {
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

    let above_y = i64::from(low.y + (facets::NODES_A_SIDE as i32) * CELL);
    let mut above_nodes = [0i16; 25];
    for (i, foot) in feet.iter().enumerate() {
        above_nodes[i] = clamp_depth(foot.depth(above_y));
    }

    if houses.len == 0 && ground.solid_cells() == u64::MAX && above_nodes.iter().all(|&d| d > 0) {
        let min_ground = feet.iter().map(|f| f.ground).min().unwrap_or(0).div_euclid(Q);
        if min_ground - i64::from(low.y + EDGE as i32 - 1) > i64::from(wg.shape.subsoil_depth) {
            out.fill(Voxel::bare(wg.rock).expect("rock block fits in voxel word"));
            return ground;
        }
    }

    let mut fill = ChunkFill { table, low_y: low.y, ground: &mut ground, out };
    for cz in 0..facets::CHUNK_CELLS {
        for cx in 0..facets::CHUNK_CELLS {
            let f00 = cx + facets::NODES_A_SIDE * cz;
            let c_feet =
                [feet[f00], feet[f00 + 1], feet[f00 + facets::NODES_A_SIDE], feet[f00 + facets::NODES_A_SIDE + 1]];
            let top_corners = above_cell_corners(&nodes, &above_nodes, cx, cz);

            for lz in 0..facets::CELL_VOXELS {
                let wz = low.z + (cz * facets::CELL_VOXELS + lz) as i32;
                for lx in 0..facets::CELL_VOXELS {
                    let wx = low.x + (cx * facets::CELL_VOXELS + lx) as i32;
                    let house = houses.at(&sq.houses, wx, wz);
                    let col_ground = column_ground_y(&c_feet, lx, lz);
                    let mut sampler = ColumnSampler::new(wg, map, sq, seed, wx, wz, col_ground);
                    fill.fill_column(&mut sampler, house, [cx, cz], [lx, lz], top_corners);
                }
            }
        }
    }
    ground
}

/// Samples the generated [`Voxel`] (block and ramp mode) at world voxel `v` inside built square
/// `sq`, matching [`generate_map_chunk`].
pub(crate) fn map_voxel_at(wg: &MorkWorldgen, map: &Map, sq: &BuiltSquare, seed: u64, v: VoxelPos) -> Voxel {
    let house = sq.houses.iter().find(|h| h.contains_column(v.x, v.z));
    if let Some(block) = house.and_then(|h| h.block(wg, seed, v)) {
        return Voxel::new(block, RampMode::Off).expect("house block fits in voxel word");
    }
    let (feet, lx, lz) = column_feet(map, &sq.list, seed, v.x, v.z);
    let col_ground = column_ground_y(&feet, lx, lz);
    let mut sampler = ColumnSampler::new(wg, map, sq, seed, v.x, v.z, col_ground);
    sampler.sample_with_feet(None, &feet, [lx, lz], v.y)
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
    let (feet, lx, lz) = column_feet(map, &sq.list, seed, x, z);
    let col_ground = column_ground_y(&feet, lx, lz);
    let most = feet.iter().map(|f| f.ground).max().unwrap_or(0);
    let over_y = most.div_euclid(Q) as i32 + 1;
    let start_y = over_y.max(house.map_or(MIN_Y - 1, |h| h.top(wg))).min(MAX_Y - 1);
    let mut sampler = ColumnSampler::new(wg, map, sq, seed, x, z, col_ground);
    for y in (MIN_Y..=start_y).rev() {
        if opaque(sampler.sample_with_feet(house, &feet, [lx, lz], y).block()) {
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
}
