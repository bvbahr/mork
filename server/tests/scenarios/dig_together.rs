//! Three players dig and build at once on the new ground, where chunks meet: every build lands whole or not at
//! all, every client holds the server's voxels and draws the ground they make, and the ground is there after a
//! restart. The builds of a round are sent at about the same time; that three of one tick are taken one after
//! another is a sim test's to show (`server/src/sim/torn_build_tests.rs`).

use crate::support::{self, Player, ScriptedClient, Server, settle_chunks, wait_for};
use mork_capi::state::{MorkConnState, MorkWalkOutcome};
use mork_core::build::{self, Build, Denied, EditPlan};
use mork_core::content::MorkHabitus;
use mork_core::movement::facets::{self, ChunkGround};
use mork_core::movement::{ActorState, MoveInput};
use mork_core::net::LinkConditions;
use mork_core::net::trust::Credential;
use mork_core::replica::MorkViewDistance;
use mork_core::session::MorkSessionSpec;
use mork_core::world::codec::chunk_hash;
use mork_core::world::ground::{TestSquares, generate_map_chunk, voxel_mark};
use mork_core::world::map::square_of;
use mork_core::world::plants::ColumnPlants;
use mork_core::world::store::ChunkState;
use mork_core::world::voxel::Voxel;
use mork_core::world::{Blocks, ChunkPos, ColumnPos, VoxelPos};
use mork_test_support::Scratch;
use mork_test_support::wall::HangGuard;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Duration;

const TICK_HZ: u32 = 30;
/// A chunk's edge in voxels.
const EDGE: i32 = 1 << mork_core::world::coords::SHIFT;
const PLAYERS: usize = 3;
/// The voxels between the players' spawns along x.
const SPACING: i32 = 4;
/// How far in front of the place the players stand, along z.
const BACK: i32 = 5;
const SPEC: MorkSessionSpec = MorkSessionSpec {
    squares: 0,
    square_buildings: 0,
    square_doors: 0,
    resident_chunks: 27,
    spare_slots: 8,
    actors: 0,
    remote_actors: 4,
    columns: 25,
    mesh_pages: 1024,
    predicted_builds: 8,
    predicted_slots: 8,
};

/// Chunks as held: their voxels, the ground the voxels make, and their versions.
#[derive(Clone, Default)]
struct Model(HashMap<ChunkPos, Held>);

#[derive(Clone)]
struct Held {
    blocks: Box<Blocks>,
    ground: ChunkGround,
    version: u32,
}

impl facets::Ground for Model {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        self.0.get(&at).map(|held| &held.ground)
    }
}

impl Model {
    fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
        self.0.get(&at.chunk()).map(|held| held.blocks[at.index()])
    }

    /// What `build` of the player at `actor` does to this ground, by the rule the server and the clients share.
    fn plan(
        &self,
        habitus: &MorkHabitus,
        actors: &[ActorState],
        actor: usize,
        build: Build,
    ) -> Result<EditPlan, Denied> {
        let table = support::shared().table();
        let actors_of = actors.iter().map(|state| (habitus, state));
        build::plan_faceted(habitus, &table, build, &actors[actor], self, |at| self.voxel(at), actors_of)
    }

    /// Writes `plan`; the chunks it changed.
    fn apply(&mut self, plan: &EditPlan) -> BTreeSet<ChunkPos> {
        let table = support::shared().table();
        let mut changed = BTreeSet::new();
        for edit in plan.iter() {
            let held = self.0.get_mut(&edit.at.chunk()).expect("a plan writes held chunks");
            if held.blocks[edit.at.index()] == edit.voxel {
                continue;
            }
            held.blocks[edit.at.index()] = edit.voxel;
            let [x, y, z] = local(edit.at);
            held.ground.set_mark([x, y, z], voxel_mark(edit.voxel, &table));
            held.version += 1;
            changed.insert(edit.at.chunk());
        }
        changed
    }

    fn state(&self, at: ChunkPos) -> ChunkState {
        let held = &self.0[&at];
        ChunkState { version: held.version, hash: chunk_hash(held.blocks.iter().copied()) }
    }
}

