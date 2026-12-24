//! The reduced tier's walk: where a far mob's way takes it, what ends it and how long its waits last. A place is
//! looked at with the shared movement over the store's voxels, read without the tier's reader.

use mork_core::actors::position::MorkPosition;
use mork_core::content::{KindContent, MorkFlight, WanderContent};
use mork_core::movement::{ActorState, MorkMovementMode, SKIN, overlaps_solid, rests_on};
use mork_core::world::VoxelPos;
use mork_core::world::block::AIR;

use super::checks::{fill, voxels};
use super::tests::{HUNTER, WIDE, World, fall_from, state, tier_of};
use super::{ASK_AGAIN_TICKS, TICK_READS};
use crate::actors::{Actor, ActorHandle};
use crate::block::{test_block as block, test_shared};
use crate::mobs::{Allowance, Target, Tier, WanderPhase, Way};
use crate::sim::tests::{Arena, customize_kinds};

/// Metres a second a test's wanderer walks, under the hunter's walk.
const PACE: f32 = 1.5;
/// Ticks of a leg that the test ends by arriving or by a wall, never by its time.
const LONG_LEG: u64 = 100_000;
/// The floor these courses lay, in voxels from the arena's centre to each side: past a chunk's edge each way.
const FLOOR: i32 = 40;

fn wandering(kind: &mut KindContent) {
    kind.wander = Some(WanderContent { pace_m_per_s: PACE, pause_min_s: 0.5, pause_max_s: 0.5, radius_m: 4.0 });
}

fn ladder() -> mork_core::world::block::MorkBlockId {
    test_shared().blocks().facing_id("mork.test:ladder", 0).expect("the test pack has a ladder")
}

/// Lays stone to `FLOOR` voxels about the centre, with air above it.
fn floored(arena: &mut Arena) {
    let stone = block("stone");
    arena.lay([-FLOOR, 0, -FLOOR], [FLOOR, 10, FLOOR], |height| if height == 0 { stone } else { AIR });
}

/// A wide floor and no player, so that every mob is the reduced tier's, and the hunter wanders.
fn unseen_with(customize: impl FnOnce(&mut crate::ServerOptions)) -> Arena {
    let mut arena = Arena::bare_with(|options| {
        customize_kinds(options, [(HUNTER, wandering)]);
        customize(options);
    });
    floored(&mut arena);
    arena
}

fn unseen() -> Arena {
    unseen_with(|_| {})
}

/// The place `dx`, `dz` metres from where `mob` is.
fn from_here(arena: &Arena, mob: ActorHandle, [dx, dz]: [f32; 2]) -> MorkPosition {
    state(arena, mob).position.moved([dx, 0.0, dz]).expect("in the world")
}

fn set_phase(arena: &mut Arena, mob: ActorHandle, phase: WanderPhase) {
    arena.sim.mobs.get_mut(mob).expect("mob").wander.as_mut().expect("it wanders").phase = phase;
}

fn phase(arena: &Arena, mob: ActorHandle) -> WanderPhase {
    arena.sim.mobs.get(mob).expect("mob").wander.expect("it wanders").phase
}

/// Sends `mob` on a wander's leg to `by` metres from where it is.
fn send(arena: &mut Arena, mob: ActorHandle, by: [f32; 2]) {
    let goal = from_here(arena, mob, by);
    let leg = WanderPhase::Walking { goal, ticks_left: LONG_LEG, best_dist_m: f32::MAX, stalled_ticks: 0 };
    set_phase(arena, mob, leg);
}

/// Gives `mob` a target, a mob that stays where it is put, last seen `by` metres from where `mob` is.
fn hunting(arena: &mut Arena, mob: ActorHandle, by: [f32; 2]) -> ActorHandle {
    let quarry = arena.add_mob(HUNTER, -15.0, -15.0);
    let last_seen = from_here(arena, mob, by);
    let target = Target { handle: quarry, last_seen, ticks_unseen: 0 };
    arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target = Some(target);
    quarry
}

fn way_of(arena: &mut Arena, mob: ActorHandle) -> Way {
    *arena.sim.mobs.with_way(mob).expect("mob").1
}

/// Whether the body of `mob` overlaps a solid voxel.
fn inside(arena: &Arena, mob: ActorHandle) -> bool {
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    let habitus = arena.shared.options.habitus_table.of(kind).expect("a kind");
    let world = World(&arena.sim.store, &arena.shared.options.blocks);
    overlaps_solid(habitus, &state(arena, mob).position, &world)
}

/// Whether `mob` stands: its body in nothing solid, and something under it.
fn stands(arena: &Arena, mob: ActorHandle) -> bool {
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    let habitus = arena.shared.options.habitus_table.of(kind).expect("a kind");
    let world = World(&arena.sim.store, &arena.shared.options.blocks);
    !inside(arena, mob) && rests_on(habitus, &state(arena, mob).position, &world)
}

/// How far `mob` is from `from`, along x, y and z.
fn moved(arena: &Arena, mob: ActorHandle, from: &MorkPosition) -> [f32; 3] {
    from.to(&state(arena, mob).position)
}

fn falling(arena: &Arena, mob: ActorHandle) -> bool {
    matches!(tier_of(arena, mob), Tier::Falling(_))
}

/// Steps until `mob` is falling, within `ticks`; where it was on that tick.
fn goes_over(arena: &mut Arena, mob: ActorHandle, ticks: u32) -> ActorState {
    for _ in 0..ticks {
        arena.step_tick();
        if falling(arena, mob) {
            return state(arena, mob);
        }
    }
    panic!("it did not go over in {ticks} ticks, and is at {:?}", state(arena, mob).position);
}

/// Steps until `mob`, falling from `from`, has landed where a full step with no input lands it.
fn lands_as_a_full_step_does(arena: &mut Arena, mob: ActorHandle, from: &ActorState) {
    let fall = fall_from(arena, mob, from);
    let landed = fall.last().expect("a fall");
    for _ in &fall {
        assert!(falling(arena, mob), "it has not landed yet");
        arena.step_tick();
    }
    assert!(!falling(arena, mob) && stands(arena, mob), "landed");
    assert_eq!(state(arena, mob).position, landed.position, "where the full step's fall lands");
}

