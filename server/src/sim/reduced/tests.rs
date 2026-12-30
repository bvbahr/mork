//! The reduced tier's falls. Where a fall is expected to go is worked out here by the shared step over the store's
//! voxels, read without the tier's reader.

use mork_core::movement::{ActorState, Ladders, MoveInput, Solids, step};
use mork_core::world::VoxelPos;
use mork_core::world::block::{AIR, MorkBlockId, MorkBlockTable};
use mork_core::world::coords::{MAX_Y, MIN_Y, VOXEL_METRES};
use mork_core::world::map::square_of_voxel;
use mork_core::world::store::ChunkStore;
use mork_core::world::voxel::Voxel;
use mork_core::world::worldgen::block_at;

use super::{SERVE_READS, TICK_READS};
use crate::actors::ActorHandle;
use crate::block::test_block as block;
use crate::mobs::{Allowance, NotStepped, Tier};
use crate::sim::tests::{Arena, customize_kinds};

pub(super) const HUNTER: &str = "mork.test:hunter";
/// Ticks by which any fall these tests make has ended.
pub(super) const LANDS_WITHIN: u32 = 600;

/// The world as the store has it: the oracle for what a fall goes over.
pub(super) struct World<'a>(pub(super) &'a ChunkStore, pub(super) &'a MorkBlockTable);

impl World<'_> {
    fn voxel(&self, at: [i32; 3]) -> Option<Voxel> {
        let [x, y, z] = at;
        (MIN_Y..MAX_Y).contains(&y).then(|| self.0.voxel(VoxelPos::new(x, y, z)))
    }
}

impl Solids for World<'_> {
    fn solid(&self, at: [i32; 3]) -> bool {
        self.voxel(at).is_none_or(|voxel| self.1.solid(voxel.block()))
    }
}

impl Ladders for World<'_> {
    fn ladder(&self, at: [i32; 3]) -> Option<mork_core::world::block::Facing> {
        self.voxel(at).and_then(|voxel| self.1.ladder(voxel.block()))
    }
}

pub(super) fn state(arena: &Arena, mob: ActorHandle) -> ActorState {
    arena.sim.actors.get(mob).expect("mob").state
}

pub(super) fn tier_of(arena: &Arena, mob: ActorHandle) -> Tier {
    arena.sim.mobs.get(mob).expect("mob").tier
}

/// How a falling mob is to be served next; `None` for one that is not falling in the reduced tier.
pub(super) fn fall_of(arena: &Arena, mob: ActorHandle) -> Option<Allowance> {
    match tier_of(arena, mob) {
        Tier::Falling(allowance) => Some(allowance),
        Tier::Full | Tier::Standing { .. } => None,
    }
}

/// One tick of a fall from `from`, a mob's, as the whole world has it.
pub(super) fn fallen(arena: &Arena, mob: ActorHandle, from: &ActorState) -> ActorState {
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    let habitus = arena.shared.options.habitus_table.of(kind).expect("a kind");
    let input = MoveInput { yaw: from.yaw, pitch: from.pitch, ..MoveInput::default() };
    step(habitus, arena.sim.step_seconds, from, input, &World(&arena.sim.store, &arena.shared.options.blocks))
}

/// Every state of a fall from `from` to its landing.
pub(super) fn fall_from(arena: &Arena, mob: ActorHandle, from: &ActorState) -> Vec<ActorState> {
    let mut states = vec![fallen(arena, mob, from)];
    while !states.last().expect("one").grounded {
        assert!(states.len() < LANDS_WITHIN as usize, "a fall that does not land");
        states.push(fallen(arena, mob, states.last().expect("one")));
    }
    states
}

/// A mob of `key` in the air, `up` metres over the arena's floor at `dx`, `dz`, moving at `velocity`.
pub(super) fn in_the_air(arena: &mut Arena, key: &str, [dx, up, dz]: [f32; 3], velocity: [f32; 3]) -> ActorHandle {
    let mob = arena.add_mob(key, dx, dz);
    let state = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
    state.position = state.position.moved([0.0, up, 0.0]).expect("in the world");
    (state.velocity, state.grounded) = (velocity, false);
    mob
}

/// The voxel the tier reads at `at`, in a turn of its own.
fn read(arena: &mut Arena, at: VoxelPos) -> Voxel {
    let sim = &mut arena.sim;
    let ground = sim.reduced.ground(&sim.residency, &sim.store, &arena.shared.options.blocks, Some(u32::MAX));
    ground.voxel([at.x, at.y, at.z]).expect("in the world")
}

