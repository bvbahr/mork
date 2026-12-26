use mork_core::content::{BashContent, KindContent, ServerBashContent, SharedContent};
use mork_core::movement::overlaps_solid;
use mork_core::protocol::{ActorWire, Deed, LastDeed, Message};
use mork_core::world::block::AIR;
use mork_core::world::coords::{ChunkPos, VOXEL_METRES, VoxelPos};
use mork_core::world::store::{SavedChunk, generated_chunk};
use mork_core::world::worldgen::surface_height;

use super::super::damage::Hit;
use super::super::pursuit::{boundary_offset, remember_at, standing_voxel};
use super::super::states::{Stepped, between};
use super::super::tests::*;
use super::super::*;
use crate::block::{test_block as block, test_shared};
use crate::stats::MobState::{AtPlayer, Blocked, Far, InAir, OnItsWay, StuckUnobstructed, UnderOrOver, WithoutTarget};

const HUNTER: &str = "mork.test:hunter";

/// The voxel column, from the arena's centre, that a wall stands in: 0.75 to 1.25 m from it.
const WALL_X: i32 = 2;
/// Where a player stands behind a wall, and where a hunter a little short of it stands.
const BEHIND: f32 = 1.65;
const SHORT_OF_IT: f32 = 0.3;

/// The wind-up of a test hunter's swing: six ticks at 30 Hz, and no longer than its interval.
const WINDUP_S: f32 = 0.2;
const WINDUP: u64 = 6;

fn bash_of(strength: u32, interval_s: f32) -> BashContent {
    BashContent { strength, interval_s, windup_s: WINDUP_S.min(interval_s) }
}

/// An arena whose hunters bash as `bash` says, its server's bounds as `tune` leaves them.
fn arena_of(bash: BashContent, tune: impl FnOnce(&mut ServerBashContent)) -> Arena {
    Arena::open_with(|options| {
        customize_hunter(options, |hunter| hunter.bash = Some(bash));
        tune(options.content.world.bash.as_mut().expect("the test content bounds bashing"));
    })
}

/// An arena whose hunters bash with `strength` every `interval_s`, its server's bounds as `tune` leaves them.
fn bashing_with(strength: u32, interval_s: f32, tune: impl FnOnce(&mut ServerBashContent)) -> Arena {
    arena_of(bash_of(strength, interval_s), tune)
}

fn bashing(strength: u32, interval_s: f32) -> Arena {
    bashing_with(strength, interval_s, |_| {})
}

/// A wall one voxel thick and five high, `half` voxels to each side of the centre.
fn wall(arena: &mut Arena, half: i32, of: MorkBlockId) {
    let (cx, cz) = arena.centre;
    for dz in -half..=half {
        for dy in 1..=5 {
            let _ = arena.sim.edit(VoxelPos::new(cx + WALL_X, arena.floor_y + dy, cz + dz), of, &arena.shared);
        }
    }
}

/// The voxel of the wall `up` over the floor and `across` from the centre.
fn in_wall(arena: &Arena, up: i32, across: i32) -> VoxelPos {
    VoxelPos::new(arena.centre.0 + WALL_X, arena.floor_y + up, arena.centre.1 + across)
}

/// The wall's voxels, each as its height over the floor and its offset across.
fn wall_voxels(half: i32) -> impl Iterator<Item = (i32, i32)> {
    (1..=5).flat_map(move |up| (-half..=half).map(move |across| (up, across)))
}

fn broken(arena: &Arena, half: i32) -> Vec<(i32, i32)> {
    let gone = |&(up, across): &(i32, i32)| arena.sim.store.voxel(in_wall(arena, up, across)).block() == AIR;
    wall_voxels(half).filter(gone).collect()
}

/// The damaged voxels of the wall and what each has taken.
fn damaged(arena: &Arena, half: i32) -> Vec<((i32, i32), u32)> {
    let damage = &arena.sim.bashing.as_ref().expect("a kind bashes").damage;
    wall_voxels(half)
        .map(|(up, across)| ((up, across), damage.taken(in_wall(arena, up, across), arena.sim.ran)))
        .filter(|&(_, taken)| taken > 0)
        .collect()
}

/// The state of the one mob, a tick on.
fn state(arena: &mut Arena) -> MobState {
    let before = arena.stats().mob_states;
    arena.step_tick();
    let after = arena.stats().mob_states;
    let mut counted = MobState::ALL.into_iter().filter(|&state| after.of(state) > before.of(state));
    let state = counted.next().expect("the mob is in a state");
    assert_eq!(counted.next(), None, "one mob");
    state
}

fn target(arena: &Arena, mob: ActorHandle) -> Option<Target> {
    arena.sim.mobs.get(mob).expect("mob").target()
}

fn position(arena: &Arena, actor: ActorHandle) -> MorkPosition {
    arena.sim.actors.get(actor).expect("actor").state.position
}

fn hits(arena: &Arena) -> u64 {
    arena.stats().bash_hits
}

/// The metres `mob` moves across the floor in the tick `run`, with what that tick's state and hits were.
fn moved_and_hit(arena: &mut Arena, mob: ActorHandle) -> (f32, MobState, u64) {
    let (from, before) = (position(arena, mob), hits(arena));
    let state = state(arena);
    let [dx, _, dz] = from.to(&position(arena, mob));
    (dx.hypot(dz), state, hits(arena) - before)
}

/// Steps until a hit is dealt, within `limit` ticks; the tick of it.
fn step_to_hit(arena: &mut Arena, limit: u64) -> u64 {
    let before = hits(arena);
    for _ in 0..limit {
        arena.step_tick();
        if hits(arena) > before {
            return arena.sim.ran;
        }
    }
    panic!("no hit within {limit} ticks");
}

/// A player moved out of every sight and hearing, far past the floor.
fn gone(arena: &mut Arena, player: ActorHandle) {
    let away = arena.standing_past_the_floor_at(-14.0, 0.0);
    arena.sim.actors.get_mut(player).expect("player").state = away;
}

/// A hunter short of a wall of `of`, remembering a place beyond it, the player out of sight.
fn at_a_wall(mut arena: Arena, of: MorkBlockId) -> (Arena, ActorHandle, ActorHandle) {
    let player = arena.add_player(0, -4.0, 0.0);
    arena.settle();
    wall(&mut arena, 12, of);
    gone(&mut arena, player);
    let mob = arena.add_mob(HUNTER, SHORT_OF_IT, 0.0);
    remember_at(&mut arena, mob, player, [6, 1, 0]);
    (arena, player, mob)
}

#[test]
fn a_server_none_of_whose_kinds_bashes_holds_nothing_for_it() {
    assert!(Arena::open().sim.bashing.is_none());
    assert!(bashing(1, 1.0).sim.bashing.is_some());
}

#[test]
fn moving_within_reach_behind_glass_it_hits_nothing_and_once_stopped_the_glass_on_its_line_goes() {
    let mut arena = bashing(20, 0.1);
    let player = arena.add_player(0, BEHIND, 0.0);
    arena.settle();
    wall(&mut arena, 6, block("glass"));
    let mob = arena.add_mob(HUNTER, -1.0, 0.0);
    let behind = position(&arena, player);
    let mut moving_within_reach = false;
    let mut at_them = false;
    for _ in 0..150 {
        let (moved, now, dealt) = moved_and_hit(&mut arena, mob);
        let [dx, _, dz] = position(&arena, mob).to(&behind);
        moving_within_reach |= now == OnItsWay && moved > 0.01 && dx.hypot(dz) < 1.5;
        assert!(dealt == 0 || now == Blocked, "a hit while {now:?}");
        assert!(dealt == 0 || moved <= 0.01, "a hit while moving {moved} m");
        at_them = now == AtPlayer;
        if at_them {
            break;
        }
    }
    assert!(moving_within_reach, "it came within reach on its way");
    assert!(at_them, "and got a clear line");
    // The line to the place crosses the wall at the middle of its body, 0.9 m up, and only that glass goes.
    assert_eq!(broken(&arena, 6), [(2, 0)]);
}

#[test]
fn a_hunter_that_slides_off_the_wall_that_held_it_hits_at_most_once_within_its_first_15_cm() {
    // At the zombie's interval, and set off on the tick before its next hit is due.
    let (mut arena, player, mob) = at_a_wall(bashing(1, 1.0), block("brick"));
    step_to_hit(&mut arena, 60);
    for _ in 1..30 {
        arena.step_tick();
    }
    let held = position(&arena, mob);
    remember_at(&mut arena, mob, player, [4, 1, 8]);
    let (mut slid, mut held_and_moving, mut dealt_in_all) = (0.0, 0, 0);
    for _ in 0..45 {
        let (moved, now, dealt) = moved_and_hit(&mut arena, mob);
        let [dx, _, dz] = held.to(&position(&arena, mob));
        slid = dx.hypot(dz);
        held_and_moving += u32::from(now == Blocked && moved > 0.01);
        dealt_in_all += dealt;
        assert!(dealt == 0 || slid <= 0.15, "a hit {slid} m on from where it was held, {now:?}");
    }
    assert!(dealt_in_all <= 1, "{dealt_in_all} hits");
    assert!(held_and_moving > 0, "it was still counted as held on a tick that it moved");
    assert!(slid > 1.0, "it slid off, {slid} m");
}

#[test]
fn a_hunter_held_at_a_wall_and_moved_to_and_fro_each_tick_hits_once_each_interval() {
    let (mut arena, player, mob) = at_a_wall(bashing(1, 1.0), block("brick"));
    let first = step_to_hit(&mut arena, 60);
    let (mut began_on, mut hit_on) = (Vec::new(), Vec::new());
    for tick in 0..90 {
        // A place to one side and then the other, so that each step takes it two centimetres along the wall, as the
        // push of a pack does.
        remember_at(&mut arena, mob, player, [6, 1, if tick % 2 == 0 { 2 } else { -3 }]);
        let (moved, now, dealt) = moved_and_hit(&mut arena, mob);
        assert!((0.015..0.03).contains(&moved) && now == Blocked, "moved {moved} m, {now:?}");
        if swung(&arena, mob) == Some(arena.sim.ran) {
            began_on.push(arena.sim.ran - first);
        }
        if dealt > 0 {
            hit_on.push(arena.sim.ran - first);
        }
    }
    assert_eq!((began_on, hit_on), (vec![30 - WINDUP, 60 - WINDUP, 90 - WINDUP], vec![30, 60, 90]));
}

#[test]
fn a_swing_whose_hunter_slides_away_before_it_lands_misses() {
    // The zombie's wind-up, long enough that a hunter set off as it begins is no longer blocked at its end.
    let slow = BashContent { windup_s: 0.45, ..bash_of(1, 1.0) };
    let (mut arena, player, mob) = at_a_wall(arena_of(slow, |_| {}), block("brick"));
    let began = step_to_swing(&mut arena, mob, 60);
    let held = position(&arena, mob);
    remember_at(&mut arena, mob, player, [4, 1, 8]);
    while arena.sim.ran < began + 14 {
        arena.step_tick();
    }
    let [dx, _, dz] = held.to(&position(&arena, mob));
    assert!(dx.hypot(dz) > 0.3, "it slid away, {} m", dx.hypot(dz));
    assert_eq!((hits(&arena), damaged(&arena, 12)), (0, vec![]));
}

#[test]
fn a_hunter_in_the_air_and_one_whose_wall_went_this_tick_hit_nothing() {
    let (mut arena, _, mob) = at_a_wall(bashing(1, 0.04), block("brick"));
    step_to_hit(&mut arena, 60);
    for _ in 0..3 {
        step_to_hit(&mut arena, 2);
    }
    let held = arena.sim.actors.get(mob).expect("mob").state;
    let airborne = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
    (airborne.position, airborne.grounded) = (held.position.moved([0.0, 0.3, 0.0]).expect("in world"), false);
    let before = hits(&arena);
    assert_eq!(state(&mut arena), InAir);
    assert_eq!(hits(&arena), before);

    arena.sim.actors.get_mut(mob).expect("mob").state = held;
    for _ in 0..40 {
        arena.step_tick();
    }
    assert!(hits(&arena) > before, "back at the wall it hits again");
    wall(&mut arena, 12, AIR);
    let before = hits(&arena);
    arena.step_tick();
    assert_eq!(hits(&arena), before, "nothing holds it");
}

#[test]
fn it_hits_once_each_interval_and_only_the_blocks_its_body_needs_gone_go() {
    let (mut arena, _, mob) = at_a_wall(bashing(40, 0.5), block("wood"));
    let first = step_to_hit(&mut arena, 60);
    assert_eq!(step_to_hit(&mut arena, 60), first + 15, "half a second on at 30 Hz");
    let through = f32::from(u8::try_from(WALL_X).expect("small")) * 0.5 + 0.6;
    let start = arena.standing_at(0.0, 0.0).position;
    for _ in 0..600 {
        arena.step_tick();
        if start.to(&position(&arena, mob))[0] > through {
            break;
        }
    }
    assert!(start.to(&position(&arena, mob))[0] > through, "through the wall");
    let gone = broken(&arena, 12);
    // A body 0.6 m wide and 1.8 m high on the middle of a voxel is in three columns and four rows.
    assert!(!gone.is_empty() && gone.iter().all(|&(up, across)| up <= 4 && across.abs() <= 1), "{gone:?}");
    assert_eq!(arena.stats().edits_by_cause[EditCause::Bash as usize], gone.len() as u64);
}

#[test]
fn two_at_one_wall_finish_the_block_already_damaged_first() {
    let (mut arena, player, first) = at_a_wall(bashing(10, 1.0), block("wood"));
    let second = arena.add_mob(HUNTER, SHORT_OF_IT, 0.5);
    remember_at(&mut arena, second, player, [6, 1, 1]);
    for _ in 0..40 {
        arena.step_tick();
        if hits(&arena) > 0 {
            break;
        }
    }
    assert_eq!(hits(&arena), 2, "both on the one tick");
    let _ = first;
    assert_eq!(damaged(&arena, 12), [((2, 0), 20)], "the second adds to what the first did");
}

#[test]
fn a_block_broken_on_a_tick_still_stands_for_the_mobs_after_and_is_hit_once() {
    let mut arena = bashing(1000, 1.0);
    let player = arena.add_player(0, -4.0, 0.0);
    arena.settle();
    gone(&mut arena, player);
    // One wooden block at the head, which a jump clears nothing of, is all that stands in the way of two hunters on
    // one place.
    let only = in_wall(&arena, 4, 0);
    arena.sim.edit(only, block("wood"), &arena.shared).expect("room").expect("laid");
    let second = [(); 2].map(|()| {
        let mob = arena.add_mob(HUNTER, SHORT_OF_IT, 0.0);
        remember_at(&mut arena, mob, player, [6, 1, 0]);
        mob
    })[1];
    let (mut held_at, mut blocked) = (position(&arena, second), 0);
    for _ in 0..60 {
        held_at = position(&arena, second);
        blocked = arena.stats().mob_states.of(Blocked);
        arena.step_tick();
        if hits(&arena) > 0 {
            break;
        }
    }
    assert_eq!(hits(&arena), 1, "the block due to break is not hit again");
    assert_eq!(arena.stats().mob_states.of(Blocked), blocked + 2, "both were stopped by it on that tick");
    assert_eq!(position(&arena, second), held_at, "and the second's step still was");
    assert_eq!(arena.sim.store.voxel(only).block(), AIR, "gone once the tick's mobs had stepped");
    arena.step_tick();
    assert_ne!(position(&arena, second), held_at, "and on it goes");
}

#[test]
fn a_hunter_a_block_in_its_body_holds_hits_that_block() {
    let mut arena = bashing(1000, 0.04);
    let player = arena.add_player(0, -4.0, 0.0);
    arena.settle();
    gone(&mut arena, player);
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    remember_at(&mut arena, mob, player, [6, 1, 0]);
    assert_eq!(state(&mut arena), OnItsWay);
    // In its back, with nothing ahead of it.
    let inside = VoxelPos::new(arena.centre.0 - 1, arena.floor_y + 1, arena.centre.1);
    arena.sim.edit(inside, block("stone"), &arena.shared).expect("room").expect("laid");
    step_to_hit(&mut arena, 60);
    assert_eq!(arena.sim.store.voxel(inside).block(), AIR);
    assert_eq!(arena.stats().edits_by_cause[EditCause::Bash as usize], 1);
}

