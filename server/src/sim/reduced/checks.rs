//! The reduced tier's checks: who the full tier takes back, and when.

use mork_core::actors::position::MorkPosition;
use mork_core::content::{MorkClimbing, SightContent};
use mork_core::movement::{ActorState, MorkMovementMode};
use mork_core::world::block::{AIR, MorkBlockId};
use mork_core::world::coords::{SHIFT, VOXEL_METRES};
use mork_core::world::store::{SavedChunk, generated_chunk};
use mork_core::world::voxel::{PLAYER_WORK, Voxel};
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};

use super::tests::{HUNTER, LANDS_WITHIN, WIDE, crowded, in_the_air, state, tier_of};
use super::{ASK_AGAIN_TICKS, SERVE_READS, TICK_READS};
use crate::actors::ActorHandle;
use crate::block::{test_block as block, test_shared};
use crate::mobs::{Allowance, NotStepped, Tier};
use crate::sim::tests::{Arena, customize_kinds};

/// An arena with a player at its western end, whose ground is in.
fn visited(mut arena: Arena) -> (Arena, ActorHandle) {
    let player = arena.add_player(0, -7.0, -7.0);
    arena.settle();
    (arena, player)
}

/// Fills the box of voxels from `low` to `high`, each counted from the arena's centre column and its floor.
pub(super) fn fill(arena: &mut Arena, low: [i32; 3], high: [i32; 3], id: MorkBlockId) {
    lay(arena, low, high, |_| id);
}

/// `fill` with the block of each height over the floor chosen by `id`. An edit hashes its whole chunk, too dear for a
/// wide floor, so before the first tick, when no one has seen the ground, a column of chunks that neither an edit nor
/// the sky has a record of goes into the store as whole chunks, as a load's does. Those are not captured by a save.
pub(super) fn lay(arena: &mut Arena, low: [i32; 3], high: [i32; 3], id: impl Fn(i32) -> MorkBlockId) {
    let ((x, z), floor) = (arena.centre, arena.floor_y);
    let low = VoxelPos::new(x + low[0], floor + low[1], z + low[2]);
    let high = VoxelPos::new(x + high[0], floor + high[1], z + high[2]);
    let (first, last) = (low.chunk(), high.chunk());
    for chunk_x in first.x..=last.x {
        for chunk_z in first.z..=last.z {
            let chunks = (first.y..=last.y).map(|chunk_y| ChunkPos::new(chunk_x, chunk_y, chunk_z));
            let column = ColumnPos::new(chunk_x, chunk_z);
            let whole = arena.sim.ran == 0
                && arena.sim.sky.heights(column).is_none()
                && chunks.clone().all(|chunk| arena.sim.store.edited_state(chunk).is_none());
            for chunk in chunks {
                lay_chunk(arena, chunk, [low, high], &id, whole);
            }
            if whole {
                arena.sim.sky.restore_column(column, &arena.sim.store);
            }
        }
    }
}

/// The part of `lay`'s box in `chunk`, as a whole chunk or an edit a voxel.
fn lay_chunk(
    arena: &mut Arena,
    chunk: ChunkPos,
    [low, high]: [VoxelPos; 2],
    id: &impl Fn(i32) -> MorkBlockId,
    whole: bool,
) {
    let store = &arena.sim.store;
    let mut saved = whole.then(|| {
        let blocks = generated_chunk(store.worldgen(), store.terrain_seed(), chunk);
        (blocks.clone(), SavedChunk { pos: chunk, version: 1, blocks })
    });
    let span = |low: i32, high: i32, chunk: i32| low.max(chunk << SHIFT)..=high.min(((chunk + 1) << SHIFT) - 1);
    for x in span(low.x, high.x, chunk.x) {
        for y in span(low.y, high.y, chunk.y) {
            for z in span(low.z, high.z, chunk.z) {
                let (at, block) = (VoxelPos::new(x, y, z), id(y - arena.floor_y));
                if let Some((_, saved)) = &mut saved {
                    saved.blocks[at.index()] = Voxel::new(block, PLAYER_WORK).expect("a block of the palette");
                } else {
                    let _ = arena.sim.edit(at, block, &arena.shared);
                }
            }
        }
    }
    // As with edits, a chunk that the box leaves as generated takes no room in the store.
    if let Some((generated, saved)) = saved
        && saved.blocks != generated
    {
        arena.sim.store.restore(&saved).expect("room for the arena's ground");
    }
}

