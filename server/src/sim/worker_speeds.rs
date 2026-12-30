//! New ground's sim reads its squares from the table and from nowhere else, so how fast squares and chunks are
//! made is not in the world: the same run with a prompt squares' thread and generation worker and with slow ones.

use mork_core::actors::position::MorkPosition;
use mork_core::movement::ActorState;
use mork_core::net::MorkLinkStats;
use mork_core::world::coords::SHIFT;

use super::tests::Arena;
use super::*;
use crate::actors::ActorHandle;
use crate::block::Block;
use crate::handover::Building;
use crate::mobs::Target;
use crate::sim::plants_tests::{new_ground_options, new_ground_shared, spawn_mob_at};

/// A square's side in voxels.
const SIDE: i32 = 2048;

/// Runs `run` with what ticks `sim` once, squares and chunks made as `building` says.
pub(super) fn ticking<R>(
    shared: &Shared,
    sim: &mut Sim,
    building: Building,
    run: impl FnOnce(&mut Sim, &mut dyn FnMut(&mut Sim)) -> R,
) -> R {
    let map = shared.options.map.as_ref().expect("new ground has a map");
    let (worldgen, seed) = (&shared.options.worldgen, shared.options.content.world.terrain_seed);
    let squares = shared.square_table.as_ref().expect("new ground");
    let mut tick = sim.ran;
    shared.loads.with_builder(building, worldgen, seed, &shared.options.blocks, |on_load| {
        squares.with_builder(building, map, seed, |after_tick| {
            run(sim, &mut |sim: &mut Sim| {
                tick += 1;
                sim.run_tick(shared, tick);
                for lane in &shared.lanes {
                    while lane.outbox.pop().is_some() {}
                }
                while let Some(job) = shared.jobs.take() {
                    let Job::Load { slot } = job else {
                        unreachable!("no client wants a chunk");
                    };
                    on_load(slot as usize);
                }
                after_tick();
            })
        })
    })
}

/// A zombie in the air over the voxel (`x`, `z`), far above any land.
fn over(arena: &mut Arena, x: i32, z: i32) -> ActorHandle {
    let zombie = new_ground_shared().0.actors().kind_number("mork.bestiary:zombie_1").expect("a zombie");
    let position = MorkPosition { chunk: [x >> SHIFT, 12, z >> SHIFT], offset: [0.0; 3] };
    spawn_mob_at(arena, zombie, ActorState { position, ..ActorState::default() })
}

/// A mob after a tick.
type After = (ActorState, Tier);

fn after(sim: &mut Sim, mob: ActorHandle) -> After {
    let state = sim.actors.get(mob).expect("live").state;
    (state, sim.mobs.get(mob).expect("a mob").tier)
}

fn arena() -> Arena {
    let options = new_ground_options(8, 16, true, 10);
    Arena::on(&options, Block::allocate(&options, &[], &[]))
}

/// A zombie falls where four squares meet, none of them there as it begins: what each tick left of it.
fn a_fall_where_four_squares_meet(building: Building) -> (Vec<After>, u64) {
    let mut arena = arena();
    let mob = over(&mut arena, 3 * SIDE, 10 * SIDE);
    let Arena { shared, mut sim, .. } = arena;
    let ticks = ticking(&shared, &mut sim, building, |sim, step| {
        (0..300)
            .map(|_| {
                step(sim);
                after(sim, mob)
            })
            .collect()
    });
    (ticks, shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).mob_square_misses)
}

#[test]
fn a_fall_where_four_squares_meet_is_the_same_however_fast_they_are_made() {
    let (prompt, missed) = a_fall_where_four_squares_meet(Building::Promptly);
    let (slow, _) = a_fall_where_four_squares_meet(Building::Behind);
    assert!(missed > 0, "it hung for its squares");
    let (last, _) = prompt.last().expect("ticks");
    assert!(last.grounded, "and came down: {last:?}");
    assert_eq!(prompt, slow);
}

/// A zombie 100 m from a player and one 3 km from everyone, both past the sim's reach, fall in and then hunt:
/// what each tick left of the two.
fn turns_near_a_player_and_away(building: Building) -> Vec<[After; 2]> {
    let mut arena = arena();
    let spawn = arena.shared.options.content.players.spawn_x;
    let player_kind = arena.shared.options.habitus_table.player_kind();
    let position = MorkPosition { chunk: [spawn >> SHIFT, 8, 0], offset: [0.0; 3] };
    let state = ActorState { position, grounded: true, ..ActorState::default() };
    let player = arena.sim.actors.spawn(Actor::new(player_kind, state)).expect("room");
    (arena.sim.clients[0].seat, arena.sim.clients[0].actor) = (Seat::Occupied, Some(player));
    let near = over(&mut arena, spawn + 200, 0);
    let away = over(&mut arena, spawn + 3 * SIDE + 100, 100);
    let Arena { shared, mut sim, .. } = arena;
    ticking(&shared, &mut sim, building, |sim, step| {
        (0..400)
            .map(|_| {
                for mob in [near, away] {
                    let at = sim.actors.get(mob).expect("live").state.position;
                    let last_seen = at.moved([10.0, 0.0, 3.0]).expect("in the world");
                    let (walker, _) = sim.mobs.with_way(mob).expect("a mob");
                    let hunt = walker.hunt.as_mut().expect("a zombie hunts");
                    hunt.target = Some(Target { handle: mob, last_seen, ticks_unseen: 0 });
                }
                step(sim);
                [near, away].map(|mob| after(sim, mob))
            })
            .collect()
    })
}

#[test]
fn a_far_mob_s_turns_are_the_same_however_fast_its_squares_are_made() {
    let prompt = turns_near_a_player_and_away(Building::Promptly);
    let slow = turns_near_a_player_and_away(Building::Behind);
    for (mob, name) in [(0, "near a player"), (1, "away from everyone")] {
        let landed = prompt.iter().position(|ticks| ticks[mob].0.grounded).expect("comes down");
        let walked = prompt[landed][mob].0.position.to(&prompt[399][mob].0.position);
        assert!(walked[0] > 3.0, "{name}: walked {walked:?}");
    }
    for (tick, (prompt, slow)) in prompt.iter().zip(&slow).enumerate() {
        assert_eq!(prompt, slow, "tick {}", tick + 1);
    }
}
