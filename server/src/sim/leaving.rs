//! Players leaving and joining again: what happens in the world is the tick's to decide, whatever the generation
//! threads do (`.work`, task/leave-and-rejoin).

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use mork_core::build::{Look, eyes, judge};
use mork_core::content::{BashContent, Toughness};
use mork_core::movement::MoveInput;
use mork_core::net::MorkLinkStats;
use mork_core::net::server::Input;
use mork_core::protocol::Message;

use super::tests::customize_hunter;
use super::*;
use crate::block::{Block, test_options};
use crate::characters::{Character, SavedCharacters};
use crate::desk::{Reply, Request, SpawnMobError};
use crate::gate::{Full, Gate, Outcome};
use crate::generation::{Workshop, build_answer, pass_on};

const A: Fingerprint = Fingerprint([1; 32]);
const B: Fingerprint = Fingerprint([2; 32]);
const STRANGER: Fingerprint = Fingerprint([3; 32]);

/// A sim whose loads are built as soon as they are asked for, and whose answers wait for the test.
struct World {
    shared: Arc<Shared>,
    sim: Sim,
    tick: u64,
    /// The answers dispatched and not yet taken up, as (lane, slot).
    answers: Vec<(usize, usize)>,
}

fn answered(gate: &Gate) -> Poll<Outcome> {
    pin!(gate.answer()).poll(&mut Context::from_waker(Waker::noop()))
}

impl World {
    fn new(tune: impl FnOnce(&mut ServerConfig)) -> Self {
        Self::of(&test_options(tune))
    }

    fn of(options: &ServerOptions) -> Self {
        let Block { shared, sim, .. } = Block::allocate(options, &[], &[]);
        Self { shared, sim, tick: 0, answers: Vec::new() }
    }

    fn step(&mut self) {
        self.tick += 1;
        self.sim.run_tick(&self.shared, self.tick);
        for lane in &self.shared.lanes {
            while lane.outbox.pop().is_some() {}
        }
        let (worldgen, seed) = (&self.shared.options.worldgen, self.shared.options.content.world.terrain_seed);
        while let Some(job) = self.shared.jobs.take() {
            match job {
                Job::Load { slot } => {
                    let blocks = &self.shared.options.blocks;
                    self.shared.loads.build(slot as usize, &mut self.sim.generator, worldgen, seed, blocks);
                }
                Job::Answer { lane, answer } => self.answers.push((lane as usize, answer as usize)),
            }
        }
    }

    fn claim(&self, gate: usize, player: Fingerprint) {
        assert!(self.shared.gates[gate].claim(player), "gate {gate} is free");
    }

    /// Joins `player` through `gate`, which must be answered on the next tick.
    fn join(&mut self, gate: usize, player: Fingerprint) -> usize {
        self.claim(gate, player);
        self.step();
        match answered(&self.shared.gates[gate]) {
            Poll::Ready(Outcome::Admitted { seat, .. }) => seat,
            other => panic!("expected an admission, got {other:?}"),
        }
    }

    /// Steps until the next tick is `tick`.
    fn step_to(&mut self, tick: u64) {
        while self.tick + 1 < tick {
            self.step();
        }
    }

    fn hold_ticks(&self) -> u64 {
        u64::from(self.shared.options.content.expiry_ticks())
    }

    fn admitted(&self, gate: usize) -> Option<usize> {
        match answered(&self.shared.gates[gate]) {
            Poll::Ready(Outcome::Admitted { seat, .. }) => Some(seat),
            Poll::Ready(other) => panic!("gate {gate} is declined: {other:?}"),
            Poll::Pending => None,
        }
    }

    /// Knocks again at `gate` for `player`, who must have been told no seat is free.
    fn refused_and_back(&self, gate: usize, player: Fingerprint) {
        assert_eq!(answered(&self.shared.gates[gate]), Poll::Ready(Outcome::Full(Full::Seats)), "both seats taken");
        self.claim(gate, player);
    }

