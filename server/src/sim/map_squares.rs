//! The squares of the map in the sim (task/square-table, DESIGN.md point 5): eight who join far apart beside
//! mobs, some of whom leave again, and two who come after them into the slots they left. Neither the table
//! nor the world may follow from how fast squares and chunks are made. Then who comes back: they wait at the
//! gate, in a held seat that asks for their squares, until those are there.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::Ordering::Relaxed;
use std::task::Poll;

use mork_core::net::MorkLinkStats;
use mork_core::world::coords::{MAX_CHUNK_XZ, MAX_Y, SHIFT};
use mork_core::world::map::{Builder, List, Map, Square, costliest, square_of_voxel};
use mork_core::world::plants::PlantRemovalStore;
use mork_core::world::sim_thread;
use mork_core::world::store::EditError;
use mork_test_support::Scratch;

use super::leaving::{answered, assert_a_server_takes, give_up};
use super::tests::Arena;
use super::*;
use crate::actors::mob_search;
use crate::block::{Block, test_options, test_shared};
use crate::desk::{Reply, Request, SpawnMobError};
use crate::gate::Outcome;
use crate::handover::Building;
use crate::squares::Held;
use crate::stats::ServerStats;
use crate::storage::{Cut, Room, Seeds, WorldFile};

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
    // The spawn's four are asked as a player's, and there, from before the first tick.
    let spawns = [[-1, -1], [0, -1], [-1, 0], [0, 0]].map(|square| (square, true));
    spawns.into_iter().chain(stays.iter().filter(|stay| (stay.from..stay.to).contains(&tick)).flat_map(of)).collect()
}

/// What a tick left: the squares held, those handed out and taken in on it, and every actor.
#[derive(Debug, PartialEq)]
struct Left {
    held: Vec<Held>,
    handed: Option<[i64; 2]>,
    taken: Vec<[i64; 2]>,
    actors: Vec<(ActorHandle, Actor)>,
}

fn run(building: Building, map: Map, built: &mut BTreeMap<Square, Vec<List>>) -> (Vec<Left>, ServerStats) {
    let map = Arc::new(map);
    let mut options = test_options(|content| {
        content.capacity.players = u32::try_from(PLAYERS).expect("small");
        content.capacity.actors = u32::try_from(PLAYERS + MOBS + 8).expect("small");
        content.world.chunk_loads_per_tick = 1;
    });
    options.map = Some(map.clone());
    options.worldgen.faceted = 1;
    let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
    let (players, seed) = (&options.content.players, options.content.world.terrain_seed);
    let squares = shared.square_table.as_ref().expect("new ground");
    let hunter = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
    let stays = stays();
    let mobs: Vec<ActorHandle> = stays[..MOBS]
        .iter()
        .map(|stay| {
            let [x, z] = [stay.corner[0] * SIDE, 4 * SIDE];
            let mut maker = SquareMaker::new();
            let mut start = Start { maker: Some(&mut maker), made: 0 };
            let stands = squares::mob_squares([x.into(), z.into()]);
            let spawned = sim.with_squares_at_start(&shared, &mut start, stands, |sim| {
                let spawned = sim.spawn_mob(&shared, hunter, x, z, 0.0);
                let newcomer = spawned.as_ref().ok().map(|mob| mob.handle);
                (spawned, newcomer)
            });
            spawned.expect("room to stand").handle
        })
        .collect();
    let mut joined = [None; PLAYERS];
    let mut left = Vec::new();
    let worldgen = &shared.options.worldgen;
    shared.loads.with_builder(building, worldgen, seed, &shared.options.blocks, |on_load| {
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
                let held = sim.square_table.as_ref().expect("new ground").held();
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
                        // Read from the slot itself: the start's squares never were handed to the worker.
                        let list = squares.slots().read(held.slot, held.square, |built| *built.list);
                        let list = list.expect("the slot holds its square's list");
                        let square = held.square;
                        // A list used again keeps older entries behind its counts: building the square over a
                        // copy leaves those as they are, so the two are equal where what is in the list is the
                        // square's own.
                        let checked = built.entry(square).or_default();
                        if !checked.contains(&list) {
                            let mut over = list;
                            Builder::new().build(&map, seed, square, &mut over);
                            assert!(list == over, "the list of {square:?} at tick {tick}");
                            checked.push(list);
                        }
                    }
                }
                let taken = sim.laps.squares.taken.iter().flatten().map(|taken| taken.square).collect();
                let actors = sim.actors.iter().map(|(handle, actor)| (handle, *actor)).collect();
                left.push(Left { held, handed: sim.laps.squares.handed, taken, actors });
            }
        });
    });
    assert_eq!(squares.allocated.load(Relaxed), 0, "allocated while taking in, asking or building");
    (left, shared.stats.snapshot(MorkLinkStats::default(), Vec::new()))
}

