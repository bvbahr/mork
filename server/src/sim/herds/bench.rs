//! Direct harness for measuring the herd unfolding pass (`Sim::step_herds`) in isolation from
//! networking and chunk streaming. Compiled only under `test-hooks` so shipped server binaries
//! carry none of it.

use std::path::Path;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{HerdSeed, ServerConfig, ServerLocal, SharedContent};
use mork_core::movement::SKIN;
use mork_core::movement::{ActorState, MorkMovementMode};
use mork_core::world::block::AIR;
use mork_core::world::coords::{CHUNK_EDGE_METRES, SHIFT, VOXEL_METRES};
use mork_core::world::ground::TestSquares;
use mork_core::world::light::NO_TOP;
use mork_core::world::map::square_of;
use mork_core::world::store::ChunkStore;
use mork_core::world::worldgen::PointReader;
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};

use super::unfold::{Landing, PlayerPositions, gather_bodies, overlaps_any_body, position_at_ground, spiral_offset};
pub use super::unfold::{MAX_READS_PER_SPOT, MAX_READS_PER_TICK, MAX_TRIES_PER_TICK, UnfoldTick};
use super::{HERD_UNITS_PER_METRE, HerdPos, SearchProgress, cost};
use crate::actors::Actor;
pub use crate::actors::ActorHandle;
use crate::block::{Block, options_of};
use crate::sim::reduced::{GroundCheck, Prepared};
use crate::stats::HerdStats;

/// What a tick of the faceted pass may spend, and the parts the bench's cases reckon with.
pub const FACET_TICK_CAP: u32 = cost::TICK_CAP;
pub const FACET_HOUSE_CHUNK: u32 = cost::HOUSE_CHUNK;
/// A try on ready ground at its dearest, its body let down: on four ground cells, the most a zombie lies on.
pub const FACET_READY_TRY: u32 = cost::TRY + cost::ground(4) + cost::READY + cost::let_down(4);

/// Self-contained server block driving `Sim::step_herds` directly for cost measurements.
pub struct HerdBench {
    pub(in crate::sim) block: Block,
    /// The players `gather` last gathered, for `first_checks`.
    players: Option<PlayerPositions>,
    actor_tick: u64,
    /// The squares [`Self::hold_square`] has put in the table.
    held: Vec<[i64; 2]>,
}

impl HerdBench {
    /// Allocates a world from `content_dir`, mutated by `configure`, seeded with `seeds`.
    pub fn new(
        content_dir: &Path,
        configure: impl FnOnce(&mut ServerConfig),
        seeds: &[HerdSeed],
        secret_seed: u64,
    ) -> Self {
        let shared = SharedContent::load(content_dir).expect("content shared loads");
        let ServerLocal { server, ramp_cap, .. } =
            ServerLocal::load(content_dir, &shared).expect("content server loads");
        let mut content = server.config();
        configure(&mut content);
        let mut options = options_of(&shared, &content, ramp_cap);
        options.secret_seed = secret_seed;
        let world = &options.content.world;
        let store =
            ChunkStore::new(world.terrain_seed, options.worldgen, &options.blocks, world.max_edited_chunks as usize);
        let plant_room = crate::storage::PlantRoom::of(&options.content, options.worldgen.is_faceted());
        let plants = mork_core::world::plants::PlantRemovalStore::new(plant_room.dig, plant_room.fell);
        let block =
            Block::from_world(&options, shared.payload(), &[], seeds, store, plants, None).expect("bench world");
        Self { block, players: None, actor_tick: 0, held: Vec::new() }
    }

    /// Spawns a player actor at whole-metre horizontal coordinates `(x_m, z_m)`.
    pub fn spawn_player(&mut self, x_m: i32, z_m: i32) -> ActorHandle {
        let player_kind = self.block.shared.options.habitus_table.player_kind();
        let state = standing_state(HerdPos::from_metres(x_m, z_m).to_position());
        self.block.sim.actors.spawn(Actor::new(player_kind, state)).expect("player slot free")
    }

    /// Spawns a live mob of `kind` (without a herd owner) at `(x_m, z_m)`.
    pub fn spawn_mob(&mut self, kind: u8, x_m: i32, z_m: i32) -> ActorHandle {
        let state = standing_state(HerdPos::from_metres(x_m, z_m).to_position());
        self.block.sim.register_mob(&self.block.shared, kind, None, |_, _, _, _| Ok(state)).expect("mob slot free")
    }

