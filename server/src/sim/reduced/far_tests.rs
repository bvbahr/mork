//! The far round's cap: paying before the work, and what becomes of what the cap ends.

use mork_core::actors::position::MorkPosition;
use mork_core::content::MorkHabitus;
use mork_core::movement::facets::{self, Cells};
use mork_core::movement::{ActorState, FULL_INPUT, MoveInput};
use mork_core::world::coords::{ChunkPos, ColumnPos, VOXEL_METRES, VoxelPos};
use mork_core::world::map::square_of;
use mork_core::world::plants::Pool;
use mork_core::world::plants::{ColumnPlants, Plant, PlantId};
use mork_core::world::slope::reach::StepBox;

use super::cache_tests::settle_residency;
use super::far::Done;
use super::{CachedPlants, ReducedFaceted};
use crate::actors::ActorHandle;
use crate::block::Block;
use crate::mobs::{Allowance, Mob, Target, Tier, Way, yaw_from_radians};
use crate::sim::cost;
use crate::sim::plants_removal_tests::install_flat_floor;
use crate::sim::plants_tests::{new_ground_options, new_ground_shared, spawn_mob_at};
use crate::sim::tests::Arena;

fn zombie_kind() -> u8 {
    new_ground_shared().0.actors().kind_number("mork.bestiary:zombie_1").expect("a zombie")
}

/// A far mob as it is before a round, to put it back to.
#[derive(Clone, Copy)]
struct Was {
    handle: ActorHandle,
    state: ActorState,
    mob: Mob,
}

/// An arena with the squares round its first 2 km warm, and nobody in it.
fn arena() -> Arena {
    let options = new_ground_options(8, 16, true, 10);
    let mut arena = Arena::on(&options, Block::allocate(&options, &[], &[]));
    for x in 0..2 {
        arena.sim.warm_square(&arena.shared, [x, 0]);
    }
    arena.sim.ran = 100;
    arena
}

/// A zombie with `state`, standing in the far tier and due, or falling where `state` is in the air.
fn zombie(arena: &mut Arena, state: ActorState) -> ActorHandle {
    let handle = spawn_mob_at(arena, zombie_kind(), state);
    let ran = arena.sim.ran;
    let (mob, _) = arena.sim.mobs.with_way(handle).expect("mob exists");
    mob.tier = if state.grounded {
        Tier::Standing { ask_at: ran, allowance: Allowance::Turn }
    } else {
        Tier::Falling(Allowance::Turn)
    };
    handle
}

fn remove(arena: &mut Arena, handle: ActorHandle) {
    arena.sim.mobs.remove(handle);
    arena.sim.actors.despawn(handle);
}

/// One round of the next tick.
fn round(arena: &mut Arena) {
    arena.sim.ran += 1;
    arena.sim.serve_reduced(&arena.shared);
}

fn state(arena: &Arena, handle: ActorHandle) -> ActorState {
    arena.sim.actors.get(handle).expect("live").state
}

fn way(arena: &mut Arena, handle: ActorHandle) -> Way {
    *arena.sim.mobs.with_way(handle).expect("mob exists").1
}

fn faceted(arena: &mut Arena) -> &mut ReducedFaceted {
    arena.sim.reduced.faceted_mut().expect("faceted")
}

/// Where a zombie comes to stand, dropped over the middle of voxel `(x, z)`.
fn ground_at(arena: &mut Arena, x: i32, z: i32) -> ActorState {
    #[allow(clippy::cast_precision_loss, reason = "a voxel of a chunk")]
    let offset = |v: i32| (v.rem_euclid(16) as f32 + 0.5) * VOXEL_METRES;
    let position = MorkPosition { chunk: [x >> 4, 8, z >> 4], offset: [offset(x), 2.0, offset(z)] };
    let probe = zombie(arena, ActorState { position, ..ActorState::default() });
    arena.sim.reduced.set_cap(u32::MAX);
    for _ in 0..600 {
        round(arena);
        if state(arena, probe).grounded {
            break;
        }
    }
    let landed = state(arena, probe);
    assert!(landed.grounded, "no ground under ({x}, {z})");
    remove(arena, probe);
    arena.sim.reduced.set_cap(cost::FAR_CAP);
    ActorState { velocity: [0.0; 3], ..landed }
}

/// Has `handle` hunt what it saw `[dx, dz]` metres from where it is, and takes down how it is.
fn hunting(arena: &mut Arena, handle: ActorHandle, dx: f32, dz: f32) -> Was {
    let state = state(arena, handle);
    let goal = state.position.moved([dx, 0.0, dz]).expect("in the world");
    let (mob, _) = arena.sim.mobs.with_way(handle).expect("mob exists");
    mob.hunt.as_mut().expect("a zombie hunts").target = Some(Target { handle, last_seen: goal, ticks_unseen: 0 });
    Was { handle, state, mob: *mob }
}

