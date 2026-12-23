//! When a mob is stepped: every chunk of the box its step reads is within the sim's reach of a player, by
//! where the players are, and held. Every tick here is held to that both ways.

use mork_core::world::ChunkPos;
use mork_core::world::coords::CHUNK_EDGE_METRES;

use super::tests::*;
use super::*;
use crate::block::test_block as block;
use crate::mobs::NotStepped;

/// Ticks a player is given to bring a mob's ground in.
const WAKE_TICKS: u64 = 128;

/// An arena with a player at its centre, whose ground is in, and a hunter `dx` metres off along x, on a patch
/// of floor of its own with air above it.
fn with_a_hunter_at(dx: f32) -> (Arena, ActorHandle, ActorHandle) {
    let mut arena = Arena::open();
    let player = arena.add_player(0, 0.0, 0.0);
    arena.settle();
    let mob = arena.add_mob("mork.test:hunter", dx, 0.0);
    let at = arena.sim.actors.get(mob).expect("mob").state.position.voxel();
    for across in -2..=2 {
        for along in -2..=2 {
            for up in -1..=8 {
                let id = if up < 0 { block("stone") } else { mork_core::world::block::AIR };
                let cell = VoxelPos::new(at[0] + across, arena.floor_y + 1 + up, at[2] + along);
                let _ = arena.sim.edit(cell, id, &arena.shared);
            }
        }
    }
    (arena, player, mob)
}

fn put(arena: &mut Arena, player: ActorHandle, dx: f32) {
    arena.sim.actors.get_mut(player).expect("player").state = arena.standing_at(dx, 0.0);
}

/// Every chunk of the box `mob`'s step reads from where it stands.
fn box_of(arena: &Arena, mob: ActorHandle) -> Vec<ChunkPos> {
    let actor = arena.sim.actors.get(mob).expect("mob");
    let read = arena.sim.step_boxes[usize::from(actor.kind)].expect("a kind");
    let (low, high) = read.chunks(&actor.state.position);
    let mut chunks = Vec::new();
    for x in low.x..=high.x {
        for y in low.y..=high.y {
            chunks.extend((low.z..=high.z).map(|z| ChunkPos { x, y, z }));
        }
    }
    chunks
}

fn within_reach(arena: &Arena, player: ActorHandle, chunk: ChunkPos) -> bool {
    let reach = arena.shared.options.content.world.sim_reach;
    let [across, up] = [reach.horizontal_m, reach.vertical_m].map(|m| m.div_ceil(CHUNK_EDGE_METRES).cast_signed());
    let [x, y, z] = arena.sim.actors.get(player).expect("player").state.position.chunk;
    (chunk.x - x).abs() <= across && (chunk.y - y).abs() <= up && (chunk.z - z).abs() <= across
}

/// Runs a tick and holds what it did to `mob` against where the players are and what is held: stepped, and so
/// moved, just when both take its box in, and left as it was, and counted for what it lacks, otherwise.
fn tick(arena: &mut Arena, players: &[ActorHandle], mob: ActorHandle) -> Option<NotStepped> {
    // Set rising, so that a step moves it: no counter moving does not show that it was stepped. Told it stands,
    // so that it is not one that falls while its box is not ready.
    // On the floor again, which a step of it left.
    let floor = arena.standing_at(0.0, 0.0).position.offset[1];
    let rising = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
    rising.position.offset[1] = floor;
    (rising.velocity, rising.grounded) = ([0.0, 1.0, 0.0], true);
    let chunks = box_of(arena, mob);
    let state = arena.sim.actors.get(mob).expect("mob").state;
    let before = arena.sim.mobs.get(mob).expect("mob").idle;
    arena.step_tick();
    let after = arena.sim.mobs.get(mob).expect("mob").idle;
    let wanted = chunks.iter().all(|&chunk| players.iter().any(|&player| within_reach(arena, player, chunk)));
    let held = chunks.iter().all(|&chunk| arena.sim.residency.chunk(chunk).is_some());
    let expected = if !wanted {
        Some(NotStepped::Unwanted)
    } else if !held {
        Some(NotStepped::Waiting)
    } else {
        None
    };
    let counted = (after.unwanted_ticks - before.unwanted_ticks, after.waited_ticks - before.waited_ticks);
    let told = match counted {
        (1, 0) => Some(NotStepped::Unwanted),
        (0, 1) => Some(NotStepped::Waiting),
        (0, 0) => None,
        _ => panic!("tick {}: counted {counted:?}", arena.tick),
    };
    assert_eq!(told, expected, "tick {}: box {chunks:?}", arena.tick);
    let now = arena.sim.actors.get(mob).expect("mob").state;
    if expected.is_some() {
        assert_eq!(now, state, "tick {}: it stands", arena.tick);
    } else {
        assert_ne!(now.position, state.position, "tick {}: counted as stepped, and no step moved it", arena.tick);
    }
    expected
}

