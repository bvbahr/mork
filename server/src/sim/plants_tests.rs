//! Standing-plant collision tests for near and far zombies and horde unfolding
//! (`DESIGN-obstacles.md` §2, "For the horde's lead", commit 3b):
//! 1. Golden bare-wall lockstep replay (straight & diagonal walls, doorway choke, pack courses
//!    with standing and walking players, and seam promotion across both tiers — §2 case 5).
//! 2. Diagonal radial stop (both horizontal velocities nonzero) enters `MobState::Blocked`,
//!    at-reach trunk missed by middle line enters `Blocked` (never `AtPlayer`), and §2 case 2
//!    lateral-offset / obstacle / distance / phase matrix.
//! 3. Far zombie crossing woods never overlaps trunks before or after promotion (`<= 0.15 m`
//!    parity on unjumpable trunks and low rocks `<= 0.60 m`), and `herds/unfold.rs` refuses
//!    trunk-occupied spots via `reduced::check_standing_faceted`, charges cold plant columns to
//!    reads, and keeps felled plants out of changed ground.
//! 4. Fresh `spawn_mob` and restored `Sim::restore` mobs inside trunks/boulders relocate clear
//!    while a restored mob on an already-removed plant keeps its exact saved spot (§2 case 4).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::similar_names,
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "small test coordinates and multi-step scenario tests"
)]

use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use mork_core::actors::position::MorkPosition;
use mork_core::content::{
    BashContent, HerdSeed, HerdSeedPlace, HerdSeedPlacement, HuntContent, ServerHerdsContent, ServerLocal,
    SharedContent, Toughness,
};
use mork_core::movement::facets::{self, CELL_VOXELS, Cells, ChunkGround, Limit, NODES, NODES_A_SIDE};
use mork_core::movement::{ActorState, FULL_INPUT, MoveInput, duration_ticks};
use mork_core::world::block::MorkBlockId;
use mork_core::world::chunk::air;
use mork_core::world::coords::local_index;
use mork_core::world::ground::MapSquares;
use mork_core::world::map::Q;
use mork_core::world::plants::{
    ColumnPlants, Plant, PlantId, PlantKind, PlantRemovalStore, PlantRules, PlantShape, Pool,
};
use mork_core::world::store::ChunkStore;
use mork_core::world::voxel::Voxel;
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};

use crate::actors::{Actor, ActorHandle};
use crate::block::Block;
use crate::mobs::{Mob, Sample, Target, Tier};
use crate::stats::MobState;
use crate::storage::{Cut, Room, SavedMob, Seeds, WorldFile};

use super::hearing::drive;
use super::reduced::{GroundCheck, Prepared, check_standing_faceted};
use super::states::{FacetQuery, Stepped, state_of_with, straight_to_seen};
use super::tests::Arena;
use super::{FacetGround, TestPlants};

const EAST: u16 = 16_384;
const SOUTH_EAST: u16 = 8_192;

fn new_ground_shared() -> &'static (SharedContent, mork_core::content::ServerConfig, u8) {
    static SHARED: OnceLock<(SharedContent, mork_core::content::ServerConfig, u8)> = OnceLock::new();
    SHARED.get_or_init(|| {
        let folder = mork_test_support::content::compiled("new-ground");
        let shared = SharedContent::load(&folder).expect("new-ground shared loads");
        let ServerLocal { server, ramp_cap, .. } = ServerLocal::load(&folder, &shared).expect("new-ground server");
        (shared, server.config(), ramp_cap)
    })
}

fn new_ground_options(actors_cap: u32, max_edited: u32, with_plants: bool, strength: u32) -> crate::ServerOptions {
    let (shared, base_cfg, ramp_cap) = new_ground_shared();
    let mut cfg = *base_cfg;
    cfg.capacity.players = 2;
    cfg.capacity.actors = actors_cap;
    cfg.capacity.characters = 4;
    cfg.world.max_edited_chunks = max_edited;
    cfg.world.generation_threads = 1;
    cfg.world.sim_reach.horizontal_m = 8;
    cfg.world.sim_reach.vertical_m = 8;
    cfg.world.load_ticks = 1;
    let mut options = crate::block::options_of(shared, &cfg, *ramp_cap);
    let mut actors = shared.actors().clone();
    if let Some(z) = actors.kinds.get_mut("mork.bestiary:zombie_1") {
        z.bash = Some(BashContent { strength, interval_s: 0.2, windup_s: 0.1 });
    }
    options.hunt_table = actors.hunt_table();
    if !with_plants {
        options.plants = None;
    }
    options
}

fn install_faceted_field(
    arena: &mut Arena,
    chunks: &[RangeInclusive<i32>; 3],
    depth_fn: impl Fn(i32, i32, i32) -> i16,
    fill_block: impl Fn(i32, i32, i32) -> MorkBlockId,
) {
    for cy in chunks[1].clone() {
        for cz in chunks[2].clone() {
            for cx in chunks[0].clone() {
                let pos = ChunkPos::new(cx, cy, cz);
                let low = pos.voxel(0);
                let mut nodes = [0i16; NODES];
                for iy in 0..NODES_A_SIDE {
                    for iz in 0..NODES_A_SIDE {
                        for ix in 0..NODES_A_SIDE {
                            let wx = low.x + i32::try_from(ix * CELL_VOXELS).expect("small");
                            let wy = low.y + i32::try_from(iy * CELL_VOXELS).expect("small");
                            let wz = low.z + i32::try_from(iz * CELL_VOXELS).expect("small");
                            nodes[ix + NODES_A_SIDE * (iz + NODES_A_SIDE * iy)] = depth_fn(wx, wy, wz);
                        }
                    }
                }
                let ground = ChunkGround::new(nodes);
                let mut blocks = air();
                for ly in 0..16usize {
                    for lz in 0..16usize {
                        for lx in 0..16usize {
                            if ground.filled([lx, ly, lz]) {
                                let wx = low.x + i32::try_from(lx).expect("0..16");
                                let wy = low.y + i32::try_from(ly).expect("0..16");
                                let wz = low.z + i32::try_from(lz).expect("0..16");
                                blocks[local_index(lx, ly, lz)] =
                                    Voxel::bare(fill_block(wx, wy, wz)).expect("natural block fits");
                            }
                        }
                    }
                }
                arena.sim.residency.replace_test_chunk(pos, blocks, ground);
            }
        }
    }
}

fn spawn_mob_at(arena: &mut Arena, kind: u8, state: ActorState) -> ActorHandle {
    let sight = arena.shared.options.sight_table.spec(kind).copied();
    let hunt = arena.shared.options.hunt_table.of(kind);
    let handle = arena.sim.actors.spawn(Actor::new(kind, state)).expect("actor room");
    arena
        .sim
        .mobs
        .insert(handle, Mob::new(sight, hunt, arena.shared.options.content.tick_hz, None, None, arena.sim.ran));
    handle
}

fn clear_plants_in(arena: &mut Arena, cols_x: RangeInclusive<i32>, cols_z: RangeInclusive<i32>) {
    for cz in cols_z {
        for cx in cols_x.clone() {
            let col = ColumnPos::new(cx, cz);
            for cell in 0..4u8 {
                let _ = arena.sim.plant_removals.remove(PlantId::new(col, cell), Pool::FellingPool);
            }
        }
    }
}

fn flat_depth(surface_vox: i32) -> impl Fn(i32, i32, i32) -> i16 {
    move |_wx, wy, _wz| {
        let d = (surface_vox - wy) * 256;
        i16::try_from(d.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).expect("clamped")
    }
}

fn slope_26_depth(wx: i32, wy: i32, _wz: i32) -> i16 {
    let d = 4 * 256 + 160 + (wx * 128) - wy * 256;
    i16::try_from(d.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).expect("clamped")
}

fn make_paired_arenas(actors_cap: u32, strength: u32) -> (Arena, Arena, u8, MorkBlockId, MorkBlockId, MorkBlockId) {
    let (shared, _, _) = new_ground_shared();
    let z_kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie_1");
    let dirt = shared.blocks().id("mork.natural-world:dirt").expect("dirt");
    let wood = shared.blocks().id("mork.building-blocks:wood").expect("wood");
    let brick = shared.blocks().id("mork.building-blocks:brick").expect("brick");

    let opt_on = new_ground_options(actors_cap, 32, true, strength);
    let opt_off = new_ground_options(actors_cap, 32, false, strength);
    let mut a_on = Arena::on(&opt_on, Block::allocate(&opt_on, &[], &[]));
    let mut a_off = Arena::on(&opt_off, Block::allocate(&opt_off, &[], &[]));
    for a in [&mut a_on, &mut a_off] {
        a.centre = (8, 8);
        a.floor_y = 8;
        a.add_player(0, 0.0, 0.0);
        a.settle();
    }
    clear_plants_in(&mut a_on, -2..=2, -2..=2);
    (a_on, a_off, z_kind, dirt, wood, brick)
}

