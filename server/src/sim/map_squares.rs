//! The squares of the map in the sim (task/square-table, DESIGN.md point 5): eight who join far apart beside
//! mobs, some of whom leave again. Neither the table nor the world may follow from how fast squares and
//! chunks are made.

use std::collections::BTreeMap;

use mork_core::net::MorkLinkStats;
use mork_core::world::coords::SHIFT;
use mork_core::world::map::{Builder, List, Square, costliest};

use super::*;
use crate::block::{Block, test_options, test_shared, test_worldgen};
use crate::handover::Building;
use crate::stats::ServerStats;

const PLAYERS: usize = 8;
const MOBS: usize = 8;
const TICKS: u64 = 130;
/// The players join, two of them leave at once, and later others and some mobs.
const JOIN: u64 = 11;
const LEAVE_AT_ONCE: u64 = 14;
const LEAVE_LATER: u64 = 100;
/// The farthest a player's square may be behind the tick it was asked for: 32 squares of the eight at one
/// every second tick, and the last one's six ticks.
const WAIT: u64 = 70;
/// A square's side in voxels.
const SIDE: i32 = 2048;

/// What a tick left: the squares held, and every actor.
type Left = (Vec<crate::squares::Held>, Vec<ActorState>);

fn run(building: Building, built: &mut BTreeMap<Square, List>) -> (Vec<Left>, ServerStats) {
    let map = costliest::Content::PLAIN.map();
    let mut options = test_options(|content| {
        content.capacity.players = u32::try_from(PLAYERS).expect("small");
        content.capacity.actors = u32::try_from(PLAYERS + MOBS + 8).expect("small");
        content.world.chunk_loads_per_tick = 1;
    });
    options.map = Some(map);
    let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
    let (players, seed) = (&options.content.players, options.content.world.terrain_seed);
    let squares = shared.squares.as_ref().expect("the map has places");
    // Each at a corner of four squares of its own.
    let corner = |number: usize| (3 * i32::try_from(number).expect("few") - 12) * SIDE;
    let hunter = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
    let mobs: Vec<ActorHandle> = (0..MOBS)
        .map(|mob| sim.spawn_mob(&shared, hunter, corner(mob), 4 * SIDE, 0.0).expect("room to stand").handle)
        .collect();
    let mut joined = Vec::new();
    // By a square a player asks: the tick from which one has asked it without a break.
    let mut asked: BTreeMap<Square, u64> = BTreeMap::new();
    let mut left = Vec::new();
    shared.loads.with_builder(building, test_worldgen(), seed, &shared.options.blocks, |on_load| {
        squares.with_builder(building, &map, seed, |after_tick| {
            for tick in 1..=TICKS {
                if tick == JOIN {
                    for seat in 0..PLAYERS {
                        let habitus = options.habitus_table.player();
                        let mut state = spawn_state(players, habitus, seat, &sim.store, &options.blocks).expect("room");
                        // Too far for a move: put at the first voxel of its chunk, along x and z.
                        let chunk = &mut state.position.chunk;
                        (chunk[0], chunk[2]) = (corner(seat) >> SHIFT, 0);
                        (state.position.offset[0], state.position.offset[2]) = (0.0, 0.0);
                        let actor = sim.actors.spawn(Actor::new(options.habitus_table.player_kind(), state));
                        let actor = actor.expect("room");
                        (sim.clients[seat].seat, sim.clients[seat].actor) = (Seat::Occupied, Some(actor));
                        joined.push(actor);
                    }
                }
                if tick == LEAVE_AT_ONCE || tick == LEAVE_LATER {
                    // At once those whose squares go out first, so that some are being built.
                    let seats = if tick == LEAVE_AT_ONCE { [0, 1] } else { [6, 7] };
                    for seat in seats {
                        sim.actors.despawn(joined[seat]);
                        (sim.clients[seat].seat, sim.clients[seat].actor) = (Seat::Vacant, None);
                    }
                }
                if tick == LEAVE_LATER {
                    for &mob in &mobs[..2] {
                        sim.despawn_mob(mob).expect("there");
                    }
                }
                sim.run_tick(&shared, tick);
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
                let held = sim.squares.as_ref().expect("the map has places").held();
                asked.retain(|square, _| held.iter().any(|held| held.square == *square && held.players > 0));
                for held in &held {
                    let asked = (held.players > 0).then(|| *asked.entry(held.square).or_insert(tick));
                    if let Some(since) = asked {
                        assert!(held.there || tick < since + WAIT, "{:?} is not there at tick {tick}", held.square);
                    }
                    if held.there {
                        let (square, list) = squares.listed(held.slot);
                        assert_eq!(square, held.square, "the slot holds its square's list");
                        let by_itself = built.entry(square).or_insert_with(|| {
                            let mut list = List::new();
                            Builder::new().build(&map, seed, square, &mut list);
                            list
                        });
                        assert!(list == *by_itself, "the list of {square:?} at tick {tick}");
                    }
                }
                left.push((held, sim.actors.iter().map(|(_, actor)| actor.state).collect()));
            }
        });
    });
    (left, shared.stats.snapshot(MorkLinkStats::default(), Vec::new()))
}

#[test]
fn eight_who_join_far_apart_have_their_squares_in_time_however_fast_they_are_made() {
    let mut built = BTreeMap::new();
    let (early, early_stats) = run(Building::Promptly, &mut built);
    let (late, late_stats) = run(Building::Behind, &mut built);
    for (tick, (early, late)) in early.iter().zip(&late).enumerate() {
        assert_eq!(early, late, "tick {}", tick + 1);
    }
    let held = |tick: u64| &early[usize::try_from(tick).expect("few") - 1].0;
    let players_there = held(LEAVE_LATER - 1).iter().filter(|held| held.players > 0 && held.there).count();
    assert_eq!(players_there, 6 * 4, "every square of the six who stayed");
    assert!(held(TICKS).iter().any(|held| held.mobs > 0 && held.there), "and squares of the mobs'");
    assert!(early_stats.squares_unwanted > 0, "those who left at once left squares being built");
    assert_eq!(
        (late_stats.squares_made, late_stats.squares_unwanted, late_stats.square_player_wait_longest),
        (early_stats.squares_made, early_stats.squares_unwanted, early_stats.square_player_wait_longest)
    );
    // Built on the ticking thread between ticks, none is late, and held until the sim waits for it, each is.
    assert_eq!(early_stats.square_overruns, 0); // wall: count
    assert_eq!(late_stats.square_overruns, late_stats.squares_made); // wall: count
}