    /// Spawns a live mob of `kind` belonging to the herd at `herd_index` at `(x_m, z_m)`.
    pub fn spawn_herded_mob(&mut self, kind: u8, herd_index: usize, x_m: i32, z_m: i32) -> ActorHandle {
        let herd_id = self.block.sim.herds.as_ref().expect("herds present").rows[herd_index].id;
        let state = standing_state(HerdPos::from_metres(x_m, z_m).to_position());
        self.block
            .sim
            .register_mob(&self.block.shared, kind, Some(herd_id), |_, _, _, _| Ok(state))
            .expect("mob slot free")
    }

    /// Sets `away_looks` on the live mob `handle` to prepare a folding tick without running a full
    /// `fold_after_s` wait between timed ticks.
    pub fn set_away_looks(&mut self, handle: ActorHandle, looks: u32) {
        self.block.sim.mobs.get_mut(handle).expect("live mob").away_looks = looks;
    }

    /// Advances the actor table past despawn holds so slots freed by folding can be reclaimed
    /// between timed ticks.
    pub fn advance_past_holds(&mut self) {
        self.actor_tick += u64::from(self.block.shared.options.content.expiry_ticks()) + 1;
        self.block.sim.actors.begin_tick(self.actor_tick);
    }

    /// Sets the folded count of the herd at `herd_index` between timed ticks.
    pub fn set_herd_folded(&mut self, herd_index: usize, folded: u16) {
        let herd = &mut self.block.sim.herds.as_mut().expect("herds present").rows[herd_index];
        herd.folded = folded;
    }

    /// Moves the herd at `herd_index` to `(x_m, z_m)` with zero folded members between timed ticks.
    pub fn reset_herd_empty(&mut self, herd_index: usize, x_m: i32, z_m: i32) {
        let place = HerdPos::from_metres(x_m, z_m);
        let herd = &mut self.block.sim.herds.as_mut().expect("herds present").rows[herd_index];
        herd.place = place;
        herd.home = place;
        herd.goal = place;
        herd.folded = 0;
    }

    /// Resets the folding look phase back to slot 0 between timed ticks.
    pub fn reset_look_phase(&mut self) {
        self.block.sim.herds.as_mut().expect("herds present").look_phase = 0;
    }

    /// Starts every herd on a drawn trip whose goal lies at least `min_distance_m` from its
    /// current place, so travel measurements step all herds throughout the timed window.
    pub fn start_all_travelling(&mut self, min_distance_m: i32) {
        let secret_seed = self.block.shared.options.secret_seed;
        let tick_hz = self.block.shared.options.content.tick_hz;
        let herd_table = &self.block.shared.options.herd_table;
        let min_um = i128::from(min_distance_m) * i128::from(HERD_UNITS_PER_METRE);
        let min_sq = min_um * min_um;
        let herds = self.block.sim.herds.as_mut().expect("herds present");
        for herd in &mut herds.rows {
            let kind_herd = herd_table.of(herd.kind).expect("herd kind has herd");
            assert!(
                min_distance_m >= 0 && f64::from(min_distance_m) < f64::from(kind_herd.roam_radius_m),
                "min_distance_m ({min_distance_m}) must lie inside roam_radius_m ({})",
                kind_herd.roam_radius_m
            );
            loop {
                herd.trips = herd.trips.checked_add(1).unwrap_or(1);
                let (goal, _) =
                    super::travel::draw_trip(secret_seed, herd.id, herd.trips, herd.home, kind_herd, tick_hz);
                let dx = i128::from(goal.x) - i128::from(herd.place.x);
                let dz = i128::from(goal.z) - i128::from(herd.place.z);
                if dx * dx + dz * dz >= min_sq {
                    herd.goal = goal;
                    herd.rest_ticks = 0;
                    break;
                }
            }
        }
    }

    /// Current horizontal coordinates `(x_um, z_um)` of the herd at `herd_index`, in micrometres.
    pub fn herd_place(&self, herd_index: usize) -> (i64, i64) {
        let place = self.block.sim.herds.as_ref().expect("herds present").rows[herd_index].place;
        (place.x, place.z)
    }

