use std::ops::RangeInclusive;

use mork_core::movement::duration_ticks;
use mork_core::world::block::AIR;

use super::super::pursuit::{NAVIGATOR, face, remember_at};
use super::super::tests::*;
use super::super::*;
use crate::block::{test_block as block, test_shared};
use crate::stages::OBSTRUCTIONS_EVERY;
use crate::stats::MobState::{
    AtEmptyPlace, AtPlayer, Blocked, Far, HeldByPack, InAir, OnItsWay, UnderOrOver, WithoutTarget,
};

const HUNTER: &str = "mork.test:hunter";

/// The voxel column, from the arena's centre, that the glass stands in: 0.75 to 1.25 m from it.
const GLASS_X: i32 = 2;
/// Where a player stands behind the glass, and where a hunter is within reach of them with the glass between.
const BEHIND: f32 = 1.65;
const AT_THE_GLASS: f32 = 0.3;

/// Steps a tick; the states its mobs were counted in, one of each.
fn step(arena: &mut Arena) -> Vec<MobState> {
    let before = arena.stats().mob_states;
    arena.step_tick();
    let after = arena.stats().mob_states;
    let states: Vec<MobState> =
        MobState::ALL.into_iter().flat_map(|state| (before.of(state)..after.of(state)).map(move |_| state)).collect();
    assert_eq!(states.len(), arena.sim.mobs.count(), "every mob is in one state: {states:?}");
    states
}

/// The state of the one mob, a tick on.
fn state(arena: &mut Arena) -> MobState {
    let states = step(arena);
    assert_eq!(states.len(), 1);
    states[0]
}

fn stuck_ticks(arena: &Arena, mob: ActorHandle) -> u32 {
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    let options = &arena.shared.options;
    let ticks = duration_ticks(options.hunt_table.of(kind).expect("it hunts").stuck_s, options.content.tick_hz);
    u32::try_from(ticks).expect("a short time")
}

fn place(arena: &mut Arena, actor: ActorHandle, x: f32, z: f32) {
    let state = arena.standing_at(x, z);
    arena.sim.actors.get_mut(actor).expect("actor").state = state;
}

fn position(arena: &Arena, actor: ActorHandle) -> MorkPosition {
    arena.sim.actors.get(actor).expect("actor").state.position
}

fn wall(arena: &mut Arena, x: i32, of: MorkBlockId) {
    let (cx, cz) = arena.centre;
    for dz in -6..=6 {
        for dy in 1..=4 {
            let _ = arena.sim.edit(VoxelPos::new(cx + x, arena.floor_y + dy, cz + dz), of, &arena.shared);
        }
    }
}

/// A player at `x` and, once the arena has settled, a hunter at `from`.
fn course(x: f32, from: f32, glass: bool) -> (Arena, ActorHandle, ActorHandle) {
    let mut arena = Arena::open();
    let player = arena.add_player(0, x, 0.0);
    arena.settle();
    if glass {
        wall(&mut arena, GLASS_X, block("glass"));
    }
    let mob = arena.add_mob(HUNTER, from, 0.0);
    (arena, player, mob)
}

/// Steps the one mob until it is in `wanted`, through no state but `through`, within `limit` ticks.
fn step_to(arena: &mut Arena, wanted: MobState, through: &[MobState], limit: u32) -> u32 {
    for ticks in 1..=limit {
        let now = state(arena);
        if now == wanted {
            return ticks;
        }
        assert!(through.contains(&now), "{now:?} on the way to {wanted:?}");
    }
    panic!("never {wanted:?} within {limit} ticks");
}

fn stays(arena: &mut Arena, wanted: MobState, ticks: u32) {
    for tick in 0..ticks {
        assert_eq!(state(arena), wanted, "tick {tick}");
    }
}

#[test]
fn a_mob_that_holds_no_target_is_counted_apart() {
    // Past the hunter's range of sight.
    let (mut arena, player, _) = course(0.0, 0.0, false);
    let away = arena.standing_past_the_floor_at(-14.0, 0.0);
    arena.sim.actors.get_mut(player).expect("player").state = away;
    let stuck = 15;
    stays(&mut arena, WithoutTarget, 3 * stuck);
}

