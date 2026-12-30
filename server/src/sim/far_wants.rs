//! Wants of chunks on new ground (task/squares-for-clients): answered from the table's squares among those the
//! client's own player asks for, put off while such a square is on the way, refused for any other.

use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Waker};

use mork_core::actors::position::MorkPosition;
use mork_core::content::ServerCapacityContent;
use mork_core::protocol::Refusal;
use mork_core::world::chunk::air;
use mork_core::world::codec::chunk_hash;
use mork_core::world::ground::generate_map_chunk;
use mork_core::world::map::{Map, Square, costliest, square_of};
use mork_core::world::worldgen::Generator;
use mork_core::world::{ChunkPos, VoxelPos};
use mork_test_support::wall::{Spread, Stopwatch};

use super::{Actor, ActorState, REFUSALS_PER_TICK, Seat, Sim};
use crate::block::{Block, Shared, surveyed_squares, test_options};
use crate::generation::{Job, Workshop, build_answer, pass_on};
use crate::lane::{AnswerKind, Lane, Phase, Want};
use crate::server::ServerOptions;

/// Where a player stands, in voxels along x and z: the spawn, and places far from it and from each other, each
/// with all a player asks for in one square.
const SPAWN: [i32; 2] = [0, 0];
const HILL: [i32; 2] = [7000, 7000];
const FEN: [i32; 2] = [-7000, 7000];
const MOOR: [i32; 2] = [7000, -7000];
/// The height of the chunks asked for, in chunks.
const HEIGHT: i32 = 8;
/// The most ticks a square takes to come, for a player who has just leapt: four squares, one every second tick.
const SQUARES_WITHIN: u64 = 24;

/// A sim of the new ground with a player at each seat, its squares and loads made between ticks and the answers
/// it dispatches left to the test.
struct Rig {
    shared: Arc<Shared>,
    sim: Sim,
    map: Arc<Map>,
    seed: u64,
    tick: u64,
    /// The answers dispatched to a thread and not built, by lane and slot.
    queued: Vec<(usize, usize)>,
}

impl Rig {
    fn new(players: &[[i32; 2]]) -> Self {
        let map = Arc::new(Map { places: None, ..costliest::Content::PLAIN.map() });
        let mut options: ServerOptions = test_options(|content| {
            content.world.generation_threads = 0;
            content.world.answers_per_tick = 512;
            content.world.chunk_loads_per_tick = 1;
            content.world.sim_reach.horizontal_m = 8;
            content.world.sim_reach.vertical_m = 8;
            let capacity: &mut ServerCapacityContent = &mut content.capacity;
            capacity.players = u32::try_from(players.len()).expect("a few");
            capacity.actors = 8;
            capacity.answers_in_flight = 256;
            capacity.input_ring = 256;
        });
        options.map = Some(map.clone());
        options.worldgen.faceted = 1;
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        for (seat, &at) in players.iter().enumerate() {
            let state = ActorState { position: over(at), ..ActorState::default() };
            let actor = sim.actors.spawn(Actor::new(options.habitus_table.player_kind(), state)).expect("room");
            (sim.clients[seat].seat, sim.clients[seat].actor) = (Seat::Occupied, Some(actor));
        }
        let seed = options.content.world.terrain_seed;
        let mut rig = Self { shared, sim, map, seed, tick: 0, queued: Vec::new() };
        rig.settle(players);
        rig
    }

    fn settle(&mut self, players: &[[i32; 2]]) {
        let began = self.tick;
        let there = |sim: &Sim| {
            let table = sim.square_table.as_ref().expect("new ground");
            players.iter().all(|at| table.has_a_player_s_squares(at.map(i64::from)))
        };
        while !there(&self.sim) {
            assert!(self.tick < began + SQUARES_WITHIN * 4, "the players' squares come");
            self.step();
        }
    }

    /// One tick, the squares it hands out not made yet.
    fn tick(&mut self) {
        self.tick += 1;
        self.sim.run_tick(&self.shared, self.tick);
        self.after_tick();
    }

