//! The squares of the map under the server's own load (task/square-table, DESIGN.md point 6): whether the squares'
//! threads keep the pace while the server does all it does today. A server of the `new-ground` set, the base set on the
//! new ground, where the server has its table of squares, with a map and a flight through blocks of 20 m/s, holds
//! eight characters and 248 wandering mobs, each at a corner of four squares of its own, found before the passes
//! by what the squares take. The mobs' squares are there as the server starts. After 10 s eight light clients ask
//! to join on one tick, 32 squares that go out at the full pace. The gate lets each in as its squares come, and from then on it asks for the whole view the
//! content gives a player, round where the server has it, without end, so the last squares are made
//! beside the first clients' chunks. A second after the last is in they fly off, for 20 s and until no square waits. Each pass has a server and a save of its own. The
//! six limits are printed as verdicts and nothing is asserted on them: the run is judged on the reference machine.
//! A pass in which the load fell short, or whose scene is not the one described, is no pass: it is printed and run
//! again, at most five times in a run, and the run fails where it has not measured its passes.
//! `MORK_SQUARE_ASKER` names the case: `base`, the eight as above and the default, or one where the first asks
//! for `nothing`, for chunks `far` apart, or for its `own` view anew without end, the last two as fast as its
//! stream takes them. Every case tells the asker's figures apart from the other seven's.
//! `MORK_SQUARE_PASSES` shortens a run by hand. One run a process, by name through `scripts/world.sh`:
//! `--ignored --exact square_table::bench`.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use mork_core::content::{MobSpawnContent, ServerContent};
use mork_core::net::test_peers;
use mork_core::net::trust::Credential;
use mork_core::replica::MorkViewDistance;
use mork_core::world::ground::TestSquares;
use mork_core::world::light::NO_TOP;
use mork_core::world::map::costliest::ROWS;
use mork_core::world::map::{Builder, List, Map, square_of_voxel};
use mork_core::world::store::ChunkStore;
use mork_server::stats::ServerStats;
use mork_test_support::Scratch;

use super::support;

#[path = "square_table/clients.rs"]
mod clients;
#[path = "square_table/log.rs"]
mod log;

use clients::{ASKER, Asks, Told};
use log::{DUE_AFTER, Edge, JOINED_WITHIN, Pass, Usage};

const PREFIX: &str = "square-table bench";
const HZ: u32 = 30;
const PASSES: usize = 5;
/// The most passes a run makes over again because they were none.
const AGAIN: usize = 5;
const PLAYERS: usize = 8;
const MOBS: usize = 248;
const MOB_KIND: &str = "mork.bestiary:zombie_1";
/// The side of a square, in voxels.
const SIDE: i64 = 2048;
/// The cores other processes may take before a pass that failed is void.
const OTHERS_AT_MOST: f64 = 0.5;

const BEFORE: Duration = Duration::from_secs(10);
/// Room for the stages of a pass, and how long one may take before it has not ended.
const STAGE_TICKS: u32 = 30 * 400;
const PASS_GUARD: Duration = Duration::from_secs(360);
/// The squares searched for corners: those within this many of the origin along each axis.
const SEARCHED: i64 = 32;

/// A corner of four squares, in squares, and what its four squares take together by the counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Corner {
    pub(super) x: i32,
    pub(super) z: i32,
    pub(super) weight: u64,
}

impl Corner {
    fn squares(self) -> [[i64; 2]; 4] {
        let (x, z) = (i64::from(self.x), i64::from(self.z));
        [[x - 1, z - 1], [x, z - 1], [x - 1, z], [x, z]]
    }

    fn voxel(self) -> [i32; 2] {
        [self.x, self.z].map(|at| i32::try_from(i64::from(at) * SIDE).expect("a corner within the world"))
    }
}

/// What a square takes a worker, in tenths of a nanosecond on the reference of map-squares' fit
/// (its step 6, `map_squares::pool`): each kind of work at its price.
fn weight(rows: [u32; ROWS]) -> u64 {
    let [places, ways, cuts, walls, covers, lone, _, looked, steps, links, tests, _, heights, _, main_road, chords] =
        rows.map(u64::from);
    let lands = 25 * places + ways + cuts + walls + covers + lone + chords;
    4307 * lands + 5584 * looked + 42 * steps + 253 * (links + tests) + 1825 * heights + 50 * main_road
}