#[test]
fn a_hunter_at_a_player_in_sight_stays_so_for_as_long_as_it_stands_there() {
    let (mut arena, _, mob) = course(1.2, 0.0, false);
    let stuck = stuck_ticks(&arena, mob);
    step_to(&mut arena, AtPlayer, &[WithoutTarget], 8);
    stays(&mut arena, AtPlayer, 2 * stuck);
}

#[test]
fn a_hunter_that_stood_at_a_player_who_goes_behind_a_wall_is_blocked_only_stuck_s_after_it_set_off() {
    let (mut arena, _, mob) = course(BEHIND, AT_THE_GLASS, false);
    let stuck = stuck_ticks(&arena, mob);
    step_to(&mut arena, AtPlayer, &[WithoutTarget], 8);
    stays(&mut arena, AtPlayer, 2 * stuck);
    wall(&mut arena, GLASS_X, block("stone"));
    stays(&mut arena, OnItsWay, stuck);
    assert_eq!(state(&mut arena), Blocked);
}

#[test]
fn a_hunter_that_stood_at_a_player_is_on_its_way_from_the_first_tick_it_sets_off_across_open_ground() {
    let (mut arena, player, mob) = course(1.2, 0.0, false);
    let stuck = stuck_ticks(&arena, mob);
    step_to(&mut arena, AtPlayer, &[WithoutTarget], 8);
    stays(&mut arena, AtPlayer, 2 * stuck);
    place(&mut arena, player, 5.0, 0.0);
    step_to(&mut arena, OnItsWay, &[AtPlayer], 8);
    stays(&mut arena, OnItsWay, stuck);
}

/// A hunter whose place is `up` voxels above the floor it stands on, with nothing of the player in sight.
fn remembering(up: i32) -> (Arena, ActorHandle) {
    let (mut arena, player, mob) = course(0.0, 0.0, false);
    let away = arena.standing_past_the_floor_at(-14.0, 0.0);
    arena.sim.actors.get_mut(player).expect("player").state = away;
    remember_at(&mut arena, mob, player, [0, up, 0]);
    (arena, mob)
}

#[test]
fn at_its_place_across_the_height_says_under_or_over_from_an_empty_place() {
    // A voxel is 0.5 m and the hunter steps 0.6: one above its own is within its step, two are not.
    for (up, wanted) in [(1, AtEmptyPlace), (2, AtEmptyPlace), (3, UnderOrOver), (-1, UnderOrOver), (0, AtEmptyPlace)] {
        let (mut arena, mob) = remembering(up);
        let stuck = stuck_ticks(&arena, mob);
        stays(&mut arena, wanted, 2 * stuck);
    }
}

#[test]
fn a_hunter_under_a_player_it_sees_within_reach_with_nothing_between_is_at_them() {
    let (mut arena, player, _) = course(0.0, 0.0, false);
    let mut above = arena.standing_at(0.0, 0.0);
    above.position = above.position.moved([0.0, 1.0, 0.0]).expect("in world");
    // Held in the air above the hunter, so that they are seen there each tick.
    for _ in 0..8 {
        arena.sim.actors.get_mut(player).expect("player").state = above;
        let now = state(&mut arena);
        assert!(matches!(now, AtPlayer | WithoutTarget), "{now:?}");
    }
    arena.sim.actors.get_mut(player).expect("player").state = above;
    assert_eq!(state(&mut arena), AtPlayer);
}

#[test]
fn moving_within_reach_behind_glass_it_is_on_its_way_and_then_blocked_and_at_them_the_tick_the_glass_is_gone() {
    let (mut arena, player, mob) = course(BEHIND, -1.0, true);
    let stuck = stuck_ticks(&arena, mob);
    step_to(&mut arena, OnItsWay, &[WithoutTarget], 8);
    let behind = position(&arena, player);
    let reach = 1.5;
    let mut moving_within_reach = false;
    let mut blocked = false;
    for _ in 0..90 {
        let from = position(&arena, mob);
        let now = state(&mut arena);
        let [dx, _, dz] = position(&arena, mob).to(&behind);
        let walked = from.to(&position(&arena, mob))[0];
        moving_within_reach |= now == OnItsWay && dx.hypot(dz) < reach && walked > 0.0;
        assert!(now == OnItsWay || now == Blocked, "{now:?}");
        blocked = now == Blocked;
        if blocked {
            break;
        }
    }
    assert!(moving_within_reach, "it came within reach on its way");
    assert!(blocked, "and stood at the glass");
    stays(&mut arena, Blocked, stuck);
    wall(&mut arena, GLASS_X, AIR);
    assert_eq!(state(&mut arena), AtPlayer);
}