    /// Empties the outboxes, makes the loads and queues the answers of a tick that has run.
    fn after_tick(&mut self) {
        for lane in &self.shared.lanes {
            while lane.outbox.pop().is_some() {}
        }
        while let Some(job) = self.shared.jobs.take() {
            match job {
                Job::Load { slot } => self.shared.loads.build(
                    slot as usize,
                    &mut Generator::new(),
                    &self.shared.options.worldgen,
                    self.seed,
                    &self.shared.options.blocks,
                ),
                Job::Answer { lane, answer } => self.queued.push((lane as usize, answer as usize)),
            }
        }
    }

    fn make_squares(&self) {
        self.shared.square_table.as_ref().expect("new ground").make_handed(&self.map, self.seed);
    }

    fn step(&mut self) {
        self.tick();
        self.make_squares();
    }

    fn leap(&mut self, seat: usize, at: [i32; 2]) {
        let actor = self.sim.clients[seat].actor.expect("seated with a player");
        self.sim.actors.get_mut(actor).expect("it stays").state.position = over(at);
    }

    fn want(&self, seat: usize, pos: ChunkPos, full: bool) {
        assert!(self.shared.lanes[seat].wants.push(Want::Chunk { pos, full }), "the ring has room");
    }

    /// Takes from `seat`'s lane the answers ready for the wire, as delivered: one the client let go of is not sent.
    fn delivered(&self, seat: usize) -> Vec<(ChunkPos, AnswerKind)> {
        let mut delivered = Vec::new();
        for slot in self.shared.lanes[seat].answers.iter().filter(|slot| slot.phase() == Phase::Deliver) {
            if !slot.is_dropped() {
                let answer = slot.answer();
                delivered.push((answer.pos, answer.kind));
            }
            slot.pass_to(Phase::Done);
        }
        delivered
    }

    /// Has a thread's part done for the answers queued.
    fn build(&mut self) {
        let mut workshop = Workshop::new();
        for (lane, at) in self.queued.drain(..) {
            let lane = &self.shared.lanes[lane];
            if !lane.answers[at].is_dropped() {
                build_answer(&mut workshop, &self.shared, lane, &lane.answers[at]);
            }
            pass_on(lane, &lane.answers[at]);
        }
    }

    /// Whether nothing of `seat`'s is lent to an answer: every answer slot free and every chunk buffer back.
    fn holds_nothing(&self, seat: usize) -> bool {
        let free = self.shared.lanes[seat].answers.iter().all(|slot| slot.phase() == Phase::Free);
        let buffers = self.shared.options.content.capacity.chunk_answers_in_flight as usize;
        free && self.sim.clients[seat].free_chunk_buffers.len() == buffers
    }

    /// The hash of the chunk at `pos` as the map gives it, made apart from the table.
    fn hash_of(&self, pos: ChunkPos) -> u64 {
        let squares = surveyed_squares(&self.shared.options);
        let square = square_of(pos);
        squares.make(square);
        let mut blocks = air();
        let options = &self.shared.options;
        squares.read(square, |built| {
            let _ = generate_map_chunk(
                &options.worldgen,
                &options.blocks,
                squares.map(),
                built,
                self.seed,
                pos,
                &mut blocks,
            );
        });
        chunk_hash(blocks.iter().copied())
    }

    /// Changes a voxel of the chunk at `pos`, whose square is there.
    fn edit(&mut self, pos: ChunkPos) {
        let at = VoxelPos::new(pos.x * 16, pos.y * 16, pos.z * 16);
        let rock = self.shared.options.worldgen.rock;
        let block = if self.sim.store.voxel(at).block() == rock { mork_core::world::block::AIR } else { rock };
        self.sim.edit(at, block, &self.shared).expect("an edit in a square that is there");
        assert!(self.sim.store.edited_state(pos).is_some());
    }

    fn slot_of(&self, square: Square) -> usize {
        usize::from(self.sim.square_table.as_ref().expect("new ground").there_slot(square).expect("there"))
    }
}

fn over([x, z]: [i32; 2]) -> MorkPosition {
    MorkPosition::of_voxel_centre([x, HEIGHT * 16, z])
}

fn chunk_over([x, z]: [i32; 2]) -> ChunkPos {
    ChunkPos::new(x.div_euclid(16), HEIGHT, z.div_euclid(16))
}

/// 256 chunks round `at`.
fn chunks_round(at: [i32; 2]) -> impl Iterator<Item = ChunkPos> {
    let centre = chunk_over(at);
    (-8..8).flat_map(move |z| (-8..8).map(move |x| ChunkPos::new(centre.x + x, centre.y, centre.z + z)))
}