    fn input(&self, seat: usize, input: MoveInput, build: Option<Build>) {
        let tick = self.tick + 1;
        let input =
            Input { seq: u32::try_from(tick).expect("few"), placement: 0, tick, input, hand: None, build, mode: None };
        assert!(self.shared.lanes[seat].inputs.push(input));
    }

    fn saved_characters(&self) -> Vec<Character> {
        let capacity = self.shared.options.content.capacity.characters as usize;
        let mut saved = SavedCharacters::new(capacity, self.shared.options.spawn_kit.slots());
        self.sim.characters.capture(&mut saved, self.tick, |seat| {
            self.sim.actors.get(self.sim.clients[seat].actor?).map(|actor| actor.state)
        });
        saved.rows
    }

    fn actor_of(&self, seat: usize) -> &Actor {
        self.sim.actors.get(self.sim.clients[seat].actor.expect("the seat plays")).expect("an actor")
    }

    /// A block below the player in `seat` that the player's aim meets, and the break of it.
    fn break_below(&self, seat: usize) -> (VoxelPos, Build) {
        let habitus = self.shared.options.habitus_table.player();
        let state = self.actor_of(seat).state;
        let [x, y, z] = state.position.voxel();
        let eye = eyes(habitus, &state.position).expect("in world");
        let block = |at| Some(self.sim.store.voxel(at).block());
        (1..6)
            .flat_map(|down| (-2..=2).map(move |dx| (dx, down)))
            .flat_map(|(dx, down)| (-2..=2).map(move |dz| VoxelPos::new(x + dx, y - down, z + dz)))
            .find_map(|at| {
                let centre = MorkPosition::of_voxel_centre([at.x, at.y, at.z]);
                let build = Build::Break { at, look: Look::along(eye.to(&centre))? };
                let others = std::iter::once((habitus, &state));
                judge(habitus, &self.shared.options.blocks, build, &state, block, others).ok().map(|_| (at, build))
            })
            .expect("ground in reach")
    }
}

fn hunter() -> u8 {
    crate::block::test_shared().actors().kind_number("mork.test:hunter").expect("hunter")
}

/// What a replay must give again, taken after a tick.
#[derive(Debug, PartialEq)]
struct Seen {
    actors: Vec<(ActorHandle, ActorState)>,
    ground: MorkBlockId,
    characters: Vec<Character>,
    admitted: Option<usize>,
}

/// How many ticks the late run's thread holds its answer past the departure.
const LATE_TICKS: u64 = 5;

