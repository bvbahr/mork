//! A siege on made faceted ground, driven tick by tick as a server drives its own, for measuring the mobs' part of a
//! tick with every hunter in full care. Compiled only under `test-hooks`, as are the counts the sim leaves in
//! [`hooks`], so shipped server binaries carry none of it.
//!
//! The field is a square of tiles, each one scene of the faceted tests (a wall on a slope, a doorway on it, a doorway
//! on a side slope, a doorway with a low flat threshold, a bank met at a slant, a sliver whose block lies below the
//! feet), turned either way along either axis, with a pack of hunters short of it and their target, a player, behind
//! it. What the siege breaks is put back between ticks, and each pack starts over every so often. Or every tile is the
//! same one scene, which may also be one of steep ground alone ([`SCENE_NAMES`]).
//!
//! The field may stand in a wood too: a tree in every 4 m cell of it that has room for one, more than any wood of the
//! map has. Each is held where the server keeps the plants of its columns, so a step reads it as it reads any other.

use std::path::Path;
use std::time::Duration;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{ServerLocal, SharedContent};
use mork_core::movement::ActorState;
use mork_core::movement::facets::{self, CELL_VOXELS, Cells, ChunkGround, NODES, NODES_A_SIDE};
use mork_core::thread_cpu;
use mork_core::world::block::MorkBlockId;
use mork_core::world::chunk::{Blocks, air};
use mork_core::world::coords::{VOLUME, local_index};
use mork_core::world::map::Q;
use mork_core::world::plants::{CELL, CELLS_PER_COLUMN_SIDE, ColumnPlants, Plant, PlantRules};
use mork_core::world::store::ChunkStore;
use mork_core::world::voxel::Voxel;
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};

use super::{FacetGround, Job, Seat};
use crate::actors::{Actor, ActorHandle};
use crate::block::{Block, options_of};
use crate::mobs::{Mob, Target};
use crate::spacing::DoorStep;
use crate::stages::Stage;
use crate::stats::MobStates;

/// What the sim counts for the bench, process-wide: one bench runs at a time, on the thread that runs the ticks.
pub(crate) mod hooks {
    use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

    pub(crate) static WALL_STRIKES: AtomicU64 = AtomicU64::new(0);
    pub(crate) static GROUND_STRIKES: AtomicU64 = AtomicU64::new(0);
    pub(crate) static PLANT_STRIKES: AtomicU64 = AtomicU64::new(0);
    pub(crate) static DOOR_SWEEPS: AtomicU64 = AtomicU64::new(0);
    pub(crate) static STEP_SWEEPS: AtomicU64 = AtomicU64::new(0);
    /// The steps that reached the cap on a step's sweeps.
    pub(crate) static CAPPED_STEPS: AtomicU64 = AtomicU64::new(0);
    pub(crate) static STRIKE_SWEEPS: AtomicU64 = AtomicU64::new(0);
    pub(crate) static WAYS_JUDGED: AtomicU64 = AtomicU64::new(0);
    pub(crate) static THRESHOLDS: AtomicU64 = AtomicU64::new(0);
    pub(crate) static LOW_STOPS: AtomicU64 = AtomicU64::new(0);
    /// The block the built walls are of.
    pub(crate) static WALL_BLOCK: AtomicU32 = AtomicU32::new(u32::MAX);

    pub(crate) fn count(of: &AtomicU64, by: u64) {
        of.fetch_add(by, Relaxed);
    }

    pub(crate) fn strike(block: u32) {
        let of = if block == WALL_BLOCK.load(Relaxed) { &WALL_STRIKES } else { &GROUND_STRIKES };
        count(of, 1);
    }
}

/// The counts of the timed ticks, added up.
#[derive(Clone, Copy, Debug, Default)]
pub struct SiegeCounts {
    pub doors_picked: u64,
    pub doors_held: u64,
    pub doors_crossed: u64,
    pub doors_let_go: u64,
    pub wall_strikes: u64,
    pub ground_strikes: u64,
    pub plant_strikes: u64,
    pub door_sweeps: u64,
    pub step_sweeps: u64,
    pub capped_steps: u64,
    pub strike_sweeps: u64,
    pub ways_judged: u64,
    pub thresholds: u64,
    pub low_stops: u64,
    pub voxels_put_back: u64,
    /// The trees that fell and were stood up again.
    pub trees_put_back: u64,
    /// The hunters that ended a tick after another player than their scene's, or after nobody.
    pub strayed: u64,
    /// The swings begun at each scene.
    pub swings_in: [u64; SCENES],
    /// The hunters that got past the face of each scene's ground or wall, once a lap each.
    pub got_on_in: [u64; SCENES],
}