pub(super) fn voxels(count: i32) -> f32 {
    f32::from(i16::try_from(count).expect("a few voxels")) * VOXEL_METRES
}

/// Moves `mob` up by `up` voxels from where it is.
fn raise(arena: &mut Arena, mob: ActorHandle, up: i32) {
    let state = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
    state.position = state.position.moved([0.0, voxels(up), 0.0]).expect("in the world");
}

/// Sets `mob` rising and told it stands, so that a full step of it moves it and a check does not.
fn set_rising(arena: &mut Arena, mob: ActorHandle) -> ActorState {
    let rising = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
    (rising.velocity, rising.grounded) = ([0.0, 1.0, 0.0], true);
    *rising
}

/// The promotions made and held back so far.
fn counted(arena: &Arena) -> (u64, u64) {
    let stats = arena.stats();
    (stats.mob_promotions, stats.mob_promotions_held_back)
}

#[test]
fn a_new_mob_is_checked_and_stepped_on_the_same_tick() {
    let (mut arena, _) = visited(Arena::open());
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    let before = set_rising(&mut arena, mob);
    assert!(matches!(tier_of(&arena, mob), Tier::Standing { .. }), "not the full tier's unchecked");
    arena.step_tick();
    assert_eq!(tier_of(&arena, mob), Tier::Full);
    assert_eq!(counted(&arena), (1, 0));
    assert_ne!(state(&arena, mob).position, before.position, "stepped on the tick it passed");
    arena.step_tick();
    assert_eq!(counted(&arena), (1, 0), "and not checked again while its box stays ready");
}

#[test]
fn a_mob_on_a_top_over_a_cave_and_one_in_the_cave_are_taken_where_they_stand() {
    let (mut arena, _) = visited(Arena::open());
    // A cave six voxels high under a roof of one, the arena's floor.
    fill(&mut arena, [-4, -7, -4], [4, -7, 4], block("stone"));
    fill(&mut arena, [-4, -6, -4], [4, -1, 4], AIR);
    let on_top = arena.add_mob(HUNTER, 0.0, 0.0);
    let inside = arena.add_mob(HUNTER, 0.0, 0.0);
    raise(&mut arena, inside, -7);
    let places = [on_top, inside].map(|mob| state(&arena, mob).position);
    arena.step_tick();
    assert_eq!([on_top, inside].map(|mob| tier_of(&arena, mob)), [Tier::Full; 2]);
    assert_eq!([on_top, inside].map(|mob| state(&arena, mob).position), places);
}

#[test]
fn a_top_that_is_opaque_and_not_solid_bears_nobody_and_shuts_nobody_in() {
    let (mut arena, _) = visited(Arena::open_with(|options| {
        options.blocks.blocks[usize::from(block("mist"))].opaque = 1;
    }));
    fill(&mut arena, [-3, 1, -3], [3, 4, 3], block("mist"));
    let inside = arena.add_mob(HUNTER, 0.0, 0.0);
    let on_top = arena.add_mob(HUNTER, 0.5, 0.0);
    raise(&mut arena, on_top, 4);
    let floor = state(&arena, inside).position.voxel()[1];
    arena.step_tick();
    assert_eq!(tier_of(&arena, inside), Tier::Full, "in it, on the solid ground under it");
    assert_eq!(tier_of(&arena, on_top), Tier::Falling(Allowance::Turn), "on it, borne by nothing");
    assert!(!state(&arena, on_top).grounded);
    assert_eq!(counted(&arena), (1, 1));
    for _ in 0..LANDS_WITHIN {
        arena.step_tick();
        if tier_of(&arena, on_top) == Tier::Full {
            break;
        }
    }
    assert_eq!(tier_of(&arena, on_top), Tier::Full);
    assert_eq!(state(&arena, on_top).position.voxel()[1], floor, "on the ground below the top");
}