/// Puts a mob back as it was, due, its way gone and its place checked or not.
fn put_back(arena: &mut Arena, was: &Was, checked: bool) {
    arena.sim.actors.get_mut(was.handle).expect("live").state = was.state;
    let ran = arena.sim.ran;
    let (mob, way) = arena.sim.mobs.with_way(was.handle).expect("mob exists");
    *mob = was.mob;
    if let Tier::Standing { ref mut ask_at, .. } = mob.tier {
        *ask_at = ran;
    }
    *way = Way::NONE;
    way.checked = checked;
    arena.sim.reduced.next = was.handle.id;
    faceted(arena).release_turn();
}

/// Empties the far round's caches.
fn cool(arena: &mut Arena) {
    let worldgen = arena.shared.options.worldgen;
    *faceted(arena) = ReducedFaceted::new(worldgen, 256);
}

/// A round with a cap of `hundredths` of a unit; what it did.
fn capped(arena: &mut Arena, hundredths: u32) -> Done {
    arena.sim.reduced.set_cap(hundredths);
    faceted(arena).done = Done::default();
    round(arena);
    let done = faceted(arena).done;
    assert_eq!(arena.sim.reduced.paid, done.price(), "cap {hundredths}: paid is what was done {done:?}");
    assert!(arena.sim.reduced.paid <= hundredths, "cap {hundredths}: passed, {done:?}");
    done
}

/// Runs the same round under every cap up to one over what it takes without one. `taken` says
/// whether the mob's turn or tick was; it is, from the cap that covers it all, and not one under.
fn every_cap(arena: &mut Arena, mut reset: impl FnMut(&mut Arena), taken: impl Fn(&mut Arena) -> bool) -> Done {
    reset(arena);
    let whole = capped(arena, u32::MAX);
    assert!(taken(arena), "taken without a cap: {whole:?}");
    let total = whole.price();
    for cap in 0..=total + 1 {
        reset(arena);
        let done = capped(arena, cap);
        assert_eq!(done == whole, cap >= total, "cap {cap} of {total}: {done:?} against {whole:?}");
    }
    reset(arena);
    let _ = capped(arena, total - 1);
    whole
}

/// Chunks, columns, the check, the steps of a way and their sweeps; then a tick of a fall, with its
/// box and its look for a block; then a cold look. Must fail without any one payment.
#[test]
fn what_is_paid_is_what_is_done_at_every_cap() {
    let mut arena = arena();
    let ground = ground_at(&mut arena, 200, 200);
    let walker = zombie(&mut arena, ground);
    let was = hunting(&mut arena, walker, 6.0, 4.0);

    let whole = every_cap(
        &mut arena,
        |arena| {
            put_back(arena, &was, false);
            cool(arena);
        },
        |arena| way(arena, walker).ahead().len() == 15,
    );
    assert!(whole.turns == 1 && whole.checks == 1 && whole.steps == 15, "{whole:?}");
    assert!(whole.chunks > 0 && whole.columns > 0 && whole.sweeps > 0, "{whole:?}");

    let mut falling = was;
    falling.state.position = ground.position.moved([0.0, 3.0, 0.0]).expect("in the world");
    falling.state.grounded = false;
    falling.mob.tier = Tier::Falling(Allowance::Turn);
    let fall = every_cap(
        &mut arena,
        |arena| {
            put_back(arena, &falling, false);
            arena.sim.mobs.with_way(walker).expect("mob exists").1.look = true;
            cool(arena);
        },
        |arena| state(arena, walker).position != falling.state.position,
    );
    assert!(fall.looks == 1 && fall.checks == 1 && fall.steps == 1 && fall.turns == 0, "{fall:?}");
    assert!(fall.chunks > 0, "{fall:?}");

    // In a square that is not built: a turn and a cold look, and nothing else.
    let mut cold = was;
    cold.state.position.chunk[0] += 512;
    put_back(&mut arena, &cold, false);
    cool(&mut arena);
    let done = capped(&mut arena, cost::FAR_CAP);
    assert_eq!(done, Done { turns: 1, cold_looks: 1, ..Done::default() });
    for cap in [cost::FAR_TURN + cost::FAR_COLD_LOOK - 1, cost::FAR_TURN - 1] {
        put_back(&mut arena, &cold, false);
        assert_eq!(capped(&mut arena, cap).cold_looks, 0, "cap {cap}");
    }
}