/// One timed tick, as the sim's stages had it.
#[derive(Clone, Copy, Debug)]
pub struct SiegeTick {
    /// The whole tick, and its stages.
    pub whole: Duration,
    pub cpu: [Duration; Stage::COUNT],
    pub breaks: u32,
    pub states: MobStates,
    /// The sweeps of the hunters' steps, and the steps that reached the cap.
    pub step_sweeps: u64,
    pub capped_steps: u64,
    /// The hunters that ended the tick after another player than their scene's, or after nobody.
    pub strayed: u64,
}

/// What the siege's timed window came to: each tick, and the counts over all of them.
pub struct Siege {
    pub ticks: Vec<SiegeTick>,
    pub counts: SiegeCounts,
    pub hunters: usize,
    pub trees: usize,
}

const KIND: &str = "mork.bestiary:zombie_1";
const TILES_A_SIDE: usize = 6;
const TILES: usize = 32;
const PACK: usize = 8;
const HUNTERS: usize = TILES * PACK;
/// Voxels a tile is across, and where the first tile's middle lies: every other middle is a chunk's edge.
const TILE: i32 = 24;
const FIRST_MIDDLE: i32 = -64;
/// The chunks the field covers, level and up.
const FIELD: std::ops::RangeInclusive<i32> = -5..=4;
const LEVELS: std::ops::RangeInclusive<i32> = -1..=1;
/// Ticks a pack is at its scene before it starts over.
const LAP: u64 = 240;
/// The scenes the mixed field is laid of, the first of [`SCENE_NAMES`].
pub const MIXED: usize = 6;
pub const SCENES: usize = SCENE_NAMES.len();
/// The scenes, by their numbers. The last three are steep ground with nothing built: a face straight across the way, a
/// gully with sides past the limit whose bottom rises within it, and the same gully under a roof that rises with it.
pub const SCENE_NAMES: [&str; 9] =
    ["wall", "door", "side-door", "threshold", "bank", "sliver", "face", "gully", "roofed-gully"];
const FACE: usize = 6;
const GULLY: usize = 7;
const ROOFED_GULLY: usize = 8;
/// How far over the gully's bottom its roof is, in voxels.
const ROOF: f32 = 8.0;
/// How far a tree's middle stays from a wall's blocks, in voxels: a trunk is one thick from its middle, and a zombie
/// wider than half of one passes behind it.
const TREE_TO_WALL: f32 = 2.5;
/// How far a tree's middle stays from the middle of the pack's target, in voxels.
const TREE_TO_BODY: f32 = 2.0;
/// The least between the middles of two of a pack at its start, in voxels.
const BETWEEN_BODIES: f32 = 1.4;

#[derive(Clone, Copy)]
struct Tile {
    scene: usize,
    middle: [i32; 2],
    axis: usize,
    step: i32,
    side: i32,
}

#[allow(clippy::cast_precision_loss)] // a few voxels
impl Tile {
    /// The tile numbered `number` of a field of every scene, or of `only` that one.
    fn numbered(number: usize, only: Option<usize>) -> Self {
        let at = |index: usize| FIRST_MIDDLE + TILE * i32::try_from(index).expect("few tiles");
        let turn = if only.is_some() { number % 8 } else { (number / MIXED * 3 + number % MIXED) % 8 };
        Self {
            scene: only.unwrap_or(number % MIXED),
            middle: [at(number % TILES_A_SIDE), at(number / TILES_A_SIDE)],
            axis: if turn & 1 == 0 { 0 } else { 2 },
            step: if turn & 2 == 0 { 1 } else { -1 },
            side: if turn & 4 == 0 { 1 } else { -1 },
        }
    }

    /// The world voxel of the tile's `(u, y, w)`: `u` along the hunters' way, the wall at 0, `w` across it.
    fn voxel(self, u: i32, y: i32, w: i32) -> VoxelPos {
        let turn = |local: i32, sign: i32, middle: i32| if sign > 0 { middle + local } else { middle - 1 - local };
        let mut at = [0, y, 0];
        at[self.axis] = turn(u, self.step, self.middle[self.axis / 2]);
        at[2 - self.axis] = turn(w, self.side, self.middle[1 - self.axis / 2]);
        VoxelPos::new(at[0], at[1], at[2])
    }

