//! Unfolding tests on small fixed tables and crafted ground.
//!
//! Each test sets the content parameters it depends on and bounds every simulation loop so a
//! broken rule fails immediately rather than hanging.

use std::future::Future;
use std::pin::pin;
use std::sync::OnceLock;
use std::task::{Context, Poll, Waker};

use mork_core::actors::position::MorkPosition;
use mork_core::content::{
    HerdSeed, HerdSeedPlace, HerdSeedPlacement, ServerConfig, ServerHerdsContent, ServerLocal, SharedContent,
};
use mork_core::movement::{ActorState, MorkMovementMode, SKIN};
use mork_core::net::MorkLinkStats;
use mork_core::net::trust::Fingerprint;
use mork_core::world::block::AIR;
use mork_core::world::chunk::air;
use mork_core::world::coords::{CHUNK_EDGE_METRES, SHIFT, VOXEL_METRES};
use mork_core::world::map::square_of_voxel;
use mork_core::world::store::{ChunkStore, SavedChunk};
use mork_core::world::voxel::Voxel;
use mork_core::world::worldgen::{MorkWorldgen, PointReader, block_at, building_at};
use mork_core::world::{ChunkPos, VoxelPos};
use mork_test_support::{Scratch, thread_allocations};

use super::unfold::{MAX_READS_PER_SPOT, MAX_READS_PER_TICK, MAX_TRIES_PER_TICK, spiral_offset, spiral_spots};
use super::{HerdPos, SearchProgress};
use crate::ServerOptions;
use crate::actors::{Actor, ActorHandle, Interest, Reach, Stance};
use crate::block::{Block, herding_test_shared, options_of};
use crate::characters::SavedCharacters;
use crate::gate::{Full, Gate, Outcome};
use crate::generation::Job;
use crate::handover::Building;
use crate::sim::Seat;
use crate::sim::worker_speeds::ticking;
use crate::stages::Stage;
use crate::stats::{HerdRefusals, HerdStats};
use crate::storage::{Cut, Room, Seeds, WorldFile};

/// Flat slab floor well above every natural terrain peak and building roof, so crafted edits and
/// open-ground tests never collide with underlying worldgen.
pub(super) const FLAT_FLOOR_Y: i32 = 200;
pub(super) const FLAT_STAND_Y: i32 = FLAT_FLOOR_Y + 1;
const FLAT_REACH_VOXELS: i32 = 512;

/// Replaces one JSON file inside `base`'s shared content payload.
pub(super) fn patch_shared_payload(
    base: &SharedContent,
    file_index: usize,
    patch: impl FnOnce(&mut serde_json::Value),
) -> SharedContent {
    let mut rest = base.payload();
    let mut files: Vec<Vec<u8>> = Vec::with_capacity(7);
    while !rest.is_empty() {
        let len = usize::try_from(u32::from_le_bytes(rest[..4].try_into().expect("length"))).expect("fits");
        files.push(rest[4..4 + len].to_vec());
        rest = &rest[4 + len..];
    }
    let mut json: serde_json::Value = serde_json::from_slice(&files[file_index]).expect("content json");
    patch(&mut json);
    files[file_index] = serde_json::to_vec(&json).expect("serialize content json");
    let mut payload = Vec::new();
    for file in files {
        payload.extend_from_slice(&u32::try_from(file.len()).expect("fits").to_le_bytes());
        payload.extend_from_slice(&file);
    }
    SharedContent::from_payload(&payload).expect("patched shared content loads")
}

/// Herding test shared content with a flat slab at `FLAT_FLOOR_Y` over `[-256 m, +256 m]^2`.
pub(super) fn flat_herding_shared() -> &'static SharedContent {
    static SHARED: OnceLock<SharedContent> = OnceLock::new();
    SHARED.get_or_init(|| {
        patch_shared_payload(herding_test_shared(), 1, |worldgen| {
            worldgen.as_object_mut().expect("worldgen object").insert(
                "stepped".to_owned(),
                serde_json::json!({
                    "x": 0,
                    "z": 0,
                    "reach": FLAT_REACH_VOXELS,
                    "floor": FLAT_FLOOR_Y,
                    "tile": 4,
                    "flat_x": 0,
                    "flat_z": 0,
                    "flat_reach": FLAT_REACH_VOXELS,
                }),
            );
        })
    })
}

/// Shared content cloned from `flat_herding_shared` with `mork.test:hunter`'s habitus replaced.
fn custom_habitus_flat_shared(radius: f32, height: f32, eye_height: f32) -> SharedContent {
    patch_shared_payload(flat_herding_shared(), 2, |actors| {
        let habitus = actors["kinds"]["mork.test:hunter"]["habitus"].as_object_mut().expect("hunter habitus");
        habitus.insert("radius".to_owned(), serde_json::json!(radius));
        habitus.insert("height".to_owned(), serde_json::json!(height));
        habitus.insert("eye_height".to_owned(), serde_json::json!(eye_height));
    })
}

pub(super) fn hunter_kind(shared: &SharedContent) -> u8 {
    shared.actors().kind_number("mork.test:hunter").expect("hunter")
}

pub(super) fn stone_block(shared: &SharedContent) -> mork_core::world::block::MorkBlockId {
    shared.blocks().id("mork.test:stone").expect("stone")
}

/// Deterministic baseline server config for unfolding tests; every tested parameter is set
/// explicitly here so no test leans on base content defaults.
fn base_herds_limits() -> ServerHerdsContent {
    ServerHerdsContent {
        max_herds: 16,
        max_members: 256,
        max_per_herd: 64,
        unfold_margin_m: 64,
        fold_margin_m: 128,
        join_radius_m: 64,
        fold_after_s: 60,
        body_area_m2: 4.0,
        near_radius_m: 8,
        wide_radius_m: 32,
        widen_after_s: 10,
        edited_margin_m: 16,
    }
}

pub(super) fn build_options(shared: &SharedContent, change: impl FnOnce(&mut ServerConfig)) -> ServerOptions {
    let folder = mork_test_support::content::compiled("test");
    let ServerLocal { server, ramp_cap, .. } = ServerLocal::load(&folder, shared).expect("test server loads");
    let mut content = server.config();
    content.tick_hz = 20;
    content.capacity.players = 4;
    content.capacity.actors = 64;
    content.capacity.characters = 8;
    content.capacity.pending_joins = 1;
    content.capacity.joins_in_flight = 1;
    content.capacity.answers_in_flight = 1;
    content.capacity.chunk_answers_in_flight = 1;
    content.capacity.loads_in_flight = 4;
    content.capacity.operator_requests = 4;
    content.capacity.input_ring = 16;
    content.world.generation_threads = 0;
    content.world.view_distance.horizontal_m = 16;
    content.world.view_distance.vertical_m = 16;
    content.world.sim_reach.horizontal_m = 16;
    content.world.sim_reach.vertical_m = 16;
    content.world.interest.horizontal_m = 96;
    content.world.interest.vertical_m = 48;
    content.world.max_edited_chunks = 4;
    content.world.herds = Some(base_herds_limits());
    content.players.spawn_x = 0;
    content.players.spawn_z = 0;
    content.players.spawn_spacing_voxels = 0;
    change(&mut content);
    let mut options = options_of(shared, &content, ramp_cap);
    options.secret_seed = 0x5eed_cafe_1234_5678;
    options
}

pub(super) fn new_block(shared: &SharedContent, options: &ServerOptions, seeds: &[HerdSeed]) -> Block {
    let world = &options.content.world;
    let store =
        ChunkStore::new(world.terrain_seed, options.worldgen, &options.blocks, world.max_edited_chunks as usize);
    let plant_room = crate::storage::PlantRoom::of(&options.content, options.worldgen.is_faceted());
    let plants = mork_core::world::plants::PlantRemovalStore::new(plant_room.dig, plant_room.fell);
    Block::from_world(options, shared.payload(), &[], seeds, store, plants, None).expect("new block")
}

pub(super) fn open_saved(
    folder: &std::path::Path,
    shared: &SharedContent,
    options: &ServerOptions,
    seeds: &[HerdSeed],
) -> (WorldFile, Block) {
    let room =
        Room::new(&options.content, options.spawn_kit.slots(), options.herd_table.any(), options.worldgen.is_faceted());
    let (file, store, plants) = WorldFile::open(folder, shared, room, || Seeds {
        terrain: options.content.world.terrain_seed,
        secret: options.secret_seed,
    })
    .expect("open world");
    let block =
        Block::from_world(options, shared.payload(), &[], seeds, store, plants, (!file.created).then_some(&file.image))
            .expect("from_world");
    (file, block)
}

pub(super) fn place_seed(kind: u8, count: u32, x_m: i32, z_m: i32) -> HerdSeed {
    HerdSeed {
        kind,
        min_count: count,
        max_count: count,
        placement: HerdSeedPlacement::Place(HerdSeedPlace { x_m, z_m }),
    }
}

pub(super) fn pos_metres(x_m: f32, y_m: f32, z_m: f32) -> MorkPosition {
    MorkPosition::default().moved([x_m, y_m, z_m]).expect("position in world")
}

pub(super) fn flat_pos(x_m: f32, z_m: f32) -> MorkPosition {
    #[allow(clippy::cast_precision_loss, reason = "FLAT_STAND_Y fits exact f32")]
    let y_m = FLAT_STAND_Y as f32 * VOXEL_METRES + SKIN;
    pos_metres(x_m, y_m, z_m)
}

pub(super) fn spawn_player_at(block: &mut Block, pos: MorkPosition) -> ActorHandle {
    let player_kind = block.shared.options.habitus_table.player_kind();
    let state = ActorState {
        changing: 0,
        position: pos,
        velocity: [0.0; 3],
        grounded: true,
        yaw: 0,
        pitch: 0,
        mode: MorkMovementMode::Walk,
        grab_pending: false,
        ladder: None,
    };
    block.sim.actors.spawn(Actor::new(player_kind, state)).expect("player slot")
}

pub(super) fn move_actor(block: &mut Block, handle: ActorHandle, pos: MorkPosition) {
    block.sim.actors.get_mut(handle).expect("actor").state.position = pos;
}

pub(super) fn herd_stats(block: &Block) -> HerdStats {
    block.shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).herds
}

pub(super) fn poll_gate(gate: &Gate) -> Poll<Outcome> {
    pin!(gate.answer()).poll(&mut Context::from_waker(Waker::noop()))
}

/// Runs one full sim tick and drains any queued load jobs and client outboxes so residency never
/// stalls waiting for worker threads that do not exist in a module test.
pub(super) fn step_run_tick(block: &mut Block, tick: u64) {
    block.sim.run_tick(&block.shared, tick);
    for lane in &block.shared.lanes {
        while lane.outbox.pop().is_some() {}
    }
    let worldgen = block.shared.options.worldgen;
    let seed = block.shared.options.content.world.terrain_seed;
    let blocks = &block.shared.options.blocks;
    while let Some(Job::Load { slot }) = block.shared.jobs.take() {
        block.shared.loads.build(slot as usize, &mut block.sim.generator, &worldgen, seed, blocks);
    }
}

pub(super) fn edit_voxel(block: &mut Block, at: VoxelPos, id: mork_core::world::block::MorkBlockId) {
    block.sim.edit(at, id, &block.shared).expect("edit succeeds");
}