/// Where a hunter stands a centimetre clear of the face of a wall a voxel to its side, as a step it stopped leaves
/// it: its body is wider than the half voxel from the centre to that face.
const CLEAR_OF_THE_SIDE: f32 = VOXEL_METRES / 2.0 - 0.3 - 0.01;

/// What the block `mob` would hit is, clear of a wall to its side after a step its wish stopped on z, and on x too
/// where `along_x`, the speed it kept along x, is none; the wish pushed two metres that way for two metres on, with
/// `place` metres from it where it remembers its target.
fn pushed_target(
    arena: &mut Arena,
    mob: ActorHandle,
    along_x: f32,
    place: [f32; 3],
    in_sight: bool,
) -> Option<VoxelPos> {
    pushed_target_with(arena, mob, along_x, place, in_sight, None)
}

fn pushed_target_with(
    arena: &mut Arena,
    mob: ActorHandle,
    along_x: f32,
    place: [f32; 3],
    in_sight: bool,
    arrive_m: Option<f32>,
) -> Option<VoxelPos> {
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    let options = &arena.shared.options;
    let habitus = options.habitus_table.of(kind).expect("habitus");
    let mut after = arena.standing_at(0.0, CLEAR_OF_THE_SIDE);
    after.velocity = [along_x, 0.0, 0.0];
    assert!(!overlaps_solid(habitus, &after.position, &arena.sim.residency), "no block holds it");
    let pushed = after.position.moved([2.0, 0.0, 2.0]).expect("in world");
    let mut hunt = options.hunt_table.of(kind).expect("it hunts");
    if let Some(custom) = arrive_m {
        hunt.arrive_m = custom;
    }
    let stepped = Stepped {
        habitus,
        hunt,
        tried: [1.0, 0.0, 1.0],
        after,
        intent: steer_towards(&after.position, &pushed, 0.0, after.yaw),
        place: after.position.moved(place).expect("in world"),
        in_sight,
        reset_sample: false,
        held: false,
        blocked_plant: None,
    };
    match arena.sim.bash_target(&stepped, Blocked, super::PlantAhead::Unchecked, 10) {
        Some(super::BashTarget::Block(at)) => Some(at),
        _ => None,
    }
}

/// A hunter on the arena's centre beside a wall of wood a voxel to its side, along the x axis.
fn beside_a_wall() -> (Arena, ActorHandle) {
    let mut arena = bashing(10, 1.0);
    arena.add_player(0, -4.0, 0.0);
    arena.settle();
    let (cx, cz) = arena.centre;
    for dx in -2..=2 {
        for dy in 1..=4 {
            let at = VoxelPos::new(cx + dx, arena.floor_y + dy, cz + 1);
            arena.sim.edit(at, block("wood"), &arena.shared).expect("room").expect("laid");
        }
    }
    let mob = arena.add_mob(HUNTER, 0.0, CLEAR_OF_THE_SIDE);
    (arena, mob)
}

#[test]
fn a_hunter_pushed_into_a_side_wall_does_not_hit_it_for_a_place_that_does_not_lie_that_way() {
    let (mut arena, mob) = beside_a_wall();
    for across in [0.0, 0.2, -2.0] {
        assert_eq!(pushed_target(&mut arena, mob, 1.0, [4.0, 0.0, across], false), None, "{across} m across");
    }
    assert!(pushed_target(&mut arena, mob, 1.0, [4.0, 0.0, 2.0], false).is_some(), "it lies that way");
    // A wider kind `arrive_m` ignores an axis nearer than it, even past 0.25 m.
    assert_eq!(pushed_target_with(&mut arena, mob, 1.0, [4.0, 0.0, 0.5], false, Some(0.8)), None);
    assert!(pushed_target_with(&mut arena, mob, 1.0, [4.0, 0.0, 0.9], false, Some(0.8)).is_some());
}

#[test]
fn a_hunter_stopped_in_a_corner_short_of_an_unseen_place_near_on_both_axes_hits_a_wall_of_it() {
    let mut arena = bashing(10, 1.0);
    let player = arena.add_player(0, -4.0, 0.0);
    arena.settle();
    gone(&mut arena, player);
    let (cx, cz) = arena.centre;
    for along in -1..=1 {
        for dy in 1..=4 {
            for (dx, dz) in [(along, 1), (1, along)] {
                let at = VoxelPos::new(cx + dx, arena.floor_y + dy, cz + dz);
                arena.sim.edit(at, block("brick"), &arena.shared).expect("room");
            }
        }
    }
    let mob = arena.add_mob(HUNTER, CLEAR_OF_THE_SIDE, CLEAR_OF_THE_SIDE);
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    let arrive_m = arena.shared.options.hunt_table.of(kind).expect("it hunts").arrive_m;
    // Farther than a hunter walks to, though neither axis alone is.
    assert!(0.2_f32.hypot(0.2) > arrive_m);
    let last_seen = position(&arena, mob).moved([0.2, 0.0, 0.2]).expect("in world");
    arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target =
        Some(Target { handle: player, last_seen, ticks_unseen: 0 });
    step_to_hit(&mut arena, 60);
}

#[test]
fn a_hunter_pushed_aside_behind_a_window_hits_the_pane_and_not_a_damaged_block_at_its_side() {
    let (mut arena, mob) = beside_a_wall();
    let pane = in_wall(&arena, 2, 0);
    arena.sim.edit(pane, block("glass"), &arena.shared).expect("room").expect("laid");
    let side = VoxelPos::new(arena.centre.0, arena.floor_y + 2, arena.centre.1 + 1);
    let wood = test_shared().toughness()[usize::from(block("wood"))];
    let damage = &mut arena.sim.bashing.as_mut().expect("a kind bashes").damage;
    assert_eq!(damage.hit(side, 10, wood, arena.sim.ran), Hit::Damaged);
    // Ahead, and aside by more than a hunter walks to.
    for across in [0.0, 0.3] {
        assert_eq!(pushed_target(&mut arena, mob, 1.0, [1.4, 0.0, across], true), Some(pane), "{across} m across");
    }
}

#[test]
fn a_player_moving_unseen_behind_the_wall_changes_no_hit_and_no_step() {
    let course = |behind: bool| {
        let (mut arena, player, mob) = at_a_wall(bashing(20, 0.2), block("wood"));
        let place = target(&arena, mob).expect("remembers").last_seen;
        let mut trace = Vec::new();
        for tick in 0..90_u32 {
            if behind {
                let across = if tick % 20 < 10 { 5.0 } else { 6.0 };
                let state = arena.standing_at(3.0, across);
                arena.sim.actors.get_mut(player).expect("player").state = state;
            }
            arena.step_tick();
            assert_eq!(target(&arena, mob).expect("kept by its hits").last_seen, place, "tick {tick}");
            trace.push((position(&arena, mob), damaged(&arena, 12), broken(&arena, 12)));
        }
        assert!(!trace.last().expect("ticks").2.is_empty(), "blocks broke");
        trace
    };
    assert_eq!(course(true), course(false));
}

#[test]
fn hits_that_damage_keep_the_target_hits_that_do_not_let_it_go_and_arriving_ends_it() {
    // Wood's threshold is 9.
    for (strength, keeps) in [(10, true), (9, false)] {
        let (mut arena, _, mob) = at_a_wall(bashing(strength, 0.5), block("wood"));
        // Twice what it remembers an unseen target for.
        for _ in 0..120 {
            arena.step_tick();
        }
        assert!(hits(&arena) >= 2, "strength {strength}");
        assert_eq!(target(&arena, mob).is_some(), keeps, "strength {strength}");
        assert_eq!(damaged(&arena, 12).is_empty(), !keeps, "strength {strength}");
    }
    let (mut arena, _, mob) = at_a_wall(bashing(80, 0.1), block("wood"));
    for _ in 0..600 {
        arena.step_tick();
        if target(&arena, mob).is_none() {
            break;
        }
    }
    assert_eq!(target(&arena, mob), None, "it got there, saw no one, and gave up");
    let [x, _, _] = position(&arena, mob).to(&standing_voxel(&arena, [6, 1, 0]));
    assert!(x.abs() < 1.6, "at the place: {x} m");
}

/// Puts `mob` in the far tier until `near` asks for it back.
fn far(arena: &mut Arena, mob: ActorHandle) {
    arena.sim.mobs.get_mut(mob).expect("mob").tier = Tier::Standing { ask_at: u64::MAX, allowance: Allowance::Turn };
}

fn near(arena: &mut Arena, mob: ActorHandle) {
    arena.sim.mobs.get_mut(mob).expect("mob").tier = Tier::Standing { ask_at: 0, allowance: Allowance::Turn };
}

#[test]
fn a_siege_goes_on_over_the_reach_and_back_and_ends_if_its_memory_does_out_there() {
    let (mut arena, _, mob) = at_a_wall(bashing(10, 1.5), block("wood"));
    // Far first: no hit, and the place is kept. The wall's edits, which would wake a far mob, are taken up first.
    arena.step_tick();
    far(&mut arena, mob);
    let place = target(&arena, mob).expect("remembers").last_seen;
    for _ in 0..20 {
        assert_eq!(state(&mut arena), Far);
    }
    assert_eq!(hits(&arena), 0, "a far mob hits nothing");
    near(&mut arena, mob);
    let first = step_to_hit(&mut arena, 60);
    let held = damaged(&arena, 12);

    far(&mut arena, mob);
    let unseen = target(&arena, mob).expect("remembers").ticks_unseen;
    for _ in 0..5 {
        assert_eq!(state(&mut arena), Far);
    }
    let out = target(&arena, mob).expect("remembers");
    assert_eq!((out.last_seen, out.ticks_unseen), (place, unseen + 5), "kept, and counting");
    assert_eq!((hits(&arena), damaged(&arena, 12)), (1, held), "the damage is kept");
    near(&mut arena, mob);
    let second = step_to_hit(&mut arena, 60);
    assert!(second >= first + 45, "due again only {} ticks on, not {}", 45, second - first);

    far(&mut arena, mob);
    for _ in 0..70 {
        arena.step_tick();
    }
    near(&mut arena, mob);
    for _ in 0..60 {
        let now = state(&mut arena);
        assert!(matches!(now, WithoutTarget | Far), "{now:?}");
    }
    assert_eq!(target(&arena, mob), None, "no target from nowhere");
    assert_eq!(hits(&arena), 2);
}

/// Hunters at a wall of glass that a hit breaks, `count` of them side by side and swinging in step, where a tick may
/// break one block.
fn in_step_at_glass<const N: usize>(interval_s: f32) -> (Arena, [ActorHandle; N]) {
    let arena = bashing_with(20, interval_s, |bounds| bounds.breaks_per_tick = 1);
    let (mut arena, player, first) = at_a_wall(arena, block("glass"));
    let mut mobs = [first; N];
    for (mob, across) in mobs.iter_mut().skip(1).zip([-2.0, 2.0]) {
        *mob = arena.add_mob(HUNTER, SHORT_OF_IT, across);
        #[allow(clippy::cast_possible_truncation)] // a few voxels
        remember_at(&mut arena, *mob, player, [6, 1, (across * 2.0) as i32]);
    }
    (arena, mobs)
}

fn step_until(arena: &mut Arena, tick: u64) {
    while arena.sim.ran < tick {
        arena.step_tick();
    }
}

#[test]
fn a_tick_breaks_no_more_than_its_cap_and_the_rest_break_in_the_ticks_after() {
    let (mut arena, mobs) = in_step_at_glass::<3>(0.5);
    let landed = step_to_hit(&mut arena, 60);
    for waited in 0..3 {
        step_until(&mut arena, landed + waited);
        let made = usize::try_from(waited + 1).expect("a few");
        assert_eq!((hits(&arena), broken(&arena, 12).len()), (waited + 1, made), "one a tick, {waited} ticks on");
    }
    for mob in mobs {
        assert_eq!(swung(&arena, mob), Some(landed - WINDUP), "no new swing while one waits");
    }
    // The next of each lands an interval after the tick its last did land on, so the three stay a tick apart.
    for (mob, waited) in mobs.into_iter().zip(0..) {
        step_until(&mut arena, landed + waited + 15 - WINDUP);
        assert_eq!(swung(&arena, mob), Some(landed + waited + 15 - WINDUP), "{waited} ticks behind");
    }
    step_until(&mut arena, landed + 14);
    assert_eq!(hits(&arena), 3, "no hunter's two hits are closer than the interval");
    for waited in 0..3 {
        step_until(&mut arena, landed + 15 + waited);
        assert_eq!(hits(&arena), 4 + waited, "{waited} ticks behind");
    }
}

#[test]
fn a_waiting_swing_whose_hunter_is_no_longer_blocked_misses_and_deals_nothing_later() {
    // An interval longer than the 15 ticks a hunter takes to be blocked again, so that it is what holds the next back.
    let (mut arena, [_, second]) = in_step_at_glass::<2>(1.0);
    let landed = step_to_hit(&mut arena, 60);
    let held = arena.sim.actors.get(second).expect("mob").state;
    let airborne = &mut arena.sim.actors.get_mut(second).expect("mob").state;
    (airborne.position, airborne.grounded) = (held.position.moved([0.0, 0.3, 0.0]).expect("in world"), false);
    arena.step_tick();
    assert_eq!(hits(&arena), 1, "asked again on the next tick, and missed");
    arena.sim.actors.get_mut(second).expect("mob").state = held;
    // The pane on its line, four voxels to the side.
    let its_own = |arena: &Arena| broken(arena, 12).iter().filter(|&&(_, at)| at == -4).count();
    let began = step_to_swing(&mut arena, second, 60);
    assert_eq!(began, landed + 1 + 30 - WINDUP, "an interval after the tick it was last asked on");
    step_until(&mut arena, began + WINDUP - 1);
    assert_eq!(its_own(&arena), 0, "nothing of the missed swing is left to deal");
    step_until(&mut arena, began + WINDUP + 1);
    assert_eq!(its_own(&arena), 1, "its next swing deals");
}

#[test]
fn a_swing_that_waits_with_a_windup_of_the_whole_interval_is_neither_lost_nor_doubled() {
    let (mut arena, [first, second]) = in_step_at_glass::<2>(WINDUP_S);
    let landed = step_to_hit(&mut arena, 60);
    assert_eq!(hits(&arena), 1);
    assert_eq!(swung(&arena, second), Some(landed - WINDUP), "none begins while one waits");
    step_until(&mut arena, landed + 1);
    assert_eq!(hits(&arena), 2, "the swing that waited");
    assert_eq!(swung(&arena, first), Some(landed + 1));
    step_until(&mut arena, landed + 2);
    assert_eq!(swung(&arena, second), Some(landed + 2), "after the pane it broke is gone");
    for (tick, dealt) in [(6, 2), (7, 3), (8, 4)] {
        step_until(&mut arena, landed + tick);
        assert_eq!(hits(&arena), dealt, "{tick} ticks on");
    }
}

/// The record of `mob` among what the client of seat 0 receives of the next tick.
fn received(arena: &mut Arena, mob: ActorHandle) -> Option<ActorWire> {
    arena.tick += 1;
    arena.sim.run_tick(&arena.shared, arena.tick);
    let outbox = &arena.shared.lanes[0].outbox;
    let mut found = None;
    while let Some(datagram) = outbox.pop() {
        if let Some(Message::Actors { actors, .. } | Message::ActorsPart { actors, .. }) =
            Message::decode(datagram.as_slice())
        {
            found = found.or_else(|| actors.into_iter().find(|actor| actor.id == mob.id));
        }
    }
    found
}

#[test]
fn a_client_receives_a_swing_in_the_tick_it_begins_though_its_hunter_is_not_told_every_tick() {
    let mut arena = Arena::open_with(|options| {
        customize_hunter(options, |hunter| hunter.bash = Some(bash_of(10, 1.0)));
        // One place for every tick, which the other player takes.
        options.content.world.told.others_every_tick = 1;
        // No word is old enough to repeat: what comes between turns comes for a swing.
        options.content.world.told.close_turn_ticks = 1000;
    });
    let player = arena.add_player(0, BEHIND, 0.0);
    let _ = arena.add_player(1, BEHIND, 0.5);
    arena.settle();
    wall(&mut arena, 12, block("brick"));
    let mob = arena.add_mob(HUNTER, SHORT_OF_IT, 0.0);
    remember_at(&mut arena, mob, player, [4, 1, 0]);

    let mut unheard = 0;
    for _ in 0..90 {
        let record = received(&mut arena, mob);
        unheard += u32::from(record.is_none());
        if swung(&arena, mob) == Some(arena.sim.ran) {
            let told = record.expect("told in the tick the swing begins").last_deed;
            assert_eq!(told, Some(LastDeed::aged(Deed::Bash, 0)));
            assert!(unheard > 0, "the hunter waits for a turn or a repeat");
            let heard = arena.sim.ran;
            assert_eq!(step_to_hit(&mut arena, 60), heard + WINDUP, "the client has the whole wind-up to see it");
            return;
        }
    }
    panic!("no swing");
}

