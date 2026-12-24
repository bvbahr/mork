//! The squares of the map in the sim (task/square-table, DESIGN.md point 5): eight who join far apart beside
//! mobs, some of whom leave again, and two who come after them into the slots they left. Neither the table
//! nor the world may follow from how fast squares and chunks are made.

use std::collections::BTreeMap;
use std::sync::atomic::Ordering::Relaxed;

use mork_core::net::MorkLinkStats;
use mork_core::world::coords::SHIFT;
use mork_core::world::map::{Builder, List, Square, costliest};

use super::*;
use crate::block::{Block, test_options, test_shared, test_worldgen};
use crate::handover::Building;
use crate::squares::Held;
use crate::stats::ServerStats;

const PLAYERS: usize = 8;
const MOBS: usize = 8;
/// The players join, two of them leave at once, and later others and some mobs. Then two join elsewhere.
const JOIN: u64 = 11;
const LEAVE_AT_ONCE: u64 = 14;
const LEAVE_LATER: u64 = JOIN + WAIT + 1;
const JOIN_AGAIN: u64 = LEAVE_LATER + 1;
/// The two have their eight squares, at one every second tick and six ticks each.
const TICKS: u64 = JOIN_AGAIN + 22;
/// The farthest a player's square may be behind the tick it was asked for: 32 squares of the eight at one
/// every second tick, and the last one's six ticks.
const WAIT: u64 = 70;
/// A square's side in voxels.
const SIDE: i32 = 2048;

/// A player's time in the world: its seat, the corner of four squares it stands at, in squares, and the ticks
/// from which it is there and gone.
struct Stay {
    seat: usize,
    corner: [i32; 2],
    from: u64,
    to: u64,
}

/// Who is to be in the world when: each at a corner of four squares of its own.
fn stays() -> Vec<Stay> {
    let column = |seat: usize| 3 * i32::try_from(seat).expect("few") - 12;
    let first = (0..PLAYERS).map(|seat| {
        // At once those whose squares go out first, so that some are being built.
        let to = match seat {
            0 | 1 => LEAVE_AT_ONCE,
            6 | 7 => LEAVE_LATER,
            _ => u64::MAX,
        };
        Stay { seat, corner: [column(seat), 0], from: JOIN, to }
    });
    let again = [0, 1].map(|seat| Stay { seat, corner: [column(seat), -4], from: JOIN_AGAIN, to: u64::MAX });
    first.chain(again).collect()
}

/// The squares players are to ask at `tick`, and whether each is to be there by then.
fn wanted(stays: &[Stay], tick: u64) -> BTreeMap<Square, bool> {
    let of = |stay: &Stay| {
        let [x, z] = stay.corner.map(i64::from);
        let late = tick >= stay.from + WAIT;
        [[x - 1, z - 1], [x, z - 1], [x - 1, z], [x, z]].map(|square| (square, late))
    };
    stays.iter().filter(|stay| (stay.from..stay.to).contains(&tick)).flat_map(of).collect()
}

/// What a tick left: the squares held, those handed out and taken in on it, and every actor.
#[derive(Debug, PartialEq)]
struct Left {
    held: Vec<Held>,
    handed: Option<[i64; 2]>,
    taken: Vec<[i64; 2]>,
    actors: Vec<(ActorHandle, ActorState)>,
}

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
    let hunter = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
    let stays = stays();
    let mobs: Vec<ActorHandle> = stays[..MOBS]
        .iter()
        .map(|stay| {
            let x = stay.corner[0] * SIDE;
            sim.spawn_mob(&shared, hunter, x, 4 * SIDE, 0.0).expect("room to stand").handle
        })
        .collect();
    let mut joined = [None; PLAYERS];
    let mut left = Vec::new();
    shared.loads.with_builder(building, test_worldgen(), seed, &shared.options.blocks, |on_load| {
        squares.with_builder(building, &map, seed, |after_tick| {
            for tick in 1..=TICKS {
                for stay in stays.iter().filter(|stay| stay.to == tick) {
                    sim.actors.despawn(joined[stay.seat].take().expect("joined"));
                    (sim.clients[stay.seat].seat, sim.clients[stay.seat].actor) = (Seat::Vacant, None);
                }
                for stay in stays.iter().filter(|stay| stay.from == tick) {
                    let habitus = options.habitus_table.player();
                    let mut state = spawn_state(players, habitus, stay.seat, &sim.store, &options.blocks);
                    let state = state.as_mut().expect("room");
                    // Too far for a move: put at the first voxel of its chunk, along x and z.
                    let chunk = &mut state.position.chunk;
                    (chunk[0], chunk[2]) = ((stay.corner[0] * SIDE) >> SHIFT, (stay.corner[1] * SIDE) >> SHIFT);
                    (state.position.offset[0], state.position.offset[2]) = (0.0, 0.0);
                    let actor = sim.actors.spawn(Actor::new(options.habitus_table.player_kind(), *state));
                    joined[stay.seat] = Some(actor.expect("room"));
                    (sim.clients[stay.seat].seat, sim.clients[stay.seat].actor) = (Seat::Occupied, joined[stay.seat]);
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
                let due = wanted(&stays, tick);
                let asked: Vec<Square> = held.iter().filter(|held| held.players > 0).map(|held| held.square).collect();
                assert!(
                    asked.len() == due.len() && asked.iter().all(|square| due.contains_key(square)),
                    "players ask {asked:?} at tick {tick}, and are to ask {:?}",
                    due.keys()
                );
                for held in &held {
                    if due.get(&held.square) == Some(&true) {
                        assert!(held.there, "{:?} is not there at tick {tick}", held.square);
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
                let taken = sim.laps.squares.taken.iter().flatten().map(|taken| taken.square).collect();
                let actors = sim.actors.iter().map(|(handle, actor)| (handle, actor.state)).collect();
                left.push(Left { held, handed: sim.laps.squares.handed, taken, actors });
            }
        });
    });
    assert_eq!(squares.allocated.load(Relaxed), 0, "allocated while taking in, asking or building");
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
    let last = &early.last().expect("ticks ran").held;
    let there = |players: bool| last.iter().filter(move |held| held.there && (held.players > 0) == players).count();
    assert_eq!(there(true), 6 * 4, "every square of the four who stayed and the two who came");
    assert!(there(false) > 0, "and squares of the mobs'");
    assert!(early_stats.squares_unwanted > 0, "those who left at once left squares being built");
    assert_eq!(
        (late_stats.squares_made, late_stats.squares_unwanted, late_stats.square_player_wait_longest),
        (early_stats.squares_made, early_stats.squares_unwanted, early_stats.square_player_wait_longest)
    );
    // Built on the ticking thread between ticks, none is late, and held until the sim waits for it, each is.
    assert_eq!(early_stats.square_overruns, 0); // wall: count
    assert_eq!(late_stats.square_overruns, late_stats.squares_made); // wall: count
}