/// Replaces `y_vox` inside `[east_m - half_m, east_m + half_m] x [south_m - half_m, south_m + half_m]`
/// on the flat slab layer by writing whole chunks into `ChunkStore`, avoiding per-voxel hashing and
/// sky-top scans across hundreds of columns.
pub(super) fn fill_flat_column_box(
    block: &mut Block,
    east_m: i32,
    south_m: i32,
    half_m: i32,
    y_vox: i32,
    id: mork_core::world::block::MorkBlockId,
) {
    let cy = FLAT_FLOOR_Y >> SHIFT;
    assert_eq!(y_vox >> SHIFT, cy, "flat box edit stays in the slab chunk layer");
    let vx0 = (east_m - half_m) * 2;
    let vx1 = (east_m + half_m) * 2;
    let vz0 = (south_m - half_m) * 2;
    let vz1 = (south_m + half_m) * 2;
    let slab = Voxel::bare(block.shared.options.worldgen.slab).expect("slab voxel");
    let fill = Voxel::bare(id).expect("fill voxel");
    let empty = Voxel::bare(AIR).expect("air voxel");
    let floor_local_y = FLAT_FLOOR_Y & 15;
    let mut chunk = SavedChunk { pos: ChunkPos::new(0, cy, 0), version: 1, blocks: air() };
    for cz in (vz0 >> SHIFT)..=(vz1 >> SHIFT) {
        for cx in (vx0 >> SHIFT)..=(vx1 >> SHIFT) {
            chunk.pos = ChunkPos::new(cx, cy, cz);
            chunk.blocks.fill(empty);
            for lz in 0..16 {
                for lx in 0..16 {
                    chunk.blocks[VoxelPos::new(lx, floor_local_y, lz).index()] = slab;
                }
            }
            let x_lo = (cx << SHIFT).max(vx0);
            let x_hi = ((cx << SHIFT) + 15).min(vx1);
            let z_lo = (cz << SHIFT).max(vz0);
            let z_hi = ((cz << SHIFT) + 15).min(vz1);
            for vz in z_lo..=z_hi {
                for vx in x_lo..=x_hi {
                    chunk.blocks[VoxelPos::new(vx, y_vox, vz).index()] = fill;
                }
            }
            block.sim.store.restore_dirty(&chunk).expect("chunk fits test store");
        }
    }
}

fn search_after_blocked_ticks(widen_at: u32, near_spots: u32, wide_spots: u32) -> SearchProgress {
    let mut spot = 0u32;
    let mut turn = 0u32;
    for wait in 0..=widen_at {
        let max_s = if wait >= widen_at { wide_spots } else { near_spots };
        for _ in 0..MAX_TRIES_PER_TICK {
            if spot >= max_s {
                spot = 0;
                turn = turn.wrapping_add(1);
            }
            spot += 1;
        }
    }
    if spot >= wide_spots {
        spot = 0;
        turn = turn.wrapping_add(1);
    }
    SearchProgress { spot, turn }
}

fn horizontal_voxel(pos: &MorkPosition) -> (i32, i32) {
    #[allow(clippy::cast_possible_truncation, reason = "chunk-local offset is in [0, 8) m")]
    let local = |off: f32| (off / VOXEL_METRES).floor() as i32;
    ((pos.chunk[0] << SHIFT) + local(pos.offset[0]), (pos.chunk[2] << SHIFT) + local(pos.offset[2]))
}

pub(super) fn live_herded_snapshot(block: &Block) -> Vec<(u32, MorkPosition, u16)> {
    let mut out: Vec<(u32, MorkPosition, u16)> = block
        .sim
        .actors
        .iter()
        .filter_map(|(handle, actor)| {
            let herd = block.sim.mobs.herd_of(handle.id)?;
            Some((herd.get(), actor.state.position, actor.state.yaw))
        })
        .collect();
    out.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.chunk.cmp(&b.1.chunk))
            .then_with(|| a.1.offset[0].to_bits().cmp(&b.1.offset[0].to_bits()))
            .then_with(|| a.1.offset[1].to_bits().cmp(&b.1.offset[1].to_bits()))
            .then_with(|| a.1.offset[2].to_bits().cmp(&b.1.offset[2].to_bits()))
            .then_with(|| a.2.cmp(&b.2))
    });
    out
}

#[test]
fn folded_and_live_add_up_while_forty_come_out_without_allocating() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let mut options = build_options(shared, |_| {});
    options.stage_ticks = 32;
    let seeds = [place_seed(hunter, 40, 120, 0)];
    let mut block = new_block(shared, &options, &seeds);
    spawn_player_at(&mut block, flat_pos(0.0, 0.0));
    assert!(block.shared.stats.record_stages());

    let herd_id = block.sim.herds.as_ref().expect("herds").rows[0].id;
    let mut ticks = 0u32;
    while block.sim.herds.as_ref().expect("herds").folded_total() > 0 {
        ticks += 1;
        assert!(ticks <= 20, "40 folded members on open ground should finish within 20 ticks");
        if ticks == 2 {
            // Run an active unfolding tick through `run_tick` with stage recording on so
            // `Stage::Herds` is genuinely lapped while members are unfolding.
            let folded_before = block.sim.herds.as_ref().expect("herds").folded_total();
            step_run_tick(&mut block, u64::from(ticks));
            assert!(
                block.sim.herds.as_ref().expect("herds").folded_total() < folded_before,
                "tick 2 must actively unfold members during run_tick"
            );
            assert_eq!(block.sim.laps.lapped[Stage::Herds as usize], 1, "run_tick must lap Stage::Herds");
            #[cfg(not(windows))]
            assert!(
                block.sim.laps.cpu[Stage::Herds as usize] > std::time::Duration::ZERO,
                "Stage::Herds must record non-zero thread CPU on an active unfolding tick"
            );
        } else {
            let allocs_before = thread_allocations();
            let out = block.sim.step_herds(&block.shared);
            assert_eq!(thread_allocations(), allocs_before, "step_herds must not allocate (tick {ticks})");
            assert!(out.placed > 0, "open ground should place at least one member on tick {ticks}");
        }

        let folded = block.sim.herds.as_ref().expect("herds").folded_total();
        let live = block.sim.mobs.live_herded();
        assert_eq!(folded + live, 40, "folded ({folded}) + live ({live}) must stay 40 on tick {ticks}");
        let stats = herd_stats(&block);
        assert_eq!((stats.folded, stats.live), (folded, live));
        assert_eq!(stats.waiting, folded, "waiting reflects remaining folded members while active");
    }
    assert!(ticks >= 2, "40 members must span at least two ticks so Stage::Herds is exercised on tick 2");
    assert!(Stage::ALL.contains(&Stage::Herds));
    assert_eq!(Stage::Herds.name(), "herds");

    let herd =
        block.sim.herds.as_ref().expect("herds").get(herd_id).expect("herd line still lives while members are live");
    assert_eq!(herd.folded, 0);
    assert_eq!(herd.wait_ticks, 0, "wait resets once nobody is left folded");
    assert_eq!(herd.search, SearchProgress::ZERO, "search resets once nobody is left folded");
    assert_eq!(block.sim.mobs.live_in_herd(herd_id), 40);

    for (handle, actor) in block.sim.actors.iter() {
        if block.sim.mobs.herd_of(handle.id) == Some(herd_id) {
            assert_eq!(actor.state.position.voxel()[1], FLAT_STAND_Y, "placed on flat ground");
            assert!(actor.state.grounded);
        }
    }

    let final_stats = block.shared.stats.snapshot(MorkLinkStats::default(), Vec::new());
    assert_eq!(final_stats.herds.unfolded, 40);
    assert_eq!(final_stats.herds.unfolded_wide, 0);
    assert_eq!(final_stats.herds.waiting, 0);
    let report = final_stats.to_string();
    assert!(report.contains("herds: 1 lines, 0 folded, 40 live"), "report missing counts:\n{report}");
    assert!(report.contains("unfolded 40 (0 wide)"), "report missing unfolded summary:\n{report}");
    assert!(report.contains("refused:"), "report missing refusal breakdown:\n{report}");
}

#[test]
fn save_and_fresh_start_mid_unfold_before_widen_and_before_only_legal_spot() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let stone = stone_block(shared);
    let make_options = |wide_radius_m: u32| {
        build_options(shared, |content| {
            content.tick_hz = 10;
            content.world.max_edited_chunks = 32;
            let herds = content.world.herds.as_mut().expect("herds");
            herds.near_radius_m = 4;
            herds.wide_radius_m = wide_radius_m;
            herds.widen_after_s = 2; // 20 ticks
            herds.body_area_m2 = 4.0;
            herds.edited_margin_m = 0;
        })
    };
    let options = make_options(12);
    let limits = options.content.world.herds.expect("herds");
    let near_spots = spiral_spots(limits.near_radius_m, limits.body_area_m2);
    let wide_spots = spiral_spots(limits.wide_radius_m, limits.body_area_m2);
    assert!(wide_spots > near_spots + MAX_TRIES_PER_TICK);

    // Probe where the search cursor lands right after tick 20 (the first widened tick) when every
    // spot is blocked, so we can carve the ONLY legal spot right at the next try (tick 21, try 0).
    let herd_place = HerdPos::from_metres(125, 0);
    let only_spot = search_after_blocked_ticks(20, near_spots, wide_spots);
    let (offset_east, offset_south) = spiral_offset(only_spot, &limits);
    let only_pos = herd_place.to_position().moved([offset_east, 0.0, offset_south]).expect("spot in world");
    let (carve_x, carve_z) = horizontal_voxel(&only_pos);

    let setup_block_ground = |block: &mut Block| {
        fill_flat_column_box(block, 125, 0, 14, FLAT_STAND_Y, stone);
        for dz in -2..=2 {
            for dx in -2..=2 {
                edit_voxel(block, VoxelPos::new(carve_x + dx, FLAT_STAND_Y, carve_z + dz), AIR);
            }
        }
    };

    let seeds = [place_seed(hunter, 8, 125, 0)];

    // Control run: uninterrupted across 25 ticks.
    let dir_ctrl = Scratch::new("herds-save-ctrl");
    let (_file_ctrl, mut ctrl) = open_saved(dir_ctrl.path(), shared, &options, &seeds);
    setup_block_ground(&mut ctrl);
    spawn_player_at(&mut ctrl, flat_pos(0.0, 0.0));
    let mut ctrl_history = Vec::new();
    for t in 0..25u32 {
        ctrl.sim.step_herds(&ctrl.shared);
        let row = ctrl.sim.herds.as_ref().expect("herds").rows[0];
        ctrl_history.push((t, row.folded, row.wait_ticks, row.search, live_herded_snapshot(&ctrl)));
    }
    // Verify the legal spot really was hit on tick 21 (first tick after tick 20's 64-try budget)
    // and NOT earlier.
    assert_eq!(ctrl_history[19].1, 8, "still waiting before widen_after_s (tick 19)");
    assert_eq!(ctrl_history[19].2, 20, "wait_ticks reaches widen threshold at end of tick 19");
    assert_eq!(ctrl_history[20].1, 8, "tick 20 ends right before the only legal spot");
    assert_eq!(ctrl_history[20].3, only_spot, "cursor sits on the only legal spot before tick 21");
    assert_eq!(ctrl_history[21].1, 7, "tick 21 places the member on the only legal spot");

    // Restarted run: save and reopen after ticks 6, 19 (just before wait ends), 20 (just before
    // the only legal spot), and 21 (right after placement).
    let save_after = [6u32, 19, 20, 21];
    let dir_res = Scratch::new("herds-save-reopen");
    let (mut file, mut block) = open_saved(dir_res.path(), shared, &options, &seeds);
    setup_block_ground(&mut block);
    let mut player = spawn_player_at(&mut block, flat_pos(0.0, 0.0));
    for t in 0..25u32 {
        block.sim.step_herds(&block.shared);
        let row = block.sim.herds.as_ref().expect("herds").rows[0];
        let snap = (t, row.folded, row.wait_ticks, row.search, live_herded_snapshot(&block));
        assert_eq!(snap, ctrl_history[t as usize], "restarted run diverged from control at tick {t}");
        if save_after.contains(&t) {
            // Despawn the synthetic test player before capture so only herds and mobs are saved.
            block.sim.actors.despawn(player);
            block.sim.capture(&mut file, u64::from(t), Cut::default());
            file.publish().expect("publish");
            drop((file, block));
            (file, block) = open_saved(dir_res.path(), shared, &options, &[]);
            player = spawn_player_at(&mut block, flat_pos(0.0, 0.0));
        }
    }

    // Shrinking `wide_radius_m` below a saved `search.spot` wraps cleanly from the middle, turned.
    for _ in 0..5 {
        if block.sim.herds.as_ref().expect("herds").rows[0].search.spot > 20 {
            break;
        }
        block.sim.step_herds(&block.shared);
    }
    let saved_spot = block.sim.herds.as_ref().expect("herds").rows[0].search;
    assert!(saved_spot.spot > 20, "saved search lies well past a smaller radius");
    block.sim.actors.despawn(player);
    block.sim.capture(&mut file, 30, Cut::default());
    file.publish().expect("publish for shrink");
    drop((file, block));

    let shrunk = make_options(5); // wide_spots = 20 < saved_spot.spot
    let (_file2, mut block2) = open_saved(dir_res.path(), shared, &shrunk, &[]);
    spawn_player_at(&mut block2, flat_pos(0.0, 0.0));
    let before = block2.sim.herds.as_ref().expect("herds").rows[0].search;
    assert!(before.spot >= spiral_spots(5, 4.0));
    block2.sim.step_herds(&block2.shared);
    let after = block2.sim.herds.as_ref().expect("herds").rows[0].search;
    assert!(after.turn > before.turn, "saved cursor past shrunk radius wraps and turns the spiral");

    assert_last_served_round_trips_across_save(shared, hunter);
}