#[test]
fn every_place_walked_is_one_the_mob_stands_at() {
    let mut arena = unseen();
    // A platform a voxel up with a step off it, pillars, a wall with a doorway, a passage high enough to walk
    // through and one too low, and a cave under a roof.
    fill(&mut arena, [-6, 1, -20], [6, 1, -10], block("stone"));
    fill(&mut arena, [10, 1, -4], [11, 4, -3], block("stone"));
    fill(&mut arena, [-12, 1, 6], [-11, 4, 7], block("stone"));
    fill(&mut arena, [-30, 1, 2], [30, 4, 2], block("stone"));
    fill(&mut arena, [-2, 1, 2], [2, 4, 2], AIR);
    fill(&mut arena, [14, 5, 12], [24, 5, 24], block("stone"));
    fill(&mut arena, [-24, 4, 12], [-14, 4, 24], block("stone"));
    let goals = [[18.0, 0.0], [-18.0, 2.0], [2.0, 17.0], [-9.0, -18.0], [9.0, 9.0], [0.0, -9.0]];
    let mobs: Vec<_> = (0..6_u8).map(|n| arena.add_mob(HUNTER, f32::from(n) - 3.0, f32::from(n % 3) - 3.0)).collect();
    let starts: Vec<_> = mobs.iter().map(|&mob| state(&arena, mob).position).collect();
    let (mut changed_chunk, mut climbed) = (false, false);
    for tick in 0..900_usize {
        for (n, &mob) in mobs.iter().enumerate() {
            if tick % 150 == 0 && !falling(&arena, mob) {
                let [x, z] = goals[(n + tick / 150) % goals.len()];
                let [dx, _, dz] = starts[n].to(&state(&arena, mob).position);
                let [sx, _, sz] = arena.standing_at(0.0, 0.0).position.to(&starts[n]);
                send(&mut arena, mob, [x - sx - dx, z - sz - dz]);
            }
        }
        let before: Vec<_> = mobs.iter().map(|&mob| state(&arena, mob).position).collect();
        arena.step_tick();
        for (&mob, before) in mobs.iter().zip(&before) {
            if !falling(&arena, mob) {
                assert!(stands(&arena, mob), "tick {tick}: {:?}", state(&arena, mob).position);
            }
            changed_chunk |= state(&arena, mob).position.chunk != before.chunk;
            climbed |= moved(&arena, mob, before)[1] > 0.3;
        }
    }
    assert!(changed_chunk && climbed, "crossed a chunk's edge: {changed_chunk}, climbed: {climbed}");
    assert!(arena.stats().reduced_walked_mm > 100_000, "{} mm", arena.stats().reduced_walked_mm);
}

#[test]
fn the_places_taken_are_the_places_the_turn_cleared() {
    let mut arena = unseen();
    fill(&mut arena, [1, 1, -4], [8, 1, 4], block("stone"));
    let mob = arena.add_mob(HUNTER, -0.3, 0.1);
    send(&mut arena, mob, [3.0, 0.4]);
    arena.step_tick();
    let cleared = way_of(&mut arena, mob).ahead().to_vec();
    assert_eq!(cleared.len() + 1, super::WAY_TICKS, "a whole way, its first place taken");
    for place in cleared {
        arena.step_tick();
        assert_eq!(state(&arena, mob).position, place);
    }
}

/// The farthest along x and z, in metres from where it began, that a mob sent `by` gets in `ticks`; it overlaps
/// nothing on any of them, nor where a piece has walked x and not yet z.
fn gets(arena: &mut Arena, mob: ActorHandle, by: [f32; 2], ticks: u32) -> [f32; 2] {
    let from = state(arena, mob).position;
    send(arena, mob, by);
    let mut far = [0.0_f32; 2];
    for tick in 0..ticks {
        let before = state(arena, mob).position;
        arena.step_tick();
        assert!(!inside(arena, mob), "tick {tick}: in a voxel at {:?}", state(arena, mob).position);
        let [across, ..] = moved(arena, mob, &before);
        let between = before.moved([across, 0.0, 0.0]).expect("in the world");
        let kind = arena.sim.actors.get(mob).expect("mob").kind;
        let habitus = arena.shared.options.habitus_table.of(kind).expect("a kind");
        let world = World(&arena.sim.store, &arena.shared.options.blocks);
        assert!(!overlaps_solid(habitus, &between, &world), "tick {tick}: through a voxel at {between:?}");
        let [dx, _, dz] = moved(arena, mob, &from);
        let farther = |so_far: f32, now: f32| if now.abs() > so_far.abs() { now } else { so_far };
        far = [farther(far[0], dx), farther(far[1], dz)];
    }
    far
}

#[test]
fn a_wall_and_a_slit_are_not_passed() {
    for slit in [false, true] {
        let mut arena = unseen();
        fill(&mut arena, [4, 1, -10], [4, 4, 10], block("stone"));
        if slit {
            // A voxel wide, which is half a metre, and the body is 0.6 wide.
            fill(&mut arena, [4, 1, 0], [4, 4, 0], AIR);
        }
        let mob = arena.add_mob(HUNTER, 0.0, 0.0);
        let [x, _] = gets(&mut arena, mob, [5.0, 0.0], 120);
        assert!(x > 1.0 && x < 1.75, "walked to the wall and no farther (slit: {slit}): {x}");
    }
}

#[test]
fn a_corner_is_not_cut() {
    // The block's near corner is 0.75 m along x and z, so a body 0.6 wide meets it with its centre at 0.45.
    let mut arena = unseen();
    fill(&mut arena, [2, 1, 2], [2, 4, 2], block("stone"));
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    let [x, z] = gets(&mut arena, mob, [3.0, 3.0], 30);
    assert!(x > 0.4 && z > 0.4 && x.min(z) < 0.46, "came to the corner and stopped: {x}, {z}");
    // Past it at a slant: where it stands before the piece that would cut it and where that piece ends are both
    // clear, and the way between them is not.
    let mob = arena.add_mob(HUNTER, 0.147, 0.753);
    let [x, z] = gets(&mut arena, mob, [3.0, -3.0], 30);
    assert!((0.25..0.31).contains(&x) && z < -0.25, "came to the corner and stopped: {x}, {z}");
}

#[test]
fn two_ledges_at_an_inside_corner_take_two_ticks() {
    let mut arena = unseen();
    fill(&mut arena, [1, 1, -8], [12, 1, 12], block("stone"));
    fill(&mut arena, [-8, 1, 1], [0, 1, 12], block("stone"));
    fill(&mut arena, [1, 2, 1], [12, 2, 12], block("stone"));
    let mob = arena.add_mob(HUNTER, -1.0, -1.0);
    let from = state(&arena, mob).position;
    send(&mut arena, mob, [3.0, 3.0]);
    let mut high = 0.0_f32;
    for tick in 0..120 {
        let before = state(&arena, mob).position;
        arena.step_tick();
        let rose = moved(&arena, mob, &before)[1];
        assert!(rose <= 0.6, "tick {tick}: rose {rose}");
        high = high.max(moved(&arena, mob, &from)[1]);
    }
    assert!(high > 0.99, "up both: {high}");
}

#[test]
fn a_kind_that_climbs_nothing_walks_flat_ground() {
    let mut arena = unseen_with(|options| {
        customize_kinds(
            options,
            [(HUNTER, |kind: &mut KindContent| {
                wandering(kind);
                kind.habitus.step_height = 0.0;
            })],
        );
    });
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    send(&mut arena, mob, [6.0, 0.0]);
    let from = state(&arena, mob).position;
    for _ in 0..60 {
        arena.step_tick();
        assert!(!falling(&arena, mob), "flat ground bears it");
    }
    let [x, ..] = moved(&arena, mob, &from);
    assert!((x - PACE * 2.0).abs() < 0.1, "two seconds at its pace: {x}");
}

/// A platform six voxels up, from voxel -6 to 2 each way, with a parapet of four voxels about it if `walled`.
fn platform(arena: &mut Arena, walled: bool) {
    fill(arena, [-6, 1, -6], [2, 6, 2], block("stone"));
    if walled {
        fill(arena, [-6, 7, -6], [2, 10, 2], block("stone"));
        fill(arena, [-5, 7, -5], [1, 10, 1], AIR);
    }
}