const FAR: AnswerKind = AnswerKind::Refused(Refusal::FarFromPlayer);

#[test]
fn a_want_far_from_its_player_is_refused_and_makes_no_square() {
    let mut rig = Rig::new(&[SPAWN]);
    let pos = chunk_over(HILL);
    rig.want(0, pos, true);
    rig.tick();
    assert_eq!(rig.delivered(0), [(pos, FAR)], "told at once");
    assert!(rig.queued.is_empty(), "no thread is asked");
    assert_eq!(rig.sim.clients[0].len, 0, "it is not followed");
    for _ in 0..4 {
        rig.step();
    }
    assert!(rig.holds_nothing(0));
    let square = square_of(pos);
    let held = rig.sim.square_table.as_ref().expect("new ground").held();
    assert!(!held.iter().any(|held| held.square == square), "nobody asked for its square");
}

#[test]
fn a_want_after_a_leap_is_put_off_and_answered() {
    let mut rig = Rig::new(&[SPAWN]);
    rig.leap(0, HILL);
    let pos = chunk_over(HILL);
    rig.want(0, pos, true);
    let began = rig.tick;
    let answered = loop {
        rig.step();
        if !rig.queued.is_empty() {
            break rig.tick - began;
        }
        assert!(rig.delivered(0).is_empty(), "nothing is said while the square is on its way");
        assert!(rig.holds_nothing(0), "and nothing is taken");
        assert!(rig.tick < began + SQUARES_WITHIN, "the square comes");
    };
    assert!(answered > 1, "it did wait, {answered} ticks");
    let (_, at) = rig.queued[0];
    rig.build();
    let answer = rig.shared.lanes[0].answers[at].answer();
    assert!(matches!(answer.kind, AnswerKind::Generate { full: true, slot: Some(_) }), "{:?}", answer.kind);
    assert_eq!(answer.state.hash, rig.hash_of(pos), "made from the table's square");
    drop(answer);
    assert_eq!(rig.delivered(0).len(), 1);

    // Put off again, and the player is gone before the square is there.
    rig.leap(0, FEN);
    let gone = chunk_over(FEN);
    rig.want(0, gone, true);
    rig.step();
    assert!(rig.delivered(0).is_empty() && rig.queued.is_empty(), "put off");
    rig.leap(0, MOOR);
    rig.tick();
    assert_eq!(rig.delivered(0), [(gone, FAR)], "judged by where the player stands now");
}

#[test]
fn a_far_want_is_refused_also_where_another_players_square_is_there() {
    let mut rig = Rig::new(&[SPAWN, HILL]);
    let plain = chunk_over(HILL);
    let edited = ChunkPos::new(plain.x + 1, plain.y, plain.z);
    rig.edit(edited);
    rig.want(0, plain, false);
    rig.want(0, edited, false);
    rig.tick();
    let mut told = rig.delivered(0);
    told.sort_by_key(|(pos, _)| pos.x);
    assert_eq!(told, [(plain, FAR), (edited, FAR)]);
    assert!(rig.queued.is_empty() && rig.sim.clients[0].len == 0);
}

/// Of two players on the hill who ask for 256 chunks each, what is dispatched at each of four ticks, and the
/// players and squares after them, beside a third at the spawn who asks for `far`.
fn beside(far: &[ChunkPos]) -> (Vec<Vec<(usize, ChunkPos)>>, String, usize) {
    let mut rig = Rig::new(&[HILL, HILL, SPAWN]);
    for seat in 0..2 {
        chunks_round(HILL).for_each(|pos| rig.want(seat, pos, false));
    }
    for &pos in far {
        rig.want(2, pos, false);
    }
    let (mut dispatched, mut refused) = (Vec::new(), 0);
    for _ in 0..4 {
        rig.step();
        let mut answers: Vec<_> = rig
            .queued
            .drain(..)
            .map(|(lane, at)| {
                let slot = &rig.shared.lanes[lane].answers[at];
                let pos = slot.answer().pos;
                // Passed on unbuilt: which answers go when is all that is looked at.
                slot.pass_to(Phase::Done);
                (lane, pos)
            })
            .collect();
        answers.sort_by_key(|&(lane, pos)| (lane, pos.z, pos.x));
        dispatched.push(answers);
        refused += rig.delivered(2).len();
    }
    let players: Vec<_> = rig.sim.actors.iter().map(|(_, actor)| actor.state.position).collect();
    let squares = rig.sim.square_table.as_ref().expect("new ground").held();
    (dispatched, format!("{players:?} {squares:?}"), refused)
}

