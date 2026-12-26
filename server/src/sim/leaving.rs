//! Players leaving and joining again: what happens in the world is the tick's to decide, whatever the generation
//! threads do (`.work`, task/leave-and-rejoin).

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use mork_core::build::{Look, eyes, judge};
use mork_core::movement::MoveInput;
use mork_core::net::server::Input;

use super::*;
use crate::block::{Block, test_options};
use crate::characters::{Character, SavedCharacters};
use crate::gate::{Gate, Outcome};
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
        let options = test_options(tune);
        let Block { shared, sim, .. } = Block::allocate(&options, &[], &[]);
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