fn assert_last_served_round_trips_across_save(shared: &SharedContent, hunter: u8) {
    // Round-robin turn order (`last_served`) survives a save and fresh start: with two active
    // herds and one free mob slot, herd 1 takes the slot before the save and herd 2 takes the
    // next slot freed after reopening.
    let turn_opts = build_options(shared, |content| {
        content.capacity.players = 1;
        content.capacity.actors = 3; // 1 player + 2 mob slots
    });
    let hold = u64::from(turn_opts.content.expiry_ticks());
    let turn_seeds = [place_seed(hunter, 4, 120, 0), place_seed(hunter, 4, 120, 20)];
    let dir_turn = Scratch::new("herds-save-turn");
    let (mut turn_file, mut turn_block) = open_saved(dir_turn.path(), shared, &turn_opts, &turn_seeds);
    let turn_player = spawn_player_at(&mut turn_block, flat_pos(0.0, 0.0));
    turn_block.sim.spawn_mob(&turn_block.shared, hunter, 40, 0, 0.0).expect("filler mob");
    assert_eq!(turn_block.sim.step_herds(&turn_block.shared).placed, 1, "herd 1 takes the sole free slot");
    let id1 = turn_block.sim.herds.as_ref().expect("herds").rows[0].id;
    let id2 = turn_block.sim.herds.as_ref().expect("herds").rows[1].id;
    assert_eq!(turn_block.sim.mobs.live_in_herd(id1), 1);
    assert_eq!(turn_block.sim.mobs.live_in_herd(id2), 0);

    turn_block.sim.actors.despawn(turn_player);
    turn_block.sim.capture(&mut turn_file, 1, Cut::default());
    turn_file.publish().expect("publish turn order");
    drop((turn_file, turn_block));

    let (_turn_file2, mut turn_block2) = open_saved(dir_turn.path(), shared, &turn_opts, &[]);
    spawn_player_at(&mut turn_block2, flat_pos(0.0, 0.0));
    let filler = turn_block2
        .sim
        .actors
        .iter()
        .find_map(|(h, _)| {
            (turn_block2.sim.mobs.is_mob(h.id) && turn_block2.sim.mobs.herd_of(h.id).is_none()).then_some(h)
        })
        .expect("restored unherded filler mob");
    turn_block2.sim.actors.begin_tick(1);
    turn_block2.sim.despawn_mob(filler).expect("despawn filler");
    turn_block2.sim.actors.begin_tick(hold + 2);
    assert_eq!(turn_block2.sim.step_herds(&turn_block2.shared).placed, 1, "one free slot after reopen");
    assert_eq!(turn_block2.sim.mobs.live_in_herd(id1), 1, "herd 1 must not take a second consecutive turn");
    assert_eq!(turn_block2.sim.mobs.live_in_herd(id2), 1, "herd 2 must take the next free slot after restart");
}

#[test]
fn player_inside_every_herd_caps_tick_at_sixty_four_tries_and_zero_reads() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let options = build_options(shared, |_| {});
    let seeds = [
        place_seed(hunter, 10, 0, 0),
        place_seed(hunter, 10, 2, 0),
        place_seed(hunter, 10, 0, 2),
        place_seed(hunter, 10, -2, -2),
    ];
    let mut block = new_block(shared, &options, &seeds);
    spawn_player_at(&mut block, flat_pos(0.0, 0.0));

    let tick = block.sim.step_herds(&block.shared);
    assert_eq!(tick.tries, MAX_TRIES_PER_TICK, "tick must stop at 64 tries");
    assert_eq!(tick.reads, 0, "player-reach refusals must read zero voxels");
    assert_eq!(tick.placed, 0);

    let stats = herd_stats(&block);
    assert_eq!(stats.folded, 40);
    assert_eq!(stats.live, 0);
    assert_eq!(stats.refused, HerdRefusals { player: u64::from(MAX_TRIES_PER_TICK), ..HerdRefusals::default() });
    for row in &block.sim.herds.as_ref().expect("herds").rows {
        assert_eq!(row.search.spot, 16, "four herds share 64 tries evenly (16 each)");
        assert_eq!(row.wait_ticks, 1);
    }
}

#[test]
fn no_ground_near_waits_before_widening_and_never_places_past_wide_radius() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let make_options = |max_edited_chunks: u32| {
        build_options(shared, |content| {
            content.tick_hz = 10;
            content.world.max_edited_chunks = max_edited_chunks;
            let herds = content.world.herds.as_mut().expect("herds");
            herds.near_radius_m = 8;
            herds.wide_radius_m = 32;
            herds.widen_after_s = 10; // 100 ticks
            herds.body_area_m2 = 4.0;
            herds.edited_margin_m = 0;
        })
    };

    // Part A: remove floor within 9 m of herd at (132 m, 4 m), leaving (9, 32] open.
    let options_a = make_options(16);
    let mut block_a = new_block(shared, &options_a, &[place_seed(hunter, 12, 132, 4)]);
    fill_flat_column_box(&mut block_a, 132, 4, 9, FLAT_FLOOR_Y, AIR);
    spawn_player_at(&mut block_a, flat_pos(0.0, 0.0));

    for tick in 0..100u32 {
        let out = block_a.sim.step_herds(&block_a.shared);
        assert_eq!(out.placed, 0, "must not place beyond 8 m before widen_after_s (tick {tick})");
    }
    let before_widen = herd_stats(&block_a);
    assert_eq!(before_widen.unfolded, 0);
    assert_eq!(before_widen.unfolded_wide, 0);
    assert!(before_widen.refused.no_ground > 0);
    assert_eq!(before_widen.longest_wait_ticks, 100);

    // Tick 100 (`wait_ticks == 100`): widens to 32 m and places outside 8 m.
    let mut placed_any = false;
    for _ in 0..10 {
        let out = block_a.sim.step_herds(&block_a.shared);
        if out.placed > 0 {
            placed_any = true;
            break;
        }
    }
    assert!(placed_any, "must place within 32 m once widen_after_s elapses");
    let after_widen = herd_stats(&block_a);
    assert!(after_widen.unfolded > 0);
    assert_eq!(after_widen.unfolded_wide, after_widen.unfolded, "every placement beyond 8 m counts as wide");
    let herd_centre = HerdPos::from_metres(132, 4).to_position();
    for (handle, actor) in block_a.sim.actors.iter() {
        if block_a.sim.mobs.herd_of(handle.id).is_some() {
            let [dx, _, dz] = herd_centre.to(&actor.state.position);
            let dist = dx.hypot(dz);
            assert!(dist > 8.0 && dist <= 32.0 + 0.01, "placed at {dist} m, expected in (8, 32]");
        }
    }

    // Part B: remove floor across the full 32 m radius (33 m half-width), leaving > 33 m open.
    // Step through the full wide spiral until it wraps back to the centre with a new turn.
    let options_b = make_options(96);
    let wide_spots = spiral_spots(32, 4.0);
    let mut block_b = new_block(shared, &options_b, &[place_seed(hunter, 4, 132, 4)]);
    fill_flat_column_box(&mut block_b, 132, 4, 33, FLAT_FLOOR_Y, AIR);
    spawn_player_at(&mut block_b, flat_pos(0.0, 0.0));

    for tick in 0..100u32 {
        let out = block_b.sim.step_herds(&block_b.shared);
        assert_eq!(out.placed, 0, "must not place before widening (tick {tick})");
    }
    let turn_at_widen = block_b.sim.herds.as_ref().expect("herds").rows[0].search.turn;
    let mut max_wide_spot = 0u32;
    let mut wrapped_wide = false;
    for wide_tick in 0..80u32 {
        let out = block_b.sim.step_herds(&block_b.shared);
        assert_eq!(out.placed, 0, "must never place beyond wide_radius_m (wide tick {wide_tick})");
        let search = block_b.sim.herds.as_ref().expect("herds").rows[0].search;
        max_wide_spot = max_wide_spot.max(search.spot);
        if search.turn > turn_at_widen {
            wrapped_wide = true;
            break;
        }
    }
    assert!(wrapped_wide, "wide search must wrap past wide_spots ({wide_spots}) and turn the spiral");
    assert!(max_wide_spot > wide_spots / 2, "wide search must sweep out to wide_spots before wrapping");
    for extra in 0..5u32 {
        let out = block_b.sim.step_herds(&block_b.shared);
        assert_eq!(out.placed, 0, "turned wide spiral must still stay within 32 m (extra tick {extra})");
    }
    let row_b = block_b.sim.herds.as_ref().expect("herds").rows[0];
    assert_eq!(row_b.folded, 4);
    assert_eq!(herd_stats(&block_b).unfolded, 0);
}

