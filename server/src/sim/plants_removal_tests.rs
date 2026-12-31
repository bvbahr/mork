//! Live standing-plant removal, unified sky+plant column versioning, pre-step grounding recheck,
//! and save/reconnect visibility tests (`DESIGN-obstacles.md` §4, commit 4a):
//! 1. Clearing a natural sliver removes its spot-anchored plant; a full `DigReserve` refuses the
//!    whole dig atomically without mutating any voxel.
//! 2. Sky and plant edits on one column in one tick (including interleaved sequences and
//!    plant-before-sky ordering) keep unified version and hash in step across `send_edits`.
//! 3. Standing on a dug-away rock (same-tick player dig, cross-column-seam rock, and deferred
//!    `break_due`) clears `grounded` immediately so the actor cannot jump on the next tick.
//! 4. Reconnecting clients after save/reload (`ColumnAnswer`) and live second clients
//!    (`PlantSection` in `Edits`) both see felled masks.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::similar_names,
    clippy::too_many_lines,
    reason = "small test coordinates and multi-step scenario tests"
)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use mork_core::actors::position::MorkPosition;
use mork_core::build::{Build, Denied, EditPlan, Look, VoxelEdit, expand_dig_faceted, judge_strike_plant};
use mork_core::content::{BashContent, ServerLocal, SharedContent, StrikeContent};
use mork_core::movement::facets::{self, CELL_VOXELS, ChunkGround, NODES, NODES_A_SIDE};
use mork_core::movement::{ActorState, MorkMovementMode, MoveInput, duration_ticks};
use mork_core::net::MorkLinkStats;
use mork_core::net::server::Input;
use mork_core::net::trust::Fingerprint;
use mork_core::protocol::{
    BuildOutcome, DamageWord, EditsRecord, PLANT_SIDES, PlantWord, Tag, builds_in, cracks_in, edits_in, fold_check,
    struck_tick,
};
use mork_core::world::block::{AIR, MorkBlockId};
use mork_core::world::chunk::air;
use mork_core::world::coords::{AREA, EDGE, local_index, local_xyz};
use mork_core::world::ground::{
    SliverOwner, TestSquares, chunk_ground_from, chunk_nodes, generate_map_chunk, sliver_owner,
};
use mork_core::world::map::{Q, square_of};
use mork_core::world::plants::{ColumnPlants, Plant, PlantId, PlantRemovalError, Pool};
use mork_core::world::sky::{SEEDED, column_hash, decode_column_payload};
use mork_core::world::store::{ChunkState, EditError};
use mork_core::world::voxel::{RampMode, Voxel};
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};

use crate::actors::{Actor, ActorHandle};
use crate::block::Block;
use crate::lane::{AnswerKind, Lane, Phase};
use crate::mobs::{Mob, Target, Tier};
use crate::stats::{EditCause, MobState};
use crate::storage::{Cut, Room, Seeds, WorldFile};

use super::bashing::BashTarget;
use super::plants_tests::{flat_depth, install_faceted_field};
use super::tests::Arena;
use super::{FacetGround, PlanError, send_edits};

pub(super) fn new_ground_shared() -> &'static (SharedContent, mork_core::content::ServerConfig, u8) {
    static SHARED: OnceLock<(SharedContent, mork_core::content::ServerConfig, u8)> = OnceLock::new();
    SHARED.get_or_init(|| {
        let folder = mork_test_support::content::compiled("new-ground");
        let shared = SharedContent::load(&folder).expect("new-ground shared loads");
        let ServerLocal { server, ramp_cap, .. } = ServerLocal::load(&folder, &shared).expect("new-ground server");
        (shared, server.config(), ramp_cap)
    })
}