#[test]
fn refused_wants_cost_the_others_nothing() {
    let (answers, world, _) = beside(&[]);
    assert_eq!(answers[0].len(), 512, "both have theirs at the first tick");
    for far in [FEN, HILL] {
        let asked: Vec<_> = chunks_round(far).collect();
        let (told, then, refused) = beside(&asked);
        assert!(told == answers, "the answers and their ticks, beside one who asks round {far:?}");
        assert_eq!(then, world);
        assert_eq!(refused, asked.len(), "all refused within the four ticks");
    }
}

#[test]
fn refusals_have_a_bound_a_tick() {
    let mut rig = Rig::new(&[SPAWN]);
    chunks_round(HILL).take(150).for_each(|pos| rig.want(0, pos, false));
    let told: Vec<_> = (0..4)
        .map(|_| {
            rig.step();
            rig.delivered(0).len()
        })
        .collect();
    assert_eq!(told, [REFUSALS_PER_TICK as usize, REFUSALS_PER_TICK as usize, 22, 0]);
}

/// The wire sleeps until it is woken, and the sim wakes it once for all it answers itself: a want answered with no
/// waking would wait for whatever wakes the wire next.
#[test]
fn the_wire_is_woken_for_what_the_sim_answers_itself_and_not_for_what_a_thread_will() {
    let taken = |lane: &Lane| pin!(lane.wake.notified()).poll(&mut Context::from_waker(Waker::noop())).is_ready();
    let out_of_world = ChunkPos::new(0, i32::MAX / 16, 0);
    let chunk = |pos| Want::Chunk { pos, full: false };
    let near = chunk_over(SPAWN);

    let mut rig = Rig::new(&[SPAWN]);
    let told = [chunk(chunk_over(FEN)), chunk(out_of_world), Want::Column(near.column())];
    for (want, woken) in told.map(|want| (want, true)).into_iter().chain([(chunk(near), false)]) {
        let lane = &rig.shared.lanes[0];
        taken(lane);
        assert!(lane.wants.push(want));
        rig.sim.apply_wants(0, lane, &rig.shared, 1);
        assert_eq!(taken(lane), woken, "{want:?}");
        assert_eq!(rig.delivered(0).len(), usize::from(woken), "{want:?}");
    }

    // On old ground no want is judged, and the refusal comes of following it.
    let options = test_options(|content| content.world.generation_threads = 0);
    let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
    let lane = &shared.lanes[0];
    taken(lane);
    assert!(lane.wants.push(chunk(out_of_world)));
    sim.apply_wants(0, lane, &shared, 1);
    assert!(taken(lane), "a refusal on old ground");
}

/// What the bound costs a tick: eight seats that each ask for the most refused in one, beside the same eight
/// asking for as many chunks near them, and beside a tick nobody asks in. The answers are left unbuilt, as that
/// is the generation threads' work.
#[test]
#[ignore = "a measurement, run by hand: cargo test --release -p mork-server --lib --features test-hooks \
            sim::far_wants::what_a_tick_of_refusals_costs -- --ignored --exact --nocapture"]