#[test]
fn no_placement_within_or_on_edge_of_any_player_reach() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let options = build_options(shared, |content| {
        content.tick_hz = 10;
        content.world.interest.horizontal_m = 96;
        content.world.interest.vertical_m = 48;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.unfold_margin_m = 64;
        herds.near_radius_m = 8;
        herds.wide_radius_m = 32;
        herds.widen_after_s = 1; // 10 ticks
        herds.body_area_m2 = 4.0;
        herds.edited_margin_m = 16;
    });

    // Helper verifying `Interest::rank` never sees any herded mob from `player`.
    let assert_outside_interest = |block: &mut Block, player: ActorHandle| {
        let player_pos = block.sim.actors.get(player).expect("player").state.position;
        let reach = Reach { horizontal: 96.0, vertical: 48.0, near_player: 16.0, close_hunter: 16.0 };
        let mut interest = Interest::new(block.shared.options.content.capacity.actors as usize);
        interest.rank(&block.sim.actors, player, reach, |_| Stance::Other);
        for (handle, actor) in block.sim.actors.iter() {
            if block.sim.mobs.herd_of(handle.id).is_some() {
                let [dx, _, dz] = player_pos.to(&actor.state.position);
                assert!(dx.abs() > 96.0 || dz.abs() > 96.0, "mob placed inside/on reach edge: dx={dx}, dz={dz}");
                assert_eq!(interest.of(handle.id), 0, "Interest::rank saw freshly unfolded mob");
            }
        }
    };

    // 1. Exact edge (dx == 96.0 refused; 96.01 accepted) using a 1-spot near radius (dx=0, dz=0).
    let edge_opts = build_options(shared, |content| {
        content.world.interest.horizontal_m = 96;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.near_radius_m = 1;
        herds.wide_radius_m = 1;
        herds.body_area_m2 = 8.0; // spot 0 is centred at (0, 0)
    });
    let mut edge_block = new_block(shared, &edge_opts, &[place_seed(hunter, 1, 96, 0)]);
    let edge_player = spawn_player_at(&mut edge_block, flat_pos(0.0, 0.0));
    let out_on_edge = edge_block.sim.step_herds(&edge_block.shared);
    assert_eq!(out_on_edge.placed, 0, "spot at exact 96.0 m edge must be refused");
    assert_eq!(herd_stats(&edge_block).refused.player, u64::from(MAX_TRIES_PER_TICK));
    move_actor(&mut edge_block, edge_player, flat_pos(-0.01, 0.0));
    let out_past_edge = edge_block.sim.step_herds(&edge_block.shared);
    assert_eq!(out_past_edge.placed, 1, "spot at 96.01 m must be accepted");
    assert_outside_interest(&mut edge_block, edge_player);

    // 2. Player high on a tower (y = +400 m) or deep in a cellar (y = -200 m) still blocks every
    // spot sideways even though |dy| >> vertical interest (48 m).
    for y_m in [400.0_f32, -200.0_f32] {
        let mut vert_block = new_block(shared, &options, &[place_seed(hunter, 6, 0, 0)]);
        spawn_player_at(&mut vert_block, pos_metres(0.0, y_m, 0.0));
        for _ in 0..15 {
            let out = vert_block.sim.step_herds(&vert_block.shared);
            assert_eq!(out.placed, 0, "player at y={y_m} m must block sideways placement");
            assert_eq!(out.reads, 0);
        }
    }

    // 3. Player joining on the same tick via `admit_joins` blocks placement at their spawn column.
    let join_opts = build_options(shared, |content| {
        content.world.interest.horizontal_m = 96;
        content.players.spawn_x = 240; // 120 m east: right on top of the herd
        content.players.spawn_z = 0;
        content.players.spawn_spacing_voxels = 0;
    });
    let mut join_block = new_block(shared, &join_opts, &[place_seed(hunter, 8, 120, 0)]);
    // Player 1 stands at (0, 0), activating the herd at 120 m with every near spot outside Player 1's reach.
    spawn_player_at(&mut join_block, flat_pos(0.0, 0.0));
    assert!(join_block.shared.gates[0].claim(Fingerprint([7; 32])));
    step_run_tick(&mut join_block, 1);
    assert!(
        matches!(poll_gate(&join_block.shared.gates[0]), Poll::Ready(Outcome::Admitted { .. })),
        "joining player must be admitted on tick 1"
    );
    assert_eq!(
        join_block.sim.herds.as_ref().expect("herds").folded_total(),
        8,
        "herd must see the player who joined on this tick and place nobody within their reach"
    );
    assert_eq!(herd_stats(&join_block).refused.player, u64::from(MAX_TRIES_PER_TICK));

    // 4. Two players on opposite sides: overlapping reaches block all spots; separated reaches
    // allow placement only in the corridor strictly outside both players.
    let mut opp_blocked = new_block(shared, &options, &[place_seed(hunter, 10, 0, 0)]);
    spawn_player_at(&mut opp_blocked, flat_pos(-70.0, 0.0));
    spawn_player_at(&mut opp_blocked, flat_pos(70.0, 0.0));
    for _ in 0..20 {
        let out = opp_blocked.sim.step_herds(&opp_blocked.shared);
        assert_eq!(out.placed, 0, "two opposite players covering [-32, +32] leave no legal spot");
    }

    let mut opp_corridor = new_block(shared, &options, &[place_seed(hunter, 12, 0, 0)]);
    let pa = spawn_player_at(&mut opp_corridor, flat_pos(-98.0, 0.0));
    let pb = spawn_player_at(&mut opp_corridor, flat_pos(98.0, 0.0));
    for _ in 0..25 {
        opp_corridor.sim.step_herds(&opp_corridor.shared);
    }
    let placed = opp_corridor.sim.mobs.live_herded();
    assert!(placed > 0, "corridor (-2, +2) between opposite players admits placements");
    assert_outside_interest(&mut opp_corridor, pa);
    assert_outside_interest(&mut opp_corridor, pb);
}

#[test]
fn full_live_table_waits_respects_held_slots_and_serves_next_herd_on_free_slot() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let options = build_options(shared, |content| {
        content.capacity.players = 1;
        content.capacity.actors = 3; // 1 player + 2 mob slots
    });
    let hold = u64::from(options.content.expiry_ticks());
    assert!(hold > 0, "test relies on despawn slot hold");

    let seeds = [place_seed(hunter, 5, 120, 0), place_seed(hunter, 5, 120, 20)];
    let mut block = new_block(shared, &options, &seeds);
    spawn_player_at(&mut block, flat_pos(0.0, 0.0));

    // Fill the two remaining actor slots with unherded mobs.
    let filler_a = block.sim.spawn_mob(&block.shared, hunter, 40, 0, 0.0).expect("filler a").handle;
    let filler_b = block.sim.spawn_mob(&block.shared, hunter, 44, 0, 0.0).expect("filler b").handle;

    let mut tick = 1u64;
    for _ in 0..5 {
        block.sim.actors.begin_tick(tick);
        let out = block.sim.step_herds(&block.shared);
        assert_eq!((out.tries, out.reads, out.placed), (0, 0, 0));
        tick += 1;
    }
    let rows = &block.sim.herds.as_ref().expect("herds").rows;
    assert_eq!((rows[0].folded, rows[1].folded), (5, 5));
    assert_eq!((rows[0].wait_ticks, rows[1].wait_ticks), (5, 5), "wait counts on while full");
    let snap = block.shared.stats.snapshot(MorkLinkStats::default(), Vec::new());
    assert_eq!(snap.herds.refused.no_slot, 5);
    assert_eq!(snap.spawns_held, 0, "asking for room must never bump spawns_held");

    // Despawn filler_a: slot is held for `hold` ticks, then free on `freed + hold + 1`.
    let freed_a = tick;
    block.sim.actors.begin_tick(freed_a);
    block.sim.despawn_mob(filler_a).expect("despawn a");
    for t in freed_a..=freed_a + hold {
        block.sim.actors.begin_tick(t);
        let out = block.sim.step_herds(&block.shared);
        assert_eq!((out.tries, out.placed), (0, 0), "held slot must not be taken at tick {t}");
    }
    assert_eq!(block.shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).spawns_held, 0);

    // First free slot goes to herd 1.
    tick = freed_a + hold + 1;
    block.sim.actors.begin_tick(tick);
    let out = block.sim.step_herds(&block.shared);
    assert_eq!(out.placed, 1);
    let id1 = block.sim.herds.as_ref().expect("herds").rows[0].id;
    let id2 = block.sim.herds.as_ref().expect("herds").rows[1].id;
    assert_eq!(block.sim.herds.as_ref().expect("herds").rows[0].folded, 4);
    assert_eq!(block.sim.herds.as_ref().expect("herds").rows[1].folded, 5);
    assert_eq!(block.sim.mobs.live_in_herd(id1), 1);
    assert_eq!(block.sim.mobs.live_in_herd(id2), 0);

    // Despawn filler_b and wait past hold: next free slot must go to herd 2 (round-robin).
    let freed_b = tick + 1;
    block.sim.actors.begin_tick(freed_b);
    block.sim.despawn_mob(filler_b).expect("despawn b");
    for t in freed_b..=freed_b + hold {
        block.sim.actors.begin_tick(t);
        assert_eq!(block.sim.step_herds(&block.shared).placed, 0);
    }
    tick = freed_b + hold + 1;
    block.sim.actors.begin_tick(tick);
    let out2 = block.sim.step_herds(&block.shared);
    assert_eq!(out2.placed, 1);
    assert_eq!(block.sim.herds.as_ref().expect("herds").rows[0].folded, 4);
    assert_eq!(block.sim.herds.as_ref().expect("herds").rows[1].folded, 4, "next free slot goes to next herd");
    assert_eq!(block.sim.mobs.live_in_herd(id2), 1);
}

#[test]
fn waiting_player_join_takes_first_free_slot_ahead_of_unfolding_herds() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let options = build_options(shared, |content| {
        content.capacity.players = 2;
        content.capacity.actors = 3; // 2 player slots + 1 mob slot
        content.capacity.characters = 4;
        content.players.spawn_x = 0;
        content.players.spawn_z = 0;
        content.players.spawn_spacing_voxels = 0;
    });
    let hold = u64::from(options.content.expiry_ticks());
    assert!(hold >= 2, "test relies on a multi-tick despawn hold");
    let mut block = new_block(shared, &options, &[place_seed(hunter, 10, 120, 0)]);

    // Fill the one mob slot before players join, then admit Player 1 and Player 2 to fill all
    // three actor slots.
    let filler = block.sim.spawn_mob(&block.shared, hunter, 40, 0, 0.0).expect("filler").handle;
    assert!(block.shared.gates[0].claim(Fingerprint([1; 32])));
    step_run_tick(&mut block, 1);
    assert!(matches!(poll_gate(&block.shared.gates[0]), Poll::Ready(Outcome::Admitted { seat: 0, .. })));
    assert!(block.shared.gates[0].claim(Fingerprint([2; 32])));
    step_run_tick(&mut block, 2);
    assert!(matches!(poll_gate(&block.shared.gates[0]), Poll::Ready(Outcome::Admitted { seat: 1, .. })));
    assert_eq!(block.sim.actors.iter().count(), 3);
    assert_eq!(block.sim.herds.as_ref().expect("herds").rows[0].folded, 10);

    // Player 2 leaves seat 1; advance until their actor slot is despawned and enters its hold.
    block.shared.lanes[1].leave();
    let mut freed_player = 3u64;
    step_run_tick(&mut block, freed_player);
    while block.sim.actors.iter().count() == 3 {
        freed_player += 1;
        assert!(freed_player <= 20, "leaving player should free their slot promptly");
        step_run_tick(&mut block, freed_player);
    }

    // One tick later, despawn the filler mob so `mobs.has_room()` becomes true while both freed
    // slots are held, with Player 2's slot expiring one tick ahead of the mob's slot.
    let freed_mob = freed_player + 1;
    block.sim.actors.begin_tick(freed_mob);
    block.sim.despawn_mob(filler).expect("despawn filler");
    assert!(block.sim.mobs.has_room());

    // Player 3 knocks while both freed slots are held and the active herd waits to unfold.
    assert!(block.shared.gates[0].claim(Fingerprint([3; 32])));
    for t in freed_mob..=freed_player + hold {
        step_run_tick(&mut block, t);
        assert_eq!(poll_gate(&block.shared.gates[0]), Poll::Pending, "player waits through hold at tick {t}");
        assert_eq!(block.sim.herds.as_ref().expect("herds").rows[0].folded, 10);
    }

    // First tick with a slot free of its hold (`freed_player + hold + 1`): `admit_joins` runs
    // before `step_herds`, so Player 3 takes it while the herd waits one more tick for the mob's
    // slot to clear its hold.
    step_run_tick(&mut block, freed_player + hold + 1);
    assert!(
        matches!(poll_gate(&block.shared.gates[0]), Poll::Ready(Outcome::Admitted { seat: 1, .. })),
        "waiting player must receive the first free slot ahead of unfolding herds"
    );
    assert_eq!(
        block.sim.herds.as_ref().expect("herds").rows[0].folded,
        10,
        "herd must not steal the first free slot from the waiting player"
    );
    assert_eq!(block.shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).spawns_held, 0);

    // Next tick (`freed_mob + hold + 1`): the mob's slot clears its hold and the herd unfolds 1.
    step_run_tick(&mut block, freed_mob + hold + 1);
    assert_eq!(block.sim.herds.as_ref().expect("herds").rows[0].folded, 9);
}