/// The plain costliest map with its lone buildings sparse: at their densest they are most of what a square costs
/// to make, and these ticks say themselves when a square is made, so its cost is not what is tested.
fn sparse_map() -> Map {
    let mut map = costliest::Content::PLAIN.map();
    map.lone.as_mut().expect("the plain map has lone buildings").density = 4;
    map
}

#[test]
fn eight_who_join_far_apart_have_their_squares_in_time_however_fast_they_are_made() {
    let mut built = BTreeMap::new();
    let (early, early_stats) = run(Building::Promptly, sparse_map(), &mut built);
    let (late, late_stats) = run(Building::Behind, sparse_map(), &mut built);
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

#[test]
fn a_map_without_places_has_its_squares_too() {
    let map = Map { places: None, ..costliest::Content::PLAIN.map() };
    let (left, stats) = run(Building::Promptly, map, &mut BTreeMap::new());
    let held = &left.last().expect("ticks ran").held;
    assert_eq!(held.iter().filter(|held| held.there && held.players > 0).count(), 6 * 4);
    assert!(stats.squares_made > 0, "handed out and taken in like any other");
}

#[test]
fn a_read_that_finds_no_square_is_counted_in_the_stats() {
    let options = small_new_ground(2);
    let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
    let _sim = sim_thread::enter();
    let table = sim.store.table_squares().expect("new ground");
    // A build for tests panics at the read, so the count is what is left of it.
    let read = catch_unwind(AssertUnwindSafe(|| table.square([40, 40]).is_some()));
    assert!(read.is_err(), "the read found no square");
    sim.run_tick(&shared, 1);
    assert_eq!(shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).square_faults, 1);
}

#[test]
fn a_load_that_found_no_square_is_in_the_stats_of_the_tick_that_takes_it_in() {
    let options = small_new_ground(2);
    let mut arena = Arena::on(&options, Block::allocate(&options, &[], &[]));
    arena.join(0);
    arena.sim.run_tick(&arena.shared, 1);
    // Every slot is another square's before the threads get to the loads, and nothing has been said of it.
    let (map, seed) = (options.map.as_ref().expect("new ground"), options.content.world.terrain_seed);
    let slots = arena.shared.square_table.as_ref().expect("new ground");
    let mut maker = SquareMaker::new();
    let there: Vec<_> = arena.sim.square_table.as_ref().expect("new ground").there_squares().collect();
    for (square, slot) in there {
        slots.make_at_start(slot.into(), square.map(|at| at + 100), &mut maker, map, seed);
    }
    arena.sim.store.table_squares().expect("new ground").count_faults_only();
    let mut sent = 0;
    while let Some(Job::Load { slot }) = arena.shared.jobs.take() {
        let (worldgen, blocks) = (&options.worldgen, &options.blocks);
        arena.shared.loads.build(slot as usize, &mut arena.sim.generator, worldgen, seed, blocks);
        sent += 1;
    }
    assert!(sent > 0, "fixture: loads were out");
    let due = 1 + u64::from(options.content.world.load_ticks);
    for tick in 2..=due {
        assert_eq!(arena.stats().square_faults, 0, "none is taken in before tick {due}");
        // Those sent on the ticks between are left to a thread that has not come to them.
        arena.sim.run_tick(&arena.shared, tick);
    }
    assert_eq!(arena.stats().square_faults, sent);
}

/// A new ground with the characters of players to come, each left at a corner of four squares of its own.
struct Away {
    shared: Arc<Shared>,
    sim: Sim,
    map: Arc<Map>,
}

fn player(number: usize) -> Fingerprint {
    Fingerprint([u8::try_from(number + 1).expect("few"); 32])
}

/// The corner `number`'s character was left at, in squares: none of its four squares is one of the spawn's.
fn corner(number: usize) -> [i32; 2] {
    [3 * i32::try_from(number).expect("few") - 12, 3]
}

/// The four squares round `corner`.
fn round(corner: [i32; 2]) -> [Square; 4] {
    let [x, z] = corner.map(i64::from);
    [[x - 1, z - 1], [x, z - 1], [x - 1, z], [x, z]]
}

impl Away {
    /// A server of `seats` seats and `actors` actors' slots, with a gate a seat and two at the least, where the
    /// characters of the first `characters` players are kept.
    fn new(seats: u32, actors: u32, characters: usize) -> Self {
        Self::with_gates(seats, actors, characters, seats.max(2))
    }