fn what_a_tick_of_refusals_costs() {
    const SEATS: usize = 8;
    const ROUNDS: usize = 1000;
    let asked = REFUSALS_PER_TICK as usize;
    let all = SEATS * asked;
    let mut rig = Rig::new(&[SPAWN; SEATS]);
    // Where the seats ask, and how many answers and refusals that is.
    let kinds = [("no wants", None, (0, 0)), ("answers", Some(SPAWN), (all, 0)), ("refusals", Some(FEN), (0, all))];
    let mut took = kinds.map(|_| Vec::with_capacity(ROUNDS));
    for _ in 0..ROUNDS {
        for (&(name, at, expected), took) in kinds.iter().zip(&mut took) {
            let wanted: Vec<_> = at.map(|at| chunks_round(at).take(asked).collect()).unwrap_or_default();
            for seat in 0..SEATS {
                for &pos in &wanted {
                    rig.want(seat, pos, false);
                }
            }
            rig.tick += 1;
            let clock = Stopwatch::start();
            rig.sim.run_tick(&rig.shared, rig.tick);
            took.push(clock.wall());
            rig.after_tick();
            let answered = rig.queued.len();
            for (lane, at) in rig.queued.drain(..) {
                rig.shared.lanes[lane].answers[at].pass_to(Phase::Done);
            }
            let refused = (0..SEATS).map(|seat| rig.delivered(seat).len()).sum::<usize>();
            assert_eq!((answered, refused), expected, "{name}");
            // Let go of again, so that every round asks anew, and the slots are free for it.
            for seat in 0..SEATS {
                let wants = &rig.shared.lanes[seat].wants;
                for &pos in &wanted {
                    assert!(wants.push(Want::NoChunk(pos)), "the ring has room");
                }
            }
            rig.make_squares();
            rig.step();
        }
    }
    for ((name, ..), took) in kinds.into_iter().zip(took) {
        println!("a tick with {name}, {SEATS} seats at {asked} each: {}", Spread::of(took));
    }
}

#[test]
fn an_answer_whose_slot_was_made_anew_is_refused_and_not_followed() {
    let mut rig = Rig::new(&[SPAWN]);
    rig.leap(0, HILL);
    rig.settle(&[HILL]);
    let pos = chunk_over(HILL);
    let square = square_of(pos);
    let slot = rig.slot_of(square);
    rig.want(0, pos, false);
    rig.tick();
    assert_eq!((rig.queued.len(), rig.sim.clients[0].len), (1, 1));
    // The player leaves, and leaves again, until the answer's slot is handed out for another square.
    let began = rig.tick;
    let mut places = [FEN, MOOR].into_iter().cycle();
    rig.leap(0, places.next().expect("endless"));
    loop {
        rig.tick();
        let held = rig.sim.square_table.as_ref().expect("new ground").held();
        if held.iter().any(|held| held.slot == slot && held.building) {
            break;
        }
        rig.make_squares();
        if rig.tick.is_multiple_of(SQUARES_WITHIN) {
            rig.leap(0, places.next().expect("endless"));
        }
        assert!(rig.tick < began + 8 * SQUARES_WITHIN, "the slot is handed out again");
    }
    // Handed out and not taken up: the slot still has the old square whole, and lets nobody in.
    let slots = rig.shared.square_table.as_ref().expect("new ground").slots();
    assert!(slots.read(slot, square, |_| ()).is_none(), "closed from the hand-out on");
    rig.build();
    assert_eq!(rig.delivered(0), [(pos, FAR)]);
    rig.make_squares();
    rig.step();
    assert_eq!(rig.sim.clients[0].len, 0, "what was refused is not followed");
}

#[test]
fn a_refusal_of_an_earlier_want_does_not_end_what_a_later_one_follows() {
    for let_go in [false, true] {
        let mut rig = Rig::new(&[SPAWN]);
        let pos = chunk_over(SPAWN);
        let square = square_of(pos);
        let slot = rig.slot_of(square);
        let squares = rig.shared.square_table.as_ref().expect("new ground").slots();
        rig.want(0, pos, false);
        rig.tick();
        squares.close(slot);
        rig.build();
        squares.make(slot, square, &mut mork_core::world::ground::SquareMaker::new(), &rig.map, rig.seed);
        // The refusal is on its way and not delivered when the client asks again.
        if let_go {
            assert!(rig.shared.lanes[0].wants.push(Want::NoChunk(pos)));
        }
        rig.want(0, pos, false);
        rig.tick();
        let told = rig.delivered(0);
        assert!(told.is_empty(), "the newer want replaces the old answer, let go in between: {let_go}");
        rig.step();
        assert_eq!(rig.sim.clients[0].len, 1, "let go in between: {let_go}");
        rig.build();
        let told = rig.delivered(0);
        assert!(matches!(told[..], [(of, AnswerKind::Generate { .. })] if of == pos), "{told:?}");
    }
}