/// A fall pays for the look at its box before it looks: a hundredth short of it, no column is
/// copied from residency and the body stays as it was. Must fail where the look is not paid for.
#[test]
fn a_fall_pays_for_its_look_before_it_looks() {
    let mut arena = arena();
    let ground = ground_at(&mut arena, 200, 200);
    let faller = zombie(&mut arena, ground);
    let mut falling = hunting(&mut arena, faller, 6.0, 0.0);
    falling.state.position = ground.position.moved([0.0, 3.0, 0.0]).expect("in the world");
    falling.state.grounded = false;
    falling.mob.tier = Tier::Falling(Allowance::Turn);
    put_back(&mut arena, &falling, false);
    // In ground that residency holds: nothing of its box is to be built, its columns only copied.
    let [x, y, z] = falling.state.position.chunk;
    settle_residency(&mut arena, ChunkPos::new(x, y, z));
    let actor = *arena.sim.actors.get(faller).expect("live");
    let (low, high) = arena.sim.far_spot(&actor).columns;
    let columns: Vec<ColumnPos> =
        (low.z..=high.z).flat_map(|z| (low.x..=high.x).map(move |x| ColumnPos::new(x, z))).collect();
    let held = |arena: &Arena, &at: &ColumnPos| arena.sim.residency.column_plants(at, 0).is_some();
    assert!(columns.iter().all(|at| held(&arena, at)), "columns of residency's");

    // None of these covers the step too.
    for (cap, looks) in [(cost::FAR_LOOK - 1, 0), (cost::FAR_LOOK, 1), (cost::FAR_LOOK + 1, 1)] {
        put_back(&mut arena, &falling, false);
        cool(&mut arena);
        let done = capped(&mut arena, cap);
        assert_eq!(done, Done { looks, ..Done::default() }, "cap {cap}");
        assert_eq!(state(&arena, faller), falling.state, "cap {cap}");
        let cache = &faceted(&mut arena).plant_cache;
        let copied = columns.iter().filter(|&&at| cache.get(at).is_some()).count();
        assert_eq!(copied, columns.len() * looks as usize, "cap {cap}");
    }
}

/// Fifteen places east from `x` m along z = 3 m on the flat floor, readying a box where it changes
/// as a way does, where a tree of 0.5 m radius at x = 8.05 m is cached as standing and has been felled
/// since. Each step shares its gathering and is held to one that gathered for itself. Returns where it
/// ends along x, or the first place where the two differ.
fn past_a_felled_tree(arena: &mut Arena, habitus: &MorkHabitus, x: f32) -> Result<f32, (u32, f32)> {
    cool(arena);
    let tick_hz = arena.shared.options.content.tick_hz;
    let reach = facets::Reach::of(habitus, tick_hz, facets::Limit::FIFTY_DEGREES);
    let step_box = StepBox::of_faceted(&reach, tick_hz);
    let rules = arena.sim.plants.clone().expect("plant rules");
    let kind = rules.kinds.iter().position(|kind| kind.tree && kind.radius_mm == 500).expect("a tree of 0.5 m");
    #[allow(clippy::cast_possible_truncation, reason = "a place in the world")]
    let voxel_q = |metres: f64| (metres * 512.0).round() as i64;
    let tree = Plant {
        at: [voxel_q(8.05), voxel_q(3.0)],
        height: voxel_q(2.0),
        steep: 0,
        kind: u8::try_from(kind).expect("a kind"),
        large: false,
        look: 0,
    };
    let felled = ColumnPos::new(1, 0);
    let faceted = arena.sim.reduced.faceted_mut().expect("faceted");
    for (cx, cz) in (-1..=2).flat_map(|cx| (-1..=1).map(move |cz| (cx, cz))) {
        let col = ColumnPos::new(cx, cz);
        let mut plants = ColumnPlants::EMPTY;
        let mut plant_version = arena.sim.plant_removals.version(col);
        if col == felled {
            plants.plants[0] = Some(tree);
            // As it was cached before the tree came down.
            plant_version = 0;
        }
        faceted.plant_cache.put(CachedPlants { col, plant_version, plants }, |_| false);
    }
    assert!(arena.sim.plant_removals.version(felled) > 0, "felled");

    let position = MorkPosition { chunk: [0; 3], offset: [x, 2.000_01, 3.0] };
    let yaw = yaw_from_radians(std::f32::consts::FRAC_PI_2);
    let velocity = [habitus.walk_speed, 0.0, 0.0];
    let mut state = ActorState { position, velocity, yaw, grounded: true, ..ActorState::default() };
    let input = MoveInput { forward: FULL_INPUT, yaw, ..MoveInput::default() };
    let (mut shared_cells, mut own_cells) =
        (Cells::new(facets::Limit::FIFTY_DEGREES), Cells::new(facets::Limit::FIFTY_DEGREES));
    let mut along = shared_cells.along();
    let mut readied = None;
    for place in 0..15 {
        let chunks = step_box.chunks(&state.position);
        let columns = step_box.plant_columns(&state.position);
        let faceted = arena.sim.reduced.faceted_mut().expect("faceted");
        if readied != Some((chunks, columns)) {
            readied = Some((chunks, columns));
        }
        let crate::sim::reduced::Prepared::Ready { view, .. } = faceted.prepare(
            chunks.0,
            chunks.1,
            columns,
            &arena.sim.residency,
            &arena.sim.store,
            &arena.shared.options.blocks,
            Some(&rules),
            &arena.sim.plant_removals,
            false,
        ) else {
            panic!("the squares of the box are there")
        };
        let (shared, _) = along.step_actor(u32::MAX, &reach, &state, input, &view);
        let own = facets::Replay::new(&mut own_cells).step_actor(&reach, &state, input, &view);
        let along_x = |next: Option<ActorState>| next.expect("sweeps enough").position;
        if along_x(shared) != along_x(own) || shared != own {
            return Err((place, state.position.offset[0]));
        }
        state = own.expect("sweeps enough");
    }
    #[allow(clippy::cast_precision_loss, reason = "a chunk of this arena")]
    Ok(state.position.chunk[0] as f32 * 8.0 + state.position.offset[0])
}

