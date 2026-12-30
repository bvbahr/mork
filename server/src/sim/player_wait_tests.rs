//! What a player's step waits for on the new ground: the chunks its step may read, which its client waits for too,
//! and at a tick that builds the chunks around it.

use mork_core::actors::position::MorkPosition;
use mork_core::build::{Build, Look};
use mork_core::movement::MoveInput;
use mork_core::net::MorkLinkStats;
use mork_core::net::server::Input;
use mork_core::world::map::square_of;
use mork_core::world::{ChunkPos, VoxelPos};

use super::plants_removal_tests::run_tick_sync;
use super::plants_tests::{flat_depth, install_faceted_field, new_ground_options, new_ground_shared};
use super::tests::Arena;
use crate::block::Block;

/// The voxels up to which the floor is solid.
const FLOOR: i32 = 8;

/// A player alone on a flat floor, `x` and `z` metres into the chunk at the world's origin, the chunks around held.
/// No tick is run after they are laid, so that nothing loads what a test takes away.
fn alone(x: f32, z: f32) -> Arena {
    let options = new_ground_options(4, 32, false, 1);
    let mut arena = Arena::on(&options, Block::allocate(&options, &[], &[]));
    (arena.centre, arena.floor_y) = ((8, 8), FLOOR);
    let player = arena.add_player(0, 0.0, 0.0);
    arena.sim.actors.get_mut(player).expect("the player").state.position =
        MorkPosition { chunk: [0; 3], offset: [x, 4.001, z] };
    let state = arena.sim.actors.get(player).expect("the player").state;
    // A build edits where the square is made, which the sim hands out as it ticks.
    while !arena.sim.store.square_there(square_of(ChunkPos::new(0, 0, 0))) {
        arena.tick += 1;
        run_tick_sync(&mut arena);
    }
    arena.sim.actors.get_mut(player).expect("the player").state = state;
    for chunk in ring() {
        lay(&mut arena, chunk);
    }
    arena
}

/// The chunks around the origin's, itself among them.
fn ring() -> impl Iterator<Item = ChunkPos> {
    (-1..=1).flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| ChunkPos::new(x, y, z))))
}

fn lay(arena: &mut Arena, chunk: ChunkPos) {
    let stone = new_ground_shared().0.blocks().id("mork.natural-world:stone").expect("stone");
    let range = |at: i32| at..=at;
    let chunks = [range(chunk.x), range(chunk.y), range(chunk.z)];
    install_faceted_field(arena, &chunks, flat_depth(FLOOR), |_, _, _| stone);
}

/// The ticks the players stood still so far.
fn stalled(arena: &Arena) -> u64 {
    arena.shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).steps_stalled
}

/// Whether the player at seat 0 waits at its next step, taken without a tick's loads.
fn waits(arena: &mut Arena) -> bool {
    let before = stalled(arena);
    arena.tick += 1;
    let tick = arena.tick;
    arena.sim.step_player(0, &arena.shared, tick);
    stalled(arena) > before
}

#[test]
fn a_player_steps_beside_a_missing_chunk_its_step_does_not_read_and_waits_for_one_it_reads() {
    // Near the east face of its chunk and in the middle along z: its step reads into the next chunk east.
    let mut arena = alone(7.5, 4.0);
    assert!(!waits(&mut arena), "with all around held");
    let player = arena.sim.clients[0].actor.expect("the player");
    let state = arena.sim.actors.get(player).expect("the player").state;
    let reach = arena.sim.facet_reaches[usize::from(arena.shared.options.habitus_table.player_kind())];
    let (low, high) = reach.expect("a player's reach").step_chunks(&state.position).expect("in the world");
    let (mut read, mut unread) = (0, 0);
    for chunk in ring() {
        arena.sim.residency.drop_test_chunk(chunk);
        let inside = (low.x..=high.x).contains(&chunk.x)
            && (low.y..=high.y).contains(&chunk.y)
            && (low.z..=high.z).contains(&chunk.z);
        assert_eq!(waits(&mut arena), inside, "without {chunk:?}, of a step that reads {low:?} to {high:?}");
        arena.sim.actors.get_mut(player).expect("the player").state = state;
        *(if inside { &mut read } else { &mut unread }) += 1;
        lay(&mut arena, chunk);
    }
    assert!(read > 1 && unread > 1, "{read} read and {unread} not");
    assert!(low.x == 0 && high.x == 1, "the chunk east is read and the one west is not: {low:?} to {high:?}");
}

#[test]
fn a_build_due_where_a_chunk_around_is_missing_waits_and_is_not_denied() {
    // Far enough into its chunk that no step from here reads the chunk to the west, breaking a floor voxel at that
    // face, which changes the ground of both.
    let mut arena = alone(5.05, 4.25);
    let at = VoxelPos::new(0, FLOOR - 1, 8);
    let west = ChunkPos::new(-1, 0, 0);
    let player = arena.sim.clients[0].actor.expect("the player");
    let position = arena.sim.actors.get(player).expect("the player").state.position;
    let habitus = arena.shared.options.habitus_table.player();
    let eye = position.moved([0.0, habitus.eye_height, 0.0]).expect("in the world");
    let top = MorkPosition::of_voxel_centre([at.x, at.y, at.z]).moved([0.2, 0.25, 0.0]).expect("in the world");
    let build = Build::Break { at, look: Look::along(eye.to(&top)).expect("a direction") };
    arena.sim.residency.drop_test_chunk(west);
    assert!(!waits(&mut arena), "a step that does not build");

    let tick = arena.tick + 1;
    let input =
        Input { seq: 1, placement: 0, tick, input: MoveInput::default(), hand: None, build: Some(build), mode: None };
    arena.sim.clients[0].pilot.receive(input, tick, 4);
    assert!(waits(&mut arena), "a tick that builds waits for the chunks around");
    let stats = arena.shared.stats.snapshot(MorkLinkStats::default(), Vec::new());
    assert_eq!((stats.builds_stalled, stats.breaks_applied, stats.builds_denied.iter().sum::<u64>()), (1, 0, 0));

    // The same build lands once the chunk is there.
    lay(&mut arena, west);
    let tick = arena.tick + 1;
    arena.sim.clients[0].pilot.receive(Input { seq: 2, tick, ..input }, tick, 4);
    assert!(!waits(&mut arena));
    let stats = arena.shared.stats.snapshot(MorkLinkStats::default(), Vec::new());
    assert_eq!((stats.breaks_applied, stats.builds_denied.iter().sum::<u64>()), (1, 0));
}