/// What each of `squares` takes, on as many threads as the machine has.
fn weighed(map: &Map, seed: u64, squares: &[[i64; 2]]) -> HashMap<[i64; 2], u64> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        let working: Vec<_> = squares
            .chunks(squares.len().div_ceil(threads).max(1))
            .map(|some| {
                scope.spawn(move || {
                    let (mut builder, mut list) = (Box::new(Builder::new()), Box::new(List::new()));
                    some.iter()
                        .map(|&square| (square, weight(builder.build(map, seed, square, &mut list).rows())))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        working.into_iter().flat_map(|thread| thread.join().expect("the squares are built")).collect()
    })
}

/// The content of the run: its map, the seed its squares are made of and the view it gives a player.
fn scene_content() -> (Map, u64, MorkViewDistance) {
    // Its own set, whatever `scripts/world.sh` names for the other world tests.
    support::choose_content("new-ground");
    assert!(
        support::shared().worldgen().is_faceted(),
        "{PREFIX}: the set is not on the new ground, so the server has no table of squares to measure"
    );
    let map = support::shared().map().expect("the set has a map");
    let (_, _, view) = support::client_view_distance();
    (map, support::server_content().world.terrain_seed, view)
}

/// The corners the bodies stand at, the heaviest first and no square under two of them: the
/// players' are the first eight.
fn found_corners(map: &Map, seed: u64) -> Vec<Corner> {
    let squares: Vec<[i64; 2]> =
        (-SEARCHED..SEARCHED).flat_map(|x| (-SEARCHED..SEARCHED).map(move |z| [x, z])).collect();
    let weights = weighed(map, seed, &squares);
    let inner = i32::try_from(SEARCHED).expect("few");
    let mut all: Vec<Corner> = (1 - inner..inner)
        .flat_map(|x| (1 - inner..inner).map(move |z| Corner { x, z, weight: 0 }))
        .map(|corner| Corner { weight: corner.squares().iter().map(|square| weights[square]).sum(), ..corner })
        .collect();
    all.sort_by_key(|corner| (std::cmp::Reverse(corner.weight), corner.x, corner.z));
    let mut used = HashSet::new();
    let mut found = Vec::with_capacity(PLAYERS + MOBS);
    for corner in all {
        if found.len() < PLAYERS + MOBS && corner.squares().iter().all(|square| !used.contains(square)) {
            used.extend(corner.squares());
            found.push(corner);
        }
    }
    assert_eq!(found.len(), PLAYERS + MOBS, "the squares searched hold too few corners");
    found
}

/// The server content of the scene: room for every body, and the mobs at their corners.
fn scene(corners: &[Corner]) -> impl Fn(ServerContent) -> ServerContent {
    move |mut content| {
        content.capacity.actors = u32::try_from(PLAYERS + MOBS).expect("few");
        content.world.mobs = corners[PLAYERS..]
            .iter()
            .enumerate()
            .map(|(n, corner)| {
                let [x, z] = corner.voxel();
                let heading_deg = f32::from(u8::try_from(n % 8).expect("few")) * 45.0;
                (
                    format!("mork.bestiary:square_table_{n:03}"),
                    MobSpawnContent { kind: MOB_KIND.into(), x, z, heading_deg },
                )
            })
            .collect();
        content
    }
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime")
}

/// Writes a save of the scene into `data` with the server's own writer: the mobs where the content
/// spawns them, and a character for each player, then stood at the player's corner.
fn save(data: &Arc<Scratch>, players: &[Credential], corners: &[Corner]) {
    let server = support::start_server_in_world(data.clone(), 0, scene(corners));
    runtime().block_on(async {
        let mut joined = Vec::new();
        for player in players {
            let mut announced = test_peers::announce(server.local_addr(), player).await.expect("announced");
            announced.ask_to_join().await.expect("asked");
            joined.push(announced.joined().await.expect("joined"));
        }
    });
    server.stop();
    let content = scene(corners)(support::server_content()).config();
    let seed = support::server_content().world.terrain_seed;
    let (shared, table) = (support::shared(), support::shared().table());
    let squares = TestSquares::new(shared.map().expect("the set has a map"), seed);
    let mut ground = ChunkStore::new(seed, shared.worldgen(), &table, 1);
    let read = corners.iter().map(|corner| corner.voxel()).map(|[x, z]| square_of_voxel(x, z)).collect::<Vec<_>>();
    squares.attach(&mut ground, &read);
    for (player, corner) in players.iter().zip(corners) {
        let [x, z] = corner.voxel();
        // Just over the land: where that is inside something, the server stands the character clear of it as
        // it joins, and where it is over the ground the character falls to it.
        let top = ground.land_top(x, z, |block| table.solid(block));
        assert!(top != NO_TOP, "no land at the corner ({x}, {z})");
        let y = top + 1;
        mork_server::operator::place_character(
            support::shared(),
            &content,
            data.path(),
            player.fingerprint(),
            [x, y, z],
        )
        .expect("placed");
    }
}

/// The server's tick as the stats have it: those it ran and those it skipped.
fn tick_of(stats: &ServerStats) -> u64 {
    stats.ticks + stats.missed_ticks // wall: count
}

fn edge(server: &support::Server, told: &Told) -> Edge {
    let stats = server.stats();
    Edge { tick: tick_of(&stats), stats, usage: Usage::now(), answers: told.answers() }
}

/// Ticks from the last client's welcome to the flight, in which it too has answers.
const SETTLED: u64 = 30;
/// How long they fly at the least, in ticks.
const FLIGHT: u64 = 20 * 30;

/// Waits until `done` of the server's stats, failing the run once `PASS_GUARD` is over.
fn wait_until(server: &support::Server, started: Instant, what: &str, done: impl Fn(&ServerStats) -> bool) {
    while !done(&server.stats()) {
        // wall: measure
        assert!(started.elapsed() < PASS_GUARD, "the pass did not end: waiting for {what}");
        std::thread::sleep(Duration::from_millis(2)); // wall: pace
    }
}

/// One pass from a save of its own: what it recorded and what the load fell short in.
fn run_pass(
    players: &Arc<Vec<Credential>>,
    corners: &[Corner],
    view: MorkViewDistance,
    asks: Asks,
) -> (Pass, Vec<String>) {
    let data = Arc::new(Scratch::new("square-table-world"));
    save(&data, players, corners);
    let server = support::start_server_in_world(data.clone(), STAGE_TICKS, scene(corners));
    server.record_stages();
    let started = Instant::now(); // wall: measure
    let told = Arc::new(Told::new(asks));
    let first = edge(&server, &told);
    wait_until(&server, started, "10 s before the joins", |stats| {
        u128::from(tick_of(stats)) >= BEFORE.as_millis() * u128::from(HZ) / 1000
    });
    let (joined, ticks_joined) = mpsc::channel();
    let thread = {
        let (address, players, told) = (server.local_addr(), players.clone(), told.clone());
        std::thread::Builder::new()
            .name("bench-clients".into())
            .spawn(move || clients::run(address, &players, view, &told, &joined))
            .expect("a thread")
    };
    let stop = |server: support::Server, thread: std::thread::JoinHandle<()>| {
        told.stop.store(true, Relaxed);
        thread.join().expect("the clients ran");
        server.stop();
    };
    let patience = Duration::from_secs(20);
    ticks_joined.recv_timeout(patience).expect("the clients connected"); // wall: pace
    // Asked as a tick ends, so that all eight requests are in before the next begins: `scene_short` sees whether
    // they were.
    let now = tick_of(&server.stats());
    wait_until(&server, started, "a tick to end", |stats| tick_of(stats) > now);
    let at_asks = edge(&server, &told);
    told.join.store(true, Relaxed);
    let asked = at_asks.tick + 1;
    let welcomes = ticks_joined.recv_timeout(patience).expect("the clients did not join"); // wall: pace
    let last_in = *welcomes.iter().max().expect("eight");
    let flight = last_in.max(asked + JOINED_WITHIN) + SETTLED;
    told.move_from.store(flight, Relaxed);
    wait_until(&server, started, "the joins' span", |stats| tick_of(stats) >= flight - 1);
    let after = edge(&server, &told);
    wait_until(&server, started, "the queue to empty", |stats| {
        tick_of(stats) >= flight + FLIGHT && stats.squares_waiting == 0
    });
    // The stats can say so from inside the tick that hands out the last one, before it is counted, so this only
    // says how long to wait: until every square handed out by then is due, and past.
    let seen = tick_of(&server.stats());
    wait_until(&server, started, "the last squares", |stats| tick_of(stats) > seen + DUE_AFTER + 2);
    let last = edge(&server, &told);
    let log = server.take_stages().expect("recording");
    let ticks: Vec<_> = log.ticks().iter().copied().filter(|stages| stages.tick <= last.tick).collect();
    let end = ticks
        .iter()
        .find(|stages| stages.tick >= flight + FLIGHT && stages.squares.waiting == 0)
        .expect("the log holds the tick the queue emptied on")
        .tick;
    assert!(
        ticks.last().is_some_and(|stages| stages.tick >= end + DUE_AFTER),
        "the log ends before the squares of tick {end} are due"
    );
    let answers = [at_asks.answers, after.answers, last.answers];
    let short = told.shortfalls(last.tick, answers);
    let refused = told.refused.load(Relaxed);
    let speeds = told.speeds(last.tick);
    let heights = told.heights();
    let (answered, tracks) = (told.answered(), told.tracks());
    stop(server, thread);
    println!(
        "{PREFIX}: the eight then flew at {:.1} to {:.1} m/s, at {:.0} to {:.0} m up; {refused} wants refused",
        speeds.into_iter().fold(f64::INFINITY, f64::min),
        speeds.into_iter().fold(0.0, f64::max),
        heights.into_iter().fold(f64::INFINITY, f64::min),
        heights.into_iter().fold(f64::NEG_INFINITY, f64::max),
    );
    let pass = Pass { ticks, edges: [first, at_asks, after, last], asked, welcomes, end, answered, tracks };
    (pass, short)
}

/// Why `pass` does not show the scene described.
fn scene_short(pass: &Pass) -> Vec<String> {
    let mut short = Vec::new();
    let (before, waiting) = log::wanted(pass, pass.asked - 1);
    let (at_asks, then_waiting) = log::wanted(pass, pass.asked);
    println!(
        "{PREFIX}: scene: {before} squares wanted and {waiting} waiting before the eight asked, {at_asks} and \
         {then_waiting} on the tick {} they asked on; let in on the ticks {:?}",
        pass.asked, pass.welcomes
    );
    // The spawn's own squares are kept beside the bodies'.
    if (before as usize) < 4 * MOBS || waiting > 0 {
        short.push(format!("{before} squares wanted and {waiting} waiting before, not the mobs' four each, all there"));
    }
    if at_asks as usize != before as usize + 4 * PLAYERS {
        short.push(format!("the eight asked for {} squares on one tick, not for four each", at_asks - before));
    }
    short
}

/// Runs pass `number` and prints it; returns what came of it, and whether it was a pass.
fn measure(
    number: usize,
    players: &Arc<Vec<Credential>>,
    corners: &[Corner],
    view: MorkViewDistance,
    asks: Asks,
) -> (String, bool) {
    let began = Instant::now(); // wall: measure
    println!("{PREFIX}: pass {number}");
    let (pass, mut short) = run_pass(players, corners, view, asks);
    short.extend(scene_short(&pass));
    for (n, name, clients) in [(0, "before the joins", 0), (1, "the joins", PLAYERS), (2, "after", PLAYERS)] {
        let load = log::span(&pass, n, name, clients as u64);
        if n > 0 {
            log::by_asker(&pass, n, name, corners);
        }
        if load.walked == 0 {
            short.push(format!("the mobs walked nothing in the span {name}"));
        }
        // The flight is there to keep the chunks' threads as busy as the server lets them be.
        if name == "after" && 10 * load.sent < 9 * load.may_send {
            short.push(format!(
                "the server sent {} chunks to be generated after the joins, under nine tenths of the {} it may",
                load.sent, load.may_send
            ));
        }
    }
    println!(
        "{PREFIX}: pass {number}: the last hand-out that counts is of tick {}; it took {:.1?}",
        pass.end,
        began.elapsed() // wall: measure
    );
    if !short.is_empty() {
        return (format!("none: {}", short.join("; ")), false);
    }
    let held = log::verdicts(number, &pass, &log::lives(&pass.ticks), corners);
    let (_, others) = pass.edges[3].usage.since(&pass.edges[0].usage);
    let word = match (held, others > OTHERS_AT_MOST) {
        (true, _) => "held: every limit",
        (false, true) => "void: a limit not held while other processes took more than half a core",
        (false, false) => "failed: a limit not held",
    };
    (format!("{word}; other processes took {others:.2} cores"), true)
}

#[test]
#[ignore = "a measurement, run by name through scripts/world.sh"]
fn bench() {
    #[allow(clippy::disallowed_methods, reason = "a short run by hand")]
    let passes = std::env::var("MORK_SQUARE_PASSES").map_or(PASSES, |v| v.parse().expect("a number"));
    assert!(passes > 0, "a run makes at least one pass");
    #[allow(clippy::disallowed_methods, reason = "the case is the run's, not the server's")]
    let case = std::env::var("MORK_SQUARE_ASKER").unwrap_or_else(|_| "base".into());
    let asks = Asks::named(&case);
    println!("{PREFIX}: case {case}: client {ASKER}, the asker, asks {asks:?}");
    let started = Instant::now(); // wall: measure
    let (map, seed, view) = scene_content();
    let corners = found_corners(&map, seed);
    println!(
        "{PREFIX}: {passes} passes; clients ask {} chunks out and {} up and down; corners found among {} squares in \
         {:.1?}: the players' take {} to {}, the mobs' {} to {}, in tenths of a nanosecond by the counts",
        view.horizontal,
        view.vertical,
        4 * SEARCHED * SEARCHED,
        started.elapsed(), // wall: measure
        corners[PLAYERS - 1].weight,
        corners[0].weight,
        corners[PLAYERS + MOBS - 1].weight,
        corners[PLAYERS].weight,
    );
    for corner in &corners[..PLAYERS] {
        println!("{PREFIX}: a player's corner: squares ({}, {}), {}", corner.x, corner.z, corner.weight);
    }
    let players: Arc<Vec<Credential>> = Arc::new((0..PLAYERS).map(|_| Credential::generate()).collect());
    let mut outcomes = Vec::new();
    let (mut measured, mut none) = (0, 0);
    while measured < passes && none <= AGAIN {
        let number = outcomes.len() + 1;
        let (outcome, counts) = measure(number, &players, &corners, view, asks);
        println!("{PREFIX}: pass {number}: {outcome}");
        if counts {
            measured += 1;
        } else {
            none += 1;
        }
        outcomes.push(outcome);
    }
    // The run's last lines, which a harness that voids the run leaves to be read.
    for (n, outcome) in outcomes.iter().enumerate() {
        println!("{PREFIX}: of the run: pass {}: {outcome}", n + 1);
    }
    println!(
        "{PREFIX}: {measured} of {passes} passes measured, {none} none; the run took {:.1?}",
        started.elapsed() // wall: measure
    );
    assert_eq!(measured, passes, "the run did not measure its passes");
}

/// Who comes back far from everyone waits at the gate for their squares. All eight get them within the patience the
/// content really gives: their 32 squares are handed out one every second tick.
#[test]
fn eight_who_come_back_far_apart_are_all_let_in_within_their_patience() {
    support::choose_content("new-ground");
    let players: Vec<Credential> = (0..PLAYERS).map(|_| Credential::generate()).collect();
    let across = i32::try_from(PLAYERS).expect("few");
    // No square lies under two of the corners, and none of them is one of the spawn's.
    let corners: Vec<Corner> = (0..across).map(|n| Corner { x: 3 * n - 12, z: 3, weight: 0 }).collect();
    let data = Arc::new(Scratch::new("square-table-gate"));
    save(&data, &players, &corners);
    let server = support::start_server_in_world(data, 0, scene(&corners));
    let asked = Instant::now(); // wall: guard
    runtime().block_on(async {
        let mut asking = Vec::new();
        for player in &players {
            let mut announced = test_peers::announce(server.local_addr(), player).await.expect("announced");
            announced.ask_to_join().await.expect("asked");
            asking.push(announced);
        }
        let mut joined = Vec::new();
        for announced in asking {
            joined.push(announced.joined().await.expect("let in within their patience"));
        }
    });
    // The last square is there 68 ticks after the first knock, 2.3 s at 30 Hz: they did wait for them.
    let waited = asked.elapsed(); // wall: guard
    assert!(waited >= Duration::from_secs(2), "let in after {waited:?}");
    assert!(server.stats().squares_made >= 4 * u64::try_from(PLAYERS).expect("few"));
    server.stop();
}