/// A gathering rounded out to whole cells reaches plant columns outside the box that was readied,
/// whose cached plants may have been removed since. Must fail where the view hands them out. The body
/// is one whose box reaches little past its steps, as the zombie's does not: that one reaches 2.1 m to
/// a side, more than rounding adds to a gathering.
#[test]
fn a_felled_tree_does_not_stay_in_a_shared_gathering() {
    let mut arena = arena();
    install_flat_floor(&mut arena);
    let felled = PlantId::new(ColumnPos::new(1, 0), 0);
    arena.sim.plant_removals.remove(felled, Pool::FellingPool).expect("room");

    let base = *arena.shared.options.habitus_table.of(zombie_kind()).expect("a zombie");
    let walker =
        MorkHabitus { radius: 0.3, step_height: 0.0, walk_speed: 4.5, terminal_speed: 10.0, gravity: 24.0, ..base };
    let end = past_a_felled_tree(&mut arena, &walker, 5.55);
    assert!(end.is_ok_and(|x| x > 7.6), "walks through where the tree stood: {end:?}");
}

/// A way readies a box once for the places it serves, and again where the box changes, however full
/// the caches are. Must fail where each step readies its own.
#[test]
fn a_way_readies_a_box_when_it_changes_and_no_other_time() {
    let mut arena = arena();
    let ground = ground_at(&mut arena, 200, 200);
    let mob = zombie(&mut arena, ground);
    let step_box = arena.sim.step_boxes[usize::from(zombie_kind())].expect("a step box");
    let spot = |at: &MorkPosition| (step_box.chunks(at), step_box.plant_columns(at));
    // The first start along x from which fifteen places cross into another box.
    let (was, places) = (0..80)
        .find_map(|tenth| {
            let mut was = hunting(&mut arena, mob, 0.0, 0.0);
            #[allow(clippy::cast_precision_loss, reason = "under a hundred")]
            let along = tenth as f32 / 10.0;
            was.state = ground_at(&mut arena, 200, 200);
            was.state.position = was.state.position.moved([along, 0.0, 0.0])?;
            arena.sim.actors.get_mut(mob).expect("live").state = was.state;
            let was = hunting(&mut arena, mob, 6.0, 0.0);
            put_back(&mut arena, &was, true);
            let _ = capped(&mut arena, u32::MAX);
            let places = way(&mut arena, mob).ahead().to_vec();
            let crossed = places.len() == 15 && spot(&was.state.position) != spot(&places[13]);
            crossed.then_some((was, places))
        })
        .expect("a way that crosses");
    let from: Vec<_> = std::iter::once(&was.state.position).chain(&places[..14]).map(spot).collect();
    let boxes = 1 + from.windows(2).filter(|pair| pair[0] != pair[1]).count();

    // Caches that are full, so that each box built takes its room from another.
    cool(&mut arena);
    take_everything(&mut arena, 0);
    put_back(&mut arena, &was, true);
    let done = capped(&mut arena, u32::MAX);
    assert_eq!(way(&mut arena, mob).ahead(), places, "{done:?}");
    assert_eq!((done.looks as usize, done.steps), (boxes, 15), "{done:?}");
    assert!((2..15).contains(&boxes), "{boxes} boxes");
}

/// A way that a square of the map not there ends is due when its places are taken: the square comes
/// the tick after, and the mob goes on without standing. Must fail where it waits out the 15 ticks.
#[test]
fn a_way_a_cold_square_ends_is_due_when_its_places_are_taken() {
    let mut arena = arena();
    // West of the first chunk of the square past the two that are built.
    let edge = (0..4096).find(|&x| square_of(ChunkPos::new(x, 8, 12))[0] == 2).expect("a third square");
    let ground = ground_at(&mut arena, edge * 16 - 10, 200);
    let mob = zombie(&mut arena, ground);
    let was = hunting(&mut arena, mob, 20.0, 0.0);
    put_back(&mut arena, &was, true);
    let missed = arena.stats().mob_square_misses;
    let done = capped(&mut arena, u32::MAX);
    assert_eq!(arena.stats().mob_square_misses, missed + 1, "a way ended for want of a square is counted");
    let places = way(&mut arena, mob).ahead().to_vec();
    assert!(done.cold_looks == 1 && places.len() > 1, "walks to the cold square: {done:?}");

    // From the place before the last, at its walking speed: one place, and the cold square.
    let mut near = was;
    near.state.position = places[places.len() - 2];
    near.state.velocity =
        [arena.shared.options.habitus_table.of(zombie_kind()).expect("a zombie").walk_speed, 0.0, 0.0];
    put_back(&mut arena, &near, true);
    let done = capped(&mut arena, u32::MAX);
    assert!(done.cold_looks == 1 && way(&mut arena, mob).ahead().len() == 1, "one place: {done:?}");
    let ran = arena.sim.ran;
    let tier = arena.sim.mobs.get(mob).expect("mob").tier;
    assert!(matches!(tier, Tier::Standing { ask_at, .. } if ask_at == ran + 1), "{tier:?} at {ran}");

    arena.sim.warm_square(&arena.shared, [2, 0]);
    let done = capped(&mut arena, u32::MAX);
    assert_eq!((done.turns, done.cold_looks), (1, 0), "{done:?}");
    assert!(way(&mut arena, mob).ahead().len() > 1, "goes on: {done:?}");
}