/// `at` within its chunk, as `[x, y, z]`.
fn local(at: VoxelPos) -> [usize; 3] {
    let low = at.chunk().voxel(0);
    [at.x - low.x, at.y - low.y, at.z - low.z].map(|part| usize::try_from(part).expect("within the chunk"))
}

fn chunks_of(plan: &EditPlan) -> BTreeSet<ChunkPos> {
    plan.iter().map(|edit| edit.at.chunk()).collect()
}

/// The columns of chunks `plan` writes in.
fn columns_of(plan: &EditPlan) -> BTreeSet<[i32; 2]> {
    chunks_of(plan).iter().map(|at| [at.x, at.z]).collect()
}

/// The generated ground round the spawn, made chunk by chunk as it is read.
struct Generated {
    squares: TestSquares,
    model: Model,
}

impl Generated {
    fn new(seed: u64) -> Self {
        let map = support::shared().map().expect("the set has a map");
        Self { squares: TestSquares::new(map, seed), model: Model::default() }
    }

    fn make(&mut self, at: ChunkPos) {
        if self.model.0.contains_key(&at) {
            return;
        }
        let shared = support::shared();
        let square = square_of(at);
        self.squares.make(square);
        let squares = &self.squares;
        let mut blocks = Box::new([Voxel::CLEARED; mork_core::world::coords::VOLUME]);
        let ground = squares.read(square, |built| {
            generate_map_chunk(
                &shared.worldgen(),
                &shared.table(),
                squares.map(),
                built,
                squares.seed(),
                at,
                &mut blocks,
            )
        });
        self.model.0.insert(at, Held { blocks, ground, version: 0 });
    }

    fn plants(&mut self, column: ColumnPos) -> usize {
        let rules = support::shared().plants().expect("the set has plants");
        let square = square_of(column.key());
        self.squares.make(square);
        let squares = &self.squares;
        squares.read(square, |built| ColumnPlants::of(squares.map(), &rules, built, squares.seed(), column, 0).count())
    }

    /// The highest voxel of the column at `x`, `z` whose middle the ground fills.
    fn top(&mut self, x: i32, z: i32) -> Option<i32> {
        (-16..48).rev().find(|&y| {
            let at = VoxelPos::new(x, y, z);
            self.make(at.chunk());
            self.model.0[&at.chunk()].ground.filled(local(at))
        })
    }
}

/// Where four columns of chunks meet, on the ground: the voxel edge at `x`, `z`, and the lowest and highest of the
/// ground's top voxels round it.
#[derive(Clone, Copy, Debug)]
struct Place {
    x: i32,
    z: i32,
    low: i32,
    high: i32,
}

/// The corner of chunk columns nearest the spawn where the ground is natural, slants by a voxel or two over what
/// the players reach, has no plant about it, and has a voxel by the corner whose dig changes two chunks.
fn find_place(seed: u64, spawn: [i32; 2]) -> Place {
    let mut ground = Generated::new(seed);
    let home = spawn.map(|v| v.div_euclid(EDGE));
    let mut corners: Vec<[i32; 2]> =
        (-12..=12).flat_map(|i| (-12..=12).map(move |k| [home[0] + i, home[1] + k])).collect();
    corners.sort_by_key(|&[i, k]| ((i - home[0]).pow(2) + (k - home[1]).pow(2), i, k));
    corners
        .into_iter()
        .find_map(|[i, k]| suits(&mut ground, i, k))
        .expect("a corner of natural slanted ground near the spawn")
}