/// A hunter, and a mob that only wanders, on the platform and set to walk past its eastern edge.
fn on_the_platform(walled: bool) -> (Arena, [ActorHandle; 2]) {
    let mut arena = unseen();
    platform(&mut arena, walled);
    let mobs = [-1.5, 0.0].map(|dz| {
        let mob = arena.add_mob(HUNTER, -1.0, dz);
        let state = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
        state.position = state.position.moved([0.0, voxels(6), 0.0]).expect("in the world");
        mob
    });
    hunting(&mut arena, mobs[0], [3.0, 0.0]);
    send(&mut arena, mobs[1], [3.0, 0.0]);
    (arena, mobs)
}

#[test]
fn a_hunter_and_a_wanderer_step_off_land_and_fall_as_a_full_step_has_them() {
    for which in [0, 1] {
        let (mut arena, mobs) = on_the_platform(false);
        let mob = mobs[which];
        let over = goes_over(&mut arena, mob, 60);
        assert!(!over.grounded && over.velocity[0] > 1.0, "past the edge at its pace: {:?}", over.velocity);
        lands_as_a_full_step_does(&mut arena, mob, &over);
    }
}

#[test]
fn a_hunter_stopped_by_a_parapet_stands_and_forgets() {
    let (mut arena, [hunter, wanderer]) = on_the_platform(true);
    let from = [hunter, wanderer].map(|mob| state(&arena, mob).position);
    for tick in 0..70 {
        arena.step_tick();
        for mob in [hunter, wanderer] {
            assert!(!falling(&arena, mob) && stands(&arena, mob), "tick {tick}");
        }
    }
    let [x, y, _] = moved(&arena, hunter, &from[0]);
    assert!(y.abs() < 0.01 && x > 1.0 && x < 2.0, "at the parapet: {x}, {y}");
    assert_eq!(arena.sim.mobs.get(hunter).expect("mob").target(), None, "forgotten");
}

#[test]
fn a_far_mob_that_neither_sees_nor_hunts_walks_falls_and_is_promoted() {
    // The test kind with a body and no mechanism, given a wander alone.
    const CRAWLER: &str = "mork.test:crawler";
    let mut arena = Arena::bare_with(|options| customize_kinds(options, [(CRAWLER, wandering)]));
    floored(&mut arena);
    platform(&mut arena, false);
    let mob = arena.add_mob(CRAWLER, -1.0, 0.0);
    let body = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
    body.position = body.position.moved([0.0, voxels(6), 0.0]).expect("in the world");
    let made = *arena.sim.mobs.get(mob).expect("mob");
    assert!(made.sight.is_none() && made.hunt.is_none(), "{made:?}");

    send(&mut arena, mob, [3.0, 0.0]);
    let over = goes_over(&mut arena, mob, 60);
    lands_as_a_full_step_does(&mut arena, mob, &over);
    let idle = arena.sim.mobs.get(mob).expect("mob").idle;
    assert!(idle.unwanted_ticks > 0 && arena.stats().reduced_walked_mm > 0, "walked as the reduced tier's: {idle:?}");

    arena.add_player(0, 8.0, 0.0);
    arena.settle();
    for _ in 0..ASK_AGAIN_TICKS {
        arena.step_tick();
    }
    assert_eq!(tier_of(&arena, mob), Tier::Full, "promoted");
    let now = *arena.sim.mobs.get(mob).expect("mob");
    assert!(now.target().is_none() && now.wander.is_some() && stands(&arena, mob), "{now:?}");
    assert_eq!(arena.stats().hunt.hunt_ticks, 0, "no mob looks");
}

/// Mobs enough that a round of turns is longer than a way, all walking.
fn a_stretched_round() -> (Arena, Vec<ActorHandle>) {
    let mut arena = unseen_with(|options| options.content.capacity.actors = 600);
    let crowd = (0..300_u16)
        .map(|n| arena.add_mob(HUNTER, f32::from(n % 20) - 10.0, f32::from(n / 20) - 7.0))
        .collect::<Vec<_>>();
    for &mob in &crowd {
        send(&mut arena, mob, [6.0, 1.0]);
    }
    (arena, crowd)
}

#[test]
fn a_pause_a_leg_s_time_and_a_target_unseen_count_ticks_however_long_the_round_is() {
    let (mut arena, _) = a_stretched_round();
    let [paused, walking, hunter] =
        [(-9.0, 12.0), (-6.0, 12.0), (-3.0, 12.0)].map(|(x, z)| arena.add_mob(HUNTER, x, z));
    set_phase(&mut arena, paused, WanderPhase::Paused { ticks_left: 500 });
    let goal = from_here(&arena, walking, [30.0, 0.0]);
    set_phase(
        &mut arena,
        walking,
        WanderPhase::Walking { goal, ticks_left: 40, best_dist_m: f32::MAX, stalled_ticks: 0 },
    );
    hunting(&mut arena, hunter, [30.0, 0.0]);
    let give_up = arena.sim.mobs.get(hunter).expect("mob").hunt.expect("it hunts").give_up_ticks;
    for tick in 1..=give_up {
        arena.step_tick();
        let WanderPhase::Paused { ticks_left } = phase(&arena, paused) else { panic!("still pausing") };
        assert_eq!(ticks_left, 500 - tick, "a tick of pause a tick");
        // Its pause after the leg is a short one, and a turn begins another leg.
        if tick <= 41 {
            assert_eq!(matches!(phase(&arena, walking), WanderPhase::Walking { .. }), tick <= 40, "tick {tick}");
        }
        assert_eq!(arena.sim.mobs.get(hunter).expect("mob").target().is_some(), tick < give_up, "tick {tick}");
    }
    let longest = arena.stats().mob_check_wait_longest_ticks;
    assert!(longest > ASK_AGAIN_TICKS, "the round was stretched past a way: {longest}");
}

#[test]
fn a_crowd_walking_falling_and_touched_is_served_within_a_round_and_the_tick_s_reads() {
    let (mut arena, mut crowd) = a_stretched_round();
    let fallers: Vec<_> = (0..40_u8).map(|n| arena.add_mob(HUNTER, f32::from(n % 20) - 10.0, 10.0)).collect();
    for &mob in &fallers {
        let state = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
        state.position = state.position.moved([0.0, 4.0, 0.0]).expect("in the world");
    }
    crowd.extend(fallers);
    let from: Vec<_> = crowd.iter().map(|&mob| state(&arena, mob).position).collect();
    let mut reads = 0;
    for tick in 0..300 {
        // Every so often more edits than a tick notes, over their heads, so that every mob is touched and due.
        if tick % 40 == 20 {
            let id = if tick % 80 == 20 { block("stone") } else { AIR };
            fill(&mut arena, [-30, 9, -30], [30, 9, -25], id);
        }
        arena.step_tick();
        let now = arena.stats().reduced_reads;
        assert!(now - reads <= u64::from(TICK_READS), "tick {tick}: {} reads", now - reads);
        reads = now;
    }
    for (&mob, from) in crowd.iter().zip(&from) {
        let [x, y, _] = moved(&arena, mob, from);
        assert!(x > 0.0 || y < -1.0, "every one has walked or fallen: {x}, {y}");
    }
    let longest = arena.stats().mob_check_wait_longest_ticks;
    assert!(longest < 120, "a round: {longest}");
}