/// A player who left while knocking to come back has the first slot free of its hold, ahead of a newcomer asked
/// before them and of a horde that would come out: seat and character are theirs through the wait, and no time of
/// play runs.
#[test]
fn a_player_coming_back_has_the_first_free_slot_ahead_of_a_newcomer_and_a_horde() {
    const NEWCOMER_GATE: usize = 0;
    const AGAIN_GATE: usize = 1;
    let [watcher, leaver, newcomer] = [1, 2, 3].map(|byte| Fingerprint([byte; 32]));
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let options = build_options(shared, |content| {
        content.capacity.players = 2;
        content.capacity.actors = 3; // 2 player slots + 1 mob slot
        content.capacity.characters = 2;
        content.capacity.pending_joins = 3;
        content.players.spawn_x = 0;
        content.players.spawn_z = 0;
        content.players.spawn_spacing_voxels = 0;
    });
    let hold = u64::from(options.content.expiry_ticks());
    assert!(hold >= 3, "test relies on a multi-tick despawn hold");
    let mut block = new_block(shared, &options, &[place_seed(hunter, 10, 120, 0)]);
    let folded = |block: &Block| block.sim.herds.as_ref().expect("herds").rows[0].folded;
    let saved = |block: &Block, tick| {
        let mut saved = SavedCharacters::new(2, options.spawn_kit.slots());
        block.sim.characters.capture(&mut saved, tick, |_| None);
        saved.rows.iter().find(|row| row.player == leaver).expect("the leaver's character").played
    };

    let filler = block.sim.spawn_mob(&block.shared, hunter, 40, 0, 0.0).expect("filler").handle;
    for (tick, player) in [(1, watcher), (2, leaver)] {
        assert!(block.shared.gates[NEWCOMER_GATE].claim(player));
        step_run_tick(&mut block, tick);
        assert!(matches!(poll_gate(&block.shared.gates[NEWCOMER_GATE]), Poll::Ready(Outcome::Admitted { .. })));
    }
    // The newcomer is asked first on the tick the leaver's slot comes free.
    let mut departure = 3;
    while (departure + hold + 1) % 3 != 0 {
        departure += 1;
    }
    for tick in 3..departure {
        step_run_tick(&mut block, tick);
    }
    assert!(block.shared.gates[AGAIN_GATE].claim(leaver));
    assert!(block.shared.gates[NEWCOMER_GATE].claim(newcomer));
    block.shared.lanes[1].leave();

    let free = departure + hold + 1;
    let no_slot = |block: &Block| block.sim.herds.as_ref().expect("herds").refused().no_slot;
    let (mut refused_before, mut played) = (0, None);
    for tick in departure..free {
        step_run_tick(&mut block, tick);
        if tick == departure {
            // The mob's room opens the tick after, so its slot comes free the tick after the leaver's.
            block.sim.actors.begin_tick(departure + 1);
            block.sim.despawn_mob(filler).expect("despawn filler");
            (refused_before, played) = (no_slot(&block), Some(saved(&block, tick)));
        }
        assert_eq!(poll_gate(&block.shared.gates[AGAIN_GATE]), Poll::Pending, "waits at tick {tick}");
        assert_eq!(poll_gate(&block.shared.gates[NEWCOMER_GATE]), Poll::Ready(Outcome::Full(Full::Seats)));
        assert!(block.shared.gates[NEWCOMER_GATE].claim(newcomer), "and knocks again");
        assert_eq!(Some(saved(&block, tick)), played, "no time of play runs at tick {tick}");
        assert_eq!(folded(&block), 10);
    }
    assert!(no_slot(&block) > refused_before, "the horde would come out, and finds no slot");

    step_run_tick(&mut block, free);
    assert!(matches!(poll_gate(&block.shared.gates[AGAIN_GATE]), Poll::Ready(Outcome::Admitted { seat: 1, .. })));
    assert_eq!(poll_gate(&block.shared.gates[NEWCOMER_GATE]), Poll::Ready(Outcome::Full(Full::Seats)));
    assert!(block.sim.characters.find(leaver).is_some() && block.sim.characters.find(newcomer).is_none());
    assert_eq!(folded(&block), 10, "the horde does not take the slot");

    step_run_tick(&mut block, free + 1);
    assert_eq!(folded(&block), 9, "and it has a place to come out at, with the next slot free");
}

#[test]
fn blocked_herd_does_not_starve_open_herd_beside_it() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let options = build_options(shared, |content| {
        content.world.max_edited_chunks = 36;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.near_radius_m = 8;
        herds.wide_radius_m = 16;
        herds.widen_after_s = 1;
        herds.edited_margin_m = 0;
    });
    let seeds = [place_seed(hunter, 12, 120, 0), place_seed(hunter, 12, 120, 50)];
    let mut block = new_block(shared, &options, &seeds);
    // Herd 1 has no ground anywhere within its wide radius; Herd 2 stands on open ground.
    fill_flat_column_box(&mut block, 120, 0, 18, FLAT_FLOOR_Y, AIR);
    spawn_player_at(&mut block, flat_pos(0.0, 0.0));

    let id2 = block.sim.herds.as_ref().expect("herds").rows[1].id;
    let first_tick = block.sim.step_herds(&block.shared);
    assert!(first_tick.placed > 0, "open herd must get turns on the first tick beside a blocked herd");
    let mut ticks = 1u32;
    while block.sim.herds.as_ref().expect("herds").rows[1].folded > 0 {
        ticks += 1;
        assert!(ticks <= 10, "open herd should finish quickly despite blocked neighbour");
        block.sim.step_herds(&block.shared);
    }
    assert_eq!(block.sim.mobs.live_in_herd(id2), 12);
    assert_eq!(block.sim.herds.as_ref().expect("herds").rows[0].folded, 12);
    assert!(block.sim.herds.as_ref().expect("herds").rows[0].wait_ticks >= 1);
}

struct HouseProbe {
    floor_m: (i32, i32),
    expected_floor_y: i32,
    roof_y: i32,
    wall_m: (i32, i32),
}

fn find_house_floor_and_wall(
    worldgen: &MorkWorldgen,
    seed: u64,
    blocks: &mork_core::world::block::MorkBlockTable,
) -> HouseProbe {
    let is_solid = |vx, vy, vz| blocks.solid(block_at(worldgen, seed, VoxelPos::new(vx, vy, vz)));
    let mut house_spot: Option<(i32, i32, i32, i32)> = None;
    let mut wall_spot: Option<(i32, i32)> = None;
    'search_house: for pz in -8..=8 {
        for px in -8..=8 {
            let Some(b) = building_at(worldgen, seed, px * 128 + 64, pz * 128 + 64) else { continue };
            if b.storeys < 2 {
                continue;
            }
            let roof_y = b.base + b.storeys * worldgen.shape.storey;
            for vz in (b.min_z + 2..=b.max_z - 2).step_by(2) {
                for vx in (b.min_x + 2..=b.max_x - 2).step_by(2) {
                    if vx % 2 != 0 || vz % 2 != 0 {
                        continue;
                    }
                    let floor_clear = (-1..=1).all(|dz| {
                        (-1..=1).all(|dx| {
                            is_solid(vx + dx, b.base, vz + dz)
                                && (1..=4).all(|dy| !is_solid(vx + dx, b.base + dy, vz + dz))
                        })
                    });
                    if floor_clear && house_spot.is_none() {
                        house_spot = Some((vx / 2, vz / 2, b.base + 1, roof_y));
                    }
                }
            }
            let wx = if b.min_x % 2 == 0 { b.min_x } else { b.min_x + 1 };
            let wz = if b.min_z % 2 == 0 { b.min_z } else { b.min_z + 1 };
            if is_solid(wx, b.base + 2, wz) && wall_spot.is_none() {
                wall_spot = Some((wx / 2, wz / 2));
            }
            if house_spot.is_some() && wall_spot.is_some() {
                break 'search_house;
            }
        }
    }
    let (east, south, expected_floor_y, roof_y) = house_spot.expect("multi-storey house with open ground floor");
    HouseProbe { floor_m: (east, south), expected_floor_y, roof_y, wall_m: wall_spot.expect("house wall column") }
}

fn find_natural_overhang(
    worldgen: &MorkWorldgen,
    seed: u64,
    blocks: &mork_core::world::block::MorkBlockTable,
) -> (i32, i32) {
    let mut reader = PointReader::new(*worldgen, seed);
    for vz in (0..=1000).step_by(2) {
        for vx in (0..=1000).step_by(2) {
            if building_at(worldgen, seed, vx, vz).is_some() {
                continue;
            }
            let mut h_max = i32::MIN;
            for dz in -1..=0 {
                for dx in -1..=0 {
                    h_max = h_max.max(reader.ground_height(vx + dx, vz + dz));
                }
            }
            if blocks.solid(reader.block(VoxelPos::new(vx, h_max + 2, vz)))
                || blocks.solid(reader.block(VoxelPos::new(vx, h_max + 3, vz)))
            {
                return (vx / 2, vz / 2);
            }
        }
    }
    panic!("natural terrain overhang exists on test seed")
}