    /// [`Away::new`] with `gates` gates.
    fn with_gates(seats: u32, actors: u32, characters: usize, gates: u32) -> Self {
        // No places: what a square costs to make is none of the gate's business.
        let map = Arc::new(Map { places: None, ..costliest::Content::PLAIN.map() });
        let mut options = test_options(|content| {
            content.capacity.players = seats;
            content.capacity.actors = actors;
            (content.capacity.pending_joins, content.capacity.joins_in_flight) = (gates, gates);
            content.world.chunk_loads_per_tick = 1;
        });
        options.map = Some(map.clone());
        options.worldgen.faceted = 1;
        assert_a_server_takes(&options);
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        (0..characters).for_each(|number| keep_at(&mut sim, number, corner(number)));
        Self { shared, sim, map }
    }

    /// Runs `run` with the sim and what ticks it once, returning the tick's number, with squares and chunks made as
    /// `building` says.
    fn ticking<R>(
        &mut self,
        building: Building,
        run: impl FnOnce(&Shared, &mut Sim, &mut dyn FnMut(&mut Sim) -> u64) -> R,
    ) -> R {
        let Self { shared, sim, map } = self;
        let (worldgen, seed) = (&shared.options.worldgen, shared.options.content.world.terrain_seed);
        let squares = shared.square_table.as_ref().expect("new ground");
        let mut tick = 0;
        shared.loads.with_builder(building, worldgen, seed, &shared.options.blocks, |on_load| {
            squares.with_builder(building, map, seed, |after_tick| {
                run(shared, sim, &mut |sim: &mut Sim| {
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
                    tick
                })
            })
        })
    }

    /// The squares held but the spawn's, which the start asked for and which are there for good.
    fn held_squares(sim: &Sim) -> Vec<Held> {
        let mut held = sim.square_table.as_ref().expect("new ground").held();
        let all = held.len();
        held.retain(|held| {
            let spawns = [[-1, -1], [0, -1], [-1, 0], [0, 0]].contains(&held.square);
            assert!(!spawns || (held.there && held.players == 1), "{held:?}");
            !spawns
        });
        assert_eq!(all - held.len(), 4, "the spawn's four squares are held");
        held
    }
}

/// Keeps a character for player `who`, left at `corner`.
fn keep_at(sim: &mut Sim, who: usize, corner: [i32; 2]) {
    let [x, z] = corner.map(|squares| squares * SIDE);
    let position = MorkPosition::of_voxel_centre([x, 200, z]);
    let state = ActorState { position, ..ActorState::default() };
    sim.characters.create(player(who), &state).expect("room for the character");
}

fn claim(shared: &Shared, gate: usize, who: usize) {
    assert!(shared.gates[gate].claim(player(who)), "gate {gate} is free");
}

/// The seat `gate`'s join was let into, once it was.
fn admitted(shared: &Shared, gate: usize) -> Option<usize> {
    match answered(&shared.gates[gate]) {
        Poll::Ready(Outcome::Admitted { seat, .. }) => Some(seat),
        Poll::Ready(other) => panic!("gate {gate} is declined: {other:?}"),
        Poll::Pending => None,
    }
}

fn snapshot(shared: &Shared) -> ServerStats {
    shared.stats.snapshot(MorkLinkStats::default(), Vec::new())
}

/// Those of `squares` that somebody asks or that are there.
fn kept(sim: &Sim, squares: &[Square]) -> usize {
    let held = Away::held_squares(sim);
    held.iter().filter(|held| squares.contains(&held.square) && (held.there || held.players + held.mobs > 0)).count()
}

/// The farthest a join that knocks at the first tick is let in.
const LET_IN_BY: u64 = WAIT;

/// Who was let in, on which tick, where, and as which actor.
type LetIn = (u64, usize, usize, ActorState);