/// A mob that has just had a turn and, standing paused, is not due for `ASK_AGAIN_TICKS` ticks: it takes one
/// within the next tick only if an edit touched it.
fn just_asked(arena: &mut Arena) -> ActorHandle {
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    set_phase(arena, mob, WanderPhase::Paused { ticks_left: LONG_LEG });
    arena.step_tick();
    mob
}

/// The turns of the tick after `edit`.
fn turns_after(arena: &mut Arena, edit: impl FnOnce(&mut Arena)) -> u64 {
    let before = arena.stats().reduced_turns;
    edit(arena);
    arena.step_tick();
    arena.stats().reduced_turns - before
}

#[test]
fn an_edit_in_the_box_about_a_way_gives_its_mob_a_turn_and_one_outside_does_not() {
    // Under it; where a climb has its head; a column of the box between its corners; a voxel outside it each way.
    let cases: [([i32; 3], u64); 7] = [
        ([0, 0, 0], 1),
        ([0, 6, 0], 1),
        ([1, 3, 0], 1),
        ([-3, 2, 3], 1),
        ([4, 2, 0], 0),
        ([0, 8, 0], 0),
        ([0, 2, -4], 0),
    ];
    for ([dx, dy, dz], turns) in cases {
        let mut arena = unseen();
        just_asked(&mut arena);
        let id = if dy == 0 { AIR } else { block("stone") };
        let got = turns_after(&mut arena, |arena| fill(arena, [dx, dy, dz], [dx, dy, dz], id));
        assert_eq!(got, turns, "an edit at {dx}, {dy}, {dz}");
    }
}

#[test]
fn a_voxel_laid_and_dug_in_one_tick_and_more_edits_than_a_tick_notes_touch_it() {
    let mut arena = unseen();
    just_asked(&mut arena);
    let got = turns_after(&mut arena, |arena| {
        fill(arena, [1, 2, 0], [1, 2, 0], block("stone"));
        fill(arena, [1, 2, 0], [1, 2, 0], AIR);
    });
    assert_eq!(got, 1, "laid and dug");
    let far = turns_after(&mut arena, |arena| fill(arena, [-30, 3, -30], [30, 3, -20], block("stone")));
    assert_eq!(far, 1, "too many to note, so every mob is taken as touched");
}

#[test]
fn a_block_laid_on_a_way_ahead_stops_the_mob_before_it() {
    let mut arena = unseen();
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    send(&mut arena, mob, [3.0, 0.0]);
    let from = state(&arena, mob).position;
    arena.step_tick();
    fill(&mut arena, [2, 1, -2], [2, 4, 2], block("stone"));
    for tick in 0..40 {
        arena.step_tick();
        assert!(!inside(&arena, mob), "tick {tick}");
    }
    let [x, ..] = moved(&arena, mob, &from);
    assert!(x < 0.75, "before the block: {x}");
}

#[test]
fn a_mob_stopped_by_a_wall_and_one_on_a_ladder_s_top_fall_when_their_support_is_dug() {
    let mut arena = unseen();
    fill(&mut arena, [3, 1, -3], [3, 4, 3], block("stone"));
    fill(&mut arena, [-8, 1, -8], [-8, 4, -8], ladder());
    let top = arena.add_mob(HUNTER, -4.0, -4.0);
    set_phase(&mut arena, top, WanderPhase::Paused { ticks_left: LONG_LEG });
    let on_top = &mut arena.sim.actors.get_mut(top).expect("mob").state;
    on_top.position = on_top.position.moved([0.0, voxels(4), 0.0]).expect("in the world");
    let stopped = arena.add_mob(HUNTER, 0.0, 0.0);
    send(&mut arena, stopped, [4.0, 0.0]);
    for _ in 0..60 {
        arena.step_tick();
    }
    assert!(stands(&arena, stopped));
    let [x, _, z] = state(&arena, stopped).position.voxel();
    let (cx, cz) = arena.centre;
    // Three deep under it and about it.
    let dug = [x - cx, z - cz];
    fill(&mut arena, [dug[0] - 1, -3, dug[1] - 1], [dug[0] + 1, 0, dug[1] + 1], AIR);
    fill(&mut arena, [dug[0] - 1, -4, dug[1] - 1], [dug[0] + 1, -4, dug[1] + 1], block("stone"));
    let from = state(&arena, stopped).position;
    let over = goes_over(&mut arena, stopped, 3);
    for _ in 0..60 {
        arena.step_tick();
    }
    assert!(!over.grounded && stands(&arena, stopped));
    let [_, y, _] = moved(&arena, stopped, &from);
    assert!((y + voxels(4)).abs() < 0.01, "landed four voxels down: {y}");

    assert!(!falling(&arena, top) && stands(&arena, top), "on the ladder's top");
    fill(&mut arena, [-8, 1, -8], [-8, 4, -8], AIR);
    goes_over(&mut arena, top, 3);
    for _ in 0..60 {
        arena.step_tick();
    }
    assert!(stands(&arena, top), "down where the ladder stood");
}

#[test]
fn a_mob_with_a_block_in_its_body_is_stuck_until_it_is_dug_out() {
    let mut arena = unseen();
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    send(&mut arena, mob, [4.0, 0.0]);
    arena.step_tick();
    let [x, _, z] = state(&arena, mob).position.voxel();
    let (cx, cz) = arena.centre;
    let at = [x - cx, 2, z - cz];
    fill(&mut arena, at, at, block("stone"));
    let stuck = state(&arena, mob).position;
    for _ in 0..60 {
        arena.step_tick();
        let at = state(&arena, mob);
        assert_eq!((at.position, at.velocity, at.grounded), (stuck, [0.0; 3], true), "as one near a player");
    }
    fill(&mut arena, at, at, AIR);
    for _ in 0..30 {
        arena.step_tick();
    }
    assert!(moved(&arena, mob, &stuck)[0] > 1.0, "dug out, it walks on");
}

/// Where a mob faces that looks along x, away from the player `watched` puts behind it.
const EAST: u16 = 1 << 14;

/// `unseen`, but with a player near enough that the full tier steps the mob at the centre, and behind it, where the
/// mob does not see them.
fn watched() -> (Arena, ActorHandle, ActorHandle) {
    watched_with(|_| {})
}

fn watched_with(customize: impl FnOnce(&mut crate::ServerOptions)) -> (Arena, ActorHandle, ActorHandle) {
    let mut arena = unseen_with(customize);
    let player = arena.add_player(0, -12.0, 0.0);
    arena.settle();
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    arena.sim.actors.get_mut(mob).expect("mob").state.yaw = EAST;
    send(&mut arena, mob, [4.0, 0.0]);
    arena.step_tick();
    assert_eq!(tier_of(&arena, mob), Tier::Full);
    (arena, player, mob)
}

/// Puts `mob` `up` metres higher, in the air and falling.
fn lift(arena: &mut Arena, mob: ActorHandle, up: f32) {
    let state = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
    state.position = state.position.moved([0.0, up, 0.0]).expect("in the world");
    (state.velocity, state.grounded) = ([1.0, -2.0, 0.0], false);
}