/// Makes the zombies small and as fast as `speed` m/s, at once. A facet step's cells let no body as large as a
/// zombie go that fast.
fn small_zombies_at(arena: &mut Arena, speed: f32) -> facets::Reach {
    let kind = usize::from(zombie_kind());
    let base = *arena.shared.options.habitus_table.of(zombie_kind()).expect("a zombie");
    let fast = MorkHabitus {
        radius: 0.2,
        height: 0.45,
        eye_height: 0.4,
        step_height: 0.0,
        walk_speed: speed,
        ground_acceleration: 1e5,
        ..base
    };
    let tick_hz = arena.shared.options.content.tick_hz;
    let reach = facets::walks_on_facets("small zombie", &fast, tick_hz, facets::Limit::FIFTY_DEGREES).expect("fits");
    arena.sim.facet_reaches[kind] = Some(reach);
    arena.sim.step_boxes[kind] = Some(StepBox::of_faceted(&reach, tick_hz));
    reach
}

/// How far along x or z from `from` the steps from `places` may read, their plants among it, in metres.
fn read_to(reach: &facets::Reach, tick_hz: u32, from: &MorkPosition, places: &[MorkPosition]) -> f32 {
    #[allow(clippy::cast_precision_loss, reason = "a few metres in grid units")]
    let side = StepBox::of_faceted(reach, tick_hz).sideways_m + facets::R_PLANT_MAX as f32 / facets::METRE as f32;
    let far = |at: &MorkPosition| {
        let [dx, _, dz] = from.to(at);
        dx.abs().max(dz.abs()) + side
    };
    places.iter().map(far).fold(0.0, f32::max)
}

/// A turn reads no farther than 16 m from where the mob stood as it began: a mob of 30 m/s ends its way short of
/// that and goes on from there on its next turn, and a zombie's way is as long as ever.
#[test]
fn a_way_ends_before_it_reads_farther_than_a_turn_may() {
    let mut arena = arena();
    let ground = ground_at(&mut arena, 200, 200);
    let tick_hz = arena.shared.options.content.tick_hz;
    let mob = zombie(&mut arena, ground);

    let was = hunting(&mut arena, mob, 60.0, 0.0);
    put_back(&mut arena, &was, true);
    let _ = capped(&mut arena, u32::MAX);
    assert_eq!(way(&mut arena, mob).ahead().len(), 15, "a zombie's way");

    let reach = small_zombies_at(&mut arena, 30.0);
    put_back(&mut arena, &was, true);
    let _ = capped(&mut arena, u32::MAX);
    let places = way(&mut arena, mob).ahead().to_vec();
    let (last, before) = places.split_last().expect("places");
    assert!(places.len() < 15, "cut short: {places:?}");
    // No step was made that would read too far, and the next one would have.
    let read = read_to(&reach, tick_hz, &ground.position, before);
    assert!(read <= 16.0, "read to {read} m: {places:?}");
    let would = read_to(&reach, tick_hz, &ground.position, &places);
    assert!(would > 16.0, "stopped at {would} m: {places:?}");
    let ran = arena.sim.ran;
    let tier = arena.sim.mobs.get(mob).expect("mob").tier;
    let due = ran + places.len() as u64;
    assert!(matches!(tier, Tier::Standing { ask_at, .. } if ask_at == due), "{tier:?}, due at {due}");

    let mut there = was;
    there.state.position = *last;
    put_back(&mut arena, &there, true);
    let _ = capped(&mut arena, u32::MAX);
    let next = way(&mut arena, mob).ahead().to_vec();
    assert!(next.len() > 1, "goes on: {next:?}");
    assert!(last.to(next.last().expect("a place"))[0] > 10.0, "on from there: {next:?}");
}

/// A wall of stone two metres high along x and along z, a few voxels before a zombie at `ground`.
fn corner(arena: &mut Arena, ground: &ActorState) {
    let rock = arena.shared.options.worldgen.rock;
    let [x, y, z] = ground.position.voxel();
    for across in -6..=3 {
        for up in -1..8 {
            for at in [VoxelPos::new(x + 3, y + up, z + across), VoxelPos::new(x + across, y + up, z + 3)] {
                arena.sim.edit(at, rock, &arena.shared).expect("edited chunk room");
            }
        }
    }
}