/// Whether a turn with no allowance, a fall's over held ground, sees a voxel at `at`.
fn read_of_held(arena: &mut Arena, at: VoxelPos) -> bool {
    let sim = &mut arena.sim;
    let ground = sim.reduced.ground(&sim.residency, &sim.store, &arena.shared.options.blocks, None);
    ground.voxel([at.x, at.y, at.z]).is_some()
}

/// A chunk is read unedited and unheld, then held, then edited and held, and one more edited and unheld: each
/// says what the world is.
#[test]
fn the_tier_reads_a_chunk_the_same_held_edited_and_generated() {
    let mut arena = Arena::open();
    // Past the floor the arena lays, so that the chunk is the terrain seed's until this edits it.
    let (x, z) = (arena.centre.0 + 200, arena.centre.1);
    let worldgen = arena.shared.options.worldgen;
    let seed = arena.shared.options.content.world.terrain_seed;
    let low = VoxelPos::new(x, mork_core::world::worldgen::surface_height(&worldgen, seed, x, z) - 2, z);
    let chunk = low.chunk();
    let cells: Vec<VoxelPos> =
        (0..4).flat_map(|up| (0..4).map(move |along| VoxelPos::new(x + along, low.y + up, z))).collect();
    let agrees = |arena: &mut Arena, what: &str| {
        for &at in &cells {
            let there = arena.sim.store.voxel(at);
            assert_eq!(read(arena, at), there, "{what}, at {at:?}");
        }
    };
    let held = |arena: &Arena| arena.sim.residency.chunk(chunk).is_some();

    assert!(!held(&arena) && arena.sim.store.edited_state(chunk).is_none());
    for &at in &cells {
        assert_eq!(read(&mut arena, at).block(), block_at(&worldgen, seed, at), "generated, at {at:?}");
    }
    assert!(!read_of_held(&mut arena, low), "a turn over held ground sees none of a chunk that is not");

    let _player = arena.add_player(0, 100.0, 0.0);
    arena.settle();
    assert!(held(&arena) && arena.sim.store.edited_state(chunk).is_none());
    agrees(&mut arena, "held");
    assert!(read_of_held(&mut arena, low));

    let changed: MorkBlockId = if arena.sim.store.voxel(cells[0]).block() == AIR { block("stone") } else { AIR };
    let _ = arena.sim.edit(cells[0], changed, &arena.shared);
    arena.step_tick();
    assert!(held(&arena) && arena.sim.store.edited_state(chunk).is_some());
    assert_eq!(read(&mut arena, cells[0]).block(), changed);
    agrees(&mut arena, "held and edited");

    // Edited where nobody has been, so that the chunk is read from the edit alone.
    let far = VoxelPos::new(x + 2000, low.y, z);
    let changed: MorkBlockId = if arena.sim.store.voxel(far).block() == AIR { block("stone") } else { AIR };
    let _ = arena.sim.edit(far, changed, &arena.shared);
    assert!(arena.sim.residency.chunk(far.chunk()).is_none() && arena.sim.store.edited_state(far.chunk()).is_some());
    assert_eq!(read(&mut arena, far).block(), changed, "edited");
}

#[test]
fn a_mob_that_jumps_across_as_the_last_player_leaves_lands_where_a_full_step_lands_it() {
    let mut arena = Arena::open();
    let player = arena.add_player(0, -5.0, 0.0);
    arena.settle();
    let mob = in_the_air(&mut arena, HUNTER, [-1.0, 0.0, 0.0], [4.0, 6.0, 1.0]);
    // What a full step makes of the jump over the ground held for it.
    let full = {
        let habitus = arena.shared.options.habitus_table.of(arena.sim.actors.get(mob).expect("mob").kind);
        let mut jumped = vec![state(&arena, mob)];
        while jumped.len() == 1 || !jumped.last().expect("one").grounded {
            let from = *jumped.last().expect("one");
            let input = MoveInput { yaw: from.yaw, pitch: from.pitch, ..MoveInput::default() };
            jumped.push(step(habitus.expect("a kind"), arena.sim.step_seconds, &from, input, &arena.sim.residency));
        }
        jumped.split_off(1)
    };
    assert!(full.len() > 10, "a jump of some ticks: {}", full.len());

    arena.sim.actors.despawn(player);
    arena.sim.clients[0].actor = None;
    for (tick, expected) in full.iter().enumerate() {
        arena.step_tick();
        assert_eq!(state(&arena, mob), *expected, "tick {tick}");
    }
    assert_eq!(fall_of(&arena, mob), None, "landed");
    let landed = state(&arena, mob);
    arena.step_tick();
    let stands = state(&arena, mob);
    assert_eq!((stands.position, stands.velocity), (landed.position, [0.0; 3]), "one that has landed stands");
}