pub(super) fn new_ground_options(max_edited: u32, max_felled: u32) -> crate::ServerOptions {
    let (shared, base_cfg, ramp_cap) = new_ground_shared();
    let mut cfg = *base_cfg;
    cfg.capacity.players = 2;
    cfg.capacity.actors = 16;
    cfg.capacity.characters = 4;
    cfg.capacity.answers_in_flight = 4;
    cfg.capacity.chunk_answers_in_flight = 4;
    cfg.world.max_edited_chunks = max_edited;
    cfg.world.max_felled_columns = max_felled;
    cfg.world.generation_threads = 1;
    cfg.world.sim_reach.horizontal_m = 16;
    cfg.world.sim_reach.vertical_m = 16;
    cfg.world.load_ticks = 1;
    let mut options = crate::block::options_of(shared, &cfg, *ramp_cap);
    let mut actors = shared.actors().clone();
    if let Some(z) = actors.kinds.get_mut("mork.bestiary:zombie_1") {
        z.bash = Some(BashContent { strength: 50, interval_s: 0.2, windup_s: 0.1 });
    }
    options.hunt_table = actors.hunt_table();
    options
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("mork-4a-{tag}-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("temp dir");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs one simulation tick and drains any queued `Job::Load` work synchronously (since
/// `Block::allocate` in unit tests spawns no background generation threads).
pub(super) fn run_tick_sync(arena: &mut Arena) {
    arena.sim.run_tick(&arena.shared, arena.tick);
    drain_load_jobs(arena);
}

/// Drains queued `Job::Load` slots synchronously using the arena's generator and test squares, and makes the
/// squares handed out.
fn drain_load_jobs(arena: &mut Arena) {
    while let Some(super::Job::Load { slot }) = arena.shared.jobs.take() {
        arena.shared.loads.build(
            slot as usize,
            &mut arena.sim.generator,
            &arena.shared.options.worldgen,
            arena.shared.options.content.world.terrain_seed,
            &arena.shared.options.blocks,
        );
    }
    // A set with a map has squares too, and the sim waits for those that are due.
    if let (Some(table), Some(map)) = (&arena.shared.square_table, &arena.shared.options.map) {
        table.make_handed(map, arena.shared.options.content.world.terrain_seed);
    }
}

/// Loads real faceted map chunks around `centre` (radius `rad` chunks in x/y/z) into `arena.sim.residency`.
fn load_real_chunks(arena: &mut Arena, centre: ChunkPos, rad: i32) {
    let wg = *arena.sim.store.worldgen();
    let table = &arena.shared.options.blocks;
    let squares = &crate::block::surveyed_squares(&arena.shared.options);
    for cy in (centre.y - rad)..=(centre.y + rad) {
        for cz in (centre.z - rad)..=(centre.z + rad) {
            for cx in (centre.x - rad)..=(centre.x + rad) {
                let pos = ChunkPos::new(cx, cy, cz);
                if !pos.in_world() || arena.sim.residency.chunk(pos).is_some() {
                    continue;
                }
                let sq = square_of(pos);
                squares.make(sq);
                let mut blocks = air();
                let ground = squares.read(sq, |built| {
                    let _ = generate_map_chunk(&wg, table, squares.map(), built, squares.seed(), pos, &mut blocks);
                    let nodes = chunk_nodes(squares.map(), built, squares.seed(), pos);
                    chunk_ground_from(nodes, &blocks, table)
                });
                arena.sim.residency.replace_test_chunk(pos, blocks, ground);
            }
        }
    }
}

/// Derives standing plants of `column` from real `new-ground` squares without any removal mask. A caller that
/// asks column after column keeps `squares`: a square takes longer to make than all its columns' plants to read.
fn column_plants_raw(arena: &Arena, squares: &TestSquares, column: ColumnPos) -> ColumnPlants {
    let rules = arena.sim.plants.as_deref().expect("faceted plants rules");
    let sq = square_of(column.key());
    squares.make(sq);
    squares.read(sq, |built| ColumnPlants::of(squares.map(), rules, built, squares.seed(), column, 0))
}

/// Finds a real standing plant in `new-ground` matching `pred` within `[-range, range]` columns.
fn find_plant(
    arena: &mut Arena,
    range: i32,
    mut pred: impl FnMut(&mut Arena, PlantId, Plant) -> bool,
) -> (PlantId, Plant) {
    let squares = crate::block::surveyed_squares(&arena.shared.options);
    for cz in -range..=range {
        for cx in -range..=range {
            let col = ColumnPos::new(cx, cz);
            let plants = column_plants_raw(arena, &squares, col);
            for (id, plant) in plants.iter(col) {
                if pred(arena, id, plant) {
                    return (id, plant);
                }
            }
        }
    }
    panic!("no matching plant found within [-{range}, {range}]");
}

fn opaque_solid_block(arena: &Arena) -> MorkBlockId {
    let table = &arena.shared.options.blocks;
    (1..table.kinds)
        .map(|id| id as MorkBlockId)
        .find(|&id| table.solid(id) && table.opaque(id))
        .expect("content has an opaque solid block")
}

/// Converts world facet units (`1 m = facets::METRE`) to a `MorkPosition`.
fn pos_from_units(x: i64, y: i64, z: i64) -> MorkPosition {
    let chunk_u = i64::try_from(EDGE).expect("EDGE") * i64::from(facets::VOXEL);
    let metre_u = f64::from(facets::METRE);
    let split = |u: i64| -> (i32, f32) {
        let c = u.div_euclid(chunk_u);
        let rem = u - c * chunk_u;
        (c as i32, (rem as f64 / metre_u) as f32)
    };
    let (cx, ox) = split(x);
    let (cy, oy) = split(y);
    let (cz, oz) = split(z);
    MorkPosition { chunk: [cx, cy, cz], offset: [ox, oy, oz] }
}

/// Must fail without rule (`DESIGN-obstacles.md` §4, commit 4a item 1): clearing a natural sliver
/// removes its spot-anchored plant, and a full `DigReserve` refuses the whole multi-voxel dig
/// atomically without mutating any voxel.
#[test]
fn sliver_dig_removes_spot_anchored_plant_and_dig_reserve_full_refuses_atomically() {
    let opt = new_ground_options(32, 32);
    let mut arena = Arena::on(&opt, Block::allocate(&opt, &[], &[]));
    arena.warm_origin();
    let (id, plant) = find_plant(&mut arena, 14, |arena, _id, plant| {
        let support = plant.support_voxel();
        load_real_chunks(arena, support.chunk(), 1);
        let Some(cg) = arena.sim.residency.chunk_ground(support.chunk()) else { return false };
        let Some(vox) = arena.sim.residency.voxel(support) else { return false };
        if vox.block() != AIR {
            return false;
        }
        let (lx, ly, lz) = local_xyz(support.index());
        if !cg.sliver([lx, ly, lz]) {
            return false;
        }
        matches!(sliver_owner(&arena.sim.residency, support), SliverOwner::Owned(owner) if owner != support)
    });
    let support = plant.support_voxel();
    let SliverOwner::Owned(owner) = sliver_owner(&arena.sim.residency, support) else {
        unreachable!("selected sliver has a distinct solid owner");
    };
    load_real_chunks(&mut arena, owner.chunk(), 1);
    let plan =
        expand_dig_faceted(owner, &arena.shared.options.blocks, &arena.sim.residency, |p| arena.sim.residency.voxel(p))
            .expect("expand_dig_faceted succeeds on owner");
    assert!(
        plan.iter().any(|e| e.at == support && e.voxel == Voxel::new(AIR, RampMode::Off).expect("cleared")),
        "expanding dig on solid owner must clear the plant's natural sliver support voxel"
    );

    // Part A: when `DigReserve` is full, the whole dig is refused atomically (zero voxels mutated).
    let mut full_opt = new_ground_options(2, 32);
    full_opt.content.world.max_edited_chunks = 2; // DigReserve cap == max_edited_chunks == 2
    let mut full_arena = Arena::on(&full_opt, Block::allocate(&full_opt, &[], &[]));
    full_arena.warm_origin();
    load_real_chunks(&mut full_arena, owner.chunk(), 1);
    load_real_chunks(&mut full_arena, support.chunk(), 1);
    for fill in 0..full_arena.sim.plant_removals.dig_cap() {
        let other_col = ColumnPos::new(id.column.x + 100 + fill as i32, id.column.z);
        full_arena.sim.plant_removals.remove(PlantId::new(other_col, 0), Pool::DigReserve).expect("fill reserve");
    }
    let owner_before = full_arena.sim.residency.voxel(owner);
    let support_before = full_arena.sim.residency.voxel(support);
    let res = full_arena.sim.apply_edit_plan(&plan, EditCause::Player, &full_arena.shared);
    assert_eq!(res, Err(PlanError::Store(EditError::StoreFull)), "full DigReserve refuses whole plan");
    assert_eq!(full_arena.sim.residency.voxel(owner), owner_before, "owner voxel untouched on refusal");
    assert_eq!(full_arena.sim.residency.voxel(support), support_before, "sliver voxel untouched on refusal");
    assert_eq!(full_arena.sim.plant_removals.mask(id.column), 0, "plant stays standing on refusal");

    // Part B: with reserve room, clearing the sliver removes the spot-anchored plant into DigReserve.
    let applied = arena.sim.apply_edit_plan(&plan, EditCause::Player, &arena.shared).expect("plan applies");
    assert!(applied.is_some());
    assert_ne!(
        arena.sim.plant_removals.mask(id.column) & (1 << id.cell),
        0,
        "clearing natural sliver support voxel must remove its spot-anchored plant"
    );
    assert_eq!(
        arena.sim.plant_removals.entry(id.column).expect("entry").pool,
        Pool::DigReserve,
        "dig-triggered removal charges DigReserve"
    );
    assert!(
        arena.sim.edits.plants.iter().any(|e| e.column == id.column && (e.mask & (1 << id.cell)) != 0),
        "live PlantEdit queued for clients"
    );
}

/// Must fail without rule (`DESIGN-obstacles.md` §4, commit 4a item 2): sky edits and plant
/// removals on one column within one tick — both interleaved (`sky -> plant -> sky -> plant -> sky`)
/// and `plant -> sky` — keep unified version and hash in step across `send_edits`.
#[test]
fn sky_and_plant_edits_in_one_tick_keep_version_and_hash_in_step() {
    let opt = new_ground_options(32, 32);
    let mut arena = Arena::on(&opt, Block::allocate(&opt, &[], &[]));
    arena.warm_origin();

    // Find a column holding at least 2 standing plants.
    let mut found = None;
    let squares = crate::block::surveyed_squares(&arena.shared.options);
    'search: for cz in -12..=12 {
        for cx in -12..=12 {
            let col = ColumnPos::new(cx, cz);
            let plants = column_plants_raw(&arena, &squares, col);
            let list: Vec<(PlantId, Plant)> = plants.iter(col).collect();
            if list.len() >= 2 {
                found = Some((col, list[0], list[1]));
                break 'search;
            }
        }
    }
    let (col, (id0, p0), (id1, p1)) = found.expect("new-ground has a column with >= 2 plants");
    arena.sim.clients[0].follow_column(col).expect("follow col");
    let stone = opaque_solid_block(&arena);
    let base_vox = col.key().voxel(0);
    let high_a = VoxelPos::new(base_vox.x + 1, 220, base_vox.z + 1);
    let high_b = VoxelPos::new(base_vox.x + 2, 220, base_vox.z + 2);
    let high_c = VoxelPos::new(base_vox.x + 3, 220, base_vox.z + 3);

    // Client-side mirror of Replica's column version/hash/heights/plant_mask verifier.
    let mut held_heights = [SEEDED; AREA];
    let mut held_mask: u8 = 0;
    let mut held_version: u32 = 0;

    let apply_outbox = |arena: &mut Arena,
                        held_heights: &mut [i32; AREA],
                        held_mask: &mut u8,
                        held_version: &mut u32|
     -> usize {
        arena.sim.edits.group();
        assert!(send_edits(&arena.sim.edits, &arena.sim.clients[0], &arena.shared.lanes[0], &arena.shared));
        arena.sim.edits.clear();
        let mut datagrams = 0usize;
        while let Some(dg) = arena.shared.lanes[0].outbox.pop() {
            datagrams += 1;
            let mut active_col: Option<(u32, u32, u32)> = None; // (count, last, check)
            let mut col_applied = 0u32;
            for rec in edits_in(dg.as_slice()).expect("valid Edits datagram") {
                match rec {
                    EditsRecord::Column(sec) => {
                        assert_eq!(sec.column, col);
                        assert_eq!(
                            sec.last,
                            *held_version + u32::from(sec.count),
                            "ColumnSection must follow held unified version without gap"
                        );
                        active_col = Some((u32::from(sec.count), sec.last, sec.check));
                        col_applied = 0;
                    }
                    EditsRecord::Top(entry) => {
                        let (count, last, check) = active_col.expect("entry after ColumnSection");
                        held_heights[usize::from(entry.index)] = entry.top;
                        col_applied += 1;
                        if col_applied == count {
                            let h = column_hash(held_heights, *held_mask);
                            assert_eq!(fold_check(h), check, "ColumnSection folded hash matches unified column_hash");
                            *held_version = last;
                            active_col = None;
                        }
                    }
                    EditsRecord::Plant(sec) => {
                        assert_eq!(sec.column, col);
                        assert_eq!(
                            sec.last,
                            *held_version + u32::from(sec.count),
                            "PlantSection must follow held unified version without gap"
                        );
                        *held_mask |= sec.mask;
                        let h = column_hash(held_heights, *held_mask);
                        assert_eq!(fold_check(h), sec.check, "PlantSection folded hash matches unified column_hash");
                        *held_version = sec.last;
                    }
                    _ => {}
                }
            }
            assert!(active_col.is_none());
        }
        datagrams
    };

    // Tick 1: interleaved sky (v=1) -> plant0 (v=2) -> sky (v=3) -> plant1 (v=4) -> sky (v=5).
    arena.sim.set_voxel(high_a, stone, RampMode::Off, EditCause::Desk, &arena.shared).expect("sky 1");
    arena.sim.remove_plant(id0, p0, Pool::FellingPool, &arena.shared).expect("plant 1");
    arena.sim.set_voxel(high_b, stone, RampMode::Off, EditCause::Desk, &arena.shared).expect("sky 2");
    arena.sim.remove_plant(id1, p1, Pool::FellingPool, &arena.shared).expect("plant 2");
    arena.sim.set_voxel(high_a, AIR, RampMode::Off, EditCause::Desk, &arena.shared).expect("sky 3");
    let dgs = apply_outbox(&mut arena, &mut held_heights, &mut held_mask, &mut held_version);
    assert!(dgs >= 3, "interleaved plant->sky transitions must flush to preserve version order (got {dgs})");
    let want = arena.sim.column_state(col);
    assert_eq!(
        ChunkState { version: held_version, hash: column_hash(&held_heights, held_mask) },
        want,
        "client unified state matches server after 5 interleaved edits in one tick"
    );
    assert_eq!(held_version, 5);
    assert_eq!(held_mask, (1 << id0.cell) | (1 << id1.cell));

    // Tick 2: find another standing plant in a second column or test sky-only after plants.
    arena.sim.set_voxel(high_c, stone, RampMode::Off, EditCause::Desk, &arena.shared).expect("sky 4");
    apply_outbox(&mut arena, &mut held_heights, &mut held_mask, &mut held_version);
    assert_eq!(
        ChunkState { version: held_version, hash: column_hash(&held_heights, held_mask) },
        arena.sim.column_state(col),
        "subsequent sky edit preserves plant mask in unified hash and version"
    );
    assert_eq!(held_version, 6);
}

/// Must fail without rule (`DESIGN-obstacles.md` §4, commit 4a item 3): standing on a dug-away
/// rock — on the player's own same-tick dig, on a rock owned across a column seam, and after a
/// deferred `break_due` — clears `grounded` immediately so the actor cannot jump on the next tick.
#[test]
fn standing_on_dug_away_rock_cannot_jump_next_tick_same_tick_seam_and_break_due() {
    let opt = new_ground_options(32, 32);
    let (probe, _) = flat_plant_arena(&opt, [2.0, 2.001, 2.0], &[]);
    let tall_rock_kind = pick_plant_kind(&probe, |k| k.flat_top() && k.radius_mm <= 500 && k.height_mm >= 900);
    drop(probe);

    // Three tall flat-top rocks (1.0 m high, radius 0.5 m) on the flat y = 2.0 m stone floor:
    // - `seam_id` owned by col (1, 0) at x = 8.125 m (west edge 7.625 m -> player in col (0, 0) at x = 7.80 m)
    // - `due_id` in col (0, 0) at (3.25, 4.25) removed via deferred `break_due`
    // - `self_id` in col (0, 0) at (5.0625, 4.0625) (support voxel (10, 3, 8)); standing on its (+x, +z) rim
    //   at (5.52, 3.0, 4.52) aims past the 0.50 m cylinder onto the exposed (+x, +z) corner of (10, 3, 8).
    let seam_id = PlantId::new(ColumnPos::new(1, 0), 0);
    let due_id = PlantId::new(ColumnPos::new(0, 0), 0);
    let self_id = PlantId::new(ColumnPos::new(0, 0), 1);
    let seam_rock = synthetic_plant(8.125, 4.0625, 2.0, tall_rock_kind);
    let due_rock = synthetic_plant(3.25, 4.25, 2.0, tall_rock_kind);
    let self_rock = synthetic_plant(5.0625, 4.0625, 2.0, tall_rock_kind);

    let (mut arena, player_actor) =
        flat_plant_arena(&opt, [2.0, 2.001, 2.0], &[(seam_id, seam_rock), (due_id, due_rock), (self_id, self_rock)]);
    let rules = arena.sim.plants.as_deref().expect("plants rules").clone();
    let player_kind = arena.shared.options.habitus_table.player_kind();
    let hab = *arena.shared.options.habitus_table.of(player_kind).expect("player habitus");
    let reach = arena.sim.facet_reaches[usize::from(player_kind)].expect("player reach");
    let rock_top_m = 2.0 + f64::from(rules.kind(tall_rock_kind).height_mm) / 1000.0;

    // Part A: cross-column-seam rock removed by dig -> grounded cleared even though player column != rock column.
    let seam_pos = MorkPosition::at_metres([7.80, rock_top_m, 4.0625]).expect("seam pos");
    assert_ne!(
        ColumnPos::new(seam_pos.chunk[0], seam_pos.chunk[2]),
        seam_id.column,
        "player stands across the column seam from the rock's owning column"
    );
    let seam_actor = arena
        .sim
        .actors
        .spawn(Actor::new(player_kind, ActorState { position: seam_pos, grounded: true, ..ActorState::default() }))
        .expect("spawn player");
    {
        let ground = FacetGround::new(&arena.sim.residency, &arena.sim.store, Some(&rules), &arena.sim.plant_removals);
        let st = arena.sim.actors.get(seam_actor).expect("seam").state;
        assert!(facets::bears(&mut arena.sim.facet_cells, &reach, &st, &ground), "player is borne by cross-seam rock");
    }
    let seam_plan =
        expand_dig_faceted(seam_rock.support_voxel(), &arena.shared.options.blocks, &arena.sim.residency, |p| {
            arena.sim.residency.voxel(p)
        })
        .expect("seam rock support dig plan");
    arena.sim.apply_edit_plan(&seam_plan, EditCause::Player, &arena.shared).expect("dig seam rock");
    let after_seam = arena.sim.actors.get(seam_actor).expect("actor").state;
    assert!(!after_seam.grounded, "digging cross-seam rock must immediately clear grounded");
    let ground = FacetGround::new(&arena.sim.residency, &arena.sim.store, Some(&rules), &arena.sim.plant_removals);
    let jumped = facets::step_actor(
        &mut arena.sim.facet_cells,
        &reach,
        &after_seam,
        MoveInput { jump: true, ..MoveInput::neutral() },
        &ground,
    )
    .state;
    assert!(jumped.velocity[1] <= 0.0, "must not jump off dug-away cross-seam rock (vy={})", jumped.velocity[1]);

    // Part B: deferred `break_due` removes a rock under a grounded actor -> grounded cleared.
    let due_pos = MorkPosition::at_metres([3.25, rock_top_m, 4.25]).expect("due pos");
    let due_actor = arena
        .sim
        .actors
        .spawn(Actor::new(player_kind, ActorState { position: due_pos, grounded: true, ..ActorState::default() }))
        .expect("spawn due actor");
    arena.sim.bashing.as_mut().expect("bashing").due.push(BashTarget::Block(due_rock.support_voxel()));
    arena.sim.break_due(&arena.shared);
    assert_ne!(arena.sim.plant_removals.mask(due_id.column) & (1 << due_id.cell), 0, "break_due removed rock");
    let after_due = arena.sim.actors.get(due_actor).expect("due actor").state;
    assert!(!after_due.grounded, "deferred break_due under standing rock must clear grounded");

    // Part C: same-tick player dig via `step_player` clears grounded before `step_actor` runs so
    // pressing jump on the same tick cannot jump off the dug-away rock.
    let self_pos = MorkPosition::at_metres([5.52, rock_top_m, 4.52]).expect("self pos");
    arena.sim.actors.get_mut(player_actor).expect("player").state =
        ActorState { position: self_pos, grounded: true, ..ActorState::default() };
    let sup = self_rock.support_voxel();
    let eye_pos = MorkPosition::default().to(&self_pos);
    let eye = [eye_pos[0], eye_pos[1] + hab.eye_height, eye_pos[2]];
    let aim_at = [5.46_f32, 1.99_f32, 4.46_f32];
    let look = Look::along([aim_at[0] - eye[0], aim_at[1] - eye[1], aim_at[2] - eye[2]]).expect("look");
    let tick = arena.tick + 1;
    arena.tick = tick;
    let placement = arena.sim.clients[0].pilot.placement();
    let input = Input {
        seq: 1,
        placement,
        tick,
        input: MoveInput { jump: true, ..MoveInput::neutral() },
        build: Some(Build::Break { at: sup, look }),
        mode: None,
        hand: None,
    };
    let _ = arena.sim.clients[0].pilot.receive(input, tick, arena.shared.options.content.players.input_lead_ticks);
    arena.sim.step_player(0, &arena.shared, tick);
    assert_ne!(arena.sim.plant_removals.mask(self_id.column) & (1 << self_id.cell), 0, "same-tick dig removed rock");
    let after_self = arena.sim.actors.get(player_actor).expect("self actor").state;
    assert!(
        !after_self.grounded && after_self.velocity[1] <= 0.0,
        "same-tick dig under own rock must clear grounded before step_actor (grounded={}, vy={})",
        after_self.grounded,
        after_self.velocity[1]
    );
}

/// Must fail without rule (`DESIGN-obstacles.md` §4, commit 4a item 4): a live second client sees
/// felled masks via `PlantSection` in `Edits`, and a reconnecting client after save/reload sees
/// felled masks (both plants-only `[mask]` and combined `[mask, heights]`) via `ColumnAnswer`.
#[test]
fn reconnecting_client_after_save_and_second_client_see_felled_masks() {
    let (shared_content, _, _) = new_ground_shared();
    let opt = new_ground_options(32, 32);
    let dir = TempDir::new("reconnect");
    let make_room = || Room::new(&opt.content, opt.spawn_kit.slots(), false, true);
    let seeds = Seeds { terrain: opt.content.world.terrain_seed, secret: opt.secret_seed };

    let (mut file, store, removals) = WorldFile::open(&dir.0, shared_content, make_room(), || seeds).expect("open");
    let mut arena = Arena::on(
        &opt,
        Block::from_world(&opt, shared_content.payload(), &[], &[], store, removals, None).expect("block"),
    );
    arena.warm_origin();

    // Find two distinct columns with standing plants: `col_p` (plants-only) and `col_both` (sky + plant).
    let (id_p, plant_p) = find_plant(&mut arena, 12, |_, _, _| true);
    let col_p = id_p.column;
    let (id_both, plant_both) = find_plant(&mut arena, 12, |_, id, _| id.column != col_p);
    let col_both = id_both.column;

    // Second client (seat 1) follows both columns live.
    arena.sim.clients[1].follow_column(col_p).expect("follow p");
    arena.sim.clients[1].follow_column(col_both).expect("follow both");

    let stone = opaque_solid_block(&arena);
    let high = VoxelPos::new(col_both.key().voxel(0).x + 1, 220, col_both.key().voxel(0).z + 1);
    arena.sim.set_voxel(high, stone, RampMode::Off, EditCause::Desk, &arena.shared).expect("sky edit");
    arena.sim.remove_plant(id_p, plant_p, Pool::FellingPool, &arena.shared).expect("fell p");
    arena.sim.remove_plant(id_both, plant_both, Pool::FellingPool, &arena.shared).expect("fell both");

    // Second client receives live PlantSection records for both columns.
    arena.sim.edits.group();
    assert!(send_edits(&arena.sim.edits, &arena.sim.clients[1], &arena.shared.lanes[1], &arena.shared));
    arena.sim.edits.clear();
    let mut seen_p = 0u8;
    let mut seen_both = 0u8;
    while let Some(dg) = arena.shared.lanes[1].outbox.pop() {
        for rec in edits_in(dg.as_slice()).expect("valid Edits") {
            if let EditsRecord::Plant(sec) = rec {
                if sec.column == col_p {
                    seen_p |= sec.mask;
                } else if sec.column == col_both {
                    seen_both |= sec.mask;
                }
            }
        }
    }
    assert_eq!(seen_p, 1 << id_p.cell, "second client saw live PlantSection for plants-only column");
    assert_eq!(seen_both, 1 << id_both.cell, "second client saw live PlantSection for sky+plant column");

    // Save to disk and reload into a fresh Sim.
    let expected_p = arena.sim.column_state(col_p);
    let expected_both = arena.sim.column_state(col_both);
    arena.sim.capture(&mut file, 1, Cut::default());
    file.publish().expect("publish");
    drop((file, arena));

    let (reopened, store2, removals2) =
        WorldFile::open(&dir.0, shared_content, make_room(), || panic!("must reopen")).expect("reopen");
    let mut reloaded = Arena::on(
        &opt,
        Block::from_world(&opt, shared_content.payload(), &[], &[], store2, removals2, Some(&reopened.image))
            .expect("restore"),
    );

    // Reconnecting client (seat 0) requests both columns via `dispatch_column`.
    let check_answer = |arena: &mut Arena,
                        slot_idx: usize,
                        col: ColumnPos,
                        want_state: ChunkState,
                        want_mask: u8,
                        expect_odd: bool| {
        arena.sim.dispatch_column(0, &arena.shared.lanes[0], slot_idx, col);
        let slot = &arena.shared.lanes[0].answers[slot_idx];
        assert_eq!(slot.phase(), Phase::Deliver);
        let ans = slot.answer();
        assert_eq!(ans.kind, AnswerKind::Column);
        assert_eq!(ans.state, want_state, "reloaded ColumnAnswer unified state matches pre-save state");
        assert_eq!(ans.heights.len() % 2 == 1, expect_odd, "payload length parity matches plant mask presence");
        let mut decoded_heights = [SEEDED; AREA];
        let mask = decode_column_payload(&ans.heights, &mut decoded_heights).expect("payload decodes cleanly");
        assert_eq!(mask, want_mask, "reconnecting client decodes felled plant mask on join");
        assert_eq!(column_hash(&decoded_heights, mask), ans.state.hash, "decoded payload matches state.hash");
    };

    check_answer(&mut reloaded, 0, col_p, expected_p, 1 << id_p.cell, true);
    check_answer(&mut reloaded, 1, col_both, expected_both, 1 << id_both.cell, true);
}

// ---- Commit 4c: zombie bashing & player unarmed strikes on standing plants ----

fn m_to_q(m: f64) -> i64 {
    (m * f64::from(2 * Q as i32)).round() as i64
}

fn synthetic_plant(x_m: f64, z_m: f64, ground_m: f64, kind: u8) -> Plant {
    Plant { at: [m_to_q(x_m), m_to_q(z_m)], height: m_to_q(ground_m), steep: 0, kind, large: false, look: 0 }
}

fn ng_block(name: &str) -> MorkBlockId {
    new_ground_shared().0.blocks().id(name).expect("new-ground block exists")
}

fn zombie_kind() -> u8 {
    new_ground_shared().0.actors().kind_number("mork.bestiary:zombie_1").expect("new-ground has zombie_1")
}

/// Options on `new-ground` with configurable zombie bash strength, `breaks_per_tick`, and `arrive_m`.
fn bash_options(strength: u32, interval_s: f32, breaks_per_tick: u32, arrive_m: Option<f32>) -> crate::ServerOptions {
    let mut opt = new_ground_options(32, 32);
    let mut actors = new_ground_shared().0.actors().clone();
    if let Some(z) = actors.kinds.get_mut("mork.bestiary:zombie_1") {
        z.bash = Some(BashContent { strength, interval_s, windup_s: (interval_s * 0.5).min(0.1) });
        if let Some(arrive) = arrive_m
            && let Some(hunt) = z.hunt.as_mut()
        {
            hunt.arrive_m = arrive;
        }
    }
    opt.hunt_table = actors.hunt_table();
    if let Some(bash) = opt.content.world.bash.as_mut() {
        bash.breaks_per_tick = breaks_per_tick;
    }
    opt
}

/// Replaces chunks `[-1..=1; 3]` with a flat stone floor whose top sits at `y = 4` voxels (`2.0 m`)
/// with zero slivers (`depth(wy) = 256 * (4 - wy)`).
pub(super) fn install_flat_floor(arena: &mut Arena) {
    let stone = ng_block("mork.natural-world:stone");
    for cy in -1..=1 {
        for cz in -1..=1 {
            for cx in -1..=1 {
                let pos = ChunkPos::new(cx, cy, cz);
                let low = pos.voxel(0);
                let mut nodes = [0i16; NODES];
                for iy in 0..NODES_A_SIDE {
                    for iz in 0..NODES_A_SIDE {
                        for ix in 0..NODES_A_SIDE {
                            let wy = low.y + i32::try_from(iy * CELL_VOXELS).expect("small");
                            let d = (256 * (4 - wy)).clamp(i32::from(i16::MIN), i32::from(i16::MAX));
                            nodes[ix + NODES_A_SIDE * (iz + NODES_A_SIDE * iy)] = d as i16;
                        }
                    }
                }
                let ground = ChunkGround::new(nodes);
                let mut blocks = air();
                for ly in 0..16usize {
                    for lz in 0..16usize {
                        for lx in 0..16usize {
                            if ground.filled([lx, ly, lz]) {
                                blocks[local_index(lx, ly, lz)] = Voxel::bare(stone).expect("stone fits");
                            }
                        }
                    }
                }
                arena.sim.residency.replace_test_chunk(pos, blocks, ground);
            }
        }
    }
}

/// Builds a settled flat-floor faceted arena at `centre = (8, 8), floor_y = 3` (floor top = `2.0 m`),
/// with the player standing at `(px_m, py_m, pz_m)` and synthetic plants installed on `residency`.
fn flat_plant_arena(
    opt: &crate::ServerOptions,
    player_m: [f32; 3],
    plants: &[(PlantId, Plant)],
) -> (Arena, ActorHandle) {
    let mut arena = Arena::on(opt, Block::allocate(opt, &[], &[]));
    arena.centre = (8, 8);
    arena.floor_y = 3;
    let player = arena.add_player(0, 0.0, 0.0);
    arena.settle();
    install_flat_floor(&mut arena);
    let mut map: BTreeMap<ColumnPos, ColumnPlants> = BTreeMap::new();
    for &(id, plant) in plants {
        let entry = map.entry(id.column).or_insert(ColumnPlants::EMPTY);
        entry.plants[usize::from(id.cell)] = Some(plant);
    }
    arena.sim.residency.set_test_plants(map);
    let p_state = ActorState {
        position: MorkPosition { chunk: [0, 0, 0], offset: player_m },
        grounded: true,
        ..ActorState::default()
    };
    arena.sim.actors.get_mut(player).expect("player").state = p_state;
    (arena, player)
}

fn spawn_zombie_hunting(arena: &mut Arena, at_m: [f32; 3], player: ActorHandle) -> ActorHandle {
    let kind = zombie_kind();
    let sight = arena.shared.options.sight_table.spec(kind).copied();
    let hunt = arena.shared.options.hunt_table.of(kind);
    let state = ActorState {
        position: MorkPosition { chunk: [0, 0, 0], offset: at_m },
        grounded: true,
        ..ActorState::default()
    };
    let handle = arena.sim.actors.spawn(Actor::new(kind, state)).expect("zombie room");
    let mut mob = Mob::new(sight, hunt, arena.shared.options.content.tick_hz, None, None, arena.sim.ran);
    let place = arena.sim.actors.get(player).expect("player").state.position;
    mob.hunt.as_mut().expect("zombie hunts").target =
        Some(Target { handle: player, last_seen: place, ticks_unseen: 0 });
    arena.sim.mobs.insert(handle, mob);
    handle
}

fn pick_plant_kind(arena: &Arena, pred: impl Fn(&mork_core::world::plants::PlantKind) -> bool) -> u8 {
    let rules = arena.sim.plants.as_deref().expect("faceted plants rules");
    let idx = rules.kinds.iter().position(pred).expect("matching plant kind exists in new-ground");
    idx as u8
}

fn drain_builds(lane: &Lane) -> Vec<BuildOutcome> {
    let mut out = Vec::new();
    while let Some(dg) = lane.outbox.pop() {
        let bytes = dg.as_slice();
        if bytes.first().copied().and_then(Tag::from_byte) == Some(Tag::Builds) {
            out.extend(builds_in(bytes).expect("valid Builds datagram"));
        }
    }
    out
}

/// Must fail without rule (`DESIGN-obstacles.md` §4, commit 4c item 1): golden bare-wall bashing
/// replay with plants active (cleared around the wall) matches a plants-disabled arena bit-for-bit
/// in actor trajectories, states, wall damage, breaks, hits, and deeds.
#[test]
fn golden_bare_wall_bashing_replay_matches_bit_for_bit() {
    let opt = bash_options(10, 0.2, 4, None);
    let wood = ng_block("mork.building-blocks:wood");
    let player_m = [6.0, 2.001, 4.25];
    let (mut off, p_off) = flat_plant_arena(&opt, player_m, &[]);
    let (mut on, p_on) = flat_plant_arena(&opt, player_m, &[]);
    // Disable plant system completely in `off`; keep it active (empty around wall) in `on`.
    off.sim.plants = None;
    off.sim.plant_damage = None;

    let mut wall_voxels = Vec::new();
    for dz in 4..=12 {
        for dy in 4..=8 {
            let v = VoxelPos::new(10, dy, dz);
            wall_voxels.push(v);
            off.sim.edit(v, wood, &off.shared).expect("wall off").expect("laid");
            on.sim.edit(v, wood, &on.shared).expect("wall on").expect("laid");
        }
    }

    let z_off = [
        spawn_zombie_hunting(&mut off, [4.2, 2.001, 4.0], p_off),
        spawn_zombie_hunting(&mut off, [4.2, 2.001, 4.5], p_off),
    ];
    let z_on = [
        spawn_zombie_hunting(&mut on, [4.2, 2.001, 4.0], p_on),
        spawn_zombie_hunting(&mut on, [4.2, 2.001, 4.5], p_on),
    ];

    for step in 0..80 {
        off.step_tick();
        on.step_tick();
        for i in 0..2 {
            let a = off.sim.actors.get(z_off[i]).expect("off");
            let b = on.sim.actors.get(z_on[i]).expect("on");
            assert_eq!(a.state.position.chunk, b.state.position.chunk, "step {step} mob {i} chunk");
            assert_eq!(
                a.state.position.offset.map(f32::to_bits),
                b.state.position.offset.map(f32::to_bits),
                "step {step} mob {i} position offset bits"
            );
            assert_eq!(
                a.state.velocity.map(f32::to_bits),
                b.state.velocity.map(f32::to_bits),
                "step {step} mob {i} velocity bits"
            );
            assert_eq!(a.state.yaw, b.state.yaw, "step {step} mob {i} yaw");
            assert_eq!(a.state.grounded, b.state.grounded, "step {step} mob {i} grounded");
            assert_eq!(
                a.last_deed.map(|d| (d.deed, d.tick)),
                b.last_deed.map(|d| (d.deed, d.tick)),
                "step {step} mob {i} deed"
            );
        }
        assert_eq!(off.stats().bash_hits, on.stats().bash_hits, "step {step} bash_hits");
        assert_eq!(
            off.stats().edits_by_cause[EditCause::Bash as usize],
            on.stats().edits_by_cause[EditCause::Bash as usize],
            "step {step} bash breaks"
        );
        for state in MobState::ALL {
            assert_eq!(
                off.stats().mob_states.of(state),
                on.stats().mob_states.of(state),
                "step {step} mob state {state:?}"
            );
        }
    }

    assert!(
        off.stats().bash_hits > 0 && off.stats().edits_by_cause[EditCause::Bash as usize] > 0,
        "hunters actually bashed and broke the wall"
    );
    let dmg_off = &off.sim.bashing.as_ref().expect("bashing").damage;
    let dmg_on = &on.sim.bashing.as_ref().expect("bashing").damage;
    for v in wall_voxels {
        assert_eq!(off.sim.store.voxel(v), on.sim.store.voxel(v), "wall voxel {v:?}");
        assert_eq!(dmg_off.taken(v, off.sim.ran), dmg_on.taken(v, on.sim.ran), "wall damage {v:?}");
    }
}

/// Must fail without rule (`DESIGN-obstacles.md` §4, commit 4c item 2): stalled hunters swing at
/// and fell both a blocking tree trunk and a blocking boulder, and block + plant breaks share the
/// single `breaks_per_tick` cap.
#[test]
fn stalled_hunters_swing_at_and_fell_blocking_trunk_and_boulder_and_share_breaks_per_tick() {
    let opt = bash_options(25, 0.2, 4, None);
    let col = ColumnPos::new(0, 0);

    // Part A: blocking row of 3 tree trunks across the hunter's path -> hunter fells one.
    let (probe_arena, _) = flat_plant_arena(&opt, [6.5, 2.001, 4.25], &[]);
    let trunk_kind = pick_plant_kind(&probe_arena, |k| k.tree && k.height_mm >= 4_000 && k.toughness.threshold < 25);
    let boulder_kind =
        pick_plant_kind(&probe_arena, |k| !k.tree && k.flat_top() && k.height_mm >= 700 && k.toughness.threshold < 25);
    drop(probe_arena);

    let trunks = [
        (PlantId::new(col, 0), synthetic_plant(4.5, 3.35, 2.0, trunk_kind)),
        (PlantId::new(col, 1), synthetic_plant(4.5, 4.25, 2.0, trunk_kind)),
        (PlantId::new(col, 2), synthetic_plant(4.5, 5.15, 2.0, trunk_kind)),
    ];
    let (mut arena, player) = flat_plant_arena(&opt, [6.5, 2.001, 4.25], &trunks);
    let _z = spawn_zombie_hunting(&mut arena, [3.1, 2.001, 4.25], player);
    for _ in 0..240 {
        arena.step_tick();
        if arena.sim.plant_removals.mask(col) != 0 {
            break;
        }
    }
    assert_ne!(arena.sim.plant_removals.mask(col), 0, "stalled hunter must fell blocking trunk");
    assert!(arena.stats().bash_hits > 0, "stalled hunter actually swung at blocking trunk");

    // Part B: blocking row of boulders across the hunter's path -> hunter fells one.
    let boulders = [
        (PlantId::new(col, 0), synthetic_plant(4.5, 2.8, 2.0, boulder_kind)),
        (PlantId::new(col, 1), synthetic_plant(4.5, 4.25, 2.0, boulder_kind)),
        (PlantId::new(col, 2), synthetic_plant(4.5, 5.7, 2.0, boulder_kind)),
    ];
    let (mut arena_b, player_b) = flat_plant_arena(&opt, [7.2, 2.001, 4.25], &boulders);
    let _zb = spawn_zombie_hunting(&mut arena_b, [2.2, 2.001, 4.25], player_b);
    for _ in 0..260 {
        arena_b.step_tick();
        if arena_b.sim.plant_removals.mask(col) != 0 {
            break;
        }
    }
    assert_ne!(arena_b.sim.plant_removals.mask(col), 0, "stalled hunter must fell blocking boulder");

    // Part C: shared `breaks_per_tick = 1` cap between a block and a plant (tested in both orders).
    let cap_opt = bash_options(500, 0.2, 1, None);
    let wood = ng_block("mork.building-blocks:wood");
    let trunk_id = PlantId::new(col, 0);
    let (mut cap_arena, cap_player) =
        flat_plant_arena(&cap_opt, [6.5, 2.001, 4.25], &[(trunk_id, synthetic_plant(4.5, 4.25, 2.0, trunk_kind))]);
    let z1 = spawn_zombie_hunting(&mut cap_arena, [3.0, 2.001, 4.25], cap_player);
    let wall_a = VoxelPos::new(10, 4, 8);
    let wall_b = VoxelPos::new(10, 5, 8);
    cap_arena.sim.edit(wall_a, wood, &cap_arena.shared).expect("wall_a").expect("laid");
    cap_arena.sim.edit(wall_b, wood, &cap_arena.shared).expect("wall_b").expect("laid");

    // Order 1: block break fills the 1-per-tick cap -> plant break on same tick is refused (`false`).
    assert!(cap_arena.sim.hit(&cap_arena.shared, z1, BashTarget::Block(wall_a), 500), "first break fits cap");
    assert!(
        !cap_arena.sim.hit(&cap_arena.shared, z1, BashTarget::Plant(trunk_id), 500),
        "second break hits shared cap"
    );
    assert_eq!(cap_arena.sim.bashing.as_ref().expect("bashing").due.len(), 1);
    cap_arena.sim.break_due(&cap_arena.shared);
    assert_eq!(cap_arena.sim.store.voxel(wall_a).block(), AIR, "queued block broke");
    assert_eq!(cap_arena.sim.plant_removals.mask(col), 0, "deferred plant stays standing");

    // Order 2: plant break fills the 1-per-tick cap -> block break on same tick is refused (`false`).
    assert!(cap_arena.sim.hit(&cap_arena.shared, z1, BashTarget::Plant(trunk_id), 500), "plant break fits cap");
    assert!(!cap_arena.sim.hit(&cap_arena.shared, z1, BashTarget::Block(wall_b), 500), "block break hits shared cap");
    assert_eq!(cap_arena.sim.bashing.as_ref().expect("bashing").due.len(), 1);
    cap_arena.sim.break_due(&cap_arena.shared);
    assert_ne!(cap_arena.sim.plant_removals.mask(col) & (1 << trunk_id.cell), 0, "queued plant broke");
    assert_eq!(cap_arena.sim.store.voxel(wall_b).block(), wood, "deferred block stays standing");
}

/// Must fail without rule (`DESIGN-obstacles.md` §4, commit 4c item 3): a hunter already within
/// `arrive_m` of its target with a trunk standing on the line between them enters `Blocked` after
/// `stuck_s` (instead of staying in `AtPlayer` forever) and fells the trunk.
#[test]
fn at_reach_hunter_touching_trunk_on_line_enters_blocked_after_stuck_s_and_fells_it() {
    let opt = bash_options(25, 0.2, 4, Some(2.2));
    let col = ColumnPos::new(0, 0);
    let (probe, _) = flat_plant_arena(&opt, [5.0, 2.001, 4.25], &[]);
    let trunk_kind = pick_plant_kind(&probe, |k| k.tree && k.height_mm >= 4_000 && k.toughness.threshold < 25);
    drop(probe);

    let trunk_id = PlantId::new(col, 0);
    let (mut arena, player) =
        flat_plant_arena(&opt, [5.0, 2.001, 4.25], &[(trunk_id, synthetic_plant(4.25, 4.25, 2.0, trunk_kind))]);
    // Distance from zombie (3.5) to player (5.0) is 1.5 m <= arrive_m (2.2 m), trunk right between them: 2 cm clear
    // of the two bodies' 0.73 m, as a mob that overlapped the trunk would only stand (below).
    let _z = spawn_zombie_hunting(&mut arena, [3.5, 2.001, 4.25], player);

    let mut saw_blocked = false;
    for _ in 0..240 {
        let before_blocked = arena.stats().mob_states.of(MobState::Blocked);
        arena.step_tick();
        if arena.stats().mob_states.of(MobState::Blocked) > before_blocked {
            saw_blocked = true;
        }
        if (arena.sim.plant_removals.mask(col) & (1 << trunk_id.cell)) != 0 {
            break;
        }
    }
    assert!(saw_blocked, "at-reach hunter blocked by trunk on line must enter MobState::Blocked");
    assert_ne!(
        arena.sim.plant_removals.mask(col) & (1 << trunk_id.cell),
        0,
        "at-reach hunter must fell the trunk on the line to its target"
    );
}

/// Must fail without rule (`DESIGN-obstacles.md` §4, commit 4c item 4): eight hunters packed against
/// a brick wall with a tree trunk off to their side never swing at the side trunk despite sideways
/// pack push.
#[test]
fn eight_hunters_at_brick_wall_with_side_trunk_never_swing_at_trunk() {
    let opt = bash_options(20, 0.2, 4, None);
    let brick = ng_block("mork.building-blocks:brick");
    let col = ColumnPos::new(0, 0);
    let (probe, _) = flat_plant_arena(&opt, [6.5, 2.001, 4.25], &[]);
    let trunk_kind = pick_plant_kind(&probe, |k| k.tree && k.height_mm >= 4_000 && k.toughness.threshold < 20);
    drop(probe);

    // Side trunk at (4.65, 5.65) sits flush beside the outermost front-row hunter pressed against
    // the brick wall at x = 5.0 (~90+ deg off the +X heading to the player at (6.5, 4.05)), with a
    // 2-voxel brick wall so hunters stay pressed against brick for the whole window.
    let side_trunk = PlantId::new(col, 0);
    let (mut arena, player) =
        flat_plant_arena(&opt, [6.5, 2.001, 4.05], &[(side_trunk, synthetic_plant(4.65, 5.65, 2.0, trunk_kind))]);
    for dx in 10..=11 {
        for dz in 2..=14 {
            for dy in 4..=8 {
                arena.sim.edit(VoxelPos::new(dx, dy, dz), brick, &arena.shared).expect("brick").expect("laid");
            }
        }
    }
    let starts = [
        [4.60, 2.001, 2.85],
        [4.60, 2.001, 3.35],
        [4.60, 2.001, 3.85],
        [4.60, 2.001, 4.35],
        [4.60, 2.001, 4.85],
        [4.00, 2.001, 3.35],
        [4.00, 2.001, 3.85],
        [4.00, 2.001, 4.35],
    ];
    for pos in starts {
        spawn_zombie_hunting(&mut arena, pos, player);
    }

    for _ in 0..80 {
        arena.step_tick();
    }
    assert!(arena.stats().bash_hits > 0, "packed hunters actually bashed the brick wall");
    assert_eq!(
        arena.sim.plant_damage.as_ref().expect("plant_damage").taken(side_trunk, arena.sim.ran),
        0,
        "side trunk beside brick wall must take zero damage despite 8-zombie pack push"
    );
    assert_eq!(arena.sim.plant_removals.mask(col), 0, "side trunk must stay standing");
}

/// Must fail without rule (`DESIGN-obstacles.md` §4, commit 4c item 5): eight hunters packed against
/// trunks directly in their way still swing at and fell them despite pack push breaking contact.
#[test]
fn eight_hunters_at_trunk_in_their_way_fell_it_despite_pack_push() {
    let opt = bash_options(25, 0.2, 4, None);
    let col = ColumnPos::new(0, 0);
    let (probe, _) = flat_plant_arena(&opt, [6.8, 2.001, 4.25], &[]);
    let trunk_kind = pick_plant_kind(&probe, |k| k.tree && k.height_mm >= 4_000 && k.toughness.threshold < 25);
    drop(probe);

    let trunks = [
        (PlantId::new(col, 0), synthetic_plant(4.6, 3.35, 2.0, trunk_kind)),
        (PlantId::new(col, 1), synthetic_plant(4.6, 4.25, 2.0, trunk_kind)),
        (PlantId::new(col, 2), synthetic_plant(4.6, 5.15, 2.0, trunk_kind)),
    ];
    let (mut arena, player) = flat_plant_arena(&opt, [6.8, 2.001, 4.25], &trunks);
    let starts = [
        [3.9, 2.001, 3.65],
        [3.9, 2.001, 4.05],
        [3.9, 2.001, 4.45],
        [3.9, 2.001, 4.85],
        [3.2, 2.001, 3.65],
        [3.2, 2.001, 4.05],
        [3.2, 2.001, 4.45],
        [3.2, 2.001, 4.85],
    ];
    for pos in starts {
        spawn_zombie_hunting(&mut arena, pos, player);
    }

    for _ in 0..240 {
        arena.step_tick();
        if arena.sim.plant_removals.mask(col) != 0 {
            break;
        }
    }
    assert_ne!(arena.sim.plant_removals.mask(col), 0, "8 packed hunters must fell a trunk standing in their way");
}

/// Must fail without rule (`DESIGN-obstacles.md` §4, commit 4c item 6): a hunter in `UnderOrOver`
/// targets and fells BOTH a flat-top rock perch (B2) and a tree perch (H5) standing under the
/// target's feet.
#[test]
fn under_or_over_targets_both_rock_and_tree_perches_under_target_feet() {
    let opt = bash_options(25, 0.2, 4, None);
    let brick = ng_block("mork.building-blocks:brick");
    let col = ColumnPos::new(0, 0);
    let (probe, _) = flat_plant_arena(&opt, [4.25, 2.001, 4.25], &[]);
    let z_hab = *probe.shared.options.habitus_table.of(zombie_kind()).expect("zombie habitus");
    let p_hab = *probe
        .shared
        .options
        .habitus_table
        .of(probe.shared.options.habitus_table.player_kind())
        .expect("player habitus");
    let boulder_kind =
        pick_plant_kind(&probe, |k| !k.tree && k.flat_top() && k.height_mm >= 900 && k.toughness.threshold < 25);
    let boulder_r_m = probe.sim.plants.as_deref().unwrap().kind(boulder_kind).radius_mm as f32 / 1000.0;
    let boulder_h_m = probe.sim.plants.as_deref().unwrap().kind(boulder_kind).height_mm as f32 / 1000.0;
    let tree_kind = pick_plant_kind(&probe, |k| k.tree && k.height_mm >= 4_200 && k.toughness.threshold < 25);
    let tree_r_m = probe.sim.plants.as_deref().unwrap().kind(tree_kind).radius_mm as f32 / 1000.0;
    drop(probe);

    // Part A (B2): player perched near the `-X` rim of a flat-top boulder; hunter starts outside
    // the rock (`radius + z_hab.radius + 0.15 m`), walks to its rim within `arrive_m` of the
    // player across, enters `UnderOrOver`, and fells the rock.
    let rock_id = PlantId::new(col, 0);
    let (mut arena_r, player_r) = flat_plant_arena(
        &opt,
        [4.25 - boulder_r_m - p_hab.radius * 0.5, 2.0 + boulder_h_m + 0.002, 4.25],
        &[(rock_id, synthetic_plant(4.25, 4.25, 2.0, boulder_kind))],
    );
    let zr = spawn_zombie_hunting(&mut arena_r, [4.25 - boulder_r_m - z_hab.radius - 0.15, 2.001, 4.25], player_r);
    {
        let zr_pos = arena_r.sim.actors.get(zr).expect("zr").state.position;
        let fg = FacetGround::new(
            &arena_r.sim.residency,
            &arena_r.sim.store,
            arena_r.sim.plants.as_deref(),
            &arena_r.sim.plant_removals,
        );
        assert!(
            !facets::overlaps_solid(&mut arena_r.sim.facet_cells, &z_hab, &zr_pos, &fg),
            "hunter must start clear of the boulder and ground"
        );
    }
    let mut saw_under_rock = false;
    for _ in 0..260 {
        let before = arena_r.stats().mob_states.of(MobState::UnderOrOver);
        arena_r.step_tick();
        if arena_r.stats().mob_states.of(MobState::UnderOrOver) > before {
            saw_under_rock = true;
        }
        if (arena_r.sim.plant_removals.mask(col) & (1 << rock_id.cell)) != 0 {
            break;
        }
    }
    assert!(saw_under_rock, "hunter below player on boulder must enter UnderOrOver");
    assert_ne!(arena_r.sim.plant_removals.mask(col) & (1 << rock_id.cell), 0, "hunter must fell rock perch (B2)");

    // Part B (H5): player perched on a brick ledge at y = 6.0 m (`vy = 11`, bottom 5.5 m above
    // zombie head+reach 5.3 m) just outside a tall tree trunk (`top_y >= 6.2 m`) while still
    // within `tree_r_m + z_hab.radius`; hunter starts clear of the trunk and enters `UnderOrOver`.
    let tree_id = PlantId::new(col, 1);
    let (mut arena_t, player_t) = flat_plant_arena(
        &opt,
        [4.25 - tree_r_m - p_hab.radius - 0.02, 6.002, 4.25],
        &[(tree_id, synthetic_plant(4.25, 4.25, 2.0, tree_kind))],
    );
    for vx in 6..=7 {
        arena_t.sim.edit(VoxelPos::new(vx, 11, 8), brick, &arena_t.shared).expect("perch").expect("laid");
    }
    let zt = spawn_zombie_hunting(&mut arena_t, [4.25 - tree_r_m - z_hab.radius - 0.15, 2.001, 4.25], player_t);
    {
        let zt_pos = arena_t.sim.actors.get(zt).expect("zt").state.position;
        let fg = FacetGround::new(
            &arena_t.sim.residency,
            &arena_t.sim.store,
            arena_t.sim.plants.as_deref(),
            &arena_t.sim.plant_removals,
        );
        assert!(
            !facets::overlaps_solid(&mut arena_t.sim.facet_cells, &z_hab, &zt_pos, &fg),
            "hunter must start clear of the tree trunk and ground"
        );
    }
    let mut saw_under_tree = false;
    for _ in 0..260 {
        let before = arena_t.stats().mob_states.of(MobState::UnderOrOver);
        arena_t.step_tick();
        if arena_t.stats().mob_states.of(MobState::UnderOrOver) > before {
            saw_under_tree = true;
        }
        if (arena_t.sim.plant_removals.mask(col) & (1 << tree_id.cell)) != 0 {
            break;
        }
    }
    assert!(saw_under_tree, "hunter below player over tree trunk must enter UnderOrOver");
    assert_ne!(arena_t.sim.plant_removals.mask(col) & (1 << tree_id.cell), 0, "hunter must fell tree perch (H5)");
}

/// Must fail without rule (`DESIGN-obstacles.md` §4, commit 4c item 7): player unarmed plant strike
/// returns `BuildOutcome::Struck { stage }` (1..=3, no chunk version, no predicted removal), obeys
/// the 0.5 s cooldown (`Denied::Taken`), fells into `FellingPool` (`BuildOutcome::Felled`), returns
/// `BuildOutcome::Unstored` without dropping accumulated damage when `FellingPool` is full, and
/// evicting 513 damaged plants never evicts `bashing.damage`.
/// A real standing plant in `new-ground` whose durability takes at least 3 player strikes, and a clear spot to stand
/// and strike it from.
fn find_strikeable(arena: &mut Arena, skip_col: Option<ColumnPos>) -> (PlantId, Plant, MorkPosition, Look) {
    let rules = arena.sim.plants.as_deref().expect("plants rules").clone();
    let player_kind = arena.shared.options.habitus_table.player_kind();
    let hab = *arena.shared.options.habitus_table.of(player_kind).expect("player habitus");
    let strength = arena.shared.options.player_strike.expect("a player strikes").strength;
    let mut chosen = None;
    let (id, plant) = find_plant(arena, 20, |arena, id, plant| {
        if Some(id.column) == skip_col {
            return false;
        }
        let kind = rules.kind(plant.kind);
        if !kind.tree || kind.toughness.threshold >= strength || kind.toughness.durability <= 2 * strength {
            return false;
        }
        let centre = plant.centre_units();
        let base_y = plant.base_y_units(kind);
        let r_p = i64::from(kind.radius_units());
        let stand_dist = r_p + i64::from(facets::METRE); // 1 m outside trunk radius
        let stand_pos = pos_from_units(centre[0] - stand_dist, base_y + i64::from(facets::METRE) / 4, centre[1]);
        let support = plant.support_voxel();
        load_real_chunks(arena, support.chunk(), 1);
        load_real_chunks(arena, ChunkPos::new(stand_pos.chunk[0], stand_pos.chunk[1], stand_pos.chunk[2]), 1);
        let st = ActorState { position: stand_pos, grounded: true, ..ActorState::default() };
        let aim_y = base_y
            + (i64::from(kind.height_mm) * i64::from(facets::METRE) / 1000).min(i64::from(facets::METRE) * 2) / 2;
        let target_pos = pos_from_units(centre[0], aim_y, centre[1]);
        let eye = MorkPosition::default().to(&stand_pos);
        let eye_y = eye[1] + hab.eye_height;
        let tgt = MorkPosition::default().to(&target_pos);
        let Some(look) = Look::along([tgt[0] - eye[0], tgt[1] - eye_y, tgt[2] - eye[2]]) else {
            return false;
        };
        let ground = FacetGround::new(&arena.sim.residency, &arena.sim.store, Some(&rules), &arena.sim.plant_removals);
        if judge_strike_plant(&hab, &arena.shared.options.blocks, id, look, &st, &ground, |p| {
            arena.sim.residency.voxel(p)
        })
        .is_ok()
        {
            chosen = Some((stand_pos, look));
            true
        } else {
            false
        }
    });
    let (pos, look) = chosen.expect("chosen");
    (id, plant, pos, look)
}

#[test]
fn player_unarmed_strike_returns_struck_obeys_cooldown_and_fells_to_felling_pool() {
    let opt = new_ground_options(32, 32);
    let mut arena = Arena::on(&opt, Block::allocate(&opt, &[], &[]));
    let rules = arena.sim.plants.as_deref().expect("plants rules").clone();
    let player_kind = arena.shared.options.habitus_table.player_kind();
    let tick_hz = arena.shared.options.content.tick_hz;
    let strength = arena.shared.options.player_strike.expect("a player strikes").strength;
    let cooldown_ticks = (0.5_f32 * tick_hz as f32).ceil() as u64;

    let (id, plant, stand_pos, look) = find_strikeable(&mut arena, None);
    let kind = *rules.kind(plant.kind);
    let player = arena
        .sim
        .actors
        .spawn(Actor::new(player_kind, ActorState { position: stand_pos, grounded: true, ..ActorState::default() }))
        .expect("spawn player");
    arena.sim.clients[0].seat = super::Seat::Occupied;
    arena.sim.clients[0].actor = Some(player);

    let mut seq = 0u32;
    let mut send_strike =
        |arena: &mut Arena, id: PlantId, look: Look, advance_ticks: u64| -> (u32, Vec<BuildOutcome>) {
            for _ in 1..advance_ticks {
                arena.tick += 1;
                run_tick_sync(arena);
                let _ = drain_builds(&arena.shared.lanes[0]);
                // Keep player anchored at the strike spot so gravity doesn't drift them off the slope.
                arena.sim.actors.get_mut(player).expect("player").state =
                    ActorState { position: stand_pos, grounded: true, ..ActorState::default() };
            }
            seq += 1;
            arena.tick += 1;
            let input = Input {
                seq,
                placement: 0,
                tick: arena.tick,
                input: MoveInput::neutral(),
                build: Some(Build::StrikePlant { plant: id, look }),
                mode: None,
                hand: None,
            };
            let _ = arena.sim.clients[0].pilot.receive(
                input,
                arena.tick,
                arena.shared.options.content.players.input_lead_ticks,
            );
            run_tick_sync(arena);
            arena.sim.actors.get_mut(player).expect("player").state =
                ActorState { position: stand_pos, grounded: true, ..ActorState::default() };
            (seq, drain_builds(&arena.shared.lanes[0]))
        };

    let outcome_for = |outs: &[BuildOutcome], target_seq: u32| -> Option<BuildOutcome> {
        outs.iter().copied().find(|o| match *o {
            BuildOutcome::Landed { seq, .. }
            | BuildOutcome::Denied { seq, .. }
            | BuildOutcome::Unstored { seq }
            | BuildOutcome::Struck { seq, .. }
            | BuildOutcome::Felled { seq, .. } => seq == target_seq,
            BuildOutcome::Dropped { first, last } | BuildOutcome::Refused { first, last } => {
                (first..=last).contains(&target_seq)
            }
        })
    };

    // First strike -> Struck with stage in 1..=3, plant still standing, zero chunk edits.
    let (seq1, out1) = send_strike(&mut arena, id, look, 1);
    let first_stage = match outcome_for(&out1, seq1) {
        Some(BuildOutcome::Struck { stage, tick, .. }) => {
            assert_eq!(tick, struck_tick(arena.tick), "it says when the blow was");
            stage
        }
        other => panic!("expected Struck on first blow, got {other:?} (all: {out1:?})"),
    };
    assert!((1..=3).contains(&first_stage), "stage in 1..=3 (got {first_stage})");
    assert_eq!(arena.sim.plant_removals.mask(id.column), 0, "Struck must not remove plant");
    assert_eq!(arena.sim.store.edited_chunks(), 0, "Struck must not touch chunk store");

    // Immediate next-tick strike within 0.5 s cooldown -> Denied::Taken, damage unchanged.
    let dmg_after_1 = arena.sim.plant_damage.as_ref().expect("plant_damage").taken(id, arena.sim.ran);
    let (seq_cool, out_cool) = send_strike(&mut arena, id, look, 1);
    assert_eq!(
        outcome_for(&out_cool, seq_cool),
        Some(BuildOutcome::Denied { seq: seq_cool, reason: Denied::Taken }),
        "cooldown refuses rapid strike (all: {out_cool:?})"
    );
    assert_eq!(
        arena.sim.plant_damage.as_ref().expect("plant_damage").taken(id, arena.sim.ran),
        dmg_after_1,
        "denied cooldown strike deals no damage"
    );

    // Continue striking every `cooldown_ticks` until felled; stages advance monotonically, final blow is Felled.
    let mut max_stage = first_stage;
    let mut felled_ver = None;
    let strikes_needed = kind.toughness.durability.div_ceil(strength);
    for _ in 0..(strikes_needed + 2) {
        let (s, out) = send_strike(&mut arena, id, look, cooldown_ticks);
        match outcome_for(&out, s) {
            Some(BuildOutcome::Struck { stage, .. }) => {
                assert!(stage >= max_stage && stage <= 3, "stages progress monotonically: {max_stage} -> {stage}");
                max_stage = stage;
            }
            Some(BuildOutcome::Felled { column_version, .. }) => {
                felled_ver = Some(column_version);
                break;
            }
            other => panic!("unexpected strike outcome for seq {s}: {other:?} (all: {out:?})"),
        }
    }
    let ver = felled_ver.expect("tree must fell within durability/10 strikes");
    assert_eq!(ver, arena.sim.column_state(id.column).version, "Felled carries live unified column version");
    assert_ne!(arena.sim.plant_removals.mask(id.column) & (1 << id.cell), 0, "plant marked removed");
    assert_eq!(arena.sim.plant_removals.entry(id.column).expect("entry").pool, Pool::FellingPool);
    assert_eq!(
        arena.sim.plant_damage.as_ref().expect("plant_damage").taken(id, arena.sim.ran),
        0,
        "damage cleared on fell"
    );

    // Part B: when `FellingPool` is full, the felling blow returns `BuildOutcome::Unstored` while
    // preserving accumulated damage and keeping the plant standing.
    let full_opt = new_ground_options(32, 2);
    let mut full_arena = Arena::on(&full_opt, Block::allocate(&full_opt, &[], &[]));
    let (u_id, u_plant, u_pos, u_look) = find_strikeable(&mut full_arena, None);
    let u_kind = *rules.kind(u_plant.kind);
    for i in 0..full_arena.sim.plant_removals.fell_cap() {
        let other = ColumnPos::new(u_id.column.x + 200 + i as i32, u_id.column.z);
        full_arena.sim.plant_removals.remove(PlantId::new(other, 0), Pool::FellingPool).expect("fill felling pool");
    }
    let u_player = full_arena
        .sim
        .actors
        .spawn(Actor::new(player_kind, ActorState { position: u_pos, grounded: true, ..ActorState::default() }))
        .expect("spawn u_player");
    full_arena.sim.clients[0].seat = super::Seat::Occupied;
    full_arena.sim.clients[0].actor = Some(u_player);
    // Pre-damage to one blow short of felling.
    let pre = u_kind.toughness.durability.saturating_sub(strength).max(u_kind.toughness.threshold + 1);
    let _ = full_arena.sim.plant_damage.as_mut().expect("plant_damage").hit(
        u_id,
        pre,
        Some(u_kind.toughness),
        full_arena.sim.ran,
    );
    let before_taken = full_arena.sim.plant_damage.as_ref().expect("plant_damage").taken(u_id, full_arena.sim.ran);
    assert!(before_taken > 0);
    full_arena.tick += 1;
    let _ = full_arena.sim.clients[0].pilot.receive(
        Input {
            seq: 1,
            placement: 0,
            tick: full_arena.tick,
            input: MoveInput::neutral(),
            build: Some(Build::StrikePlant { plant: u_id, look: u_look }),
            mode: None,
            hand: None,
        },
        full_arena.tick,
        full_arena.shared.options.content.players.input_lead_ticks,
    );
    run_tick_sync(&mut full_arena);
    assert_eq!(
        drain_builds(&full_arena.shared.lanes[0]),
        vec![BuildOutcome::Unstored { seq: 1 }],
        "full FellingPool must return BuildOutcome::Unstored"
    );
    assert_eq!(full_arena.sim.plant_removals.mask(u_id.column), 0, "Unstored leaves plant standing");
    assert_eq!(
        full_arena.sim.plant_damage.as_ref().expect("plant_damage").taken(u_id, full_arena.sim.ran),
        before_taken,
        "Unstored preserves accumulated plant damage"
    );

    // Part C: evicting past `world.bash.damaged_blocks` damaged plants in `plant_damage` never evicts `bashing.damage`.
    let cap = arena.shared.options.content.world.bash.expect("world.bash").damaged_blocks as i32;
    let wall_vox = VoxelPos::new(10, 5, 10);
    let tough = mork_core::content::Toughness { threshold: 5, durability: 100 };
    let ran = arena.sim.ran;
    let _ = arena.sim.bashing.as_mut().expect("bashing").damage.hit(wall_vox, 20, Some(tough), ran);
    assert_eq!(arena.sim.bashing.as_ref().expect("bashing").damage.taken(wall_vox, ran), 20);
    let pd = arena.sim.plant_damage.as_mut().expect("plant_damage");
    for i in 0..=cap {
        let pid = PlantId::new(ColumnPos::new(1000 + i, 0), 0);
        let _ = pd.hit(pid, 10, Some(tough), ran);
    }
    assert_eq!(pd.taken(PlantId::new(ColumnPos::new(1000, 0), 0), ran), 0, "past-cap plant evicts oldest plant entry");
    assert_eq!(pd.taken(PlantId::new(ColumnPos::new(1000 + cap, 0), 0), ran), 10, "newest plant retained");
    assert_eq!(
        arena.sim.bashing.as_ref().expect("bashing").damage.taken(wall_vox, ran),
        20,
        "evicting plants past capacity must never evict bashing.damage"
    );
}

/// Regression (`looks-woods-4a-mends.md` #3): outside full residency, `remove_plant` must not drop
/// `grounded` via a bounding box; `note_plant` wakes far zombies so one beside a felled trunk on
/// whole earth stays grounded while one standing on a felled rock falls.
#[test]
fn far_zombie_beside_felled_trunk_stays_grounded_while_one_on_felled_rock_falls() {
    use crate::mobs::{Allowance, Tier};

    let opt = new_ground_options(32, 32);
    let mut arena = Arena::on(&opt, Block::allocate(&opt, &[], &[]));
    let rules = arena.sim.plants.as_deref().expect("plants rules").clone();
    let z_kind = zombie_kind();
    let hab = *arena.shared.options.habitus_table.of(z_kind).expect("zombie habitus");
    let reach = arena.sim.facet_reaches[usize::from(z_kind)].expect("zombie reach");
    let step_box = arena.sim.step_boxes[usize::from(z_kind)].expect("zombie step box");
    let z_r = (f64::from(hab.radius) * f64::from(facets::METRE)).ceil() as i64;

    // Settle a player at origin so residency holds chunks around `(0, 0, 0)` only.
    arena.centre = (8, 8);
    arena.floor_y = 3;
    let _player = arena.add_player(0, 0.0, 0.0);
    arena.settle();

    // Helper: run reduced `check_standing_faceted` on a far spot, from the squares of the server's own table.
    let far_check = |arena: &mut Arena, pos: MorkPosition| -> super::reduced::GroundCheck {
        let (low, high) = step_box.chunks(&pos);
        let pcols = step_box.plant_columns(&pos);
        let st = ActorState { position: pos, grounded: true, ..ActorState::default() };
        let faceted = arena.sim.reduced.faceted_mut().expect("faceted");
        let crate::sim::reduced::Prepared::Ready { view, .. } = faceted.prepare(
            low,
            high,
            pcols,
            &arena.sim.residency,
            &arena.sim.store,
            &arena.shared.options.blocks,
            arena.sim.plants.as_deref(),
            &arena.sim.plant_removals,
            false,
        ) else {
            panic!("the squares of the box are there")
        };
        super::reduced::check_standing_faceted(&mut arena.sim.facet_cells, &reach, &st, &view)
    };

    // 1. Find a far tree trunk outside full residency with a clear grounded spot right beside it
    //    (within `reach_r` of the trunk's removal loop, standing on intact earth).
    let mut beside_pos = MorkPosition::default();
    let (trunk_id, trunk) = find_plant(&mut arena, 24, |arena, id, plant| {
        if id.column.x.abs() < 6 && id.column.z.abs() < 6 {
            return false;
        }
        let kind = rules.kind(plant.kind);
        if !kind.tree || plant.steep > 96 {
            return false;
        }
        let c = plant.centre_units();
        let rp = i64::from(kind.radius_units());
        let base_y = plant.base_y_units(kind);
        let spot_x = c[0] + rp + z_r + 16_384; // clear of trunk, within reach_r (+1 voxel)
        let base_ground_u = plant.height * (i64::from(facets::VOXEL) / Q);
        for dy in [0_i64, 4_096, -4_096, 8_192, -8_192, 16_384, -16_384] {
            let y_u = base_ground_u + dy;
            if y_u < base_y - i64::from(facets::VOXEL) || y_u > plant.top_y_units(kind) + i64::from(facets::VOXEL) {
                continue;
            }
            let pos = pos_from_units(spot_x, y_u, c[1]);
            if arena.sim.residency.holds_around(ChunkPos::new(pos.chunk[0], pos.chunk[1], pos.chunk[2])) {
                continue;
            }
            if far_check(arena, pos) == super::reduced::GroundCheck::Clear {
                beside_pos = pos;
                return true;
            }
        }
        false
    });

    // 2. Find a far flat-top rock outside full residency tall enough that removing it leaves a
    //    zombie standing on its top airborne.
    let mut on_rock_pos = MorkPosition::default();
    let (rock_id, rock) = find_plant(&mut arena, 24, |arena, id, plant| {
        if id.column == trunk_id.column || (id.column.x.abs() < 6 && id.column.z.abs() < 6) {
            return false;
        }
        let kind = rules.kind(plant.kind);
        if !kind.flat_top() || kind.height_mm < 700 {
            return false;
        }
        let c = plant.centre_units();
        let pos = pos_from_units(c[0], plant.top_y_units(kind), c[1]);
        if arena.sim.residency.holds_around(ChunkPos::new(pos.chunk[0], pos.chunk[1], pos.chunk[2])) {
            return false;
        }
        if far_check(arena, pos) != super::reduced::GroundCheck::Clear {
            return false;
        }
        // Verify removing the rock would return `NoGround` for a zombie on its top.
        let mut test_rem = mork_core::world::plants::PlantRemovalStore::new(1, 1);
        if test_rem.remove(id, Pool::FellingPool).is_err() {
            return false;
        }
        let (low, high) = step_box.chunks(&pos);
        let pcols = step_box.plant_columns(&pos);
        let st = ActorState { position: pos, grounded: true, ..ActorState::default() };
        let faceted = arena.sim.reduced.faceted_mut().expect("faceted");
        let crate::sim::reduced::Prepared::Ready { view, .. } = faceted.prepare(
            low,
            high,
            pcols,
            &arena.sim.residency,
            &arena.sim.store,
            &arena.shared.options.blocks,
            arena.sim.plants.as_deref(),
            &test_rem,
            false,
        ) else {
            panic!("the squares of the box are there")
        };
        if super::reduced::check_standing_faceted(&mut arena.sim.facet_cells, &reach, &st, &view)
            == super::reduced::GroundCheck::NoGround
        {
            on_rock_pos = pos;
            true
        } else {
            false
        }
    });

    // Spawn both far zombies in `Tier::Standing` with bounded ways.
    let spawn_far = |arena: &mut Arena, pos: MorkPosition| -> ActorHandle {
        let st = ActorState { position: pos, grounded: true, ..ActorState::default() };
        let h = arena.sim.actors.spawn(Actor::new(z_kind, st)).expect("spawn far zombie");
        let mut mob = Mob::new(None, None, arena.shared.options.content.tick_hz, None, None, arena.sim.ran);
        mob.tier = Tier::Standing { ask_at: arena.sim.ran + 100, allowance: Allowance::Turn };
        arena.sim.mobs.insert(h, mob);
        let (_, way) = arena.sim.mobs.with_way(h).expect("mob");
        way.checked = true;
        way.bound(pos, hab.radius, hab.height, hab.step_height + mork_core::world::coords::VOXEL_METRES);
        h
    };
    let z_beside = spawn_far(&mut arena, beside_pos);
    let z_on_rock = spawn_far(&mut arena, on_rock_pos);

    // Fell both plants.
    arena.sim.remove_plant(trunk_id, trunk, Pool::FellingPool, &arena.shared).expect("fell far trunk");
    arena.sim.remove_plant(rock_id, rock, Pool::FellingPool, &arena.shared).expect("fell far rock");

    // Immediately after removal, the far zombie beside the trunk on whole earth must stay grounded.
    assert!(
        arena.sim.actors.get(z_beside).expect("z_beside").state.grounded,
        "far zombie beside felled trunk must stay grounded"
    );

    // Step ticks so `touch_reduced` wakes both and `serve_reduced` checks them.
    for _ in 0..8 {
        arena.step_tick();
    }
    let beside_actor = arena.sim.actors.get(z_beside).expect("z_beside");
    let beside_tier = arena.sim.mobs.get(z_beside).expect("z_beside mob").tier;
    assert!(beside_actor.state.grounded, "far zombie beside felled trunk stays grounded after reduced turn");
    assert!(matches!(beside_tier, Tier::Standing { .. }), "far zombie beside felled trunk stays Standing");

    let rock_actor = arena.sim.actors.get(z_on_rock).expect("z_on_rock");
    let rock_tier = arena.sim.mobs.get(z_on_rock).expect("z_on_rock mob").tier;
    assert!(
        !rock_actor.state.grounded
            || matches!(rock_tier, Tier::Falling(_))
            || rock_actor.state.position.offset[1] < on_rock_pos.offset[1] - 0.05,
        "far zombie on felled rock must wake and fall (grounded={}, tier={rock_tier:?}, y={:?} vs {:?})",
        rock_actor.state.grounded,
        rock_actor.state.position,
        on_rock_pos
    );
}

/// Nothing in play brings a mob to overlap a plant (below), save a restore that found no free place near one saved so.
/// Such a mob is never promoted to the full tier, so it strikes nothing: it stands until the plant is gone.
#[test]
fn a_zombie_overlapping_a_trunk_stands_until_the_trunk_is_gone() {
    let opt = bash_options(25, 0.2, 4, None);
    let col = ColumnPos::new(0, 0);
    let (probe, _) = flat_plant_arena(&opt, [6.5, 2.001, 4.25], &[]);
    let trunk_kind = pick_plant_kind(&probe, |k| k.tree && k.height_mm >= 4_000 && k.toughness.threshold < 25);
    drop(probe);

    let trunk_id = PlantId::new(col, 0);
    let (mut arena, player) =
        flat_plant_arena(&opt, [6.5, 2.001, 4.25], &[(trunk_id, synthetic_plant(4.25, 4.25, 2.0, trunk_kind))]);
    let z = spawn_zombie_hunting(&mut arena, [4.25, 2.001, 4.25], player);
    let start = state_of(&arena, z).position;

    for _ in 0..80 {
        arena.step_tick();
        assert!(matches!(tier(&arena, z), Tier::Standing { .. }), "not promoted: {:?}", tier(&arena, z));
        let struck = arena.sim.plant_damage.as_ref().expect("plant damage").taken(trunk_id, arena.sim.ran);
        assert_eq!(struck, 0, "strikes nothing");
    }
    assert_eq!(state_of(&arena, z).position, start, "stands where it is");

    let trunk = synthetic_plant(4.25, 4.25, 2.0, trunk_kind);
    arena.sim.remove_plant(trunk_id, trunk, Pool::FellingPool, &arena.shared).expect("felled by another");
    for _ in 0..80 {
        arena.step_tick();
    }
    let after = state_of(&arena, z).position;
    assert!(after.offset[0] > 4.5, "walks on towards the player once the trunk is gone ({after:?})");
}

/// How far a body of `radius` metres at `at` stands clear of the nearest of `plants`, each `(x, z, radius)`.
fn clear_of(at: &MorkPosition, radius: f64, plants: &[(f64, f64, f64)]) -> f64 {
    let here = MorkPosition::default().to(at);
    plants
        .iter()
        .map(|&(x, z, r)| (f64::from(here[0]) - x).hypot(f64::from(here[2]) - z) - r - radius)
        .fold(f64::MAX, f64::min)
}

/// Full steps, on the full tier's ground and on the reduced tier's view as a way is walked, never end where the
/// reduced tier's check says the mob is in a plant: not pressed against a trunk, a boulder or a pair of trunks with
/// less than a body's width between them, and not at the rim of a flat top. So a mob that leaves the full tier at a
/// plant comes back to it.
#[test]
fn no_full_step_ends_where_the_reduced_check_says_inside_a_plant() {
    let opt = new_ground_options(32, 32);
    let (probe, _) = flat_plant_arena(&opt, [1.0, 2.001, 1.0], &[]);
    let trunk = pick_plant_kind(&probe, |k| k.tree && k.height_mm >= 4_000);
    let boulder = pick_plant_kind(&probe, |k| !k.tree && k.radius_mm >= 1_000);
    let flat = pick_plant_kind(&probe, |k| k.flat_top() && k.radius_mm < 1_000);
    let rules = probe.sim.plants.as_deref().expect("rules");
    let radius_of = |kind: u8| f64::from(rules.kind(kind).radius_mm) / 1000.0;
    let height_of = |kind: u8| f64::from(rules.kind(kind).height_mm) / 1000.0;
    // Two trunks 0.5 m apart, a boulder, and a flat top, well apart from one another.
    let laid: [(f64, f64, u8); 4] =
        [(1.5, 1.5, trunk), (1.5 + 2.0 * radius_of(trunk) + 0.5, 1.5, trunk), (6.0, 6.25, boulder), (6.25, 1.75, flat)];
    let around: Vec<(f64, f64, f64)> = laid.iter().map(|&(x, z, k)| (x, z, radius_of(k))).collect();
    let top = 2.0 + height_of(flat);
    drop(probe);
    let plants: Vec<(PlantId, Plant)> = laid
        .iter()
        .enumerate()
        .map(|(cell, &(x, z, kind))| {
            (PlantId::new(ColumnPos::new(0, 0), u8::try_from(cell).unwrap()), synthetic_plant(x, z, 2.0, kind))
        })
        .collect();
    let (mut arena, _) = flat_plant_arena(&opt, [1.0, 2.001, 7.0], &plants);
    let kind = usize::from(zombie_kind());
    let reach = arena.sim.facet_reaches[kind].expect("reach");
    let step_box = arena.sim.step_boxes[kind].expect("box");
    let body = f64::from(reach.habitus().radius);

    let (mut touching, mut on_top) = (0, 0);
    for (which, &(x, z, r)) in around.iter().enumerate() {
        for turn in 0..16u8 {
            let angle = std::f64::consts::TAU * (f64::from(turn) + 0.3) / 16.0;
            // Over a flat top, from above its rim; else from a step short of the plant.
            let rim = laid[which].2 == flat && turn % 2 == 0;
            let (far, y) = if rim { (r + 0.5 * body, top + 0.01) } else { (r + body + 0.06, 2.01) };
            let at = [x + far * angle.cos(), y, z + far * angle.sin()];
            let mut state =
                ActorState { position: MorkPosition::at_metres(at).expect("in world"), ..ActorState::default() };
            if !rim && clear_of(&state.position, body, &around) <= 0.0 {
                continue;
            }
            // Towards a point beside the centre, so that it presses and slides round.
            let beside = 0.6 * r * if turn % 4 < 2 { 1.0 } else { -1.0 };
            let goal = [x - beside * angle.sin(), z + beside * angle.cos()];
            for tick in 0..24 {
                let here = MorkPosition::default().to(&state.position);
                let heading = (goal[0] - f64::from(here[0])).atan2(goal[1] - f64::from(here[2]));
                #[allow(clippy::cast_possible_truncation, reason = "an angle")]
                let yaw = crate::mobs::yaw_from_radians(heading as f32);
                let intent = MoveInput { forward: 127, yaw, ..MoveInput::default() };
                let (low, high) = step_box.chunks(&state.position);
                let columns = step_box.plant_columns(&state.position);
                let faceted = arena.sim.reduced.faceted_mut().expect("faceted");
                let super::reduced::Prepared::Ready { view, .. } = faceted.prepare(
                    low,
                    high,
                    columns,
                    &arena.sim.residency,
                    &arena.sim.store,
                    &arena.shared.options.blocks,
                    arena.sim.plants.as_deref(),
                    &arena.sim.plant_removals,
                    false,
                ) else {
                    panic!("the view is made")
                };
                let cells = &mut arena.sim.facet_cells;
                state = if turn % 2 == 0 {
                    let ground = FacetGround::new(
                        &arena.sim.residency,
                        &arena.sim.store,
                        arena.sim.plants.as_deref(),
                        &arena.sim.plant_removals,
                    );
                    facets::step_actor(cells, &reach, &state, intent, &ground).state
                } else {
                    facets::step_actor(cells, &reach, &state, intent, &view).state
                };
                let verdict = super::reduced::check_standing_faceted(cells, &reach, &state, &view);
                assert_ne!(
                    verdict,
                    super::reduced::GroundCheck::InBlock,
                    "plant {which} turn {turn} tick {tick}: {state:?}, clear by {} m",
                    clear_of(&state.position, body, &around)
                );
                touching += u32::from(clear_of(&state.position, body, &around) < 1e-3);
                on_top += u32::from(
                    rim && state.grounded && f64::from(MorkPosition::default().to(&state.position)[1]) > top - 0.05,
                );
            }
        }
    }
    assert!(touching > 200, "pressed against the plants ({touching} ticks)");
    assert!(on_top > 20, "stood on the flat top ({on_top} ticks)");
}

/// An unfolding herd refuses a spot in a plant, and one above a plant, which the drop would set the mob onto.
#[test]
fn a_mob_is_not_let_down_in_or_onto_a_plant() {
    let opt = new_ground_options(32, 32);
    let (probe, _) = flat_plant_arena(&opt, [1.0, 2.001, 1.0], &[]);
    let flat = pick_plant_kind(&probe, |k| k.flat_top() && k.height_mm <= 1_500);
    let height = f64::from(probe.sim.plants.as_deref().expect("rules").kind(flat).height_mm) / 1000.0;
    drop(probe);
    let plant = (PlantId::new(ColumnPos::new(0, 0), 0), synthetic_plant(4.25, 4.25, 2.0, flat));
    let (mut arena, _) = flat_plant_arena(&opt, [1.0, 2.001, 1.0], &[plant]);
    let kind = usize::from(zombie_kind());
    let reach = arena.sim.facet_reaches[kind].expect("reach");
    let step_box = arena.sim.step_boxes[kind].expect("box");

    let mut verdict = |at: [f64; 3]| {
        let state = ActorState { position: MorkPosition::at_metres(at).expect("in world"), ..ActorState::default() };
        let (low, high) = step_box.chunks(&state.position);
        let columns = step_box.plant_columns(&state.position);
        let faceted = arena.sim.reduced.faceted_mut().expect("faceted");
        let super::reduced::Prepared::Ready { view, .. } = faceted.prepare(
            low,
            high,
            columns,
            &arena.sim.residency,
            &arena.sim.store,
            &arena.shared.options.blocks,
            arena.sim.plants.as_deref(),
            &arena.sim.plant_removals,
            false,
        ) else {
            panic!("the view is made")
        };
        super::reduced::stand_faceted(&mut arena.sim.facet_cells, &reach, &state, step_box.below_m, &view).0
    };
    assert_eq!(verdict([4.25, 2.001, 4.25]), super::reduced::GroundCheck::InBlock, "in it");
    assert_eq!(verdict([4.25, 2.0 + height + 0.1, 4.25]), super::reduced::GroundCheck::InBlock, "over it");
    assert_eq!(verdict([1.5, 2.1, 4.25]), super::reduced::GroundCheck::Clear, "beside it, on the floor");
}

/// Regression (`looks-woods-4c-mends.md` #1): a boulder beside a wall's end with a 0.55 m gap and
/// the player straight behind it stops the hunter at > 60 deg from its way (`dot > 0`). Without
/// the forward fallback in `bash_target`, the hunter stands `Blocked` forever and never strikes.
#[test]
fn boulder_beside_wall_end_with_narrow_gap_is_bashed() {
    let opt = bash_options(20, 0.2, 4, None);
    let brick = ng_block("mork.building-blocks:brick");
    let col = ColumnPos::new(0, 0);
    let (probe, _) = flat_plant_arena(&opt, [4.36, 2.001, 6.8], &[]);
    let boulder_kind = pick_plant_kind(&probe, |k| {
        !k.tree && k.radius_mm >= 1_400 && k.height_mm >= 1_500 && k.toughness.threshold < 20
    });
    let radius_m = f64::from(probe.sim.plants.as_deref().expect("rules").kind(boulder_kind).radius_mm) / 1000.0;
    drop(probe);

    // Wall ends at x = 4.0 m (vx = 4..=7, vz = 6..=9). Boulder left edge at 4.55 m leaves a 0.55 m gap.
    let boulder_id = PlantId::new(col, 0);
    let mut boulder = synthetic_plant(4.0 + 0.55 + radius_m, 4.25, 2.0, boulder_kind);
    boulder.large = true;
    let (mut arena, player) = flat_plant_arena(&opt, [4.36, 2.001, 6.8], &[(boulder_id, boulder)]);
    let mut wall_voxels = Vec::new();
    for vx in 4..=7 {
        for vz in 6..=9 {
            for dy in 4..=8 {
                let at = VoxelPos::new(vx, dy, vz);
                arena.sim.edit(at, brick, &arena.shared).expect("brick").expect("laid");
                wall_voxels.push(at);
            }
        }
    }
    let _z = spawn_zombie_hunting(&mut arena, [4.36, 2.001, 2.0], player);

    let mut broken = false;
    for _ in 0..300 {
        arena.step_tick();
        if (arena.sim.plant_removals.mask(col) & (1 << boulder_id.cell)) != 0 {
            broken = true;
            break;
        }
    }
    assert!(broken, "hunter pinned by boulder beside wall end (0.55 m gap, > 60 deg) must strike and break it");
    for at in wall_voxels {
        assert_eq!(arena.sim.residency.voxel(at).map(Voxel::block), Some(brick), "wall brick {at:?} stays intact");
    }
}

/// Regression (`looks-woods-4c-mends.md` #2):
/// - A stuck pack at a wall with no plant within probe reach makes zero `plant_ahead_toward_place`
///   probes (even with distant plants in the same and adjacent columns).
/// - When a plant IS within probe reach, `hunter_state` and `bash` share a single evaluation per tick.
#[test]
fn pack_at_wall_with_no_plant_near_makes_zero_plant_ahead_probes_and_shared_probe_runs_once() {
    let opt = bash_options(20, 0.2, 4, None);
    let brick = ng_block("mork.building-blocks:brick");
    let col0 = ColumnPos::new(0, 0);
    let col1 = ColumnPos::new(1, 0);
    let (probe, _) = flat_plant_arena(&opt, [6.5, 2.001, 4.25], &[]);
    let trunk_kind = pick_plant_kind(&probe, |k| k.tree && k.height_mm >= 4_000 && k.toughness.threshold < 20);
    drop(probe);

    // Part A: distant trunks (> 3 m from the pack) in the same column and next column; pack stuck at brick wall.
    let distant_same_col = (PlantId::new(col0, 0), synthetic_plant(0.8, 0.8, 2.0, trunk_kind));
    let distant_next_col = (PlantId::new(col1, 0), synthetic_plant(10.5, 4.25, 2.0, trunk_kind));
    let (mut arena, player) = flat_plant_arena(&opt, [6.5, 2.001, 4.25], &[distant_same_col, distant_next_col]);
    for dz in 2..=14 {
        for dy in 4..=8 {
            arena.sim.edit(VoxelPos::new(10, dy, dz), brick, &arena.shared).expect("brick").expect("laid");
        }
    }
    let starts = [
        [4.35, 2.001, 3.65],
        [4.35, 2.001, 4.05],
        [4.35, 2.001, 4.45],
        [4.35, 2.001, 4.85],
        [3.65, 2.001, 3.65],
        [3.65, 2.001, 4.05],
        [3.65, 2.001, 4.45],
        [3.65, 2.001, 4.85],
    ];
    for pos in starts {
        spawn_zombie_hunting(&mut arena, pos, player);
    }
    super::states::reset_plant_ahead_probes();
    for _ in 0..80 {
        arena.step_tick();
    }
    assert!(
        arena.stats().mob_states.of(MobState::StuckUnobstructed) > 0,
        "rear ranks must reach stuck-without-ahead path"
    );
    assert_eq!(
        super::states::plant_ahead_probes(),
        0,
        "pack at wall with no plant within probe reach must run zero plant-ahead probes"
    );

    // Part B: with a trunk right ahead and no direct contact (`blocked_plant: None`, moving slightly so
    // `ahead` is false), `hunter_state` and `bash` share one probe rather than running it twice.
    let near_trunk = PlantId::new(col0, 0);
    let (mut one, p2) =
        flat_plant_arena(&opt, [6.8, 2.001, 4.25], &[(near_trunk, synthetic_plant(4.6, 4.25, 2.0, trunk_kind))]);
    let z = spawn_zombie_hunting(&mut one, [3.65, 2.001, 4.25], p2);
    let z_kind = zombie_kind();
    let habitus = *one.shared.options.habitus_table.of(z_kind).expect("zombie habitus");
    let hunt = one.shared.options.hunt_table.of(z_kind).expect("zombie hunt");
    let after = ActorState {
        position: MorkPosition { chunk: [0, 0, 0], offset: [3.65, 2.001, 4.25] },
        velocity: [0.1, 0.0, 0.0],
        grounded: true,
        ..ActorState::default()
    };
    let stepped = super::states::Stepped {
        habitus: &habitus,
        hunt,
        tried: [3.0, 0.0, 0.0],
        after,
        short: [false; 3],
        intent: MoveInput { forward: 127, yaw: 16384, ..MoveInput::default() },
        place: MorkPosition { chunk: [0, 0, 0], offset: [6.8, 2.001, 4.25] },
        in_sight: true,
        reset_sample: false,
        held: false,
        blocked_plant: None,
    };
    // Seed the stuck sample, then advance past `stuck_s`.
    let _ = one.sim.hunter_state(z, &stepped, one.shared.options.content.tick_hz);
    one.sim.ran += duration_ticks(hunt.stuck_s, one.shared.options.content.tick_hz) + 1;
    one.tick = one.sim.ran;

    super::states::reset_plant_ahead_probes();
    let (mob_state, plant_ahead) = one.sim.hunter_state(z, &stepped, one.shared.options.content.tick_hz);
    assert_eq!(mob_state, MobState::Blocked);
    assert_eq!(plant_ahead.plant_ahead, super::states::PlantAhead::Known(Some(near_trunk)));
    one.sim.bash(&one.shared, z, z_kind, &stepped, mob_state, plant_ahead, one.tick);
    assert_eq!(
        super::states::plant_ahead_probes(),
        1,
        "hunter_state and bash must share one plant_ahead probe per tick"
    );
    assert!(one.sim.actors.get(z).expect("z").last_deed.is_some(), "bash started a swing from the shared probe");
}

/// Regression (`looks-woods-4c-mends.md` #3): `PlantDamage` capacity and decay come from
/// `world.bash` (`damaged_blocks`, `damage_lasts_s`) and player unarmed strikes read `player.strike`
/// (`strength`, `interval_s`) from content rather than hardcoded constants.
#[test]
fn plant_damage_and_player_strike_read_their_limits_from_content() {
    let mut opt = new_ground_options(32, 32);
    let bash = opt.content.world.bash.as_mut().expect("new-ground declares world.bash");
    bash.damaged_blocks = 2;
    bash.damage_lasts_s = 1;
    opt.player_strike = Some(StrikeContent { strength: 20, interval_s: 0.2, after_break_s: 0.5 });

    let col = ColumnPos::new(0, 0);
    let (probe, _) = flat_plant_arena(&opt, [3.0, 2.001, 4.25], &[]);
    let trunk_kind = pick_plant_kind(&probe, |k| k.tree && k.toughness.threshold < 20 && k.toughness.durability >= 60);
    drop(probe);

    let p0 = PlantId::new(col, 0);
    let p1 = PlantId::new(col, 1);
    let p2 = PlantId::new(col, 2);
    let (mut arena, _player) =
        flat_plant_arena(&opt, [3.0, 2.001, 4.25], &[(p0, synthetic_plant(4.5, 4.25, 2.0, trunk_kind))]);
    let tick_hz = u64::from(arena.shared.options.content.tick_hz);

    // 1. Capacity comes from `world.bash.damaged_blocks` (2), and decay from `damage_lasts_s` (1 s).
    let tough = mork_core::content::Toughness { threshold: 5, durability: 100 };
    let ran = arena.sim.ran;
    let pd = arena.sim.plant_damage.as_mut().expect("plant_damage");
    let _ = pd.hit(p1, 10, Some(tough), ran);
    let _ = pd.hit(p2, 10, Some(tough), ran);
    let p3 = PlantId::new(col, 3);
    let _ = pd.hit(p3, 10, Some(tough), ran);
    assert_eq!(pd.taken(p1, ran), 0, "3rd damaged plant evicts 1st at damaged_blocks=2");
    assert_eq!(pd.taken(p2, ran), 10);
    assert_eq!(pd.taken(p3, ran), 10);
    assert_eq!(pd.taken(p3, ran + tick_hz - 1), 10, "still damaged 1 tick before damage_lasts_s");
    assert_eq!(pd.taken(p3, ran + tick_hz), 0, "decays at world.bash.damage_lasts_s * tick_hz");

    // 2. Player strike deals `player_strike.strength` (20) and obeys `player_strike.interval_s` (0.2 s).
    let look = Look::along([1.0, 0.0, 0.0]).expect("aim +X at trunk");
    let placement = arena.sim.clients[0].pilot.placement();
    let mut seq = 0u32;
    let mut send_strike = |arena: &mut Arena, advance: u64| -> (u32, Vec<BuildOutcome>) {
        for _ in 1..advance {
            arena.tick += 1;
            run_tick_sync(arena);
            let _ = drain_builds(&arena.shared.lanes[0]);
        }
        seq += 1;
        arena.tick += 1;
        let input = Input {
            seq,
            placement,
            tick: arena.tick,
            input: MoveInput::neutral(),
            build: Some(Build::StrikePlant { plant: p0, look }),
            mode: None,
            hand: None,
        };
        let _ = arena.sim.clients[0].pilot.receive(
            input,
            arena.tick,
            arena.shared.options.content.players.input_lead_ticks,
        );
        run_tick_sync(arena);
        (seq, drain_builds(&arena.shared.lanes[0]))
    };

    let (_, out1) = send_strike(&mut arena, 1);
    assert!(matches!(out1.as_slice(), [BuildOutcome::Struck { .. }]), "first strike lands: {out1:?}");
    assert_eq!(
        arena.sim.plant_damage.as_ref().expect("plant_damage").taken(p0, arena.sim.ran),
        20,
        "damage matches content strike.strength=20"
    );
    let cooldown = duration_ticks(0.2, arena.shared.options.content.tick_hz);
    let (early_seq, early) = send_strike(&mut arena, cooldown - 1);
    assert_eq!(
        early,
        vec![BuildOutcome::Denied { seq: early_seq, reason: Denied::Taken }],
        "blocked before strike.interval_s"
    );
    let (on_time_seq, on_time) = send_strike(&mut arena, 1);
    assert!(
        on_time.iter().any(|o| matches!(o, BuildOutcome::Struck { seq, .. } if *seq == on_time_seq)),
        "lands at strike.interval_s: {on_time:?}"
    );
    assert_eq!(arena.sim.plant_damage.as_ref().expect("plant_damage").taken(p0, arena.sim.ran), 40);

    // 3. Without `player_strike`, a player's `StrikePlant` is refused cleanly.
    let mut no_strike = opt.clone();
    no_strike.player_strike = None;
    let (mut disabled, _dp) =
        flat_plant_arena(&no_strike, [3.0, 2.001, 4.25], &[(p0, synthetic_plant(4.5, 4.25, 2.0, trunk_kind))]);
    let d_placement = disabled.sim.clients[0].pilot.placement();
    disabled.tick += 1;
    let _ = disabled.sim.clients[0].pilot.receive(
        Input {
            seq: 1,
            placement: d_placement,
            tick: disabled.tick,
            input: MoveInput::neutral(),
            build: Some(Build::StrikePlant { plant: p0, look }),
            mode: None,
            hand: None,
        },
        disabled.tick,
        disabled.shared.options.content.players.input_lead_ticks,
    );
    run_tick_sync(&mut disabled);
    assert_eq!(
        drain_builds(&disabled.shared.lanes[0]),
        vec![BuildOutcome::Denied { seq: 1, reason: Denied::Empty }],
        "without player_strike in content, StrikePlant is denied"
    );
}

/// Regression (`looks-woods-4c-mends.md` #4): `in_line` delegates to `in_line_with_distance` and
/// `in_line_plant` delegates to `in_line_plant_hit`, so state classification and bash targeting
/// always agree on clear, plant-hit, and wall-hit lines.
#[test]
fn in_line_and_in_line_plant_agree_with_distance_queries() {
    let opt = bash_options(20, 0.2, 4, None);
    let brick = ng_block("mork.building-blocks:brick");
    let col = ColumnPos::new(0, 0);
    let (probe, _) = flat_plant_arena(&opt, [3.2, 2.001, 4.25], &[]);
    let trunk_kind = pick_plant_kind(&probe, |k| k.tree && k.height_mm >= 4_000);
    drop(probe);

    let trunk_id = PlantId::new(col, 0);
    let (mut arena, _) =
        flat_plant_arena(&opt, [3.2, 2.001, 4.25], &[(trunk_id, synthetic_plant(4.5, 4.25, 2.0, trunk_kind))]);
    let wall = VoxelPos::new(12, 5, 8);
    arena.sim.edit(wall, brick, &arena.shared).expect("brick").expect("laid");

    let habitus = arena.shared.options.habitus_table.of(zombie_kind()).expect("habitus");
    let actor = ActorState {
        position: MorkPosition { chunk: [0, 0, 0], offset: [3.2, 2.001, 4.25] },
        grounded: true,
        ..ActorState::default()
    };
    let fg = FacetGround::new(
        &arena.sim.residency,
        &arena.sim.store,
        arena.sim.plants.as_deref(),
        &arena.sim.plant_removals,
    );

    let clear_to = MorkPosition { chunk: [0, 0, 0], offset: [3.8, 2.001, 4.25] };
    assert_eq!(super::states::in_line(habitus, &actor, &clear_to, &arena.sim.residency, true), None);
    assert_eq!(
        super::states::in_line(habitus, &actor, &clear_to, &arena.sim.residency, true),
        super::states::in_line_with_distance(habitus, &actor, &clear_to, &arena.sim.residency, true).map(|(v, _)| v)
    );
    assert!(!super::states::in_line_plant(habitus, &actor, &clear_to, &fg));
    assert_eq!(
        super::states::in_line_plant(habitus, &actor, &clear_to, &fg),
        super::states::in_line_plant_hit(habitus, &actor, &clear_to, &fg).is_some()
    );

    let plant_to = MorkPosition { chunk: [0, 0, 0], offset: [5.5, 2.001, 4.25] };
    assert_eq!(
        super::states::in_line(habitus, &actor, &plant_to, &arena.sim.residency, true),
        super::states::in_line_with_distance(habitus, &actor, &plant_to, &arena.sim.residency, true).map(|(v, _)| v)
    );
    assert_eq!(super::states::in_line_plant_hit(habitus, &actor, &plant_to, &fg).map(|(id, _)| id), Some(trunk_id));
    assert_eq!(
        super::states::in_line_plant(habitus, &actor, &plant_to, &fg),
        super::states::in_line_plant_hit(habitus, &actor, &plant_to, &fg).is_some()
    );

    let wall_to = MorkPosition { chunk: [0, 0, 0], offset: [7.0, 2.001, 4.25] };
    assert_eq!(super::states::in_line(habitus, &actor, &wall_to, &arena.sim.residency, true), Some(wall));
    assert_eq!(
        super::states::in_line(habitus, &actor, &wall_to, &arena.sim.residency, true),
        super::states::in_line_with_distance(habitus, &actor, &wall_to, &arena.sim.residency, true).map(|(v, _)| v)
    );
    assert_eq!(
        super::states::in_line_plant(habitus, &actor, &wall_to, &fg),
        super::states::in_line_plant_hit(habitus, &actor, &wall_to, &fg).is_some()
    );
}

/// Regression (`looks-woods-strike-mends.md` #1): striking a valid plant column 1 km away is
/// rejected with `Denied::OutOfReach` before `plant_column` lookup so no map square is queued.
#[test]
fn distant_player_plant_strike_is_out_of_reach() {
    let opt = new_ground_options(32, 32);
    let mut arena = Arena::on(&opt, Block::allocate(&opt, &[], &[]));
    arena.warm_origin();
    let player_kind = arena.shared.options.habitus_table.player_kind();
    load_real_chunks(&mut arena, ChunkPos::new(0, 2, 0), 1);

    let stand_pos = MorkPosition { chunk: [0, 2, 0], offset: [4.0, 4.0, 4.0] };
    let player = arena
        .sim
        .actors
        .spawn(Actor::new(player_kind, ActorState { position: stand_pos, grounded: true, ..ActorState::default() }))
        .expect("spawn player");
    arena.sim.clients[0].seat = super::Seat::Occupied;
    arena.sim.clients[0].actor = Some(player);

    // Run one neutral tick and drain any local loads / map-square requests before testing the distant strike.
    arena.tick += 1;
    run_tick_sync(&mut arena);
    arena.sim.actors.get_mut(player).expect("player").state =
        ActorState { position: stand_pos, grounded: true, ..ActorState::default() };
    let _ = drain_builds(&arena.shared.lanes[0]);
    let distant_col = ColumnPos::new(300, 0); // 300 * 8 m = 2.4 km away (outside square (0, 0), 2048 voxels wide)
    assert!(distant_col.in_chunk_world(), "2.4 km column is a valid in-world column");
    assert_ne!(
        square_of(distant_col.key()),
        square_of(ChunkPos::new(0, 0, 0)),
        "distant column lies in a different map square"
    );
    let look = Look::along([1.0, 0.0, 0.0]).expect("aim +X");
    arena.tick += 1;
    let _ = arena.sim.clients[0].pilot.receive(
        Input {
            seq: 1,
            placement: 0,
            tick: arena.tick,
            input: MoveInput::neutral(),
            build: Some(Build::StrikePlant { plant: PlantId::new(distant_col, 0), look }),
            mode: None,
            hand: None,
        },
        arena.tick,
        arena.shared.options.content.players.input_lead_ticks,
    );
    arena.sim.run_tick(&arena.shared, arena.tick);

    assert_eq!(
        drain_builds(&arena.shared.lanes[0]),
        vec![BuildOutcome::Denied { seq: 1, reason: Denied::OutOfReach }],
        "distant plant strike must be refused as OutOfReach before column lookup"
    );
}

/// Regression (`looks-woods-strike-mends.md` #2): when `FellingPool` has no room for a plant's
/// column (either already full or filled by an earlier plant queued on the same tick), lethal
/// plant hits neither take `breaks_per_tick` slots nor erase accumulated plant damage, so later
/// wall breaks on the same tick still break their wall and `bash_breaks_refused` counts each one.
#[test]
fn full_felling_pool_plant_hits_do_not_starve_wall_breaks() {
    let opt = bash_options(500, 0.2, 2, None);
    let wood = ng_block("mork.building-blocks:wood");
    let col_a = ColumnPos::new(0, 0);
    let col_b = ColumnPos::new(1, 0);
    let col_c = ColumnPos::new(0, 1);

    let (probe, _) = flat_plant_arena(&opt, [6.5, 2.001, 4.25], &[]);
    let trunk_kind = pick_plant_kind(&probe, |k| k.tree && k.toughness.threshold < 500 && k.toughness.durability >= 40);
    let trunk_tough = probe.sim.plants.as_deref().expect("rules").kind(trunk_kind).toughness;
    drop(probe);

    let p_a = PlantId::new(col_a, 0);
    let p_b = PlantId::new(col_b, 0);
    let p_c = PlantId::new(col_c, 0);
    let (mut arena, player) = flat_plant_arena(
        &opt,
        [6.5, 2.001, 4.25],
        &[
            (p_a, synthetic_plant(4.5, 4.25, 2.0, trunk_kind)),
            (p_b, synthetic_plant(10.5, 4.25, 2.0, trunk_kind)),
            (p_c, synthetic_plant(4.5, 10.25, 2.0, trunk_kind)),
        ],
    );
    let wall_1 = VoxelPos::new(10, 4, 8);
    let wall_2 = VoxelPos::new(10, 5, 8);
    arena.sim.edit(wall_1, wood, &arena.shared).expect("wall_1").expect("laid");
    arena.sim.edit(wall_2, wood, &arena.shared).expect("wall_2").expect("laid");

    let z1 = spawn_zombie_hunting(&mut arena, [3.0, 2.001, 4.25], player);
    let z2 = spawn_zombie_hunting(&mut arena, [9.0, 2.001, 4.25], player);
    let z3 = spawn_zombie_hunting(&mut arena, [3.0, 2.001, 9.0], player);

    let cap = arena.sim.plant_removals.fell_cap();
    assert!(cap >= 1, "FellingPool has at least one slot");
    for i in 0..(cap - 1) {
        let other = ColumnPos::new(50 + i as i32, 50);
        arena.sim.plant_removals.remove(PlantId::new(other, 0), Pool::FellingPool).expect("fill pool");
    }
    assert_eq!(arena.sim.plant_removals.fell_used(), cap - 1, "one FellingPool slot left");

    // Tick 1 (1 slot left, breaks_per_tick = 2): p_a takes the last pool slot, p_b (untracked
    // second column) is refused without consuming a tick slot, so wall_1 still breaks.
    let refused_0 = arena.stats().bash_breaks_refused;
    assert!(arena.sim.hit(&arena.shared, z1, BashTarget::Plant(p_a), 500), "p_a takes last felling slot");
    assert!(arena.sim.hit(&arena.shared, z2, BashTarget::Plant(p_b), 500), "p_b refused cleanly");
    assert_eq!(arena.sim.bashing.as_ref().expect("bashing").due.len(), 1, "p_b did not take a breaks_per_tick slot");
    assert_eq!(arena.stats().bash_breaks_refused, refused_0 + 1);
    assert!(arena.sim.hit(&arena.shared, z3, BashTarget::Block(wall_1), 500), "wall_1 takes 2nd tick slot");
    assert_eq!(arena.sim.bashing.as_ref().expect("bashing").due.len(), 2);
    arena.sim.break_due(&arena.shared);
    assert_ne!(arena.sim.plant_removals.mask(col_a) & (1 << p_a.cell), 0, "p_a felled into last slot");
    assert_eq!(arena.sim.plant_removals.mask(col_b), 0, "p_b stays standing");
    assert_eq!(arena.sim.store.voxel(wall_1).block(), AIR, "wall_1 broke");
    assert_eq!(arena.sim.plant_removals.fell_used(), cap, "FellingPool is now full");

    // Tick 2 (pool completely full, breaks_per_tick = 2): pre-damage p_b, then 2 hunters deliver
    // lethal blows to p_b and p_c while a 3rd hits wall_2; wall_2 still breaks and p_b keeps its
    // accumulated damage.
    let non_lethal = trunk_tough.threshold + 1;
    assert!(non_lethal < trunk_tough.durability);
    assert!(arena.sim.hit(&arena.shared, z1, BashTarget::Plant(p_b), non_lethal), "non-lethal damage lands");
    assert_eq!(arena.sim.plant_damage.as_ref().expect("plant_damage").taken(p_b, arena.sim.ran), non_lethal);

    let refused_1 = arena.stats().bash_breaks_refused;
    assert!(arena.sim.hit(&arena.shared, z1, BashTarget::Plant(p_b), 500), "full-pool lethal hit returns true");
    assert!(arena.sim.hit(&arena.shared, z2, BashTarget::Plant(p_c), 500), "second full-pool hit returns true");
    assert_eq!(arena.sim.bashing.as_ref().expect("bashing").due.len(), 0, "full-pool hits consume zero tick slots");
    assert_eq!(arena.stats().bash_breaks_refused, refused_1 + 2, "each refused felling hit counted");
    assert_eq!(
        arena.sim.plant_damage.as_ref().expect("plant_damage").taken(p_b, arena.sim.ran),
        non_lethal,
        "refused felling blow preserves accumulated plant damage"
    );
    assert!(arena.sim.hit(&arena.shared, z3, BashTarget::Block(wall_2), 500), "wall_2 is not starved");
    arena.sim.break_due(&arena.shared);
    assert_eq!(arena.sim.store.voxel(wall_2).block(), AIR, "wall_2 broke on the same tick");
    assert_eq!(arena.sim.plant_removals.mask(col_b), 0, "p_b stays standing");
    assert_eq!(arena.sim.plant_removals.mask(col_c), 0, "p_c stays standing");
    assert_eq!(
        arena.sim.plant_damage.as_ref().expect("plant_damage").taken(p_b, arena.sim.ran),
        non_lethal,
        "p_b damage remains intact after break_due"
    );
}

/// Regression (`looks-woods-strike-mends.md` #3): a hopeless brick wall (`strength <= threshold`)
/// beside a breakable boulder (`strength > threshold`) must not block the forward plant fallbacks
/// in `bash_target` when the remembered place is shifted toward the wall so the wall's `-X` side
/// counts as stopped.
#[test]
fn boulder_beside_hopeless_wall_end_with_shifted_target_is_bashed() {
    let opt = bash_options(11, 0.1, 4, None);
    let brick = ng_block("mork.building-blocks:brick");
    let col = ColumnPos::new(0, 0);
    let (probe, _) = flat_plant_arena(&opt, [3.65, 2.001, 6.8], &[]);
    let z_hab = *probe.shared.options.habitus_table.of(zombie_kind()).expect("zombie habitus");
    let boulder_kind = pick_plant_kind(&probe, |k| {
        !k.tree && k.radius_mm >= 1_400 && k.height_mm >= 1_500 && k.toughness.threshold < 11
    });
    let radius_m = f64::from(probe.sim.plants.as_deref().expect("rules").kind(boulder_kind).radius_mm) / 1000.0;
    drop(probe);

    // Brick wall ends at x = 4.0 m (vx = 4..=7, vz = 6..=9); boulder left edge at 4.55 m leaves a
    // 0.55 m gap. With strength = 11, brick (threshold 12) is hopeless while boulder (threshold 10)
    // is breakable. Shifting the player to x = 3.65 puts `-X` (brick) past `arrive_m` while the
    // boulder sits at ~79 deg from `toward` (rejected by 60 deg check, found by forward fallback).
    let boulder_id = PlantId::new(col, 0);
    let mut boulder = synthetic_plant(4.0 + 0.55 + radius_m, 4.25, 2.0, boulder_kind);
    boulder.large = true;
    let (mut arena, player) = flat_plant_arena(&opt, [3.65, 2.001, 6.8], &[(boulder_id, boulder)]);
    let mut wall_voxels = Vec::new();
    for vx in 4..=7 {
        for vz in 6..=9 {
            for dy in 4..=8 {
                let at = VoxelPos::new(vx, dy, vz);
                arena.sim.edit(at, brick, &arena.shared).expect("brick").expect("laid");
                wall_voxels.push(at);
            }
        }
    }
    let z = spawn_zombie_hunting(&mut arena, [4.40, 2.001, 3.10], player);
    {
        let z_pos = arena.sim.actors.get(z).expect("z").state.position;
        let fg = FacetGround::new(
            &arena.sim.residency,
            &arena.sim.store,
            arena.sim.plants.as_deref(),
            &arena.sim.plant_removals,
        );
        assert!(
            !facets::overlaps_solid(&mut arena.sim.facet_cells, &z_hab, &z_pos, &fg),
            "hunter starts clear of both brick wall and boulder"
        );
    }

    let mut broken = false;
    for _ in 0..500 {
        arena.step_tick();
        if (arena.sim.plant_removals.mask(col) & (1 << boulder_id.cell)) != 0 {
            broken = true;
            break;
        }
    }
    assert!(broken, "hunter wedged between hopeless brick wall and breakable boulder must hit and break the boulder");
    for at in wall_voxels {
        assert_eq!(arena.sim.residency.voxel(at).map(Voxel::block), Some(brick), "hopeless brick {at:?} stays intact");
    }
}

/// The plant words of the `Cracks` waiting for the client of `lane`.
fn drain_plant_words(lane: &Lane) -> Vec<PlantWord> {
    let mut words = Vec::new();
    while let Some(datagram) = lane.outbox.pop() {
        if let Some((_, _, cracks)) = cracks_in(datagram.as_slice()) {
            words.extend(cracks.filter_map(|word| match word {
                DamageWord::Plant(word) => Some(word),
                DamageWord::Block(_) => None,
            }));
        }
    }
    words
}

#[test]
fn everyone_is_told_the_stage_and_side_of_a_struck_trunk_and_so_is_who_joins_after_the_blow() {
    let opt = bash_options(25, 0.2, 4, None);
    let (probe, _) = flat_plant_arena(&opt, [6.5, 2.001, 4.25], &[]);
    let trunk = pick_plant_kind(&probe, |k| k.tree && k.toughness.durability > 25 && k.toughness.threshold < 25);
    drop(probe);
    let id = PlantId::new(ColumnPos::new(0, 0), 1);
    let (mut arena, player) =
        flat_plant_arena(&opt, [6.5, 2.001, 4.25], &[(id, synthetic_plant(4.5, 4.25, 2.0, trunk))]);
    arena.sim.clients[0].follow_column(id.column).expect("room to follow");
    // The hunter stands west of the trunk, between which and the player it is.
    let hunter = spawn_zombie_hunting(&mut arena, [3.1, 2.001, 4.25], player);
    let struck = |arena: &Arena| {
        let damage = arena.sim.plant_damage.as_ref().expect("plants take damage");
        damage.stage(id, arena.sim.ran).zip(damage.side(id, arena.sim.ran))
    };
    let shown = (0..240).find_map(|_| {
        arena.step_tick();
        struck(&arena)
    });
    let (stage, side) = shown.expect("the hunter strikes what is in its way");
    assert_eq!(side, PLANT_SIDES / 2, "from the west");
    arena.sim.despawn_mob(hunter).expect("a mob");
    let word = PlantWord { plant: id, stage, side };

    let told = |arena: &mut Arena, seat: usize| {
        (0..32).any(|_| {
            arena.tick += 1;
            run_tick_sync(arena);
            drain_plant_words(&arena.shared.lanes[seat]).contains(&word)
        })
    };
    assert!(told(&mut arena, 0), "the client whose player struck nothing");
    // Long after the blow.
    arena.add_player(1, 0.0, 0.0);
    arena.sim.clients[1].follow_column(id.column).expect("room to follow");
    assert!(told(&mut arena, 1), "and one that joined since");
    arena.sim.clients[1].unfollow_column(id.column);
    drain_plant_words(&arena.shared.lanes[1]);
    assert!(!told(&mut arena, 1), "but no longer once it lets the column go");
}

/// The owner's rule (D-W534LTJ5CJ2BDDWG): an ordinary zombie breaks no boulder, and trees and small rocks
/// as before, while a player's bare hands break them all.
#[test]
fn an_ordinary_zombie_harms_every_plant_but_the_large_rocks_and_a_player_harms_all() {
    let (shared, config, ramp_cap) = new_ground_shared();
    let opt = crate::block::options_of(shared, config, *ramp_cap);
    let zombie = &shared.actors().kinds["mork.bestiary:zombie_1"];
    let zombie = zombie.bash.as_ref().expect("a zombie bashes").strength;
    let player = opt.player_strike.expect("a player strikes").strength;
    let block = Block::allocate(&new_ground_options(1, 1), &[], &[]);
    let rules = block.sim.plants.as_deref().expect("new-ground has plants");
    let (mut large, mut others) = (0, 0);
    for kind in &rules.kinds {
        let threshold = kind.toughness.threshold;
        assert!(player > threshold, "{kind:?} withstands a player");
        // What is not cut down to the radius of a trunk is a large rock.
        if !kind.tree && kind.radius_mm > mork_core::world::plants::SMALL_PLANT_RADIUS_MM {
            large += 1;
            assert!(zombie <= threshold, "{kind:?} falls to a zombie");
        } else {
            others += 1;
            assert!(zombie > threshold, "{kind:?} withstands a zombie");
        }
    }
    assert!(large > 0 && others > 0, "{large} large rocks and {others} others");
}

/// The square along x that a rig keeps, west of the one it drops.
const KEPT: i64 = 19;
const DROPPED: i64 = 20;

/// A sim that holds the chunks on both sides of a line between two squares, with the square east of it gone from
/// the table: the two voxels beside the line, the second in the missing square.
fn a_square_short(opt: &crate::ServerOptions) -> (Arena, [VoxelPos; 2]) {
    let mut arena = Arena::on(opt, Block::allocate(opt, &[], &[]));
    let line = i32::try_from(DROPPED).expect("small") * 2048;
    let beside = [VoxelPos::new(line - 1, 8, 100), VoxelPos::new(line, 8, 100)];
    for square in [KEPT, DROPPED] {
        arena.sim.hold_square(&arena.shared, [square, 0]);
    }
    load_real_chunks(&mut arena, beside[0].chunk(), 1);
    (arena, beside)
}

fn drop_the_square(arena: &mut Arena) {
    arena.sim.drop_square([DROPPED, 0]);
    arena.sim.store.table_squares().expect("new ground").count_faults_only();
}

fn faults(arena: &Arena) -> u64 {
    arena.sim.store.table_squares().expect("new ground").faults()
}

/// A voxel that stops light where there was none, or none where there was.
fn other_than(arena: &Arena, at: VoxelPos) -> VoxelEdit {
    let now = arena.sim.residency.voxel(at).expect("held").block();
    let block = if now == AIR { arena.shared.options.worldgen.rock } else { AIR };
    VoxelEdit { at, voxel: Voxel::new(block, RampMode::Off).expect("a voxel") }
}

/// All that an edit of the voxels at `at` changes.
fn changed_by_edits(arena: &Arena, at: [VoxelPos; 2]) -> String {
    let sim = &arena.sim;
    let of = |at: VoxelPos| {
        let column = at.chunk().column();
        format!(
            "{:?} {:?} {:?} {:?} {}",
            sim.residency.voxel(at),
            sim.store.edited_state(at.chunk()),
            sim.sky.state(column),
            sim.sky.heights(column),
            sim.plant_removals.version(column),
        )
    };
    let told = (sim.edits.chunks.len(), sim.edits.columns.len(), sim.edits.plants.len());
    format!("{} | {} | {} {told:?}", of(at[0]), of(at[1]), sim.store.edited_chunks())
}

#[test]
fn a_plan_with_a_voxel_whose_square_is_missing_changes_nothing() {
    let opt = new_ground_options(32, 32);
    let (mut arena, at) = a_square_short(&opt);
    let mut plan = EditPlan::default();
    for (slot, at) in at.into_iter().enumerate() {
        plan.edits[slot] = Some(other_than(&arena, at));
    }
    plan.len = 2;
    drop_the_square(&mut arena);
    let before = changed_by_edits(&arena, at);
    let res = arena.sim.apply_edit_plan(&plan, EditCause::Player, &arena.shared);
    assert_eq!(res, Err(PlanError::Store(EditError::NoSquare)));
    assert_eq!(changed_by_edits(&arena, at), before);
    assert_eq!(faults(&arena), 1, "one for the refused plan");
}

#[test]
fn an_edit_of_a_held_chunk_whose_square_is_missing_changes_nothing() {
    for edited_before in [false, true] {
        let opt = new_ground_options(32, 32);
        let (mut arena, at) = a_square_short(&opt);
        if edited_before {
            let first = other_than(&arena, at[1]);
            let done =
                arena.sim.set_voxel_raw(at[1], first.voxel.block(), RampMode::Off, EditCause::Player, &arena.shared);
            assert!(done.expect("the square is there").is_some());
        }
        drop_the_square(&mut arena);
        let edit = other_than(&arena, at[1]);
        let before = changed_by_edits(&arena, at);
        let res = arena.sim.set_voxel_raw(at[1], edit.voxel.block(), RampMode::Off, EditCause::Player, &arena.shared);
        assert_eq!(res, Err(EditError::NoSquare), "edited before: {edited_before}");
        assert_eq!(changed_by_edits(&arena, at), before, "edited before: {edited_before}");
        assert_eq!(faults(&arena), 1);
        // Nor by the way that looks for a plant first. The desk's refusal is no fault, a mob's is one.
        for (cause, counted) in [(EditCause::Desk, 1), (EditCause::Bash, 2)] {
            let res = arena.sim.set_voxel(at[1], edit.voxel.block(), RampMode::Off, cause, &arena.shared);
            assert_eq!(res, Err(EditError::NoSquare));
            assert_eq!(changed_by_edits(&arena, at), before, "edited before: {edited_before}");
            assert_eq!(faults(&arena), counted, "{cause:?}");
        }
    }
}

#[test]
fn a_plant_in_a_missing_square_is_not_removed() {
    let opt = new_ground_options(32, 32);
    let (mut arena, at) = a_square_short(&opt);
    drop_the_square(&mut arena);
    let id = PlantId::new(at[1].chunk().column(), 0);
    let plant = synthetic_plant(20480.5, 50.5, 4.0, 0);
    let before = changed_by_edits(&arena, at);
    let res = arena.sim.remove_plant(id, plant, Pool::DigReserve, &arena.shared);
    assert!(matches!(res, Err(PlantRemovalError::NoSquare)));
    assert_eq!(changed_by_edits(&arena, at), before);
    assert_eq!(arena.sim.plant_removals.mask(id.column), 0);
    assert_eq!(faults(&arena), 1);
}

/// An actor whose step no longer waits for every chunk around it is judged after its support goes wherever it could
/// be stepped: with a chunk missing that its step does not read, it is let fall all the same.
#[test]
fn a_rock_felled_under_an_actor_clears_grounded_with_an_unread_chunk_missing() {
    let opt = new_ground_options(32, 32);
    let (probe, _) = flat_plant_arena(&opt, [2.0, 2.001, 2.0], &[]);
    let kind = pick_plant_kind(&probe, |k| k.flat_top() && k.radius_mm <= 500 && k.height_mm >= 900);
    drop(probe);
    let id = PlantId::new(ColumnPos::new(0, 0), 0);
    let rock = synthetic_plant(5.0625, 4.0625, 2.0, kind);
    let (mut arena, player) = flat_plant_arena(&opt, [2.0, 2.001, 2.0], &[(id, rock)]);
    let rules = arena.sim.plants.as_deref().expect("plants rules").clone();
    let top_m = 2.0 + f64::from(rules.kind(kind).height_mm) / 1000.0;
    let position = MorkPosition::at_metres([5.0625, top_m, 4.0625]).expect("on the rock");
    let state = &mut arena.sim.actors.get_mut(player).expect("player").state;
    (state.position, state.grounded) = (position, true);
    // The chunk to the west, which no step from here reads.
    arena.sim.residency.drop_test_chunk(ChunkPos::new(-1, 0, 0));
    arena.sim.remove_plant(id, rock, Pool::FellingPool, &arena.shared).expect("the rock is felled");
    assert!(!arena.sim.actors.get(player).expect("player").state.grounded);
}

/// A player on a flat-topped rock of its own on the flat floor, whose top is at 2 m: the rock at `rock_x` and the
/// player at `x` metres along x, both a little past 4 m along z.
struct OnARock {
    arena: Arena,
    player: ActorHandle,
    id: PlantId,
    rock: Plant,
    position: MorkPosition,
}

/// The chunk east of the one [`OnARock`] is in, which a step from 3 m into that one or more reads.
const EAST: ChunkPos = ChunkPos::new(1, 0, 0);

fn on_a_rock(rock_x: f32, x: f32) -> OnARock {
    let opt = new_ground_options(32, 32);
    let (probe, _) = flat_plant_arena(&opt, [2.0, 2.001, 2.0], &[]);
    let kind = pick_plant_kind(&probe, |k| k.flat_top() && k.radius_mm <= 500 && k.height_mm >= 900);
    drop(probe);
    let id = PlantId::new(ColumnPos::new(0, 0), 0);
    let rock = synthetic_plant(f64::from(rock_x), 4.0625, 2.0, kind);
    let (mut arena, player) = flat_plant_arena(&opt, [2.0, 2.001, 2.0], &[(id, rock)]);
    let rules = arena.sim.plants.as_deref().expect("plants rules");
    let top_m = 2.0 + f64::from(rules.kind(kind).height_mm) / 1000.0;
    let position = MorkPosition::at_metres([f64::from(x), top_m, 4.0625]).expect("on the rock");
    let state = &mut arena.sim.actors.get_mut(player).expect("player").state;
    (state.position, state.grounded) = (position, true);
    OnARock { arena, player, id, rock, position }
}

impl OnARock {
    fn fell(&mut self) {
        let shared = &self.arena.shared;
        self.arena.sim.remove_plant(self.id, self.rock, Pool::FellingPool, shared).expect("the rock is felled");
    }
}

/// Lays the flat floor in `chunk`, its top `depth` voxels up.
fn lay_floor(arena: &mut Arena, chunk: ChunkPos, depth: i32) {
    let range = |at: i32| at..=at;
    let chunks = [range(chunk.x), range(chunk.y), range(chunk.z)];
    let stone = ng_block("mork.natural-world:stone");
    install_faceted_field(arena, &chunks, flat_depth(depth), |_, _, _| stone);
}

/// Steps the player at seat 0 once, and says whether it waited.
fn waits(arena: &mut Arena) -> bool {
    let stalled = |arena: &Arena| arena.shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).steps_stalled;
    let before = stalled(arena);
    arena.tick += 1;
    arena.sim.step_player(0, &arena.shared, arena.tick);
    stalled(arena) > before
}