#[test]
fn a_mob_in_a_gap_too_low_is_asked_again_and_taken_once_the_gap_is_dug_higher() {
    let (mut arena, _) = visited(Arena::open());
    // Two voxels of air, under the hunter's height; its feet and legs are clear.
    fill(&mut arena, [-2, 3, -2], [2, 4, 2], block("stone"));
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    let before = set_rising(&mut arena, mob);
    let mut asked = Vec::new();
    for tick in 0..3 * ASK_AGAIN_TICKS {
        let held_back = counted(&arena).1;
        arena.step_tick();
        if counted(&arena).1 != held_back {
            asked.push(tick);
        }
        assert_eq!(state(&arena, mob), before, "it stands, unstepped");
    }
    assert_eq!(asked, [0, ASK_AGAIN_TICKS, 2 * ASK_AGAIN_TICKS]);
    assert_eq!(counted(&arena).0, 0);

    fill(&mut arena, [-2, 3, -2], [2, 4, 2], AIR);
    let mut ticks = 0;
    while tier_of(&arena, mob) != Tier::Full {
        arena.step_tick();
        ticks += 1;
        assert!(ticks <= ASK_AGAIN_TICKS, "the failure was not final");
    }
}

/// Stands `count` hunters in rows of sixteen, a metre apart, about the arena's centre.
fn a_crowd(arena: &mut Arena, count: u16) -> Vec<ActorHandle> {
    (0..count).map(|n| arena.add_mob(HUNTER, f32::from(n % 16) - 7.5, f32::from(n / 16) - 3.5)).collect()
}

#[test]
fn a_crowd_due_at_once_is_checked_within_a_round_and_the_tick_s_reads() {
    const MOBS: u16 = 128;
    let (mut arena, _) = visited(crowded(u32::from(MOBS)));
    let mobs = a_crowd(&mut arena, MOBS);
    let mut ticks = 0;
    let mut most_in_a_tick = 0;
    while mobs.iter().any(|&mob| tier_of(&arena, mob) != Tier::Full) {
        let mut waiting = Vec::new();
        for &mob in &mobs {
            if tier_of(&arena, mob) != Tier::Full {
                waiting.push((mob, set_rising(&mut arena, mob)));
            }
        }
        let before = arena.stats();
        arena.step_tick();
        ticks += 1;
        let after = arena.stats();
        let taken = waiting.iter().filter(|&&(mob, _)| tier_of(&arena, mob) == Tier::Full).count() as u64;
        most_in_a_tick = most_in_a_tick.max(after.reduced_reads - before.reduced_reads);
        assert_eq!(after.mob_promotions - before.mob_promotions, taken);
        for (mob, stood) in waiting {
            let stepped = state(&arena, mob) != stood;
            assert_eq!(stepped, tier_of(&arena, mob) == Tier::Full, "stepped by whose it is, on tick {ticks}");
        }
        assert!(ticks <= 16, "a round of {MOBS}");
    }
    let stats = arena.stats();
    println!(
        "{MOBS} due at once: {ticks} ticks, {} reads, {most_in_a_tick} most in a tick, longest wait {} ticks",
        stats.reduced_reads, stats.mob_check_wait_longest_ticks
    );
    assert!(most_in_a_tick <= u64::from(TICK_READS));
    assert!(ticks > 1);
    assert_eq!(stats.mob_check_wait_longest_ticks, ticks - 1);
}