#[test]
fn a_faller_whose_box_is_ready_again_lands_first_and_has_one_owner_each_tick() {
    let mut arena = Arena::open();
    let player = arena.add_player(0, -3.0, 0.0);
    arena.settle();
    // Too high to have landed by the time the player is back.
    let mob = in_the_air(&mut arena, HUNTER, [1.0, 3.5, 0.0], [0.0, 3.0, 0.0]);
    let fall = fall_from(&arena, mob, &state(&arena, mob));
    let away = arena.standing_at(400.0, 0.0);
    let back = arena.standing_at(-3.0, 0.0);
    arena.sim.actors.get_mut(player).expect("player").state = away;
    arena.step_tick();
    arena.sim.actors.get_mut(player).expect("player").state = back;
    assert_eq!(state(&arena, mob), fall[0]);

    let mut ready_ticks = 0;
    for (tick, expected) in fall.iter().enumerate().skip(1) {
        let kind = arena.sim.actors.get(mob).expect("mob").kind;
        ready_ticks += u32::from(arena.sim.not_stepped(kind, &state(&arena, mob).position).is_none());
        let before = arena.stats();
        arena.step_tick();
        assert_eq!(state(&arena, mob), *expected, "stepped once, with no input, on tick {tick}");
        assert_eq!(arena.stats().mob_falls - before.mob_falls, 1, "the reduced tier's on tick {tick}");
    }
    assert!(ready_ticks > 5, "ready again while still in the air: {ready_ticks} ticks");
    assert_eq!(fall_of(&arena, mob), None);
    let before = arena.stats();
    arena.step_tick();
    assert_eq!(arena.stats().mob_falls, before.mob_falls, "full again once landed");
}

#[test]
fn a_mob_falls_into_what_was_dug_out_and_to_the_world_s_floor() {
    let mut arena = Arena::open();
    let (x, z) = arena.centre;
    let dig = |arena: &mut Arena, x: i32, z: i32, low: i32, high: i32| {
        for across in -2..=2 {
            for along in -2..=2 {
                for y in low..high {
                    let _ = arena.sim.edit(VoxelPos::new(x + across, y, z + along), AIR, &arena.shared);
                }
                let _ = arena.sim.edit(VoxelPos::new(x + across, low - 1, z + along), block("stone"), &arena.shared);
            }
        }
    };
    let depth = 6;
    let floor_y = arena.floor_y;
    dig(&mut arena, x, z, floor_y - depth, floor_y + 1);
    let digger = in_the_air(&mut arena, HUNTER, [0.0, 1.0, 0.0], [0.0; 3]);
    // At the bottom of the world, where the ground is dug out to its last voxel.
    for across in -2..=2 {
        for along in -2..=2 {
            for y in MIN_Y..MIN_Y + 16 {
                let _ = arena.sim.edit(VoxelPos::new(x + 100 + across, y, z + along), AIR, &arena.shared);
            }
        }
    }
    let bottom = in_the_air(&mut arena, HUNTER, [50.0, 0.0, 0.0], [0.0; 3]);
    let deep = &mut arena.sim.actors.get_mut(bottom).expect("mob").state.position;
    let [_, y, _] = deep.voxel();
    #[allow(clippy::cast_precision_loss)] // voxels within the world
    let down = (MIN_Y + 10 - y) as f32 * VOXEL_METRES;
    *deep = deep.moved([0.0, down, 0.0]).expect("in the world");

    for _ in 0..LANDS_WITHIN {
        arena.step_tick();
    }
    for (mob, floor, what) in [(digger, arena.floor_y - depth, "the hole"), (bottom, MIN_Y, "the world's floor")] {
        let landed = state(&arena, mob);
        assert!(landed.grounded && fall_of(&arena, mob).is_none(), "landed on {what}");
        let feet = landed.position.voxel()[1];
        assert_eq!(feet, floor, "on {what}");
    }
}