/// The state of the player at seat 0 after a step at which it asks to jump.
fn after_a_jump(arena: &mut Arena) -> ActorState {
    arena.tick += 1;
    let tick = arena.tick;
    let intent = MoveInput { jump: true, ..MoveInput::default() };
    let input = Input { seq: 1, placement: 0, tick, input: intent, hand: None, build: None, mode: None };
    arena.sim.clients[0].pilot.receive(input, tick, 4);
    arena.sim.step_player(0, &arena.shared, tick);
    let player = arena.sim.clients[0].actor.expect("seated");
    arena.sim.actors.get(player).expect("player").state
}

fn falls(state: &ActorState, from: &MorkPosition) -> bool {
    state.velocity[1] < 0.0 && state.position.to(from)[1] > 0.0
}

/// The rock goes while the player's step waits for the chunk east, which the player is not over, or is.
#[test]
fn a_rock_felled_under_a_waiting_player_leaves_it_no_jump_from_it() {
    // The second stands over the chunk that is missing, which unread bears.
    for (rock_x, x) in [(3.0625, 3.1), (7.8125, 7.9)] {
        let mut on = on_a_rock(rock_x, x);
        on.arena.sim.residency.drop_test_chunk(EAST);
        assert!(waits(&mut on.arena), "at {x}: its step reads the chunk east");
        on.fell();
        assert!(waits(&mut on.arena), "at {x}: and still waits");
        lay_floor(&mut on.arena, EAST, 4);
        let state = after_a_jump(&mut on.arena);
        assert!(falls(&state, &on.position), "at {x}: {state:?}");
    }
}