fn suits(ground: &mut Generated, i: i32, k: i32) -> Option<Place> {
    let table = support::shared().table();
    let (x, z) = (i * EDGE, k * EDGE);
    let (mut low, mut high) = (i32::MAX, i32::MIN);
    for at_x in x - 6..=x + 5 {
        for at_z in z - BACK - 1..=z + 3 {
            let top = ground.top(at_x, at_z)?;
            (low, high) = (low.min(top), high.max(top));
            let voxel = ground.model.voxel(VoxelPos::new(at_x, top, at_z))?;
            if voxel_mark(voxel, &table).is_some() {
                return None;
            }
        }
    }
    if !(1..=2).contains(&(high - low)) {
        return None;
    }
    if (i - 1..=i).any(|cx| (k - 1..=k).any(|cz| ground.plants(ColumnPos { x: cx, z: cz }) > 0)) {
        return None;
    }
    let mut spans = false;
    // The voxels on both sides of the two edges that cross at the corner.
    let along_x = (x - 2..=x + 1).flat_map(|at_x| [(at_x, z - 1), (at_x, z)]);
    let along_z = (z - 2..=z + 1).flat_map(|at_z| [(x - 1, at_z), (x, at_z)]);
    for (at_x, at_z) in along_x.chain(along_z) {
        for y in low - 1..=high {
            // The chunks a dig's slivers may reach.
            let at = VoxelPos::new(at_x, y, at_z);
            for side in [[0, -1, 0], [-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1], [0, 1, 0]] {
                ground.make(VoxelPos::new(at.x + side[0], at.y + side[1], at.z + side[2]).chunk());
            }
            let model = &ground.model;
            let plan = build::expand_dig_faceted(at, &table, model, |at| model.voxel(at));
            spans |= plan.is_ok_and(|plan| chunks_of(&plan).len() > 1);
        }
    }
    spans.then_some(Place { x, z, low, high })
}

/// A build one player can make alone on the ground as it is, and what it then does.
#[derive(Clone, Copy)]
struct Choice {
    build: Build,
    plan: EditPlan,
}

impl Choice {
    fn at(&self) -> VoxelPos {
        self.build.at()
    }

    fn writes(&self) -> BTreeSet<[i32; 3]> {
        self.plan.iter().map(|edit| [edit.at.x, edit.at.y, edit.at.z]).collect()
    }

    fn shares(&self, other: &Self) -> bool {
        !self.writes().is_disjoint(&other.writes())
    }
}

/// The three players in the world, and what the test knows of it.
struct Scene {
    habitus: MorkHabitus,
    placed: mork_core::world::block::MorkBlockId,
    place: Place,
    /// The ground as the server has it.
    model: Model,
    /// The chunks every client wants and the server is asked about.
    watched: Vec<ChunkPos>,
    /// Where the players stand.
    actors: [ActorState; PLAYERS],
}

impl Scene {
    /// What `player` can build of the voxels round the place: the digs and the placings its eye reaches, each as
    /// the client aims it.
    fn choices(&self, client: &mut ScriptedClient, player: usize) -> (Vec<Choice>, Vec<Choice>) {
        let feet = self.actors[player].position;
        let eye = feet.moved([0.0, self.habitus.eye_height, 0.0]).expect("in the world");
        let Place { x, z, low, high } = self.place;
        let (mut digs, mut places) = (Vec::new(), Vec::new());
        let (mut dug, mut put) = (BTreeSet::new(), BTreeSet::new());
        for at_x in x - 3..=x + 2 {
            for at_z in z - 2..=z + 2 {
                for y in low - 1..=high + 1 {
                    let centre = mork_core::actors::position::MorkPosition::of_voxel_centre([at_x, y, at_z]);
                    for part in 0..27 {
                        let offset = [part % 3, part / 3 % 3, part / 9].map(|step: u8| f32::from(step) * 0.2 - 0.2);
                        let Some(aim) = client.aim(eye.to(&centre.moved(offset).expect("near"))) else { continue };
                        let dig = aim.mark.is_some().then(|| aim.breaking()).map(|build| (build, &mut dug, &mut digs));
                        let place = aim.placing(self.placed).map(|build| (build, &mut put, &mut places));
                        for (build, seen, choices) in dig.into_iter().chain(place) {
                            let at = build.at();
                            if !seen.contains(&[at.x, at.y, at.z])
                                && let Ok(plan) = self.model.plan(&self.habitus, &self.actors, player, build)
                            {
                                seen.insert([at.x, at.y, at.z]);
                                choices.push(Choice { build, plan });
                            }
                        }
                    }
                }
            }
        }
        (digs, places)
    }
}

/// What the server would make of a round's builds, taken in one order.
struct Judged {
    model: Model,
    breaks: u64,
    placings: u64,
    denied: Vec<u64>,
    /// The chunks each build that landed changed.
    landed: Vec<usize>,
}