    /// Edits one voxel of `chunk` to a block distinct from what it holds, ensuring `chunk` enters
    /// the edited-chunk table.
    pub fn ensure_edited_chunk(&mut self, chunk: ChunkPos) -> bool {
        let at = chunk.voxel(0);
        let before = self.block.sim.store.voxel(at).block();
        let target = if before == AIR { self.block.shared.options.worldgen.rock } else { AIR };
        self.block.sim.edit(at, target, &self.block.shared).expect("edited chunk room").is_some()
    }

    /// Despawns every live mob and advances the actor table past despawn holds so slots are free
    /// again without leaving any stale hold.
    pub fn clear_mobs_and_holds(&mut self) {
        let mut handles = Vec::new();
        for (handle, _) in self.block.sim.actors.iter() {
            if self.block.sim.mobs.is_mob(handle.id) {
                handles.push(handle);
            }
        }
        for handle in handles {
            self.block.sim.despawn_mob(handle).expect("live mob despawns");
        }
        self.actor_tick += u64::from(self.block.shared.options.content.expiry_ticks()) + 1;
        self.block.sim.actors.begin_tick(self.actor_tick);
    }

    /// Shifts every live player and every herd line by `delta_m` metres along `+z` (a whole number
    /// of chunks) and refills each herd to `folded`, keeping `near_radius_m` active while moving
    /// all herds onto fresh worldgen cells.
    pub fn shift_z_and_refill(&mut self, delta_m: i32, folded: u16) {
        #[allow(clippy::cast_possible_wrap, reason = "chunk edge in metres is 8")]
        let edge_m = CHUNK_EDGE_METRES as i32;
        assert_eq!(delta_m % edge_m, 0, "z shift must be whole chunks");
        let delta_chunks = delta_m / edge_m;
        let player_kind = self.block.shared.options.habitus_table.player_kind();
        let mut player_handles = Vec::new();
        for (handle, actor) in self.block.sim.actors.iter() {
            if actor.kind == player_kind {
                player_handles.push(handle);
            }
        }
        for handle in player_handles {
            if let Some(actor) = self.block.sim.actors.get_mut(handle) {
                actor.state.position.chunk[2] += delta_chunks;
            }
        }
        let shift_um = i64::from(delta_m) * HERD_UNITS_PER_METRE;
        if let Some(herds) = self.block.sim.herds.as_mut() {
            for herd in &mut herds.rows {
                herd.place.z += shift_um;
                herd.folded = folded;
                herd.wait_ticks = 0;
                herd.quiet_ticks = 0;
            }
        }
    }

    /// Puts `square` in the table, made on this thread, where it is not there: a case holds what it reads, as
    /// nobody here asks.
    pub fn hold_square(&mut self, square: [i64; 2]) {
        if !self.square_there(square) {
            self.block.sim.hold_square(&self.block.shared, square);
            assert!(self.square_there(square), "the table has no slot for {square:?}");
            self.held.push(square);
        }
    }

    /// Takes out of the table what [`Self::hold_square`] put in it.
    pub fn drop_squares(&mut self) {
        for square in self.held.drain(..) {
            self.block.sim.drop_square(square);
        }
    }

    #[must_use]
    pub fn square_there(&self, square: [i64; 2]) -> bool {
        self.block.sim.store.square_there(square)
    }

    /// A store of a faceted world's map squares of its own, which a case surveys the map by.
    pub fn squares(&self) -> TestSquares {
        crate::block::surveyed_squares(&self.block.shared.options)
    }

    /// Puts the herd at `herd_index` at whole metres with `folded` members, at rest and to start its
    /// search anew.
    pub fn set_herd(&mut self, herd_index: usize, x_m: i32, z_m: i32, folded: u16) {
        let place = HerdPos::from_metres(x_m, z_m);
        let herd = &mut self.block.sim.herds.as_mut().expect("herds present").rows[herd_index];
        (herd.place, herd.home, herd.goal) = (place, place, place);
        herd.folded = folded;
        herd.search = SearchProgress::ZERO;
        herd.wait_ticks = 0;
        herd.quiet_ticks = 0;
    }

    /// Makes the next tick serve the herds from the first line on, with no try held.
    pub fn restart_round(&mut self) {
        let herds = self.block.sim.herds.as_mut().expect("herds present");
        (herds.last_served, herds.held) = (None, None);
    }