#[test]
fn the_log_takes_a_blocked_hunter_s_obstruction_from_ahead_and_from_the_line_to_a_player_within_reach() {
    // Within reach of a player it walks at along the glass, nothing stops its step: the line alone finds the glass.
    for (player_x, from, stops_it) in [(3.0, -0.5, true), (BEHIND, AT_THE_GLASS, false)] {
        let mut arena = Arena::open_with(|options| options.stage_ticks = 100);
        arena.add_player(0, player_x, 0.0);
        arena.settle();
        wall(&mut arena, GLASS_X, block("glass"));
        let mob = arena.add_mob(HUNTER, from, 0.0);
        assert!(arena.shared.stats.record_stages());
        step_to(&mut arena, Blocked, &[WithoutTarget, OnItsWay], 90);
        stays(&mut arena, Blocked, 2 * u32::try_from(OBSTRUCTIONS_EVERY).expect("a few ticks"));
        let log = arena.shared.stats.take_stages().expect("recording");
        let kept = log.obstructions();
        let glass = arena.centre.0 + GLASS_X;
        assert!(!kept.is_empty(), "from {from} m");
        assert!(
            kept.iter().all(|seen| seen.mob == mob && seen.voxel.x == glass && seen.tick % OBSTRUCTIONS_EVERY == 0),
            "from {from} m: {kept:?}"
        );
        assert_eq!(kept.iter().any(|seen| seen.voxel.y == arena.floor_y + 1), stops_it, "from {from} m: {kept:?}");
        // Blocked, it stands where it was left.
        let at = arena.sim.actors.get(mob).expect("mob").state.position;
        let last = kept.last().expect("one");
        assert_eq!(last.body, at, "from {from} m");
    }
}

#[test]
fn a_hunter_out_of_reach_of_the_glass_is_stopped_by_it_and_blocked() {
    let (mut arena, _, mob) = course(3.0, -0.5, true);
    let stuck = stuck_ticks(&arena, mob);
    step_to(&mut arena, Blocked, &[WithoutTarget, OnItsWay], 90);
    stays(&mut arena, Blocked, stuck);
}

/// A hunter that takes 30 m/s², and a player out of its reach, behind glass.
fn hunter_of_30() -> (Arena, ActorHandle) {
    let mut actors = test_shared().actors().clone();
    actors.kinds.get_mut(HUNTER).expect("a test kind").habitus.ground_acceleration = 30.0;
    let habitus = actors.habitus_table();
    let mut arena = Arena::open_with(|options| options.habitus_table = habitus);
    arena.add_player(0, 3.0, 0.0);
    arena.settle();
    wall(&mut arena, GLASS_X, block("glass"));
    let mob = arena.add_mob(HUNTER, AT_THE_GLASS, 0.0);
    (arena, mob)
}

/// Steps the hunter from `x`, moving at `speed` towards its player, anew on every tick until long past `stuck_s`,
/// each step ending with no speed, `moved` metres on. The state it comes to; on the way it is in that one, on its
/// way or without a target.
fn pinned(arena: &mut Arena, mob: ActorHandle, x: f32, speed: f32, moved: RangeInclusive<f32>) -> MobState {
    let stuck = stuck_ticks(arena, mob);
    let from = arena.standing_at(x, 0.0);
    let mut states = Vec::new();
    for _ in 0..3 * stuck {
        arena.sim.actors.get_mut(mob).expect("mob").state = ActorState { velocity: [speed, 0.0, 0.0], ..from };
        let now = state(arena);
        states.push(now);
        let after = &arena.sim.actors.get(mob).expect("mob").state;
        let by = from.position.to(&after.position)[0];
        // One without a target wishes for nothing yet.
        assert!(
            now == WithoutTarget || after.velocity.iter().all(|&along| along == 0.0) && moved.contains(&by),
            "velocity {:?}, moved {by} m",
            after.velocity
        );
    }
    let last = *states.last().expect("ticks");
    assert!(states.iter().all(|&now| now == last || matches!(now, WithoutTarget | OnItsWay)), "{states:?}");
    last
}