#[test]
fn house_ground_floor_overhang_and_edited_chunk_margins() {
    let flat_shared = flat_herding_shared();
    let real_shared = herding_test_shared();
    let hunter_real = hunter_kind(real_shared);
    let hunter_flat = hunter_kind(flat_shared);
    let stone_flat = stone_block(flat_shared);

    // 1. Over a multi-storey house on real worldgen: lands on the ground floor, never the roof;
    // a spot centred on the house's wall is refused (`in_block`), not placed on the roof.
    let house_opts = build_options(real_shared, |content| {
        content.world.max_edited_chunks = 0;
        content.capacity.actors = 8;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.near_radius_m = 1;
        herds.wide_radius_m = 1;
        herds.body_area_m2 = 8.0; // spot 0 is exact centre (0, 0)
        herds.edited_margin_m = 0;
    });
    let worldgen: MorkWorldgen = house_opts.worldgen;
    let seed = house_opts.content.world.terrain_seed;
    let probe = find_house_floor_and_wall(&worldgen, seed, &house_opts.blocks);
    assert!(probe.roof_y > probe.expected_floor_y + 4, "multi-storey roof is well above ground floor");

    let (floor_east, floor_south) = probe.floor_m;
    let mut house_block = new_block(real_shared, &house_opts, &[place_seed(hunter_real, 1, floor_east, floor_south)]);
    #[allow(clippy::cast_precision_loss, reason = "house coordinate fits f32")]
    spawn_player_at(&mut house_block, pos_metres((floor_east - 120) as f32, 0.0, floor_south as f32));
    let out_house = house_block.sim.step_herds(&house_block.shared);
    assert_eq!(out_house.placed, 1, "should place on ground floor inside house");
    let (_, mob_actor) =
        house_block.sim.actors.iter().find(|(h, _)| house_block.sim.mobs.is_mob(h.id)).expect("placed mob");
    assert_eq!(
        mob_actor.state.position.voxel()[1],
        probe.expected_floor_y,
        "must land on ground floor ({}), not roof ({})",
        probe.expected_floor_y,
        probe.roof_y
    );

    let (wall_east, wall_south) = probe.wall_m;
    let mut wall_block = new_block(real_shared, &house_opts, &[place_seed(hunter_real, 1, wall_east, wall_south)]);
    #[allow(clippy::cast_precision_loss, reason = "wall coordinate fits f32")]
    spawn_player_at(&mut wall_block, pos_metres((wall_east - 120) as f32, 0.0, wall_south as f32));
    let out_wall = wall_block.sim.step_herds(&wall_block.shared);
    assert_eq!(out_wall.placed, 0, "wall column must be refused, never placed on roof");
    assert!(herd_stats(&wall_block).refused.in_block > 0);

    // 2. Under an overhang: refused with `in_block` (both on a natural worldgen overhang and under
    // an edited ceiling over flat ground), never placed on top of the overhang.
    let (overhang_east, overhang_south) = find_natural_overhang(&worldgen, seed, &house_opts.blocks);
    let mut nat_block =
        new_block(real_shared, &house_opts, &[place_seed(hunter_real, 1, overhang_east, overhang_south)]);
    #[allow(clippy::cast_precision_loss, reason = "overhang coordinate fits f32")]
    spawn_player_at(&mut nat_block, pos_metres((overhang_east - 120) as f32, 0.0, overhang_south as f32));
    assert_eq!(nat_block.sim.step_herds(&nat_block.shared).placed, 0, "natural overhang must be refused");
    assert!(herd_stats(&nat_block).refused.in_block > 0);

    let flat_spot_opts = |edited_margin_m: u32| {
        build_options(flat_shared, |content| {
            content.world.max_edited_chunks = 4;
            content.capacity.actors = 8;
            let herds = content.world.herds.as_mut().expect("herds");
            herds.near_radius_m = 1;
            herds.wide_radius_m = 1;
            herds.body_area_m2 = 8.0; // spot 0 is exact centre (0, 0)
            herds.edited_margin_m = edited_margin_m;
        })
    };
    let mut overhang_block = new_block(flat_shared, &flat_spot_opts(0), &[place_seed(hunter_flat, 1, 120, 0)]);
    fill_flat_column_box(&mut overhang_block, 120, 0, 2, FLAT_STAND_Y + 1, stone_flat);
    spawn_player_at(&mut overhang_block, flat_pos(0.0, 0.0));
    assert_eq!(overhang_block.sim.step_herds(&overhang_block.shared).placed, 0, "edited overhang must refuse");
    assert!(herd_stats(&overhang_block).refused.in_block > 0);

    // 3. Edited chunk margins: chunk (16, 12, 0) spans x in [128 m, 136 m).
    // With `edited_margin_m = 16`: 15 m (x = 151) and 16 m (x = 152) are refused; 17 m (x = 153)
    // is accepted; with `edited_margin_m = 0`, 15 m is accepted.
    let edited_chunk = ChunkPos::new(16, FLAT_FLOOR_Y >> SHIFT, 0);
    let edited_at = VoxelPos::new(edited_chunk.x << SHIFT, FLAT_FLOOR_Y + 10, 0);
    let chunk_east_m = (edited_chunk.x + 1) * i32::try_from(CHUNK_EDGE_METRES).expect("fits");
    assert_eq!(chunk_east_m, 136);

    for (dist_m, margin_m, expect_placed) in [(15, 16, 0), (16, 16, 0), (17, 16, 1), (15, 0, 1)] {
        let opts = flat_spot_opts(margin_m);
        let mut blk = new_block(flat_shared, &opts, &[place_seed(hunter_flat, 1, chunk_east_m + dist_m, 0)]);
        edit_voxel(&mut blk, edited_at, stone_flat);
        spawn_player_at(&mut blk, flat_pos(0.0, 0.0));
        let out = blk.sim.step_herds(&blk.shared);
        assert_eq!(out.placed, expect_placed, "dist={dist_m} m, margin={margin_m} m");
        let refused = herd_stats(&blk).refused.changed_ground;
        if expect_placed == 0 {
            assert_eq!(refused, u64::from(MAX_TRIES_PER_TICK), "dist={dist_m} m must be refused as changed_ground");
            assert_eq!(out.reads, 0, "changed_ground refusal must occur before any voxel read");
        } else {
            assert_eq!(refused, 0, "dist={dist_m} m, margin={margin_m} m must not hit changed_ground");
        }
    }
}

#[test]
fn quiet_wait_pauses_under_fold_after_and_resets_at_fold_after() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let options = build_options(shared, |content| {
        content.tick_hz = 10;
        content.world.max_edited_chunks = 16;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.near_radius_m = 4;
        herds.wide_radius_m = 12;
        herds.widen_after_s = 5; // 50 ticks
        herds.fold_after_s = 10; // 100 ticks
        herds.body_area_m2 = 4.0;
        herds.edited_margin_m = 0;
    });
    let mut block = new_block(shared, &options, &[place_seed(hunter, 2, 120, 0)]);
    // Block all near spots (<= 4 m) so the herd waits until widening at 50 ticks.
    fill_flat_column_box(&mut block, 120, 0, 5, FLAT_FLOOR_Y, AIR);
    let player = spawn_player_at(&mut block, flat_pos(0.0, 0.0));

    // Wait 30 active ticks.
    for _ in 0..30 {
        assert_eq!(block.sim.step_herds(&block.shared).placed, 0);
    }
    let after_30 = block.sim.herds.as_ref().expect("herds").rows[0];
    assert_eq!(after_30.wait_ticks, 30);
    assert_ne!(after_30.search, SearchProgress::ZERO);

    // Move player beyond 160 m for `fold_after_s - 1` ticks (99 ticks): wait & search pause.
    move_actor(&mut block, player, flat_pos(-100.0, 0.0));
    for _ in 0..99 {
        let out = block.sim.step_herds(&block.shared);
        assert_eq!((out.tries, out.placed), (0, 0));
    }
    let paused = block.sim.herds.as_ref().expect("herds").rows[0];
    assert_eq!(paused.wait_ticks, 30, "wait must pause while player is away");
    assert_eq!(paused.search, after_30.search, "search must pause while player is away");
    assert_eq!(paused.quiet_ticks, 99);

    // Return before `fold_after_s`: wait resumes from 30, so only 20 more active ticks until widen.
    move_actor(&mut block, player, flat_pos(0.0, 0.0));
    for _ in 0..19 {
        assert_eq!(block.sim.step_herds(&block.shared).placed, 0);
    }
    let before_widen = block.sim.herds.as_ref().expect("herds").rows[0];
    assert_eq!(before_widen.wait_ticks, 49);
    assert_eq!(before_widen.quiet_ticks, 0);

    // Move away again for full `fold_after_s` (100 ticks): wait and search reset to zero.
    move_actor(&mut block, player, flat_pos(-100.0, 0.0));
    for _ in 0..99 {
        block.sim.step_herds(&block.shared);
    }
    assert_eq!(block.sim.herds.as_ref().expect("herds").rows[0].wait_ticks, 49);
    block.sim.step_herds(&block.shared);
    let reset = block.sim.herds.as_ref().expect("herds").rows[0];
    assert_eq!(reset.wait_ticks, 0, "wait resets after fold_after_s quiet ticks");
    assert_eq!(reset.search, SearchProgress::ZERO, "search resets after fold_after_s quiet ticks");
    assert_eq!(reset.quiet_ticks, 0);

    // Return: must wait the full 50 active ticks before widening and placing.
    move_actor(&mut block, player, flat_pos(0.0, 0.0));
    for t in 0..50u32 {
        assert_eq!(block.sim.step_herds(&block.shared).placed, 0, "must not widen early at tick {t}");
    }
    let mut placed_after_reset = false;
    for _ in 0..5 {
        if block.sim.step_herds(&block.shared).placed > 0 {
            placed_after_reset = true;
            break;
        }
    }
    assert!(placed_after_reset, "must widen and place once the full 50 ticks elapse again");
}

#[test]
fn same_seed_and_inputs_twice_produce_identical_mobs_places_yaws_and_ticks() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let seeds = [place_seed(hunter, 10, 115, -10), place_seed(hunter, 8, 125, 15), place_seed(hunter, 6, 110, 25)];

    let run = |secret_seed: u64, tick_numbers: &[u64]| {
        let mut options = build_options(shared, |content| {
            content.tick_hz = 20;
            let herds = content.world.herds.as_mut().expect("herds");
            herds.near_radius_m = 8;
            herds.wide_radius_m = 24;
            herds.widen_after_s = 2;
        });
        // Enable 1-voxel stepped height variation across tiles so ground heights vary across spots.
        options.worldgen.stepped.flat_reach = 0;
        options.secret_seed = secret_seed;
        let mut block = new_block(shared, &options, &seeds);
        let p1 = spawn_player_at(&mut block, flat_pos(0.0, 0.0));
        let p2 = spawn_player_at(&mut block, flat_pos(-10.0, 15.0));

        let mut log = Vec::new();
        for (step_idx, &tick) in tick_numbers.iter().enumerate() {
            #[allow(clippy::cast_precision_loss, reason = "small step index")]
            let shift = step_idx as f32 * 0.5;
            move_actor(&mut block, p1, flat_pos(shift, 0.0));
            move_actor(&mut block, p2, flat_pos(-10.0 + shift * 0.5, 15.0));
            block.sim.actors.begin_tick(tick);
            let out = block.sim.step_herds(&block.shared);
            log.push((step_idx, out, live_herded_snapshot(&block)));
        }
        (log, block.sim.herds.as_ref().expect("herds").rows.clone(), herd_stats(&block))
    };

    let contiguous: Vec<u64> = (1..=30).collect();
    let skipped: Vec<u64> = (1..=30).map(|i| i * 7 + (i % 3)).collect();

    let (log_a, rows_a, stats_a) = run(0x1122_3344_5566_7788, &contiguous);
    let (log_b, rows_b, stats_b) = run(0x1122_3344_5566_7788, &skipped);
    assert_eq!(log_a, log_b, "same seed and inputs must match even when clock tick numbers skip");
    assert_eq!(rows_a, rows_b);
    assert_eq!(stats_a, stats_b);
    assert_eq!(stats_a.unfolded, 24, "all 24 members should unfold across the 30 steps");

    let (log_other, _, _) = run(0x8877_6655_4433_2211, &contiguous);
    let yaws_a: Vec<u16> = log_a.last().expect("steps").2.iter().map(|entry| entry.2).collect();
    let yaws_other: Vec<u16> = log_other.last().expect("steps").2.iter().map(|entry| entry.2).collect();
    assert_ne!(yaws_a, yaws_other, "facing must follow secret_seed");
}