/// The tick the swing `mob` was last told began, `None` before its first.
fn swung(arena: &Arena, mob: ActorHandle) -> Option<u64> {
    let done = arena.sim.actors.get(mob).expect("mob").last_deed?;
    assert_eq!(done.deed, Deed::Bash);
    Some(done.tick)
}

/// Steps until `mob` begins a swing it had not, within `limit` ticks; the tick it is told to have begun.
fn step_to_swing(arena: &mut Arena, mob: ActorHandle, limit: u64) -> u64 {
    let before = swung(arena, mob);
    for _ in 0..limit {
        arena.step_tick();
        if swung(arena, mob) != before {
            let began = swung(arena, mob).expect("a swing");
            assert_eq!(began, arena.sim.ran, "told on the tick it begins");
            return began;
        }
    }
    panic!("no swing within {limit} ticks");
}

#[test]
fn a_swing_is_told_as_it_begins_and_hits_a_windup_later() {
    let (mut arena, _, mob) = at_a_wall(bashing(10, 1.0), block("brick"));
    let began = step_to_swing(&mut arena, mob, 60);
    assert_eq!(hits(&arena), 0, "nothing is dealt as a swing begins");
    assert_eq!(step_to_hit(&mut arena, 60), began + WINDUP);
    assert_eq!(step_to_swing(&mut arena, mob, 60), began + 30, "the next an interval after the first");
    assert_eq!(step_to_hit(&mut arena, 60), began + 30 + WINDUP);
}

#[test]
fn a_swing_whose_hunter_is_not_blocked_as_it_lands_misses_and_the_next_keeps_the_interval() {
    let (mut arena, _, mob) = at_a_wall(bashing(10, 1.0), block("brick"));
    let began = step_to_swing(&mut arena, mob, 60);
    while arena.sim.ran < began + WINDUP - 1 {
        arena.step_tick();
    }
    let held = arena.sim.actors.get(mob).expect("mob").state;
    let airborne = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
    (airborne.position, airborne.grounded) = (held.position.moved([0.0, 0.3, 0.0]).expect("in world"), false);
    assert_eq!(state(&mut arena), InAir);
    assert_eq!(arena.sim.ran, began + WINDUP);
    assert_eq!((hits(&arena), damaged(&arena, 12)), (0, vec![]));

    arena.sim.actors.get_mut(mob).expect("mob").state = held;
    assert_eq!(step_to_swing(&mut arena, mob, 60), began + 30, "a swing that missed counts to the interval");
    assert_eq!(step_to_hit(&mut arena, 60), began + 30 + WINDUP);
}

#[test]
fn a_windup_of_the_whole_interval_begins_the_next_swing_as_one_lands_but_none_at_a_block_due_to_break() {
    let (mut arena, _, mob) = at_a_wall(bashing(10, WINDUP_S), block("brick"));
    let first = step_to_hit(&mut arena, 60);
    assert_eq!(swung(&arena, mob), Some(first), "the next begins on the tick one lands");
    assert_eq!(step_to_hit(&mut arena, 60), first + WINDUP);

    let (mut arena, _, mob) = at_a_wall(bashing(1000, WINDUP_S), block("glass"));
    let first = step_to_hit(&mut arena, 60);
    assert_eq!(broken(&arena, 12).len(), 1);
    assert_eq!(swung(&arena, mob), Some(first - WINDUP), "none at the pane that hit broke");
}

#[test]
fn a_hunter_that_turns_far_loses_the_swing_under_way() {
    // A wind-up of the whole interval, 18 ticks, so that the swing would still be to land after the 15 a hunter takes
    // to be stuck again; and both short of the two seconds the test hunter remembers its target for.
    let slow = BashContent { windup_s: 0.6, ..bash_of(10, 0.6) };
    let (mut arena, _, mob) = at_a_wall(arena_of(slow, |_| {}), block("brick"));
    let began = step_to_swing(&mut arena, mob, 60);
    far(&mut arena, mob);
    assert_eq!(state(&mut arena), Far);
    near(&mut arena, mob);
    assert_eq!(step_to_swing(&mut arena, mob, 60), began + 18);
    assert_eq!(hits(&arena), 0, "the swing it was far in dealt nothing");
    assert_eq!(step_to_hit(&mut arena, 60), began + 36);
}

#[test]
fn any_edit_of_a_damaged_voxel_forgets_its_damage() {
    let (mut arena, _, mob) = at_a_wall(bashing(10, 5.0), block("wood"));
    step_to_hit(&mut arena, 60);
    far(&mut arena, mob);
    let [((up, across), 10)] = damaged(&arena, 12)[..] else { panic!("{:?}", damaged(&arena, 12)) };
    let at = in_wall(&arena, up, across);
    assert_eq!(arena.sim.edit(at, block("wood"), &arena.shared), Ok(None));
    assert_eq!(damaged(&arena, 12).len(), 1, "nothing changed");
    arena.sim.edit(at, block("stone"), &arena.shared).expect("room").expect("changed");
    arena.sim.edit(at, block("wood"), &arena.shared).expect("room").expect("changed");
    assert_eq!(damaged(&arena, 12), []);
}

#[test]
fn damage_wears_off_damage_lasts_s_after_the_hit() {
    let arena = bashing_with(10, 5.0, |bounds| bounds.damage_lasts_s = 1);
    let (mut arena, _, mob) = at_a_wall(arena, block("wood"));
    // The tick the hit was dealt in, which is over.
    let hit = step_to_hit(&mut arena, 60) - 1;
    far(&mut arena, mob);
    while arena.sim.ran < hit + 29 {
        arena.step_tick();
    }
    assert_eq!(damaged(&arena, 12).len(), 1, "29 ticks on");
    arena.step_tick();
    assert_eq!(damaged(&arena, 12), [], "a second on");
}

#[test]
fn a_full_damage_table_forgets_the_block_hit_longest_ago_and_counts_it() {
    let arena = bashing_with(10, 5.0, |bounds| bounds.damaged_blocks = 1);
    let (mut arena, player, _) = at_a_wall(arena, block("wood"));
    let other = arena.add_mob(HUNTER, SHORT_OF_IT, 3.0);
    remember_at(&mut arena, other, player, [6, 1, 6]);
    for _ in 0..40 {
        arena.step_tick();
    }
    assert_eq!((hits(&arena), damaged(&arena, 12).len()), (2, 1));
    assert_eq!(arena.stats().bash_damage_forgotten, 1);
}

#[test]
fn a_block_a_full_store_keeps_stays_and_each_refusal_is_counted() {
    let mut arena = Arena::bare_with(|options| {
        customize_hunter(options, |hunter| hunter.bash = Some(bash_of(1_000_000, 0.5)));
    });
    // Deep in the ground, a corridor that ends at a chunk's edge, so the rock at its end is as generated.
    let end = boundary_offset(&arena);
    let surface = surface_height(arena.sim.store.terrain_seed(), arena.centre.0 + end, arena.centre.1);
    arena.floor_y = surface - 20;
    arena.lay([end - 6, 1, -2], [end - 1, 5, 2], |_| AIR);
    arena.lay([end - 6, 1, 6], [end - 4, 5, 8], |_| AIR);
    let half = |voxels: i32| f32::from(i16::try_from(voxels).expect("near")) * 0.5;
    let player = arena.add_player(0, half(end - 5), 3.5);
    arena.settle();
    let mob = arena.add_mob(HUNTER, half(end - 2), 0.0);
    remember_at(&mut arena, mob, player, [end + 4, 1, 0]);
    let rock: Vec<VoxelPos> = (1..=5)
        .flat_map(|up| (-2..=2).map(move |across| (up, across)))
        .map(|(up, across)| VoxelPos::new(arena.centre.0 + end, arena.floor_y + up, arena.centre.1 + across))
        .collect();
    let before: Vec<MorkBlockId> = rock.iter().map(|&at| arena.sim.store.voxel(at).block()).collect();
    assert!(before.iter().all(|&id| id != AIR), "solid rock at the end: {before:?}");
    assert_eq!(arena.sim.store.edited_state(rock[0].chunk()), None, "as generated");
    // Fill what is left of the store with chunks far away.
    let generated = generated_chunk(arena.sim.store.worldgen(), arena.sim.store.terrain_seed(), ChunkPos::new(0, 0, 0));
    for far in 0.. {
        let chunk = SavedChunk { pos: ChunkPos::new(100 + far, 0, 0), version: 1, blocks: generated.clone() };
        if arena.sim.store.restore(&chunk).is_err() {
            break;
        }
    }
    for _ in 0..90 {
        arena.step_tick();
    }
    let stats = arena.stats();
    assert!(stats.bash_hits >= 2, "{}", stats.bash_hits);
    assert_eq!(stats.bash_breaks_refused, stats.bash_hits);
    assert_eq!(stats.edits_by_cause[EditCause::Bash as usize], 0);
    assert_eq!(rock.iter().map(|&at| arena.sim.store.voxel(at).block()).collect::<Vec<_>>(), before);
}

/// The test kind that takes the pack's push as the game's zombie does.
const SPACED: &str = "mork.test:spaced_steerer";

/// A square of `of`, `half` voxels to each side of the centre, in the voxels `up` over the floor.
fn layer(arena: &mut Arena, up: i32, half: i32, of: MorkBlockId) {
    let (cx, cz) = arena.centre;
    for dx in -half..=half {
        for dz in -half..=half {
            let _ = arena.sim.edit(VoxelPos::new(cx + dx, arena.floor_y + up, cz + dz), of, &arena.shared);
        }
    }
}

/// The blocks of the layer `up` over the floor that are air, of those `half` voxels to each side of the centre, each
/// as its offsets from the centre.
fn holes(arena: &Arena, up: i32, half: i32) -> Vec<(i32, i32)> {
    let (cx, cz) = arena.centre;
    let gone = |&(dx, dz): &(i32, i32)| {
        arena.sim.store.voxel(VoxelPos::new(cx + dx, arena.floor_y + up, cz + dz)).block() == AIR
    };
    (-half..=half).flat_map(|dx| (-half..=half).map(move |dz| (dx, dz))).filter(gone).collect()
}

/// The columns of a body 0.6 m wide on the middle of the centre voxel.
fn under_the_body() -> Vec<(i32, i32)> {
    (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (dx, dz))).collect()
}

/// The place `up` metres over the arena's floor at its centre, which `mob` is made to remember `player` at.
fn remember_over(arena: &mut Arena, mob: ActorHandle, player: ActorHandle, up: f32) -> MorkPosition {
    let place = standing_voxel(arena, [0, 1, 0]).moved([0.0, up, 0.0]).expect("in world");
    arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target =
        Some(Target { handle: player, last_seen: place, ticks_unseen: 0 });
    place
}

/// The state of a body standing `up` metres over the arena's floor at its centre.
fn lifted(arena: &Arena, up: f32) -> ActorState {
    let mut state = arena.standing_at(0.0, 0.0);
    state.position = state.position.moved([0.0, up, 0.0]).expect("in world");
    state
}

/// How far over the arena's floor `actor` stands.
fn height(arena: &Arena, actor: ActorHandle) -> f32 {
    arena.standing_at(0.0, 0.0).position.to(&position(arena, actor))[1]
}

/// The blocks `lay` lays, and on the arena's centre, `at` metres over its floor, a hunter remembering a place `place`
/// metres over it, the player out of sight.
fn above_or_below(
    mut arena: Arena,
    lay: impl FnOnce(&mut Arena),
    at: f32,
    place: f32,
) -> (Arena, ActorHandle, ActorHandle) {
    let player = arena.add_player(0, -4.0, 0.0);
    arena.settle();
    lay(&mut arena);
    gone(&mut arena, player);
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    let state = lifted(&arena, at);
    arena.sim.actors.get_mut(mob).expect("mob").state = state;
    remember_over(&mut arena, mob, player, place);
    (arena, player, mob)
}

#[test]
fn under_its_place_it_breaks_the_lowest_blocks_over_its_head_until_none_is_within_reach() {
    // Two layers, 2.5 and 3 m over the floor, with the place on top of them.
    let lay = |arena: &mut Arena| {
        layer(arena, 6, 3, block("wood"));
        layer(arena, 7, 3, block("wood"));
    };
    let (mut arena, _, _) = above_or_below(bashing(1000, 0.04), lay, 0.0, 3.5);
    // A damaged block in the upper layer, which section 2's order would put first were the two offered together.
    let damaged = VoxelPos::new(arena.centre.0, arena.floor_y + 7, arena.centre.1);
    let wood = test_shared().toughness()[usize::from(block("wood"))];
    let damage = &mut arena.sim.bashing.as_mut().expect("a kind bashes").damage;
    assert_eq!(damage.hit(damaged, 10, wood, arena.sim.ran), Hit::Damaged);
    step_to_hit(&mut arena, 60);
    assert_eq!(holes(&arena, 6, 3), [(0, 0)], "the lowest, and of those the one nearest the middle of its body");
    for _ in 0..120 {
        arena.step_tick();
        let upper = holes(&arena, 7, 3);
        assert!(upper.is_empty() || holes(&arena, 6, 3) == under_the_body(), "the lower layer first: {upper:?}");
    }
    assert_eq!((holes(&arena, 6, 3), holes(&arena, 7, 3)), (under_the_body(), under_the_body()));
    assert_eq!(hits(&arena), 18, "and no more");
}

#[test]
fn a_ceiling_out_of_its_reach_or_over_its_place_is_not_hit() {
    // Its head is 1.8 m up and it reaches 1.5 m past it, so a ceiling at 3.5 m is too high; one at 2 m is over a place
    // at 1.5 m.
    for (up, place) in [(8, 4.0), (5, 1.5)] {
        let (mut arena, _, mob) =
            above_or_below(bashing(1000, 0.04), |arena| layer(arena, up, 3, block("brick")), 0.0, place);
        assert_eq!(state(&mut arena), UnderOrOver);
        for _ in 0..90 {
            arena.step_tick();
        }
        assert_eq!((hits(&arena), swung(&arena, mob)), (0, None), "ceiling {up}, place {place} m");
        assert_eq!(target(&arena, mob), None, "and it forgets as anywhere");
    }
}

#[test]
fn over_its_place_it_breaks_the_floor_it_rests_on_and_drops() {
    // A floor 2.5 m over the arena's, over a cellar.
    let (mut arena, _, mob) = above_or_below(bashing(1000, 0.04), |arena| layer(arena, 5, 4, block("wood")), 2.5, 0.0);
    for _ in 0..90 {
        arena.step_tick();
    }
    assert_eq!(holes(&arena, 5, 4), under_the_body());
    assert!(height(&arena, mob).abs() < 0.01, "it dropped, {} m", height(&arena, mob));
    assert_eq!(hits(&arena), 9, "and only those");
}

#[test]
fn a_ladder_s_top_it_stands_on_over_its_place_is_broken_down_to_the_place_s_height() {
    let ladder = test_shared().blocks().facing_id("mork.test:ladder", 0).expect("the test pack has a ladder");
    let lay = |arena: &mut Arena| (1..=5).for_each(|up| layer(arena, up, 1, ladder));
    let (mut arena, _, mob) = above_or_below(bashing(1000, 0.04), lay, 2.5, 0.0);
    for _ in 0..300 {
        arena.step_tick();
    }
    for up in 2..=5 {
        assert_eq!(holes(&arena, up, 1), under_the_body(), "layer {up}");
    }
    assert_eq!(holes(&arena, 1, 1), [], "within its step of the place");
    assert!((height(&arena, mob) - 0.5).abs() < 0.01, "{} m", height(&arena, mob));
}