fn assert_step_lockstep(
    label: &str,
    a_on: &mut Arena,
    a_off: &mut Arena,
    mobs_on: &[ActorHandle],
    mobs_off: &[ActorHandle],
    watched_voxels: &[VoxelPos],
    ticks: u64,
    mut per_tick: impl FnMut(&mut Arena, &mut Arena, u64),
) {
    for t in 0..ticks {
        per_tick(a_on, a_off, t);
        a_on.step_tick();
        a_off.step_tick();
        assert_eq!(a_on.sim.states, a_off.sim.states, "{label}: MobStates diverged at tick {t}");
        assert_eq!(
            a_on.sim.store.edited_chunks(),
            a_off.sim.store.edited_chunks(),
            "{label}: edited_chunks diverged at tick {t}"
        );
        for (&hon, &hoff) in mobs_on.iter().zip(mobs_off) {
            let son = a_on.sim.actors.get(hon).expect("on").state;
            let soff = a_off.sim.actors.get(hoff).expect("off").state;
            assert_eq!(son.position, soff.position, "{label}: position diverged at tick {t}");
            assert_eq!(son.velocity, soff.velocity, "{label}: velocity diverged at tick {t}");
            assert_eq!(son.grounded, soff.grounded, "{label}: grounded diverged at tick {t}");
            assert_eq!(
                a_on.sim.mobs.get(hon).expect("mob").tier,
                a_off.sim.mobs.get(hoff).expect("mob").tier,
                "{label}: tier diverged at tick {t}"
            );
        }
        let d_on = &a_on.sim.bashing.as_ref().expect("bashing").damage;
        let d_off = &a_off.sim.bashing.as_ref().expect("bashing").damage;
        for &v in watched_voxels {
            assert_eq!(
                d_on.taken(v, a_on.sim.ran),
                d_off.taken(v, a_off.sim.ran),
                "{label}: damage at {v:?} diverged at tick {t}"
            );
            assert_eq!(
                a_on.sim.residency.voxel(v),
                a_off.sim.residency.voxel(v),
                "{label}: voxel at {v:?} diverged at tick {t}"
            );
        }
    }
}

fn run_golden_straight_and_diagonal_walls() {
    // 1. Straight wooden wall bash (break tick & damage ticks).
    let (mut a_on, mut a_off, z_kind, dirt, wood, brick) = make_paired_arenas(16, 40);
    let mut watched = Vec::new();
    for a in [&mut a_on, &mut a_off] {
        install_faceted_field(a, &[-1..=1, -1..=1, -1..=1], flat_depth(8), |_, _, _| dirt);
        for vz in 4..=12 {
            for vy in 8..=13 {
                let v = VoxelPos::new(10, vy, vz);
                let _ = a.sim.edit(v, wood, &a.shared);
                if watched.len() < 54 {
                    watched.push(v);
                }
            }
        }
    }
    let reach = a_on.sim.facet_reaches[usize::from(z_kind)].expect("reach");
    let mut cells = Cells::new(Limit::walk());
    let start = facets::stand(&mut cells, &reach, 7, 8, 4..14, &a_on.sim.residency).expect("stand");
    let player_on = a_on.sim.clients[0].actor.expect("p");
    let player_off = a_off.sim.clients[0].actor.expect("p");
    let goal = MorkPosition::of_voxel_centre([13, 9, 8]);
    // Place the player on the far side of the wall so the zombie hunts into the wall instead of
    // standing beside the player on the near side.
    a_on.sim.actors.get_mut(player_on).expect("p").state.position = goal;
    a_off.sim.actors.get_mut(player_off).expect("p").state.position = goal;
    let m_on = spawn_mob_at(&mut a_on, z_kind, start);
    let m_off = spawn_mob_at(&mut a_off, z_kind, start);
    a_on.sim.mobs.get_mut(m_on).unwrap().hunt.as_mut().unwrap().target =
        Some(Target { handle: player_on, last_seen: goal, ticks_unseen: 0 });
    a_off.sim.mobs.get_mut(m_off).unwrap().hunt.as_mut().unwrap().target =
        Some(Target { handle: player_off, last_seen: goal, ticks_unseen: 0 });
    assert_step_lockstep("straight-wood-wall", &mut a_on, &mut a_off, &[m_on], &[m_off], &watched, 80, |_, _, _| {});
    assert!(a_on.sim.states.of(MobState::Blocked) > 0, "straight wall course actually exercised Blocked state");

    // 2. Diagonal / sloped brick wall + doorway choke course.
    let (mut b_on, mut b_off, z_kind, dirt, _, _) = make_paired_arenas(16, 10);
    for a in [&mut b_on, &mut b_off] {
        install_faceted_field(a, &[-1..=1, -1..=1, -1..=1], slope_26_depth, |_, _, _| dirt);
        for vz in (2..=14).filter(|vz| !(8..=9).contains(vz)) {
            for vy in 9..=14 {
                let _ = a.sim.edit(VoxelPos::new(8, vy, vz), brick, &a.shared);
            }
        }
    }
    let s1 = facets::stand(&mut cells, &reach, 5, 5, 0..16, &b_on.sim.residency).expect("s1");
    let s2 = facets::stand(&mut cells, &reach, 5, 11, 0..16, &b_on.sim.residency).expect("s2");
    let p1 = b_on.sim.clients[0].actor.expect("p");
    let p2 = b_off.sim.clients[0].actor.expect("p");
    let goal_diag = MorkPosition::of_voxel_centre([12, 11, 9]);
    let mut on_mobs = Vec::new();
    let mut off_mobs = Vec::new();
    for s in [s1, s2] {
        let h1 = spawn_mob_at(&mut b_on, z_kind, s);
        let h2 = spawn_mob_at(&mut b_off, z_kind, s);
        b_on.sim.mobs.get_mut(h1).unwrap().hunt.as_mut().unwrap().target =
            Some(Target { handle: p1, last_seen: goal_diag, ticks_unseen: 0 });
        b_off.sim.mobs.get_mut(h2).unwrap().hunt.as_mut().unwrap().target =
            Some(Target { handle: p2, last_seen: goal_diag, ticks_unseen: 0 });
        on_mobs.push(h1);
        off_mobs.push(h2);
    }
    assert_step_lockstep("diagonal-slope-choke", &mut b_on, &mut b_off, &on_mobs, &off_mobs, &[], 90, |_, _, _| {});
}

fn run_golden_pack_courses() {
    // Pack of 8 spaced hunters at a doorway (standing player, then walking player, matching `sim/pack.rs`).
    for walking_player in [false, true] {
        let (mut a_on, mut a_off, z_kind, dirt, _, brick) = make_paired_arenas(24, 10);
        for a in [&mut a_on, &mut a_off] {
            install_faceted_field(a, &[-1..=1, -1..=1, -1..=1], flat_depth(8), |_, _, _| dirt);
            for vz in (1..=15).filter(|vz| !(7..=8).contains(vz)) {
                for vy in 8..=13 {
                    let _ = a.sim.edit(VoxelPos::new(10, vy, vz), brick, &a.shared);
                }
            }
        }
        let reach = a_on.sim.facet_reaches[usize::from(z_kind)].expect("reach");
        let mut cells = Cells::new(Limit::walk());
        let p_on = a_on.sim.clients[0].actor.expect("p");
        let p_off = a_off.sim.clients[0].actor.expect("p");
        let p_state = facets::stand(&mut cells, &reach, 13, 8, 4..14, &a_on.sim.residency).expect("player stand");
        a_on.sim.actors.get_mut(p_on).unwrap().state = p_state;
        a_off.sim.actors.get_mut(p_off).unwrap().state = p_state;

        let mut on_mobs = Vec::new();
        let mut off_mobs = Vec::new();
        for row in [5_i32, 7] {
            for col in [6_i32, 7, 8, 9] {
                let st = facets::stand(&mut cells, &reach, row, col, 4..14, &a_on.sim.residency).expect("pack");
                let h1 = spawn_mob_at(&mut a_on, z_kind, st);
                let h2 = spawn_mob_at(&mut a_off, z_kind, st);
                a_on.sim.mobs.get_mut(h1).unwrap().hunt.as_mut().unwrap().target =
                    Some(Target { handle: p_on, last_seen: p_state.position, ticks_unseen: 0 });
                a_off.sim.mobs.get_mut(h2).unwrap().hunt.as_mut().unwrap().target =
                    Some(Target { handle: p_off, last_seen: p_state.position, ticks_unseen: 0 });
                on_mobs.push(h1);
                off_mobs.push(h2);
            }
        }
        let label = if walking_player { "pack-door-walking" } else { "pack-door-standing" };
        assert_step_lockstep(label, &mut a_on, &mut a_off, &on_mobs, &off_mobs, &[], 90, |on, off, t| {
            if walking_player {
                let yaw = if (t / 30).is_multiple_of(2) { 0 } else { 32_768 };
                drive(on, 0, yaw, FULL_INPUT, None);
                drive(off, 0, yaw, FULL_INPUT, None);
            }
        });
    }
}