/// An arena that holds `mobs` mobs.
pub(super) fn crowded(mobs: u32) -> Arena {
    Arena::open_with(|options| options.content.capacity.actors = options.content.capacity.players + mobs)
}

#[test]
fn more_fallers_than_a_tick_serves_all_land_and_none_waits_longer_than_a_round() {
    const MOBS: u16 = 48;
    let mut arena = crowded(u32::from(MOBS));
    let mobs: Vec<ActorHandle> = (0..MOBS)
        .map(|n| {
            let [across, along] = [f32::from(n % 8), f32::from(n / 8)];
            in_the_air(&mut arena, HUNTER, [across - 3.5, 3.0, along - 3.0], [0.0; 3])
        })
        .collect();
    let mut waiting = vec![0u32; mobs.len()];
    let (mut longest, mut unserved) = (0, 0);
    for tick in 0..LANDS_WITHIN {
        let before: Vec<ActorState> = mobs.iter().map(|&mob| state(&arena, mob)).collect();
        let falling: Vec<bool> = mobs.iter().map(|&mob| fall_of(&arena, mob).is_some()).collect();
        let counted = arena.stats();
        arena.step_tick();
        let mut stayed = 0;
        for (n, &mob) in mobs.iter().enumerate() {
            // Before the first tick none is marked as falling, and after a landing a mob stands.
            if tick > 0 && !falling[n] {
                continue;
            }
            let after = state(&arena, mob);
            if after == before[n] {
                stayed += 1;
                waiting[n] += 1;
                longest = longest.max(waiting[n]);
            } else {
                assert_eq!(after, fallen(&arena, mob, &before[n]), "served or left as it was, on tick {tick}");
                waiting[n] = 0;
            }
        }
        let after = arena.stats();
        assert_eq!(after.mob_fall_waits - counted.mob_fall_waits, stayed, "tick {tick}");
        unserved += stayed;
        if mobs.iter().all(|&mob| fall_of(&arena, mob).is_none()) {
            break;
        }
    }
    assert!(unserved > 0, "more in the air than a tick serves");
    assert_eq!(longest, 1, "a mob is served the tick after one it was not");
    assert!(arena.stats().reduced_reads_most <= u64::from(TICK_READS));
    for &mob in &mobs {
        assert!(state(&arena, mob).grounded, "landed");
    }
}

/// A test kind made four metres wide here, beside the hunter left as it is.
pub(super) const WIDE: &str = "mork.test:steerer";

/// An arena of `tick_hz` ticks a second where `WIDE` is four metres wide and falls at `terminal_speed`, so that a
/// fast fall reads more than a turn's voxels, as a kind the load takes.
pub(super) fn with_a_wide_kind(tick_hz: u32, terminal_speed: f32) -> Arena {
    let arena = Arena::open_with(|options| {
        options.content.tick_hz = tick_hz;
        customize_kinds(
            options,
            [(WIDE, |kind: &mut mork_core::content::KindContent| {
                kind.habitus.radius = 2.0;
                kind.habitus.height = 1.5;
                kind.habitus.eye_height = 1.0;
                kind.habitus.step_height = 0.5;
                kind.habitus.terminal_speed = terminal_speed;
            })],
        );
    });
    let kind = crate::block::test_shared().actors().kind_number(WIDE).expect("a test kind");
    let habitus = arena.shared.options.habitus_table.of(kind).expect("the kind's habitus");
    habitus.validate().and_then(|()| habitus.validate_against_tick(tick_hz)).expect("a kind the load takes");
    arena
}