fn judge(scene: &Scene, builds: &[Build; PLAYERS], order: [usize; PLAYERS]) -> Judged {
    let mut judged = Judged {
        model: scene.model.clone(),
        breaks: 0,
        placings: 0,
        denied: vec![0; Denied::all().len()],
        landed: Vec::new(),
    };
    for player in order {
        match judged.model.plan(&scene.habitus, &scene.actors, player, builds[player]) {
            Ok(plan) => {
                judged.landed.push(judged.model.apply(&plan).len());
                match builds[player] {
                    Build::Place { .. } => judged.placings += 1,
                    _ => judged.breaks += 1,
                }
            }
            Err(reason) => judged.denied[reason.index()] += 1,
        }
    }
    judged
}

const ORDERS: [[usize; PLAYERS]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];

/// What a round's builds did.
struct Round {
    landed: Vec<usize>,
    /// The placings the server applied.
    placings: u64,
    denied: u64,
    /// The server ticks the builds were stamped for, by player.
    stamps: [u64; PLAYERS],
}

/// Sends one build of each player at about the same time, none knowing of another's, and judges what the server did:
/// its counts and every watched chunk must be those of the three builds taken whole, or refused, in one of the
/// orders it may have taken them in.
fn play_round(
    server: &Server,
    clients: &mut [ScriptedClient; PLAYERS],
    scene: &mut Scene,
    builds: [Build; PLAYERS],
    what: &str,
) -> Round {
    let before = server.stats();
    let heard = clients.each_mut().map(|client| client.view().clock_tick);
    for (client, heard) in clients.iter_mut().zip(heard) {
        client.pump_until("a fresh clock tick to build on", |view| view.clock_tick > heard);
    }
    // Nothing pumps between these, so no build is made knowing of another's.
    let mut stamps = [0; PLAYERS];
    for ((client, build), stamp) in clients.iter_mut().zip(builds).zip(&mut stamps) {
        let walked = client.play_build(MoveInput::neutral(), build);
        assert_eq!(walked.outcome, MorkWalkOutcome::Sent, "{what}: a build was not sent");
        *stamp = walked.tick;
    }
    let taken = |stats: &mork_server::stats::ServerStats| {
        stats.breaks_applied + stats.placings_applied + stats.builds_ignored()
    };
    let after = wait_for(
        what,
        || {
            for client in clients.iter_mut() {
                let _ = client.view();
            }
            server.stats()
        },
        |stats| taken(stats) >= taken(&before) + PLAYERS as u64,
    );
    assert_eq!(taken(&after), taken(&before) + PLAYERS as u64, "{what}: a build is counted once");
    let states = support::read_together(&scene.watched, |&at| server.chunk_state(at));
    let denied: Vec<u64> = Denied::all()
        .iter()
        .map(|&reason| after.builds_denied[reason.index()] - before.builds_denied[reason.index()])
        .collect();
    let fits = |judged: &Judged| {
        judged.breaks == after.breaks_applied - before.breaks_applied
            && judged.placings == after.placings_applied - before.placings_applied
            && judged.denied == denied
            && scene.watched.iter().zip(&states).all(|(&at, &state)| judged.model.state(at) == state)
    };
    let judged = ORDERS.into_iter().map(|order| judge(scene, &builds, order)).find(fits).unwrap_or_else(|| {
        let differing: Vec<_> = ORDERS
            .into_iter()
            .map(|order| {
                let judged = judge(scene, &builds, order);
                let chunks: Vec<_> = scene
                    .watched
                    .iter()
                    .zip(&states)
                    .filter(|&(&at, &state)| judged.model.state(at) != state)
                    .map(|(&at, &state)| (at, state, judged.model.state(at)))
                    .collect();
                (order, judged.breaks, judged.placings, judged.denied, chunks)
            })
            .collect();
        panic!(
            "{what}: the server's ground is that of no order of the builds {builds:?}; the server applied {} breaks \
             and {} placings and denied {denied:?}; by order (chunk, the server's, the order's): {differing:?}",
            after.breaks_applied - before.breaks_applied,
            after.placings_applied - before.placings_applied,
        )
    });
    let placings = after.placings_applied - before.placings_applied;
    let round = Round { landed: judged.landed.clone(), placings, denied: denied.iter().sum(), stamps };
    scene.model = judged.model;
    let [a, b, c] = clients;
    settle_chunks(server, &mut [a, b, c], &scene.watched, what);
    for client in clients.iter_mut() {
        let guard = HangGuard::start();
        while client.drawn_checks().expect("a session").shown_slots_in_use != 0 {
            guard.check("the shown slots to be given back");
            let _ = client.view();
        }
        assert_eq!(client.view().prediction.pending_builds, 0, "{what}: a build pends");
    }
    round
}

