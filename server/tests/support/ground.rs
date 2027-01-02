//! What a set generates at a seed, read without a server: the floors, the places and their guards are worked out
//! from it. A faceted set's ground is its map's, and the old generator's answers say nothing of it, so whoever
//! asks here is answered for the ground the set has.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use mork_core::actors::position::MorkPosition;
use mork_core::build::EditPlan;
use mork_core::content::{MorkHabitus, SharedContent};
use mork_core::movement::facets;
use mork_core::world::block::{MorkBlockId, MorkBlockTable};
use mork_core::world::chunk::{Blocks, air};
use mork_core::world::coords::{MAX_Y, MIN_Y, SHIFT, VOXEL_METRES};
use mork_core::world::ground::{TestSquares, generate_map_chunk, map_block_at, map_column_top, voxel_mark};
use mork_core::world::map::{square_of, square_of_voxel};
use mork_core::world::store::ChunkStore;
use mork_core::world::voxel::Voxel;
use mork_core::world::worldgen::{MorkWorldgen, block_at, column_top};
use mork_core::world::{ChunkPos, VoxelPos};

/// Sizes how far a reach reads; where a body comes to stand does not hang on it.
const TICK_HZ: u32 = 30;

pub struct Ground {
    worldgen: MorkWorldgen,
    table: MorkBlockTable,
    seed: u64,
    /// The map's squares, made as they are asked for; none on the old ground.
    squares: Option<TestSquares>,
    /// The facets of the chunks that a standing place was looked for in.
    facets: Mutex<Held>,
    /// The old ground's chunks, for the same.
    store: Option<ChunkStore>,
}

#[derive(Default)]
struct Held(HashMap<ChunkPos, Box<facets::ChunkGround>>);

impl facets::Ground for Held {
    fn chunk(&self, at: ChunkPos) -> Option<&facets::ChunkGround> {
        self.0.get(&at).map(AsRef::as_ref)
    }
}

/// The generated chunks about some places, and what builds judged on them have changed since, by the rule the server
/// and the clients share: what each build of a burst changes, which the server only counts all together.
#[derive(Default)]
pub struct Model {
    chunks: HashMap<ChunkPos, (Box<Blocks>, facets::ChunkGround)>,
}

impl facets::Ground for Model {
    fn chunk(&self, at: ChunkPos) -> Option<&facets::ChunkGround> {
        self.chunks.get(&at).map(|(_, ground)| ground)
    }
}

impl Model {
    pub fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
        self.chunks.get(&at.chunk()).map(|(blocks, _)| blocks[at.index()])
    }

    /// Holds the chunks of faceted `ground` that the voxels from `low` to `high` lie in.
    pub fn hold(&mut self, ground: &Ground, low: VoxelPos, high: VoxelPos) {
        let squares = ground.squares.as_ref().expect("builds are modelled on faceted ground only");
        let (low, high) = (low.chunk(), high.chunk());
        for (x, y, z) in
            (low.x..=high.x).flat_map(|x| (low.y..=high.y).flat_map(move |y| (low.z..=high.z).map(move |z| (x, y, z))))
        {
            let at = ChunkPos::new(x, y, z);
            self.chunks.entry(at).or_insert_with(|| {
                let square = square_of(at);
                squares.make(square);
                let mut blocks = air();
                let facets = squares.read(square, |built| {
                    generate_map_chunk(
                        &ground.worldgen,
                        &ground.table,
                        squares.map(),
                        built,
                        ground.seed,
                        at,
                        &mut blocks,
                    )
                });
                (blocks, facets)
            });
        }
    }

    /// Writes `plan`, which was judged on this model; how many voxels it changed.
    pub fn apply(&mut self, table: &MorkBlockTable, plan: &EditPlan) -> u64 {
        let mut changed = 0;
        for edit in plan.iter() {
            let (blocks, ground) = self.chunks.get_mut(&edit.at.chunk()).expect("a plan writes held chunks");
            if blocks[edit.at.index()] == edit.voxel {
                continue;
            }
            blocks[edit.at.index()] = edit.voxel;
            let local = [edit.at.x, edit.at.y, edit.at.z].map(|n| n.rem_euclid(1 << SHIFT) as usize);
            ground.set_mark(local, voxel_mark(edit.voxel, table));
            changed += 1;
        }
        changed
    }
}

/// The voxel column the process's content spawns its players at, which the scenarios' places lie about.
pub fn spawn() -> [i32; 2] {
    let players = super::server_content().players;
    [players.spawn_x, players.spawn_z]
}

/// The ground of the process's content at `seed`, made once for each seed.
pub fn here(seed: u64) -> Arc<Ground> {
    static MADE: Mutex<BTreeMap<u64, Arc<Ground>>> = Mutex::new(BTreeMap::new());
    let mut made = MADE.lock().expect("no maker panics under the lock");
    Arc::clone(made.entry(seed).or_insert_with(|| Arc::new(Ground::of(super::shared(), seed))))
}

impl Ground {
    pub fn of(shared: &SharedContent, seed: u64) -> Self {
        let (worldgen, table) = (shared.worldgen(), shared.table());
        let squares =
            worldgen.is_faceted().then(|| TestSquares::new(shared.map().expect("new ground has a map"), seed));
        let store = squares.is_none().then(|| ChunkStore::new(seed, worldgen, &table, 0));
        Self { worldgen, table, seed, squares, facets: Mutex::default(), store }
    }

    pub const fn faceted(&self) -> bool {
        self.squares.is_some()
    }

    /// The generated block at `at`.
    pub fn block(&self, at: VoxelPos) -> MorkBlockId {
        let Some(squares) = &self.squares else { return block_at(&self.worldgen, self.seed, at) };
        let square = square_of_voxel(at.x, at.z);
        squares.make(square);
        squares.read(square, |built| map_block_at(&self.worldgen, squares.map(), built, self.seed, at))
    }