#[test]
fn mobs_that_never_fit_hold_up_none_that_does() {
    const MOBS: u16 = 48;
    let (mut arena, _) = visited(crowded(u32::from(MOBS)));
    // Two metres apart, so that a block in one body is in no other. Every third, from the lowest id, has one.
    let mobs: Vec<(ActorHandle, bool)> = (0..MOBS)
        .map(|n| {
            let [dx, dz] = [f32::from(n % 8) * 2.0 - 7.0, f32::from(n / 8) * 2.0 - 5.0];
            let mob = arena.add_mob(HUNTER, dx, dz);
            let blocked = n % 3 == 0;
            if blocked {
                let [x, y, z] = state(&arena, mob).position.voxel();
                let at = [x - arena.centre.0, y - arena.floor_y + 1, z - arena.centre.1];
                fill(&mut arena, at, at, block("stone"));
            }
            (mob, blocked)
        })
        .collect();
    let mut ticks = 0;
    while mobs.iter().any(|&(mob, blocked)| !blocked && tier_of(&arena, mob) != Tier::Full) {
        arena.step_tick();
        ticks += 1;
        assert!(ticks <= 6, "each that fits is taken within a round");
    }
    for _ in 0..4 * ASK_AGAIN_TICKS {
        arena.step_tick();
    }
    for &(mob, blocked) in &mobs {
        assert_eq!(tier_of(&arena, mob) != Tier::Full, blocked);
    }
    let blocked = mobs.iter().filter(|&&(_, blocked)| blocked).count() as u64;
    let (moved, held_back) = counted(&arena);
    assert_eq!(moved, u64::from(MOBS) - blocked);
    assert!(held_back >= 3 * blocked, "and those that do not are asked again: {held_back}");
}

#[test]
fn falls_and_checks_share_a_round_and_neither_starves_the_other() {
    const MOBS: u16 = 96;
    let (mut arena, _) = visited(crowded(u32::from(MOBS)));
    // Every other one falls, from high enough to be in the air for the round or two the checks take.
    let mobs: Vec<ActorHandle> = (0..MOBS)
        .map(|n| {
            let [dx, dz] = [f32::from(n % 16) - 7.5, f32::from(n / 16) - 2.5];
            if n % 2 == 0 {
                return arena.add_mob(HUNTER, dx, dz);
            }
            let faller = in_the_air(&mut arena, HUNTER, [dx, 3.5, dz], [0.0, 6.0, 0.0]);
            arena.sim.mobs.get_mut(faller).expect("mob").tier = Tier::Falling(Allowance::Turn);
            faller
        })
        .collect();
    let mut stayed = vec![0_u32; mobs.len()];
    let (mut longest_faller, mut ticks) = (0, 0);
    while mobs.iter().any(|&mob| tier_of(&arena, mob) != Tier::Full) {
        let before: Vec<(Tier, ActorState)> =
            mobs.iter().map(|&mob| (tier_of(&arena, mob), state(&arena, mob))).collect();
        let counts = arena.stats();
        arena.step_tick();
        ticks += 1;
        for (n, &mob) in mobs.iter().enumerate() {
            if matches!(before[n].0, Tier::Falling(_)) {
                stayed[n] = if state(&arena, mob) == before[n].1 { stayed[n] + 1 } else { 0 };
                longest_faller = longest_faller.max(stayed[n]);
            }
        }
        let after = arena.stats();
        if ticks == 1 {
            assert!(after.mob_falls > counts.mob_falls && after.mob_promotions > counts.mob_promotions);
        }
        assert!(ticks < LANDS_WITHIN, "all are the full tier's in the end");
    }
    let stats = arena.stats();
    println!(
        "{} fallers beside {} candidates: {ticks} ticks, a faller stayed {longest_faller} in a row at most, a check \
         waited {}",
        MOBS / 2,
        MOBS / 2,
        stats.mob_check_wait_longest_ticks
    );
    assert!(longest_faller <= 10, "{longest_faller}");
    assert!(stats.mob_check_wait_longest_ticks <= 16, "{}", stats.mob_check_wait_longest_ticks);
    assert!(stats.reduced_reads_most <= u64::from(TICK_READS));
}