/// Lifts `mob` by `up` metres into the air, falling, and lays a block in its body at the chest; the voxel it is in.
fn lay_in(arena: &mut Arena, mob: ActorHandle, up: f32) -> [i32; 3] {
    if up > 0.0 {
        lift(arena, mob, up);
    }
    let chest = state(arena, mob).position.moved([0.0, 1.25, 0.0]).expect("in the world");
    let [x, y, z] = chest.voxel();
    let (cx, cz) = arena.centre;
    let at = [x - cx, y - arena.floor_y, z - cz];
    fill(arena, at, at, block("stone"));
    at
}

/// Runs `ticks` ticks, in each of which `mob` is left at `place`, still and told standing.
fn stays(arena: &mut Arena, mob: ActorHandle, place: MorkPosition, ticks: u64) {
    for tick in 0..ticks {
        arena.step_tick();
        let at = state(arena, mob);
        assert_eq!((at.position, at.velocity, at.grounded), (place, [0.0; 3], true), "tick {tick}");
    }
}

#[test]
fn a_mob_of_the_full_tier_with_a_block_in_its_body_keeps_its_place_until_it_is_dug_out() {
    for up in [0.0, 1.5] {
        let (mut arena, _, mob) = watched();
        let floor = state(&arena, mob).position.voxel()[1];
        let at = lay_in(&mut arena, mob, up);
        let place = state(&arena, mob).position;
        stays(&mut arena, mob, place, 60);
        assert_eq!(tier_of(&arena, mob), Tier::Full);
        fill(&mut arena, at, at, AIR);
        for _ in 0..100 {
            arena.step_tick();
        }
        let [x, _, z] = moved(&arena, mob, &place);
        assert!(x.hypot(z) > 0.5, "dug out, it walks on from {up} up: {x} {z}");
        assert!(stands(&arena, mob), "on the floor again");
        assert_eq!(state(&arena, mob).position.voxel()[1], floor);
    }
}

#[test]
fn a_mob_with_a_block_in_its_body_does_not_move_as_it_changes_tier() {
    for up in [0.0, 1.5] {
        let (mut arena, player, mob) = watched();
        let at = lay_in(&mut arena, mob, up);
        let place = state(&arena, mob).position;
        stays(&mut arena, mob, place, 3);
        let near = state(&arena, player);
        let far = arena.standing_at(400.0, 0.0);
        arena.sim.actors.get_mut(player).expect("player").state = far;
        stays(&mut arena, mob, place, ASK_AGAIN_TICKS + 3);
        assert!(matches!(tier_of(&arena, mob), Tier::Standing { .. }), "the reduced tier's, {up} up");
        // Its box is ready again, and the check it has to pass holds it where it is.
        arena.sim.actors.get_mut(player).expect("player").state = near;
        stays(&mut arena, mob, place, ASK_AGAIN_TICKS + 3);
        assert!(matches!(tier_of(&arena, mob), Tier::Standing { .. }), "not taken back with a block in it");
        fill(&mut arena, at, at, AIR);
        for _ in 0..2 * ASK_AGAIN_TICKS {
            arena.step_tick();
        }
        assert_eq!(tier_of(&arena, mob), Tier::Full, "dug out, {up} up");
        assert!(stands(&arena, mob));
    }
}

#[test]
fn a_block_laid_in_a_mob_in_the_air_on_the_very_tick_it_is_handed_over_holds_it() {
    // Laid before the tiers are assigned on the tick of the hand-over, and on the tick after, by when it falls there.
    for handed_over_first in [false, true] {
        let (mut arena, player, mob) = watched();
        lift(&mut arena, mob, 1.5);
        let far = arena.standing_at(400.0, 0.0);
        arena.sim.actors.get_mut(player).expect("player").state = far;
        if handed_over_first {
            arena.step_tick();
            assert!(falling(&arena, mob), "one tick hands it over");
        }
        lay_in(&mut arena, mob, 0.0);
        let place = state(&arena, mob).position;
        stays(&mut arena, mob, place, ASK_AGAIN_TICKS + 3);
        assert!(matches!(tier_of(&arena, mob), Tier::Standing { .. }), "handed over first: {handed_over_first}");
    }
}

#[test]
fn a_mob_dug_out_over_nothing_falls_at_once_and_takes_no_step_or_jump_from_the_air() {
    // A ledge against it, one voxel over its feet, which it would step onto, and two, which it would jump.
    for rise in [1, 2] {
        let (mut arena, _, mob) = watched();
        let radius =
            arena.shared.options.habitus_table.of(arena.sim.actors.get(mob).expect("mob").kind).expect("a kind").radius;
        let (cx, _) = arena.centre;
        let at = state(&arena, mob).position;
        let x = MorkPosition { chunk: [0; 3], offset: [0.0; 3] }.to(&at)[0];
        let flush = voxels(cx + 2) - radius - 0.01;
        arena.sim.actors.get_mut(mob).expect("mob").state.position =
            at.moved([flush - x, 0.0, 0.0]).expect("in the world");
        // Its feet three voxels over the floor.
        fill(&mut arena, [2, 1, -2], [5, 3 + rise, 2], block("stone"));
        let dug = lay_in(&mut arena, mob, voxels(3));
        hunting(&mut arena, mob, [4.0, 0.0]);
        let place = state(&arena, mob).position;
        stays(&mut arena, mob, place, 3);
        fill(&mut arena, dug, dug, AIR);
        arena.step_tick();
        let first = state(&arena, mob);
        assert!(!first.grounded && first.velocity[1] < 0.0, "rise {rise}: {first:?}");
        for tick in 0..60 {
            let [_, up, _] = moved(&arena, mob, &place);
            assert!(up < 0.0, "rise {rise}, tick {tick}: {up} m over where it was held");
            arena.step_tick();
        }
        assert!(stands(&arena, mob), "on the floor, rise {rise}");
    }
}

#[test]
fn a_hunting_mob_held_by_a_block_turns_remembers_and_forgets_as_before() {
    let (mut arena, _, mob) = watched();
    let quarry = hunting(&mut arena, mob, [0.0, 4.0]);
    let target = arena.sim.mobs.get(mob).expect("mob").target().expect("it was given one");
    let give_up = arena.sim.mobs.get(mob).expect("mob").hunt.expect("it hunts").give_up_ticks;
    lay_in(&mut arena, mob, 0.0);
    let place = state(&arena, mob).position;
    for tick in 1..give_up {
        stays(&mut arena, mob, place, 1);
        let held = arena.sim.mobs.get(mob).expect("mob").target();
        assert_eq!(held, Some(Target { handle: quarry, ticks_unseen: tick, ..target }), "tick {tick}");
        assert!(arena.sim.actors.get(mob).expect("mob").chasing);
    }
    assert_ne!(state(&arena, mob).yaw, EAST, "it has turned to where it heads");
    stays(&mut arena, mob, place, 1);
    assert_eq!(arena.sim.mobs.get(mob).expect("mob").target(), None, "given up");
}