/// Joins `players`, each to its seat in turn, and waits until each holds the watched chunks and stands.
fn join(
    server: &Server,
    players: &[Player; PLAYERS],
    links: [Option<LinkConditions>; PLAYERS],
    centre: ChunkPos,
    watched: &[ChunkPos],
) -> ([ScriptedClient; PLAYERS], [ActorState; PLAYERS]) {
    let mut clients: [ScriptedClient; PLAYERS] = std::array::from_fn(|seat| {
        let mut client = ScriptedClient::start_holding_nothing(&players[seat], links[seat]);
        client.load_actors();
        client.connect(server.local_addr());
        client
    });
    for client in &mut clients {
        client.pump_until("the server's key or its content", |view| {
            matches!(view.state, MorkConnState::Trusting | MorkConnState::AwaitingContent)
        });
        if client.view().state == MorkConnState::Trusting {
            client.trust(true);
        }
    }
    for client in &mut clients {
        client.finish_join();
        assert_eq!(client.view().state, MorkConnState::Connected, "the server declined a join");
        client.begin_world(&SPEC);
        client.look_from(centre, MorkViewDistance::cube(1));
    }
    for client in &mut clients {
        client.stepping();
        client.pump_until("to stand", |view| {
            view.player.grounded != 0 && view.player.velocity.iter().all(|part| part.abs() < 1e-3)
        });
    }
    let [a, b, c] = &mut clients;
    settle_chunks(server, &mut [a, b, c], watched, "the joined players to hold the ground");
    let actors = clients
        .each_mut()
        .map(|client| ActorState { position: client.player().told_position, ..ActorState::default() });
    (clients, actors)
}

/// The server's ground: the voxels a client holds, which are the server's by their hashes, on the nodes the
/// generator gives.
fn server_model(server: &Server, client: &mut ScriptedClient, watched: &[ChunkPos]) -> Model {
    let table = support::shared().table();
    let mut generated = Generated::new(server.terrain_seed());
    let mut model = Model::default();
    for &at in watched {
        generated.make(at);
        let mut held = generated.model.0[&at].clone();
        held.blocks = client.held_blocks(at).expect("settled");
        for (index, &voxel) in held.blocks.iter().enumerate() {
            held.ground.set_mark(local(at.voxel(index)), voxel_mark(voxel, &table));
        }
        held.version = server.chunk_state(at).version;
        model.0.insert(at, held);
    }
    model
}

/// Digs over the corner: the first changes more than one chunk, and the third digs the same; the second digs beside
/// it, what overlaps it.
fn digs_over_the_corner(server: &Server, clients: &mut [ScriptedClient; PLAYERS], scene: &mut Scene) -> Round {
    let [first, second, third] = [0, 1, 2].map(|player| scene.choices(&mut clients[player], player).0);
    let (a, b, c) = first
        .iter()
        .filter(|a| chunks_of(&a.plan).len() > 1)
        .filter_map(|a| {
            let c = third.iter().find(|c| c.at() == a.at())?;
            let mut after_a = scene.model.clone();
            after_a.apply(&a.plan);
            let beside = |b: &&Choice| {
                let (one, other) = (b.at(), a.at());
                (one.x - other.x).abs() + (one.y - other.y).abs() + (one.z - other.z).abs() == 1
            };
            // What the first writes, or what it leaves of the dig's own plan.
            let overlaps =
                |b: &&Choice| b.shares(a) || after_a.plan(&scene.habitus, &scene.actors, 1, b.build) != Ok(b.plan);
            let b = second.iter().filter(beside).filter(overlaps).max_by_key(|b| chunks_of(&b.plan).len())?;
            Some((*a, *b, *c))
        })
        .max_by_key(|(a, ..)| (columns_of(&a.plan).len(), chunks_of(&a.plan).len()))
        .expect(
            "a dig at the corner that changes two chunks, that two players reach, with one beside that overlaps it",
        );
    play_round(server, clients, scene, [a.build, b.build, c.build], "digs over the corner")
}