fn eight_come_back(building: Building) -> Vec<LetIn> {
    let players = u32::try_from(PLAYERS).expect("small");
    let mut away = Away::new(players, 16, PLAYERS);
    let squares: BTreeSet<Square> = (0..PLAYERS).flat_map(|number| round(corner(number))).collect();
    assert_eq!(squares.len(), 4 * PLAYERS, "no square under two of them");
    away.ticking(building, |shared, sim, step| {
        (0..PLAYERS).for_each(|number| claim(shared, number, number));
        let mut let_in: Vec<LetIn> = Vec::new();
        let (mut handed, mut there_on) = (Vec::new(), [None; PLAYERS]);
        while let_in.len() < PLAYERS {
            let tick = step(sim);
            assert!(tick <= LET_IN_BY, "{} of them still wait at tick {tick}", PLAYERS - let_in.len());
            handed.extend(sim.laps.squares.handed);
            for gate in 0..PLAYERS {
                if let_in.iter().any(|&(_, done, ..)| done == gate) {
                    continue;
                }
                let Some(seat) = admitted(shared, gate) else { continue };
                let actor = sim.clients[seat].actor.expect("an actor");
                let_in.push((tick, gate, seat, sim.actors.get(actor).expect("there").state));
            }
            // From the first tick to the last all are asked for, by the seat and then by the actor: none is
            // dropped on the way, and none loses its age.
            let held = Away::held_squares(sim);
            for (number, there) in there_on.iter_mut().enumerate() {
                let own = round(corner(number));
                if held.iter().filter(|held| held.there && own.contains(&held.square)).count() == own.len() {
                    there.get_or_insert(tick);
                }
            }
            assert_eq!(held.len(), squares.len(), "tick {tick}");
            assert!(
                held.iter()
                    .all(|held| squares.contains(&held.square) && held.players == 1 && held.player_since == Some(1)),
                "tick {tick}: {held:?}"
            );
        }
        assert_eq!(handed.iter().collect::<BTreeSet<_>>(), squares.iter().collect(), "each was handed out");
        assert_eq!(handed.len(), squares.len(), "and once");
        // Gate `n` is player `n`'s.
        for &(tick, gate, ..) in &let_in {
            assert_eq!(Some(tick), there_on[gate], "player {gate} is let in on the tick their own last square comes");
        }
        let stats = snapshot(shared);
        assert_eq!(stats.seats_taken, u64::from(players), "a held seat is counted once");
        assert_eq!(shared.square_table.as_ref().expect("new ground").allocated.load(Relaxed), 0);

        // With their squares there, one who leaves and knocks on the same tick is let in on it.
        claim(shared, 0, 0);
        let seat = let_in.iter().find(|&&(_, gate, ..)| gate == 0).expect("let in").2;
        shared.lanes[seat].leave();
        let tick = step(sim);
        assert_eq!(admitted(shared, 0), Some(seat), "tick {tick}");
        let_in
    })
}

#[test]
fn eight_who_come_back_far_apart_are_let_in_when_their_squares_are_there_however_fast_they_are_made() {
    assert_eq!(eight_come_back(Building::Promptly), eight_come_back(Building::Behind));
}

#[test]
fn a_join_given_up_while_waiting_leaves_its_gate_seat_and_squares_to_the_next() {
    let mut away = Away::new(1, 4, 2);
    let (theirs, next) = (round(corner(0)), round(corner(1)));
    away.ticking(Building::Behind, |shared, sim, step| {
        claim(shared, 0, 0);
        for _ in 0..5 {
            step(sim);
        }
        assert_eq!(kept(sim, &theirs), theirs.len(), "asked by the held seat, some of them being built");
        give_up(&shared.gates[0]);
        claim(shared, 0, 1);
        let knocked = step(sim);
        assert!(sim.clients[0].seat == Seat::Held { player: player(1), since: knocked }, "the seat passes on");
        assert_eq!(admitted(shared, 0), None, "the next waits for their own");
        assert!(Away::held_squares(sim).iter().all(|held| !theirs.contains(&held.square) || held.players == 0));
        while admitted(shared, 0).is_none() {
            assert!(step(sim) < knocked + LET_IN_BY);
        }
        assert_eq!(kept(sim, &theirs), 0, "let go of: the ones being built too, by the tick they are due");
        assert_eq!(kept(sim, &next), next.len());
    });
}

#[test]
fn two_joins_of_one_player_wait_in_one_seat_and_only_the_newer_waits_on() {
    let mut away = Away::new(2, 4, 1);
    away.ticking(Building::Promptly, |shared, sim, step| {
        claim(shared, 0, 0);
        claim(shared, 1, 0);
        step(sim);
        assert_eq!(answered(&shared.gates[0]), Poll::Ready(Outcome::Replaced), "the older, on the first tick");
        let held = |sim: &Sim| sim.clients.iter().filter(|client| client.seat != Seat::Vacant).count();
        loop {
            assert_eq!(held(sim), 1, "one seat for the two");
            let squares = Away::held_squares(sim);
            assert!(squares.len() == 4 && squares.iter().all(|held| held.players == 1), "asked once: {squares:?}");
            if admitted(shared, 1).is_some() {
                break;
            }
            assert!(step(sim) <= LET_IN_BY);
        }
        assert_eq!(snapshot(shared).seats_taken, 1, "the seat they waited in is counted once");
    });
}

#[test]
fn the_desk_gets_a_slot_while_more_are_free_than_seats_are_held() {
    let mut away = Away::new(1, 3, 1);
    let hunter = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
    away.ticking(Building::Promptly, |shared, sim, step| {
        claim(shared, 0, 0);
        step(sim);
        assert!(matches!(sim.clients[0].seat, Seat::Held { .. }));
        // Three slots are free, then two: each more than the one seat held.
        for x in [40, 60] {
            let spawn = Request::SpawnMob { kind: hunter, x, z: 0, heading_deg: 0.0 };
            let ids = shared.desk.enqueue_batch_for_test(&[spawn]);
            step(sim);
            let replies = shared.desk.take_replies_for_test(&ids);
            assert!(matches!(replies[0], Reply::SpawnMob(Ok(_))), "{replies:?}");
            assert!(matches!(sim.clients[0].seat, Seat::Held { .. }), "while the seat was held");
        }
    });
}