    /// The chunks and plant columns, lowest and highest of each, of the try the faceted pass holds.
    #[must_use]
    pub fn held_box(&self) -> Option<((ChunkPos, ChunkPos), (ColumnPos, ColumnPos))> {
        let herds = self.block.sim.herds.as_ref().expect("herds present");
        herds.held.map(|held| {
            let kind = herds.get(held.horde).expect("a held try's horde has its line").kind;
            let step_box = self.block.sim.step_boxes[usize::from(kind)].expect("herd kind has step box");
            (step_box.chunks(&held.state.position), step_box.plant_columns(&held.state.position))
        })
    }

    /// The line whose try the faceted pass holds for the next tick.
    #[must_use]
    pub fn held_line(&self) -> Option<usize> {
        let herds = self.block.sim.herds.as_ref().expect("herds present");
        herds.held.and_then(|held| herds.row_index(held.horde))
    }

    pub fn move_player(&mut self, player: ActorHandle, x_m: i32, z_m: i32) {
        let actor = self.block.sim.actors.get_mut(player).expect("live player");
        actor.state.position = HerdPos::from_metres(x_m, z_m).to_position();
    }

    /// As [`Self::clear_mobs_and_holds`], but leaves the mobs in `keep` standing.
    pub fn clear_mobs_but(&mut self, keep: &[ActorHandle]) {
        let mut handles = Vec::new();
        for (handle, _) in self.block.sim.actors.iter() {
            if self.block.sim.mobs.is_mob(handle.id) && !keep.contains(&handle) {
                handles.push(handle);
            }
        }
        for handle in handles {
            self.block.sim.despawn_mob(handle).expect("live mob despawns");
        }
        self.advance_past_holds();
    }

    /// Chunks the faceted tier has built since the start, those of them that hold part of a building,
    /// and the plant columns it has built.
    pub fn facet_builds(&mut self) -> (u64, u64, u64) {
        self.block.sim.reduced.faceted_mut().expect("faceted world").built()
    }

    /// Makes these chunks and plant columns cold again in the faceted tier's caches, which stay as
    /// full as they were.
    pub fn make_facets_cold(&mut self, chunks: &[ChunkPos], columns: &[ColumnPos]) {
        self.block.sim.reduced.faceted_mut().expect("faceted world").make_cold(chunks, columns);
    }

    pub fn facet_caches_full(&mut self) -> bool {
        self.block.sim.reduced.faceted_mut().expect("faceted world").caches_full()
    }

    /// Asks the faceted tier for the chunks in `low..=high` (none where `high.y` is under `low.y`)
    /// and the plant column, by the call the pass makes, their squares held; returns how many chunks
    /// and plant columns it built.
    pub fn prepare_facets(&mut self, low: ChunkPos, high: ChunkPos, column: ColumnPos) -> (u32, u32) {
        let options = &self.block.shared.options;
        let sim = &mut self.block.sim;
        let prepared = sim.reduced.faceted_mut().expect("faceted world").prepare(
            low,
            high,
            (column, column),
            &sim.residency,
            &sim.store,
            &options.blocks,
            options.plants.as_deref(),
            &sim.plant_removals,
            false,
        );
        let Prepared::Ready { chunks_built, plants_built, .. } = prepared else {
            panic!("the squares round {low:?} are warm");
        };
        (chunks_built, plants_built)
    }

    /// Fills the faceted tier's caches with chunks and plant columns from `from` on, in rows of 64
    /// east and south of it, and holds the squares they are in.
    pub fn fill_facet_caches(&mut self, from: ChunkPos) {
        for i in 0..1 << 14 {
            if self.facet_caches_full() {
                return;
            }
            let chunk = ChunkPos::new(from.x + i % 64, from.y, from.z + i / 64);
            self.hold_square(square_of(chunk));
            self.prepare_facets(chunk, chunk, ColumnPos::new(chunk.x, chunk.z));
        }
        panic!("the caches did not fill");
    }

    /// Gathers the players and the bodies, as the pass does once a tick.
    pub fn gather(&mut self) {
        let sim = &mut self.block.sim;
        let habitus_table = &self.block.shared.options.habitus_table;
        self.players = Some(PlayerPositions::gather(&sim.actors, habitus_table.player_kind()));
        let bodies = &mut sim.herds.as_mut().expect("herds present").bodies;
        gather_bodies(&sim.actors, habitus_table, bodies);
    }