    /// How far along the hunters' way the voxel `at` of the world is.
    fn along(self, at: [i32; 3]) -> i32 {
        let middle = self.middle[self.axis / 2];
        if self.step > 0 { at[self.axis] - middle } else { middle - 1 - at[self.axis] }
    }

    /// The natural ground's surface, in voxels up, at the corner node of the world `(x, z)`.
    fn surface(self, x: i32, z: i32) -> f32 {
        let of = [x, z];
        let u = (self.step * (of[self.axis / 2] - self.middle[self.axis / 2])).clamp(-10, 8) as f32;
        let w = (self.side * (of[1 - self.axis / 2] - self.middle[1 - self.axis / 2])).clamp(-5, 5) as f32;
        match self.scene {
            0 | 1 => 8.625 + 0.5 * u,
            2 => 8.0 + 0.5 * w,
            // Flat in one turn, rising to the wall in the other.
            3 => 7.6 + if self.side > 0 { 0.25 * u.min(0.0) } else { 0.0 },
            4 => 8.0 + 0.5 * u + 1.5 * w,
            FACE => 8.0 + 1.5 * u.max(0.0),
            GULLY | ROOFED_GULLY => Self::bottom(u) + if u < 0.0 { 0.0 } else { w.abs() },
            _ => 8.0 + 1.7 * (u + 0.6),
        }
    }

    /// How high the gully's bottom is `u` along the way: flat where the pack starts, then up at 45 degrees.
    fn bottom(u: f32) -> f32 {
        8.0 + (u + 4.0).max(0.0)
    }

    /// The underside of the ground over the corner node of the world `(x, z)`, in voxels up, where the scene has a roof.
    fn roof(self, x: i32, z: i32) -> Option<f32> {
        (self.scene == ROOFED_GULLY).then(|| {
            let along = self.step * ([x, z][self.axis / 2] - self.middle[self.axis / 2]);
            #[allow(clippy::cast_precision_loss)] // a few voxels
            let u = along.clamp(-10, 8) as f32;
            Self::bottom(u) + ROOF
        })
    }

    /// The tree of `kind` at the corner node of the world `(x, z)`, on the ground or on the floor laid over it, if the
    /// scene has room for one there.
    fn tree(self, x: i32, z: i32, kind: u8) -> Option<Plant> {
        let at = [x as f32, z as f32];
        let goal = self.goal();
        if self.roof(x, z).is_some() || apart(at, [goal.x as f32 + 0.5, goal.z as f32 + 0.5]) < TREE_TO_BODY {
            return None;
        }
        let mut free = true;
        let mut height = self.surface(x, z);
        self.built(|block, wall| {
            let near =
                [at[0].clamp(block.x as f32, block.x as f32 + 1.0), at[1].clamp(block.z as f32, block.z as f32 + 1.0)];
            free &= !wall || apart(at, near) >= TREE_TO_WALL;
            if !wall && (block.x, block.z) == (x, z) {
                height = height.max(block.y as f32 + 1.0);
            }
        });
        let rise = [self.surface(x + 1, z) - self.surface(x, z), self.surface(x, z + 1) - self.surface(x, z)];
        #[allow(clippy::cast_possible_truncation)] // a few voxels
        let whole = |voxels: f32, parts: f32| (voxels * parts).round() as i64;
        free.then(|| Plant {
            at: [i64::from(x) * Q, i64::from(z) * Q],
            height: whole(height, Q as f32),
            steep: whole(rise[0].hypot(rise[1]), 1024.0),
            kind,
            large: false,
            look: 0,
        })
    }

    /// How far the corner node of the world `(x, z)` is from the straight way of the pack to its target, in voxels.
    fn off_the_way(self, x: i32, z: i32) -> f32 {
        let of = [x, z];
        let u = (self.step * (of[self.axis / 2] - self.middle[self.axis / 2])) as f32;
        let w = (self.side * (of[1 - self.axis / 2] - self.middle[1 - self.axis / 2])) as f32;
        apart([u, w], [u.clamp(-6.0, 5.0), 0.0])
    }

    /// Whether the voxel `at` of the world is two voxels or more past what stands before the hunters here.
    fn got_on(self, at: [i32; 3]) -> bool {
        let along = self.along(at);
        match self.scene {
            4 => {
                let across = self.side * (at[2 - self.axis] - self.middle[1 - self.axis / 2]);
                along + 3 * across >= 6
            }
            _ => along >= 2,
        }
    }