#[test]
fn who_comes_back_to_squares_that_are_there_waits_in_a_held_seat_for_the_actor_s_slot() {
    // Two players at one place, so that the second keeps the first one's squares, and room for one mob.
    let mut away = Away::new(2, 3, 0);
    (0..2).for_each(|who| keep_at(&mut away.sim, who, corner(0)));
    let kind = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
    let spawn = Request::SpawnMob { kind, x: 40, z: 0, heading_deg: 0.0 };
    away.ticking(Building::Promptly, |shared, sim, step| {
        let hold = u64::from(shared.options.content.expiry_ticks());
        claim(shared, 0, 0);
        claim(shared, 1, 1);
        let (mut first, mut second) = (None, None);
        while first.is_none() || second.is_none() {
            assert!(step(sim) <= LET_IN_BY);
            first = first.or_else(|| admitted(shared, 0));
            second = second.or_else(|| admitted(shared, 1));
        }
        let ids = shared.desk.enqueue_batch_for_test(&[spawn]);
        step(sim);
        let mob = match &shared.desk.take_replies_for_test(&ids)[0] {
            Reply::SpawnMob(Ok(spawned)) => spawned.handle,
            other => panic!("{other:?}"),
        };

        shared.lanes[first.expect("let in")].leave();
        let left = step(sim);
        claim(shared, 0, 0);
        step(sim);
        assert!(matches!(sim.clients[first.expect("let in")].seat, Seat::Held { .. }), "they wait");
        // The mob's slot is freed later than the player's, so it is held back for longer.
        let ids = shared.desk.enqueue_batch_for_test(&[Request::DespawnMob { handle: mob }]);
        step(sim);
        assert!(matches!(shared.desk.take_replies_for_test(&ids)[0], Reply::DespawnMob(Ok(()))));
        loop {
            let ids = shared.desk.enqueue_batch_for_test(&[spawn]);
            let tick = step(sim);
            let reply = &shared.desk.take_replies_for_test(&ids)[0];
            assert!(matches!(reply, Reply::SpawnMob(Err(SpawnMobError::Held))), "tick {tick}: {reply:?}");
            if admitted(shared, 0).is_some() {
                assert_eq!(tick, left + hold + 1, "the first tick their slot is free");
                break;
            }
            assert!(tick <= left + hold, "not let in at tick {tick}");
        }
    });
}

#[test]
fn a_second_join_of_one_player_gets_in_within_the_least_patience_where_the_squares_are_there() {
    let mut away = Away::new(1, 1, 1);
    away.ticking(Building::Promptly, |shared, sim, step| {
        claim(shared, 0, 0);
        let seat = loop {
            assert!(step(sim) <= LET_IN_BY);
            if let Some(seat) = admitted(shared, 0) {
                break seat;
            }
        };
        // The session ends while two joins of its player knock, their squares there and the only slot held back.
        claim(shared, 0, 0);
        claim(shared, 1, 0);
        shared.lanes[seat].leave();
        let knocked = step(sim);
        assert_eq!(answered(&shared.gates[0]), Poll::Ready(Outcome::Replaced));
        let demanded = demanded_ticks(&shared.options.content);
        let mut tick = knocked;
        while admitted(shared, 1).is_none() {
            tick = step(sim);
            assert!(tick <= knocked + demanded, "not let in, and the start takes a patience of {demanded}");
        }
        // The slot is the one the session had, held back since the tick that saw it gone.
        assert_eq!(tick - knocked, u64::from(shared.options.content.expiry_ticks()) + 1);
    });
}

/// The ticks of join patience the start takes at the least under `content`: what a join may count on on the
/// slowest pace the start allows.
fn demanded_ticks(content: &ServerConfig) -> u64 {
    let mut content = *content;
    content.capacity.joins_in_flight = content.capacity.pending_joins;
    content.join_patience_ms = 0;
    let refusal = squares::check(&content).expect_err("no patience at all");
    let (_, rest) = refusal.split_once("at least ").expect("a least patience");
    let least_ms: u64 = rest.split(':').next().and_then(|ms| ms.parse().ok()).expect("in milliseconds");
    least_ms * u64::from(content.tick_hz) / 1000
}