#[test]
fn no_mob_is_promoted_before_every_chunk_of_its_box_is_held() {
    let mut arena = Arena::open();
    let _player = arena.add_player(0, -7.0, -7.0);
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    let before = set_rising(&mut arena, mob);
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    let (mut unready, mut partly_held) = (0, 0);
    loop {
        arena.step_tick();
        let (low, high) = arena.sim.step_boxes[usize::from(kind)].expect("a kind").chunks(&before.position);
        if arena.sim.not_stepped(kind, &before.position).is_none() {
            break;
        }
        assert_eq!(arena.sim.not_stepped(kind, &before.position), Some(NotStepped::Waiting));
        partly_held += u32::from(arena.sim.residency.chunk(low).is_some() || arena.sim.residency.chunk(high).is_some());
        unready += 1;
        assert_eq!(counted(&arena), (0, 0), "no check against held ground on tick {unready}");
        assert_eq!(state(&arena, mob), before);
        assert!(unready < 128, "its ground never came");
    }
    assert!(unready > 0 && partly_held > 0, "waited {unready} ticks, {partly_held} with a part held");
    assert_eq!(counted(&arena), (1, 0));
    assert_eq!(arena.stats().mob_check_wait_longest_ticks, 0, "due from when its box was ready");
}

#[test]
fn a_restored_mob_whose_support_is_gone_falls_before_the_full_tier_has_it() {
    let (mut arena, _) = visited(Arena::open());
    // The floor dug out two voxels deep, down to stone, where a mob was saved standing.
    let saved = arena.standing_at(0.0, 0.0);
    fill(&mut arena, [-2, -1, -2], [2, 0, 2], AIR);
    fill(&mut arena, [-2, -2, -2], [2, -2, 2], block("stone"));
    let kind = test_shared().actors().kind_number(HUNTER).expect("a test kind");
    let mob = arena.sim.register_mob(&arena.shared, kind, |_, _| Ok(saved)).expect("room");
    arena.step_tick();
    assert_eq!(tier_of(&arena, mob), Tier::Falling(Allowance::Turn));
    assert_eq!(counted(&arena), (0, 1));
    assert_eq!(state(&arena, mob), ActorState { grounded: false, ..saved }, "not stepped by the full tier");
    let mut fell = 0;
    while tier_of(&arena, mob) != Tier::Full {
        arena.step_tick();
        fell += 1;
        assert!(fell < LANDS_WITHIN);
    }
    assert!(fell > 1);
    assert_eq!(state(&arena, mob).position.voxel()[1], saved.position.voxel()[1] - 2, "on the stone below");
}

#[test]
fn a_mob_the_full_tier_gave_up_is_checked_again_before_it_is_taken_back() {
    let (mut arena, player) = visited(Arena::open());
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    arena.step_tick();
    let near = state(&arena, player);
    arena.sim.actors.get_mut(player).expect("player").state = arena.standing_at(400.0, 0.0);
    arena.settle();
    assert!(matches!(tier_of(&arena, mob), Tier::Standing { .. }), "given up as it stands");
    // An edit under it is checked where it stands, with nobody near.
    fill(&mut arena, [-2, -1, -2], [2, 0, 2], AIR);
    fill(&mut arena, [-2, -3, -2], [2, -3, 2], block("stone"));
    arena.step_tick();
    assert_eq!(tier_of(&arena, mob), Tier::Falling(Allowance::Turn), "nothing bears it");
    let falls = state(&arena, mob);
    arena.sim.actors.get_mut(player).expect("player").state = near;
    let mut ticks = 0;
    while tier_of(&arena, mob) != Tier::Full {
        arena.step_tick();
        ticks += 1;
        assert!(ticks < 128);
    }
    assert!(state(&arena, mob).position.voxel()[1] < falls.position.voxel()[1], "it fell before it was taken back");
}

/// The ticks a mob that was just taken back is stepped on for, long enough to fall a long way.
const HELD_TICKS: u64 = 30;
/// The farthest a mob that stays put is found from its place.
const OFF_METRES: f32 = 1.0e-4;

