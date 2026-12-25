use mork_core::content::{BashContent, ServerBashContent, SharedContent};
use mork_core::movement::overlaps_solid;
use mork_core::protocol::{ActorWire, Deed, LastDeed, Message};
use mork_core::world::block::AIR;
use mork_core::world::coords::{ChunkPos, VOXEL_METRES, VoxelPos};
use mork_core::world::store::{SavedChunk, generated_chunk};
use mork_core::world::worldgen::surface_height;

use super::super::damage::Hit;
use super::super::pursuit::{boundary_offset, remember_at, standing_voxel};
use super::super::states::Stepped;
use super::super::tests::*;
use super::super::*;
use crate::block::{test_block as block, test_shared};
use crate::stats::MobState::{AtPlayer, Blocked, Far, InAir, OnItsWay, WithoutTarget};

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
    let (mut arena, _, mob) = at_a_wall(bashing(40, 0.5), block("brick"));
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
    let (mut arena, player, first) = at_a_wall(bashing(10, 1.0), block("brick"));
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
    // One brick at the head, which a jump clears nothing of, is all that stands in the way of two hunters on one
    // place.
    let only = in_wall(&arena, 4, 0);
    arena.sim.edit(only, block("brick"), &arena.shared).expect("room").expect("laid");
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
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    let options = &arena.shared.options;
    let habitus = options.habitus_table.of(kind).expect("habitus");
    let mut after = arena.standing_at(0.0, CLEAR_OF_THE_SIDE);
    after.velocity = [along_x, 0.0, 0.0];
    assert!(!overlaps_solid(habitus, &after.position, &arena.sim.residency), "no block holds it");
    let pushed = after.position.moved([2.0, 0.0, 2.0]).expect("in world");
    let stepped = Stepped {
        habitus,
        hunt: options.hunt_table.of(kind).expect("it hunts"),
        tried: [1.0, 0.0, 1.0],
        after,
        intent: steer_towards(&after.position, &pushed, 0.0, false, after.yaw),
        place: after.position.moved(place).expect("in world"),
        in_sight,
        reset_sample: false,
        held: false,
    };
    arena.sim.bash_target(&stepped, 10)
}