#[test]
fn a_second_join_of_one_player_is_seated_within_the_start_s_patience_where_another_takes_the_free_slot() {
    // Eight seats and eight actors' slots. Eight come back far apart, the last of them, player 7, from two copies of
    // the game, and their squares come last. The other seven take seven slots as theirs come. Just before player 7's
    // are there, one of the seven leaves and a newcomer takes the eighth slot: then every slot is taken or held back.
    const RETURNING: usize = PLAYERS - 1;
    let players = u32::try_from(PLAYERS).expect("small");
    let mut away = Away::with_gates(players, players, PLAYERS, players + 2);
    let content = away.shared.options.content;
    let demanded = demanded_ticks(&content);
    let own = round(corner(RETURNING));
    away.ticking(Building::Promptly, |shared, sim, step| {
        (0..RETURNING).for_each(|who| claim(shared, who, who));
        let (older, newer, newcomer) = (RETURNING, RETURNING + 1, RETURNING + 2);
        claim(shared, older, RETURNING);
        claim(shared, newer, RETURNING);
        let knocked = step(sim);
        let (mut tick, mut handed, mut seats) = (knocked, BTreeSet::new(), [None; RETURNING]);
        loop {
            handed.extend(sim.laps.squares.handed.filter(|square| own.contains(square)));
            for (gate, seat) in seats.iter_mut().enumerate() {
                *seat = seat.or_else(|| admitted(shared, gate));
            }
            if handed.len() == own.len() {
                break;
            }
            tick = step(sim);
            assert!(tick <= LET_IN_BY, "{handed:?} handed out");
        }
        // The last of them is there `K` ticks after its hand-out.
        let there = tick + squares::K;
        while tick + 3 < there {
            tick = step(sim);
            for (gate, seat) in seats.iter_mut().enumerate() {
                *seat = seat.or_else(|| admitted(shared, gate));
            }
        }
        assert!(seats.iter().all(Option::is_some), "the seven are in: {seats:?}");
        shared.lanes[seats[0].expect("in")].leave();
        claim(shared, newcomer, PLAYERS);
        tick = step(sim);
        assert!(admitted(shared, newcomer).is_some(), "the eighth slot is theirs");
        assert!(tick < there, "before player 7's squares are there");

        let (mut waiting, mut playing) = (vec![older, newer], None);
        while !waiting.is_empty() {
            tick = step(sim);
            assert!(tick <= knocked + 4 * demanded, "{waiting:?} still wait");
            waiting.retain(|&gate| match answered(&shared.gates[gate]) {
                Poll::Ready(Outcome::Admitted { seat, .. }) => {
                    playing = Some((gate, seat, tick));
                    false
                }
                Poll::Ready(_) => false,
                Poll::Pending => true,
            });
            // A join still waiting ends the session of the one let in, which the network's side does at once.
            if let Some((_, seat, on)) = playing.filter(|_| !waiting.is_empty())
                && on == tick
            {
                shared.lanes[seat].leave();
            }
        }
        let (gate, _, on) = playing.expect("one of the two plays");
        let waited = on - knocked;
        assert!(waited <= demanded, "{waited} ticks, and the start takes a patience of {demanded}");
        assert_eq!(gate, newer, "the newer of the two");
    });
}

/// A new ground with no places, of one player and `actors` actors' slots.
fn small_new_ground(actors: u32) -> ServerOptions {
    let mut options = test_options(|content| {
        content.capacity.players = 1;
        content.capacity.actors = actors;
        content.world.max_edited_chunks = 128;
    });
    options.map = Some(Arc::new(Map { places: None, ..costliest::Content::PLAIN.map() }));
    options.worldgen.faceted = 1;
    options
}

#[test]
fn edits_in_more_squares_than_there_are_spare_slots_restore_the_same_tops() {
    const EDITED: i32 = 9;
    let folder = Scratch::new("squares-restore");
    let open = |options: &ServerOptions| {
        let room = Room::new(&options.content, options.spawn_kit.slots(), options.herd_table.any(), true);
        let (file, store, plants): (_, _, PlantRemovalStore) =
            WorldFile::open(folder.path(), test_shared(), room, || Seeds {
                terrain: options.content.world.terrain_seed,
                secret: options.secret_seed,
            })
            .expect("open");
        let saved = (!file.created).then_some(&file.image);
        let block = Block::from_world(options, &[], &[], &[], store, plants, saved).expect("a world");
        (file, block)
    };
    // One voxel high over each of the squares, far from the spawn's.
    let edits: Vec<_> = (0..EDITED).map(|n| VoxelPos::new((3 + 2 * n) * SIDE + 8, MAX_Y - 8, 8)).collect();
    let tops = |sim: &Sim| edits.iter().map(|at| sim.sky.heights(at.chunk().column()).copied()).collect::<Vec<_>>();

    let many = small_new_ground(16);
    let (mut file, Block { shared, mut sim, .. }) = open(&many);
    for &at in &edits {
        sim.warm_square(&shared, square_of_voxel(at.x, at.z));
        sim.edit(at, shared.options.worldgen.rock, &shared).expect("the square is there").expect("air till now");
    }
    let before = tops(&sim);
    assert!(before.iter().all(Option::is_some), "each column has its heights");
    sim.capture(&mut file, 0, Cut::default());
    file.publish().expect("save");
    drop((file, sim, shared));

    let few = small_new_ground(1);
    let spare = squares::slots_of(&few.content) - squares::spawn_squares(&few.content).len();
    assert!(spare < edits.len(), "{spare} spare slots");
    let (_file, Block { sim, .. }) = open(&few);
    assert_eq!(tops(&sim), before);
}