/// A step that asks for one sweep more than what is left covers is thrown away whole, leaves the
/// mob where it was and first in the next round, and is made whole there. Must fail without the
/// budget on the step.
#[test]
fn a_step_one_sweep_short_is_thrown_away_and_made_whole_next_round() {
    let mut arena = arena();
    let ground = ground_at(&mut arena, 200, 200);
    corner(&mut arena, &ground);
    let mob = zombie(&mut arena, ground);
    let other = zombie(&mut arena, ground);
    let was = hunting(&mut arena, mob, 6.0, 6.0);
    // Far enough into the corner that the next step is one against both walls.
    put_back(&mut arena, &was, false);
    arena.sim.mobs.with_way(other).expect("mob exists").0.tier =
        Tier::Standing { ask_at: u64::MAX, allowance: Allowance::Turn };
    let _ = capped(&mut arena, u32::MAX);
    let places = way(&mut arena, mob);
    let count = places.ahead().len();
    assert!((3..15).contains(&count), "stopped in the corner: {count} places");
    // The step into the corner, against both walls.
    let mut cornered = was;
    cornered.state.position = places.ahead()[count - 2];

    // The least cap under which the first step from there is made.
    let needed = (1..cost::FAR_CAP)
        .find(|&cap| {
            put_back(&mut arena, &cornered, true);
            let _ = capped(&mut arena, cap);
            !way(&mut arena, mob).ahead().is_empty()
        })
        .expect("a step");
    put_back(&mut arena, &cornered, true);
    let _ = capped(&mut arena, needed);
    let whole = way(&mut arena, mob).ahead()[0];
    assert!(needed >= cost::FAR_TURN + cost::FAR_STEP + 2 * cost::FAR_SWEEP, "sweeps in the step: {needed}");

    put_back(&mut arena, &cornered, true);
    let done = capped(&mut arena, needed - cost::FAR_SWEEP);
    assert_eq!((done.broken, done.steps), (1, 1), "{done:?}");
    assert_eq!(state(&arena, mob), cornered.state, "left as it was");
    assert_eq!(way(&mut arena, mob).ahead(), []);
    assert_eq!(arena.sim.reduced.next, mob.id);
    let spot = arena.sim.far_spot(arena.sim.actors.get(mob).expect("live"));
    assert_eq!(faceted(&mut arena).turn, Some(spot));

    let done = capped(&mut arena, cost::FAR_CAP);
    assert_eq!(done.broken, 0, "{done:?}");
    assert_eq!(way(&mut arena, mob).ahead()[0], whole);
    assert_eq!(faceted(&mut arena).turn, None, "let go when the turn ends");
}

/// A way the cap ends keeps its places, and the next turn is due when they are taken. Must fail
/// where that turn is due after a whole way's ticks.
#[test]
fn a_way_cut_short_is_due_when_its_places_are_taken() {
    let mut arena = arena();
    let ground = ground_at(&mut arena, 200, 200);
    let mob = zombie(&mut arena, ground);
    let was = hunting(&mut arena, mob, 6.0, 4.0);
    put_back(&mut arena, &was, false);
    let whole = capped(&mut arena, u32::MAX);
    let places = way(&mut arena, mob);

    put_back(&mut arena, &was, false);
    let _ = capped(&mut arena, whole.price() / 2);
    let kept = way(&mut arena, mob);
    let count = kept.ahead().len();
    assert!((1..15).contains(&count), "{count} places");
    assert_eq!(kept.ahead(), &places.ahead()[..count]);
    let ran = arena.sim.ran;
    let tier = arena.sim.mobs.get(mob).expect("mob").tier;
    assert!(matches!(tier, Tier::Standing { ask_at, .. } if ask_at == ran + count as u64), "{tier:?} at {ran}");
    assert_eq!(arena.sim.reduced.next, mob.id);
    assert_eq!(faceted(&mut arena).turn, None, "its turn is over");
}

/// Asks the caches for many chunks and columns that no far mob is near, as the coming-out pass
/// does between rounds.
fn take_everything(arena: &mut Arena, pass: i32) {
    let faceted = arena.sim.reduced.faceted_mut().expect("faceted");
    for i in 0..300 {
        let (x, z) = (10 + i % 100, 20 + 4 * pass % 80 + i / 100);
        let at = ChunkPos::new(x, 0, z);
        let column = ColumnPos::new(x, z);
        let _ = faceted.prepare(
            at,
            at,
            (column, column),
            &arena.sim.residency,
            &arena.sim.store,
            &arena.shared.options.blocks,
            arena.sim.plants.as_deref(),
            &arena.sim.plant_removals,
            false,
        );
    }
}