    /// Calls `lay` with each block of the tile's that is built: the wall's (`true`) and the floor's (`false`).
    fn built(self, mut lay: impl FnMut(VoxelPos, bool)) {
        let mut over = |u: std::ops::RangeInclusive<i32>,
                        y: std::ops::RangeInclusive<i32>,
                        w: std::ops::RangeInclusive<i32>,
                        wall: bool,
                        door: bool| {
            for u in u {
                for y in y.clone() {
                    for w in w.clone().filter(|w| !door || !(1..=2).contains(w)) {
                        lay(self.voxel(u, y, w), wall);
                    }
                }
            }
        };
        match self.scene {
            0 => over(0..=0, 9..=14, -6..=6, true, false),
            1 => over(0..=0, 9..=14, -6..=6, true, true),
            2 => over(0..=0, 7..=15, -6..=8, true, true),
            3 => {
                over(0..=8, 7..=7, -6..=8, false, false);
                over(0..=0, 8..=15, -6..=8, true, true);
            }
            4 => over(-8..=1, 7..=7, -6..=4, false, false),
            FACE | GULLY | ROOFED_GULLY => {}
            _ => over(-8..=-2, 7..=7, -4..=4, false, false),
        }
    }

    /// Where the hunter numbered `n` of the pack starts, as `(u, w)`.
    fn start(self, n: usize) -> (i32, i32) {
        let n = i32::try_from(n).expect("a pack");
        match self.scene {
            // The bank rises across the way too, and the floor before it is clear of it only on its low side.
            4 => (-3 - 2 * (n / 3), -5 + 2 * (n % 3)),
            5 => (-3 - 2 * (n / 3), -3 + 2 * (n % 3)),
            // On the flat before it, as nowhere in it bears a body at rest.
            GULLY | ROOFED_GULLY => (-6 - n % 2, n - 4),
            _ => (-3 - 2 * (n / 4), -3 + 2 * (n % 4)),
        }
    }

    /// The voxel the pack's target stands in, behind the scene.
    #[allow(clippy::cast_possible_truncation)]
    fn goal(self) -> VoxelPos {
        // Up the bank from its own scene's packs, which would else walk by it on its low side.
        let at = match self.scene {
            4 => self.voxel(3, 0, 4),
            GULLY | ROOFED_GULLY => self.voxel(6, 0, 0),
            _ => self.voxel(5, 0, 1),
        };
        let top = self.surface(at.x, at.z).floor() as i32 + 1;
        VoxelPos::new(at.x, top.max(8), at.z)
    }
}