#[test]
fn body_overlap_spot_read_cap_and_mid_try_tick_read_exhaustion() {
    // 1. Body overlap check: another actor at spot 0 refuses with `body` and 0 voxel reads.
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let body_opts = build_options(shared, |content| {
        let herds = content.world.herds.as_mut().expect("herds");
        herds.near_radius_m = 1;
        herds.wide_radius_m = 1;
        herds.body_area_m2 = 8.0; // spot 0 at exact centre (0, 0)
    });
    let mut body_block = new_block(shared, &body_opts, &[place_seed(hunter, 1, 120, 0)]);
    spawn_player_at(&mut body_block, flat_pos(0.0, 0.0));
    body_block.sim.spawn_mob(&body_block.shared, hunter, 240, 0, 0.0).expect("blocking mob");
    let out_body = body_block.sim.step_herds(&body_block.shared);
    assert_eq!(out_body.placed, 0);
    assert_eq!(out_body.reads, 0, "body overlap refusal happens before voxel reads");
    assert_eq!(herd_stats(&body_block).refused.body, u64::from(MAX_TRIES_PER_TICK));

    // 2. Per-spot 128-read cap and mid-try 500-read tick exhaustion.
    // A body 4 m wide and 4 m tall spans 8 x 8 x 8 = 512 voxels (> 128 per spot), so each spot
    // hits `MAX_READS_PER_SPOT` (128): three tries spend 384 reads (`refused.reads == 3`), and
    // the fourth try exhausts the remaining 116 reads of the 500-read tick budget without
    // advancing `search.spot` or falsely blaming that spot.
    let wide_shared = custom_habitus_flat_shared(2.0, 4.0, 1.0);
    let wide_hunter = hunter_kind(&wide_shared);
    let wide_opts = build_options(&wide_shared, |content| {
        let herds = content.world.herds.as_mut().expect("herds");
        herds.near_radius_m = 8;
        herds.wide_radius_m = 32;
        herds.body_area_m2 = 4.0;
    });
    let mut wide_block = new_block(&wide_shared, &wide_opts, &[place_seed(wide_hunter, 4, 120, 0)]);
    spawn_player_at(&mut wide_block, flat_pos(0.0, 0.0));

    let out_reads = wide_block.sim.step_herds(&wide_block.shared);
    let expected_full = MAX_READS_PER_TICK / MAX_READS_PER_SPOT; // 500 / 128 = 3
    assert_eq!(out_reads.tries, expected_full, "only completed tries count");
    assert_eq!(out_reads.reads, MAX_READS_PER_TICK, "tick stops cleanly at 500 reads");
    assert_eq!(out_reads.placed, 0);
    let stats_reads = herd_stats(&wide_block);
    assert_eq!(stats_reads.refused.reads, u64::from(expected_full));
    assert_eq!(stats_reads.refused.in_block, 0);
    assert_eq!(stats_reads.refused.no_ground, 0);
    assert_eq!(
        wide_block.sim.herds.as_ref().expect("herds").rows[0].search.spot,
        expected_full,
        "mid-try tick read exhaustion leaves cursor on spot {expected_full} to retry next tick"
    );
}

/// Checks over the map's faceted ground that the rectangle holding every seat and a horde, padded
/// in x and in z by a body's half-width plus 1 m, and the 16 m circle about the horde have solid
/// ground, no building or overhang standing above it, and at most a one-block rise or drop between
/// neighbouring columns. A failure names `what`.
fn assert_way_and_circle_walkable(what: &str, shared: &SharedContent, config: &ServerConfig, horde_vox: (i32, i32)) {
    use std::collections::HashMap;

    use mork_core::world::ground::{TestSquares, map_block_at, map_column_top};

    let worldgen = shared.worldgen();
    assert!(worldgen.is_faceted(), "{what}: demo set must run on faceted ground");
    let map = shared.map().unwrap_or_else(|| panic!("{what}: missing map"));
    let blocks = shared.table();
    let seed = config.world.terrain_seed;
    let squares = TestSquares::new(map.clone(), seed);
    let players = &config.players;
    let seats = i32::try_from(config.capacity.players).expect("small player count");
    let body_half_width_m = shared.actors().habitus_table().player().radius;
    // Half-width of a player's body plus at least 1 m on either side, rounded up to whole voxels.
    #[allow(clippy::cast_possible_truncation, reason = "small positive voxel margin")]
    let margin = ((body_half_width_m + 1.0) / VOXEL_METRES).ceil() as i32;
    let first_x = players.spawn_x;
    let last_x = players.spawn_x + (seats - 1) * players.spawn_spacing_voxels;
    let lo_x = first_x.min(last_x).min(horde_vox.0) - margin;
    let hi_x = first_x.max(last_x).max(horde_vox.0) + margin;
    let lo_z = players.spawn_z.min(horde_vox.1) - margin;
    let hi_z = players.spawn_z.max(horde_vox.1) + margin;

    let mut tops: HashMap<(i32, i32), i32> = HashMap::new();
    let top_of = |tops: &mut HashMap<(i32, i32), i32>, vx: i32, vz: i32| -> i32 {
        *tops.entry((vx, vz)).or_insert_with(|| {
            let sq = square_of_voxel(vx, vz);
            squares.make(sq);
            squares.read(sq, |built| {
                map_column_top(&worldgen, &map, built, seed, vx, vz, |block| blocks.solid(block))
            })
        })
    };

    let mut check_column = |vx: i32, vz: i32, where_at: &str| {
        let h = top_of(&mut tops, vx, vz);
        let sq = square_of_voxel(vx, vz);
        squares.make(sq);
        squares.read(sq, |built| {
            assert!(
                blocks.solid(map_block_at(&worldgen, &map, built, seed, VoxelPos::new(vx, h, vz))),
                "{what}: {where_at} column ({vx}, {vz}) ground {h} must be solid (no hole)"
            );
            assert!(
                !built.buildings.iter().any(|b| b.contains_column(vx, vz)),
                "{what}: {where_at} column ({vx}, {vz}) lies inside a building"
            );
            for up in 1..=4 {
                assert!(
                    !blocks.solid(map_block_at(&worldgen, &map, built, seed, VoxelPos::new(vx, h + up, vz))),
                    "{what}: {where_at} column ({vx}, {vz}) has solid block at y={} above ground {h}",
                    h + up
                );
            }
        });
        for (nx, nz) in [(vx + 1, vz), (vx - 1, vz), (vx, vz + 1), (vx, vz - 1)] {
            let nh = top_of(&mut tops, nx, nz);
            assert!(
                (nh - h).abs() <= 1,
                "{what}: {where_at} column ({vx}, {vz}) at {h} steps by {} to ({nx}, {nz}) at {nh}",
                nh - h
            );
        }
    };

    for vz in lo_z..=hi_z {
        for vx in lo_x..=hi_x {
            check_column(vx, vz, "corridor");
        }
    }

    // 16 m circle about the horde (`r = 32` voxels).
    let radius_vox = 32_i32;
    let r2 = radius_vox * radius_vox;
    for dz in -radius_vox..=radius_vox {
        for dx in -radius_vox..=radius_vox {
            if dx * dx + dz * dz <= r2 {
                check_column(horde_vox.0 + dx, horde_vox.1 + dz, "horde circle");
            }
        }
    }
}

#[test]
fn demo_hordes_way_is_walkable_from_every_seat_and_unfolds_on_open_ground() {
    assert_demo_ways("demo-hordes", 1);
}

#[test]
fn demo_horde_night_ways_are_walkable_from_every_seat_and_unfold_on_open_ground() {
    assert_demo_ways("demo-horde-night", 4);
}

/// Judges each of `set`'s fixed-place hordes, `place_seeds` of them: the way to it from the seats,
/// and that all of it comes out on the faceted open ground for a player near it.
fn assert_demo_ways(set: &str, place_seeds: usize) {
    let folder = mork_test_support::content::compiled(set);
    let shared = SharedContent::load(&folder).unwrap_or_else(|e| panic!("{set} shared: {e}"));
    let local = ServerLocal::load(&folder, &shared).unwrap_or_else(|e| panic!("{set} server: {e}"));
    let config = local.server.config();

    let mut judged = 0;
    for first in &local.herd_seeds {
        let HerdSeedPlacement::Place(place) = first.placement else {
            continue;
        };
        judged += 1;
        assert_demo_way(set, &shared, &config, first, place);
    }
    assert_eq!(judged, place_seeds, "{set}: fixed-place hordes");
}

/// One horde of `assert_demo_ways`, in a fresh block.
fn assert_demo_way(
    set: &str,
    shared: &SharedContent,
    config: &ServerConfig,
    first: &HerdSeed,
    HerdSeedPlace { x_m, z_m }: HerdSeedPlace,
) {
    use mork_core::movement::facets::{self, Limit, Reach};
    use mork_core::world::ground::map_column_top;

    let what = format!("{set} seed at ({x_m}, {z_m})");
    let worldgen = shared.worldgen();
    let seed = config.world.terrain_seed;
    let map = shared.map().unwrap_or_else(|| panic!("{what}: missing map"));
    let blocks = shared.table();
    let (horde_vx, horde_vz) = (x_m * 2, z_m * 2);

    assert_way_and_circle_walkable(&what, shared, config, (horde_vx, horde_vz));

    // Every zombie of the horde unfolds on the faceted ground and stands clear of terrain and plants.
    let mut options = build_options(shared, |content| {
        content.world.terrain_seed = seed;
        content.players = config.players;
        content.world.interest = config.world.interest;
        content.world.herds = config.world.herds;
        content.capacity.actors = config.capacity.actors;
    });
    options.worldgen = worldgen;
    let first_seed = place_seed(first.kind, first.min_count, x_m, z_m);
    let mut block = new_block(shared, &options, &[first_seed]);

    let player_x = (f64::from(config.players.spawn_x) + 0.5) * f64::from(VOXEL_METRES);
    // Stand 150 m north of the horde, at the start's x. Unfold reach (160 m) and interest reach
    // (96 m) are judged side by side in x and in z, not along the slant (`player_within_horizontal`),
    // so a home 75 m to the east or west of the start is still within the 160 m at which a horde
    // comes out and past the 96 m of what is told.
    let player_z = f64::from(z_m) - 150.0;
    let north_z_vox = (z_m - 150) * 2;
    let [min_sx, min_sz] = square_of_voxel(horde_vx - 64, horde_vz - 64);
    let [max_sx, max_sz] = square_of_voxel(horde_vx + 64, horde_vz + 64);
    for sz in min_sz..=max_sz {
        for sx in min_sx..=max_sx {
            block.sim.hold_square(&block.shared, [sx, sz]);
        }
    }
    let player_sq = square_of_voxel(config.players.spawn_x, north_z_vox);
    block.sim.hold_square(&block.shared, player_sq);
    let squares = crate::block::surveyed_squares(&block.shared.options);
    squares.make(player_sq);
    let player_top = squares.read(player_sq, |built| {
        map_column_top(&worldgen, &map, built, seed, config.players.spawn_x, north_z_vox, |b| blocks.solid(b))
    });
    let player_y = f64::from(player_top + 1) * f64::from(VOXEL_METRES);
    spawn_player_at(&mut block, MorkPosition::at_metres([player_x, player_y, player_z]).expect("in world"));

    for _ in 0..80 {
        block.sim.step_herds(&block.shared);
        if herd_stats(&block).unfolded == u64::from(first.min_count) {
            break;
        }
    }
    let stats = herd_stats(&block);
    assert_eq!(stats.unfolded, u64::from(first.min_count), "{what}: all {} zombies must unfold", first.min_count);
    assert_eq!(stats.refused.no_ground, 0, "{what}: no spot on open ground lacks ground");
    assert_eq!(stats.refused.in_block, 0, "{what}: no spot on open ground overlaps a block");

    let live = live_herded_snapshot(&block);
    assert_eq!(live.len(), usize::try_from(first.min_count).expect("count"), "{what}: live zombies");
    let habitus = options.habitus_table.of(first.kind).expect("zombie habitus");
    let reach = Reach::of(habitus, options.content.tick_hz, Limit::FIFTY_DEGREES);
    let step_box = block.sim.step_boxes[usize::from(first.kind)].expect("step box");
    let mut cells = facets::Cells::new(Limit::FIFTY_DEGREES);
    for (handle, actor) in block.sim.actors.iter() {
        if !block.sim.mobs.is_mob(handle.id) {
            continue;
        }
        let (low, high) = step_box.chunks(&actor.state.position);
        let plant_cols = step_box.plant_columns(&actor.state.position);
        let faceted = block.sim.reduced.faceted_mut().expect("faceted");
        let crate::sim::reduced::Prepared::Ready { view, .. } = faceted.prepare(
            low,
            high,
            plant_cols,
            &block.sim.residency,
            &block.sim.store,
            &options.blocks,
            options.plants.as_deref(),
            &block.sim.plant_removals,
            false,
        ) else {
            panic!("{what}: the squares of the step box are warm")
        };
        assert_eq!(
            crate::sim::reduced::check_standing_faceted(&mut cells, &reach, &actor.state, &view),
            crate::sim::reduced::GroundCheck::Clear,
            "{what}: zombie at {:?} must stand clear on faceted ground",
            actor.state.position.voxel()
        );
        assert!(
            !facets::overlaps_solid(&mut cells, habitus, &actor.state.position, &view),
            "{what}: zombie at {:?} must not overlap terrain or plants",
            actor.state.position.voxel()
        );
    }
}