/// An arena whose hunters climb and are near-blind, so that nothing steers them.
fn unseen_climbers() -> (Arena, ActorHandle) {
    visited(Arena::open_with(|options| {
        let mut actors = test_shared().actors().clone();
        let kind = actors.kinds.get_mut(HUNTER).expect("a test kind");
        kind.habitus.climbing = MorkClimbing { speed: 1.5, climb_speed: 2.0, acceleration: 20.0, reach: 0.5, able: 1 };
        kind.sight = Some(SightContent { range_m: 0.5, field_of_view_deg: 1.0 });
        options.habitus_table = actors.habitus_table();
        options.sight_table = actors.sight_table();
    }))
}

/// A ladder on the near face of a wall, its column at the arena's centre.
fn lay_ladder(arena: &mut Arena) -> MorkBlockId {
    let ladder = test_shared().blocks().facing_id("mork.test:ladder", 0).expect("the test pack has a ladder");
    fill(arena, [-1, 1, 1], [1, 8, 1], block("stone"));
    fill(arena, [0, 1, 0], [0, 8, 0], ladder);
    ladder
}

/// A mob three voxels up `ladder`, where the step's pull leaves one that holds it, in the `Climb` mode. One that
/// holds no ladder is told only that it climbs.
fn climber(arena: &mut Arena, ladder: MorkBlockId, holds: bool) -> ActorHandle {
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    raise(arena, mob, 3);
    let facing = arena.shared.options.blocks.ladder(ladder).expect("a ladder");
    let (centre, table) = (arena.centre, &arena.shared.options.habitus_table);
    let actor = arena.sim.actors.get_mut(mob).expect("mob");
    let radius = table.of(actor.kind).expect("habitus").radius;
    let state = &mut actor.state;
    let [x, _, z] = state.position.voxel();
    // The middle of the run across, and the body's face at the wall's.
    let along = |offset: f32| offset.rem_euclid(VOXEL_METRES);
    let by = [
        voxels(centre.0 - x) + VOXEL_METRES / 2.0 - along(state.position.offset[0]),
        0.0,
        voxels(centre.1 - z) + VOXEL_METRES - radius - along(state.position.offset[2]),
    ];
    state.position = state.position.moved(by).expect("in the world");
    (state.mode, state.grounded, state.velocity) = (MorkMovementMode::Climb, false, [0.0; 3]);
    state.ladder = holds.then_some(facing);
    mob
}

/// Claims that `mob` is at `place`, to what a step's arithmetic leaves of it.
fn assert_at(arena: &Arena, mob: ActorHandle, place: MorkPosition, when: &str) {
    let now = state(arena, mob).position;
    let off = (0..3).map(|axis| (now.offset[axis] - place.offset[axis]).abs()).fold(0.0, f32::max);
    assert!(now.chunk == place.chunk && off < OFF_METRES, "{when}: at {now:?}, not {place:?}");
}

/// Steps on and claims that `mob` stays where it is, the full tier's.
fn assert_stays(arena: &mut Arena, mob: ActorHandle) {
    let place = state(arena, mob).position;
    for tick in 0..HELD_TICKS {
        arena.step_tick();
        assert_eq!(tier_of(arena, mob), Tier::Full, "tick {tick}");
        assert_at(arena, mob, place, &format!("tick {tick}"));
    }
}

/// Steps on until the full tier has `mob`, which it is to have got by a fall.
fn assert_falls(arena: &mut Arena, mob: ActorHandle) {
    let from = state(arena, mob).position.voxel()[1];
    arena.step_tick();
    assert!(matches!(tier_of(arena, mob), Tier::Falling(_)), "{:?}", tier_of(arena, mob));
    for _ in 0..LANDS_WITHIN {
        arena.step_tick();
        if tier_of(arena, mob) == Tier::Full {
            break;
        }
    }
    assert_eq!(tier_of(arena, mob), Tier::Full);
    assert!(state(arena, mob).position.voxel()[1] < from);
}