#[test]
fn a_hunter_turned_about_onto_a_wall_within_the_tick_is_blocked_by_it() {
    let (mut arena, mob) = hunter_of_30();
    // A centimetre short of the glass and backing at 0.3 m/s: the step turns it to 0.7 m/s, which the glass stops.
    assert_eq!(pinned(&mut arena, mob, 0.44, -0.3, 0.005..=0.011), Blocked);
}

#[test]
fn a_hunter_whose_speed_against_its_wish_slows_to_nothing_is_not_blocked_by_a_wall_it_does_not_touch() {
    let (mut arena, mob) = hunter_of_30();
    // 1 m/s, which its 30 m/s² at 30 Hz take to exactly nothing, and no further.
    assert_eq!(pinned(&mut arena, mob, AT_THE_GLASS, -1.0, 0.0..=0.0), HeldByPack);
}

#[test]
fn a_hunter_stopped_behind_while_it_still_backs_is_not_blocked_by_a_wall_ahead() {
    let (mut arena, mob) = hunter_of_30();
    wall(&mut arena, -1, block("stone"));
    // A centimetre off the stone and backing at 2 m/s, which the stone stops; the glass is within a voxel ahead.
    assert_eq!(pinned(&mut arena, mob, 0.06, -2.0, -0.011..=-0.005), HeldByPack);
}

#[test]
fn in_the_air_at_a_wall_it_is_in_the_air_and_it_is_stuck_anew_from_where_it_landed() {
    let (mut arena, _, mob) = course(BEHIND, AT_THE_GLASS, true);
    let stuck = stuck_ticks(&arena, mob);
    step_to(&mut arena, Blocked, &[WithoutTarget, OnItsWay], 90);
    let state_of_mob = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
    state_of_mob.position = state_of_mob.position.moved([0.0, 0.3, 0.0]).expect("in world");
    state_of_mob.grounded = false;
    assert_eq!(state(&mut arena), InAir);
    step_to(&mut arena, OnItsWay, &[InAir], 30);
    // The tick it landed on began its sample, so it is stuck again that many ticks on.
    stays(&mut arena, OnItsWay, stuck - 1);
    assert_eq!(state(&mut arena), Blocked);
}

#[test]
fn a_hunter_a_block_in_its_body_holds_is_blocked() {
    let mut arena = Arena::open_with(|options| options.stage_ticks = 100);
    let player = arena.add_player(0, 0.0, 0.0);
    arena.settle();
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    let away = arena.standing_past_the_floor_at(-14.0, 0.0);
    arena.sim.actors.get_mut(player).expect("player").state = away;
    let place = remember_at(&mut arena, mob, player, [6, 1, 0]);
    let stuck = stuck_ticks(&arena, mob);
    // The full tier has it, on open ground; then a block is put in its back, with nothing ahead of it.
    assert_eq!(state(&mut arena), OnItsWay);
    let [x, _, _] = position(&arena, mob).to(&place);
    assert!(x > 2.0, "far from its place still: {x} m");
    let (cx, cz) = arena.centre;
    let held_voxel = VoxelPos::new(cx - 1, arena.floor_y + 1, cz);
    let _ = arena.sim.edit(held_voxel, block("stone"), &arena.shared);
    assert!(arena.shared.stats.record_stages());
    step_to(&mut arena, Blocked, &[OnItsWay], stuck + 1);
    stays(&mut arena, Blocked, stuck.max(2 * u32::try_from(OBSTRUCTIONS_EVERY).expect("a few ticks")));
    let log = arena.shared.stats.take_stages().expect("recording");
    assert_eq!(log.obstructions_dropped(), 0);
    let kept = log.obstructions();
    assert!(!kept.is_empty(), "the log holds the block that held the hunter");
    let at = position(&arena, mob);
    assert!(
        kept.iter().all(|seen| {
            seen.mob == mob && seen.voxel == held_voxel && seen.body == at && seen.tick % OBSTRUCTIONS_EVERY == 0
        }),
        "{kept:?}"
    );
}