#[test]
fn a_restore_settles_and_publishes_once_for_each_mob() {
    const MOBS: u32 = 12;
    let folder = Scratch::new("squares-restore-cost");
    let options = small_new_ground(16);
    let open = || {
        let room = Room::new(&options.content, options.spawn_kit.slots(), options.herd_table.any(), true);
        let (file, store, plants): (_, _, PlantRemovalStore) =
            WorldFile::open(folder.path(), test_shared(), room, || Seeds {
                terrain: options.content.world.terrain_seed,
                secret: options.secret_seed,
            })
            .expect("open");
        let saved = (!file.created).then_some(&file.image);
        let block = Block::from_world(&options, &[], &[], &[], store, plants, saved).expect("a world");
        (file, block)
    };
    let hunter = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
    // Each mob on a corner of four squares that no other asks.
    let (mut file, Block { shared, mut sim, .. }) = open();
    for n in 0..MOBS {
        let [x, z] = [(3 + 2 * n.cast_signed()) * SIDE, 10 * SIDE];
        for square in squares::mob_squares([x.into(), z.into()]) {
            sim.warm_square(&shared, square.map(i64::from));
        }
        sim.spawn_mob(&shared, hunter, x, z, 0.0).expect("room to stand");
    }
    sim.capture(&mut file, 0, Cut::default());
    file.publish().expect("save");
    drop((file, sim, shared));

    let (_file, Block { shared, mut sim, .. }) = open();
    assert_eq!(sim.mobs.count(), MOBS as usize);
    let spawn = squares::spawn_squares(&options.content).len() as u64;
    let published = sim.store.table_squares().expect("new ground").published();
    // The spawn's squares twice over, and each mob's four.
    assert!(published <= 2 * spawn + 4 * u64::from(MOBS), "{published} squares published");
    let table = sim.square_table.as_mut().expect("new ground");
    assert!(table.settled() <= u64::from(MOBS), "{} askers settled", table.settled());
    // What a settling of everyone finds is what the start left.
    let held = table.held();
    table.settle(0, super::askers(&sim.actors, &shared));
    assert_eq!(table.held(), held);
}

#[test]
fn the_desk_is_refused_by_name_where_no_square_is() {
    let options = small_new_ground(4);
    let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
    let hunter = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
    let (x, z) = (5 * SIDE + SIDE / 2, -3 * SIDE + SIDE / 2);
    let held = Away::held_squares(&sim);
    let _sim = sim_thread::enter();
    assert_eq!(sim.spawn_mob(&shared, hunter, x, z, 0.0).err(), Some(SpawnMobError::NoSquare));
    let at = VoxelPos::new(x, MAX_Y - 8, z);
    let edit = sim.desk_edit(at, shared.options.worldgen.rock, PLAYER_WORK, &shared);
    assert_eq!(edit.err(), Some(EditError::NoSquare));
    assert_eq!(Away::held_squares(&sim), held, "none is asked for");
}

/// The options of a new ground without plants or with them, and a kind that hunts in it.
fn desk_ground(plants: bool) -> (ServerOptions, u8) {
    if plants {
        let options = super::plants_tests::new_ground_options(16, 16, true, 10);
        let (content, ..) = super::plants_tests::new_ground_shared();
        let kind = content.actors().kind_number("mork.bestiary:zombie_1").expect("zombie_1");
        (options, kind)
    } else {
        (small_new_ground(16), test_shared().actors().kind_number("mork.test:hunter").expect("hunter"))
    }
}

/// Asks the desk for a mob at each of `places` in turn until one is not refused for want of a square, and
/// returns how many were refused: none may be where not `line`, but the world's edge.
fn walk_in(sim: &mut Sim, shared: &Shared, kind: u8, places: impl Iterator<Item = [i32; 2]>, line: bool) -> i32 {
    let mut refused = 0;
    for [x, z] in places {
        match sim.spawn_mob(shared, kind, x, z, 0.0) {
            Err(SpawnMobError::NoSquare) => {
                assert!(line, "refused at the world's edge: ({x}, {z})");
                refused += 1;
            }
            // Partly outside the world, or no room to stand there.
            Err(SpawnMobError::NoPlace(_)) if !line => {}
            Err(SpawnMobError::NoPlace(_)) | Ok(_) => {
                assert_eq!(sim.store.table_squares().expect("new ground").faults(), 0);
                return refused;
            }
            Err(other) => panic!("({x}, {z}): {other:?}"),
        }
    }
    panic!("no place was let in");
}