/// A zombie over several chunks, under a cap that builds few of them a tick: with others due every
/// tick, with everything not held given up between rounds and its ground edited, it is first in
/// each round until its turn ends. Must fail where the next round does not start with it, and
/// without the hold.
#[test]
fn a_turn_the_cap_ends_is_first_next_and_ends_while_all_else_is_taken() {
    let mut arena = arena();
    // At the corner of four columns of chunks.
    let ground = ground_at(&mut arena, 320, 320);
    let apart = ground_at(&mut arena, 200, 200);
    let before = zombie(&mut arena, apart);
    let mob = zombie(&mut arena, ground);
    let after = zombie(&mut arena, apart);
    let spot = arena.sim.far_spot(arena.sim.actors.get(mob).expect("live"));
    let (low, high) = spot.chunks;
    assert!(high.x > low.x && high.z > low.z, "over a corner: {spot:?}");
    let others = [hunting(&mut arena, before, 6.0, 4.0), hunting(&mut arena, after, 6.0, 4.0)];
    let was = hunting(&mut arena, mob, 6.0, 4.0);
    // The first round starts at the one before it, whose box is cached, and is ended on it.
    cool(&mut arena);
    arena.sim.mobs.with_way(mob).expect("mob exists").0.tier =
        Tier::Standing { ask_at: u64::MAX, allowance: Allowance::Turn };
    arena.sim.reduced.next = before.id;
    let _ = capped(&mut arena, u32::MAX);
    put_back_due(&mut arena, &was);
    for other in &others {
        put_back_due(&mut arena, &Was { mob: other.mob, ..*other });
    }
    arena.sim.mobs.with_way(before).expect("mob exists").0.hunt.as_mut().expect("hunts").target = None;
    arena.sim.reduced.next = before.id;
    arena.sim.reduced.set_cap(30 * cost::HUNDREDTHS);
    round(&mut arena);
    assert_eq!(arena.sim.reduced.next, mob.id, "ended on it");

    let [x, y, z] = ground.position.voxel();
    // Each tick without a way, the cap ended its turn again.
    for (cut, tick) in (0..40).enumerate() {
        for other in &others {
            put_back_due(&mut arena, other);
        }
        take_everything(&mut arena, tick);
        arena.sim.reduced.note(VoxelPos::new(x, y - 1, z));
        arena.sim.touch_reduced(&arena.shared);
        arena.sim.reduced.set_cap(30 * cost::HUNDREDTHS);
        round(&mut arena);
        if !way(&mut arena, mob).ahead().is_empty() {
            assert!(cut >= 2, "the cap ended it more than once: {cut}");
            return;
        }
        assert_eq!(arena.sim.reduced.next, mob.id, "tick {tick}: first in the next round");
    }
    panic!("its turn never ended");
}

/// Makes a mob that was served due again, and leaves the round where it is.
fn put_back_due(arena: &mut Arena, was: &Was) {
    arena.sim.actors.get_mut(was.handle).expect("live").state = was.state;
    let ran = arena.sim.ran;
    let (mob, way) = arena.sim.mobs.with_way(was.handle).expect("mob exists");
    *mob = was.mob;
    mob.tier = Tier::Standing { ask_at: ran, allowance: Allowance::Turn };
    *way = Way::NONE;
}

/// A held box is let go when its mob is gone, also where its id is another mob's by then, and the
/// round goes on from there.
#[test]
fn a_held_box_is_let_go_when_its_mob_is_gone() {
    for replaced in [false, true] {
        let mut arena = arena();
        let ground = ground_at(&mut arena, 200, 200);
        let mob = zombie(&mut arena, ground);
        let next = zombie(&mut arena, ground);
        cool(&mut arena);
        arena.sim.reduced.next = mob.id;
        let _ = capped(&mut arena, cost::FAR_TURN);
        assert!(faceted(&mut arena).turn.is_some(), "held");
        remove(&mut arena, mob);
        if replaced {
            // Past the ticks a freed slot is held back for.
            arena.sim.actors.begin_tick(1 << 40);
            // Ids are handed out in turn: spawn until this one comes round, none of them due.
            loop {
                let another = spawn_mob_at(&mut arena, zombie_kind(), ground);
                arena.sim.mobs.with_way(another).expect("mob exists").0.tier =
                    Tier::Standing { ask_at: u64::MAX, allowance: Allowance::Turn };
                if another.id == mob.id {
                    break;
                }
                remove(&mut arena, another);
            }
        }
        let done = capped(&mut arena, cost::FAR_CAP);
        assert_eq!(done.turns, 1, "the next is served");
        assert!(
            matches!(arena.sim.mobs.get(next).expect("mob").tier, Tier::Standing { ask_at, .. } if ask_at > arena.sim.ran)
        );
        assert_eq!(faceted(&mut arena).turn, None, "replaced {replaced}");
    }
}

/// One over a square that is not built is due the next tick, and those after it are served in this
/// one.
#[test]
fn a_cold_mob_holds_up_nobody() {
    let mut arena = arena();
    let ground = ground_at(&mut arena, 200, 200);
    let mut away = ground;
    away.position.chunk[0] += 512;
    let cold = zombie(&mut arena, away);
    let warm = zombie(&mut arena, ground);
    arena.sim.reduced.next = cold.id;
    let missed = arena.stats().mob_square_misses;
    let done = capped(&mut arena, cost::FAR_CAP);
    assert_eq!((done.turns, done.cold_looks), (2, 1), "{done:?}");
    assert_eq!(arena.stats().mob_square_misses, missed + 1, "a turn lost for want of a square is counted");
    let ran = arena.sim.ran;
    let due = |arena: &Arena, handle| match arena.sim.mobs.get(handle).expect("mob").tier {
        Tier::Standing { ask_at, .. } => ask_at,
        tier => panic!("{tier:?}"),
    };
    assert_eq!(due(&arena, cold), ran + 1);
    assert!(due(&arena, warm) > ran + 1);
    assert_eq!(faceted(&mut arena).turn, None);
}