/// A chunk may land between the felling and the next step, so that the player is never seen to wait.
#[test]
fn a_rock_felled_before_the_chunk_a_step_reads_lands_leaves_no_jump_from_it() {
    let mut on = on_a_rock(3.0625, 3.1);
    on.arena.sim.residency.drop_test_chunk(EAST);
    on.fell();
    lay_floor(&mut on.arena, EAST, 4);
    let state = after_a_jump(&mut on.arena);
    assert!(falls(&state, &on.position), "{state:?}");
}

/// What else takes the ground while a player waits is seen at its next step too.
#[test]
fn ground_gone_while_a_player_waited_leaves_it_no_jump_from_it() {
    let mut on = on_a_rock(2.0625, 3.1);
    let position = MorkPosition::at_metres([3.1, 2.0, 4.0625]).expect("on the floor");
    on.arena.sim.actors.get_mut(on.player).expect("player").state.position = position;
    on.arena.sim.residency.drop_test_chunk(EAST);
    assert!(waits(&mut on.arena));
    lay_floor(&mut on.arena, ChunkPos::new(0, 0, 0), 2);
    lay_floor(&mut on.arena, EAST, 2);
    let state = after_a_jump(&mut on.arena);
    assert!(falls(&state, &position), "{state:?}");
}

/// Who comes back is let in, judged against the squares, before the chunks round them are held.
#[test]
fn a_rock_felled_before_a_returning_player_s_chunks_are_held_leaves_it_no_jump_from_it() {
    let opt = new_ground_options(32, 32);
    let mut arena = Arena::on(&opt, Block::allocate(&opt, &[], &[]));
    arena.warm_origin();
    // The nearest column of this map with a stone to stand on.
    let column = ColumnPos::new(22, 8);
    let squares = crate::block::surveyed_squares(&arena.shared.options);
    let (id, rock) = column_plants_raw(&arena, &squares, column)
        .iter(column)
        .find(|(_, plant)| arena.sim.plants.as_deref().expect("plants rules").kind(plant.kind).flat_top())
        .expect("a stone");
    let rules = arena.sim.plants.as_deref().expect("plants rules");
    let ([x, z], top) = (rock.centre_units(), rock.top_y_units(rules.kind(rock.kind)));
    let on_it = pos_from_units(x, top, z);
    // A gate of its own for each join: nothing here takes the answer that would free one.
    let join = |arena: &mut Arena, gate: usize| {
        assert!(arena.shared.gates[gate].claim(Fingerprint([1; 32])), "the gate is free");
        loop {
            arena.tick += 1;
            run_tick_sync(arena);
            if arena.sim.clients[0].actor.is_some() {
                break arena.sim.clients[0].actor.expect("let in");
            }
            assert!(arena.tick < 100, "not let in");
        }
    };
    let player = join(&mut arena, 0);
    let state = &mut arena.sim.actors.get_mut(player).expect("player").state;
    (state.position, state.grounded) = (on_it, true);
    arena.shared.lanes[0].leave();
    arena.tick += 1;
    run_tick_sync(&mut arena);
    assert!(arena.sim.clients[0].actor.is_none(), "gone");

    let player = join(&mut arena, 1);
    let state = arena.sim.actors.get(player).expect("player").state;
    let [cx, cy, cz] = on_it.chunk;
    let held = arena.sim.residency.chunk(ChunkPos::new(cx, cy, cz)).is_some();
    assert!(state.grounded && !held, "judged on it, with its chunk not held ({held}): {state:?}");
    arena.sim.remove_plant(id, rock, Pool::FellingPool, &arena.shared).expect("the rock is felled");
    let mut state = after_a_jump(&mut arena);
    while state.position == on_it && state.velocity[1] == 0.0 {
        arena.tick += 1;
        run_tick_sync(&mut arena);
        state = arena.sim.actors.get(player).expect("player").state;
        assert!(arena.tick < 200, "never stepped");
    }
    assert!(falls(&state, &on_it), "{state:?}");
}