    /// A try's first checks for a herd of `kind` at these metres, by what `gather` last gathered:
    /// whether a player is near, a body overlaps, or an edited chunk is within the margin.
    pub fn first_checks(&mut self, kind: u8, at: [f64; 2]) -> [bool; 3] {
        let options = &self.block.shared.options;
        let sim = &self.block.sim;
        let spot = herd_pos(at).to_position();
        let players = self.players.as_ref().expect("gathered before");
        let herds = sim.herds.as_ref().expect("herds present");
        let radius = options.habitus_table.of(kind).expect("habitus").radius;
        #[allow(clippy::cast_precision_loss, reason = "whole metres in the hundreds")]
        let reach = options.content.world.interest.horizontal_m as f32;
        [
            players.any_within(&spot, reach),
            overlaps_any_body(&herds.bodies, &spot, radius),
            sim.store.has_edited_chunk_within(&spot, herds.limits.edited_margin_m),
        ]
    }

    /// The height the pass asks of the ground at these metres, for a herd of `kind`.
    pub fn ground_y(&mut self, kind: u8, at: [f64; 2]) -> Option<i32> {
        let habitus = self.block.shared.options.habitus_table.of(kind).expect("habitus");
        self.block.sim.unfold_ground_y(&herd_pos(at).to_position(), habitus, &self.block.shared)
    }

    /// The state the pass lets down at these metres, which the ground is asked for.
    pub fn body_over(&mut self, kind: u8, at: [f64; 2]) -> ActorState {
        let y = self.ground_y(kind, at).expect("the square is warm");
        standing_state(position_at_ground(&herd_pos(at).to_position(), y))
    }

    /// The state the pass lets down at these metres, with the chunks and columns it needs readied.
    pub fn ready_body(&mut self, kind: u8, at: [f64; 2]) -> ActorState {
        let state = self.body_over(kind, at);
        self.ready(kind, &state);
        state
    }

    /// Readies the chunks and columns `state` needs.
    pub fn ready(&mut self, kind: u8, state: &ActorState) {
        let there = self.block.sim.ready_faceted(&self.block.shared, kind, state);
        assert!(there, "the squares of a readied body are warm");
    }

    /// Lets the readied body down and registers it if it stands, which is returned.
    pub fn let_down(&mut self, kind: u8, state: ActorState) -> bool {
        let (verdict, landed) = self.landing(kind, &state);
        let stands = matches!(verdict, GroundCheck::Clear);
        if stands {
            self.block
                .sim
                .register_mob(&self.block.shared, kind, None, |_, _, _, _| Ok(landed))
                .expect("mob slot free");
        }
        stands
    }

    /// Where the readied body lands, and whether it stands there.
    pub(in crate::sim) fn landed(&mut self, kind: u8, state: &ActorState) -> (bool, ActorState) {
        let (verdict, landed) = self.landing(kind, state);
        (matches!(verdict, GroundCheck::Clear), landed)
    }

    fn landing(&mut self, kind: u8, state: &ActorState) -> (GroundCheck, ActorState) {
        let landing = self.block.sim.let_down_faceted(&self.block.shared, kind, state, &mut { u32::MAX });
        let Landing::Let(verdict, landed) = landing else { panic!("the squares of a readied body are warm") };
        (verdict, landed)
    }