/// A hunter on the arena's centre beside a wall of brick a voxel to its side, along the x axis.
fn beside_a_wall() -> (Arena, ActorHandle) {
    let mut arena = bashing(10, 1.0);
    arena.add_player(0, -4.0, 0.0);
    arena.settle();
    let (cx, cz) = arena.centre;
    for dx in -2..=2 {
        for dy in 1..=4 {
            let at = VoxelPos::new(cx + dx, arena.floor_y + dy, cz + 1);
            arena.sim.edit(at, block("brick"), &arena.shared).expect("room").expect("laid");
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
    // Farther than a hunter walks to, though neither axis alone is.
    assert!(0.2_f32.hypot(0.2) > LAST_SEEN_ARRIVAL_M);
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
    let brick = test_shared().toughness()[usize::from(block("brick"))];
    let damage = &mut arena.sim.bashing.as_mut().expect("a kind bashes").damage;
    assert_eq!(damage.hit(side, 10, brick, arena.sim.ran), Hit::Damaged);
    // Ahead, and aside by more than a hunter walks to.
    for across in [0.0, 0.3] {
        assert_eq!(pushed_target(&mut arena, mob, 1.0, [1.4, 0.0, across], true), Some(pane), "{across} m across");
    }
}

#[test]
fn a_player_moving_unseen_behind_the_wall_changes_no_hit_and_no_step() {
    let course = |behind: bool| {
        let (mut arena, player, mob) = at_a_wall(bashing(20, 0.2), block("brick"));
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
    // Brick's threshold is 4.
    for (strength, keeps) in [(5, true), (4, false)] {
        let (mut arena, _, mob) = at_a_wall(bashing(strength, 0.5), block("brick"));
        // Twice what it remembers an unseen target for.
        for _ in 0..120 {
            arena.step_tick();
        }
        assert!(hits(&arena) >= 2, "strength {strength}");
        assert_eq!(target(&arena, mob).is_some(), keeps, "strength {strength}");
        assert_eq!(damaged(&arena, 12).is_empty(), !keeps, "strength {strength}");
    }
    let (mut arena, _, mob) = at_a_wall(bashing(80, 0.1), block("brick"));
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
    let (mut arena, _, mob) = at_a_wall(bashing(10, 1.5), block("brick"));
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
    let (mut arena, _, mob) = at_a_wall(bashing(10, 5.0), block("brick"));
    step_to_hit(&mut arena, 60);
    far(&mut arena, mob);
    let [((up, across), 10)] = damaged(&arena, 12)[..] else { panic!("{:?}", damaged(&arena, 12)) };
    let at = in_wall(&arena, up, across);
    assert_eq!(arena.sim.edit(at, block("brick"), &arena.shared), Ok(None));
    assert_eq!(damaged(&arena, 12).len(), 1, "nothing changed");
    arena.sim.edit(at, block("stone"), &arena.shared).expect("room").expect("changed");
    arena.sim.edit(at, block("brick"), &arena.shared).expect("room").expect("changed");
    assert_eq!(damaged(&arena, 12), []);
}

#[test]
fn damage_wears_off_damage_lasts_s_after_the_hit() {
    let arena = bashing_with(10, 5.0, |bounds| bounds.damage_lasts_s = 1);
    let (mut arena, _, mob) = at_a_wall(arena, block("brick"));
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
    let (mut arena, player, _) = at_a_wall(arena, block("brick"));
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

/// A pack of `count` of the game's zombies, hitting harder and oftener so that it is soon through, about a ring of
/// brick and glass `thick` voxels wide round a player, each standing `shift` metres off its place: stepped until one
/// is within the ring and `after` ticks more, no body in a solid voxel of the sim's world after any tick.
fn a_pack_breaks_in(count: usize, thick: i32, shift: [f32; 2], after: u32) {
    const INNER: i32 = 4;
    let content = SharedContent::load(&mork_test_support::content::compiled("demo-pack")).expect("loads");
    let zombie = content.actors().kinds["mork.bestiary:zombie_1"].clone();
    let mut arena = Arena::open_with(|options| {
        options.content.capacity.actors = options.content.capacity.actors.max(96);
        customize_kinds(
            options,
            [(SPACED, |kind: &mut mork_core::content::KindContent| {
                *kind = zombie.clone();
                kind.bash = Some(bash_of(40, 0.2));
            })],
        );
    });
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
                let of = block(if dy <= 3 { "brick" } else { "glass" });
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

/// Stages a pack of eight of `demo-pack`'s `zombie_1` facing a player 4 m beyond the arena's centreline until every
/// zombie sees the player, then raises a closed five-high brick wall along `x = 0` between them.
fn pack_at_closed_brick_wall(half_wall: i32) -> (Arena, [ActorHandle; 8], MorkPosition, mork_core::content::Toughness) {
    let content = SharedContent::load(&mork_test_support::content::compiled("demo-pack")).expect("loads");
    let zombie = content.actors().kinds["mork.bestiary:zombie_1"].clone();
    let mut arena = Arena::open_with(|options| {
        customize_kinds(options, [(SPACED, |kind: &mut mork_core::content::KindContent| *kind = zombie.clone())]);
    });
    let brick_id = block("brick");
    let brick = arena.shared.options.toughness[usize::from(brick_id)].expect("brick has toughness");
    let demo_brick_id = content.blocks().id("mork.building-blocks:brick").expect("brick");
    let demo_brick = content.toughness()[usize::from(demo_brick_id)].expect("base brick has toughness");
    assert_eq!(brick, demo_brick, "test brick matches the game's brick");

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
            arena.sim.edit(VoxelPos::new(cx, arena.floor_y + dy, cz + dz), brick_id, &arena.shared).expect("room");
        }
    }
    (arena, mobs, target_pos, brick)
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
fn a_pack_of_eight_breaks_a_closed_brick_wall_and_all_eight_come_through() {
    const HALF_WALL: i32 = 16;
    const DOOR_SECONDS: u64 = 8;

    let (mut arena, mobs, target_pos, brick) = pack_at_closed_brick_wall(HALF_WALL);
    let kind = arena.sim.actors.get(mobs[0]).expect("mob").kind;
    let habitus = *arena.shared.options.habitus_table.of(kind).expect("habitus");
    let bash = arena.shared.options.hunt_table.bash(kind).expect("zombie_1 bashes");
    let tick_hz = arena.shared.options.content.tick_hz;
    assert!(bash.strength > brick.threshold, "zombie_1 damages brick");
    for &mob in &mobs {
        assert!(!overlaps_solid(&habitus, &position(&arena, mob), &arena.sim.residency), "placed clear of the wall");
    }

    // Bound from the design and content numbers: breaking a body-wide hole (`fits_w x fits_h` bricks) at one
    // zombie's rate, plus 8 s for the last of eight to come through a door and reach the player.
    #[allow(clippy::cast_possible_truncation)] // a body's few voxels
    let fits_w = (2.0 * habitus.radius / VOXEL_METRES).ceil() as i32;
    #[allow(clippy::cast_possible_truncation)] // a body's few voxels
    let fits_h = (habitus.height / VOXEL_METRES).ceil() as i32;
    let hole_blocks = u64::try_from(fits_w * fits_h).expect("positive");
    let hits_per_brick = u64::from(brick.durability.div_ceil(bash.strength));
    let interval_ticks = mork_core::movement::duration_ticks(bash.interval_s, tick_hz);
    let breaking_ticks = hole_blocks * hits_per_brick * interval_ticks;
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
        "pack of eight at brick wall: first_hole {first_hole:?} (bound {breaking_ticks} ticks / {:.1} s), \
         through {through:?}, arrived {arrived:?}, total {elapsed_end} ticks / {:.2} s \
         (bound {total_bound} ticks / {:.1} s), hits {}, breaks {breaks}",
        seconds(breaking_ticks),
        seconds(elapsed_end),
        seconds(total_bound),
        hits(&arena),
    );

    let (hole_tick, _, _) = first_hole.expect("a body-wide hole opened in the brick wall");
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