#[test]
fn a_player_whose_rock_stands_jumps_from_it_after_waiting() {
    let mut on = on_a_rock(7.8125, 7.9);
    on.arena.sim.residency.drop_test_chunk(EAST);
    assert!(waits(&mut on.arena));
    lay_floor(&mut on.arena, EAST, 4);
    let state = after_a_jump(&mut on.arena);
    assert!(state.velocity[1] > 0.0 && state.position.to(&on.position)[1] < 0.0, "it jumps: {state:?}");
}

/// A mob may stand beside a square of the map that is not made yet (D-XTTCPLC6TUQITMYH), and judging its support
/// would read the plants there.
#[test]
fn a_rock_felled_beside_a_missing_square_leaves_a_mob_there_as_it_is() {
    let opt = new_ground_options(32, 32);
    let (mut arena, at) = a_square_short(&opt);
    drop_the_square(&mut arena);
    let kind = pick_plant_kind(&arena, |k| k.flat_top());
    // Just west of the square's edge, its step reads the chunk past it, which is not held; the judging would look
    // past the edge for plants.
    arena.sim.residency.drop_test_chunk(at[1].chunk());
    let [x, z] = [f64::from(at[1].x) * 0.5 - 0.25, f64::from(at[1].z) * 0.5];
    let position = MorkPosition::at_metres([x, 4.0, z]).expect("in the world");
    let state = ActorState { position, grounded: true, ..ActorState::default() };
    let mob = arena.sim.actors.spawn(Actor::new(zombie_kind(), state)).expect("zombie room");
    let id = PlantId::new(at[0].chunk().column(), 0);
    let rock = synthetic_plant(x, z, 4.0, kind);

    let edit = arena.sim.remove_plant(id, rock, Pool::FellingPool, &arena.shared).expect("the rock is felled");
    assert!(edit.is_some(), "felled");
    assert_eq!(faults(&arena), 0, "no square is asked for that is not there");
    assert!(arena.sim.actors.get(mob).expect("mob").state.grounded, "left as it is");
}