/// Two players walk; the second breaks a block, asks for a whole chunk and leaves while a thread has the answer,
/// and a stranger knocks on the same tick. `late` says whether the thread finishes it some ticks after, having taken
/// it up before, or finishes it before the player leaves.
fn replayed(late: bool) -> Vec<Seen> {
    let mut world = World::new(|content| {
        content.capacity.players = 2;
        content.capacity.characters = 3;
    });
    assert_eq!(world.join(0, A), 0);
    assert_eq!(world.join(1, B), 1);
    while !world.sim.residency.is_settled() {
        world.step();
    }
    for _ in 0..4 {
        world.step();
    }
    let (ground, broken) = world.break_below(1);
    let whole = world.sim.store.voxel(ground).block();
    let walk = MoveInput { forward: 127, ..MoveInput::default() };
    let mut seen = Vec::new();
    let mut admitted = None;
    let asks = world.tick + 2;
    let leaves = asks + 1;
    let mut under_way: Option<(usize, usize)> = None;
    let mut workshop = Workshop::new();
    for _ in 0..24 {
        let tick = world.tick + 1;
        world.input(0, walk, None);
        if tick < asks {
            world.input(1, MoveInput::default(), Some(broken));
        } else if admitted.is_some() {
            world.input(1, walk, None);
        }
        if tick == asks {
            let home = world.actor_of(1).state.position.chunk;
            let pos = ChunkPos::new(home[0], home[1] + 3, home[2]);
            assert!(world.shared.lanes[1].wants.push(Want::Chunk { pos, full: true }));
        }
        if tick == leaves {
            let (owner, at) = under_way.expect("an answer was dispatched");
            assert_eq!(owner, 1);
            let slot = &world.shared.lanes[owner].answers[at];
            let phase = if late { Phase::Queued } else { Phase::Deliver };
            assert_eq!(slot.phase(), phase, "the phase the answer is in when its player leaves");
            world.shared.lanes[1].leave();
            world.claim(1, STRANGER);
        }
        world.step();
        assert_ne!(world.sim.store.voxel(ground).block(), whole, "a block is broken, to be the same through");
        if tick == asks {
            let (owner, at) = world.answers.pop().expect("the whole chunk's answer is a thread's");
            under_way = Some((owner, at));
            let slot = &world.shared.lanes[owner].answers[at];
            assert!(!slot.is_dropped(), "the thread takes it up while it is wanted, so it builds it");
            if !late {
                build_answer(&mut workshop, &world.shared, &world.shared.lanes[owner], slot);
                pass_on(&world.shared.lanes[owner], slot);
            }
        }
        if late && tick == leaves + LATE_TICKS {
            let (owner, at) = under_way.expect("taken up");
            let slot = &world.shared.lanes[owner].answers[at];
            assert_eq!(slot.phase(), Phase::Queued, "still the thread's");
            build_answer(&mut workshop, &world.shared, &world.shared.lanes[owner], slot);
            pass_on(&world.shared.lanes[owner], slot);
        }
        if admitted.is_none()
            && tick >= leaves
            && let Poll::Ready(outcome) = answered(&world.shared.gates[1])
        {
            let Outcome::Admitted { seat, .. } = outcome else { panic!("the stranger is let in: {outcome:?}") };
            assert_eq!(seat, 1);
            admitted = Some(usize::try_from(tick - leaves).expect("few"));
        }
        seen.push(Seen {
            actors: world.sim.actors.iter().map(|(handle, actor)| (handle, actor.state)).collect(),
            ground: world.sim.store.voxel(ground).block(),
            characters: world.saved_characters(),
            admitted,
        });
    }
    assert!(admitted.is_some(), "the stranger is let in");
    // What is still on its way to the network's side is the gone client's, which it passes on unsent.
    for slot in &world.shared.lanes[1].answers {
        if slot.phase() == Phase::Deliver {
            assert!(slot.is_dropped(), "an answer of the first is not sent to the second");
            slot.pass_to(Phase::Done);
        }
    }
    world.step();
    assert!(world.shared.lanes[1].answers.iter().all(|slot| slot.phase() == Phase::Free), "every slot comes back");
    let buffers = world.shared.options.content.capacity.chunk_answers_in_flight as usize;
    assert_eq!(world.sim.clients[1].free_chunk_buffers.len(), buffers, "and every lent buffer");
    seen
}

#[test]
fn a_replay_with_an_answer_under_way_gives_the_same_world_whenever_the_thread_finishes_it() {
    let (early, late) = (replayed(false), replayed(true));
    assert_ne!(early[0].actors[0].1.position, early[23].actors[0].1.position, "and a player walks");
    for (tick, (early, late)) in early.iter().zip(&late).enumerate() {
        assert_eq!(late, early, "after tick {tick} of the replay");
    }
}

/// The gates are asked in an order that starts at `tick % gates`.
fn comes_before(gates: usize, tick: u64, first: usize, other: usize) -> bool {
    let start = usize::try_from(tick).expect("few") % gates;
    (first + gates - start) % gates < (other + gates - start) % gates
}