/// How far apart two points across are.
fn apart(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The tile of `tiles` that the corner node of the world `(x, z)` is in, or the nearest.
fn tile_at(tiles: &[Tile], x: i32, z: i32) -> Tile {
    let index = |at: i32| {
        let from = (at - (FIRST_MIDDLE - TILE / 2)).div_euclid(TILE);
        usize::try_from(from).map_or(0, |from| from.min(TILES_A_SIDE - 1))
    };
    tiles[(index(z) * TILES_A_SIDE + index(x)).min(TILES - 1)]
}

struct Hunter {
    handle: ActorHandle,
    tile: usize,
    start: ActorState,
    holding: bool,
    crossed: bool,
    got_on: bool,
}

struct Field {
    block: Block,
    seed: u64,
    tick: u64,
    tiles: Vec<Tile>,
    targets: Vec<ActorHandle>,
    hunters: Vec<Hunter>,
    /// Each chunk of the field as it was laid.
    laid: Vec<(ChunkPos, Box<Blocks>, ChunkGround)>,
    /// The trees of each column of the field, none where it is bare.
    trees: Vec<(ColumnPos, ColumnPlants)>,
}

impl Field {
    fn new(content_dir: &Path, only: Option<usize>, trees: bool) -> Self {
        let shared = SharedContent::load(content_dir).expect("content shared loads");
        let ServerLocal { server, ramp_cap, .. } =
            ServerLocal::load(content_dir, &shared).expect("content server loads");
        let mut content = server.config();
        content.capacity.players = 2;
        content.capacity.actors = u32::try_from(HUNTERS + TILES + 8).expect("few");
        content.capacity.characters = 4;
        content.world.max_edited_chunks = 1024;
        content.world.generation_threads = 1;
        content.world.sim_reach.horizontal_m = 48;
        content.world.sim_reach.vertical_m = 16;
        content.world.load_ticks = 1;
        let mut options = options_of(&shared, &content, ramp_cap);
        if !trees {
            options.plants = None;
        }
        let rules = options.plants.clone();
        // Room for a recording, which has the stages' clocks read.
        options.stage_ticks = 1;
        let world = &options.content.world;
        let store =
            ChunkStore::new(world.terrain_seed, options.worldgen, &options.blocks, world.max_edited_chunks as usize);
        let plant_room = crate::storage::PlantRoom::of(&options.content, true);
        let plants = mork_core::world::plants::PlantRemovalStore::new(plant_room.dig, plant_room.fell);
        let seed = world.terrain_seed;
        let block = Block::from_world(&options, shared.payload(), &[], &[], store, plants, None).expect("bench world");

        let id = |name: &str| shared.blocks().id(name).expect("a block of the set");
        let (dirt, wood) = (id("mork.natural-world:dirt"), id("mork.building-blocks:wood"));
        hooks::WALL_BLOCK.store(u32::from(wood), std::sync::atomic::Ordering::Relaxed);
        let kind = shared.actors().kind_number(KIND).expect("the set has a zombie");
        assert!(block.shared.options.hunt_table.bash(kind).is_some(), "the zombie bashes");

        let tiles: Vec<Tile> = (0..TILES).map(|number| Tile::numbered(number, only)).collect();
        let mut field = Self {
            block,
            seed,
            tick: 0,
            tiles,
            targets: Vec::new(),
            hunters: Vec::new(),
            laid: Vec::new(),
            trees: Vec::new(),
        };
        field.seat_a_player();
        if let Some(rules) = &rules {
            // What grows there by nature goes before the field is laid under it.
            for column in FIELD.flat_map(|x| FIELD.map(move |z| ColumnPos { x, z })) {
                field.block.sim.residency.hold_test_plants(column, 0, ColumnPlants::EMPTY);
            }
            field.trees = Self::wood(&field.tiles, rules);
        }
        field.lay(dirt, wood);
        field.stand_trees();
        field.people(kind);
        field
    }

    /// A tick as the server runs one, then the loads it asked for and the squares handed out. Returns the CPU the whole
    /// tick took, what its stages leave out included.
    #[allow(clippy::disallowed_methods, reason = "read for the figures alone")]
    fn run_tick(&mut self) -> Duration {
        self.tick += 1;
        let Block { ref shared, ref mut sim, .. } = self.block;
        let clock = || thread_cpu::used().expect("the thread's CPU clock reads");
        let began = clock();
        sim.run_tick(shared, self.tick);
        let whole = clock().checked_sub(began).expect("the thread's CPU clock goes forward");
        for lane in &shared.lanes {
            while lane.outbox.pop().is_some() {}
        }
        while let Some(Job::Load { slot }) = shared.jobs.take() {
            shared.loads.build(
                slot as usize,
                &mut sim.generator,
                &shared.options.worldgen,
                self.seed,
                &shared.options.blocks,
            );
        }
        // Nobody else serves the table, and the sim waits for a square that is due.
        if let (Some(squares), Some(map)) = (&shared.square_table, &shared.options.map) {
            squares.make_handed(map, self.seed);
        }
        whole
    }

    /// Seats the player the ground is held around, in the middle of the field, and lets it settle.
    fn seat_a_player(&mut self) {
        let kind = self.block.shared.options.habitus_table.player_kind();
        let position = MorkPosition::of_voxel_centre([-4, 24, -4]);
        let state = ActorState { position, grounded: true, ..ActorState::default() };
        let player = self.block.sim.actors.spawn(Actor::new(kind, state)).expect("a player slot");
        (self.block.sim.clients[0].seat, self.block.sim.clients[0].actor) = (Seat::Occupied, Some(player));
        for _ in 0..2000 {
            self.run_tick();
            if self.block.sim.residency.is_settled() {
                return;
            }
        }
        panic!("the ground did not settle");
    }

    fn lay(&mut self, dirt: MorkBlockId, wood: MorkBlockId) {
        let tiles = &self.tiles;
        let chunks = FIELD.flat_map(|x| FIELD.flat_map(move |z| LEVELS.map(move |y| ChunkPos::new(x, y, z))));
        for pos in chunks.clone() {
            let low = pos.voxel(0);
            let step = |index: usize| i32::try_from(index * CELL_VOXELS).expect("small");
            let mut nodes = [0i16; NODES];
            for iy in 0..NODES_A_SIDE {
                for iz in 0..NODES_A_SIDE {
                    for ix in 0..NODES_A_SIDE {
                        let (x, y, z) = (low.x + step(ix), low.y + step(iy), low.z + step(iz));
                        let tile = tile_at(tiles, x, z);
                        #[allow(clippy::cast_precision_loss)] // a few voxels
                        let y = y as f32;
                        let under = tile.roof(x, z).map_or(f32::MIN, |roof| y - roof);
                        #[allow(clippy::cast_possible_truncation)]
                        let depth = ((tile.surface(x, z) - y).max(under) * 256.0).round() as i32;
                        let depth = depth.clamp(i32::from(i16::MIN), i32::from(i16::MAX));
                        nodes[ix + NODES_A_SIDE * (iz + NODES_A_SIDE * iy)] = i16::try_from(depth).expect("clamped");
                    }
                }
            }
            let ground = ChunkGround::new(nodes);
            let mut blocks = air();
            for ly in 0..16 {
                for lz in 0..16 {
                    for lx in 0..16 {
                        if ground.filled([lx, ly, lz]) {
                            blocks[local_index(lx, ly, lz)] = Voxel::bare(dirt).expect("a natural block");
                        }
                    }
                }
            }
            self.block.sim.residency.replace_test_chunk(pos, blocks, ground);
        }
        for number in 0..TILES {
            let Self { ref tiles, ref mut block, .. } = *self;
            tiles[number].built(|at, wall| {
                let of = if wall { wood } else { dirt };
                block.sim.edit(at, of, &block.shared).expect("room for the edit");
            });
        }
        for pos in chunks {
            let residency = &self.block.sim.residency;
            let blocks = Box::new(*residency.chunk(pos).expect("laid"));
            let ground = residency.chunk_ground(pos).expect("laid").clone();
            self.laid.push((pos, blocks, ground));
        }
    }

    /// A tree of the thickest kind for every 4 m cell of the field that has room for one, at the node of the cell that is
    /// nearest to its pack's way.
    fn wood(tiles: &[Tile], rules: &PlantRules) -> Vec<(ColumnPos, ColumnPlants)> {
        let thickest = (0..rules.kinds.len()).filter(|&kind| rules.kinds[kind].tree);
        let kind = thickest.max_by_key(|&kind| rules.kinds[kind].radius_mm).expect("the set has a tree");
        let kind = u8::try_from(kind).expect("a plant's kind");
        let side = i32::try_from(CELL).expect("small");
        let a_column = i32::try_from(CELL * CELLS_PER_COLUMN_SIDE).expect("small");
        let node = i32::try_from(CELL_VOXELS).expect("small");
        let of_column = |column: ColumnPos| {
            let mut plants = ColumnPlants::EMPTY;
            for (cell, plant) in (0..).zip(&mut plants.plants) {
                let low = [column.x * a_column + cell % 2 * side, column.z * a_column + cell / 2 * side];
                let nodes = (0..side).step_by(CELL_VOXELS).flat_map(|z| (0..side / node).map(move |x| [x * node, z]));
                *plant = nodes
                    .map(|[x, z]| (low[0] + x, low[1] + z))
                    .filter_map(|(x, z)| {
                        let tile = tile_at(tiles, x, z);
                        Some((tile.off_the_way(x, z), tile.tree(x, z, kind)?))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, tree)| tree);
            }
            (column, plants)
        };
        FIELD.flat_map(|x| FIELD.map(move |z| ColumnPos { x, z })).map(of_column).collect()
    }

    /// Stands up the trees of every column that has not all of its own. Returns how many columns that were. One that has
    /// fallen before takes blows as ever and falls no more, as its removal is on record.
    fn stand_trees(&mut self) -> u64 {
        let mut stood = 0;
        let sim = &mut self.block.sim;
        for &(column, plants) in &self.trees {
            let version = sim.plant_removals.version(column);
            if sim.residency.column_plants(column, version) != Some(plants) {
                sim.residency.hold_test_plants(column, version, plants);
                stood += 1;
            }
        }
        stood
    }

    /// Where the pack of `tile` starts: the first [`PACK`] of its places where a body can stand, and where trees take
    /// too many of them, others before the scene that are clear of those.
    #[allow(clippy::cast_precision_loss)] // a few voxels
    fn starts(&self, tile: Tile, cells: &mut Cells, reach: &facets::Reach) -> Vec<ActorState> {
        let sim = &self.block.sim;
        let ground = FacetGround::new(&sim.residency, &sim.store, sim.plants.as_deref(), &sim.plant_removals);
        let mut taken: Vec<[f32; 2]> = Vec::new();
        let mut starts = Vec::new();
        let others = (2..=8).flat_map(|back| (-6..=6).map(move |w| (-back, w)));
        for (u, w) in (0..PACK).map(|n| tile.start(n)).chain(others) {
            let place = [u as f32, w as f32];
            if starts.len() == PACK || taken.iter().any(|&other| apart(other, place) < BETWEEN_BODIES) {
                continue;
            }
            let at = tile.voxel(u, 0, w);
            if let Some(start) = facets::stand(cells, reach, at.x, at.z, 0..16, &ground) {
                taken.push(place);
                starts.push(start);
            }
        }
        assert_eq!(starts.len(), PACK, "places for the pack at {:?}, scene {}", tile.middle, tile.scene);
        starts
    }

    fn people(&mut self, kind: u8) {
        let player_kind = self.block.shared.options.habitus_table.player_kind();
        let reach = self.block.sim.facet_reaches[usize::from(kind)].expect("a zombie walks on facets");
        let mut cells = Cells::new(self.block.sim.facet_cells.limit());
        for number in 0..TILES {
            let tile = self.tiles[number];
            let position = MorkPosition::of_voxel_centre([tile.goal().x, tile.goal().y, tile.goal().z]);
            let state = ActorState { position, grounded: true, ..ActorState::default() };
            let target = self.block.sim.actors.spawn(Actor::new(player_kind, state)).expect("a target's slot");
            self.targets.push(target);
            for start in self.starts(tile, &mut cells, &reach) {
                let shared = &self.block.shared;
                let sight = shared.options.sight_table.spec(kind).copied();
                let hunt = shared.options.hunt_table.of(kind);
                let tick_hz = shared.options.content.tick_hz;
                let sim = &mut self.block.sim;
                let handle = sim.actors.spawn(Actor::new(kind, start)).expect("a mob's slot");
                sim.mobs.insert(handle, Mob::new(sight, hunt, tick_hz, None, None, sim.ran));
                self.hunters.push(Hunter {
                    handle,
                    tile: number,
                    start,
                    holding: false,
                    crossed: false,
                    got_on: false,
                });
            }
        }
    }

    /// Keeps every hunter on its target, and where the packs run `in_laps` puts back what has broken and starts over
    /// the packs whose lap is done. Without laps what breaks stays broken and every hunter goes on from where it got.
    /// Returns the voxels put back, and the columns whose trees were stood up again.
    fn put_back(&mut self, in_laps: bool) -> [u64; 2] {
        let mut back = 0;
        for index in (0..self.laid.len()).filter(|_| in_laps) {
            let pos = self.laid[index].0;
            let held = self.block.sim.residency.chunk(pos).expect("the field stays held");
            if held == &*self.laid[index].1 {
                continue;
            }
            let changed: Vec<usize> = (0..VOLUME).filter(|&at| held[at] != self.laid[index].1[at]).collect();
            for at in changed {
                let block = self.laid[index].1[at].block();
                let Block { ref shared, ref mut sim, .. } = self.block;
                sim.edit(pos.voxel(at), block, shared).expect("room for the edit");
                back += 1;
            }
            let (_, ref blocks, ref ground) = self.laid[index];
            self.block.sim.residency.replace_test_chunk(pos, blocks.clone(), ground.clone());
        }
        // After the blocks, as a tree falls with the one under it. (Without laps one that falls takes its column's others
        // along, since the server then works out what grows there by nature.)
        let stood = if in_laps { self.stand_trees() } else { 0 };
        for hunter in &mut self.hunters {
            let sim = &mut self.block.sim;
            if in_laps && (self.tick + 7 * hunter.tile as u64).is_multiple_of(LAP) {
                sim.actors.get_mut(hunter.handle).expect("a hunter").state = hunter.start;
                *sim.mobs.door_mut(hunter.handle) = DoorStep::NONE;
                (hunter.holding, hunter.crossed, hunter.got_on) = (false, false, false);
            }
            let (goal, player) = (self.tiles[hunter.tile].goal(), self.targets[hunter.tile]);
            let hunt = sim.mobs.get_mut(hunter.handle).expect("a mob").hunt.as_mut().expect("hunts");
            match hunt.target {
                Some(ref mut target) if target.handle == player => target.ticks_unseen = 0,
                _ => {
                    let last_seen = MorkPosition::of_voxel_centre([goal.x, goal.y, goal.z]);
                    hunt.target = Some(Target { handle: player, last_seen, ticks_unseen: 0 });
                }
            }
        }
        [back, stood]
    }

    /// Adds what the tick just run did to `counts`.
    fn count(&mut self, counts: &mut SiegeCounts) {
        use std::sync::atomic::Ordering::Relaxed;

        for hunter in &mut self.hunters {
            let holding = self.block.sim.mobs.door_mut(hunter.handle).is_holding();
            counts.doors_picked += u64::from(holding && !hunter.holding);
            counts.doors_let_go += u64::from(!holding && hunter.holding);
            counts.doors_held += u64::from(holding);
            hunter.holding = holding;
            let after = self.block.sim.mobs.get_mut(hunter.handle).and_then(|mob| mob.hunt.as_ref()?.target);
            counts.strayed += u64::from(after.is_none_or(|after| after.handle != self.targets[hunter.tile]));
            let tile = self.tiles[hunter.tile];
            let actor = self.block.sim.actors.get(hunter.handle).expect("a hunter");
            let at = actor.state.position.voxel();
            let swung = actor.last_deed.is_some_and(|done| done.tick == self.block.sim.ran);
            counts.swings_in[tile.scene] += u64::from(swung);
            if !hunter.got_on && tile.got_on(at) {
                hunter.got_on = true;
                counts.got_on_in[tile.scene] += 1;
            }
            if (1..=3).contains(&tile.scene) && !hunter.crossed && tile.along(at) >= 2 {
                hunter.crossed = true;
                counts.doors_crossed += 1;
            }
        }
        for (of, into) in [
            (&hooks::WALL_STRIKES, &mut counts.wall_strikes),
            (&hooks::GROUND_STRIKES, &mut counts.ground_strikes),
            (&hooks::PLANT_STRIKES, &mut counts.plant_strikes),
            (&hooks::DOOR_SWEEPS, &mut counts.door_sweeps),
            (&hooks::STEP_SWEEPS, &mut counts.step_sweeps),
            (&hooks::CAPPED_STEPS, &mut counts.capped_steps),
            (&hooks::STRIKE_SWEEPS, &mut counts.strike_sweeps),
            (&hooks::WAYS_JUDGED, &mut counts.ways_judged),
            (&hooks::THRESHOLDS, &mut counts.thresholds),
            (&hooks::LOW_STOPS, &mut counts.low_stops),
        ] {
            *into += of.swap(0, Relaxed);
        }
    }
}

/// Lays the siege on `content_dir`'s content, of the mixed scenes or of `only` one, in a wood if `trees`, runs `warmup`
/// ticks and then `timed` ticks whose stages and counts are kept.
pub fn run(content_dir: &Path, only: Option<usize>, trees: bool, warmup: u32, timed: u32, in_laps: bool) -> Siege {
    let mut field = Field::new(content_dir, only, trees);
    let mut counts = SiegeCounts::default();
    for _ in 0..warmup {
        field.put_back(in_laps);
        field.run_tick();
        field.count(&mut SiegeCounts::default());
    }
    assert!(field.block.shared.stats.record_stages(), "room for the window's stages");
    let mut ticks = Vec::with_capacity(timed as usize);
    for _ in 0..timed {
        let [back, stood] = field.put_back(in_laps);
        let before = field.block.sim.states;
        let whole = field.run_tick();
        let sim = &field.block.sim;
        let (cpu, breaks, states) = (sim.laps.cpu(), sim.laps.bashes().breaks, sim.states.since(&before));
        let [sweeps, capped, strayed] = [counts.step_sweeps, counts.capped_steps, counts.strayed];
        field.count(&mut counts);
        ticks.push(SiegeTick {
            whole,
            cpu,
            breaks,
            states,
            step_sweeps: counts.step_sweeps - sweeps,
            capped_steps: counts.capped_steps - capped,
            strayed: counts.strayed - strayed,
        });
        counts.voxels_put_back += back;
        counts.trees_put_back += stood;
    }
    let trees = field.trees.iter().map(|(_, plants)| plants.plants.iter().flatten().count()).sum();
    Siege { ticks, counts, hunters: field.hunters.len(), trees }
}