/// Only who is borne by nothing but the felled rock falls.
#[test]
fn a_rock_felled_leaves_whoever_stands_beside_it_grounded() {
    let opt = new_ground_options(32, 32);
    let (probe, _) = flat_plant_arena(&opt, [2.0, 2.001, 2.0], &[]);
    let kind = pick_plant_kind(&probe, |k| k.flat_top() && k.radius_mm <= 500 && k.height_mm >= 900);
    drop(probe);
    let [felled, other] = [0, 1].map(|cell| PlantId::new(ColumnPos::new(0, 0), cell));
    let rocks = [synthetic_plant(3.0625, 4.0625, 2.0, kind), synthetic_plant(4.0625, 4.0625, 2.0, kind)];
    let (mut arena, player) = flat_plant_arena(&opt, [2.0, 2.001, 2.0], &[(felled, rocks[0]), (other, rocks[1])]);
    let rules = arena.sim.plants.as_deref().expect("plants rules");
    let top_m = 2.0 + f64::from(rules.kind(kind).height_mm) / 1000.0;
    let state = &mut arena.sim.actors.get_mut(player).expect("player").state;
    state.position = MorkPosition::at_metres([4.0625, top_m, 4.0625]).expect("on the other rock");
    let beside = MorkPosition::at_metres([3.0625, 2.0, 5.0625]).expect("on the ground");
    let state = ActorState { position: beside, grounded: true, ..ActorState::default() };
    let mob = arena.sim.actors.spawn(Actor::new(zombie_kind(), state)).expect("zombie room");

    arena.sim.remove_plant(felled, rocks[0], Pool::FellingPool, &arena.shared).expect("the rock is felled");
    assert!(arena.sim.actors.get(player).expect("player").state.grounded, "on another rock");
    assert!(arena.sim.actors.get(mob).expect("mob").state.grounded, "on the ground");
}