#[test]
fn with_the_player_gone_from_the_roof_unseen_the_hits_go_on_at_the_remembered_place() {
    let mut arena = bashing(10, 0.2);
    let player = arena.add_player(0, -4.0, 0.0);
    arena.settle();
    layer(&mut arena, 6, 3, block("wood"));
    let on_the_roof = lifted(&arena, 3.0);
    arena.sim.actors.get_mut(player).expect("player").state = on_the_roof;
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    let place = remember_over(&mut arena, mob, player, 3.0);
    step_to_hit(&mut arena, 60);
    gone(&mut arena, player);
    // Far longer than it remembers an unseen target for.
    for _ in 0..900 {
        arena.step_tick();
        if holes(&arena, 6, 3) == under_the_body() {
            break;
        }
        assert_eq!(target(&arena, mob).expect("kept by its hits").last_seen, place);
    }
    assert_eq!(holes(&arena, 6, 3), under_the_body());
}

/// Steps `ticks` with `player` held in the air 2 m over the arena's centre, past the hunters' reach and in their sight.
fn step_under(arena: &mut Arena, player: ActorHandle, ticks: u32) {
    for _ in 0..ticks {
        let overhead = lifted(arena, 2.0);
        arena.sim.actors.get_mut(player).expect("player").state = overhead;
        arena.step_tick();
    }
}

#[test]
fn a_hunter_that_sees_its_player_overhead_stands_still_but_for_the_push_of_its_pack() {
    let mut arena = bashing(10, 1.0);
    let player = arena.add_player(0, 0.0, 0.0);
    arena.settle();
    let mob = arena.add_mob(HUNTER, 0.1, 0.0);
    remember_over(&mut arena, mob, player, 2.0);
    let from = position(&arena, mob);
    step_under(&mut arena, player, 60);
    let held = target(&arena, mob).expect("seen");
    assert_eq!(held.ticks_unseen, 0, "it sees them");
    assert_eq!(position(&arena, mob), from);

    let pair = [-0.05, 0.05].map(|x| {
        let mob = arena.add_mob(SPACED, x, 0.0);
        remember_over(&mut arena, mob, player, 2.0);
        mob
    });
    let apart = |arena: &Arena| position(arena, pair[0]).to(&position(arena, pair[1]))[0].abs();
    let near = apart(&arena);
    step_under(&mut arena, player, 10);
    assert!(apart(&arena) > near + 0.05, "pushed apart: {near} m, then {} m", apart(&arena));
}

/// An arena whose `SPACED` kind is the game's zombie, as `change` leaves it.
fn of_zombies(change: impl FnOnce(&mut KindContent)) -> Arena {
    let content = SharedContent::load(&mork_test_support::content::compiled("demo-pack")).expect("loads");
    let mut zombie = content.actors().kinds["mork.bestiary:zombie_1"].clone();
    change(&mut zombie);
    Arena::open_with(|options| {
        options.content.capacity.actors = options.content.capacity.actors.max(96);
        customize_kinds(options, [(SPACED, |kind: &mut KindContent| *kind = zombie.clone())]);
    })
}

/// The ticks until `count` of the game's zombies, evenly round a ring about their place, have made a hole in a floor
/// 2 m over the arena's: from under it one a body fits through at the place, and `from_above` one that one of them
/// has dropped into by more than its step.
fn hole_made(count: u16, from_above: bool) -> u64 {
    let (at, place) = if from_above { (2.5, 0.0) } else { (0.0, 2.5) };
    let mut arena = of_zombies(|_| {});
    let player = arena.add_player(0, -4.0, 0.0);
    arena.settle();
    layer(&mut arena, 5, 8, block("wood"));
    gone(&mut arena, player);
    let mobs: Vec<ActorHandle> = (0..count)
        .map(|n| {
            let turn = std::f32::consts::TAU * f32::from(n) / f32::from(count);
            let mob = arena.add_mob(SPACED, turn.cos(), turn.sin());
            let state = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
            state.position = state.position.moved([0.0, at, 0.0]).expect("in world");
            remember_over(&mut arena, mob, player, place);
            mob
        })
        .collect();
    let start = arena.sim.ran;
    let made = |arena: &Arena| {
        if from_above {
            mobs.iter().any(|&mob| height(arena, mob) < at - 0.6)
        } else {
            let holes = holes(arena, 5, 8);
            under_the_body().iter().all(|voxel| holes.contains(voxel))
        }
    };
    while !made(&arena) {
        arena.step_tick();
        assert!(arena.sim.ran < start + 3600, "{count} of them made no hole: {} hits", hits(&arena));
    }
    arena.sim.ran - start
}

#[test]
fn a_pack_under_or_over_its_place_makes_a_hole_in_no_more_than_twice_the_time_of_one() {
    for from_above in [false, true] {
        let (one, pack) = (hole_made(1, from_above), hole_made(2, from_above));
        assert!(pack <= 2 * one, "{pack} ticks, and one alone {one}; from above: {from_above}");
    }
}

#[test]
fn under_a_roof_that_slopes_a_block_a_block_it_makes_a_body_s_hole_at_its_place() {
    let mut arena = of_zombies(|_| {});
    let player = arena.add_player(0, -4.0, 0.0);
    arena.settle();
    let (cx, cz) = arena.centre;
    for (dx, dz) in (-3..=3).flat_map(|dx| (-3..=3).map(move |dz| (dx, dz))) {
        let at = VoxelPos::new(cx + dx, arena.floor_y + 6 + dx, cz + dz);
        let _ = arena.sim.edit(at, block("wood"), &arena.shared).expect("room");
    }
    gone(&mut arena, player);
    let mob = arena.add_mob(SPACED, 0.0, 0.0);
    // The place stands on the highest step under a body there, the one a voxel along x.
    remember_over(&mut arena, mob, player, 3.5);
    let under_the_place = |arena: &Arena| {
        under_the_body().into_iter().all(|(dx, dz)| {
            arena.sim.store.voxel(VoxelPos::new(cx + dx, arena.floor_y + 6 + dx, cz + dz)).block() == AIR
        })
    };
    let start = arena.sim.ran;
    while !under_the_place(&arena) {
        arena.step_tick();
        assert!(arena.sim.ran < start + 3600, "no hole: {} hits", hits(&arena));
    }
}

#[test]
fn what_lies_between_is_no_awning_beside_a_platform_and_no_block_past_its_reach() {
    let mut arena = of_zombies(|_| {});
    arena.add_player(0, -4.0, 0.0);
    arena.settle();
    let (cx, cz) = arena.centre;
    let lay = |arena: &mut Arena, across: std::ops::RangeInclusive<i32>, up: i32, of: MorkBlockId| {
        for (dx, dz) in across.flat_map(|dx| (-3..=3).map(move |dz| (dx, dz))) {
            let _ = arena.sim.edit(VoxelPos::new(cx + dx, arena.floor_y + up, cz + dz), of, &arena.shared);
        }
    };
    // A platform 3 m up from a voxel past the hunter, and an awning 2.5 m up over it, a voxel's gap between them.
    lay(&mut arena, 2..=6, 6, block("brick"));
    lay(&mut arena, -3..=0, 5, block("brick"));
    let mob = arena.add_mob(SPACED, 0.0, 0.0);
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    let at = arena.standing_at(0.0, 0.0).position;
    let place = at.moved([1.45, 3.0, 0.0]).expect("in world");
    let met = |arena: &Arena| {
        let habitus = arena.shared.options.habitus_table.of(kind).expect("habitus");
        let mut columns = std::collections::BTreeSet::new();
        between(habitus, &at, &place, &arena.sim.residency, None, |[x, _, _]| _ = columns.insert(x - cx));
        columns
    };
    assert!(met(&arena).is_empty(), "the awning is over its head, below the platform");
    lay(&mut arena, -3..=0, 5, AIR);
    // The body at the place covers a third voxel, which is past its reach.
    assert_eq!(met(&arena).into_iter().collect::<Vec<_>>(), [2, 3]);
}

#[test]
fn held_under_an_awning_near_a_place_on_a_platform_it_breaks_neither() {
    for awning in [true, false] {
        // A zombie that cannot walk is one that gets nowhere with no block in its way, as one its pack holds does.
        let mut arena = of_zombies(|zombie| zombie.habitus.walk_speed = 0.0);
        let player = arena.add_player(0, -4.0, 0.0);
        arena.settle();
        let (cx, cz) = arena.centre;
        for (dx, dz) in (-3..=6).flat_map(|dx| (-3..=3).map(move |dz| (dx, dz))) {
            let up = match dx {
                2.. => 6,
                ..=0 if awning => 5,
                _ => continue,
            };
            let at = VoxelPos::new(cx + dx, arena.floor_y + up, cz + dz);
            let _ = arena.sim.edit(at, block("wood"), &arena.shared).expect("room");
        }
        gone(&mut arena, player);
        let mob = arena.add_mob(SPACED, 0.0, 0.0);
        let place = standing_voxel(&arena, [0, 1, 0]).moved([1.45, 3.0, 0.0]).expect("in world");
        arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target =
            Some(Target { handle: player, last_seen: place, ticks_unseen: 0 });
        for _ in 0..90 {
            arena.step_tick();
        }
        assert_eq!(hits(&arena) == 0, awning, "{} hits", hits(&arena));
    }
}

/// The states of `mob`, standing on the arena's centre, with `place` metres from it where it remembers its target:
/// on the first tick there, and stuck.
fn stuck_states(arena: &mut Arena, mob: ActorHandle, place: [f32; 3], in_sight: bool, held: bool) -> [MobState; 2] {
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    let after = arena.standing_at(0.0, 0.0);
    let to = after.position.moved(place).expect("in world");
    [true, false].map(|reset_sample| {
        arena.sim.ran += 600;
        let options = &arena.shared.options;
        let stepped = Stepped {
            habitus: options.habitus_table.of(kind).expect("habitus"),
            hunt: options.hunt_table.of(kind).expect("it hunts"),
            tried: [1.0, 0.0, 0.0],
            after,
            intent: steer_towards(&after.position, &to, 0.0, after.yaw),
            place: to,
            in_sight,
            reset_sample,
            held,
            blocked_plant: None,
        };
        arena.sim.hunter_state(mob, &stepped, 30).0
    })
}

#[test]
fn a_stuck_hunter_is_over_or_under_its_place_only_within_reach_past_its_step_and_while_no_block_stops_it() {
    let mut arena = of_zombies(|_| {});
    arena.add_player(0, -4.0, 0.0);
    arena.settle();
    let (cx, cz) = arena.centre;
    // A floor 2 m over the hunter's.
    layer(&mut arena, 5, 8, block("brick"));
    let mob = arena.add_mob(SPACED, 0.0, 0.0);
    for (place, in_sight, held, state) in [
        ([1.0, 2.5, 0.0], false, false, UnderOrOver),
        ([1.6, 2.5, 0.0], false, false, StuckUnobstructed),
        // Within its step of the place, over the floor, and under a place short of the floor overhead.
        ([1.0, -0.5, 0.0], false, false, StuckUnobstructed),
        ([1.0, 1.9, 0.0], false, false, StuckUnobstructed),
        ([1.0, 2.5, 0.0], false, true, Blocked),
        // At its place under a player in reach and in the open, unless a block in its body holds it.
        ([0.0, 1.0, 0.0], true, false, AtPlayer),
        ([0.0, 1.0, 0.0], true, true, UnderOrOver),
    ] {
        assert_eq!(stuck_states(&mut arena, mob, place, in_sight, held)[1], state, "{place:?} {in_sight} {held}");
    }
    // The floor is open where the player stood.
    for (dx, dz) in (1..=3).flat_map(|dx| (-1..=1).map(move |dz| (dx, dz))) {
        let _ = arena.sim.edit(VoxelPos::new(cx + dx, arena.floor_y + 5, cz + dz), AIR, &arena.shared);
    }
    assert_eq!(stuck_states(&mut arena, mob, [1.0, 2.5, 0.0], false, false)[1], StuckUnobstructed);
    // Over an open way down it has not arrived, and a block in its body is hit with no wait.
    layer(&mut arena, 0, 8, AIR);
    for (held, states) in [(false, [OnItsWay, StuckUnobstructed]), (true, [Blocked, Blocked])] {
        assert_eq!(stuck_states(&mut arena, mob, [0.2, -2.5, 0.0], false, held), states, "{held}");
    }
}

#[test]
fn ground_the_server_does_not_hold_is_no_floor_and_no_ceiling() {
    let mut arena = of_zombies(|_| {});
    arena.add_player(0, -4.0, 0.0);
    arena.settle();
    layer(&mut arena, 5, 8, block("brick"));
    let mob = arena.add_mob(SPACED, 0.0, 0.0);
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    let habitus = arena.shared.options.habitus_table.of(kind).expect("habitus");
    let here = arena.standing_at(0.0, 0.0).position;
    let far = here.moved([200.0, 0.0, 0.0]).expect("in world");
    assert!(arena.sim.residency.voxel(VoxelPos::new(far.voxel()[0], far.voxel()[1], far.voxel()[2])).is_none());
    let met = |at: MorkPosition, up: f32| {
        let mut met = 0;
        between(habitus, &at, &at.moved([0.0, up, 0.0]).expect("in world"), &arena.sim.residency, None, |_| met += 1);
        met > 0
    };
    assert!(met(here, 2.5) && met(here, -2.5), "held ground lies between");
    assert!(!met(far, 2.5) && !met(far, -2.5));
}

/// Ground 1 m high everywhere but over a trench 1 m wide, in the voxels 0 and 1 across x and -2 to 2 across z. It is
/// of wood, so that hits at it would show.
fn trench(arena: &mut Arena, deep: i32) -> Vec<VoxelPos> {
    let (cx, cz) = arena.centre;
    let ground: Vec<VoxelPos> = (-8..=8)
        .flat_map(|x| (-8..=8).map(move |z| (x, z)))
        .filter(|&(x, z): &(i32, i32)| !((0..=1).contains(&x) && (-2..=2).contains(&z)))
        .flat_map(|(x, z)| (1..=deep).map(move |y| [x, y, z]))
        .map(|[x, y, z]| VoxelPos::new(cx + x, arena.floor_y + y, cz + z))
        .collect();
    for &at in &ground {
        let _ = arena.sim.edit(at, block("wood"), &arena.shared).expect("room");
    }
    ground
}

#[test]
fn one_at_its_place_stands_still_with_a_floor_between_and_with_the_place_above() {
    for (at, place, floor) in [(3.0, 0.0, true), (0.0, 2.5, false)] {
        let lay = |arena: &mut Arena| {
            if floor {
                layer(arena, 6, 3, block("brick"));
            }
        };
        let (mut arena, player, mob) = above_or_below(bashing(10, 1.0), lay, at, place);
        let beside = standing_voxel(&arena, [0, 1, 0]).moved([0.2, place, 0.0]).expect("in world");
        arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target =
            Some(Target { handle: player, last_seen: beside, ticks_unseen: 0 });
        let from = position(&arena, mob);
        for _ in 0..20 {
            arena.step_tick();
        }
        assert_eq!(position(&arena, mob), from, "place {place} m, at {at} m");
    }
}

#[test]
fn one_a_block_stops_short_of_an_open_way_down_breaks_it_and_drops_whether_it_sees_the_player_or_not() {
    for seen in [false, true] {
        let mut arena = of_zombies(|_| {});
        let player = arena.add_player(0, -4.0, 0.0);
        arena.settle();
        let ground = trench(&mut arena, 5);
        // Over the pit, a metre over the rim: the body of one on the rim is against it.
        let (cx, cz) = arena.centre;
        for dz in -2..=2 {
            let at = VoxelPos::new(cx + 1, arena.floor_y + 8, cz + dz);
            let _ = arena.sim.edit(at, block("wood"), &arena.shared).expect("room");
        }
        if seen {
            let below = arena.standing_at(0.13, 0.0);
            arena.sim.actors.get_mut(player).expect("player").state = below;
        } else {
            gone(&mut arena, player);
        }
        let mob = arena.add_mob(SPACED, -0.101, 0.0);
        let state = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
        state.position = state.position.moved([0.0, 2.5, 0.0]).expect("in world");
        let place = standing_voxel(&arena, [0, 1, 0]).moved([0.13, 0.0, 0.0]).expect("in world");
        arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target =
            Some(Target { handle: player, last_seen: place, ticks_unseen: 0 });
        for _ in 0..1800 {
            arena.step_tick();
            if height(&arena, mob) < 0.1 {
                break;
            }
        }
        assert!(height(&arena, mob) < 0.1, "{seen}: {} m up after {} hits", height(&arena, mob), hits(&arena));
        assert!(hits(&arena) > 0, "{seen}");
        assert!(ground.iter().all(|&at| arena.sim.store.voxel(at).block() != AIR), "the ground is whole");
    }
}