#[test]
fn a_mob_that_flies_through_blocks_is_not_held_by_one() {
    let through = |kind: &mut KindContent| {
        wandering(kind);
        kind.habitus.fly_through = MorkFlight { able: 1, speed: 4.0, climb_speed: 4.0, acceleration: 40.0 };
    };
    let (mut arena, _, mob) = watched_with(|options| customize_kinds(options, [(HUNTER, through)]));
    hunting(&mut arena, mob, [0.0, 4.0]);
    arena.sim.actors.get_mut(mob).expect("mob").state.mode = MorkMovementMode::FlyThrough;
    lay_in(&mut arena, mob, 0.0);
    let place = state(&arena, mob).position;
    arena.step_tick();
    assert_eq!(tier_of(&arena, mob), Tier::Full);
    assert_ne!(state(&arena, mob).position, place);
}

#[test]
fn a_target_that_is_gone_in_the_middle_of_a_way_ends_it_that_tick() {
    let mut arena = unseen();
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    let quarry = hunting(&mut arena, mob, [3.0, 0.0]);
    for _ in 0..5 {
        arena.step_tick();
    }
    assert!(!way_of(&mut arena, mob).ahead().is_empty(), "half way");
    let at = state(&arena, mob).position;
    assert!(arena.sim.mobs.remove(quarry) && arena.sim.actors.despawn(quarry));
    arena.step_tick();
    assert_eq!(state(&arena, mob).position, at, "it takes no place more");
    assert_eq!(way_of(&mut arena, mob).ahead(), []);
    assert_eq!(arena.sim.mobs.get(mob).expect("mob").target(), None);
}

#[test]
fn a_new_mob_in_a_slot_has_no_way() {
    let mut arena = unseen();
    let old = arena.add_mob(HUNTER, 0.0, 0.0);
    send(&mut arena, old, [3.0, 0.0]);
    arena.step_tick();
    assert_ne!(way_of(&mut arena, old).ahead(), []);
    assert!(arena.sim.mobs.remove(old) && arena.sim.actors.despawn(old));
    arena.wait_out_the_hold();
    let new = arena.add_mob(HUNTER, -2.0, -2.0);
    assert_eq!(new.id, old.id, "the slot is taken again");
    assert_eq!(way_of(&mut arena, new), Way::NONE);
}

#[test]
fn a_kind_too_large_for_the_checks_stands_while_it_is_reduced() {
    // Four metres by four and four high: its check does not fit a tick's reads, so it waits for held ground, which
    // nobody wants here.
    let mut arena = Arena::bare_with(|options| {
        customize_kinds(
            options,
            [(WIDE, |kind: &mut KindContent| {
                (kind.habitus.radius, kind.habitus.height, kind.habitus.eye_height) = (2.0, 4.0, 3.0);
            })],
        );
    });
    floored(&mut arena);
    let wide = arena.add_mob(WIDE, 0.0, 0.0);
    let hunter = arena.add_mob(HUNTER, 0.0, 8.0);
    hunting(&mut arena, wide, [6.0, 0.0]);
    hunting(&mut arena, hunter, [6.0, 0.0]);
    let from = [wide, hunter].map(|mob| state(&arena, mob).position);
    for _ in 0..50 {
        arena.step_tick();
    }
    assert_eq!(state(&arena, wide).position, from[0]);
    assert!(moved(&arena, hunter, &from[1])[0] > 2.0, "one of a turn's size walks");
    assert!(matches!(tier_of(&arena, wide), Tier::Standing { allowance: Allowance::Held, .. }));
}

/// The ticks a player is given to take a mob back, or to give it up: residency's hold and load times are under it.
const CHANGES_WITHIN: u32 = 600;

#[test]
fn over_the_reach_and_back_a_mob_has_one_owner_each_tick() {
    let mut arena = unseen_with(|options| options.secret_seed = 7);
    let player = arena.add_player(0, -7.0, -7.0);
    let near = state(&arena, player);
    let far = {
        let mut far = near;
        far.position = far.position.moved([600.0, 0.0, 0.0]).expect("in the world");
        far
    };
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    let mut half_walked = 0;
    for turn in 0..30_u32 {
        let full = turn % 2 == 0;
        let mut ticks = 0;
        // Some more ticks in each tier, a different number each time.
        let mut after = 0;
        while after < 3 + turn % 11 {
            arena.sim.actors.get_mut(player).expect("player").state = if full { near } else { far };
            let before = state(&arena, mob).position;
            let had_way = !way_of(&mut arena, mob).ahead().is_empty();
            arena.step_tick();
            let [dx, _, dz] = moved(&arena, mob, &before);
            let step = dx.hypot(dz);
            // A hunter that sees the player runs at them, at 2 m/s.
            assert!(step <= 2.0 / 30.0 + 0.01, "turn {turn}: {step} m in a tick");
            assert!(!inside(&arena, mob), "turn {turn}");
            half_walked += u32::from(had_way && tier_of(&arena, mob) == Tier::Full);
            after += u32::from((tier_of(&arena, mob) == Tier::Full) == full);
            ticks += 1;
            assert!(ticks < CHANGES_WITHIN, "turn {turn}: the tier did not change");
        }
        if full {
            assert!(way_of(&mut arena, mob).ahead().is_empty(), "the full tier keeps none");
        }
    }
    assert!(half_walked > 0, "a way was broken off by a promotion");
}

#[test]
fn a_mob_that_slides_over_the_reach_and_back_keeps_what_it_remembers() {
    let mut arena = unseen_with(|options| {
        options.secret_seed = 7;
        customize_kinds(
            options,
            [(HUNTER, |kind: &mut KindContent| {
                kind.hunt.as_mut().expect("it hunts").give_up_s = 600.0;
                // So that the player who keeps it near is never seen.
                kind.sight.as_mut().expect("it sees").range_m = 0.1;
            })],
        );
    });
    // Across its way at a slant, and long enough that it is still sliding at the end.
    fill(&mut arena, [3, 1, -FLOOR], [3, 4, FLOOR], block("stone"));
    let player = arena.add_player(0, -7.0, -7.0);
    let near = state(&arena, player);
    let mut far = near;
    far.position = far.position.moved([600.0, 0.0, 0.0]).expect("in the world");
    let mob = arena.add_mob(HUNTER, 0.0, -18.0);
    hunting(&mut arena, mob, [12.0, 36.0]);
    let held = |arena: &Arena| arena.sim.mobs.get(mob).expect("mob").target().expect("it still hunts");
    let made = held(&arena);
    let from = state(&arena, mob).position;
    let (mut unseen, mut changes, mut was_full) = (0, 0, false);
    let mut full = true;
    for turn in 0..8_u32 {
        arena.sim.actors.get_mut(player).expect("player").state = if full { near } else { far };
        let (mut reduced, mut got_on) = (0_u16, 0.0);
        let mut after = 0;
        while after < 20 + turn % 5 {
            let z = moved(&arena, mob, &from)[2];
            arena.step_tick();
            unseen += 1;
            let now = held(&arena);
            assert_eq!(
                (now.handle, now.last_seen, now.ticks_unseen),
                (made.handle, made.last_seen, unseen),
                "turn {turn}, tick {unseen}"
            );
            assert!(!inside(&arena, mob), "turn {turn}");
            assert!(moved(&arena, mob, &from)[2] >= z, "turn {turn}: back along the wall");
            let is_full = tier_of(&arena, mob) == Tier::Full;
            if !is_full {
                reduced += 1;
                got_on += moved(&arena, mob, &from)[2] - z;
            }
            changes += u32::from(is_full != was_full);
            was_full = is_full;
            after += u32::from(is_full == full);
            assert!(unseen < u64::from(8 * CHANGES_WITHIN), "turn {turn}: the tier did not change");
        }
        // Half its pace along the wall on each of those ticks, which leaves it the ticks a change of tier costs.
        let due = f32::from(reduced) / 30.0;
        assert!(full || reduced >= 20 && got_on >= due, "turn {turn}: {got_on} m in {reduced} reduced ticks");
        full = !full;
    }
    assert!(changes >= 8, "over the reach and back: {changes}");
    let [x, _, z] = moved(&arena, mob, &from);
    assert!(x < 1.75 && z > 5.0 && z < 36.0, "slid along the wall, and is still on its way: {x}, {z}");
}