#[test]
fn a_sample_is_left_by_stuck_m_across_wherever_in_the_world_it_is() {
    // At the world's middle, over a chunk's edge, and where the whole numbers of the sample wrap.
    for voxel_x in [31, -1, (1 << 20) - 1] {
        let at = MorkPosition::of_voxel_centre([voxel_x, 64, 0]);
        let by = |x: f32, y: f32| at.moved([x, y, 0.0]).expect("in world");
        let mut sample = Sample::NONE;
        assert_eq!(sample.stood_for(&at, 10, 0.3), 0);
        assert_eq!(sample.stood_for(&by(0.29, 2.0), 17, 0.3), 7, "height is not across, from {voxel_x}");
        assert_eq!(sample.stood_for(&by(-0.29, 0.0), 18, 0.3), 8, "from {voxel_x}");
        assert_eq!(sample.stood_for(&by(0.31, 0.0), 19, 0.3), 0, "from {voxel_x}");
        assert_eq!(sample.stood_for(&by(0.4, 0.0), 21, 0.3), 2, "and from the new place, from {voxel_x}");
    }
}

#[test]
fn a_new_target_starts_the_sample_anew() {
    let (mut arena, player, mob) = course(BEHIND, AT_THE_GLASS, true);
    let stuck = stuck_ticks(&arena, mob);
    step_to(&mut arena, Blocked, &[WithoutTarget, OnItsWay], 90);
    // The hunter turns to the player from another it held, without a tick of standing anywhere between.
    let other = arena.add_player(1, -3.0, 3.0);
    let out = arena.standing_past_the_floor_at(-14.0, 0.0);
    arena.sim.actors.get_mut(other).expect("player").state = out;
    remember_at(&mut arena, mob, other, [3, 1, 0]);
    assert_eq!(state(&mut arena), OnItsWay);
    assert_eq!(arena.sim.mobs.get(mob).expect("mob").target().map(|held| held.handle), Some(player));
    stays(&mut arena, OnItsWay, stuck - 1);
    assert_eq!(state(&mut arena), Blocked);
}

#[test]
fn a_change_of_tier_starts_the_sample_anew() {
    let (mut arena, _, mob) = course(BEHIND, AT_THE_GLASS, true);
    let stuck = stuck_ticks(&arena, mob);
    step_to(&mut arena, Blocked, &[WithoutTarget, OnItsWay], 90);
    let stand = |arena: &mut Arena, ask_at| {
        arena.sim.mobs.get_mut(mob).expect("mob").tier = Tier::Standing { ask_at, allowance: Allowance::Turn };
    };
    stand(&mut arena, u64::MAX);
    stays(&mut arena, Far, 3);
    stand(&mut arena, 0);
    step_to(&mut arena, OnItsWay, &[Far], 8);
    stays(&mut arena, OnItsWay, stuck - 1);
    assert_eq!(state(&mut arena), Blocked);
}

#[test]
fn a_player_gone_from_behind_the_glass_leaves_it_knowing_only_the_place_it_saw_them_at() {
    let (mut arena, player, mob) = course(BEHIND, AT_THE_GLASS, true);
    step_to(&mut arena, Blocked, &[WithoutTarget, OnItsWay], 90);
    let seen_at = position(&arena, player);
    let out = arena.standing_past_the_floor_at(-14.0, 0.0);
    arena.sim.actors.get_mut(player).expect("player").state = out;
    // Unseen, it walks at the place, within reach of it and stopped by the glass. It counts as stuck until it has
    // got `stuck_m` from where it stood, so it is held by no one for the tick or two it takes to get to the glass.
    for _ in 0..30 {
        assert_ne!(state(&mut arena), AtPlayer);
    }
    assert_eq!(state(&mut arena), Blocked);
    assert_eq!(arena.sim.mobs.get(mob).expect("mob").target().map(|held| held.last_seen), Some(seen_at));
    wall(&mut arena, GLASS_X, AIR);
    step_to(&mut arena, AtEmptyPlace, &[OnItsWay, Blocked, HeldByPack], 40);
}

#[test]
fn between_looks_the_line_is_to_the_place_it_saw_and_not_to_where_the_player_is() {
    let mut arena = Arena::open_with(|options| options.content.world.look_every_ticks = 30);
    let player = arena.add_player(0, BEHIND, 0.0);
    arena.settle();
    wall(&mut arena, GLASS_X, block("glass"));
    arena.add_mob(HUNTER, AT_THE_GLASS, 0.0);
    arena.step_to_look(player);
    step_to(&mut arena, Blocked, &[OnItsWay], 29);
    // To the hunter's side of the glass, within reach and nothing between: it learns of it at the next look.
    place(&mut arena, player, -0.6, 0.0);
    let mut ticks = 0;
    while !arena.looks_next(player) {
        assert_eq!(state(&mut arena), Blocked, "before the look, {ticks} ticks on");
        ticks += 1;
    }
    assert!(ticks > 0, "a tick ran between the move and the look");
    assert_eq!(state(&mut arena), AtPlayer);
}