fn run_golden_seam_promotion() {
    // §2 case 5: bare walls across chunk seams on both tiers and through promotion.
    let (shared, _, _) = new_ground_shared();
    let z_kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie_1");
    let opt_on = new_ground_options(16, 16, true, 10);
    let opt_off = new_ground_options(16, 16, false, 10);
    let mut a_on = Arena::on(&opt_on, Block::allocate(&opt_on, &[], &[]));
    let mut a_off = Arena::on(&opt_off, Block::allocate(&opt_off, &[], &[]));
    // Warm surrounding squares and clear plant masks over a plant-free strip across chunk seam cx = 0 -> 1.
    let squares = a_on.shared.squares.as_ref().expect("squares").clone();
    for cx in -2..=4 {
        for cz in -2..=2 {
            let col = ColumnPos::new(cx, cz);
            squares.warm(MapSquares::square_of(col.key()));
            for cell in 0..4u8 {
                let _ = a_on.sim.plant_removals.remove(PlantId::new(col, cell), Pool::FellingPool);
            }
        }
    }
    // Spawn a player far away first so the mob runs in reduced tier, then move player near seam to promote.
    let (mob_on, mob_off) = (
        a_on.sim.spawn_mob(&a_on.shared, z_kind, 15, 8, 90.0).expect("spawn on").handle,
        a_off.sim.spawn_mob(&a_off.shared, z_kind, 15, 8, 90.0).expect("spawn off").handle,
    );
    let mob_pos = a_on.sim.actors.get(mob_on).unwrap().state.position;
    let far_pos =
        MorkPosition { chunk: [mob_pos.chunk[0] - 4, mob_pos.chunk[1], mob_pos.chunk[2]], offset: mob_pos.offset };
    for a in [&mut a_on, &mut a_off] {
        a.centre = (8, 8);
        a.floor_y = 8;
        let p = a.add_player(0, 0.0, 0.0);
        a.sim.actors.get_mut(p).unwrap().state.position = far_pos;
        a.settle();
    }
    let p_on = a_on.sim.clients[0].actor.expect("p");
    let p_off = a_off.sim.clients[0].actor.expect("p");
    let goal = mob_pos.moved([3.0, 0.0, 0.0]).expect("across seam");
    a_on.sim.mobs.get_mut(mob_on).unwrap().hunt.as_mut().unwrap().target =
        Some(Target { handle: p_on, last_seen: goal, ticks_unseen: 0 });
    a_off.sim.mobs.get_mut(mob_off).unwrap().hunt.as_mut().unwrap().target =
        Some(Target { handle: p_off, last_seen: goal, ticks_unseen: 0 });
    let mut saw_reduced = false;
    let mut saw_full = false;
    assert_step_lockstep("seam-promotion", &mut a_on, &mut a_off, &[mob_on], &[mob_off], &[], 70, |on, off, t| {
        saw_reduced |= on.sim.mobs.get(mob_on).unwrap().tier != Tier::Full;
        saw_full |= on.sim.mobs.get(mob_on).unwrap().tier == Tier::Full;
        if t == 25 {
            // Bring player into sim reach so the mob promotes across the chunk seam.
            let near = on.sim.actors.get(mob_on).unwrap().state.position;
            on.sim.actors.get_mut(p_on).unwrap().state.position = near;
            off.sim.actors.get_mut(p_off).unwrap().state.position = near;
            on.settle();
            off.settle();
        }
    });
    assert!(saw_reduced && saw_full, "seam promotion test exercised both reduced and full tiers");
}

/// Commit 3b & §2 case 5: golden bare-wall lockstep replay (straight & diagonal walls, doorway
/// choke, 8-hunter pack courses with standing and walking players, and seam promotion) agrees
/// bit-for-bit with and without plant collision enabled.
#[test]
fn golden_bare_wall_lockstep_replay_bit_exact() {
    run_golden_straight_and_diagonal_walls();
    run_golden_pack_courses();
    run_golden_seam_promotion();
}

fn synthetic_rules() -> PlantRules {
    let t = Toughness { threshold: 6, durability: 80 };
    PlantRules {
        kinds: vec![
            PlantKind { shape: PlantShape::PineLow, radius_mm: 500, height_mm: 6_000, tree: true, toughness: t },
            PlantKind { shape: PlantShape::Boulder, radius_mm: 1_500, height_mm: 1_500, tree: false, toughness: t },
        ],
        countries: Vec::new(),
    }
}

fn m_to_q(m: f64) -> i64 {
    (m * f64::from(2 * Q as i32)).round() as i64
}

fn make_synthetic_plant(x_m: f64, z_m: f64, y_m: f64, kind: u8) -> Plant {
    Plant { at: [m_to_q(x_m), m_to_q(z_m)], height: m_to_q(y_m), steep: 0, kind, large: false, look: 0 }
}

fn run_hunter_obstacle_case(
    arena: &Arena,
    habitus: &mork_core::content::MorkHabitus,
    reach: &facets::Reach,
    hunt: HuntContent,
    tick_hz: u32,
    rules: &PlantRules,
    kind: u8,
    radius_m: f64,
    offset_m: f64,
    target_d_m: f64,
    near_stuck_phase: bool,
) -> (bool, bool) {
    let dt = 1.0 / tick_hz as f32;
    let stuck_ticks = duration_ticks(hunt.stuck_s, tick_hz);
    let obs_x = 4.0_f64;
    let obs_z = 4.0_f64;
    let col = ColumnPos::new(0, 0);
    let mut plants = ColumnPlants::EMPTY;
    plants.plants[0] = Some(make_synthetic_plant(obs_x, obs_z, 4.0, kind));
    let test = TestPlants { rules, col, plants };
    let mut cells = Cells::new(Limit::walk());

    let start_x = obs_x - radius_m - f64::from(habitus.radius) - 0.35;
    let mut state = ActorState {
        position: MorkPosition::at_metres([start_x, 4.0, obs_z + offset_m]).expect("start"),
        grounded: true,
        yaw: EAST,
        ..ActorState::default()
    };
    let target = MorkPosition::at_metres([obs_x + target_d_m, 4.0, obs_z + offset_m]).expect("target");
    let mut sample = Sample::NONE;
    if near_stuck_phase {
        let _ = sample.stood_for(&state.position, 0, hunt.stuck_m);
    }
    let tick_base = if near_stuck_phase { stuck_ticks.saturating_sub(2) } else { 0 };
    let mut saw_blocked = false;
    let mut bypassed = false;
    for t in 0..180u64 {
        let ground = FacetGround::with_test_plants(&arena.sim.residency, test);
        let mut fq = FacetQuery { cells: &mut cells, ground };
        let intent = straight_to_seen(habitus, hunt.arrive_m, dt, &state, &target, &arena.sim.residency, Some(&mut fq));
        let ground = FacetGround::with_test_plants(&arena.sim.residency, test);
        let tried = facets::tried(reach, &state, intent);
        let res = facets::step_jumping_actor(&mut cells, reach, &state, intent, &ground);
        assert!(!facets::overlaps_solid(&mut cells, habitus, &res.state.position, &ground), "never overlaps obstacle");
        state = res.state;
        let stood = sample.stood_for(&state.position, tick_base + t, hunt.stuck_m);
        let stuck = stood >= stuck_ticks;
        let stepped = Stepped {
            habitus,
            hunt,
            tried,
            after: state,
            intent,
            place: target,
            in_sight: true,
            reset_sample: false,
            held: false,
            blocked_plant: res.blocked_plant,
        };
        let mut fq = FacetQuery { cells: &mut cells, ground };
        let (mob_state, _) = state_of_with(&stepped, stuck, &arena.sim.residency, Some(&mut fq));
        assert_ne!(
            mob_state,
            MobState::StuckUnobstructed,
            "kind={kind} off={offset_m} D={target_d_m} phase={near_stuck_phase}: stalled hunter must not report StuckUnobstructed"
        );
        let px = f64::from(state.position.chunk[0]) * 8.0 + f64::from(state.position.offset[0]);
        if px < obs_x {
            assert_ne!(
                mob_state,
                MobState::AtPlayer,
                "kind={kind} off={offset_m} D={target_d_m}: must not report AtPlayer across obstacle"
            );
        }
        if mob_state == MobState::Blocked {
            saw_blocked = true;
            break;
        }
        if px > obs_x + radius_m || (px >= obs_x && mob_state == MobState::AtPlayer) {
            bypassed = true;
            break;
        }
    }
    (bypassed, saw_blocked)
}