/// A zombie with no mind of its own, standing at `at_m`.
fn idle_mob(arena: &mut Arena, at_m: [f64; 3]) -> ActorHandle {
    let position = MorkPosition::at_metres(at_m).expect("in the world");
    let state = ActorState { position, grounded: true, ..ActorState::default() };
    let handle = arena.sim.actors.spawn(Actor::new(zombie_kind(), state)).expect("zombie room");
    let tick_hz = arena.shared.options.content.tick_hz;
    arena.sim.mobs.insert(handle, Mob::new(None, None, tick_hz, None, None, arena.sim.ran));
    handle
}

fn tier(arena: &Arena, mob: ActorHandle) -> Tier {
    arena.sim.mobs.get(mob).expect("a mob").tier
}

fn state_of(arena: &Arena, actor: ActorHandle) -> ActorState {
    arena.sim.actors.get(actor).expect("an actor").state
}

/// A hunter ends its step on a rock with its step box reaching a chunk that is not held, the rock is felled later in
/// that tick, and the chunk lands before the next. From a rock that stands it jumps at what is ahead.
#[test]
fn a_rock_felled_after_a_hunter_s_step_leaves_it_no_jump_from_it() {
    let opt = new_ground_options(32, 32);
    let (probe, _) = flat_plant_arena(&opt, [2.0, 2.001, 2.0], &[]);
    let kind = pick_plant_kind(&probe, |k| k.flat_top() && k.radius_mm <= 500 && k.height_mm >= 900);
    drop(probe);
    let id = PlantId::new(ColumnPos::new(0, 0), 0);
    let rock = synthetic_plant(7.0625, 4.0625, 2.0, kind);
    // A rock ahead too high to step up from that one and low enough to jump onto, which is what has a hunter jump.
    let wall = (PlantId::new(ColumnPos::new(1, 0), 0), synthetic_plant(8.0625, 4.0625, 2.625, kind));
    for felled in [true, false] {
        let (mut arena, player) = flat_plant_arena(&opt, [2.0, 2.001, 2.0], &[(id, rock), wall]);
        let rules = arena.sim.plants.as_deref().expect("plants rules");
        let top_m = 2.0 + f64::from(rules.kind(kind).height_mm) / 1000.0;
        // East of both, where the hunter walks to.
        let east = MorkPosition::at_metres([10.0, 2.001, 4.0625]).expect("east");
        arena.sim.actors.get_mut(player).expect("player").state.position = east;
        // Its first step ends just short of the rock ahead, so that the next is stopped by it.
        let mob = idle_mob(&mut arena, [7.175, top_m, 4.0625]);
        let hunt = arena.shared.options.hunt_table.of(zombie_kind());
        let mut hunter = Mob::new(None, hunt, arena.shared.options.content.tick_hz, None, None, arena.sim.ran);
        hunter.hunt.as_mut().expect("hunts").target = Some(Target { handle: player, last_seen: east, ticks_unseen: 0 });
        assert!(arena.sim.mobs.remove(mob));
        arena.sim.mobs.insert(mob, hunter);

        arena.sim.tier_mobs(&arena.shared);
        assert_eq!(tier(&arena, mob), Tier::Full);
        arena.tick += 1;
        arena.sim.step_mob(mob, &arena.shared, arena.tick);
        let on_it = state_of(&arena, mob);
        assert!(on_it.grounded && on_it.velocity[1] == 0.0, "still on the rock: {on_it:?}");
        arena.sim.residency.drop_test_chunk(EAST);
        if felled {
            arena.sim.remove_plant(id, rock, Pool::FellingPool, &arena.shared).expect("the rock is felled");
        }
        lay_floor(&mut arena, EAST, 4);
        let mut jumped = false;
        for _ in 0..8 {
            arena.step_tick();
            jumped |= state_of(&arena, mob).velocity[1] > 0.0;
        }
        assert_eq!(jumped, !felled, "felled {felled}: {:?}", state_of(&arena, mob));
        if felled {
            assert!(state_of(&arena, mob).position.to(&on_it.position)[1] > 0.5, "it fell");
        }
    }
}