/// The network task may deliver a refusal after the sim has taken back what was delivered and before it looks for
/// an answer slot, and taking it back then frees a subscription in the middle of the next want.
#[test]
fn a_want_refused_for_too_many_followed_stays_refused_when_a_subscription_frees() {
    for far in [true, false] {
        let mut rig = Rig::new(&[SPAWN]);
        let near = chunk_over(SPAWN);
        let square = square_of(near);
        let slot = rig.slot_of(square);
        // A far chunk that is edited, its square there for the edit.
        let pos = if far {
            rig.leap(0, HILL);
            rig.settle(&[HILL]);
            let pos = chunk_over(HILL);
            rig.edit(pos);
            rig.leap(0, SPAWN);
            rig.settle(&[SPAWN]);
            pos
        } else {
            ChunkPos::new(near.x + 1, near.y, near.z)
        };
        let room = rig.sim.clients[0].subscriptions.len();
        for other in (0..).map(|x| ChunkPos::new(x, 0, 0)).take(room - 1) {
            rig.sim.clients[0].follow(other).expect("room");
        }
        // The last subscription goes to a want that a generation thread refuses.
        let squares = rig.shared.square_table.as_ref().expect("new ground").slots();
        rig.want(0, near, true);
        rig.tick();
        squares.close(slot);
        rig.build();
        squares.make(slot, square, &mut mork_core::world::ground::SquareMaker::new(), &rig.map, rig.seed);
        assert_eq!(rig.delivered(0), [(near, FAR)]);
        assert_eq!(rig.sim.clients[0].len, room, "not taken back yet");
        // No buffer is free but the refused answer's, so the want's answer takes that answer back.
        rig.sim.clients[0].free_chunk_buffers.clear();
        rig.want(0, pos, true);
        rig.sim.apply_wants(0, &rig.shared.lanes[0], &rig.shared, 1);
        let full = AnswerKind::Refused(Refusal::TooManyFollowed);
        assert_eq!(rig.delivered(0), [(pos, full)], "far: {far}");
        assert!(rig.queued.is_empty() && rig.shared.jobs.take().is_none(), "no thread is asked, far: {far}");
        assert_eq!(rig.sim.clients[0].len, room - 1, "far: {far}");
    }
}

/// The wire takes the oldest answer that is ready, so the answer to an earlier want, built late, would follow the
/// refusal of a later one, by the sim or by a generation thread, and the client would hold a chunk nobody follows.
#[test]
fn a_newer_want_replaces_the_answers_to_earlier_ones_of_its_chunk() {
    for by_thread in [false, true] {
        let mut rig = Rig::new(&[SPAWN]);
        let pos = chunk_over(SPAWN);
        let square = square_of(pos);
        let slot = rig.slot_of(square);
        rig.want(0, pos, false);
        rig.tick();
        // A want that is put off, the client's part of the tick spent, drops nothing.
        rig.want(0, pos, false);
        rig.sim.apply_wants(0, &rig.shared.lanes[0], &rig.shared, 0);
        assert!(!rig.shared.lanes[0].answers[rig.queued[0].1].is_dropped(), "by a thread: {by_thread}");
        if !by_thread {
            rig.leap(0, HILL);
        }
        rig.tick();
        let older = rig.queued.remove(0);
        if by_thread {
            let squares = rig.shared.square_table.as_ref().expect("new ground").slots();
            squares.close(slot);
            rig.build();
            squares.make(slot, square, &mut mork_core::world::ground::SquareMaker::new(), &rig.map, rig.seed);
        }
        assert_eq!(rig.delivered(0), [(pos, FAR)], "by a thread: {by_thread}");
        rig.queued.push(older);
        rig.build();
        assert_eq!(rig.delivered(0), [], "nothing follows the refusal, by a thread: {by_thread}");
        rig.step();
        assert_eq!(rig.sim.clients[0].len, 0, "by a thread: {by_thread}");
        assert!(rig.holds_nothing(0), "by a thread: {by_thread}");
        // Edited while nobody follows it, and asked again.
        rig.leap(0, SPAWN);
        rig.settle(&[SPAWN]);
        rig.edit(pos);
        rig.want(0, pos, false);
        rig.tick();
        rig.build();
        assert_eq!(rig.delivered(0), [(pos, AnswerKind::Edited)], "by a thread: {by_thread}");
        assert_eq!(rig.sim.clients[0].len, 1, "by a thread: {by_thread}");
    }
}
