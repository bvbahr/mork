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
    reason = "small test coordinates and synthetic obstacle layouts"
)]

use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use mork_core::actors::position::MorkPosition;
use mork_core::build::{Build, Look, expand_dig_faceted};
use mork_core::content::{BashContent, ServerLocal, SharedContent};
use mork_core::movement::facets;
use mork_core::movement::{ActorState, MoveInput};
use mork_core::net::server::Input;
use mork_core::protocol::{EditsRecord, edits_in, fold_check};
use mork_core::world::block::{AIR, MorkBlockId};
use mork_core::world::chunk::air;
use mork_core::world::coords::{EDGE, local_xyz};
use mork_core::world::ground::{MapSquares, SliverOwner, chunk_ground_from, chunk_nodes, generate_map_chunk, sliver_owner};
use mork_core::world::plants::{ColumnPlants, Plant, PlantId, Pool};
use mork_core::world::sky::{AREA, SEEDED, column_hash, decode_column_payload};
use mork_core::world::store::{ChunkState, EditError};
use mork_core::world::voxel::{RampMode, Voxel};
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};

use crate::actors::Actor;
use crate::block::Block;
use crate::lane::{AnswerKind, Phase};
use crate::stats::EditCause;
use crate::storage::{Cut, Room, Seeds, WorldFile};

use super::tests::Arena;
use super::{FacetGround, PlanError, send_edits};

fn new_ground_shared() -> &'static (SharedContent, mork_core::content::ServerConfig, u8) {
    static SHARED: OnceLock<(SharedContent, mork_core::content::ServerConfig, u8)> = OnceLock::new();
    SHARED.get_or_init(|| {
        let folder = mork_test_support::content::compiled("new-ground");
        let shared = SharedContent::load(&folder).expect("new-ground shared loads");
        let ServerLocal { server, ramp_cap, .. } = ServerLocal::load(&folder, &shared).expect("new-ground server");
        (shared, server.config(), ramp_cap)
    })
}