#[test]
fn a_climber_is_borne_by_the_ladder_it_holds() {
    let (mut arena, _) = unseen_climbers();
    let ladder = lay_ladder(&mut arena);
    let held = climber(&mut arena, ladder, true);
    arena.step_tick();
    assert_eq!(tier_of(&arena, held), Tier::Full);
    assert_eq!(state(&arena, held).mode, MorkMovementMode::Climb);
    assert_stays(&mut arena, held);
}

#[test]
fn a_mob_told_to_climb_that_holds_no_ladder_is_not_borne_by_one_beside_it() {
    let (mut arena, _) = unseen_climbers();
    let ladder = lay_ladder(&mut arena);
    let adrift = climber(&mut arena, ladder, false);
    assert_falls(&mut arena, adrift);
}

#[test]
fn a_climber_whose_ladder_is_gone_when_it_is_taken_back_falls() {
    let other_way = test_shared().blocks().facing_id("mork.test:ladder", 1).expect("the test pack has a ladder");
    // Dug out, and dug out with one hung there that faces another way, which the body does not hold.
    for left in [AIR, other_way] {
        let (mut arena, player) = unseen_climbers();
        let ladder = lay_ladder(&mut arena);
        let mob = climber(&mut arena, ladder, true);
        arena.step_tick();
        assert_eq!(tier_of(&arena, mob), Tier::Full);
        let near = state(&arena, player);
        arena.sim.actors.get_mut(player).expect("player").state = arena.standing_at(400.0, 0.0);
        arena.settle();
        assert!(matches!(tier_of(&arena, mob), Tier::Standing { .. }));
        fill(&mut arena, [0, 1, 0], [0, 8, 0], left);
        arena.sim.actors.get_mut(player).expect("player").state = near;
        for tick in 0.. {
            if !matches!(tier_of(&arena, mob), Tier::Standing { .. }) {
                break;
            }
            assert!(tick < 128, "its ground never came");
            arena.step_tick();
        }
        assert!(matches!(tier_of(&arena, mob), Tier::Falling(_)), "left {left:?}: {:?}", tier_of(&arena, mob));
    }
}

#[test]
fn a_walker_on_the_edge_of_a_block_or_on_a_step_stays_where_it_is_taken_back() {
    let (mut arena, _) = unseen_climbers();
    // A pit with one block left level with the floor, and a step up from the floor.
    fill(&mut arena, [-3, -3, -3], [3, 0, 3], AIR);
    fill(&mut arena, [-3, -4, -3], [3, -4, 3], block("stone"));
    fill(&mut arena, [0, 0, 0], [0, 0, 0], block("stone"));
    fill(&mut arena, [8, 1, 0], [8, 1, 0], block("stone"));
    let radius = test_radius(&arena);
    // Each overlaps its block by a tenth of a voxel, past the block's face.
    let past = radius - VOXEL_METRES / 10.0;
    let on_edge = stand_on(&mut arena, [0, 0], [VOXEL_METRES + past, VOXEL_METRES / 2.0], 0);
    let on_step = stand_on(&mut arena, [8, 0], [-past, VOXEL_METRES / 2.0], 1);
    let places = [on_edge, on_step].map(|mob| state(&arena, mob).position);
    arena.step_tick();
    assert_eq!([on_edge, on_step].map(|mob| tier_of(&arena, mob)), [Tier::Full; 2]);
    for (mob, place) in [on_edge, on_step].into_iter().zip(places) {
        assert_at(&arena, mob, place, "the tick it passed");
        assert_stays(&mut arena, mob);
    }
}

fn test_radius(arena: &Arena) -> f32 {
    let kind = test_shared().actors().kind_number(HUNTER).expect("a test kind");
    arena.shared.options.habitus_table.of(kind).expect("habitus").radius
}