#[test]
fn a_second_join_keeps_the_seat_and_character_from_a_newcomer_whose_gate_comes_first() {
    const NEWCOMER_GATE: usize = 0;
    const AGAIN_GATE: usize = 1;
    let mut world = World::new(|content| {
        content.capacity.players = 1;
        content.capacity.characters = 1;
        content.capacity.pending_joins = 3;
    });
    assert_eq!(world.join(AGAIN_GATE, A), 0);
    world.step_to(5);
    let leaves = world.tick + 1;
    for tick in [leaves, leaves + 1] {
        assert!(comes_before(3, tick, NEWCOMER_GATE, AGAIN_GATE), "the newcomer is asked first on tick {tick}");
    }
    world.claim(AGAIN_GATE, A);
    world.claim(NEWCOMER_GATE, STRANGER);
    world.shared.lanes[0].leave();
    world.step();
    world.step();
    assert!(world.sim.characters.find(A).is_some(), "the character is not replaced");
    assert_eq!(world.sim.characters.find(STRANGER), None, "the newcomer is not let in");
    assert_eq!(world.admitted(AGAIN_GATE), Some(0), "the player is let in again");
    assert_eq!(answered(&world.shared.gates[NEWCOMER_GATE]), Poll::Ready(Outcome::Full(Full::Seats)));
}

#[test]
fn of_two_seats_held_the_longer_held_takes_the_slot_that_comes_free() {
    let mut world = World::new(|content| {
        content.capacity.players = 2;
        content.capacity.actors = 2;
        content.capacity.characters = 2;
        content.capacity.pending_joins = 2;
    });
    let hold = world.hold_ticks();
    assert_eq!(world.join(0, A), 0);
    assert_eq!(world.join(0, B), 1);
    // The second to leave is asked first on the tick the first one's slot comes free.
    let mut leaves = world.tick + 1;
    while !comes_before(2, leaves + hold + 1, 0, 1) {
        world.step();
        leaves += 1;
    }
    world.claim(1, A);
    world.shared.lanes[0].leave();
    world.step();
    world.step_to(leaves + hold + 1);
    assert_eq!(world.admitted(1), None, "no slot is free yet");
    world.claim(0, B);
    world.shared.lanes[1].leave();
    world.step();
    assert_eq!(world.admitted(1), Some(0), "the one held longest has the slot");
    assert_eq!(world.admitted(0), None, "and the other waits for theirs");
    for _ in 0..hold {
        world.step();
        assert_eq!(world.admitted(0), None);
    }
    world.step();
    assert_eq!(world.admitted(0), Some(1));
}

/// A join given up, as the network task gives it up between two ticks.
fn give_up(gate: &Gate) {
    let given = pin!(gate.give_up()).poll(&mut Context::from_waker(Waker::noop()));
    assert_eq!(given, Poll::Ready(None), "the join was waiting");
}

/// One seat, one actor's slot, and a player who leaves it while knocking at two gates, the first of them
/// `gives_up` halfway through the wait or not. Returns which of the two is let in when the slot comes free.
fn rejoin_through_two_gates(gives_up: bool) -> [bool; 2] {
    let mut world = World::new(|content| {
        content.capacity.players = 1;
        content.capacity.actors = 1;
        content.capacity.pending_joins = 2;
    });
    let hold = world.hold_ticks();
    assert_eq!(world.join(0, A), 0);
    let mut leaves = world.tick + 1;
    while !comes_before(2, leaves + hold + 1, 0, 1) {
        world.step();
        leaves += 1;
    }
    world.claim(0, A);
    world.claim(1, A);
    world.shared.lanes[0].leave();
    world.step();
    world.step_to(leaves + hold / 2);
    if gives_up {
        give_up(&world.shared.gates[0]);
    }
    world.step_to(leaves + hold + 1);
    assert!(world.sim.clients[0].seat != Seat::Vacant, "the seat is held while one of the two knocks");
    let taken = || world.shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).seats_taken;
    assert_eq!(taken(), 1, "a held seat counts as taken");
    world.step();
    let taken = world.shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).seats_taken;
    assert_eq!(taken, 1, "and is counted once when its player is back");
    [0, 1].map(|gate| !(gives_up && gate == 0) && world.admitted(gate).is_some())
}

#[test]
fn two_gates_of_one_player_let_one_in_and_the_hold_lasts_while_either_knocks() {
    assert_eq!(rejoin_through_two_gates(false), [true, false], "the first in the gates' order");
    assert_eq!(rejoin_through_two_gates(true), [false, true], "the one still knocking");
}