#[test]
fn one_on_the_rim_of_a_pit_goes_down_to_a_player_on_its_floor_whether_it_sees_them_or_not() {
    for seen in [false, true] {
        let mut arena = of_zombies(|_| {});
        let player = arena.add_player(0, -4.0, 0.0);
        arena.settle();
        let ground = trench(&mut arena, 5);
        if seen {
            let below = arena.standing_at(0.2, 0.0);
            arena.sim.actors.get_mut(player).expect("player").state = below;
        } else {
            gone(&mut arena, player);
        }
        let mob = arena.add_mob(SPACED, 0.0, 0.0);
        let state = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
        state.position = state.position.moved([0.0, 2.5, 0.0]).expect("in world");
        let place = standing_voxel(&arena, [0, 1, 0]).moved([0.2, 0.0, 0.0]).expect("in world");
        arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target =
            Some(Target { handle: player, last_seen: place, ticks_unseen: 0 });
        for _ in 0..90 {
            arena.step_tick();
        }
        assert!(height(&arena, mob) < 0.1, "{seen}: down in the pit");
        assert_eq!(target(&arena, mob).expect("kept").ticks_unseen == 0, seen);
        assert_eq!(hits(&arena), 0);
        assert!(ground.iter().all(|&at| arena.sim.store.voxel(at).block() != AIR), "the ground is whole");
    }
}

#[test]
fn one_at_its_place_resting_on_the_rim_of_a_trench_leaves_it_whole_whether_it_sees_the_player_or_not() {
    // The second place is flush with the trench's near side for the zombie's body.
    for (x, seen) in [(0.2, false), (0.2, true), (0.101, false), (0.101, true)] {
        let mut arena = of_zombies(|_| {});
        let player = arena.add_player(0, -4.0, 0.0);
        arena.settle();
        let ground = trench(&mut arena, 2);
        if seen {
            let below = arena.standing_at(x, 0.0);
            arena.sim.actors.get_mut(player).expect("player").state = below;
        } else {
            gone(&mut arena, player);
        }
        let mob = arena.add_mob(SPACED, 0.0, 0.0);
        let state = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
        state.position = state.position.moved([0.0, 1.0, 0.0]).expect("in world");
        let place = standing_voxel(&arena, [0, 1, 0]).moved([x, 0.0, 0.0]).expect("in world");
        arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target =
            Some(Target { handle: player, last_seen: place, ticks_unseen: 0 });
        for _ in 0..90 {
            arena.step_tick();
        }
        assert_eq!(target(&arena, mob).expect("kept").ticks_unseen == 0, seen, "{x}");
        // A player it sees within reach is stood before; to one it remembers it walks on, over the rim.
        assert_eq!(height(&arena, mob) > 0.9, seen, "{x} {seen}: {}", height(&arena, mob));
        assert_eq!(hits(&arena), 0, "{x} {seen}");
        assert!(ground.iter().all(|&at| arena.sim.store.voxel(at).block() != AIR), "the ground is whole");
    }
}

#[test]
fn a_pack_held_on_the_rim_of_a_trench_round_a_player_in_the_open_leaves_the_ground_whole() {
    let mut arena = of_zombies(|_| {});
    let player = arena.add_player(0, -4.0, 0.0);
    arena.settle();
    let ground = trench(&mut arena, 2);
    gone(&mut arena, player);
    // Six on the ground, about a place on the trench's floor.
    let place = standing_voxel(&arena, [0, 1, 0]).moved([0.39, 0.0, 0.08]).expect("in world");
    let pack =
        [(-0.69, -1.88), (2.26, -1.01), (-1.2, 1.65), (1.28, 2.23), (1.56, -0.95), (-0.39, -2.28)].map(|(x, z)| {
            let mob = arena.add_mob(SPACED, x, z);
            let state = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
            state.position = state.position.moved([0.0, 1.0, 0.0]).expect("in world");
            arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target =
                Some(Target { handle: player, last_seen: place, ticks_unseen: 0 });
            mob
        });
    let kind = arena.sim.actors.get(pack[0]).expect("mob").kind;
    let hunt = arena.shared.options.hunt_table.of(kind).expect("it hunts");
    // The ticks on which one of them was stuck on the rim: over its place by more than its step, and within its
    // reach of it across.
    let mut held_on_the_rim = 0;
    for _ in 0..900 {
        arena.step_tick();
        held_on_the_rim += pack
            .iter()
            .filter(|&&mob| {
                let at = position(&arena, mob);
                let [dx, dy, dz] = at.to(&place);
                let stood = arena.sim.mobs.sample_mut(mob).stood_for(&at, arena.sim.ran, hunt.stuck_m);
                dy < -0.6 && dx.hypot(dz) <= 1.5 && stood >= 15
            })
            .count();
    }
    assert!(held_on_the_rim > 100, "held on the rim: {held_on_the_rim}");
    assert_eq!(hits(&arena), 0);
    assert!(ground.iter().all(|&at| arena.sim.store.voxel(at).block() != AIR), "the ground is whole");
}

/// A pack of `count` of the game's zombies, hitting harder and oftener so that it is soon through, about a ring of
/// wood and glass `thick` voxels wide round a player, each standing `shift` metres off its place: stepped until one
/// is within the ring and `after` ticks more, no body in a solid voxel of the sim's world after any tick.
fn a_pack_breaks_in(count: usize, thick: i32, shift: [f32; 2], after: u32) {
    const INNER: i32 = 4;
    let mut arena = of_zombies(|zombie| zombie.bash = Some(bash_of(40, 0.2)));
    let player = arena.add_player(0, 0.0, 0.0);
    arena.settle();
    let (cx, cz) = arena.centre;
    let outer = INNER + thick;
    for dx in -outer..=outer {
        for dz in -outer..=outer {
            if dx.abs().max(dz.abs()) <= INNER {
                continue;
            }
            for dy in 1..=6 {
                let of = block(if dy <= 3 { "wood" } else { "glass" });
                arena.sim.edit(VoxelPos::new(cx + dx, arena.floor_y + dy, cz + dz), of, &arena.shared).expect("room");
            }
        }
    }
    // The places of a grid over the floor past the ring, spread over all of them: clear of its outer face, half a
    // voxel past `outer`, by a body's half width and the farthest a place is shifted.
    let metres = |voxels: i32| f32::from(i16::try_from(voxels).expect("few")) * VOXEL_METRES;
    let clear = metres(outer) + VOXEL_METRES / 2.0 + 0.7;
    let line = || (-12_i16..=12).map(|n| f32::from(n) * 0.6);
    let places: Vec<[f32; 2]> =
        line().flat_map(|x| line().map(move |z| [x, z])).filter(|[x, z]| x.abs().max(z.abs()) >= clear).collect();
    let mobs: Vec<ActorHandle> = (0..count)
        .map(|n| {
            let [x, z] = places[n * places.len() / count];
            let mob = arena.add_mob(SPACED, x + shift[0], z + shift[1]);
            remember_at(&mut arena, mob, player, [0, 1, 0]);
            mob
        })
        .collect();
    let kind = arena.sim.actors.get(mobs[0]).expect("mob").kind;
    let habitus = *arena.shared.options.habitus_table.of(kind).expect("a habitus");
    let middle = position(&arena, player);
    for &mob in &mobs {
        assert!(!overlaps_solid(&habitus, &position(&arena, mob), &arena.sim.residency), "placed clear of every block");
    }
    let (mut left, mut limit) = (None, 2000_u32);
    while left != Some(0) {
        arena.step_tick();
        for (n, &mob) in mobs.iter().enumerate() {
            let at = position(&arena, mob);
            let [x, y, z] = middle.to(&at);
            assert!(
                !overlaps_solid(&habitus, &at, &arena.sim.residency),
                "zombie {n} is in a block on tick {}, {x} {y} {z} from the player",
                arena.tick
            );
            if x.abs().max(z.abs()) < metres(INNER) && left.is_none() {
                left = Some(after);
            }
        }
        left = left.map(|left| left.saturating_sub(1));
        limit -= 1;
        assert!(limit > 0, "none got through: {} hits", hits(&arena));
    }
    assert!(arena.stats().edits_by_cause[EditCause::Bash as usize] > 0, "through the wall it broke");
}

#[test]
fn a_pack_that_breaks_through_a_wall_has_no_body_in_a_block_on_any_tick() {
    a_pack_breaks_in(12, 2, [0.0, 0.0], 60);
}

#[test]
fn a_hunter_at_a_brick_wall_hits_a_wood_or_glass_block_over_a_brick_nearer_its_middle() {
    let brick_tough = test_shared().toughness()[usize::from(block("brick"))].expect("brick has toughness");
    assert!(10 <= brick_tough.threshold, "strength 10 cannot damage brick");
    for weak in ["wood", "glass"] {
        let weak_id = block(weak);
        let weak_tough = test_shared().toughness()[usize::from(weak_id)].expect("weak block has toughness");
        assert!(10 > weak_tough.threshold, "strength 10 damages {weak}");
        let (mut arena, _, _) = at_a_wall(bashing(10, 1.0), block("brick"));
        // `(2, 0)` is nearest the middle of the body; `(4, 1)` is still among the blocks its body overlaps a voxel on,
        // so `hopeless` picks it over the nearer brick.
        arena.sim.edit(in_wall(&arena, 4, 1), weak_id, &arena.shared).expect("room").expect("laid");
        step_to_hit(&mut arena, 60);
        assert_eq!(damaged(&arena, 12), [((4, 1), 10)], "{weak} at (4, 1) is hit, not the nearer brick");
    }
}

/// Stages a pack of eight of `demo-pack`'s `zombie_1` facing a player 4 m beyond the arena's centreline until every
/// zombie sees the player, then raises a closed five-high wall of `test_name` along `x = 0` between them.
fn pack_at_closed_wall(
    half_wall: i32,
    test_name: &str,
    base_name: &str,
) -> (Arena, ActorHandle, [ActorHandle; 8], MorkPosition, mork_core::content::Toughness) {
    let content = SharedContent::load(&mork_test_support::content::compiled("demo-pack")).expect("loads");
    let zombie = content.actors().kinds["mork.bestiary:zombie_1"].clone();
    let mut arena = Arena::open_with(|options| {
        customize_kinds(options, [(SPACED, |kind: &mut mork_core::content::KindContent| *kind = zombie.clone())]);
    });
    let wall_id = block(test_name);
    let wall_tough = arena.shared.options.toughness[usize::from(wall_id)].expect("wall block has toughness");
    let demo_id = content.blocks().id(base_name).expect("base wall block");
    let demo_tough = content.toughness()[usize::from(demo_id)].expect("base wall block has toughness");
    assert_eq!(wall_tough, demo_tough, "test {test_name} matches the game's {base_name}");

    let player = arena.add_player(0, 4.0, 0.0);
    arena.settle();
    let target_pos = position(&arena, player);
    let pitch = zombie.spacing.expect("zombie_1 is spaced").separation_m;
    let mobs: [ActorHandle; 8] = std::array::from_fn(|n| {
        let rank = f32::from(u8::try_from(n / 4).expect("two ranks"));
        let file = f32::from(u8::try_from(n % 4).expect("four files"));
        let mob = arena.add_mob(SPACED, -1.5 - rank * pitch, (file - 1.5) * pitch);
        super::super::pursuit::face(&mut arena, mob, &target_pos);
        mob
    });

    let look_every = u64::from(arena.shared.options.content.world.look_every_ticks);
    for _ in 0..look_every {
        arena.step_tick();
        if mobs.iter().all(|&mob| target(&arena, mob).is_some()) {
            break;
        }
    }
    assert!(mobs.iter().all(|&mob| target(&arena, mob).is_some()), "all eight saw the player behind the wall's line");

    let (cx, cz) = arena.centre;
    for dz in -half_wall..=half_wall {
        for dy in 1..=5 {
            arena.sim.edit(VoxelPos::new(cx, arena.floor_y + dy, cz + dz), wall_id, &arena.shared).expect("room");
        }
    }
    (arena, player, mobs, target_pos, wall_tough)
}

/// First column offset `z` of a `fits_w` wide by `fits_h` high air opening in the wall along `x = 0`.
fn body_wide_hole(arena: &Arena, half_wall: i32, fits_w: i32, fits_h: i32) -> Option<i32> {
    let (cx, cz) = arena.centre;
    (-half_wall..=(half_wall - fits_w + 1)).find(|&z| {
        (z..z + fits_w).all(|dz| {
            (1..=fits_h).all(|dy| arena.sim.store.voxel(VoxelPos::new(cx, arena.floor_y + dy, cz + dz)).block() == AIR)
        })
    })
}

#[test]
fn a_pack_of_eight_breaks_a_closed_wood_wall_and_all_eight_come_through() {
    const HALF_WALL: i32 = 16;
    const DOOR_SECONDS: u64 = 8;

    let (mut arena, _, mobs, target_pos, wood) = pack_at_closed_wall(HALF_WALL, "wood", "mork.building-blocks:wood");
    let kind = arena.sim.actors.get(mobs[0]).expect("mob").kind;
    let habitus = *arena.shared.options.habitus_table.of(kind).expect("habitus");
    let bash = arena.shared.options.hunt_table.bash(kind).expect("zombie_1 bashes");
    let tick_hz = arena.shared.options.content.tick_hz;
    assert!(bash.strength > wood.threshold, "zombie_1 damages wood");
    for &mob in &mobs {
        assert!(!overlaps_solid(&habitus, &position(&arena, mob), &arena.sim.residency), "placed clear of the wall");
    }

    // Bound from the design and content numbers: breaking a body-wide hole (`fits_w x fits_h` wood blocks) at one
    // zombie's rate, plus 8 s for the last of eight to come through a door and reach the player.
    #[allow(clippy::cast_possible_truncation)] // a body's few voxels
    let fits_w = (2.0 * habitus.radius / VOXEL_METRES).ceil() as i32;
    #[allow(clippy::cast_possible_truncation)] // a body's few voxels
    let fits_h = (habitus.height / VOXEL_METRES).ceil() as i32;
    let hole_blocks = u64::try_from(fits_w * fits_h).expect("positive");
    let hits_per_block = u64::from(wood.durability.div_ceil(bash.strength));
    let interval_ticks = mork_core::movement::duration_ticks(bash.interval_s, tick_hz);
    let breaking_ticks = hole_blocks * hits_per_block * interval_ticks;
    let door_ticks = DOOR_SECONDS * u64::from(tick_hz);
    let total_bound = breaking_ticks + door_ticks;

    let wall_origin = arena.standing_at(0.0, 0.0).position;
    let past_wall_x = VOXEL_METRES / 2.0 + habitus.radius;
    let start_tick = arena.sim.ran;
    let mut first_hole: Option<(u64, i32, u64)> = None;
    let mut through = [None::<u64>; 8];
    let mut arrived = [None::<u64>; 8];

    for elapsed in 1..=total_bound {
        arena.step_tick();
        if first_hole.is_none()
            && let Some(z) = body_wide_hole(&arena, HALF_WALL, fits_w, fits_h)
        {
            first_hole = Some((elapsed, z, arena.stats().edits_by_cause[EditCause::Bash as usize]));
        }
        for (n, &mob) in mobs.iter().enumerate() {
            let at = position(&arena, mob);
            assert!(
                !overlaps_solid(&habitus, &at, &arena.sim.residency),
                "zombie {n} in a block at elapsed tick {elapsed}"
            );
            if through[n].is_none() && wall_origin.to(&at)[0] > past_wall_x {
                through[n] = Some(elapsed);
            }
            let [dx, dy, dz] = at.to(&target_pos);
            if arrived[n].is_none() && (dx * dx + dy * dy + dz * dz).sqrt() <= habitus.reach {
                arrived[n] = Some(elapsed);
            }
        }
        if arrived.iter().all(Option::is_some) {
            break;
        }
    }

    let seconds = |ticks: u64| f64::from(u32::try_from(ticks).expect("ticks fit")) / f64::from(tick_hz);
    let breaks = arena.stats().edits_by_cause[EditCause::Bash as usize];
    let elapsed_end = arena.sim.ran - start_tick;
    println!(
        "pack of eight at wood wall: first_hole {first_hole:?} (bound {breaking_ticks} ticks / {:.1} s), \
         through {through:?}, arrived {arrived:?}, total {elapsed_end} ticks / {:.2} s \
         (bound {total_bound} ticks / {:.1} s), hits {}, breaks {breaks}",
        seconds(breaking_ticks),
        seconds(elapsed_end),
        seconds(total_bound),
        hits(&arena),
    );

    let (hole_tick, _, _) = first_hole.expect("a body-wide hole opened in the wood wall");
    assert!(hole_tick <= breaking_ticks, "hole opened at tick {hole_tick}, bound {breaking_ticks}");
    for (n, got) in through.iter().enumerate() {
        let tick = got.unwrap_or_else(|| panic!("zombie {n} never passed the wall (arrived {arrived:?})"));
        assert!(tick >= hole_tick, "zombie {n} passed the wall at tick {tick}, before its opening at {hole_tick}");
    }
    assert!(
        arrived.iter().all(Option::is_some),
        "all eight reach the player (arrived {arrived:?}, through {through:?})"
    );
    let last_arrived = arrived.into_iter().flatten().max().expect("eight");
    let after_hole = last_arrived - hole_tick;
    assert!(
        after_hole <= door_ticks,
        "last zombie arrived {after_hole} ticks ({:.2} s) after first hole, bound {door_ticks} ticks ({DOOR_SECONDS} s)",
        seconds(after_hole),
    );
}