fn check_diagonal_and_at_reach_trunk(
    arena: &Arena,
    habitus: &mork_core::content::MorkHabitus,
    reach: &facets::Reach,
    hunt: HuntContent,
    rules: &PlantRules,
) {
    let mut cells = Cells::new(Limit::walk());
    let col = ColumnPos::new(0, 0);
    let mut trunk_col = ColumnPlants::EMPTY;
    trunk_col.plants[0] = Some(make_synthetic_plant(4.0, 4.0, 4.0, 0));
    let trunk_test = TestPlants { rules, col, plants: trunk_col };
    let r_sum = f64::from(habitus.radius) + 0.50;
    let diag = r_sum * std::f64::consts::FRAC_1_SQRT_2;
    let mut diag_state = ActorState {
        position: MorkPosition::at_metres([4.0 - diag - 0.04, 4.0, 4.0 - diag - 0.01]).expect("diag"),
        grounded: true,
        yaw: SOUTH_EAST,
        ..ActorState::default()
    };
    let diag_target = MorkPosition::at_metres([7.0, 4.0, 7.0]).expect("target");
    let mut blocked_with_both_vel = false;
    for _ in 0..8 {
        let intent = MoveInput { yaw: SOUTH_EAST, forward: FULL_INPUT, ..MoveInput::default() };
        let ground = FacetGround::with_test_plants(&arena.sim.residency, trunk_test);
        let res = facets::step_jumping_actor(&mut cells, reach, &diag_state, intent, &ground);
        diag_state = res.state;
        if res.blocked_plant.is_some() && diag_state.velocity[0].abs() > 1e-4 && diag_state.velocity[2].abs() > 1e-4 {
            let stepped = Stepped {
                habitus,
                hunt,
                tried: facets::tried(reach, &diag_state, intent),
                after: diag_state,
                intent,
                place: diag_target,
                in_sight: true,
                reset_sample: false,
                held: false,
                blocked_plant: res.blocked_plant,
            };
            let mut fq = FacetQuery { cells: &mut cells, ground };
            assert_eq!(
                state_of_with(&stepped, true, &arena.sim.residency, Some(&mut fq)).0,
                MobState::Blocked,
                "diagonal stop with both velocity components nonzero must enter Blocked once stuck"
            );
            blocked_with_both_vel = true;
            break;
        }
    }
    assert!(blocked_with_both_vel, "diagonal test observed nonzero-velocity plant stop entering Blocked");

    // At reach touching a trunk whose cylinder misses the centre-to-centre middle line -> Blocked, never AtPlayer.
    let at_reach_pos = MorkPosition::at_metres([4.0 - 0.55, 4.0, 4.0 + 0.65]).expect("at_reach");
    let at_reach_target = MorkPosition::at_metres([4.0 + 0.35, 4.0, 4.0 + 0.65]).expect("target");
    let ground = FacetGround::with_test_plants(&arena.sim.residency, trunk_test);
    let intent = MoveInput { yaw: EAST, forward: FULL_INPUT, ..MoveInput::default() };
    let res = facets::step_jumping_actor(
        &mut cells,
        reach,
        &ActorState { position: at_reach_pos, grounded: true, yaw: EAST, ..ActorState::default() },
        intent,
        &ground,
    );
    assert!(res.blocked_plant.is_some(), "grazing body at reach contacts trunk even when middle line misses");
    let stepped = Stepped {
        habitus,
        hunt,
        tried: facets::tried(reach, &res.state, intent),
        after: res.state,
        intent,
        place: at_reach_target,
        in_sight: true,
        reset_sample: false,
        held: false,
        blocked_plant: res.blocked_plant,
    };
    let mut fq = FacetQuery { cells: &mut cells, ground };
    assert_eq!(
        state_of_with(&stepped, false, &arena.sim.residency, Some(&mut fq)).0,
        MobState::OnItsWay,
        "at reach touching trunk must NOT answer AtPlayer before stuck_s (which would reset sample)"
    );
    let ground = FacetGround::with_test_plants(&arena.sim.residency, trunk_test);
    let mut fq = FacetQuery { cells: &mut cells, ground };
    assert_eq!(
        state_of_with(&stepped, true, &arena.sim.residency, Some(&mut fq)).0,
        MobState::Blocked,
        "at reach touching trunk missed by middle line must enter Blocked once stuck"
    );
}

/// Commit 3b & §2 case 2:
/// - Diagonal radial stop with both horizontal velocities nonzero enters `MobState::Blocked`.
/// - Hunter at reach touching a trunk missed by the middle line enters `Blocked`, never `AtPlayer`.
/// - Full §2 case 2 matrix (`{0, 2, 5, 10, 20 cm}` × `{0.5 m trunk, 1.5 m boulder}` ×
///   `D = {1.5, 4.0, 12.0 m}` × `{fresh, near-stuck_s}`): every run either bypasses cleanly or
///   enters `Blocked` with zero overlap.
#[test]
fn diagonal_radial_stop_and_stepped_hunter_bypass_vs_stuck() {
    let (shared, _, _) = new_ground_shared();
    let z_kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie_1");
    let dirt = shared.blocks().id("mork.natural-world:dirt").expect("dirt");
    let mut opt = new_ground_options(8, 16, true, 10);
    opt.content.world.sim_reach.horizontal_m = 16;
    let mut arena = Arena::on(&opt, Block::allocate(&opt, &[], &[]));
    arena.centre = (8, 8);
    arena.floor_y = 8;
    arena.add_player(0, 0.0, 0.0);
    arena.settle();
    install_faceted_field(&mut arena, &[-1..=2, 0..=1, -1..=2], flat_depth(8), |_, _, _| dirt);

    let habitus = *arena.shared.options.habitus_table.of(z_kind).expect("habitus");
    let reach = arena.sim.facet_reaches[usize::from(z_kind)].expect("reach");
    let hunt = arena.shared.options.hunt_table.of(z_kind).expect("hunt");
    let tick_hz = arena.shared.options.content.tick_hz;
    let rules = synthetic_rules();

    check_diagonal_and_at_reach_trunk(&arena, &habitus, &reach, hunt, &rules);

    for (kind, radius_m) in [(0u8, 0.50_f64), (1u8, 1.50_f64)] {
        for &offset_m in &[0.0_f64, 0.02, 0.05, 0.10, 0.20] {
            for &target_d_m in &[1.5_f64, 4.0, 12.0] {
                for near_stuck_phase in [false, true] {
                    let (bypassed, saw_blocked) = run_hunter_obstacle_case(
                        &arena,
                        &habitus,
                        &reach,
                        hunt,
                        tick_hz,
                        &rules,
                        kind,
                        radius_m,
                        offset_m,
                        target_d_m,
                        near_stuck_phase,
                    );
                    assert!(
                        bypassed || saw_blocked,
                        "kind={kind} off={offset_m} D={target_d_m} phase={near_stuck_phase}: neither bypassed nor entered Blocked"
                    );
                    if offset_m == 0.0 {
                        assert!(
                            saw_blocked,
                            "kind={kind} D={target_d_m} phase={near_stuck_phase}: head-on 0 cm offset must enter Blocked"
                        );
                    }
                }
            }
        }
    }
}

/// Finds up to `limit` real standing plants matching `pred` in warm squares near `(0, 0)`.
fn find_real_plants(
    squares: &MapSquares,
    rules: &PlantRules,
    pred: impl Fn(&PlantKind, &Plant) -> bool,
    limit: usize,
) -> Vec<(PlantId, Plant)> {
    let mut found = Vec::new();
    for sz in -2..=2 {
        for sx in -2..=2 {
            let sq = [sx, sz];
            squares.warm(sq);
            let col0_x = (sx * 128) as i32;
            let col0_z = (sz * 128) as i32;
            squares.with_square(sq, |built| {
                for dz in 1..31 {
                    for dx in 1..31 {
                        let col = ColumnPos::new(col0_x + dx, col0_z + dz);
                        let cp = ColumnPlants::of(squares.map(), rules, &built.list, squares.seed(), col, 0);
                        for (id, plant) in cp.iter(col) {
                            if pred(rules.kind(plant.kind), &plant) {
                                found.push((id, plant));
                                if found.len() >= limit {
                                    return;
                                }
                            }
                        }
                    }
                }
            });
            if found.len() >= limit {
                return found;
            }
        }
    }
    found
}