#[test]
fn a_far_wanderer_at_a_slanted_wall_ends_its_leg() {
    let mut arena = unseen();
    fill(&mut arena, [4, 1, -10], [4, 4, 10], block("stone"));
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    send(&mut arena, mob, [4.0, 3.0]);
    let from = state(&arena, mob).position;
    for _ in 0..60 {
        arena.step_tick();
        if !matches!(phase(&arena, mob), WanderPhase::Walking { .. }) {
            break;
        }
    }
    assert!(matches!(phase(&arena, mob), WanderPhase::Paused { .. }), "its leg is over: {:?}", phase(&arena, mob));
    // The wall is 1.45 m on, met 1.09 m across; a slide would carry it on towards 3.
    let [x, _, z] = moved(&arena, mob, &from);
    assert!(x > 1.3 && z < 1.2, "stopped where it met the wall: {x}, {z}");
}

/// A hunter of `walk_speed` at `start`, sent `by` metres at the wall east of it and, if `cornered`, at one south of
/// it too, and left there for 600 ticks. Its target and the place it heads for.
fn pressed(start: [f32; 2], walk_speed: f32, by: [f32; 2], cornered: bool) -> (Arena, ActorHandle, MorkPosition) {
    let mut arena = unseen_with(|options| {
        customize_kinds(
            options,
            [(HUNTER, |kind: &mut KindContent| {
                kind.hunt.as_mut().expect("it hunts").give_up_s = 600.0;
                kind.habitus.walk_speed = walk_speed;
            })],
        );
    });
    fill(&mut arena, [4, 1, -12], [4, 4, 12], block("stone"));
    if cornered {
        fill(&mut arena, [-12, 1, 4], [4, 4, 4], block("stone"));
    }
    let mob = arena.add_mob(HUNTER, start[0], start[1]);
    let goal = from_here(&arena, mob, by);
    send_after_nobody(&mut arena, mob, goal);
    for _ in 0..600 {
        arena.step_tick();
    }
    (arena, mob, goal)
}

/// Gives `mob` a target with no mind that it heads for `goal` after, so that every turn and read counted is the
/// mob's.
fn send_after_nobody(arena: &mut Arena, mob: ActorHandle, goal: MorkPosition) -> ActorHandle {
    let body = Actor::new(arena.shared.options.habitus_table.player_kind(), state(arena, mob));
    let quarry = arena.sim.actors.spawn(body).expect("actor room");
    let target = Target { handle: quarry, last_seen: goal, ticks_unseen: 0 };
    arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target = Some(target);
    quarry
}

/// The yaw that faces `goal` from `at`.
fn facing(at: MorkPosition, goal: MorkPosition) -> u16 {
    let [dx, _, dz] = at.to(&goal);
    crate::mobs::yaw_from_radians(dx.atan2(dz))
}

#[test]
fn a_hunter_with_nothing_left_to_walk_stands_facing_its_goal_and_asks_no_more_often() {
    const TICKS: u64 = 10 * ASK_AGAIN_TICKS;
    // Head on, and at a slant that it has slid to the end of.
    for by in [[4.0, 0.0], [4.0, 3.0]] {
        let (mut arena, mob, goal) = pressed([0.0, 0.0], 2.0, by, false);
        let at = state(&arena, mob).position;
        let before = arena.stats();
        for tick in 0..TICKS {
            arena.step_tick();
            assert_eq!((state(&arena, mob).position, state(&arena, mob).velocity), (at, [0.0; 3]), "tick {tick}");
            assert_eq!(way_of(&mut arena, mob).ahead(), [], "tick {tick}");
        }
        assert_eq!(state(&arena, mob).yaw, facing(at, goal), "by {by:?}: it faces its goal");
        let turns = arena.stats().reduced_turns - before.reduced_turns;
        assert_eq!(turns, TICKS / ASK_AGAIN_TICKS, "by {by:?}: a turn a way's length");
    }
}

/// A tick's walk into a wall that stays within the gap its face is kept at is taken, and set back by a later one.
#[test]
fn a_slow_hunter_pressed_on_a_wall_or_into_a_corner_stays_within_two_skins_of_one_place() {
    const TICKS: u64 = 10 * ASK_AGAIN_TICKS;
    for (start, walk_speed, by, cornered) in
        [([1.401, 0.0], 0.045, [2.6, 0.0], false), ([1.401, 1.401], 0.063_64, [2.6, 2.6], true)]
    {
        let (mut arena, mob, goal) = pressed(start, walk_speed, by, cornered);
        let first = state(&arena, mob).position;
        let before = arena.stats();
        for tick in 0..TICKS {
            let was = state(&arena, mob).position;
            arena.step_tick();
            let off = first.to(&state(&arena, mob).position);
            assert!(off.iter().all(|off| off.abs() <= 2.0 * SKIN), "by {by:?}, tick {tick}: {off:?} off");
            assert_eq!(state(&arena, mob).yaw, facing(was, goal), "by {by:?}, tick {tick}: it faces its goal");
        }
        let turns = arena.stats().reduced_turns - before.reduced_turns;
        assert!(turns <= TICKS / ASK_AGAIN_TICKS, "by {by:?}: {turns} turns");
    }
}

#[test]
fn a_hunter_whose_target_is_gone_on_the_tick_of_a_turn_keeps_its_yaw() {
    let mut arena = unseen();
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    arena.step_tick();
    let goal = from_here(&arena, mob, [4.0, 3.0]);
    let quarry = send_after_nobody(&mut arena, mob, goal);
    assert!(arena.sim.actors.despawn(quarry));
    let ran = arena.sim.ran;
    let Tier::Standing { ref mut ask_at, .. } = arena.sim.mobs.get_mut(mob).expect("mob").tier else {
        panic!("reduced")
    };
    *ask_at = ran;
    let yaw = state(&arena, mob).yaw;
    assert_ne!(yaw, facing(state(&arena, mob).position, goal), "or nothing would turn it");
    let turns = arena.stats().reduced_turns;
    arena.step_tick();
    assert_eq!(arena.stats().reduced_turns, turns + 1, "it has its turn");
    assert!(arena.sim.mobs.get(mob).expect("mob").target().is_none());
    assert_eq!(state(&arena, mob).yaw, yaw);
}