fn new_ground_options(max_edited_chunks: u32) -> crate::ServerOptions {
    use mork_core::content::ServerLocal;
    static SHARED: std::sync::OnceLock<(SharedContent, mork_core::content::ServerConfig, u8)> =
        std::sync::OnceLock::new();
    let (shared, base_cfg, ramp_cap) = SHARED.get_or_init(|| {
        let folder = mork_test_support::content::compiled("new-ground");
        let shared = SharedContent::load(&folder).expect("new-ground shared loads");
        let ServerLocal { server, ramp_cap, .. } = ServerLocal::load(&folder, &shared).expect("new-ground server");
        (shared, server.config(), ramp_cap)
    });
    let mut cfg = *base_cfg;
    cfg.capacity.players = 2;
    cfg.capacity.actors = 8;
    cfg.capacity.characters = 4;
    cfg.world.max_edited_chunks = max_edited_chunks;
    cfg.world.generation_threads = 1;
    cfg.world.sim_reach.horizontal_m = 8;
    cfg.world.sim_reach.vertical_m = 8;
    cfg.world.load_ticks = 1;
    crate::block::options_of(shared, &cfg, *ramp_cap)
}

fn find_cross_border_sliver(squares: &mork_core::world::ground::MapSquares, sx: i32, sz: i32) -> (VoxelPos, VoxelPos) {
    let spawn_sq = mork_core::world::ground::MapSquares::square_of_voxel(sx, sz);
    let mut found: Option<(VoxelPos, VoxelPos)> = None;
    squares
        .with_square(spawn_sq, |built| {
            let mut checked_chunks: std::collections::BTreeSet<ChunkPos> = std::collections::BTreeSet::new();
            'search: for r in 0..=160i32 {
                let (x, z) = (sx + r * 2, sz + r);
                if mork_core::world::ground::MapSquares::square_of_voxel(x, z) != spawn_sq {
                    continue;
                }
                let foot = built.list.foot(squares.map(), squares.seed(), i64::from(x), i64::from(z));
                let approx_y = i32::try_from(foot.ground.div_euclid(256)).expect("ground height fits i32") & !15;
                for cy in [approx_y >> 4, (approx_y >> 4) + 1] {
                    let pos = ChunkPos::new(x >> 4, cy, z >> 4);
                    let below = ChunkPos::new(pos.x, pos.y - 1, pos.z);
                    if !pos.in_world()
                        || !below.in_world()
                        || !checked_chunks.insert(pos)
                        || mork_core::world::ground::MapSquares::square_of(pos) != spawn_sq
                    {
                        continue;
                    }
                    let ground = mork_core::movement::facets::ChunkGround::new(mork_core::world::ground::chunk_nodes(
                        squares.map(),
                        built,
                        squares.seed(),
                        pos,
                    ));
                    if ground.open_cells() == u64::MAX || ground.solid_cells() == u64::MAX {
                        continue;
                    }
                    let ground_below = mork_core::movement::facets::ChunkGround::new(
                        mork_core::world::ground::chunk_nodes(squares.map(), built, squares.seed(), below),
                    );
                    let low = pos.voxel(0);
                    for lz in 0..16i32 {
                        for lx in 0..16i32 {
                            let (ux, uz) = (usize::try_from(lx).expect("0..16"), usize::try_from(lz).expect("0..16"));
                            if ground.sliver([ux, 0, uz]) && ground_below.filled([ux, 15, uz]) {
                                let sliver = VoxelPos::new(low.x + lx, low.y, low.z + lz);
                                let owner = VoxelPos::new(sliver.x, sliver.y - 1, sliver.z);
                                found = Some((owner, sliver));
                                break 'search;
                            }
                        }
                    }
                }
            }
        })
        .expect("spawn square is warm");
    found.expect("spawn square has a cross-border owned sliver")
}

#[test]
fn faceted_multi_voxel_dig_and_bash_clear_owned_slivers_atomically() {
    use mork_core::movement::facets::{Ground as FacetGround, Mark};
    use mork_core::world::coords::local_xyz;
    use mork_core::world::ground::{SLIVER_SIDES, SliverOwner, sliver_owner};

    // Start with room for only 1 edited chunk so a cross-border break must be rejected atomically.
    let options = new_ground_options(1);
    let block = crate::block::Block::allocate(&options, &[], &[]);
    let mut arena = Arena::on(&options, block);
    let (sx, sz) = (options.content.players.spawn_x, options.content.players.spawn_z);
    let squares = arena.shared.squares.as_ref().expect("faceted world has MapSquares");
    let (owner, sliver) = find_cross_border_sliver(squares, sx, sz);
    arena.centre = (owner.x, owner.z);
    arena.floor_y = owner.y;
    let _player = arena.add_player(0, 0.0, 0.0);
    arena.settle();
    assert!(arena.sim.residency.chunk(owner.chunk()).is_some() && arena.sim.residency.chunk(sliver.chunk()).is_some());
    assert_eq!(sliver_owner(&arena.sim.residency, sliver), SliverOwner::Owned(owner));
    let owner_before = arena.sim.store.voxel(owner);
    let sliver_before = arena.sim.store.voxel(sliver);

    // Part A: With store capacity = 1, breaking `owner` + `sliver` across 2 unedited chunks MUST fail
    // atomically without mutating either chunk.
    arena.sim.bashing.as_mut().expect("new-ground zombies bash").due.push(super::BashTarget::Block(owner));
    arena.sim.break_due(&arena.shared);
    assert_eq!(arena.sim.store.edited_chunks(), 0, "StoreFull must reject cross-border break atomically");
    assert_eq!(arena.sim.store.voxel(owner), owner_before, "owner unchanged on atomic StoreFull");
    assert_eq!(arena.sim.store.voxel(sliver), sliver_before, "sliver unchanged on atomic StoreFull");

    // Part B: With store capacity >= 4, breaking `owner` clears `owner` AND all owned unmarked slivers
    // (including `sliver` across the chunk border) in one tick.
    let options = new_ground_options(8);
    let block = crate::block::Block::allocate(&options, &[], &[]);
    let mut arena = Arena::on(&options, block);
    arena.centre = (owner.x, owner.z);
    arena.floor_y = owner.y;
    let _player = arena.add_player(0, 0.0, 0.0);
    arena.settle();
    let expected_slivers: Vec<VoxelPos> = SLIVER_SIDES
        .iter()
        .map(|&[dx, dy, dz]| VoxelPos::new(owner.x + dx, owner.y + dy, owner.z + dz))
        .filter(|&n| {
            FacetGround::chunk(&arena.sim.residency, n.chunk()).is_some_and(|g| {
                let (lx, ly, lz) = local_xyz(n.index());
                g.mark([lx, ly, lz]).is_none()
                    && g.sliver([lx, ly, lz])
                    && sliver_owner(&arena.sim.residency, n) == SliverOwner::Owned(owner)
            })
        })
        .collect();
    assert!(expected_slivers.contains(&sliver));

    arena.sim.bashing.as_mut().expect("new-ground zombies bash").due.push(super::BashTarget::Block(owner));
    arena.sim.break_due(&arena.shared);
    assert_eq!(arena.sim.store.voxel(owner).block(), AIR, "owner cleared to AIR");
    for s in expected_slivers {
        assert_eq!(arena.sim.store.voxel(s).block(), AIR, "owned sliver {s:?} cleared to AIR");
        let (lx, ly, lz) = local_xyz(s.index());
        assert_eq!(
            FacetGround::chunk(&arena.sim.residency, s.chunk()).expect("resident").mark([lx, ly, lz]),
            Some(Mark::Nothing),
            "owned sliver {s:?} marked Nothing in Residency ChunkGround"
        );
    }

    // Part C: `apply_edit_plan` rejects atomically when any target is not held, and returns the
    // primary chunk's final version when multiple writes hit the same primary chunk.
    let unheld = VoxelPos::new(owner.x + 128, owner.y, owner.z + 128);
    let mut bad_plan = mork_core::build::EditPlan::default();
    let solid_voxel = Voxel::new(options.worldgen.slab, PLAYER_WORK).expect("slab fits");
    bad_plan.edits[0] = Some(mork_core::build::VoxelEdit { at: owner, voxel: solid_voxel });
    bad_plan.edits[1] = Some(mork_core::build::VoxelEdit { at: unheld, voxel: solid_voxel });
    bad_plan.len = 2;
    assert_eq!(
        arena.sim.apply_edit_plan(&bad_plan, EditCause::Player, &arena.shared),
        Err(PlanError::NotHeld),
        "unheld target rejects whole plan atomically"
    );
    assert_eq!(arena.sim.store.voxel(owner).block(), AIR, "primary voxel unchanged when plan rejected");

    // Part D: `rejoin_state_faceted` rescues a character trapped inside a placed block onto solid ground.
    assert_rejoin_rescues_placed_block(&mut arena, &options, owner, solid_voxel);
}

fn assert_rejoin_rescues_placed_block(
    arena: &mut Arena,
    options: &crate::ServerOptions,
    owner: VoxelPos,
    solid_voxel: Voxel,
) {
    let mut placed_plan = mork_core::build::EditPlan::default();
    let above = VoxelPos::new(owner.x, owner.y + 1, owner.z);
    placed_plan.edits[0] = Some(mork_core::build::VoxelEdit { at: owner, voxel: solid_voxel });
    placed_plan.edits[1] = Some(mork_core::build::VoxelEdit { at: above, voxel: solid_voxel });
    placed_plan.len = 2;
    let ev = arena
        .sim
        .apply_edit_plan(&placed_plan, EditCause::Player, &arena.shared)
        .expect("plan commits")
        .expect("changed");
    assert_eq!(
        ev.version,
        arena.sim.store.edited_state(owner.chunk()).expect("edited").version,
        "apply_edit_plan reports the primary chunk's final version"
    );
    let player_reach = arena.sim.facet_reaches[usize::from(options.habitus_table.player_kind())].expect("reach");
    let trapped = ActorState {
        position: MorkPosition::of_voxel_centre([owner.x, owner.y, owner.z]),
        grounded: true,
        ..ActorState::default()
    };
    let rescued = crate::actors::rejoin_state_faceted(
        trapped,
        &player_reach,
        &arena.sim.store,
        &options.blocks,
        options.plants.as_deref(),
        Some(&arena.sim.plant_removals),
    );
    let mut cells = mork_core::movement::facets::Cells::new(player_reach.limit());
    assert!(
        !mork_core::movement::facets::overlaps_solid(
            &mut cells,
            player_reach.habitus(),
            &rescued.position,
            &arena.sim.residency
        ),
        "rejoin_state_faceted moves trapped player out of solid block"
    );
    assert!(rescued.grounded, "rescued player stands grounded on faceted surface");
}