    /// The chunks, lowest and highest, the pass asks for at a spot of a `kind` at these metres,
    /// whose squares are warm.
    #[must_use]
    pub fn spot_chunks(&self, kind: u8, x_m: i32, z_m: i32) -> (ChunkPos, ChunkPos) {
        let options = &self.block.shared.options;
        let radius = options.habitus_table.of(kind).expect("habitus").radius;
        let mut position = HerdPos::from_metres(x_m, z_m).to_position();
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "a column of the world")]
        let column = |at: i32, side: f32| ((at as f32 + side) / VOXEL_METRES).floor() as i32;
        let top = (column(z_m, SKIN - radius)..=column(z_m, radius - SKIN))
            .flat_map(|z| (column(x_m, SKIN - radius)..=column(x_m, radius - SKIN)).map(move |x| (x, z)))
            .map(|(x, z)| self.block.sim.store.land_top(x, z, |b| options.blocks.solid(b)))
            .max()
            .expect("a body covers a column");
        assert_ne!(top, NO_TOP, "the square at {x_m}, {z_m} is warm");
        // As the pass starts a body: two voxels over the land.
        let start = top + 2;
        position.chunk[1] = start >> SHIFT;
        #[allow(clippy::cast_precision_loss, reason = "a voxel within its chunk")]
        let local = start.rem_euclid(1 << SHIFT) as f32;
        position.offset[1] = local * VOXEL_METRES + SKIN;
        self.block.sim.step_boxes[usize::from(kind)].expect("step box").chunks(&position)
    }

    /// Where the search of a herd at whole metres first tries, in metres.
    #[must_use]
    pub fn first_spot(&self, x_m: i32, z_m: i32) -> [f64; 2] {
        let limits = self.block.sim.herds.as_ref().expect("herds present").limits;
        let (dx, dz) = spiral_offset(SearchProgress::ZERO, &limits);
        [f64::from(x_m) + f64::from(dx), f64::from(z_m) + f64::from(dz)]
    }

    /// Runs only the unfolding pass for one tick.
    pub fn step_herds(&mut self) -> UnfoldTick {
        self.block.sim.step_herds(&self.block.shared)
    }

    pub fn stats(&self) -> HerdStats {
        self.block.sim.herd_stats()
    }

    pub fn herd_count(&self) -> usize {
        self.block.sim.herds.as_ref().map_or(0, |herds| herds.rows.len())
    }

    pub fn live_actors(&self) -> usize {
        self.block.sim.actors.iter().count()
    }

    pub fn edited_chunks(&self) -> usize {
        self.block.sim.store.edited_chunks()
    }
}

/// Distant player positions and natural cave-mouth herd centers found for the blocked-ground case.
pub struct BlockedHerds {
    pub players: Vec<(i32, i32)>,
    pub herds: Vec<(i32, i32)>,
}

/// Finds `players` distant player coordinates (10 km+ apart) and `players * herds_per_player`
/// natural open-land cave-mouth herd centers (interleaved by player) on `content_dir`'s unmodified
/// worldgen where every spiral spot within `near_radius_m` fails `check_standing` with `NoGround`
/// after reading the full body and footing.
pub fn find_blocked_herds(
    content_dir: &Path,
    kind: u8,
    players: usize,
    herds_per_player: usize,
    near_radius_m: u32,
    min_dist_m: i32,
    max_dist_m: i32,
) -> BlockedHerds {
    let candidates = (0..2_000_i32).map(|region| (region * 10_000, 0));
    scan_blocked_candidates(
        content_dir,
        kind,
        players,
        herds_per_player,
        near_radius_m,
        min_dist_m..=max_dist_m,
        candidates,
    )
}

/// Like [`find_blocked_herds`], searching a 1 km 2D grid inside `0..=max_coord_m` on both axes so
/// every player and nearby site fits within validated server spawn bounds (`MAX_SPAWN_VOXELS`).
pub fn find_blocked_herds_within(
    content_dir: &Path,
    kind: u8,
    players: usize,
    herds_per_player: usize,
    near_radius_m: u32,
    dist_m: std::ops::RangeInclusive<i32>,
    max_coord_m: i32,
) -> BlockedHerds {
    const STEP_M: i32 = 1_000;
    let cols = (max_coord_m / STEP_M).max(0);
    let candidates = (0..=cols).flat_map(move |rz| (0..=cols).map(move |rx| (rx * STEP_M, rz * STEP_M)));
    scan_blocked_candidates(content_dir, kind, players, herds_per_player, near_radius_m, dist_m, candidates)
}