#[test]
fn a_fall_over_its_reads_gets_the_tick_to_itself() {
    let mut arena = with_a_wide_kind(30, 64.0);
    let small = in_the_air(&mut arena, HUNTER, [6.0, 3.0, 6.0], [0.0; 3]);
    let wide = in_the_air(&mut arena, WIDE, [0.0, 3.5, 0.0], [0.0, -64.0, 0.0]);
    let after_wide = in_the_air(&mut arena, HUNTER, [-6.0, 3.0, -6.0], [0.0; 3]);
    assert!(small.id < wide.id && wide.id < after_wide.id);
    let (first, from) = (state(&arena, small), state(&arena, wide));
    let expected = fallen(&arena, wide, &from);

    arena.step_tick();
    assert_eq!(state(&arena, wide), from, "a fall past a turn's reads is not taken");
    assert_eq!(fall_of(&arena, wide), Some(Allowance::Alone));
    assert_ne!(state(&arena, small), first);
    assert!(arena.stats().reduced_reads <= u64::from(TICK_READS));

    // The round stops at it, so that it is the first of the next tick.
    arena.step_tick();
    assert_eq!(state(&arena, wide), from, "nor after another has been served");
    let others = [state(&arena, small), state(&arena, after_wide)];
    let before = arena.stats();
    arena.step_tick();
    let after = arena.stats();
    assert_eq!(state(&arena, wide), expected, "taken whole, alone");
    assert_eq!([state(&arena, small), state(&arena, after_wide)], others, "no other is served");
    let read = after.reduced_reads - before.reduced_reads;
    assert!(read > u64::from(SERVE_READS) && read <= u64::from(TICK_READS), "{read} reads");

    arena.step_tick();
    assert_ne!([state(&arena, small), state(&arena, after_wide)], others, "the round goes on");
}

/// Ten ticks a second and a speed close to the fastest the load takes there, so that a tick's fall crosses more
/// layers than a tick may read.
const SLOW_TICK_HZ: u32 = 10;
const PLUMMET: f32 = 55.0;

#[test]
fn a_fall_over_a_tick_s_reads_waits_for_held_ground_and_holds_nobody_up() {
    let mut arena = with_a_wide_kind(SLOW_TICK_HZ, PLUMMET);
    let wide = in_the_air(&mut arena, WIDE, [0.0, 3.5, 0.0], [0.0, -PLUMMET, 0.0]);
    let from = state(&arena, wide);
    for _ in 0..4 {
        arena.step_tick();
    }
    assert_eq!(state(&arena, wide), from, "a fall past a tick's reads is not taken");
    assert_eq!(fall_of(&arena, wide), Some(Allowance::Held));
    let counted = arena.stats().reduced_reads;
    arena.step_tick();
    assert_eq!(arena.stats().reduced_reads, counted, "nor read for again while the ground is not held");

    let small = in_the_air(&mut arena, HUNTER, [6.0, 3.0, 6.0], [0.0; 3]);
    assert!(wide.id < small.id);
    let hung = state(&arena, small);
    let expected = fallen(&arena, small, &hung);
    arena.step_tick();
    assert_eq!(state(&arena, small), expected, "one behind it in the round falls");

    let landing = fall_from(&arena, wide, &from);
    let _player = arena.add_player(0, 7.0, 7.0);
    for _ in 0..LANDS_WITHIN {
        arena.step_tick();
        if fall_of(&arena, wide).is_none() {
            break;
        }
    }
    assert_eq!(state(&arena, wide), *landing.last().expect("a landing"));
}

#[test]
fn a_fall_over_held_ground_is_the_tick_s_only_one_and_is_counted_apart() {
    let mut arena = with_a_wide_kind(SLOW_TICK_HZ, PLUMMET);
    let _player = arena.add_player(0, 7.0, 7.0);
    arena.settle();
    let before_it = in_the_air(&mut arena, HUNTER, [6.0, 3.0, 6.0], [0.0; 3]);
    let wide = in_the_air(&mut arena, WIDE, [0.0, 3.5, 0.0], [0.0, -PLUMMET, 0.0]);
    let after_it = in_the_air(&mut arena, HUNTER, [-6.0, 3.0, -6.0], [0.0; 3]);
    assert!(before_it.id < wide.id && wide.id < after_it.id);
    for (mob, fall) in [(before_it, Allowance::Turn), (wide, Allowance::Held), (after_it, Allowance::Turn)] {
        arena.sim.mobs.get_mut(mob).expect("mob").tier = Tier::Falling(fall);
    }
    let from = state(&arena, wide);
    let expected = fallen(&arena, wide, &from);

    arena.step_tick();
    assert_eq!(state(&arena, wide), from, "not after another has been served");
    let others = [state(&arena, before_it), state(&arena, after_it)];
    let before = arena.stats();
    arena.step_tick();
    let after = arena.stats();
    assert_eq!(state(&arena, wide), expected);
    assert_eq!([state(&arena, before_it), state(&arena, after_it)], others, "no other is served");
    let held = after.reduced_held_reads - before.reduced_held_reads;
    assert!(held > u64::from(TICK_READS), "{held} reads of held ground");
    assert_eq!(after.reduced_reads, before.reduced_reads, "none against the allowance");
    assert!(after.reduced_reads_most <= u64::from(TICK_READS));
    let report = after.to_string();
    let line = format!("against allowance ({} most in a tick), {held} over held ground", after.reduced_reads_most);
    assert!(report.contains(&line), "{line:?} in {report}");
}