#[test]
#[allow(clippy::too_many_lines, reason = "end-to-end cold/warm faceted slope unfold verification")]
fn faceted_unfold_uses_faceted_standing_check() {
    use mork_core::movement::MoveInput;
    use mork_core::movement::facets::{self, Limit, Reach};
    use mork_core::world::map::Q;

    let folder = mork_test_support::content::compiled("new-ground");
    let shared = SharedContent::load(&folder).expect("new-ground shared");
    let local = ServerLocal::load(&folder, &shared).expect("new-ground server");
    let seed = local.server.config().world.terrain_seed;
    let wg = shared.worldgen();
    let map = shared.map().expect("new-ground map");
    let zombie = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie");

    let mut options = build_options(&shared, |content| {
        content.world.terrain_seed = seed;
        content.world.herds = Some(base_herds_limits());
        content.world.interest.horizontal_m = 96;
        content.world.interest.vertical_m = 48;
        content.world.max_edited_chunks = 8;
        content.capacity.actors = 32;
    });
    options.worldgen = wg;

    // Sample on a ~28° open-land slope in `new-ground` where legacy `PointReader::ground_height`
    // disagrees with the faceted surface (+9.5 m).
    let (vx, vz) = (-446, 4218);
    let (x_m, z_m) = (vx / 2, vz / 2);
    let store = ChunkStore::new(seed, wg, &options.blocks, options.content.world.max_edited_chunks as usize);
    let plant_room = crate::storage::PlantRoom::of(&options.content, options.worldgen.is_faceted());
    let plants = mork_core::world::plants::PlantRemovalStore::new(plant_room.dig, plant_room.fell);
    let mut block =
        Block::from_world(&options, shared.payload(), &[], &[place_seed(zombie, 4, x_m, z_m)], store, plants, None)
            .expect("faceted block");

    // 1. The table has no square there: `try_unfold_one` refuses nonblockingly instead of blocking or
    // placing against legacy voxel ground.
    spawn_player_at(&mut block, MorkPosition::at_metres([f64::from(x_m - 120), 32.0, f64::from(z_m)]).expect("pos"));
    assert_eq!(block.sim.step_herds(&block.shared).placed, 0, "cold map square must not unfold");
    assert!(herd_stats(&block).refused.no_ground > 0, "cold square refusal is counted");

    // 2. Warm square: settle a zombie onto the ~28° faceted slope and verify `check_standing_faceted`
    // classifies borne, buried and floating heights accurately.
    let table = block.sim.store.table_squares().expect("new ground");
    assert_eq!(table.faults(), 0, "a square that is not there is no fault");
    let sq = square_of_voxel(vx, vz);
    let squares = crate::block::surveyed_squares(&block.shared.options);
    squares.make(sq);
    // The player's own ask puts it in the table in play; no tick of this rig hands one out.
    block.sim.hold_square(&block.shared, sq);
    let drawn_m = f64::from(squares.read(sq, |built| {
        let f00 = built.list.foot(&map, seed, i64::from(vx - 2), i64::from(vz - 2));
        let f11 = built.list.foot(&map, seed, i64::from(vx + 2), i64::from(vz + 2));
        i32::try_from((f00.ground + f11.ground).div_euclid(4 * Q)).expect("ground metres")
    }));

    let habitus = options.habitus_table.of(zombie).expect("zombie habitus");
    let reach = Reach::of(habitus, options.content.tick_hz, Limit::FIFTY_DEGREES);
    let mut state = ActorState {
        changing: 0,
        position: MorkPosition::at_metres([f64::from(vx) * 0.5, drawn_m + 2.0, f64::from(vz) * 0.5]).expect("pos"),
        velocity: [0.0; 3],
        grounded: false,
        yaw: 0,
        pitch: 0,
        mode: MorkMovementMode::Walk,
        grab_pending: false,
        ladder: None,
    };
    let step_box = block.sim.step_boxes[usize::from(zombie)].expect("step box");
    let mut cells = facets::Cells::new(Limit::FIFTY_DEGREES);
    for _ in 0..40 {
        let (low, high) = step_box.chunks(&state.position);
        let plant_cols = step_box.plant_columns(&state.position);
        let faceted = block.sim.reduced.faceted_mut().expect("faceted");
        let crate::sim::reduced::Prepared::Ready { view, .. } = faceted.prepare(
            low,
            high,
            plant_cols,
            &block.sim.residency,
            &block.sim.store,
            &options.blocks,
            options.plants.as_deref(),
            &block.sim.plant_removals,
            false,
        ) else {
            panic!("the squares of the box are there")
        };
        state = facets::step_actor(&mut cells, &reach, &state, MoveInput::default(), &view).state;
        if state.grounded {
            break;
        }
    }
    assert!(state.grounded, "zombie settles onto the ~28° faceted slope");

    let (low, high) = step_box.chunks(&state.position);
    let plant_cols = step_box.plant_columns(&state.position);
    let faceted = block.sim.reduced.faceted_mut().expect("faceted");
    let crate::sim::reduced::Prepared::Ready { view, .. } = faceted.prepare(
        low,
        high,
        plant_cols,
        &block.sim.residency,
        &block.sim.store,
        &options.blocks,
        options.plants.as_deref(),
        &block.sim.plant_removals,
        false,
    ) else {
        panic!("the squares of the box are there")
    };
    let mut check = |dy: f32| {
        let moved = ActorState { position: state.position.moved([0.0, dy, 0.0]).expect("in world"), ..state };
        crate::sim::reduced::check_standing_faceted(&mut cells, &reach, &moved, &view)
    };
    assert_eq!(check(0.0), crate::sim::reduced::GroundCheck::Clear, "settled zombie passes");
    assert_eq!(check(-0.15), crate::sim::reduced::GroundCheck::InBlock, "buried zombie refused");
    assert_eq!(check(0.10), crate::sim::reduced::GroundCheck::NoGround, "floating zombie refused");

    // 3. With warm square, `step_herds` unfolds onto the ~28° faceted slope using `seed_top` +
    // `stand_faceted`, and every placed zombie stands clear on the slope (never buried or airborne).
    assert_eq!(block.sim.step_herds(&block.shared).placed, 4, "warm faceted square unfolds herd onto the ~28° slope");
    let mut placed_mobs = 0usize;
    for (handle, actor) in block.sim.actors.iter() {
        if !block.sim.mobs.is_mob(handle.id) {
            continue;
        }
        placed_mobs += 1;
        let (low, high) = step_box.chunks(&actor.state.position);
        let plant_cols = step_box.plant_columns(&actor.state.position);
        let faceted = block.sim.reduced.faceted_mut().expect("faceted");
        let crate::sim::reduced::Prepared::Ready { view, .. } = faceted.prepare(
            low,
            high,
            plant_cols,
            &block.sim.residency,
            &block.sim.store,
            &options.blocks,
            options.plants.as_deref(),
            &block.sim.plant_removals,
            false,
        ) else {
            panic!("the squares of the box are there")
        };
        assert_eq!(
            crate::sim::reduced::check_standing_faceted(&mut cells, &reach, &actor.state, &view),
            crate::sim::reduced::GroundCheck::Clear,
            "unfolded zombie must stand clear on the faceted slope"
        );
        assert!(
            !facets::overlaps_solid(&mut cells, habitus, &actor.state.position, &view),
            "unfolded zombie must not overlap terrain or plants"
        );
    }
    assert_eq!(placed_mobs, 4, "all four herd zombies unfolded");
}

/// The old ground counts voxel reads and is not touched by the faceted pass's cost and held try: these
/// are the tries, reads and places of three hordes on flat stepped ground as they were before both.
#[test]
fn the_old_ground_keeps_its_reads_and_every_placed_position() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let options = build_options(shared, |_| {});
    let seeds = [place_seed(hunter, 30, 120, 0), place_seed(hunter, 20, 100, 6), place_seed(hunter, 9, -90, -40)];
    let mut block = new_block(shared, &options, &seeds);
    spawn_player_at(&mut block, flat_pos(0.0, 0.0));
    // FNV-1a over each tick's counts, then over each placed body.
    let mut digest = 0xcbf2_9ce4_8422_2325_u64;
    let mut mix = |value: u32| digest = (digest ^ u64::from(value)).wrapping_mul(0x0100_0000_01b3);
    let (mut tries, mut reads, mut placed) = (0, 0, 0);
    for _ in 0..12 {
        let out = block.sim.step_herds(&block.shared);
        for value in [out.tries, out.reads, out.placed] {
            mix(value);
        }
        (tries, reads, placed) = (tries + out.tries, reads + out.reads, placed + out.placed);
    }
    for (herd, position, yaw) in live_herded_snapshot(&block) {
        mix(herd);
        mix(u32::from(yaw));
        for axis in 0..3 {
            mix(position.chunk[axis].cast_unsigned());
            mix(position.offset[axis].to_bits());
        }
    }
    assert_eq!((tries, reads, placed, digest), (188, 1281, 59, 16_664_943_987_754_368_200));
}

/// What a tick left: every actor, and the herds' counts.
type Unfolded = (Vec<(ActorHandle, Actor)>, HerdStats);

/// A horde comes out 120 m from a player on new ground, where no square is there as it begins: what each tick left.
fn a_horde_comes_out(building: Building) -> Vec<Unfolded> {
    let folder = mork_test_support::content::compiled("new-ground");
    let shared = SharedContent::load(&folder).expect("new-ground shared");
    let local = ServerLocal::load(&folder, &shared).expect("new-ground server");
    let zombie = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie");
    let mut options = build_options(&shared, |content| {
        content.world.terrain_seed = local.server.config().world.terrain_seed;
        content.world.herds = Some(base_herds_limits());
        content.world.interest.horizontal_m = 96;
        content.world.interest.vertical_m = 48;
        content.world.max_edited_chunks = 8;
        content.capacity.actors = 32;
    });
    options.worldgen = shared.worldgen();
    let (x_m, z_m) = (-223, 2109);
    let mut block = new_block(&shared, &options, &[place_seed(zombie, 6, x_m, z_m)]);
    let at = MorkPosition::at_metres([f64::from(x_m - 120), 32.0, f64::from(z_m)]).expect("pos");
    let player = spawn_player_at(&mut block, at);
    (block.sim.clients[0].seat, block.sim.clients[0].actor) = (Seat::Occupied, Some(player));
    let Block { shared, mut sim, .. } = block;
    ticking(&shared, &mut sim, building, |sim, step| {
        (0..200)
            .map(|_| {
                step(sim);
                let actors = sim.actors.iter().map(|(handle, actor)| (handle, *actor)).collect();
                (actors, shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).herds)
            })
            .collect()
    })
}

#[test]
fn a_horde_comes_out_the_same_however_fast_its_squares_are_made() {
    let prompt = a_horde_comes_out(Building::Promptly);
    let slow = a_horde_comes_out(Building::Behind);
    let (actors, herds) = prompt.last().expect("ticks");
    assert!(actors.len() > 1 && herds.refused.no_ground > 0, "came out after refusals: {herds:?}");
    for (tick, (prompt, slow)) in prompt.iter().zip(&slow).enumerate() {
        assert_eq!(prompt, slow, "tick {}", tick + 1);
    }
}