fn scan_blocked_candidates(
    content_dir: &Path,
    kind: u8,
    players: usize,
    herds_per_player: usize,
    near_radius_m: u32,
    dist_m: std::ops::RangeInclusive<i32>,
    candidates: impl IntoIterator<Item = (i32, i32)>,
) -> BlockedHerds {
    let (min_dist_m, max_dist_m) = (*dist_m.start(), *dist_m.end());
    let shared = SharedContent::load(content_dir).expect("content shared loads");
    let ServerLocal { server, .. } = ServerLocal::load(content_dir, &shared).expect("content server loads");
    let worldgen = shared.worldgen();
    let terrain_seed = server.config().world.terrain_seed;
    let blocks = shared.table();
    let habitus_table = shared.actors().habitus_table();
    let habitus = habitus_table.of(kind).expect("kind has habitus");
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "small near radius and habitus dimensions"
    )]
    let pad_vox = ((near_radius_m as f32 + habitus.radius) / VOXEL_METRES).ceil() as i32;
    #[allow(clippy::cast_possible_truncation, reason = "small body height in voxels")]
    let body_vox = (habitus.height / VOXEL_METRES).ceil() as i32 + 1;

    let mut reader = PointReader::new(worldgen, terrain_seed);
    let mut player_places = Vec::with_capacity(players);
    let mut by_player: Vec<Vec<(i32, i32)>> = Vec::with_capacity(players);

    for (player_east, player_south) in candidates {
        if player_places.len() == players {
            break;
        }
        let mut found: Vec<(i32, i32)> = Vec::with_capacity(herds_per_player);
        'scan: for dz_m in (-max_dist_m..=max_dist_m).step_by(2) {
            for dx_m in (-max_dist_m..=max_dist_m).step_by(2) {
                let dist = dx_m.abs().max(dz_m.abs());
                if dist < min_dist_m || dist > max_dist_m {
                    continue;
                }
                let herd_east = player_east + dx_m;
                let herd_south = player_south + dz_m;
                if found.iter().any(|&(ox, oz)| (herd_east - ox).abs().max((herd_south - oz).abs()) < 6) {
                    continue;
                }
                if is_all_air_patch(&mut reader, &blocks, herd_east, herd_south, pad_vox, body_vox) {
                    found.push((herd_east, herd_south));
                    if found.len() == herds_per_player {
                        break 'scan;
                    }
                }
            }
        }
        if found.len() == herds_per_player {
            player_places.push((player_east, player_south));
            by_player.push(found);
        }
    }
    assert_eq!(
        player_places.len(),
        players,
        "found only {} of {players} regions with {herds_per_player} natural cave-mouth patches",
        player_places.len()
    );

    // Interleave by player so consecutive round-robin tries jump across candidate cells.
    let mut herds = Vec::with_capacity(players * herds_per_player);
    for slot in 0..herds_per_player {
        for group in &by_player {
            herds.push(group[slot]);
        }
    }
    BlockedHerds { players: player_places, herds }
}

fn is_all_air_patch(
    reader: &mut PointReader,
    blocks: &mork_core::world::block::MorkBlockTable,
    east_m: i32,
    south_m: i32,
    pad_vox: i32,
    body_vox: i32,
) -> bool {
    let vx0 = east_m * 2;
    let vz0 = south_m * 2;
    let h0 = reader.ground_height(vx0, vz0);
    if blocks.solid(reader.block(VoxelPos::new(vx0, h0, vz0))) {
        return false;
    }
    let mut h_min = h0;
    let mut h_max = h0;
    for dvz in -pad_vox..=pad_vox {
        for dvx in -pad_vox..=pad_vox {
            let vx = vx0 + dvx;
            let vz = vz0 + dvz;
            let h = reader.ground_height(vx, vz);
            if blocks.solid(reader.block(VoxelPos::new(vx, h, vz))) {
                return false;
            }
            h_min = h_min.min(h);
            h_max = h_max.max(h);
        }
    }
    for dvz in -pad_vox..=pad_vox {
        for dvx in -pad_vox..=pad_vox {
            let vx = vx0 + dvx;
            let vz = vz0 + dvz;
            for y in h_min..=(h_max + body_vox) {
                if blocks.solid(reader.block(VoxelPos::new(vx, y, vz))) {
                    return false;
                }
            }
        }
    }
    true
}

/// The place these metres name, to the herds' unit.
fn herd_pos([x_m, z_m]: [f64; 2]) -> HerdPos {
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "a place in the world")]
    let units = |metres: f64| (metres * HERD_UNITS_PER_METRE as f64).round() as i64;
    HerdPos { x: units(x_m), z: units(z_m) }
}

fn standing_state(position: MorkPosition) -> ActorState {
    ActorState {
        changing: 0,
        position,
        velocity: [0.0; 3],
        grounded: true,
        yaw: 0,
        pitch: 0,
        mode: MorkMovementMode::Walk,
        grab_pending: false,
        ladder: None,
    }
}