fn herds_limits() -> ServerHerdsContent {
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

fn check_unfold_on_real_trunk(
    opt: &crate::ServerOptions,
    shared: &SharedContent,
    z_kind: u8,
    trunk_id: PlantId,
    trunk: Plant,
) {
    let tx_m = trunk.at[0] as f64 / f64::from(2 * Q as i32);
    let ty_m = trunk.height as f64 / f64::from(2 * Q as i32);
    let tz_m = trunk.at[1] as f64 / f64::from(2 * Q as i32);
    let herd_seed = HerdSeed {
        kind: z_kind,
        min_count: 6,
        max_count: 6,
        placement: HerdSeedPlacement::Place(HerdSeedPlace { x_m: tx_m.round() as i32, z_m: tz_m.round() as i32 }),
    };
    let mut uopt = opt.clone();
    uopt.content.world.interest.horizontal_m = 24;
    let store = ChunkStore::new(uopt.content.world.terrain_seed, uopt.worldgen, uopt.blocks.kinds, 16);
    let pr = crate::storage::PlantRoom::of(&uopt.content, true);
    let mut ublock = Block::from_world(
        &uopt,
        shared.payload(),
        &[],
        &[herd_seed],
        store,
        PlantRemovalStore::new(pr.dig, pr.fell),
        None,
    )
    .expect("herds block");
    let usquares = ublock.shared.squares.as_ref().expect("squares").clone();
    let tsq = MapSquares::square_of(trunk_id.column.key());
    for dz in -1..=1 {
        for dx in -1..=1 {
            usquares.warm([tsq[0] + dx, tsq[1] + dz]);
        }
    }

    // Direct `check_standing_faceted` at trunk centre must return `InBlock` and charge `plants_built > 0`.
    let reach = ublock.sim.facet_reaches[usize::from(z_kind)].expect("reach");
    let step_box = ublock.sim.step_boxes[usize::from(z_kind)].expect("step box");
    let at_trunk = ActorState {
        position: MorkPosition::at_metres([tx_m, ty_m + 0.02, tz_m]).expect("pos"),
        grounded: true,
        ..ActorState::default()
    };
    let (low, high) = step_box.chunks(&at_trunk.position);
    let plant_cols = step_box.plant_columns(&at_trunk.position);
    let faceted = ublock.sim.reduced.faceted_mut().expect("faceted");
    let prep = faceted.prepare(
        low,
        high,
        plant_cols,
        &ublock.sim.residency,
        &ublock.sim.store,
        &ublock.shared.options.blocks,
        ublock.sim.plants.as_deref(),
        &ublock.sim.plant_removals,
        false,
    );
    match prep {
        Prepared::Ready { plants_built, .. } => {
            assert!(plants_built > 0, "cold plant column must build and charge reads on first prepare");
        }
        Prepared::Cold { .. } => panic!("warmed square must prepare Ready"),
    }
    let view = faceted.view(
        &ublock.sim.residency,
        &ublock.sim.store,
        &ublock.shared.options.blocks,
        ublock.sim.plants.as_deref(),
        false,
    );
    assert_eq!(
        check_standing_faceted(&mut ublock.sim.facet_cells, &reach, &at_trunk, &view),
        GroundCheck::InBlock,
        "check_standing_faceted must refuse a spot inside a standing trunk"
    );

    // Unfold the herd centred on the trunk: trunk spots are refused, and every unfolded mob is clear of all plants.
    let p_kind = ublock.shared.options.habitus_table.player_kind();
    let p_pos = MorkPosition::at_metres([tx_m - 40.0, ty_m + 4.0, tz_m]).expect("p");
    ublock
        .sim
        .actors
        .spawn(Actor::new(p_kind, ActorState { position: p_pos, grounded: true, ..ActorState::default() }))
        .expect("p");
    for _ in 0..8 {
        let _ = ublock.sim.step_herds(&ublock.shared);
    }
    let hstats = ublock.sim.herd_stats();
    assert!(hstats.refused.in_block > 0, "herds/unfold must refuse trunk-occupied spots: {hstats:?}");
    let z_hab = ublock.shared.options.habitus_table.of(z_kind).expect("hab");
    let mut chk_cells = Cells::new(Limit::walk());
    for (h, actor) in ublock.sim.actors.iter() {
        if ublock.sim.mobs.is_mob(h.id) {
            let (low, high) = step_box.chunks(&actor.state.position);
            let pcols = step_box.plant_columns(&actor.state.position);
            let faceted = ublock.sim.reduced.faceted_mut().expect("faceted");
            let _ = faceted.prepare(
                low,
                high,
                pcols,
                &ublock.sim.residency,
                &ublock.sim.store,
                &ublock.shared.options.blocks,
                ublock.sim.plants.as_deref(),
                &ublock.sim.plant_removals,
                false,
            );
            let view = faceted.view(
                &ublock.sim.residency,
                &ublock.sim.store,
                &ublock.shared.options.blocks,
                ublock.sim.plants.as_deref(),
                false,
            );
            assert!(
                !facets::overlaps_solid(&mut chk_cells, z_hab, &actor.state.position, &view),
                "unfolded zombie must never overlap a standing trunk"
            );
        }
    }

    // Felling the trunk removes it from `PlantRemovalStore` without dirtying `ChunkStore` (not changed ground).
    let edited_before = ublock.sim.store.edited_chunks();
    ublock.sim.plant_removals.remove(trunk_id, Pool::FellingPool).expect("remove trunk");
    assert_eq!(
        ublock.sim.store.edited_chunks(),
        edited_before,
        "felling a tree must NOT mark changed ground in ChunkStore"
    );
}

fn check_far_vs_near_promotion_parity(opt: &crate::ServerOptions, z_kind: u8, label: &str, plant: Plant) {
    let px_m = plant.at[0] as f64 / f64::from(2 * Q as i32);
    let pz_m = plant.at[1] as f64 / f64::from(2 * Q as i32);
    let start_vx = ((px_m - 2.0) * 2.0).round() as i32;
    let start_vz = (pz_m * 2.0).round() as i32;

    // Widen sim_reach so the near player can stand >12 m (outside zombie sight range) behind the
    // zombie while still holding its chunks in `Tier::Full`, ensuring both arenas chase the exact
    // same remembered `goal` without overwriting `last_seen`.
    let mut parity_opt = opt.clone();
    parity_opt.content.world.sim_reach.horizontal_m = 24;
    parity_opt.content.world.sim_reach.vertical_m = 16;
    parity_opt.content.world.chunk_loads_per_tick = 64;

    let mut near_arena = Arena::on(&parity_opt, Block::allocate(&parity_opt, &[], &[]));
    let mut far_arena = Arena::on(&parity_opt, Block::allocate(&parity_opt, &[], &[]));
    for a in [&mut near_arena, &mut far_arena] {
        let sq = MapSquares::square_of_voxel(start_vx, start_vz);
        let s = a.shared.squares.as_ref().expect("sq");
        for dz in -1..=1 {
            for dx in -1..=1 {
                s.warm([sq[0] + dx, sq[1] + dz]);
            }
        }
        a.centre = (start_vx, start_vz);
        a.floor_y = 8;
    }
    let m_near = near_arena.sim.spawn_mob(&near_arena.shared, z_kind, start_vx, start_vz, 90.0).expect("near").handle;
    let m_far = far_arena.sim.spawn_mob(&far_arena.shared, z_kind, start_vx, start_vz, 90.0).expect("far").handle;
    let start_state = near_arena.sim.actors.get(m_near).unwrap().state;
    let start_pos = start_state.position;
    let near_player_pos = start_pos.moved([-14.0, 0.0, 0.0]).expect("near player");
    let far_player_pos = MorkPosition {
        chunk: [start_pos.chunk[0] - 6, start_pos.chunk[1], start_pos.chunk[2]],
        offset: start_pos.offset,
    };

    let p_near = near_arena.add_player(0, 0.0, 0.0);
    near_arena.sim.actors.get_mut(p_near).unwrap().state.position = near_player_pos;
    near_arena.settle();
    let p_far = far_arena.add_player(0, 0.0, 0.0);
    far_arena.sim.actors.get_mut(p_far).unwrap().state.position = far_player_pos;
    far_arena.settle();

    // Reset both zombies to the identical initial state after residency settles, wake the reduced
    // zombie immediately so it takes its first turn on tick 0 instead of waiting out a wander
    // pause from `settle()`, and step both arenas in lockstep.
    near_arena.sim.actors.get_mut(m_near).unwrap().state = start_state;
    far_arena.sim.actors.get_mut(m_far).unwrap().state = start_state;
    if let Some((mob, way)) = far_arena.sim.mobs.with_way(m_far) {
        way.drop_places();
        if let Tier::Standing { ref mut ask_at, .. } = mob.tier {
            *ask_at = 0;
        }
    }

    let goal = start_pos.moved([4.0, 0.0, 0.0]).expect("goal");
    near_arena.sim.mobs.get_mut(m_near).unwrap().hunt.as_mut().unwrap().target =
        Some(Target { handle: p_near, last_seen: goal, ticks_unseen: 0 });
    far_arena.sim.mobs.get_mut(m_far).unwrap().hunt.as_mut().unwrap().target =
        Some(Target { handle: p_far, last_seen: goal, ticks_unseen: 0 });

    let step_box = near_arena.sim.step_boxes[usize::from(z_kind)].expect("step box");
    let z_hab = *near_arena.shared.options.habitus_table.of(z_kind).expect("hab");
    let mut chk_cells = Cells::new(Limit::walk());
    let mut saw_reduced = false;
    let mut saw_promoted = false;
    for t in 0..60u64 {
        if t == 20 {
            let cur = far_arena.sim.actors.get(m_far).unwrap().state.position;
            far_arena.sim.actors.get_mut(p_far).unwrap().state.position =
                cur.moved([-14.0, 0.0, 0.0]).expect("promote");
        }
        near_arena.step_tick();
        far_arena.step_tick();
        let tier = far_arena.sim.mobs.get(m_far).unwrap().tier;
        saw_reduced |= tier != Tier::Full;
        saw_promoted |= t >= 20 && tier == Tier::Full;

        let pos = far_arena.sim.actors.get(m_far).unwrap().state.position;
        let (low, high) = step_box.chunks(&pos);
        let pcols = step_box.plant_columns(&pos);
        let faceted = far_arena.sim.reduced.faceted_mut().expect("faceted");
        let _ = faceted.prepare(
            low,
            high,
            pcols,
            &far_arena.sim.residency,
            &far_arena.sim.store,
            &far_arena.shared.options.blocks,
            far_arena.sim.plants.as_deref(),
            &far_arena.sim.plant_removals,
            false,
        );
        let view = faceted.view(
            &far_arena.sim.residency,
            &far_arena.sim.store,
            &far_arena.shared.options.blocks,
            far_arena.sim.plants.as_deref(),
            false,
        );
        assert!(
            !facets::overlaps_solid(&mut chk_cells, &z_hab, &pos, &view),
            "{label}: far/promoted zombie overlapped trunk at tick {t}"
        );
    }
    assert!(saw_reduced && saw_promoted, "{label}: exercised reduced walk and promotion");
    let end_near = near_arena.sim.actors.get(m_near).unwrap().state.position;
    let end_far = far_arena.sim.actors.get(m_far).unwrap().state.position;
    let [dx, dy, dz] = end_near.to(&end_far);
    let dist = (dx * dx + dy * dy + dz * dz).sqrt();
    assert!(dist <= 0.15, "{label}: near vs reduced-promoted endpoint parity exceeded 0.15 m ({dist:.3} m)");
}

/// Commit 3b: far zombie crossing woods never overlaps a trunk before or after promotion
/// (`<= 0.15 m` endpoint parity on unjumpable trunks & low stepped rocks `<= 0.60 m`), and
/// `herds/unfold.rs` refuses trunk-occupied spots via `reduced::check_standing_faceted`, charges
/// cold plant columns to reads, and keeps felled plants out of changed ground.
#[test]
fn far_zombie_woods_promotion_and_unfold() {
    let (shared, _, _) = new_ground_shared();
    let z_kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie_1");
    let mut opt = new_ground_options(32, 16, true, 10);
    opt.content.world.herds = Some(herds_limits());
    opt.content.world.interest.horizontal_m = 96;
    opt.content.world.interest.vertical_m = 48;

    let block = Block::allocate(&opt, &[], &[]);
    let squares = block.shared.squares.as_ref().expect("squares").clone();
    let rules = opt.plants.as_deref().expect("new-ground has PlantRules");
    let trunks = find_real_plants(&squares, rules, |k, p| k.tree && k.height_mm >= 2_000 && p.steep <= 300, 1);
    let low_rocks = find_real_plants(&squares, rules, |k, p| !k.tree && k.height_mm <= 600 && p.steep <= 300, 1);
    assert!(!trunks.is_empty(), "new-ground must contain at least one tall trunk on gentle ground near spawn");
    assert!(!low_rocks.is_empty(), "new-ground must contain at least one low rock <= 0.60 m on gentle ground");
    let (trunk_id, trunk) = trunks[0];
    let (_, low_rock) = low_rocks[0];

    check_unfold_on_real_trunk(&opt, shared, z_kind, trunk_id, trunk);
    check_far_vs_near_promotion_parity(&opt, z_kind, "trunk", trunk);
    check_far_vs_near_promotion_parity(&opt, z_kind, "low-rock", low_rock);
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "mork-plants-{tag}-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Commit 3b & §2 case 4:
/// - Fresh `spawn_mob` requested inside a standing trunk or 1.5 m boulder relocates clear.
/// - Restored `Sim::restore` relocates a mob saved inside a standing trunk (preserving yaw/pitch)
///   while a mob saved at a plant already marked removed in `PlantRemovalStore` keeps its exact
///   saved position (proving removal masks are restored before mob bodies).
#[test]
fn fresh_and_restored_mob_inside_trunk() {
    let (shared, _, _) = new_ground_shared();
    let z_kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie_1");
    let opt = new_ground_options(16, 16, true, 10);
    let block = Block::allocate(&opt, &[], &[]);
    let squares = block.shared.squares.as_ref().expect("squares").clone();
    let rules = opt.plants.as_deref().expect("new-ground has PlantRules");

    let trunks = find_real_plants(&squares, rules, |k, _| k.tree && k.height_mm >= 2_000, 2);
    let boulders = find_real_plants(&squares, rules, |k, _| !k.tree && k.radius_mm >= 1_000, 1);
    assert!(trunks.len() >= 2, "need two real trunks in new-ground");
    assert!(!boulders.is_empty(), "need a large boulder in new-ground");
    let (t1_id, t1) = trunks[0];
    let (t2_id, t2) = trunks[1];
    let (_, boulder) = boulders[0];

    let plant_voxel =
        |p: &Plant| (i32::try_from(p.at[0].div_euclid(Q)).unwrap(), i32::try_from(p.at[1].div_euclid(Q)).unwrap());
    let plant_pos = |p: &Plant| {
        MorkPosition::at_metres([
            p.at[0] as f64 / f64::from(2 * Q as i32),
            p.height as f64 / f64::from(2 * Q as i32) + 0.02,
            p.at[1] as f64 / f64::from(2 * Q as i32),
        ])
        .expect("plant pos")
    };

    // Part A: fresh `spawn_mob` inside a standing trunk and inside a large boulder relocates clear.
    let mut fresh_block = block;
    let z_hab = opt.habitus_table.of(z_kind).expect("hab");
    let step_box = fresh_block.sim.step_boxes[usize::from(z_kind)].expect("step box");
    let mut cells = Cells::new(Limit::walk());
    for (label, plant) in [("trunk", t1), ("boulder", boulder)] {
        let (vx, vz) = plant_voxel(&plant);
        let spawned = fresh_block
            .sim
            .spawn_mob(&fresh_block.shared, z_kind, vx, vz, 45.0)
            .unwrap_or_else(|e| panic!("{label}: fresh spawn_mob must find clear spot beside obstacle: {e:?}"));
        let (low, high) = step_box.chunks(&spawned.position);
        let pcols = step_box.plant_columns(&spawned.position);
        let faceted = fresh_block.sim.reduced.faceted_mut().expect("faceted");
        let _ = faceted.prepare(
            low,
            high,
            pcols,
            &fresh_block.sim.residency,
            &fresh_block.sim.store,
            &opt.blocks,
            Some(rules),
            &fresh_block.sim.plant_removals,
            false,
        );
        let view = faceted.view(&fresh_block.sim.residency, &fresh_block.sim.store, &opt.blocks, Some(rules), false);
        assert!(
            !facets::overlaps_solid(&mut cells, z_hab, &spawned.position, &view),
            "{label}: fresh spawn_mob must not overlap standing plant"
        );
    }

    // Part B: persisted save + reload (`WorldFile` -> `Block::from_world` -> `Sim::restore`).
    let dir = TempDir::new("restore");
    let make_room = || Room::new(&opt.content, opt.spawn_kit.slots(), false, true);
    let seeds = Seeds { terrain: opt.content.world.terrain_seed, secret: opt.secret_seed };
    let (mut file, store, mut removals) = WorldFile::open(&dir.0, shared, make_room(), || seeds).expect("open");
    // Mark trunk #2 removed BEFORE saving; leave trunk #1 standing.
    removals.remove(t2_id, Pool::FellingPool).expect("remove t2");
    let mut save_block =
        Block::from_world(&opt, shared.payload(), &[], &[], store, removals, None).expect("save block");
    let saved_standing = ActorState { position: plant_pos(&t1), grounded: true, yaw: 12_345, ..ActorState::default() };
    let saved_removed = ActorState { position: plant_pos(&t2), grounded: true, yaw: 54_321, ..ActorState::default() };
    save_block.sim.capture(&mut file, 1, Cut::default());
    file.image.mobs.clear();
    file.image.mobs.push(SavedMob { kind: z_kind, state: saved_standing, herd: None });
    file.image.mobs.push(SavedMob { kind: z_kind, state: saved_removed, herd: None });
    file.publish().expect("publish");
    drop(file);

    // Reopen from disk and restore via `Block::from_world`.
    let (reopened, store2, removals2) =
        WorldFile::open(&dir.0, shared, make_room(), || panic!("must reopen")).expect("reopen");
    assert_eq!(removals2.mask(t2_id.column) & (1 << t2_id.cell), 1 << t2_id.cell, "t2 mask restored from save");
    assert_eq!(removals2.mask(t1_id.column) & (1 << t1_id.cell), 0, "t1 still standing");
    let mut restored =
        Block::from_world(&opt, shared.payload(), &[], &[], store2, removals2, Some(&reopened.image)).expect("restore");

    let mut restored_mobs: Vec<ActorState> =
        restored.sim.actors.iter().filter(|(h, _)| restored.sim.mobs.is_mob(h.id)).map(|(_, a)| a.state).collect();
    assert_eq!(restored_mobs.len(), 2);
    restored_mobs.sort_by_key(|s| s.yaw);
    let m_standing = restored_mobs[0];
    let m_removed = restored_mobs[1];

    assert_eq!(m_standing.yaw, 12_345, "relocated mob preserves yaw");
    assert_ne!(m_standing.position, saved_standing.position, "mob saved inside standing trunk must be relocated");
    let (low, high) = step_box.chunks(&m_standing.position);
    let pcols = step_box.plant_columns(&m_standing.position);
    let faceted = restored.sim.reduced.faceted_mut().expect("faceted");
    let _ = faceted.prepare(
        low,
        high,
        pcols,
        &restored.sim.residency,
        &restored.sim.store,
        &opt.blocks,
        Some(rules),
        &restored.sim.plant_removals,
        false,
    );
    let view = faceted.view(&restored.sim.residency, &restored.sim.store, &opt.blocks, Some(rules), false);
    assert!(
        !facets::overlaps_solid(&mut cells, z_hab, &m_standing.position, &view),
        "relocated restored mob must stand clear of standing trunk"
    );

    assert_eq!(m_removed.yaw, 54_321);
    assert_eq!(
        m_removed.position, saved_removed.position,
        "mob saved at an already-removed plant must keep its exact saved position"
    );
}

/// Must fail without `Residency` held-column plant caching (`looks-woods-3b-mends.md` Mend 1):
/// (a) over a tick of a standing crowd of near hunters in a held wood, `ColumnPlants::of` runs
/// zero times when no column's removal version changed; (b) felling a trunk beside a hunter updates
/// the held column cache so on the very next ticks the hunter walks straight through without
/// re-deriving held columns again.
#[test]
fn held_wood_crowd_tick_derives_zero_plant_columns_and_felling_updates_cache() {
    use mork_core::world::plants::column_derivations;
    use mork_core::world::worldgen::Generator;

    use crate::generation::Job;

    let (shared_content, _, _) = new_ground_shared();
    let z_kind = shared_content.actors().kind_number("mork.bestiary:zombie_1").expect("zombie_1");
    let mut opt = new_ground_options(32, 32, true, 10);
    opt.content.world.sim_reach.horizontal_m = 24;
    opt.content.world.sim_reach.vertical_m = 16;
    opt.content.world.chunk_loads_per_tick = 64;
    opt.content.world.load_ticks = 1;
    opt.content.capacity.loads_in_flight = 64;
    let mut arena = Arena::on(&opt, Block::allocate(&opt, &[], &[]));

    let rules = arena.sim.plants.as_deref().expect("plants rules").clone();
    let squares = arena.shared.squares.as_ref().expect("squares").clone();
    let wg = *arena.sim.store.worldgen();
    let seed = arena.sim.store.terrain_seed();

    // Find a standing tree in new-ground where a hunter can stand 1 m west of it and walk east
    // straight into the trunk on walkable ground.
    let mut found = None;
    'find_tree: for cz in -12..=12 {
        for cx in -12..=12 {
            let col = ColumnPos::new(cx, cz);
            let sq = MapSquares::square_of(col.key());
            squares.build_square(sq);
            let plants = squares
                .with_square(sq, |built| ColumnPlants::of(squares.map(), &rules, &built.list, seed, col, 0))
                .expect("warm");
            for (id, plant) in plants.iter(col) {
                let kind = rules.kind(plant.kind);
                if kind.tree && plant.steep < 200 {
                    found = Some((id, plant));
                    break 'find_tree;
                }
            }
        }
    }
    let (trunk_id, trunk) = found.expect("new-ground has a standing tree on gentle slope");
    let centre = trunk.support_voxel().chunk();
    // Warm map squares covering the 7×7 held columns around `centre`, then settle `Residency`
    // through its real `keep_with_plants` + `Loads::build_with_squares` pipeline.
    for dz in -3..=3 {
        for dx in -3..=3 {
            squares.build_square(MapSquares::square_of(ChunkPos::new(centre.x + dx, centre.y, centre.z + dz)));
        }
    }
    arena.sim.residency.centre(0, Some(centre));
    let mut generator = Generator::new();
    for tick in 1..=64u64 {
        let _ = arena.sim.residency.keep_with_plants(
            tick,
            &arena.sim.store,
            &arena.shared.loads,
            &arena.shared.jobs,
            Some(&rules),
            Some(&arena.sim.plant_removals),
        );
        while let Some(Job::Load { slot }) = arena.shared.jobs.take() {
            arena.shared.loads.build_with_squares(
                slot as usize,
                &mut generator,
                &wg,
                seed,
                &arena.shared.options.blocks,
                Some(&squares),
            );
        }
        if arena.sim.residency.is_settled() {
            break;
        }
    }
    assert!(arena.sim.residency.is_settled(), "residency settled around wood column");
    assert!(arena.sim.residency.holds_around(centre), "residency holds chunks around trunk");
    assert!(
        arena.sim.residency.column_plants(trunk_id.column, 0).is_some(),
        "held column plants must be cached on load"
    );

    let reach = arena.sim.facet_reaches[usize::from(z_kind)].expect("zombie reach");
    let mut cells = Cells::new(Limit::walk());
    let trunk_x_m = (trunk.at[0] as f64) / (2.0 * Q as f64);
    let trunk_z_m = (trunk.at[1] as f64) / (2.0 * Q as f64);
    let trunk_vx = trunk.support_voxel().x;
    let trunk_vz = trunk.support_voxel().z;
    let trunk_vy = trunk.support_voxel().y;
    let y_range = (trunk_vy - 4)..(trunk_vy + 7);
    let start_x =
        trunk_x_m - (f64::from(rules.kind(trunk.kind).radius_mm) / 1000.0) - f64::from(reach.habitus().radius) - 0.15;
    let start_vx = (start_x * 2.0).floor() as i32;

    // Sample all standing poses while `ground` borrows `arena.sim` immutably, then drop `ground`.
    let (target_state, crowd_states, walker_start, east_target_state) = {
        let ground = FacetGround::new(&arena.sim.residency, &arena.sim.store, Some(&rules), &arena.sim.plant_removals);
        let target_state = facets::stand(&mut cells, &reach, trunk_vx + 6, trunk_vz, y_range.clone(), &ground)
            .expect("stand target east of trunk");
        let mut crowd_states = Vec::new();
        for dz in [-3, -1, 1, 3] {
            for dx in [-4, -2] {
                if let Some(st) =
                    facets::stand(&mut cells, &reach, trunk_vx + dx, trunk_vz + dz, y_range.clone(), &ground)
                {
                    crowd_states.push(st);
                }
            }
        }
        let walker_start = facets::stand(&mut cells, &reach, start_vx, trunk_vz, y_range.clone(), &ground)
            .expect("stand walker west of trunk");
        let target_world_y = MorkPosition::default().to(&target_state.position)[1];
        let far_east =
            MorkPosition::default().moved([(trunk_x_m + 6.0) as f32, target_world_y, trunk_z_m as f32]).expect("east");
        let east_target_state =
            facets::stand(&mut cells, &reach, trunk_vx + 10, trunk_vz, (trunk_vy - 6)..(trunk_vy + 7), &ground)
                .unwrap_or(ActorState { position: far_east, ..target_state });
        (target_state, crowd_states, walker_start, east_target_state)
    };
    assert!(crowd_states.len() >= 4, "sampled standing crowd in wood (got {})", crowd_states.len());

    let player_kind = arena.shared.options.habitus_table.player_kind();
    let player = arena.sim.actors.spawn(Actor::new(player_kind, target_state)).expect("spawn player");
    let mut crowd = Vec::with_capacity(crowd_states.len());
    for st in crowd_states {
        let h = spawn_mob_at(&mut arena, z_kind, st);
        arena.sim.mobs.get_mut(h).expect("mob").tier = Tier::Full;
        arena.sim.mobs.get_mut(h).expect("mob").hunt.as_mut().expect("hunt").target =
            Some(Target { handle: player, last_seen: target_state.position, ticks_unseen: 0 });
        crowd.push(h);
    }

    // (a) Step the entire standing crowd for a tick: ZERO `ColumnPlants::of` derivations allowed!
    let derivations_before = column_derivations();
    for &h in &crowd {
        let _ = arena.sim.step_mob(h, &arena.shared, 100);
    }
    assert_eq!(
        column_derivations(),
        derivations_before,
        "steady-state tick of near hunters on held columns must never call ColumnPlants::of"
    );

    // (b) Place one hunter directly west of the trunk walking straight east into it; confirm
    // blocked while standing, then fell the trunk and verify it walks through immediately.
    let walker = spawn_mob_at(&mut arena, z_kind, ActorState { yaw: EAST, ..walker_start });
    arena.sim.mobs.get_mut(walker).expect("mob").tier = Tier::Full;
    let east_player = arena.sim.actors.spawn(Actor::new(player_kind, east_target_state)).expect("east player");
    arena.sim.mobs.get_mut(walker).expect("mob").hunt.as_mut().expect("hunt").target =
        Some(Target { handle: east_player, last_seen: east_target_state.position, ticks_unseen: 0 });

    let derivations_before_block = column_derivations();
    for t in 101..=112u64 {
        let _ = arena.sim.step_mob(walker, &arena.shared, t);
    }
    assert_eq!(column_derivations(), derivations_before_block, "walking against held trunk derives zero columns");
    let blocked_x =
        f64::from(MorkPosition::default().to(&arena.sim.actors.get(walker).expect("walker").state.position)[0]);
    assert!(blocked_x < trunk_x_m, "standing trunk blocks hunter from crossing x={trunk_x_m:.2} (at {blocked_x:.2})");

    // Fell the trunk: updates held Residency column cache once; next ticks walk through with 0 derivations.
    arena.sim.remove_plant(trunk_id, trunk, Pool::FellingPool, &arena.shared).expect("fell trunk");
    let derivations_after_fell = column_derivations();
    for t in 113..=145u64 {
        let _ = arena.sim.step_mob(walker, &arena.shared, t);
    }
    assert_eq!(
        column_derivations(),
        derivations_after_fell,
        "post-felling ticks read refreshed cached column without calling ColumnPlants::of"
    );
    let passed_x =
        f64::from(MorkPosition::default().to(&arena.sim.actors.get(walker).expect("walker").state.position)[0]);
    assert!(
        passed_x > trunk_x_m + 0.3,
        "hunter must walk straight through felled trunk on next ticks (trunk_x={trunk_x_m:.2}, passed_x={passed_x:.2})"
    );
}

/// Must fail without eviction protection in `ReducedFaceted::prepare` (`looks-woods-3b-mends.md`
/// Mend 2): at a full chunk ring AND at a full plant column ring with the eviction cursor aimed at
/// the first entry of the current call's range, `prepare` must never overwrite an entry belonging
/// to the same call.
#[test]
fn reduced_prepare_full_rings_never_evict_current_calls_entries() {
    use mork_core::movement::facets::Ground;

    use super::reduced::{FACET_CACHE_CAP, FACET_PLANT_CACHE_CAP};

    let mut opt = new_ground_options(8, 16, true, 10);
    opt.content.world.sim_reach.horizontal_m = 16;
    let mut arena = Arena::on(&opt, Block::allocate(&opt, &[], &[]));
    let rules = arena.sim.plants.as_deref().expect("plants rules").clone();
    let squares = arena.shared.squares.as_ref().expect("squares").clone();
    // Warm enough squares along +x for 64 distinct columns (`cx = 10..74` spans squares [0,0]..=[2,0]).
    for sx in 0..=2 {
        squares.build_square([sx, 0]);
    }

    let faceted = arena.sim.reduced.faceted_mut().expect("faceted");
    // Fill both rings to exact capacity with entries at `cx = 10..10+64`, `cz = 0`, `cy = 0` so
    // slot 0 holds chunk `(10, 0, 0)` and column `(10, 0)`.
    for i in 0..FACET_CACHE_CAP.max(FACET_PLANT_CACHE_CAP) as i32 {
        let pos = ChunkPos::new(10 + i, 0, 0);
        let col = ColumnPos::new(10 + i, 0);
        let prep = faceted.prepare(
            pos,
            pos,
            (col, col),
            &arena.sim.residency,
            &arena.sim.store,
            &arena.shared.options.blocks,
            Some(&rules),
            &arena.sim.plant_removals,
            false,
        );
        assert!(matches!(prep, Prepared::Ready { .. }), "fill entry {i} ready");
    }

    // Point BOTH eviction cursors directly at slot 0 (`(10, 0, 0)` / `(10, 0)`), then prepare a
    // 2×1×2 range `(10..=11, 0, 0..=1)` whose first entry is slot 0 and remaining 3 entries miss.
    faceted.set_cursors_for_test(0, 0);
    let low = ChunkPos::new(10, 0, 0);
    let high = ChunkPos::new(11, 0, 1);
    let pcols = (ColumnPos::new(10, 0), ColumnPos::new(11, 1));
    let prep = faceted.prepare(
        low,
        high,
        pcols,
        &arena.sim.residency,
        &arena.sim.store,
        &arena.shared.options.blocks,
        Some(&rules),
        &arena.sim.plant_removals,
        false,
    );
    assert!(matches!(prep, Prepared::Ready { .. }), "multi-entry prepare ready");
    let view = faceted.view(&arena.sim.residency, &arena.sim.store, &arena.shared.options.blocks, Some(&rules), false);
    for cz in 0..=1 {
        for cx in 10..=11 {
            let pos = ChunkPos::new(cx, 0, cz);
            let col = ColumnPos::new(cx, cz);
            assert!(view.chunk(pos).is_some(), "full chunk ring evicted current call's chunk {pos:?}");
            assert!(view.plant_column(col).is_some(), "full plant ring evicted current call's column {col:?}");
        }
    }
}

/// Must fail without charging cold builds in `fall_mob_faceted` and `turn_mob_faceted`
/// (`looks-woods-3b-mends.md` Mend 3): when a far mob straddles a warm square and a cold square,
/// `Prepared::Cold` must still charge the chunks and plant columns built before hitting cold.
#[test]
fn cold_faceted_fall_and_turn_charge_built_reads() {
    use super::reduced::Served;

    let (shared_content, _, _) = new_ground_shared();
    let z_kind = shared_content.actors().kind_number("mork.bestiary:zombie_1").expect("zombie_1");
    let opt = new_ground_options(8, 16, true, 10);

    // Place a far mob on the boundary between square `[10, 0]` (`cx = 1407`) and square `[11, 0]`
    // (`cx = 1408`; each map square is 2048 voxels = 128 chunks wide): warm `[10, 0]` only and
    // leave `[11, 0]` cold so `prepare` builds entries in `[10, 0]` before hitting cold `[11, 0]`.
    let seam_pos = MorkPosition { chunk: [1407, 2, 16], offset: [7.9, 1.0, 4.0] };

    // Part A: `fall_mob_faceted` charges built reads on `Prepared::Cold`.
    {
        let mut arena = Arena::on(&opt, Block::allocate(&opt, &[], &[]));
        arena.shared.squares.as_ref().expect("squares").build_square([10, 0]);
        let st = ActorState { position: seam_pos, grounded: false, ..ActorState::default() };
        let h = spawn_mob_at(&mut arena, z_kind, st);
        let actor = *arena.sim.actors.get(h).expect("actor");
        let mut served = Served::default();
        let reads = arena.sim.fall_mob_faceted(&arena.shared, h, &actor, crate::mobs::Allowance::Turn, &mut served);
        assert!(reads >= 16, "cold fall_mob_faceted must charge warm chunks/columns built before cold (got {reads})");
    }

    // Part B: `turn_mob_faceted` charges built reads on `Prepared::Cold`.
    {
        let mut arena = Arena::on(&opt, Block::allocate(&opt, &[], &[]));
        arena.shared.squares.as_ref().expect("squares").build_square([10, 0]);
        let st = ActorState { position: seam_pos, grounded: true, ..ActorState::default() };
        let h = spawn_mob_at(&mut arena, z_kind, st);
        let actor = *arena.sim.actors.get(h).expect("actor");
        let mut served = Served::default();
        let reads = arena.sim.turn_mob_faceted(&arena.shared, h, &actor, 0, crate::mobs::Allowance::Turn, &mut served);
        assert!(reads >= 16, "cold turn_mob_faceted must charge warm chunks/columns built before cold (got {reads})");
    }
}

/// Regression (`looks-woods-4a-mends.md` #4): faceted herd unfolding begins a spot only when
/// `remaining_reads` covers the most the spot can cost, and charges what it actually cost without
/// exceeding `MAX_READS_PER_TICK` (`500`).
#[test]
fn faceted_herd_unfold_respects_remaining_reads_and_charges_actual_cost() {
    use super::herds::{MAX_READS_PER_TICK, MAX_TRIES_PER_TICK, worst_faceted_spot_cost};

    let (shared, base_cfg, ramp_cap) = new_ground_shared();
    let z_kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie_1");
    let mut cfg = *base_cfg;
    cfg.capacity.players = 1;
    cfg.capacity.actors = 128;
    cfg.capacity.characters = 4;
    cfg.world.max_edited_chunks = 16;
    cfg.world.max_felled_columns = 16;
    cfg.world.generation_threads = 1;
    cfg.world.interest.horizontal_m = 24;
    cfg.world.herds = Some(ServerHerdsContent {
        unfold_margin_m: 120,
        near_radius_m: 32,
        wide_radius_m: 48,
        body_area_m2: 64.0,
        ..herds_limits()
    });
    let opt = crate::block::options_of(shared, &cfg, *ramp_cap);

    // Four widely spaced herds outside player interest (24 m) and inside unfold reach (144 m) so
    // each spot builds fresh chunks and plant columns and rapidly exercises the 500-read ceiling.
    let seeds = [
        HerdSeed {
            kind: z_kind,
            min_count: 16,
            max_count: 16,
            placement: HerdSeedPlacement::Place(HerdSeedPlace { x_m: 64, z_m: 0 }),
        },
        HerdSeed {
            kind: z_kind,
            min_count: 16,
            max_count: 16,
            placement: HerdSeedPlacement::Place(HerdSeedPlace { x_m: -64, z_m: 0 }),
        },
        HerdSeed {
            kind: z_kind,
            min_count: 16,
            max_count: 16,
            placement: HerdSeedPlacement::Place(HerdSeedPlace { x_m: 0, z_m: 64 }),
        },
        HerdSeed {
            kind: z_kind,
            min_count: 16,
            max_count: 16,
            placement: HerdSeedPlacement::Place(HerdSeedPlace { x_m: 0, z_m: -64 }),
        },
    ];
    let store = ChunkStore::new(opt.content.world.terrain_seed, opt.worldgen, opt.blocks.kinds, 16);
    let pr = crate::storage::PlantRoom::of(&opt.content, true);
    let mut block =
        Block::from_world(&opt, shared.payload(), &[], &seeds, store, PlantRemovalStore::new(pr.dig, pr.fell), None)
            .expect("herds block");
    let squares = block.shared.squares.as_ref().expect("squares").clone();
    for dz in -1..=1 {
        for dx in -1..=1 {
            squares.warm([dx, dz]);
        }
    }
    let player_kind = opt.habitus_table.player_kind();
    let _player = block
        .sim
        .actors
        .spawn(crate::actors::Actor::new(
            player_kind,
            ActorState {
                position: MorkPosition::at_metres([0.0, 20.0, 0.0]).expect("origin"),
                grounded: true,
                ..ActorState::default()
            },
        ))
        .expect("spawn player");

    let step_box = block.sim.step_boxes[usize::from(z_kind)].expect("zombie step box");
    let max_spot_cost = worst_faceted_spot_cost(&step_box, block.sim.plants.is_some());
    assert!(
        max_spot_cost < MAX_READS_PER_TICK,
        "a single faceted unfold spot ({max_spot_cost}) must fit inside MAX_READS_PER_TICK ({MAX_READS_PER_TICK})"
    );

    let mut hit_read_cap = false;
    let mut total_placed = 0u32;
    for _ in 0..40 {
        let out = block.sim.step_herds(&block.shared);
        assert!(
            out.reads <= MAX_READS_PER_TICK,
            "faceted unfold exceeded MAX_READS_PER_TICK: reads={} tries={}",
            out.reads,
            out.tries
        );
        let stats = block.sim.herd_stats();
        if out.tries > 0
            && out.tries < MAX_TRIES_PER_TICK
            && stats.waiting > 0
            && stats.refused.no_slot == 0
            && out.reads + max_spot_cost > MAX_READS_PER_TICK
        {
            hit_read_cap = true;
        }
        total_placed += out.placed;
    }
    assert!(
        hit_read_cap,
        "test must observe a tick stopped for want of reads while herds still wait (max_spot_cost={max_spot_cost})"
    );
    assert!(total_placed > 0, "herds still unfold cleanly across ticks once reads replenish");
}