    pub fn solid(&self, at: VoxelPos) -> bool {
        self.table.solid(self.block(at))
    }

    /// The layer of the highest solid voxel of the column at (`x`, `z`).
    pub fn top(&self, x: i32, z: i32) -> i32 {
        let solid = |block| self.table.solid(block);
        let Some(squares) = &self.squares else { return column_top(&self.worldgen, self.seed, x, z, solid) };
        let square = square_of_voxel(x, z);
        squares.make(square);
        squares.read(square, |built| map_column_top(&self.worldgen, squares.map(), built, self.seed, x, z, solid))
    }

    /// Whether all the faceted ground within `within_m` of (`x_m`, `z_m`) is too steep to stand on.
    pub fn steep_within(&self, [x_m, z_m]: [i32; 2], within_m: f32) -> bool {
        let squares = self.squares.as_ref().expect("only the map's ground is asked for its slopes");
        // The height of the land at a node, in 256ths of a voxel.
        let foot = |x: i32, z: i32| {
            let square = square_of_voxel(x, z);
            squares.make(square);
            squares.read(square, |built| built.list.foot(squares.map(), self.seed, x.into(), z.into()).ground)
        };
        let limit = i64::from(self.worldgen.walk_slope_sq);
        // Whether both halves of the 2 m cell the node is of are steeper than the walk limit, whose squared tangent
        // is in 65536ths, over the run of a cell's four voxels.
        let steep_cell = |x: i32, z: i32| {
            let (x, z) = (x.div_euclid(4) * 4, z.div_euclid(4) * 4);
            let [g00, g10, g01, g11] = [(x, z), (x + 4, z), (x, z + 4), (x + 4, z + 4)].map(|(x, z)| foot(x, z));
            let steep = |across: i64, along: i64| (across.pow(2) + along.pow(2)) * 65_536 > limit * 1_024 * 1_024;
            steep(g10 - g00, g11 - g10) && steep(g11 - g01, g01 - g00)
        };
        #[allow(clippy::cast_possible_truncation)] // columns about a place
        let node = |metres: f32| (metres / VOXEL_METRES).floor() as i32;
        #[allow(clippy::cast_precision_loss)] // metres of the world
        let along = |at: i32| node(at as f32 - within_m)..=node(at as f32 + within_m);
        along(x_m).all(|x| along(z_m).all(|z| steep_cell(x, z)))
    }

    /// Where a body of `habitus` comes to stand in the column at (`x`, `z`), or the nearest of those up to `search`
    /// columns to either side of it along x that takes it, as the server places a player and a mob.
    pub fn stand(&self, habitus: &MorkHabitus, x: i32, z: i32, search: i32) -> Option<MorkPosition> {
        std::iter::once(0).chain((1..=search).flat_map(|along| [along, -along])).find_map(|along| match &self.store {
            Some(store) => self.stand_blocks(store, habitus, x + along, z),
            None => self.stand_facets(habitus, x + along, z),
        })
    }

    fn stand_blocks(&self, store: &ChunkStore, habitus: &MorkHabitus, x: i32, z: i32) -> Option<MorkPosition> {
        let solid = |block| self.table.solid(block);
        let mut top = |x: i32, z: i32, below: i32| {
            let seed_top = store.seed_top(x, z, solid);
            let found = store.topmost_below_seeded(VoxelPos::new(x, below, z), seed_top, solid);
            if below < MAX_Y && found < seed_top { MIN_Y - 1 } else { found }
        };
        let mut solid_at = |x: i32, y: i32, z: i32| solid(store.voxel(VoxelPos::new(x, y, z)).block());
        mork_core::movement::stand(habitus, x, z, &mut top, &mut solid_at).map(|stood| stood.position)
    }

    fn stand_facets(&self, habitus: &MorkHabitus, x: i32, z: i32) -> Option<MorkPosition> {
        let squares = self.squares.as_ref().expect("facets have squares");
        let limit = self.worldgen.walk_limit().expect("faceted content names its walk slope");
        let reach = facets::Reach::of(habitus, TICK_HZ, limit);
        let across = facets::reach_columns(habitus) + 1;
        #[allow(clippy::cast_possible_truncation)] // a body's few voxels
        let tall = (habitus.height / VOXEL_METRES).ceil() as i32;
        let top = self.top(x, z);
        let y = (top - 2 * tall).max(MIN_Y)..(top + 2 * tall).min(MAX_Y);
        let chunk = |x: i32, y: i32, z: i32| ChunkPos::new(x >> SHIFT, y >> SHIFT, z >> SHIFT);
        let low = chunk(x - across, (y.start - 1).max(MIN_Y), z - across);
        let high = chunk(x + across, (y.end + 1).min(MAX_Y - 1), z + across);
        let mut held = self.facets.lock().expect("no maker panics under the lock");
        let mut blocks = air();
        for (cx, cy, cz) in
            (low.x..=high.x).flat_map(|x| (low.y..=high.y).flat_map(move |y| (low.z..=high.z).map(move |z| (x, y, z))))
        {
            let at = ChunkPos::new(cx, cy, cz);
            held.0.entry(at).or_insert_with(|| {
                let square = square_of(at);
                squares.make(square);
                Box::new(squares.read(square, |built| {
                    generate_map_chunk(&self.worldgen, &self.table, squares.map(), built, self.seed, at, &mut blocks)
                }))
            });
        }
        let mut cells = facets::Cells::new(limit);
        facets::stand(&mut cells, &reach, x, z, y, &*held).map(|stood| stood.position)
    }
}