/// Installs a synthetic faceted terrain over the chunks around `(0, 0, 0)` where natural surface
/// depth at every corner node `(wx, wy, wz)` is `depth_fn(wx, wy, wz)` (in 256ths of a voxel).
/// Marks and blocks for filled natural voxels use `fill_block(wx, wy, wz)`.
fn install_faceted_field(
    arena: &mut Arena,
    chunks: &[std::ops::RangeInclusive<i32>; 3],
    depth_fn: impl Fn(i32, i32, i32) -> i16,
    fill_block: impl Fn(i32, i32, i32) -> MorkBlockId,
) {
    use mork_core::movement::facets::{CELL_VOXELS, ChunkGround, NODES, NODES_A_SIDE};
    use mork_core::world::chunk::air;
    use mork_core::world::coords::local_index;
    use mork_core::world::voxel::Voxel;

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

/// Spawns a mob of `kind` at `state` in `arena` (for non-`test` content sets such as `new-ground`).
fn spawn_mob_at(arena: &mut Arena, kind: u8, state: ActorState) -> ActorHandle {
    let sight = arena.shared.options.sight_table.spec(kind).copied();
    let hunt = arena.shared.options.hunt_table.of(kind);
    let handle = arena.sim.actors.spawn(crate::actors::Actor::new(kind, state)).expect("actor room");
    arena.sim.mobs.insert(
        handle,
        crate::mobs::Mob::new(sight, hunt, arena.shared.options.content.tick_hz, None, None, arena.sim.ran),
    );
    handle
}

/// Creates a faceted arena centred at `(8, 8)` with a tuned zombie (`strength`, fast bash) and a
/// player settled in chunk `(0, 0, 0)` so chunks `[-1..=1, -1..=1, -1..=1]` are resident.
fn faceted_slope_arena(strength: u32) -> (Arena, ActorHandle, u8, MorkBlockId, MorkBlockId, MorkBlockId, MorkBlockId) {
    let mut options = new_ground_options(32);
    let zombie = "mork.bestiary:zombie_1";
    let folder = mork_test_support::content::compiled("new-ground");
    let shared_content = SharedContent::load(&folder).expect("loads");
    let z_kind = shared_content.actors().kind_number(zombie).expect("new-ground has zombie_1");
    let mut actors = shared_content.actors().clone();
    let z = actors.kinds.get_mut(zombie).expect("zombie_1");
    z.bash = Some(BashContent { strength, interval_s: 0.2, windup_s: 0.1 });
    options.hunt_table = actors.hunt_table();

    let dirt = shared_content.blocks().id("mork.natural-world:dirt").expect("dirt");
    let wood = shared_content.blocks().id("mork.building-blocks:wood").expect("wood");
    let brick = shared_content.blocks().id("mork.building-blocks:brick").expect("brick");
    let stone = shared_content.blocks().id("mork.natural-world:stone").expect("stone");

    let block_mem = crate::block::Block::allocate(&options, &[], &[]);
    let mut arena = Arena::on(&options, block_mem);
    arena.centre = (8, 8);
    arena.floor_y = 8;
    let player = arena.add_player(0, 0.0, 0.0);
    arena.settle();
    (arena, player, z_kind, dirt, wood, brick, stone)
}

fn slope_26_depth(wx: i32, wy: i32, _wz: i32) -> i16 {
    let d = 4 * 256 + 160 + (wx * 128) - wy * 256;
    i16::try_from(d.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).expect("clamped")
}

fn check_faceted_wall_on_slope(
    arena: &mut Arena,
    player: ActorHandle,
    z_kind: u8,
    dirt: MorkBlockId,
    stone: MorkBlockId,
) -> ActorHandle {
    use mork_core::movement::facets::{Cells, Limit, Mark};
    use mork_core::world::coords::local_xyz;

    let z_reach = arena.sim.facet_reaches[usize::from(z_kind)].expect("zombie has facet reach");
    install_faceted_field(arena, &[-1..=1, -1..=1, -1..=1], slope_26_depth, |_, _, _| dirt);
    // Solid stone wall at wx = 8 across vz = 2..=14, vy = 9..=14 (leaving vy <= 8 natural dirt).
    for vz in 2..=14 {
        for vy in 9..=14 {
            let _ = arena.sim.edit(VoxelPos::new(8, vy, vz), stone, &arena.shared);
        }
    }
    let mut cells = Cells::new(Limit::walk());
    let start_z = facets::stand(&mut cells, &z_reach, 6, 8, 0..16, &arena.sim.residency)
        .expect("zombie stands on slope before wall");
    let mob = spawn_mob_at(arena, z_kind, start_z);
    let behind_wall = MorkPosition::of_voxel_centre([12, 11, 8]);
    arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("hunts").target =
        Some(Target { handle: player, last_seen: behind_wall, ticks_unseen: 0 });

    let (mut saw_blocked, mut saw_hit) = (false, false);
    for _ in 0..90 {
        let before_hits = hits(arena);
        saw_blocked |= state(arena) == Blocked;
        saw_hit |= hits(arena) > before_hits;
        if saw_hit {
            break;
        }
    }
    assert!(saw_blocked, "hunter stops at stone wall on slope");
    assert!(saw_hit, "hunter swings at stone wall on slope");
    let damage = &arena.sim.bashing.as_ref().expect("bashing").damage;
    for vx in 5..=9 {
        for vz in 6..=10 {
            for vy in 0..=8 {
                let v = VoxelPos::new(vx, vy, vz);
                assert_eq!(
                    damage.taken(v, arena.sim.ran),
                    0,
                    "ground under feet {v:?} must never be chosen for a wall"
                );
                let mark = arena.sim.residency.chunk_ground(v.chunk()).and_then(|g| {
                    let (lx, ly, lz) = local_xyz(v.index());
                    g.mark([lx, ly, lz])
                });
                assert_ne!(mark, Some(Mark::Nothing), "ground under feet {v:?} must never be broken as a wall");
            }
        }
    }
    mob
}

fn check_faceted_doorways_on_slopes(
    arena: &mut Arena,
    player: ActorHandle,
    mob: ActorHandle,
    z_kind: u8,
    dirt: MorkBlockId,
    stone: MorkBlockId,
) {
    use mork_core::movement::facets::{Cells, Limit};

    let z_reach = arena.sim.facet_reaches[usize::from(z_kind)].expect("zombie has facet reach");
    let mut cells = Cells::new(Limit::walk());

    // Uphill doorway along +X.
    install_faceted_field(arena, &[-1..=1, -1..=1, -1..=1], slope_26_depth, |_, _, _| dirt);
    for vz in (2..=14).filter(|vz| !(9..=10).contains(vz)) {
        for vy in 9..=14 {
            let _ = arena.sim.edit(VoxelPos::new(8, vy, vz), stone, &arena.shared);
        }
    }
    let door_start = facets::stand(&mut cells, &z_reach, 6, 7, 0..16, &arena.sim.residency)
        .expect("zombie stands before wall with doorway");
    arena.sim.actors.get_mut(mob).expect("mob").state = door_start;
    arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("hunts").target =
        Some(Target { handle: player, last_seen: MorkPosition::of_voxel_centre([12, 11, 7]), ticks_unseen: 0 });
    *arena.sim.mobs.door_mut(mob) = crate::spacing::DoorStep::NONE;
    let passed_wall = (0..120).any(|_| {
        arena.step_tick();
        position(arena, mob).voxel()[0] >= 9
    });
    assert!(passed_wall, "hunter must pass doorway on uphill slope (ended at {:?})", position(arena, mob).voxel());

    // Side-slope doorway (26.6-degree slope rising along +Z parallel to the wall).
    let side_slope = |_wx: i32, wy: i32, wz: i32| -> i16 {
        let d = 4 * 256 + 160 + (wz * 128) - wy * 256;
        i16::try_from(d.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).expect("clamped")
    };
    install_faceted_field(arena, &[-1..=1, -1..=1, -1..=1], side_slope, |_, _, _| dirt);
    for vz in (2..=14).filter(|vz| !(9..=10).contains(vz)) {
        for vy in 7..=15 {
            let _ = arena.sim.edit(VoxelPos::new(8, vy, vz), stone, &arena.shared);
        }
    }
    let side_start = facets::stand(&mut cells, &z_reach, 6, 7, 0..16, &arena.sim.residency)
        .expect("zombie stands before wall on side slope");
    arena.sim.actors.get_mut(mob).expect("mob").state = side_start;
    arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("hunts").target =
        Some(Target { handle: player, last_seen: MorkPosition::of_voxel_centre([12, 10, 7]), ticks_unseen: 0 });
    *arena.sim.mobs.door_mut(mob) = crate::spacing::DoorStep::NONE;
    let passed_side = (0..120).any(|_| {
        arena.step_tick();
        position(arena, mob).voxel()[0] >= 9
    });
    assert!(passed_side, "hunter must pass uphill doorway on side slope (ended at {:?})", position(arena, mob).voxel());
}

fn check_faceted_sliver_toughness(
    arena: &mut Arena,
    z_kind: u8,
    dirt: MorkBlockId,
    wood: MorkBlockId,
    brick: MorkBlockId,
    stone: MorkBlockId,
) {
    use mork_core::movement::facets::Ground as FacetGround;
    use mork_core::world::coords::local_xyz;
    use mork_core::world::ground::{SliverOwner, sliver_owner};

    let cliff_depth = |wx: i32, wy: i32, _wz: i32| -> i16 {
        if wy <= 4 {
            return 1024;
        }
        let d = if wx <= 8 { -200 } else { -200 + (wx - 8) * 300 };
        i16::try_from(d.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).expect("clamped")
    };
    install_faceted_field(arena, &[-1..=1, -1..=1, -1..=1], cliff_depth, |wx, wy, wz| {
        if (wx, wy, wz) == (9, 9, 8) { dirt } else { stone }
    });
    let (sliver, owner) = (VoxelPos::new(8, 9, 8), VoxelPos::new(9, 9, 8));
    let cg = FacetGround::chunk(&arena.sim.residency, sliver.chunk()).expect("resident");
    let (slx, sly, slz) = local_xyz(sliver.index());
    assert!(cg.sliver([slx, sly, slz]), "fixture: {sliver:?} must be a natural sliver");
    assert_eq!(arena.sim.residency.voxel(sliver).expect("held").block(), AIR, "sliver sampled voxel is AIR");
    assert_eq!(sliver_owner(&arena.sim.residency, sliver), SliverOwner::Owned(owner));

    let cliff_actor = ActorState {
        position: MorkPosition { chunk: [0, 0, 0], offset: [3.65, 4.0, 4.25] },
        velocity: [0.0; 3],
        grounded: true,
        ..ActorState::default()
    };
    let z_habitus = *arena.shared.options.habitus_table.of(z_kind).expect("habitus");
    let z_hunt = arena.shared.options.hunt_table.of(z_kind).expect("hunt");
    let stepped_cliff = Stepped {
        habitus: &z_habitus,
        hunt: z_hunt,
        tried: [3.0, 0.0, 0.0],
        after: cliff_actor,
        intent: MoveInput { forward: 127, yaw: 16384, ..MoveInput::default() },
        place: MorkPosition::of_voxel_centre([12, 8, 8]),
        in_sight: false,
        reset_sample: false,
        held: false,
        blocked_plant: None,
    };
    assert_eq!(
        arena.sim.bash_target(&stepped_cliff, Blocked, super::PlantAhead::Unchecked, 10),
        Some(super::BashTarget::Block(owner))
    );
    let in_sight_cliff = Stepped {
        place: MorkPosition { chunk: [0, 0, 0], offset: [4.65, 4.0, 4.25] },
        in_sight: true,
        ..stepped_cliff
    };
    assert_eq!(
        arena.sim.bash_target(&in_sight_cliff, Blocked, super::PlantAhead::Unchecked, 10),
        Some(super::BashTarget::Block(owner))
    );

    let wood_owner = VoxelPos::new(9, 10, 8);
    install_faceted_field(arena, &[-1..=1, -1..=1, -1..=1], cliff_depth, |wx, wy, wz| {
        if (wx, wy, wz) == (9, 10, 8) { wood } else { brick }
    });
    assert_eq!(
        arena.sim.bash_target(&stepped_cliff, Blocked, super::PlantAhead::Unchecked, 10),
        Some(super::BashTarget::Block(wood_owner)),
        "hopeless brick sliver must rank last behind breakable wood sliver owner {wood_owner:?}"
    );
}

fn check_faceted_way_down(arena: &mut Arena, z_kind: u8, dirt: MorkBlockId) {
    use mork_core::movement::facets::{Cells, Limit};

    let z_reach = arena.sim.facet_reaches[usize::from(z_kind)].expect("zombie has facet reach");
    let z_habitus = *arena.shared.options.habitus_table.of(z_kind).expect("habitus");
    let z_hunt = arena.shared.options.hunt_table.of(z_kind).expect("hunt");
    let dt = step_seconds(arena.shared.options.content.tick_hz);
    let mut cells = Cells::new(Limit::walk());

    install_faceted_field(arena, &[-1..=1, -1..=1, -1..=1], slope_26_depth, |_, _, _| dirt);
    let mid_actor = facets::stand(&mut cells, &z_reach, 6, 8, 0..16, &arena.sim.residency).expect("stands on slope");
    let frac_y = (mid_actor.position.offset[1] / VOXEL_METRES).fract();
    assert!(frac_y > 0.05 && frac_y < 0.95, "fixture stands mid-voxel on slope (frac_y={frac_y})");
    let buried_below = mid_actor.position.moved([0.0, -2.0, 0.0]).expect("in world");
    let mut found_closed = Vec::new();
    let mut facet = super::super::states::FacetQuery {
        cells: &mut cells,
        ground: crate::sim::FacetGround::bare(&arena.sim.residency),
    };
    between(&z_habitus, &mid_actor.position, &buried_below, &arena.sim.residency, Some(&mut facet), |v| {
        found_closed.push(v);
    });
    assert!(!found_closed.is_empty(), "closed faceted slope at mid-voxel height must report bearing voxels");
    assert_eq!(
        super::super::states::straight_to_remembered(
            &z_habitus,
            z_hunt.arrive_m,
            &mid_actor,
            &buried_below,
            &arena.sim.residency,
            Some(&mut facet),
        )
        .forward,
        0,
        "hunter over closed sloped floor must stop"
    );
    assert_eq!(
        super::super::states::straight_to_seen(
            &z_habitus,
            z_hunt.arrive_m,
            dt,
            &mid_actor,
            &buried_below,
            &arena.sim.residency,
            Some(&mut facet),
        )
        .forward,
        0,
        "hunter in sight over closed sloped floor must stop"
    );

    let shelf_depth = |wx: i32, wy: i32, _wz: i32| -> i16 {
        let surface_q = if wx <= 4 { 9 * 256 } else { 9 * 256 - 100 };
        let d = surface_q - wy * 256;
        i16::try_from(d.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).expect("clamped")
    };
    install_faceted_field(arena, &[-1..=1, -1..=1, -1..=1], shelf_depth, |_, _, _| dirt);
    assert_eq!(arena.sim.residency.voxel(VoxelPos::new(6, 8, 8)).expect("held").block(), dirt);
    let rim_actor = ActorState {
        position: MorkPosition { chunk: [0, 0, 0], offset: [2.85, 4.5, 4.25] },
        velocity: [0.0; 3],
        grounded: true,
        ..ActorState::default()
    };
    let pit_place = MorkPosition { chunk: [0, 0, 0], offset: [3.05, 2.5, 4.25] };
    let mut facet = super::super::states::FacetQuery {
        cells: &mut cells,
        ground: crate::sim::FacetGround::bare(&arena.sim.residency),
    };
    assert_ne!(
        super::super::states::straight_to_remembered(
            &z_habitus,
            z_hunt.arrive_m,
            &rim_actor,
            &pit_place,
            &arena.sim.residency,
            Some(&mut facet),
        )
        .forward,
        0,
        "hunter at faceted rim over open drop must walk forward"
    );
    assert_ne!(
        super::super::states::straight_to_seen(
            &z_habitus,
            z_hunt.arrive_m,
            dt,
            &rim_actor,
            &pit_place,
            &arena.sim.residency,
            Some(&mut facet),
        )
        .forward,
        0,
        "hunter in sight at faceted rim over open drop must walk forward"
    );
}

#[test]
fn faceted_hunter_at_wall_and_doorway_on_a_slope() {
    // Strength 10: dirt (threshold 1) and wood (threshold 9) are breakable; brick (12) and stone (20) are hopeless.
    let (mut arena, player, z_kind, dirt, wood, brick, stone) = faceted_slope_arena(10);
    // Park the player out of sight behind the wall without dropping residency.
    let park = MorkPosition::of_voxel_centre([14, 15, 8]);
    arena.sim.actors.get_mut(player).expect("player").state =
        ActorState { position: park, grounded: true, ..ActorState::default() };

    let mob = check_faceted_wall_on_slope(&mut arena, player, z_kind, dirt, stone);
    check_faceted_doorways_on_slopes(&mut arena, player, mob, z_kind, dirt, stone);
    check_faceted_sliver_toughness(&mut arena, z_kind, dirt, wood, brick, stone);
    check_faceted_way_down(&mut arena, z_kind, dirt);
}

#[test]
fn faceted_bash_dig_uses_shared_expansion_and_refuses_missing_neighbour_chunk() {
    use mork_core::movement::facets::{Ground as FacetGround, Mark};
    use mork_core::world::coords::local_xyz;
    use mork_core::world::ground::{SliverOwner, sliver_owner};

    let options = new_ground_options(8);
    let block = crate::block::Block::allocate(&options, &[], &[]);
    let mut arena = Arena::on(&options, block);
    let (sx, sz) = (options.content.players.spawn_x, options.content.players.spawn_z);
    let squares = arena.shared.squares.as_ref().expect("faceted world has MapSquares");
    let (owner, sliver) = find_cross_border_sliver(squares, sx, sz);
    arena.centre = (owner.x, owner.z);
    arena.floor_y = owner.y;
    let _player = arena.add_player(0, 0.0, 0.0);
    arena.settle();

    // Part A: Find an unmarked filled voxel on the +X outer face of residency whose +X neighbour
    // chunk is in-world and unloaded. Breaking it must refuse the entire dig rather than skipping
    // the missing neighbour chunk.
    let base = owner.chunk();
    let max_cx = (base.x..base.x + 32)
        .take_while(|&cx| arena.sim.residency.chunk_ground(ChunkPos::new(cx, base.y, base.z)).is_some())
        .last()
        .expect("resident chunk row");
    let edge_chunk = ChunkPos::new(max_cx, base.y, base.z);
    let missing_neighbour = ChunkPos::new(max_cx + 1, base.y, base.z);
    assert!(missing_neighbour.in_world(), "neighbour chunk beyond residency edge is in world");
    assert!(arena.sim.residency.chunk_ground(missing_neighbour).is_none(), "neighbour chunk is not resident");

    let edge_voxel = (0..16i32)
        .flat_map(|ly| (0..16i32).map(move |lz| (ly, lz)))
        .find_map(|(ly, lz)| {
            let g = FacetGround::chunk(&arena.sim.residency, edge_chunk)?;
            let (uy, uz) = (usize::try_from(ly).expect("0..16"), usize::try_from(lz).expect("0..16"));
            (g.mark([15, uy, uz]).is_none() && g.filled([15, uy, uz])).then(|| {
                let low = edge_chunk.voxel(0);
                VoxelPos::new(low.x + 15, low.y + ly, low.z + lz)
            })
        })
        .expect("outer edge chunk has an unmarked filled natural voxel on its +X face");

    let before_voxel = arena.sim.residency.voxel(edge_voxel).expect("edge voxel resident");
    let before_refused = arena.stats().bash_breaks_refused;
    arena.sim.bashing.as_mut().expect("new-ground zombies bash").due.push(super::BashTarget::Block(edge_voxel));
    arena.sim.break_due(&arena.shared);
    assert_eq!(arena.sim.store.edited_chunks(), 0, "missing neighbour chunk must refuse entire bash dig");
    assert_eq!(arena.sim.residency.voxel(edge_voxel), Some(before_voxel), "edge voxel must stay untouched");
    assert_eq!(arena.stats().bash_breaks_refused, before_refused + 1, "refused bash dig must be counted");

    // Part B: Breaking an unmarked natural sliver directly through `break_due` expands by C1's
    // rule, clearing both the sliver and its solid owner atomically.
    assert_eq!(sliver_owner(&arena.sim.residency, sliver), SliverOwner::Owned(owner));
    assert_ne!(arena.sim.store.voxel(owner).block(), AIR);
    arena.sim.bashing.as_mut().expect("bashing").due.push(super::BashTarget::Block(sliver));
    arena.sim.break_due(&arena.shared);
    assert_eq!(arena.sim.store.voxel(owner).block(), AIR, "breaking a sliver must clear its solid owner");
    let (slx, sly, slz) = local_xyz(sliver.index());
    assert_eq!(
        FacetGround::chunk(&arena.sim.residency, sliver.chunk()).expect("resident").mark([slx, sly, slz]),
        Some(Mark::Nothing),
        "sliver itself must be marked Nothing"
    );
}

#[test]
fn a_pack_of_eight_at_a_closed_brick_wall_changes_no_voxel_and_forgets_after_give_up() {
    const HALF_WALL: i32 = 16;
    const RUN_SECONDS: u64 = 120;

    let (mut arena, player, mobs, _, brick) = pack_at_closed_wall(HALF_WALL, "brick", "mork.building-blocks:brick");
    let kind = arena.sim.actors.get(mobs[0]).expect("mob").kind;
    let habitus = *arena.shared.options.habitus_table.of(kind).expect("habitus");
    let bash = arena.shared.options.hunt_table.bash(kind).expect("zombie_1 bashes");
    let tick_hz = arena.shared.options.content.tick_hz;
    assert!(bash.strength <= brick.threshold, "zombie_1 cannot damage brick");
    for &mob in &mobs {
        assert!(!overlaps_solid(&habitus, &position(&arena, mob), &arena.sim.residency), "placed clear of the wall");
    }

    // Move the player past sight range behind the closed brick wall, within `sim_reach` of the pack at the wall, and
    // quiet: the last look that saw them was when `pack_at_closed_wall` ended, so the next look (`look_every` ticks
    // on) drops sight and starts `ticks_unseen` at 1.
    let away = arena.standing_past_the_floor_at(13.0, 0.0);
    arena.sim.actors.get_mut(player).expect("player").state = away;
    let brick_id = block("brick");
    let before_edits = arena.stats().edits_by_cause;
    let look_every = u64::from(arena.shared.options.content.world.look_every_ticks);
    let give_up_ticks = arena.sim.mobs.get(mobs[0]).expect("mob").hunt.expect("it hunts").give_up_ticks;
    let forget_bound = look_every + give_up_ticks;
    let run_ticks = RUN_SECONDS * u64::from(tick_hz);
    let (cx, cz) = arena.centre;
    let mut forgot = [None::<u64>; 8];

    for elapsed in 1..=run_ticks {
        arena.step_tick();
        assert_eq!(arena.stats().edits_by_cause, before_edits, "no voxel edited on elapsed tick {elapsed}");
        assert!(
            arena.sim.bashing.as_ref().expect("bashes").damage.damaged(arena.sim.ran).next().is_none(),
            "damage table is empty on elapsed tick {elapsed}"
        );
        for (n, &mob) in mobs.iter().enumerate() {
            assert!(
                !overlaps_solid(&habitus, &position(&arena, mob), &arena.sim.residency),
                "zombie {n} in a block at elapsed tick {elapsed}"
            );
            if target(&arena, mob).is_none() {
                forgot[n].get_or_insert(elapsed);
            } else {
                assert!(forgot[n].is_none(), "zombie {n} reacquired a target at elapsed tick {elapsed}");
            }
        }
    }
    for dz in -HALF_WALL..=HALF_WALL {
        for dy in 1..=5 {
            assert_eq!(
                arena.sim.store.voxel(VoxelPos::new(cx, arena.floor_y + dy, cz + dz)).block(),
                brick_id,
                "wall voxel ({dz}, {dy}) stayed brick"
            );
        }
    }
    assert!(hits(&arena) > 0, "the pack hit the brick wall before giving up");
    assert_eq!(arena.stats().bash_damage_forgotten, 0, "no block ever entered the damage table");
    for (n, got) in forgot.iter().enumerate() {
        let tick = got.unwrap_or_else(|| panic!("zombie {n} never forgot over {RUN_SECONDS} s"));
        assert!(
            tick >= give_up_ticks && tick <= forget_bound,
            "zombie {n} forgot at elapsed tick {tick}, expected within {give_up_ticks}..={forget_bound}"
        );
    }
}

#[test]
fn faceted_hunter_beyond_reach_over_open_way_down_walks_off_edge() {
    use mork_core::movement::facets::{Cells, Limit};

    let (mut arena, player, z_kind, dirt, _, _, _) = faceted_slope_arena(10);
    // Vertical cliff independent of wy: wx <= 4 has depth +200, wx >= 8 has depth -1000, so the faceted cliff
    // face sits at wx = 4.667 (x = 2.333 m). Voxel (4, 8, 8) (x in [2.0, 2.5) m, centre x = 2.25 m) is naturally
    // filled (solid dirt for cube Solids), while everything past x = 2.333 m is open air all the way down.
    let rim_cliff = |wx: i32, _wy: i32, _wz: i32| -> i16 {
        let d = if wx <= 4 { 200 } else { 200 - (wx - 4) * 300 };
        i16::try_from(d.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).expect("clamped")
    };
    install_faceted_field(&mut arena, &[-1..=1, -1..=1, -1..=1], rim_cliff, |_, _, _| dirt);
    // Clear above wy = 8 (flat rim top at y = 4.50 m) and build a flat pit floor at wy = 3 (y = 2.0 m).
    for vx in 2..=8 {
        for vz in 6..=10 {
            for vy in 9..=13 {
                let _ = arena.sim.edit(VoxelPos::new(vx, vy, vz), AIR, &arena.shared);
            }
            if vx >= 5 {
                let _ = arena.sim.edit(VoxelPos::new(vx, 3, vz), dirt, &arena.shared);
                for vy in 4..=8 {
                    let _ = arena.sim.edit(VoxelPos::new(vx, vy, vz), AIR, &arena.shared);
                }
            }
        }
    }
    assert_eq!(
        arena.sim.residency.voxel(VoxelPos::new(4, 8, 8)).expect("held").block(),
        dirt,
        "fixture: voxel (4, 8, 8) must be solid dirt so cube bearing_voxels would think the way down is closed"
    );

    // Hunter stands at x = 2.66 m (left edge 2.31 m resting on the rim top [2.0, 2.333] m at y = 4.50 m).
    // Player stands in the pit at x = 2.78 m, y = 2.0 m: 2.5 m below (beyond 1.5 m reach), 0.12 m ahead
    // (within arrive_m = 0.25 m), footprint [2.43, 3.13] m — solid in cube Solids (overlaps wx = 4), open on facets.
    arena.sim.actors.get_mut(player).expect("player").state = ActorState {
        position: MorkPosition { chunk: [0, 0, 0], offset: [2.78, 2.0, 4.25] },
        grounded: true,
        ..ActorState::default()
    };
    let rim = ActorState {
        position: MorkPosition { chunk: [0, 0, 0], offset: [2.66, 4.5, 4.25] },
        yaw: 16384,
        grounded: true,
        ..ActorState::default()
    };
    let z_habitus = *arena.shared.options.habitus_table.of(z_kind).expect("habitus");
    let mut cells = Cells::new(Limit::walk());
    assert!(
        !facets::overlaps_solid(&mut cells, &z_habitus, &rim.position, &arena.sim.residency),
        "fixture: hunter starts clear on the shelf rim"
    );
    let mob = spawn_mob_at(&mut arena, z_kind, rim);

    let (mut saw_player, mut went_airborne, mut dropped_below_rim) = (false, false, false);
    for _ in 0..45 {
        arena.step_tick();
        if target(&arena, mob).is_some() {
            saw_player = true;
        }
        let st = arena.sim.actors.get(mob).expect("mob").state;
        went_airborne |= !st.grounded;
        if st.position.to(&rim.position)[1] > 1.0 {
            dropped_below_rim = true;
            break;
        }
    }
    assert!(saw_player, "hunter must see the player in the pit");
    assert!(went_airborne, "hunter must step off the faceted rim into the air");
    assert!(
        dropped_below_rim,
        "hunter beyond reach over open faceted drop must walk off the edge (ended at {:?})",
        position(&arena, mob)
    );
}

#[test]
fn faceted_hunter_holds_at_brick_wall_with_sliver_and_breaks_wooden_one() {
    use mork_core::movement::facets::{Ground as FacetGround, Mark};
    use mork_core::world::coords::local_xyz;
    use mork_core::world::ground::{SliverOwner, sliver_owner};

    // Vertical natural cliff independent of wy: wx <= 8 has depth -200, wx >= 12 has depth +1000,
    // so wx = 8 is an unmarked natural sliver whose owner is (9, wy, z) for every wall row wy.
    let cliff_depth = |wx: i32, _wy: i32, _wz: i32| -> i16 {
        let d = if wx <= 8 { -200 } else { -200 + (wx - 8) * 300 };
        i16::try_from(d.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).expect("clamped")
    };
    let setup_wall = |arena: &mut Arena, dirt: MorkBlockId, wall_block: MorkBlockId| {
        install_faceted_field(arena, &[-1..=1, -1..=1, -1..=1], cliff_depth, |_, _, _| wall_block);
        // Flat floor via Mark::Whole (leaves natural filled flags intact so (8, 7, z) stays unfilled).
        for vx in 2..=14 {
            for vz in 4..=12 {
                let _ = arena.sim.edit(VoxelPos::new(vx, 7, vz), dirt, &arena.shared);
            }
        }
        // Clear behind the wall so the hunter can walk through once wx = 9 and its sliver wx = 8 go.
        for vx in 10..=14 {
            for vz in 4..=12 {
                for vy in 8..=13 {
                    let _ = arena.sim.edit(VoxelPos::new(vx, vy, vz), AIR, &arena.shared);
                }
            }
        }
    };

    // Part A: brick wall (threshold 12) with natural sliver before it holds against a strength-10 zombie.
    let (mut arena, player, z_kind, dirt, wood, brick, _) = faceted_slope_arena(10);
    setup_wall(&mut arena, dirt, brick);
    let sliver = VoxelPos::new(8, 9, 8);
    let owner = VoxelPos::new(9, 9, 8);
    let (slx, sly, slz) = local_xyz(sliver.index());
    let cg = FacetGround::chunk(&arena.sim.residency, sliver.chunk()).expect("resident");
    assert!(cg.mark([slx, sly, slz]).is_none() && cg.sliver([slx, sly, slz]), "fixture: {sliver:?} is unmarked sliver");
    assert_eq!(arena.sim.residency.voxel(sliver).expect("held").block(), AIR);
    assert_eq!(sliver_owner(&arena.sim.residency, sliver), SliverOwner::Owned(owner));
    assert_eq!(arena.sim.toughness_at(sliver).map(|t| t.threshold), Some(12), "sliver inherits brick threshold 12");

    let behind = MorkPosition::of_voxel_centre([12, 8, 8]);
    arena.sim.actors.get_mut(player).expect("player").state =
        ActorState { position: behind, grounded: true, ..ActorState::default() };
    let start = ActorState {
        position: MorkPosition { chunk: [0, 0, 0], offset: [3.25, 4.0, 4.25] },
        grounded: true,
        ..ActorState::default()
    };
    let mob = spawn_mob_at(&mut arena, z_kind, start);
    arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("hunts").target =
        Some(Target { handle: player, last_seen: behind, ticks_unseen: 0 });

    for _ in 0..150 {
        arena.step_tick();
    }
    assert!(hits(&arena) > 0, "hunter must swing at the brick wall behind the sliver");
    assert!(
        arena.sim.bashing.as_ref().expect("bashes").damage.damaged(arena.sim.ran).next().is_none(),
        "brick wall with sliver before it must take zero damage from strength 10"
    );
    for vy in 8..=12 {
        assert_eq!(arena.sim.residency.voxel(VoxelPos::new(9, vy, 8)).expect("held").block(), brick);
        let s = VoxelPos::new(8, vy, 8);
        let (x, y, z) = local_xyz(s.index());
        assert_eq!(
            FacetGround::chunk(&arena.sim.residency, s.chunk()).expect("resident").mark([x, y, z]),
            None,
            "sliver {s:?} before brick wall must remain intact"
        );
    }
    assert!(position(&arena, mob).voxel()[0] < 9, "hunter must stay held before the brick wall");

    // Part B: wooden wall (threshold 9) with the same natural sliver before it breaks and lets the hunter through.
    let (mut arena, player, z_kind, dirt, _, _, _) = faceted_slope_arena(10);
    setup_wall(&mut arena, dirt, wood);
    assert_eq!(arena.sim.toughness_at(sliver).map(|t| t.threshold), Some(9), "sliver inherits wood threshold 9");

    arena.sim.actors.get_mut(player).expect("player").state =
        ActorState { position: behind, grounded: true, ..ActorState::default() };
    let mob = spawn_mob_at(&mut arena, z_kind, start);
    arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("hunts").target =
        Some(Target { handle: player, last_seen: behind, ticks_unseen: 0 });

    let got_through = (0..700).any(|_| {
        arena.step_tick();
        position(&arena, mob).voxel()[0] >= 10
    });
    assert!(
        got_through,
        "strength-10 hunter must break through wooden wall with sliver before it (ended at {:?})",
        position(&arena, mob).voxel()
    );
    let cleared_pair = (8..=11).any(|vy| {
        let wall = VoxelPos::new(9, vy, 8);
        let sliver_at = VoxelPos::new(8, vy, 8);
        let (lx, ly, lz) = local_xyz(sliver_at.index());
        arena.sim.residency.voxel(wall).is_some_and(|v| v.block() == AIR)
            && FacetGround::chunk(&arena.sim.residency, sliver_at.chunk()).and_then(|g| g.mark([lx, ly, lz]))
                == Some(Mark::Nothing)
    });
    assert!(cleared_pair, "breaking the wooden wall must clear both wood owner and owned sliver");
}

#[test]
fn faceted_two_of_a_pack_take_a_door_from_the_side() {
    use mork_core::movement::facets::{Cells, Limit};

    let (mut arena, player, z_kind, dirt, _, _, stone) = faceted_slope_arena(10);
    install_faceted_field(&mut arena, &[-1..=1, -1..=1, -1..=1], slope_26_depth, |_, _, _| dirt);
    // Stone wall across vz = 2..=14 on the 26.6-degree uphill slope, with a 2-voxel doorway at vz = 9..=10.
    for vz in (2..=14).filter(|vz| !(9..=10).contains(vz)) {
        for vy in 9..=14 {
            let _ = arena.sim.edit(VoxelPos::new(8, vy, vz), stone, &arena.shared);
        }
    }

    let z_reach = arena.sim.facet_reaches[usize::from(z_kind)].expect("zombie has facet reach");
    let z_habitus = *arena.shared.options.habitus_table.of(z_kind).expect("habitus");
    let mut cells = Cells::new(Limit::walk());
    let behind = MorkPosition::of_voxel_centre([12, 11, 7]);
    arena.sim.actors.get_mut(player).expect("player").state =
        ActorState { position: MorkPosition::of_voxel_centre([14, 15, 7]), grounded: true, ..ActorState::default() };

    // Spawn two spaced zombies off to the -Z side of the doorway (within door_reach_m = 1.0 m of vz = 9..=10).
    let start_a = facets::stand(&mut cells, &z_reach, 6, 7, 0..16, &arena.sim.residency).expect("mob A stands");
    let start_b = facets::stand(&mut cells, &z_reach, 6, 8, 0..16, &arena.sim.residency).expect("mob B stands");
    let mobs = [spawn_mob_at(&mut arena, z_kind, start_a), spawn_mob_at(&mut arena, z_kind, start_b)];
    for mob in mobs {
        arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("hunts").target =
            Some(Target { handle: player, last_seen: behind, ticks_unseen: 0 });
    }

    let mut both_passed = false;
    for tick in 1..=200 {
        arena.step_tick();
        for (i, &mob) in mobs.iter().enumerate() {
            assert!(
                !facets::overlaps_solid(&mut cells, &z_habitus, &position(&arena, mob), &arena.sim.residency),
                "pack member {i} overlapped solid facets on tick {tick}"
            );
        }
        if mobs.iter().all(|&mob| position(&arena, mob).voxel()[0] >= 9) {
            both_passed = true;
            break;
        }
    }
    let spacing = arena.stats().spacing;
    assert!(spacing.candidates > 0, "the two hunters must read each other's spacing");
    assert!(spacing.spared > 0, "spacing must give way at the faceted door mouth");
    assert!(
        both_passed,
        "both pack members must take the sloped door from the side (ended at {:?})",
        mobs.map(|m| position(&arena, m).voxel())
    );
}