#[test]
fn a_mob_a_player_runs_at_is_not_stepped_before_its_box_is_in() {
    let (mut arena, player, mob) = with_a_hunter_at(48.0);
    let mut seen = Vec::new();
    // Faster than any player runs, so that the box is wanted before its ground has come.
    for metres in 1_u8..=44 {
        put(&mut arena, player, f32::from(metres));
        let told = tick(&mut arena, &[player], mob);
        if seen.last() != Some(&told) {
            seen.push(told);
        }
    }
    assert_eq!(seen, [Some(NotStepped::Unwanted), Some(NotStepped::Waiting), None]);
}

#[test]
fn a_mob_a_player_joins_beside_waits_for_its_ground_and_then_steps() {
    let (mut arena, first, mob) = with_a_hunter_at(48.0);
    assert_eq!(tick(&mut arena, &[first], mob), Some(NotStepped::Unwanted));
    let joined = arena.add_player(1, 47.0, 0.0);
    let mut waited = 0;
    while tick(&mut arena, &[first, joined], mob).is_some() {
        waited += 1;
        assert!(waited < WAKE_TICKS, "its ground never came");
    }
    assert!(waited > 0, "no ground was held there before the join");
    let idle = arena.sim.mobs.get(mob).expect("mob").idle;
    assert_eq!((idle.waiting_ticks, idle.longest_wait_ticks), (0, idle.waited_ticks));
}

#[test]
fn two_players_from_opposite_sides_wake_a_mob_whose_box_neither_takes_in() {
    let (mut arena, first, mob) = with_a_hunter_at(48.0);
    // On the face between two chunks along x, so that its box lies in both.
    let at = arena.sim.actors.get(mob).expect("mob").state.position;
    let face = at.moved([-at.offset[0], 0.0, 0.0]).expect("in the world");
    arena.sim.actors.get_mut(mob).expect("mob").state.position = face;
    let chunks = box_of(&arena, mob);
    let (west, east) = (face.chunk[0] - 1, face.chunk[0]);
    assert!(chunks.iter().any(|c| c.x == west) && chunks.iter().any(|c| c.x == east));
    // Each two chunks' reach from one side's chunk and three from the other's.
    let second = arena.add_player(1, 0.0, 0.0);
    let beside = |arena: &mut Arena, player, chunk: i32| {
        let mut state = arena.standing_at(0.0, 0.0);
        state.position.chunk[0] = chunk;
        arena.sim.actors.get_mut(player).expect("player").state = state;
    };
    for (player, chunk) in [(first, west - 2), (second, east + 2)] {
        beside(&mut arena, player, chunk);
        assert!(!chunks.iter().all(|&c| within_reach(&arena, player, c)), "one side alone");
    }
    let mut waited = 0;
    loop {
        beside(&mut arena, first, west - 2);
        beside(&mut arena, second, east + 2);
        if tick(&mut arena, &[first, second], mob).is_none() {
            break;
        }
        waited += 1;
        assert!(waited < WAKE_TICKS, "the two together never woke it");
    }
    beside(&mut arena, second, east + 3);
    assert_eq!(tick(&mut arena, &[first, second], mob), Some(NotStepped::Unwanted), "one side gone");
}

#[test]
fn ground_an_earlier_visitor_left_held_wants_nothing_of_the_mob_on_it() {
    let (mut arena, player, mob) = with_a_hunter_at(48.0);
    put(&mut arena, player, 47.0);
    arena.settle();
    assert_eq!(tick(&mut arena, &[player], mob), None, "stepped while the visitor is there");
    put(&mut arena, player, 0.0);
    arena.settle();
    let held = box_of(&arena, mob).iter().all(|&chunk| arena.sim.residency.chunk(chunk).is_some());
    assert!(held, "the ground is left over");
    for _ in 0..8 {
        assert_eq!(tick(&mut arena, &[player], mob), Some(NotStepped::Unwanted));
    }
}