fn new_ground_options(max_edited: u32, max_felled: u32) -> crate::ServerOptions {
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
    cfg.world.sim_reach.horizontal_m = 8;
    cfg.world.sim_reach.vertical_m = 8;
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

/// Loads real faceted map chunks around `centre` (radius `rad` chunks in x/y/z) into `arena.sim.residency`.
fn load_real_chunks(arena: &mut Arena, centre: ChunkPos, rad: i32) {
    let wg = *arena.sim.store.worldgen();
    let table = &arena.shared.options.blocks;
    let squares = arena.shared.squares.as_ref().expect("faceted world carries MapSquares");
    for cy in (centre.y - rad)..=(centre.y + rad) {
        for cz in (centre.z - rad)..=(centre.z + rad) {
            for cx in (centre.x - rad)..=(centre.x + rad) {
                let pos = ChunkPos::new(cx, cy, cz);
                if !pos.in_world() || arena.sim.residency.chunk(pos).is_some() {
                    continue;
                }
                let sq = MapSquares::square_of(pos);
                squares.build_square(sq);
                let mut blocks = air();
                let ground = squares
                    .with_square(sq, |built| {
                        let _ = generate_map_chunk(&wg, table, squares.map(), built, squares.seed(), pos, &mut blocks);
                        let nodes = chunk_nodes(squares.map(), built, squares.seed(), pos);
                        chunk_ground_from(nodes, &blocks, table)
                    })
                    .expect("square built");
                arena.sim.residency.replace_test_chunk(pos, blocks, ground);
            }
        }
    }
}

/// Derives standing plants of `column` from real `new-ground` squares without any removal mask.
fn column_plants_raw(arena: &Arena, column: ColumnPos) -> ColumnPlants {
    let rules = arena.sim.plants.as_deref().expect("faceted plants rules");
    let squares = arena.shared.squares.as_ref().expect("squares");
    let sq = MapSquares::square_of(column.key());
    squares.build_square(sq);
    squares
        .with_square(sq, |built| ColumnPlants::of(squares.map(), rules, &built.list, squares.seed(), column, 0))
        .expect("square built")
}

/// Finds a real standing plant in `new-ground` matching `pred` within `[-range, range]` columns.
fn find_plant(arena: &mut Arena, range: i32, mut pred: impl FnMut(&mut Arena, PlantId, Plant) -> bool) -> (PlantId, Plant) {
    for cz in -range..=range {
        for cx in -range..=range {
            let col = ColumnPos::new(cx, cz);
            let plants = column_plants_raw(arena, col);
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
    let plan = expand_dig_faceted(owner, &arena.shared.options.blocks, &arena.sim.residency, |p| {
        arena.sim.residency.voxel(p)
    })
    .expect("expand_dig_faceted succeeds on owner");
    assert!(
        plan.iter().any(|e| e.at == support && e.voxel == Voxel::new(AIR, RampMode::Off).expect("cleared")),
        "expanding dig on solid owner must clear the plant's natural sliver support voxel"
    );

    // Part A: when `DigReserve` is full, the whole dig is refused atomically (zero voxels mutated).
    let mut full_opt = new_ground_options(2, 32);
    full_opt.world.max_edited_chunks = 2; // DigReserve cap == max_edited_chunks == 2
    let mut full_arena = Arena::on(&full_opt, Block::allocate(&full_opt, &[], &[]));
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

    // Find a column holding at least 2 standing plants.
    let mut found = None;
    'search: for cz in -12..=12 {
        for cx in -12..=12 {
            let col = ColumnPos::new(cx, cz);
            let plants = column_plants_raw(&arena, col);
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

    let mut apply_outbox = |arena: &mut Arena| -> usize {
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
                            held_version + u32::from(sec.count),
                            "ColumnSection must follow held unified version without gap"
                        );
                        active_col = Some((u32::from(sec.count), sec.last, sec.check));
                        col_applied = 0;
                    }
                    EditsRecord::ColumnEntry(entry) => {
                        let (count, last, check) = active_col.expect("entry after ColumnSection");
                        held_heights[usize::from(entry.index)] = entry.top;
                        col_applied += 1;
                        if col_applied == count {
                            let h = column_hash(&held_heights, held_mask);
                            assert_eq!(fold_check(h), check, "ColumnSection folded hash matches unified column_hash");
                            held_version = last;
                            active_col = None;
                        }
                    }
                    EditsRecord::Plant(sec) => {
                        assert_eq!(sec.column, col);
                        assert_eq!(
                            sec.last,
                            held_version + u32::from(sec.count),
                            "PlantSection must follow held unified version without gap"
                        );
                        held_mask |= sec.mask;
                        let h = column_hash(&held_heights, held_mask);
                        assert_eq!(fold_check(h), sec.check, "PlantSection folded hash matches unified column_hash");
                        held_version = sec.last;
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
    let dgs = apply_outbox(&mut arena);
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
    apply_outbox(&mut arena);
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
    let mut arena = Arena::on(&opt, Block::allocate(&opt, &[], &[]));
    let rules = arena.sim.plants.as_deref().expect("plants rules").clone();
    let player_kind = arena.shared.options.habitus_table.player_kind();
    let hab = *arena.shared.options.habitus_table.of(player_kind).expect("player habitus");
    let reach = arena.sim.facet_reaches[usize::from(player_kind)].expect("player reach");
    let chunk_u = i64::try_from(EDGE).expect("EDGE") * i64::from(facets::VOXEL);
    let radius_u = (f64::from(hab.radius) * f64::from(facets::METRE)).round() as i64;

    // Helper: pick a flat-top rock tall enough (> 0.6 m) that once removed the spot above its top
    // is genuinely airborne (not borne by the ground underneath).
    let is_tall_rock = |arena: &mut Arena, _id: PlantId, plant: Plant, need_seam: bool| -> Option<MorkPosition> {
        let kind = rules.kind(plant.kind);
        if !kind.flat_top() || kind.height_mm < 700 {
            return None;
        }
        let centre = plant.centre_units();
        let top_y = plant.top_y_units(kind);
        let r_p = i64::from(kind.radius_units());
        let stand_pos = if need_seam {
            // Find an x or z position supported on the rock's top whose column differs from `id.column`.
            let col_x0 = i64::from(_id.column.x) * chunk_u;
            let col_x1 = col_x0 + chunk_u;
            let candidate_x = if centre[0] - col_x0 < r_p + radius_u / 2 {
                col_x0 - 4_096
            } else if col_x1 - centre[0] < r_p + radius_u / 2 {
                col_x1 + 4_096
            } else {
                return None;
            };
            if (candidate_x - centre[0]).abs() >= r_p + radius_u - 8_192 {
                return None;
            }
            pos_from_units(candidate_x, top_y, centre[1])
        } else {
            pos_from_units(centre[0], top_y, centre[1])
        };
        let support = plant.support_voxel();
        load_real_chunks(arena, support.chunk(), 1);
        load_real_chunks(arena, ChunkPos::new(stand_pos.chunk[0], stand_pos.chunk[1], stand_pos.chunk[2]), 1);
        let ground = FacetGround::new(&arena.sim.residency, &arena.sim.store, Some(&rules), &arena.sim.plant_removals);
        let st = ActorState { position: stand_pos, grounded: true, ..ActorState::default() };
        if !facets::bears(&mut arena.sim.facet_cells, &reach, &st, &ground) {
            return None;
        }
        // Confirm the actor would NOT be borne once the rock is gone.
        let mut test_rem = mork_core::world::plants::PlantRemovalStore::new(1, 1);
        test_rem.remove(_id, Pool::FellingPool).ok()?;
        let without = FacetGround::new(&arena.sim.residency, &arena.sim.store, Some(&rules), &test_rem);
        if facets::bears(&mut arena.sim.facet_cells, &reach, &st, &without) {
            return None;
        }
        Some(stand_pos)
    };

    // Part A: cross-column-seam rock removed by dig -> grounded cleared even though player column != rock column.
    let mut seam_pos = MorkPosition::default();
    let (seam_id, seam_rock) = find_plant(&mut arena, 24, |arena, id, plant| {
        if let Some(p) = is_tall_rock(arena, id, plant, true) {
            seam_pos = p;
            true
        } else {
            false
        }
    });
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
    let seam_plan = expand_dig_faceted(
        seam_rock.support_voxel(),
        &arena.shared.options.blocks,
        &arena.sim.residency,
        |p| arena.sim.residency.voxel(p),
    )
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
    let mut due_pos = MorkPosition::default();
    let (due_id, due_rock) = find_plant(&mut arena, 24, |arena, id, plant| {
        if id == seam_id {
            return false;
        }
        if let Some(p) = is_tall_rock(arena, id, plant, false) {
            due_pos = p;
            true
        } else {
            false
        }
    });
    let due_actor = arena
        .sim
        .actors
        .spawn(Actor::new(player_kind, ActorState { position: due_pos, grounded: true, ..ActorState::default() }))
        .expect("spawn due actor");
    arena.sim.bashing.as_mut().expect("bashing").due.push(due_rock.support_voxel());
    arena.sim.break_due(&arena.shared);
    assert_ne!(arena.sim.plant_removals.mask(due_id.column) & (1 << due_id.cell), 0, "break_due removed rock");
    let after_due = arena.sim.actors.get(due_actor).expect("due actor").state;
    assert!(!after_due.grounded, "deferred break_due under standing rock must clear grounded");

    // Part C: same-tick player dig via `step_player` clears grounded before `step_actor` runs so
    // pressing jump on the same tick cannot jump off the dug-away rock.
    let mut self_pos = MorkPosition::default();
    let (self_id, self_rock) = find_plant(&mut arena, 24, |arena, id, plant| {
        if id == seam_id || id == due_id {
            return false;
        }
        // Pick a rock whose support voxel is directly breakable (solid block in reach below feet).
        let sup = plant.support_voxel();
        let Some(p) = is_tall_rock(arena, id, plant, false) else { return false };
        let Some(vox) = arena.sim.residency.voxel(sup) else { return false };
        if !arena.shared.options.blocks.solid(vox.block()) {
            return false;
        }
        // Confirm `plan_faceted` admits breaking `sup` from `p`.
        let st = ActorState { position: p, grounded: true, ..ActorState::default() };
        let eye_pos = MorkPosition::default().to(&p);
        let eye = [eye_pos[0], eye_pos[1] + hab.eye_height, eye_pos[2]];
        let target = [(sup.x as f32 + 0.5) * 0.5, (sup.y as f32 + 0.5) * 0.5, (sup.z as f32 + 0.5) * 0.5];
        let Some(look) = Look::along([target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]]) else {
            return false;
        };
        let build = Build::Break { at: sup, look };
        let ok = mork_core::build::plan_faceted(
            &hab,
            &arena.shared.options.blocks,
            build,
            &st,
            &arena.sim.residency,
            |v| arena.sim.residency.voxel(v),
            std::iter::empty(),
        )
        .is_ok();
        if ok {
            self_pos = p;
            true
        } else {
            false
        }
    });
    let self_actor = arena
        .sim
        .actors
        .spawn(Actor::new(player_kind, ActorState { position: self_pos, grounded: true, ..ActorState::default() }))
        .expect("spawn self player");
    arena.sim.clients[0].actor = Some(self_actor);
    let sup = self_rock.support_voxel();
    let eye_pos = MorkPosition::default().to(&self_pos);
    let eye = [eye_pos[0], eye_pos[1] + hab.eye_height, eye_pos[2]];
    let target = [(sup.x as f32 + 0.5) * 0.5, (sup.y as f32 + 0.5) * 0.5, (sup.z as f32 + 0.5) * 0.5];
    let look = Look::along([target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]]).expect("look");
    let tick = 5u64;
    let input = Input {
        seq: 1,
        placement: 0,
        tick,
        input: MoveInput { jump: true, ..MoveInput::neutral() },
        build: Some(Build::Break { at: sup, look }),
        mode: None,
        hand: None,
    };
    let _ = arena.sim.clients[0].pilot.receive(input, tick, arena.shared.options.content.players.input_lead_ticks);
    arena.sim.step_player(0, &arena.shared, tick);
    assert_ne!(arena.sim.plant_removals.mask(self_id.column) & (1 << self_id.cell), 0, "same-tick dig removed rock");
    let after_self = arena.sim.actors.get(self_actor).expect("self actor").state;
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
    let make_room = || Room::new(&opt.content, opt.spawn_kit.len(), false, true);
    let seeds = Seeds { terrain: opt.content.world.terrain_seed, secret: opt.secret_seed };

    let (mut file, store, removals) = WorldFile::open(&dir.0, shared_content, make_room(), || seeds).expect("open");
    let mut arena = Arena::on(
        &opt,
        Block::from_world(&opt, shared_content.payload(), &[], &[], store, removals, None).expect("block"),
    );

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
    let check_answer = |arena: &mut Arena, slot_idx: usize, col: ColumnPos, want_state: ChunkState, want_mask: u8, expect_odd: bool| {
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