#[test]
fn a_join_given_up_holds_nothing_on_the_next_tick_and_passes_its_hold_to_nobody() {
    const OTHER_GATE: usize = 1;
    const THIRD_GATE: usize = 2;
    let mut world = World::new(|content| {
        content.capacity.players = 2;
        content.capacity.actors = 4;
        content.capacity.characters = 3;
        content.capacity.pending_joins = 3;
    });
    let hold = world.hold_ticks();
    let mob = |world: &mut World| world.sim.spawn_mob(&world.shared, hunter(), 40, 0, 0.0).expect("room").handle;
    assert_eq!(world.join(0, A), 0);
    assert_eq!(world.join(0, B), 1);
    let (_, second_mob) = (mob(&mut world), mob(&mut world));

    // The first player leaves and waits for a slot: theirs is held back and the mobs hold the others.
    let leaves = world.tick + 1;
    world.claim(OTHER_GATE, A);
    world.claim(THIRD_GATE, STRANGER);
    world.shared.lanes[0].leave();
    let free = leaves + hold + 1;
    while world.tick + 1 < free {
        // On the last tick of the wait one mob goes, which makes room for a mob, and its slot is held back.
        if world.tick + 2 == free {
            world.sim.actors.begin_tick(free - 1);
            world.sim.despawn_mob(second_mob).expect("the mob");
        }
        world.step();
        assert_eq!(world.admitted(OTHER_GATE), None, "waiting");
        world.refused_and_back(THIRD_GATE, STRANGER);
    }

    // They give up; the second player takes their gate, and leaves on that tick too.
    give_up(&world.shared.gates[OTHER_GATE]);
    world.claim(OTHER_GATE, B);
    world.shared.lanes[1].leave();
    let spawn = Request::SpawnMob { kind: hunter(), x: 40, z: 0, heading_deg: 0.0 };
    let ids = world.shared.desk.enqueue_batch_for_test(&[spawn]);
    world.step();
    let replies = world.shared.desk.take_replies_for_test(&ids);
    assert!(matches!(replies[0], Reply::SpawnMob(Ok(_))), "nothing is held for the one who gave up: {replies:?}");
    assert!(world.sim.clients[0].seat == Seat::Vacant, "the hold is over and passes to nobody");
    assert!(world.sim.clients[1].seat == Seat::Held { player: B, since: free }, "the second has one of their own");
    assert_eq!((world.admitted(OTHER_GATE), world.admitted(THIRD_GATE)), (None, None));

    // The mob's slot comes free for the one held, and then their own for the third.
    world.step_to(free + hold);
    world.step();
    assert_eq!((world.admitted(OTHER_GATE), world.admitted(THIRD_GATE)), (Some(1), None));
    world.step();
    assert_eq!(world.admitted(THIRD_GATE), Some(0), "the third is let in as soon as there is room");
}

#[test]
fn the_desk_is_refused_as_held_while_a_seat_is_held_after_its_other_refusals() {
    let mut world = World::new(|content| {
        content.capacity.players = 1;
        content.capacity.actors = 2;
        content.world.desk_requests_per_tick = 128;
    });
    let hold = world.hold_ticks();
    let hunter = hunter();
    assert_eq!(world.join(0, A), 0);
    let mob = world.sim.spawn_mob(&world.shared, hunter, 40, 0, 0.0).expect("room for one mob").handle;
    let leaves = world.tick + 1;
    world.claim(0, A);
    world.shared.lanes[0].leave();
    world.step();
    world.step_to(leaves + hold + 1);
    assert_eq!(world.admitted(0), None, "waiting");

    let spawn = |kind| Request::SpawnMob { kind, x: 40, z: 0, heading_deg: 0.0 };
    let player = world.shared.options.habitus_table.player_kind();
    let batch = [spawn(hunter), Request::DespawnMob { handle: mob }, spawn(hunter), spawn(player)];
    let before = world.shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).spawns_held;
    let ids = world.shared.desk.enqueue_batch_for_test(&batch);
    world.step();
    let replies = world.shared.desk.take_replies_for_test(&ids);
    assert!(matches!(replies[0], Reply::SpawnMob(Err(SpawnMobError::NoRoom))), "{replies:?}");
    assert!(matches!(replies[1], Reply::DespawnMob(Ok(()))), "{replies:?}");
    assert!(matches!(replies[2], Reply::SpawnMob(Err(SpawnMobError::Held))), "{replies:?}");
    assert!(matches!(replies[3], Reply::SpawnMob(Err(SpawnMobError::PlayersKind))), "{replies:?}");
    let after = world.shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).spawns_held;
    assert_eq!(after - before, 1, "only the refusal as held is counted");
    assert_eq!(world.admitted(0), Some(0), "and the player is let in with the slot the desk did not get");
}