/// Its chunks are held, so judging its support would read the plants past the edge of the square that is not there.
#[test]
fn a_rock_felled_a_metre_from_a_missing_square_is_looked_at_once_the_square_is_made() {
    let opt = new_ground_options(32, 32);
    let (mut arena, at) = a_square_short(&opt);
    let (x, z) = (f64::from(at[1].x) * 0.5 - 1.0, f64::from(at[1].z) * 0.5);
    let chunk = MorkPosition::at_metres([x, 2.0, z]).expect("in the world").chunk;
    for cx in chunk[0] - 1..=chunk[0] + 1 {
        lay_floor(&mut arena, ChunkPos::new(cx, chunk[1], chunk[2]), 4);
    }
    // Tall, so that the voxel under it is far below the mob's way and the box of the rock alone makes the mob due.
    let kind = pick_plant_kind(&arena, |k| k.flat_top() && k.height_mm >= 2_500);
    let id = PlantId::new(at[0].chunk().column(), 0);
    let rock = synthetic_plant(x, z, 2.0, kind);
    arena.sim.residency.set_test_plants(BTreeMap::from([(id.column, {
        let mut column = ColumnPlants::EMPTY;
        column.plants[0] = Some(rock);
        column
    })]));
    let rules = arena.sim.plants.as_deref().expect("plants rules");
    let top_m = 2.0 + f64::from(rules.kind(kind).height_mm) / 1000.0;
    let mob = idle_mob(&mut arena, [x, top_m, z]);
    let ticks = |arena: &mut Arena| {
        for _ in 0..4 {
            arena.sim.tier_mobs(&arena.shared);
            arena.sim.ran += 1;
        }
    };
    // Its check passes on the rock, and its next turn is further off than this test runs.
    ticks(&mut arena);
    assert!(state_of(&arena, mob).grounded, "the rock bears it");
    let due = arena.sim.ran + 8;
    assert!(matches!(tier(&arena, mob), Tier::Standing { ask_at, .. } if ask_at > due), "{:?}", tier(&arena, mob));

    drop_the_square(&mut arena);
    arena.sim.remove_plant(id, rock, Pool::FellingPool, &arena.shared).expect("the rock is felled");
    ticks(&mut arena);
    assert_eq!(faults(&arena), 0, "no square is asked for that is not there");
    assert!(state_of(&arena, mob).grounded, "it waits for the square");
    arena.sim.hold_square(&arena.shared, [DROPPED, 0]);
    ticks(&mut arena);
    let state = state_of(&arena, mob);
    let fell = f64::from(state.position.offset[1]) < top_m - 0.05;
    assert!(!state.grounded && fell, "it falls: {state:?}");
    assert_eq!(faults(&arena), 0);
}

/// Full or reduced, a mob that something else bears goes on as before, also where the full tier cannot judge it
/// and hands it to the reduced tier for the check.
#[test]
fn a_rock_felled_leaves_the_mobs_that_something_else_bears_as_they_were() {
    let opt = new_ground_options(32, 32);
    let (probe, _) = flat_plant_arena(&opt, [2.0, 2.001, 2.0], &[]);
    let kind = pick_plant_kind(&probe, |k| k.flat_top() && k.radius_mm <= 500 && k.height_mm >= 900);
    drop(probe);
    let [felled, other] = [0, 1].map(|cell| PlantId::new(ColumnPos::new(0, 0), cell));
    let rocks = [synthetic_plant(6.8125, 4.0625, 2.0, kind), synthetic_plant(7.8125, 4.0625, 2.0, kind)];
    for chunk_missing in [false, true] {
        let (mut arena, _) = flat_plant_arena(&opt, [2.0, 2.001, 2.0], &[(felled, rocks[0]), (other, rocks[1])]);
        let rules = arena.sim.plants.as_deref().expect("plants rules");
        let top_m = 2.0 + f64::from(rules.kind(kind).height_mm) / 1000.0;
        let places = [[7.8125, top_m, 3.9], [6.8125, 2.0, 5.0625]];
        let full = places.map(|at| idle_mob(&mut arena, at));
        arena.sim.tier_mobs(&arena.shared);
        assert_eq!(full.map(|mob| tier(&arena, mob)), [Tier::Full; 2]);
        // New, so of the reduced tier until a turn of it.
        let reduced = [[7.8125, top_m, 4.2], [6.8125, 2.0, 3.0625]].map(|at| idle_mob(&mut arena, at));
        let all = [full[0], full[1], reduced[0], reduced[1]];
        let before = all.map(|mob| state_of(&arena, mob).position);
        if chunk_missing {
            arena.sim.residency.drop_test_chunk(EAST);
        }

        arena.sim.remove_plant(felled, rocks[0], Pool::FellingPool, &arena.shared).expect("the rock is felled");
        assert!(all.iter().all(|&mob| state_of(&arena, mob).grounded), "none is over nothing");
        for mob in full {
            assert_eq!(tier(&arena, mob) == Tier::Full, !chunk_missing, "{:?}", tier(&arena, mob));
        }
        assert!(reduced.iter().all(|&mob| matches!(tier(&arena, mob), Tier::Standing { .. })));
        if chunk_missing {
            lay_floor(&mut arena, EAST, 4);
        }
        for _ in 0..4 {
            arena.step_tick();
        }
        for (mob, position) in all.into_iter().zip(before) {
            let state = state_of(&arena, mob);
            // A full step puts it on the grid.
            let moved = state.position.to(&position).map(f32::abs);
            assert!(state.grounded && moved.iter().all(|&m| m < 0.001), "{chunk_missing}: {state:?}");
            assert_eq!(tier(&arena, mob), Tier::Full);
        }
    }
}

#[test]
fn a_strike_by_one_who_lies_is_refused_for_the_stance_before_anything_else_is_asked() {
    use MorkMovementMode::{GettingUp, LyingDown, Prone, Walk};
    let opt = new_ground_options(32, 32);
    let mut arena = Arena::on(&opt, Block::allocate(&opt, &[], &[]));
    let player_kind = arena.shared.options.habitus_table.player_kind();
    let (id, _, stand_pos, look) = find_strikeable(&mut arena, None);
    let standing = ActorState { position: stand_pos, grounded: true, ..ActorState::default() };
    let player = arena.sim.actors.spawn(Actor::new(player_kind, standing)).expect("spawn player");
    arena.sim.clients[0].seat = super::Seat::Occupied;
    arena.sim.clients[0].actor = Some(player);
    let mut seq = 0u32;
    let mut strike = |arena: &mut Arena, mode: MorkMovementMode, id: PlantId| -> BuildOutcome {
        seq += 1;
        arena.tick += 1;
        let changing = if mode.changes() { 5 } else { 0 };
        arena.sim.actors.get_mut(player).expect("player").state = ActorState { mode, changing, ..standing };
        let input = Input {
            seq,
            placement: 0,
            tick: arena.tick,
            input: MoveInput::neutral(),
            build: Some(Build::StrikePlant { plant: id, look }),
            mode: None,
            hand: None,
        };
        let lead = arena.shared.options.content.players.input_lead_ticks;
        let _ = arena.sim.clients[0].pilot.receive(input, arena.tick, lead);
        run_tick_sync(arena);
        let outcomes = drain_builds(&arena.shared.lanes[0]);
        // An earlier outcome is told again for a while, so this strike's is found by its number.
        let own = outcomes.iter().find(|outcome| {
            matches!(outcome, BuildOutcome::Denied { seq: of, .. } | BuildOutcome::Struck { seq: of, .. } if *of == seq)
        });
        *own.unwrap_or_else(|| panic!("{mode:?}: no outcome of {seq}: {outcomes:?}"))
    };
    let refused = |outcome| matches!(outcome, BuildOutcome::Denied { reason: Denied::Stance, .. });
    let nowhere = PlantId::new(ColumnPos::new(id.column.x + 500, id.column.z), 0);
    let first = strike(&mut arena, Walk, id);
    assert!(matches!(first, BuildOutcome::Struck { .. }), "standing, it lands: {first:?}");
    let taken = arena.sim.plant_damage.as_ref().expect("plant damage").taken(id, arena.sim.ran);
    for mode in [LyingDown, Prone, GettingUp] {
        let in_cooldown = strike(&mut arena, mode, id);
        assert!(refused(in_cooldown), "{mode:?}, within the cooldown: {in_cooldown:?}");
        let at_nothing = strike(&mut arena, mode, nowhere);
        assert!(refused(at_nothing), "{mode:?}, at no plant: {at_nothing:?}");
    }
    assert_eq!(arena.sim.plant_damage.as_ref().expect("plant damage").taken(id, arena.sim.ran), taken, "no harm done");

    // And in a game whose players have no strike at all.
    let mut unarmed = new_ground_options(32, 32);
    unarmed.player_strike = None;
    let mut bare = Arena::on(&unarmed, Block::allocate(&unarmed, &[], &[]));
    let kind = bare.shared.options.habitus_table.player_kind();
    let [x, y, z] = stand_pos.chunk;
    load_real_chunks(&mut bare, ChunkPos::new(x, y, z), 1);
    let lying = ActorState { mode: Prone, ..standing };
    let actor = bare.sim.actors.spawn(Actor::new(kind, lying)).expect("spawn player");
    bare.sim.clients[0].seat = super::Seat::Occupied;
    bare.sim.clients[0].actor = Some(actor);
    bare.tick += 1;
    let input = Input {
        seq: 1,
        placement: 0,
        tick: bare.tick,
        input: MoveInput::neutral(),
        build: Some(Build::StrikePlant { plant: id, look }),
        mode: None,
        hand: None,
    };
    let lead = bare.shared.options.content.players.input_lead_ticks;
    let _ = bare.sim.clients[0].pilot.receive(input, bare.tick, lead);
    run_tick_sync(&mut bare);
    assert_eq!(drain_builds(&bare.shared.lanes[0]), vec![BuildOutcome::Denied { seq: 1, reason: Denied::Stance }]);
}