/// A fall over a square that is not there is counted with the turns, and the body hangs as it was.
#[test]
fn a_fall_without_a_square_is_counted() {
    let mut arena = arena();
    let ground = ground_at(&mut arena, 200, 200);
    let mut away = ground;
    away.position.chunk[0] += 512;
    away.grounded = false;
    let faller = zombie(&mut arena, away);
    let missed = arena.stats().mob_square_misses;
    let done = capped(&mut arena, cost::FAR_CAP);
    assert_eq!(done.cold_looks, 1, "{done:?}");
    assert_eq!(arena.stats().mob_square_misses, missed + 1);
    assert_eq!(state(&arena, faller), away);
}

/// Runs `arena`'s round twice under `cap`, one hundredth short of paying for the cold look at the end of what `mob`
/// does, putting it back before each: each of the two looks is counted, and neither is paid.
fn misses_unpaid(arena: &mut Arena, cap: u32, mut reset: impl FnMut(&mut Arena)) {
    let missed = arena.stats().mob_square_misses;
    for looked in 1..=2 {
        reset(arena);
        let done = capped(arena, cap);
        assert_eq!(done.cold_looks, 0, "not paid: {done:?}");
        assert_eq!(arena.stats().mob_square_misses, missed + looked, "look {looked} is counted: {done:?}");
    }
}

#[test]
fn a_standing_turn_s_miss_is_counted_where_the_cap_does_not_pay_for_it() {
    let mut arena = arena();
    let ground = ground_at(&mut arena, 200, 200);
    let mob = zombie(&mut arena, ground);
    let mut away = hunting(&mut arena, mob, 6.0, 0.0);
    away.state.position.chunk[0] += 512;
    let cap = cost::FAR_TURN + cost::FAR_COLD_LOOK - 1;
    misses_unpaid(&mut arena, cap, |arena| put_back(arena, &away, false));
}

#[test]
fn a_fall_s_miss_is_counted_where_the_cap_does_not_pay_for_it() {
    let mut arena = arena();
    let ground = ground_at(&mut arena, 200, 200);
    let mob = zombie(&mut arena, ground);
    let mut away = hunting(&mut arena, mob, 6.0, 0.0);
    away.state.position.chunk[0] += 512;
    away.state.grounded = false;
    away.mob.tier = Tier::Falling(Allowance::Turn);
    let cap = cost::FAR_LOOK + cost::FAR_COLD_LOOK - 1;
    misses_unpaid(&mut arena, cap, |arena| put_back(arena, &away, false));
}

#[test]
fn a_way_s_miss_is_counted_where_the_cap_does_not_pay_for_it() {
    let mut arena = arena();
    // As in `a_way_a_cold_square_ends_is_due_when_its_places_are_taken`: from a place before the cold square.
    let edge = (0..4096).find(|&x| square_of(ChunkPos::new(x, 8, 12))[0] == 2).expect("a third square");
    let ground = ground_at(&mut arena, edge * 16 - 10, 200);
    let mob = zombie(&mut arena, ground);
    let mut near = hunting(&mut arena, mob, 20.0, 0.0);
    put_back(&mut arena, &near, true);
    let _ = capped(&mut arena, u32::MAX);
    let places = way(&mut arena, mob).ahead().to_vec();
    near.state.position = places[places.len() - 2];
    near.state.velocity =
        [arena.shared.options.habitus_table.of(zombie_kind()).expect("a zombie").walk_speed, 0.0, 0.0];
    put_back(&mut arena, &near, true);
    let whole = capped(&mut arena, u32::MAX);
    assert_eq!(whole.cold_looks, 1, "the way ends at the cold square: {whole:?}");
    misses_unpaid(&mut arena, whole.price() - 1, |arena| put_back(arena, &near, true));
}

/// The pass over edits takes what it may have looked at off the round's cap, and no more than its
/// bound.
#[test]
fn the_pass_over_edits_is_taken_off_the_cap() {
    let mut arena = arena();
    let ground = ground_at(&mut arena, 200, 200);
    let _ = zombie(&mut arena, ground);
    let _ = zombie(&mut arena, ground);
    for _ in 0..3 {
        arena.sim.reduced.note(VoxelPos::new(1000, 0, 1000));
    }
    arena.sim.touch_reduced(&arena.shared);
    assert_eq!(arena.sim.reduced.touched, 1, "six looks");
    let done = capped(&mut arena, cost::FAR_TURN);
    assert_eq!(done, Done::default(), "a hundredth short of a turn");
    arena.sim.touch_reduced(&arena.shared);
    assert_eq!(arena.sim.reduced.touched, 0);
}