/// A mob with its feet `up` voxels above where it would stand on the floor, `within` metres in x and z from the low
/// corner of the voxel column `column`, counted from the centre's.
fn stand_on(arena: &mut Arena, column: [i32; 2], within: [f32; 2], up: i32) -> ActorHandle {
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    raise(arena, mob, up);
    let centre = arena.centre;
    let state = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
    let [x, _, z] = state.position.voxel();
    let along = |offset: f32| offset.rem_euclid(VOXEL_METRES);
    let by = [
        voxels(centre.0 + column[0] - x) + within[0] - along(state.position.offset[0]),
        0.0,
        voxels(centre.1 + column[1] - z) + within[1] - along(state.position.offset[2]),
    ];
    state.position = state.position.moved(by).expect("in the world");
    mob
}

#[test]
fn a_check_over_its_reads_gets_the_tick_to_itself() {
    // A body four metres wide is checked in more reads than a turn's, and one as high too in more than a tick's.
    for (height, over_held) in [(1.5, false), (4.0, true)] {
        let (mut arena, _) = visited(Arena::open_with(|options| {
            customize_kinds(
                options,
                [(WIDE, move |kind: &mut mork_core::content::KindContent| {
                    (kind.habitus.radius, kind.habitus.height, kind.habitus.eye_height) = (2.0, height, 1.0);
                })],
            );
        }));
        let small = arena.add_mob(HUNTER, 6.0, 6.0);
        let wide = arena.add_mob(WIDE, 0.0, 0.0);
        let after_wide = arena.add_mob(HUNTER, -6.0, 6.0);
        assert!(small.id < wide.id && wide.id < after_wide.id);
        arena.step_tick();
        assert_eq!(tier_of(&arena, small), Tier::Full);
        let ask_at = arena.sim.ran - 1;
        assert_eq!(tier_of(&arena, wide), Tier::Standing { ask_at, allowance: Allowance::Alone });
        let mut ticks = 1;
        while [wide, after_wide].iter().any(|&mob| tier_of(&arena, mob) != Tier::Full) {
            let others = counted(&arena).0;
            let wide_stood = tier_of(&arena, wide) != Tier::Full;
            arena.step_tick();
            ticks += 1;
            if wide_stood && tier_of(&arena, wide) == Tier::Full {
                assert_eq!(counted(&arena).0, others + 1, "alone in its tick");
            }
            assert!(ticks <= 6, "height {height}");
        }
        let stats = arena.stats();
        assert!(stats.reduced_reads_most <= u64::from(TICK_READS));
        assert!(stats.reduced_reads > u64::from(SERVE_READS));
        assert_eq!(stats.reduced_held_reads > u64::from(TICK_READS), over_held, "{}", stats.reduced_held_reads);
    }
}

#[test]
fn the_report_gives_the_promotions_moved_and_held_back_and_the_longest_wait() {
    const MOBS: u16 = 32;
    let (mut arena, _) = visited(crowded(u32::from(MOBS)));
    a_crowd(&mut arena, MOBS);
    fill(&mut arena, [-16, 3, -16], [-9, 4, 16], block("stone"));
    for _ in 0..8 {
        arena.step_tick();
    }
    let stats = arena.stats();
    let (moved, held_back) = counted(&arena);
    assert!(moved > 0 && held_back > 0 && stats.mob_check_wait_longest_ticks > 0);
    let line = format!(
        "promotions: {moved} moved, {held_back} held back, longest wait {} ticks",
        stats.mob_check_wait_longest_ticks
    );
    assert!(stats.to_string().contains(&line), "{line:?} in {stats}");
}

#[test]
fn ticks_of_checks_allocate_nothing() {
    const MOBS: u16 = 32;
    let (mut arena, _) = visited(crowded(u32::from(MOBS)));
    a_crowd(&mut arena, MOBS);
    fill(&mut arena, [-16, 3, -16], [-9, 4, 16], block("stone"));
    let before = mork_test_support::thread_allocations();
    for tick in arena.tick + 1..=arena.tick + 4 * ASK_AGAIN_TICKS {
        arena.sim.run_tick(&arena.shared, tick);
    }
    assert_eq!(mork_test_support::thread_allocations() - before, 0, "the sim allocated");
    let (moved, held_back) = counted(&arena);
    assert!(moved > 0 && held_back > u64::from(MOBS) / 4, "{moved} {held_back}");
}
