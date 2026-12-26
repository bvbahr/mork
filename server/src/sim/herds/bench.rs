//! Direct harness for measuring the herd unfolding pass (`Sim::step_herds`) in isolation from
//! networking and chunk streaming. Compiled only under `test-hooks` so shipped server binaries
//! carry none of it.

use std::path::Path;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{HerdSeed, ServerConfig, ServerLocal, SharedContent};
use mork_core::movement::{ActorState, MorkMovementMode};
use mork_core::world::block::AIR;
use mork_core::world::coords::{CHUNK_EDGE_METRES, VOXEL_METRES};
use mork_core::world::store::ChunkStore;
use mork_core::world::worldgen::PointReader;
use mork_core::world::{ChunkPos, VoxelPos};

pub use super::unfold::{MAX_READS_PER_SPOT, MAX_READS_PER_TICK, MAX_TRIES_PER_TICK, UnfoldTick};
use super::{HERD_UNITS_PER_METRE, HerdPos};
use crate::actors::{Actor, ActorHandle};
use crate::block::{Block, options_of};
use crate::stats::HerdStats;

/// Self-contained server block driving `Sim::step_herds` directly for cost measurements.
pub struct HerdBench {
    block: Block,
    actor_tick: u64,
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
        let store = ChunkStore::new(
            world.terrain_seed,
            options.worldgen,
            options.blocks.kinds,
            world.max_edited_chunks as usize,
        );
        let plant_room = crate::storage::PlantRoom::of(&options.content, options.worldgen.is_faceted());
        let plants = mork_core::world::plants::PlantRemovalStore::new(plant_room.dig, plant_room.fell);
        let block =
            Block::from_world(&options, shared.payload(), &[], seeds, store, plants, None).expect("bench world");
        Self { block, actor_tick: 0 }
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
        self.block.sim.register_mob(&self.block.shared, kind, None, |_, _, _| Ok(state)).expect("mob slot free")
    }

    /// Spawns a live mob of `kind` belonging to the herd at `herd_index` at `(x_m, z_m)`.
    pub fn spawn_herded_mob(&mut self, kind: u8, herd_index: usize, x_m: i32, z_m: i32) -> ActorHandle {
        let herd_id = self.block.sim.herds.as_ref().expect("herds present").rows[herd_index].id;
        let state = standing_state(HerdPos::from_metres(x_m, z_m).to_position());
        self.block
            .sim
            .register_mob(&self.block.shared, kind, Some(herd_id), |_, _, _| Ok(state))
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

fn standing_state(position: MorkPosition) -> ActorState {
    ActorState {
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