#[test]
fn a_desk_mob_beside_a_line_is_refused_until_its_whole_search_reads_nothing_past_it() {
    const SQUARE_HELD: i32 = 20;
    for plants in [false, true] {
        let (options, kind) = desk_ground(plants);
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        sim.hold_square(&shared, [SQUARE_HELD.into(); 2]);
        let reach = sim.facet_reaches[usize::from(kind)].expect("it walks the facets");
        // Past the columns it may stand in: the body, the plants about it, and the ground's one voxel.
        let past = facets::reach_columns(reach.habitus()) + 1;
        let past = past + if plants { facets::R_PLANT_MAX / facets::VOXEL } else { 0 };
        // It is looked for in columns along x, and in the one row along z.
        let search = mob_search(&reach, plants);
        let (low, high) = (SQUARE_HELD * SIDE, (SQUARE_HELD + 1) * SIDE - 1);
        let middle = low + SIDE / 2;
        let _sim = sim_thread::enter();
        let mut walk = |places: &dyn Fn(i32) -> [i32; 2]| walk_in(&mut sim, &shared, kind, (0..64).map(places), true);
        assert_eq!(walk(&|k| [low + k, middle]), search + past, "plants: {plants}");
        assert_eq!(walk(&|k| [high - k, middle]), search + past, "plants: {plants}");
        assert_eq!(walk(&|k| [middle, low + k]), past, "plants: {plants}");
        assert_eq!(walk(&|k| [middle, high - k]), past, "plants: {plants}");
    }
}

#[test]
fn a_desk_mob_at_the_world_s_edge_is_not_refused_for_squares_past_it() {
    // The world's first and last voxel columns along x and z.
    let first = -(i32::try_from(MAX_CHUNK_XZ).expect("in i32") << SHIFT);
    let last = -first + (1 << SHIFT) - 1;
    for plants in [false, true] {
        let (options, kind) = desk_ground(plants);
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let middle = 20 * SIDE + SIDE / 2;
        for edge in [first, last] {
            // The square the edge lies in and the one inside it: the last one holds a single chunk of the world.
            let inwards = edge - edge.signum() * (1 << SHIFT);
            for n in [edge.div_euclid(SIDE), inwards.div_euclid(SIDE)] {
                sim.hold_square(&shared, [n.into(), 20]);
                sim.hold_square(&shared, [20, n.into()]);
            }
        }
        let _sim = sim_thread::enter();
        for (edge, step) in [(first, 1), (last, -1)] {
            walk_in(&mut sim, &shared, kind, (0..64).map(|k| [edge + step * k, middle]), false);
            walk_in(&mut sim, &shared, kind, (0..64).map(|k| [middle, edge + step * k]), false);
        }
    }
}

/// The edits put a pillar through the whole height of the player's column, so that they are moved two voxels
/// east, over the line past which a player asks for the next square.
#[test]
fn one_moved_aside_over_the_line_where_the_asks_change_is_let_in_without_a_square_missing() {
    let options = small_new_ground(4);
    let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
    // What a player asks reaches this many voxels each way: what it sees, and the margin past that.
    let view = options.content.world.view_distance.horizontal_m;
    let ask = i32::try_from((view + squares::PLAYER_MARGIN_M) * 2).expect("metres");
    let (x, z) = (6 * SIDE - ask - 1, 200);
    let square = square_of_voxel(x, z);
    sim.hold_square(&shared, square);
    let solid = |block| shared.options.blocks.solid(block);
    let ground = sim.store.seed_top(x, z, solid);
    for y in ground - 2..MAX_Y {
        sim.edit(VoxelPos::new(x, y, z), shared.options.worldgen.rock, &shared).expect("the square is there");
    }
    let position = MorkPosition::of_voxel_centre([x, ground + 1, z]);
    sim.characters.create(player(0), &ActorState { position, ..ActorState::default() }).expect("room");

    let mut away = Away { shared, sim, map: options.map.clone().expect("a map") };
    away.ticking(Building::Promptly, |shared, sim, step| {
        claim(shared, 0, 0);
        let past = [6, 0].map(i64::from);
        let seat = loop {
            assert!(Away::held_squares(sim).iter().all(|held| held.square != past), "not asked for yet");
            assert!(step(sim) <= LET_IN_BY);
            if let Some(seat) = admitted(shared, 0) {
                break seat;
            }
        };
        let actor = sim.clients[seat].actor.expect("an actor");
        let [stood_x, ..] = sim.actors.get(actor).expect("there").state.position.voxel();
        assert!(stood_x > x + 1, "moved over the line: {x} to {stood_x}");
        step(sim);
        assert!(Away::held_squares(sim).iter().any(|held| held.square == past), "asked for as for one who walks");
        assert_eq!(sim.store.table_squares().expect("new ground").faults(), 0);
    });
}