#[test]
fn a_hunter_its_pack_holds_is_held_by_it_and_not_blocked() {
    // The hunter, spaced as the navigator is, and no kind routes: a route's push is left out, and a route turns
    // the one that holds it off the line the two stand on.
    let mut actors = test_shared().actors().clone();
    let spacing = actors.kinds[NAVIGATOR].spacing;
    actors.kinds.get_mut(HUNTER).expect("a test kind").spacing = spacing;
    for kind in actors.kinds.values_mut() {
        kind.navigation = None;
    }
    let hunt = actors.hunt_table();
    let mut arena = Arena::open_with(|options| options.hunt_table = hunt);
    let player = arena.add_player(0, 2.3, 0.0);
    arena.settle();
    // The one in front is not pushed, so it stands where its reach ends, and the hunter behind is pushed from it.
    let front = arena.add_mob("mork.test:unseparated_navigator", 0.6, 0.0);
    let at = position(&arena, player);
    face(&mut arena, front, &at);
    let back = arena.add_mob(HUNTER, 0.1, 0.0);
    let stuck = stuck_ticks(&arena, back);
    let mut states = Vec::new();
    for _ in 0..4 * stuck {
        states = step(&mut arena);
        assert!(!states.contains(&Blocked), "no block is near: {states:?}");
    }
    states.sort_by_key(|&state| state as usize);
    assert_eq!(states, [AtPlayer, HeldByPack]);
}

#[test]
fn a_hunter_uses_its_kinds_arrive_m_to_stop_and_judge_under_or_over() {
    use mork_core::content::HuntContent;

    let shared = test_shared();
    let kind = shared.actors().kind_number(HUNTER).expect("hunter");
    let habitus_table = shared.actors().habitus_table();
    let habitus = habitus_table.of(kind).expect("habitus");
    let ground = Residency::new(1, 1, 1, 1, (1, 1), 1, 1, &shared.blocks().table());
    let at = MorkPosition::of_voxel_centre([0, 8, 0]);
    let actor = ActorState { position: at, velocity: [0.0; 3], grounded: true, ..ActorState::default() };
    let custom = 0.8;
    let hunt = HuntContent { arrive_m: custom, ..shared.actors().hunt_table().of(kind).expect("it hunts") };

    let same_level = at.moved([0.6, 0.0, 0.0]).expect("in world");
    let farther = at.moved([0.9, 0.0, 0.0]).expect("in world");
    let above = at.moved([0.6, 2.0, 0.0]).expect("in world");
    let below_open = at.moved([0.6, -2.0, 0.0]).expect("in world");

    // 0.6 m is past 0.25 m but within the kind's 0.8 m `arrive_m`.
    assert_eq!(super::straight_to_remembered(habitus, custom, &actor, &same_level, &ground, None).forward, 0);
    assert_ne!(super::straight_to_remembered(habitus, custom, &actor, &farther, &ground, None).forward, 0);
    assert_eq!(super::straight_to_seen(habitus, custom, &actor, &above, &ground, None).forward, 0);
    // Over an open way down within `arrive_m`, it walks on rather than stopping.
    assert_ne!(super::straight_to_remembered(habitus, custom, &actor, &below_open, &ground, None).forward, 0);

    let stepped = |place, arrive_m| super::Stepped {
        habitus,
        hunt: HuntContent { arrive_m, ..hunt },
        tried: [0.0; 3],
        after: actor,
        intent: MoveInput::default(),
        place,
        in_sight: false,
        reset_sample: false,
        held: false,
    };
    assert_eq!(super::state_of(&stepped(same_level, custom), false, &ground), AtEmptyPlace);
    assert_eq!(super::state_of(&stepped(same_level, 0.25), false, &ground), OnItsWay);
    assert_eq!(super::state_of(&stepped(above, custom), false, &ground), UnderOrOver);
    assert_eq!(super::state_of(&stepped(above, 0.25), false, &ground), OnItsWay);
}