/// A placing and a dig that write one voxel, and a second placing where the first one goes.
fn a_dig_against_a_placing(server: &Server, clients: &mut [ScriptedClient; PLAYERS], scene: &mut Scene) -> Round {
    let places = scene.choices(&mut clients[0], 0).1;
    let digs = scene.choices(&mut clients[1], 1).0;
    let others = scene.choices(&mut clients[2], 2).1;
    let (a, b, c) = places
        .iter()
        .find_map(|a| {
            let b = digs.iter().find(|b| b.shares(a))?;
            let c = others.iter().find(|c| c.at() == a.at())?;
            Some((*a, *b, *c))
        })
        .expect("a placing that a dig contests and another player can make too");
    play_round(server, clients, scene, [a.build, b.build, c.build], "a dig against a placing")
}

/// Digs side by side across the edge of two chunks, and one out of reach, which is refused in every order.
fn digs_across_the_edge(server: &Server, clients: &mut [ScriptedClient; PLAYERS], scene: &mut Scene) -> Round {
    let place = scene.place;
    let across = |digs: &[Choice], x: i32| {
        *digs
            .iter()
            .filter(|choice| choice.at().x == x && choice.at().z != place.z && choice.at().z != place.z - 1)
            .max_by_key(|choice| (chunks_of(&choice.plan).len(), choice.at().z))
            .expect("a dig at the edge")
    };
    let a = across(&scene.choices(&mut clients[0], 0).0, place.x - 1);
    let b = across(&scene.choices(&mut clients[1], 1).0, place.x);
    play_round(server, clients, scene, [a.build, b.build, out_of_reach(a.build)], "digs across the edge")
}

/// `dig`, two chunks farther along z with the same look: out of reach, and refused whenever it is taken.
fn out_of_reach(dig: Build) -> Build {
    let Build::Break { at, look } = dig else { panic!("a dig is a break") };
    Build::Break { at: VoxelPos::new(at.x, at.y, at.z + 2 * EDGE), look }
}

/// A placing that nothing contests, over the edge of chunks, beside two digs out of reach: it lands in every
/// order.
fn a_placing_nobody_contests(server: &Server, clients: &mut [ScriptedClient; PLAYERS], scene: &mut Scene) -> Round {
    let a = scene
        .choices(&mut clients[0], 0)
        .1
        .into_iter()
        .max_by_key(|choice| chunks_of(&choice.plan).len())
        .expect("a placing by the corner");
    assert!(chunks_of(&a.plan).len() > 1, "no placing over an edge: {:?}", a.build);
    let [b, c] = [1, 2].map(|player| {
        let digs = scene.choices(&mut clients[player], player).0;
        out_of_reach(digs.first().expect("a dig").build)
    });
    play_round(server, clients, scene, [a.build, b, c], "a placing nobody contests")
}

/// Every client holds the model's voxels, voxel for voxel, in each of `chunks`, and draws the ground they make.
fn holds_the_ground(clients: &mut [ScriptedClient; PLAYERS], model: &Model, chunks: &[ChunkPos], when: &str) {
    for (seat, client) in clients.iter_mut().enumerate() {
        for &at in chunks {
            let held = client.held_blocks(at).expect("held");
            let differs = (0..held.len()).find(|&index| held[index] != model.0[&at].blocks[index]);
            assert_eq!(differs.map(|index| at.voxel(index)), None, "{when}: player {seat} holds other voxels");
            let drawn = client.drawn_ground(at).expect("held");
            assert!(drawn == model.0[&at].ground, "{when}: player {seat} draws other ground in {at:?}");
        }
    }
}