#[test]
fn a_reduced_mob_is_asked_no_route_and_pushes_no_hunter_that_is_stepped() {
    let course = |with_reduced: bool| {
        let mut arena = Arena::open();
        let player = arena.add_player(0, 5.0, 0.0);
        arena.settle();
        let last_seen = state(&arena, player).position;
        let target = Target { handle: player, last_seen, ticks_unseen: 0 };
        let full = arena.add_mob("mork.test:navigator", 0.0, 0.0);
        let other = arena.add_mob("mork.test:navigator", 0.0, 0.2);
        for mob in [full, other] {
            arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target = Some(target);
        }
        // Kept the reduced tier's by a turn that does not come.
        let held = Tier::Standing { ask_at: u64::MAX, allowance: Allowance::Turn };
        if with_reduced {
            let mob = arena.sim.mobs.get_mut(other).expect("mob");
            (mob.tier, mob.ready) = (held, true);
        } else {
            assert!(arena.sim.mobs.remove(other) && arena.sim.actors.despawn(other));
        }
        let routed = |arena: &Arena, mob: ActorHandle| {
            arena.sim.navigation.as_ref().expect("routes").pursuit(usize::from(mob.id)).is_some()
        };
        let mut states = Vec::new();
        for tick in 0..20 {
            arena.step_tick();
            states.push(state(&arena, full));
            assert!(!with_reduced || !routed(&arena, other), "tick {tick}: no route for a reduced mob");
        }
        assert!(routed(&arena, full), "the stepped one has one");
        assert!(!with_reduced || tier_of(&arena, other) == held);
        states
    };
    assert_eq!(course(true), course(false), "nothing pushes off it");
}

#[test]
fn ticks_of_walking_far_mobs_and_edits_about_them_allocate_nothing() {
    let mut arena = unseen_with(|options| options.content.capacity.actors = options.content.capacity.players + 30);
    let mobs: Vec<_> = (0..20_u8).map(|n| arena.add_mob(HUNTER, f32::from(n) - 10.0, 0.0)).collect();
    for &mob in &mobs {
        send(&mut arena, mob, [1.0, 8.0]);
    }
    arena.step_tick();
    let mut allocated = 0;
    for tick in 0..120 {
        let at = VoxelPos::new(arena.centre.0 + tick % 7, arena.floor_y + 1, arena.centre.1 + 6);
        let id = if tick % 2 == 0 { block("stone") } else { AIR };
        let _ = arena.sim.edit_for_test(at, id, &arena.shared);
        let before = mork_test_support::thread_allocations();
        arena.sim.run_tick(&arena.shared, u64::try_from(tick).expect("few") + 2);
        allocated += mork_test_support::thread_allocations() - before;
    }
    assert_eq!(allocated, 0);
    assert!(arena.stats().reduced_walked_mm > 10_000);
}

#[test]
fn a_block_laid_in_a_falling_mob_holds_it_until_it_is_dug() {
    let mut arena = unseen();
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    let state_of = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
    (state_of.position, state_of.grounded) = (state_of.position.moved([0.0, 4.0, 0.0]).expect("in the world"), false);
    for _ in 0..5 {
        arena.step_tick();
    }
    assert!(falling(&arena, mob));
    let [x, y, z] = state(&arena, mob).position.voxel();
    let (cx, cz) = arena.centre;
    let at = [x - cx, y - arena.floor_y + 1, z - cz];
    fill(&mut arena, at, at, block("stone"));
    let held = state(&arena, mob).position;
    for tick in 0..50 {
        arena.step_tick();
        assert_eq!(state(&arena, mob).position, held, "tick {tick}");
    }
    let turns = turns_after(&mut arena, |arena| fill(arena, at, at, AIR));
    assert_eq!(turns, 1, "digging gives it a turn");
    for _ in 0..90 {
        arena.step_tick();
    }
    assert!(!falling(&arena, mob) && stands(&arena, mob));
    assert!(moved(&arena, mob, &held)[1] < -1.0, "fallen on");
}

#[test]
fn a_mob_due_a_turn_that_it_is_not_served_stands() {
    let (mut arena, crowd) = a_stretched_round();
    arena.step_tick();
    arena.step_tick();
    // Ground coming to be held makes every mob near it due at once, more than a tick serves.
    let ran = arena.sim.ran;
    for &mob in &crowd {
        if let Tier::Standing { ref mut ask_at, .. } = arena.sim.mobs.get_mut(mob).expect("mob").tier {
            *ask_at = ran;
        }
    }
    let mut waited = 0;
    for tick in 0..5 {
        let before: Vec<_> = crowd.iter().map(|&mob| state(&arena, mob).position).collect();
        arena.step_tick();
        for (&mob, before) in crowd.iter().zip(&before) {
            let Tier::Standing { ask_at, .. } = tier_of(&arena, mob) else { continue };
            if ask_at < arena.sim.ran {
                waited += 1;
                assert_eq!(state(&arena, mob).position, *before, "tick {tick}");
                assert_eq!(state(&arena, mob).velocity, [0.0; 3], "told standing, tick {tick}");
            }
        }
    }
    assert!(waited > 100, "more were due than a tick serves: {waited}");
}

/// A wanderer whose pause is 6 ticks, its home to the west so that its next leg leads away from what is east.
fn short_pauses(arena: &mut Arena) -> ActorHandle {
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    let home = from_here(arena, mob, [-10.0, 0.0]);
    arena.sim.mobs.get_mut(mob).expect("mob").wander.as_mut().expect("it wanders").home = home;
    mob
}

/// The ticks, of the next `ticks`, on which `mob` moved.
fn moves_on(arena: &mut Arena, mob: ActorHandle, ticks: u32) -> Vec<u32> {
    (0..ticks)
        .filter(|_| {
            let before = state(arena, mob).position;
            arena.step_tick();
            state(arena, mob).position != before
        })
        .collect()
}

#[test]
fn a_pause_after_a_leg_stopped_at_once_or_timed_out_ends_when_it_says() {
    let short = |options: &mut crate::ServerOptions| {
        customize_kinds(
            options,
            [(HUNTER, |kind: &mut KindContent| {
                let wander = WanderContent { pace_m_per_s: PACE, pause_min_s: 0.2, pause_max_s: 0.2, radius_m: 4.0 };
                kind.wander = Some(wander);
            })],
        );
    };
    // Against a wall, sent into it: the body is 0.02 m short of the wall, less than a piece's 0.05 m, so the first
    // turn takes none, and six ticks of pause later it walks off.
    let mut arena = unseen_with(short);
    fill(&mut arena, [1, 1, -8], [1, 4, 8], block("stone"));
    let mob = short_pauses(&mut arena);
    send(&mut arena, mob, [3.0, 0.0]);
    let state_of = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
    state_of.position = state_of.position.moved([-0.07, 0.0, 0.0]).expect("in the world");
    let moves = moves_on(&mut arena, mob, 14);
    assert_eq!(moves.first(), Some(&6), "moved on ticks {moves:?}");
    // A leg whose time is up between turns: three places walked, then six ticks of pause and the turn after it.
    let mut arena = unseen_with(short);
    let mob = short_pauses(&mut arena);
    let goal = from_here(&arena, mob, [30.0, 0.0]);
    set_phase(&mut arena, mob, WanderPhase::Walking { goal, ticks_left: 3, best_dist_m: f32::MAX, stalled_ticks: 0 });
    let moves = moves_on(&mut arena, mob, 14);
    assert_eq!(moves.get(..4), Some(&[0, 1, 2, 10][..]), "moved on ticks {moves:?}");
}