#[test]
fn a_fall_still_lands_when_the_visitor_leaves_after_one_tick_of_held_ground() {
    let mut arena = with_a_wide_kind(SLOW_TICK_HZ, PLUMMET);
    // High enough that the first tick reads past the allowance, and low enough that the second ends at the floor
    // within it.
    let wide = in_the_air(&mut arena, WIDE, [0.0, 7.5, 0.0], [0.0, -PLUMMET, 0.0]);
    let from = state(&arena, wide);
    let fall = fall_from(&arena, wide, &from);
    assert_eq!(fall.len(), 2);
    for _ in 0..4 {
        arena.step_tick();
    }
    assert_eq!(fall_of(&arena, wide), Some(Allowance::Held));
    let player = arena.add_player(0, 7.0, 7.0);
    for _ in 0..LANDS_WITHIN {
        arena.step_tick();
        if state(&arena, wide) != from {
            break;
        }
    }
    assert_eq!(state(&arena, wide), fall[0], "one tick over held ground");
    arena.sim.actors.despawn(player);
    arena.sim.clients[0].actor = None;
    arena.step_tick();
    assert_eq!(state(&arena, wide), fall[1], "and the next within the allowance");
    assert_eq!(fall_of(&arena, wide), None);
}

/// A player who has only just arrived wants the mob's ground before it is held.
#[test]
fn a_mob_in_the_air_over_wanted_ground_still_to_come_falls() {
    let mut arena = Arena::open();
    let _player = arena.add_player(0, 0.0, 0.0);
    let mob = in_the_air(&mut arena, HUNTER, [0.0, 3.0, 0.0], [0.0; 3]);
    let expected = fallen(&arena, mob, &state(&arena, mob));
    arena.step_tick();
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    assert_eq!(arena.sim.not_stepped(kind, &expected.position), Some(NotStepped::Waiting), "wanted, not yet held");
    assert_eq!(state(&arena, mob), expected);
}

/// Falls with nobody near, over the arena's edited floor and over generated ground nobody holds, so that the tier
/// reads by each of its ways.
#[test]
fn ticks_of_falls_far_from_every_player_allocate_nothing() {
    let mut arena = Arena::open();
    let edited = in_the_air(&mut arena, HUNTER, [0.0, 3.0, 0.0], [0.0; 3]);
    let far = in_the_air(&mut arena, HUNTER, [500.0, 0.0, 0.0], [0.0; 3]);
    let [x, _, z] = state(&arena, far).position.voxel();
    let seed = arena.shared.options.content.world.terrain_seed;
    let ground = mork_core::world::worldgen::surface_height(&arena.shared.options.worldgen, seed, x, z);
    let position = &mut arena.sim.actors.get_mut(far).expect("mob").state.position;
    #[allow(clippy::cast_precision_loss)] // voxels within the world
    let up = (ground + 40 - position.voxel()[1]) as f32 * VOXEL_METRES;
    *position = position.moved([0.0, up, 0.0]).expect("in the world");

    let before = mork_test_support::thread_allocations();
    let mut falling = 0;
    for tick in 1..=u64::from(LANDS_WITHIN) {
        arena.sim.run_tick(&arena.shared, tick);
        falling += u32::from(fall_of(&arena, far).is_some() || fall_of(&arena, edited).is_some());
    }
    assert_eq!(mork_test_support::thread_allocations() - before, 0, "the sim allocated");
    assert!(falling > 20, "ticks with a fall: {falling}");
    assert!(state(&arena, far).grounded && state(&arena, edited).grounded);
    assert!(arena.stats().reduced_reads > 0);
}