#[test]
#[ignore = "in the named suite (mise run suite-named): it takes about 10 s, and the suite has no room"]
fn three_players_dig_and_build_where_chunks_meet_and_it_lasts() {
    support::choose_content("new-ground");
    let content = support::server_content();
    let seed = content.world.terrain_seed;
    let place = find_place(seed, [content.players.spawn_x, content.players.spawn_z]);
    let lay = move |mut content: mork_core::content::ServerContent| {
        content.world.mobs.clear();
        content.players.spawn_x = place.x - SPACING;
        content.players.spawn_z = place.z - BACK;
        content.players.spawn_spacing_voxels = SPACING;
        content
    };
    let (key, data) = (Credential::generate(), Arc::new(Scratch::new("dig-together")));
    let server = support::restartable_with(TICK_HZ, &key, data.clone(), lay);
    let players: [Player; PLAYERS] = std::array::from_fn(|_| Player::new());
    let centre = ChunkPos::new(place.x.div_euclid(EDGE), place.high.div_euclid(EDGE), place.z.div_euclid(EDGE));
    let watched: Vec<ChunkPos> = (-1..=1)
        .flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| (x, y, z))))
        .map(|(x, y, z)| ChunkPos::new(centre.x + x, centre.y + y, centre.z + z))
        .collect();
    // The third's link holds back and drops what it sends.
    let links = [None, None, LinkConditions::new(Duration::from_millis(60), 0.1, 3)];
    let (mut clients, actors) = join(&server, &players, links, centre, &watched);

    let model = server_model(&server, &mut clients[0], &watched);
    let mut scene =
        Scene { habitus: support::player_habitus(), placed: support::placed_block(), place, model, watched, actors };
    let fetched = clients.each_mut().map(|client| client.view().world.refetches);
    let rounds = [
        digs_over_the_corner(&server, &mut clients, &mut scene),
        a_dig_against_a_placing(&server, &mut clients, &mut scene),
        digs_across_the_edge(&server, &mut clients, &mut scene),
        a_placing_nobody_contests(&server, &mut clients, &mut scene),
    ];
    for round in &rounds {
        println!(
            "stamped for ticks {:?}: {} refused, landed changing {:?} chunks",
            round.stamps, round.denied, round.landed
        );
    }
    assert!(rounds.iter().any(|round| round.landed.iter().any(|&chunks| chunks > 1)), "no build spanned chunks");
    assert!(rounds.iter().all(|round| round.denied > 0), "a round refused nothing");
    // The last round's, whose block no later build takes away: it is among what is compared after the restart.
    assert_eq!(rounds[3].placings, 1, "the placing nobody contests did not land");

    let touched: Vec<ChunkPos> = scene.watched.iter().copied().filter(|at| scene.model.0[at].version > 0).collect();
    let corner = [place.x.div_euclid(EDGE), place.z.div_euclid(EDGE)];
    for [x, z] in [[1, 1], [1, 0], [0, 1], [0, 0]].map(|[i, k]| [corner[0] - i, corner[1] - k]) {
        assert!(
            touched.iter().any(|at| (at.x, at.z) == (x, z)),
            "no build changed column ({x}, {z}) at the corner: {touched:?}"
        );
    }
    holds_the_ground(&mut clients, &scene.model, &touched, "after the builds");
    // Each client built its chunks from what it was told of the builds: none had to fetch one again. One that
    // applied an edit wrongly fetches the chunk and ends with the right ground, which only this count shows.
    assert_eq!(
        clients.each_mut().map(|client| client.view().world.refetches),
        fetched,
        "a client fetched a chunk again: it applied a build wrongly, or a datagram to it was lost"
    );

    let stopped = support::read_together(&scene.watched, |&at| server.chunk_state(at));
    server.stop();
    drop(clients);
    let server = support::restartable_with(TICK_HZ, &key, data, lay);
    let (mut clients, _) = join(&server, &players, [None; PLAYERS], centre, &scene.watched);
    let restarted = support::read_together(&scene.watched, |&at| server.chunk_state(at));
    for ((&at, before), after) in scene.watched.iter().zip(stopped).zip(restarted) {
        assert_eq!(after, before, "the chunk {at:?} is not as it was before the stop");
    }
    holds_the_ground(&mut clients, &scene.model, &touched, "after the restart");
}