/// The cracks a client back in the seat it left is told, tick by tick, `told_before` saying whether it had been
/// told of the damaged block before it left.
fn cracks_after_rejoining(told_before: bool) -> Vec<Vec<Vec<u8>>> {
    let mut options = test_options(|content| {
        content.capacity.players = 1;
        content.capacity.actors = 1;
    });
    customize_hunter(&mut options, |kind| {
        kind.bash = Some(BashContent { strength: 40, interval_s: 0.2, windup_s: 0.1 });
    });
    let mut world = World::of(&options);
    let hold = world.hold_ticks();
    assert_eq!(world.join(0, A), 0);
    while !world.sim.residency.is_settled() {
        world.step();
    }
    let (at, _) = world.break_below(0);
    let toughness = Some(Toughness { threshold: 0, durability: 100 });
    let ran = world.sim.ran;
    let damage = &mut world.sim.bashing.as_mut().expect("the hunter bashes").damage;
    assert_eq!(damage.hit(at, 40, toughness, ran), crate::sim::damage::Hit::Damaged);
    let chunk = Want::Chunk { pos: at.chunk(), full: true };
    let cracks = |world: &mut World| {
        world.tick += 1;
        world.sim.run_tick(&world.shared, world.tick);
        let mut cracks = Vec::new();
        while let Some(datagram) = world.shared.lanes[0].outbox.pop() {
            if matches!(Message::decode(datagram.as_slice()), Some(Message::Cracks { .. })) {
                cracks.push(datagram.as_slice().to_vec());
            }
        }
        cracks
    };
    if told_before {
        assert!(world.shared.lanes[0].wants.push(chunk));
    }
    let told = (0..8).map(|_| cracks(&mut world)).filter(|cracks| !cracks.is_empty()).count();
    assert_eq!(told > 0, told_before, "what the client was told before leaving");

    // Back on a tick without a turn, just after a choice, so that a turn comes before the next one.
    let back_on = |leaves: u64| leaves + hold;
    while back_on(world.tick + 1) % 8 != 1 {
        world.step();
    }
    let leaves = world.tick + 1;
    world.claim(0, A);
    world.shared.lanes[0].leave();
    world.step();
    world.step_to(leaves + hold + 1);
    world.step();
    assert_eq!(world.admitted(0), Some(0));
    let ran = world.sim.ran - 1;
    assert!(!crate::sim::cracks::has_turn(0, ran) && ran % 8 == 1, "admitted on tick {ran} of the run");
    assert!(world.shared.lanes[0].wants.push(chunk));
    (0..16).map(|_| cracks(&mut world)).collect()
}

#[test]
fn a_client_back_in_its_held_seat_is_told_cracks_as_one_never_told_of_any() {
    let (told, never) = (cracks_after_rejoining(true), cracks_after_rejoining(false));
    assert!(never.iter().any(|tick| !tick.is_empty()), "cracks are told after rejoining");
    assert!(never[0].is_empty(), "none before the next choice");
    for (tick, (told, never)) in told.iter().zip(&never).enumerate() {
        assert_eq!(told, never, "{tick} ticks after the client follows the chunk again");
    }
}