#[test]
fn faceted_far_mob_falls_and_walks_on_the_table_s_square() {
    use mork_core::actors::position::MorkPosition;
    use mork_core::content::{ServerLocal, SharedContent};
    use mork_core::movement::facets::{self, Limit, Reach};

    let folder = mork_test_support::content::compiled("new-ground");
    let shared_content = SharedContent::load(&folder).expect("new-ground loads");
    let ServerLocal { server, ramp_cap, .. } = ServerLocal::load(&folder, &shared_content).expect("server config");
    let mut cfg = server.config();
    cfg.capacity.players = 2;
    cfg.capacity.actors = 8;
    cfg.capacity.characters = 4;
    cfg.world.max_edited_chunks = 8;
    cfg.world.generation_threads = 1;
    cfg.world.sim_reach.horizontal_m = 16;
    cfg.world.sim_reach.vertical_m = 16;
    cfg.world.load_ticks = 1;
    let options = crate::block::options_of(&shared_content, &cfg, ramp_cap);
    let block = crate::block::Block::allocate(&options, &[], &[]);
    let mut arena = Arena::on(&options, block);

    // Spawn a mob at spawn, then relocate it far from the players, where nobody has asked for a square.
    let zombie_kind = shared_content.actors().kind_number("mork.bestiary:zombie_1").expect("zombie_1");
    let spawned = arena
        .sim
        .spawn_mob(&arena.shared, zombie_kind, cfg.players.spawn_x, cfg.players.spawn_z, 0.0)
        .expect("spawns zombie");
    let mob = spawned.handle;

    // Mid-air.
    let cold_x = 3 * 512 + 64;
    let cold_z = 3 * 512 + 64;
    let cold_pos = MorkPosition { chunk: [cold_x >> 4, 6, cold_z >> 4], offset: [0.5, 4.0, 0.5] };
    {
        let actor = arena.sim.actors.get_mut(mob).expect("mob");
        actor.state.position = cold_pos;
        actor.state.grounded = false;
        actor.state.velocity = [0.0; 3];
    }

    // With its square in the table it falls at once.
    arena.sim.warm_square(&arena.shared, square_of_voxel(cold_x, cold_z));
    arena.step_tick();
    assert_ne!(state(&arena, mob).position, cold_pos, "the far mob falls");

    // It lands on the faceted ChunkGround surface.
    for _ in 0..LANDS_WITHIN {
        arena.step_tick();
        if state(&arena, mob).grounded {
            break;
        }
    }
    let landed = state(&arena, mob);
    assert!(landed.grounded, "far mob landed");

    // Step far-mob reduced walk for a few ticks (hunting a distant point across the slope) so
    // `walk::clear_faceted` steps waypoints along `ChunkGround`.
    let goal = landed.position.moved([6.0, 0.0, 4.0]).expect("in world");
    if let Some(hunt) = arena.sim.mobs.get_mut(mob).and_then(|m| m.hunt.as_mut()) {
        hunt.target = Some(crate::mobs::Target { handle: mob, last_seen: goal, ticks_unseen: 0 });
    }
    for _ in 0..10 {
        arena.step_tick();
    }
    let walked = state(&arena, mob);
    let [dx, _, dz] = landed.position.to(&walked.position);
    assert!(dx.hypot(dz) > 0.1, "far mob advanced along faceted slope in reduced tier");

    // Verify walked position matches ChunkGround (overlaps == false, bears == true) and does not drop on promotion.
    let habitus = options.habitus_table.of(zombie_kind).expect("zombie habitus");
    let reach = Reach::of(habitus, cfg.tick_hz, Limit::FIFTY_DEGREES);
    let mut cells = facets::Cells::new(Limit::FIFTY_DEGREES);
    // Move a player near the walked mob so residency holds its StepBox and promotes it to Tier::Full.
    let player = arena.add_player(0, 0.0, 0.0);
    arena.sim.actors.get_mut(player).expect("player").state.position = walked.position;
    let mut last_reduced = walked;
    for _ in 0..40 {
        arena.step_tick();
        assert!(state(&arena, mob).grounded, "falls on its way to the full tier");
        if tier_of(&arena, mob) == Tier::Full {
            break;
        }
        last_reduced = state(&arena, mob);
    }
    let promoted = state(&arena, mob);
    assert_eq!(tier_of(&arena, mob), Tier::Full, "far mob promotes cleanly to full tier");
    // Both ends of the change stand on the ground that is held, and it is not once off it, on the way or after: a drop
    // that lands again would be over before anything looked later.
    for at in [last_reduced, promoted] {
        assert!(at.grounded);
        assert!(!facets::overlaps_solid(&mut cells, habitus, &at.position, &arena.sim.residency));
        assert!(facets::bears(&mut cells, &reach, &at, &arena.sim.residency));
    }
    for tick in 0..5 {
        arena.step_tick();
        assert!(state(&arena, mob).grounded, "leaves the ground {tick} ticks after the change");
    }
}
