//! The squares of the map under the server's own load (task/square-table, DESIGN.md point 6): whether one worker
//! keeps the pace while the server does all it does today. A server of the base set, whose content has a map and a
//! flight through blocks of 20 m/s, holds eight characters and 248 wandering mobs, each at a corner of four squares
//! of its own, found before the passes by what the squares take. The mobs' squares keep the queue full for 10 s, then eight light clients
//! join on one tick, ask for their whole view without end, and, once their squares are due, fly off until no square
//! waits. Each pass has a server and a save of its own. The six limits are printed as verdicts and nothing is
//! asserted on them: the run is judged on the reference machine. What is asserted is that the scene is the one
//! described. `MORK_SQUARE_PASSES` shortens a run by hand. One run a process, by name through `scripts/world.sh`:
//! `--ignored --exact square_table::bench`.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use mork_core::content::{MobSpawnContent, ServerContent};
use mork_core::movement::{FULL_INPUT, MorkMovementMode, MoveInput};
use mork_core::net::test_peers::{self, Load};
use mork_core::net::trust::Credential;
use mork_core::protocol::Message;
use mork_core::world::coords::{MIN_Y, SHIFT};
use mork_core::world::map::{Builder, List, Map};
use mork_core::world::worldgen::surface_height;
use mork_core::world::{ChunkPos, ColumnPos};
use mork_server::stages::{StageLog, TickStages};
use mork_server::stats::ServerStats;
use mork_test_support::Scratch;
use mork_test_support::wall::percentile;

use super::support;

const PREFIX: &str = "square-table bench";
const HZ: u32 = 30;
const PASSES: usize = 5;
const PLAYERS: usize = 8;
const MOBS: usize = 248;
const MOB_KIND: &str = "mork.bestiary:zombie_1";
/// The side of a square, in voxels, and the voxels in a metre.
const SIDE: i64 = 2048;
const VOXELS_PER_M: f32 = 2.0;

// The design's limits.
const DONE_WITHIN: Duration = Duration::from_millis(200);
const TOOK_AT_MOST: Duration = Duration::from_millis(67);
/// Ticks from a square's hand-out to the tick it is due.
const DUE_AFTER: u64 = 6;
/// Ticks from one hand-out to the next while a square waits.
const EVERY: u64 = 2;
/// Ticks after the joins within which the squares the eight asked for as they came are there.
const JOINED_WITHIN: u64 = 70;
/// The cores other processes may take before a pass that failed is void.
const OTHERS_AT_MOST: f64 = 0.5;

const BEFORE: Duration = Duration::from_secs(10);
/// What a client has asked for and not had an answer to: twice what the server has out for one.
const ASKED_AT_ONCE: usize = 512;
/// A client's view distance, on the ground and up and down, in chunks: 184 m and 96 m.
const VIEW: i32 = 23;
const VIEW_UP: i32 = 12;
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

/// What a square takes the worker, in tenths of a nanosecond on the reference of map-squares' fit
/// (its step 6, `map_squares::pool`): each kind of work at its price.
fn weight(rows: [u32; 15]) -> u64 {
    let [places, ways, cuts, walls, covers, lone, _, looked, steps, links, tests, _, heights, _, main_road] =
        rows.map(u64::from);
    let lands = 25 * places + ways + cuts + walls + covers + lone;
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

/// The content of the run: its map and the seed its squares are made of.
fn scene_map() -> (Map, u64) {
    // `scripts/world.sh` names the built base set; a run by hand compiles it.
    #[allow(clippy::disallowed_methods, reason = "which content the run is on")]
    if std::env::var_os("MORK_CONTENT").is_none() {
        support::choose_content("base");
    }
    let map = support::shared().map().expect("the base set has a map");
    (map, support::server_content().world.terrain_seed)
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
    for (player, corner) in players.iter().zip(corners) {
        let [x, z] = corner.voxel();
        // Inside the ground, so that the server stands the character on top of its column as it joins.
        mork_server::operator::place_character(
            support::shared(),
            &content,
            data.path(),
            player.fingerprint(),
            [x, MIN_Y, z],
        )
        .expect("placed");
    }
}

/// What a client asks for, as an offset in chunks from the one it is in.
#[derive(Clone, Copy)]
enum Ask {
    Chunk([i32; 3]),
    Column([i32; 2]),
}

/// The whole of a view, the nearest first.
fn view() -> Vec<Ask> {
    let mut asks = Vec::new();
    for x in -VIEW..=VIEW {
        for z in -VIEW..=VIEW {
            if x * x + z * z > VIEW * VIEW {
                continue;
            }
            asks.push((x * x + z * z, Ask::Column([x, z])));
            asks.extend((-VIEW_UP..=VIEW_UP).map(|y| (x * x + y * y + z * z, Ask::Chunk([x, y, z]))));
        }
    }
    asks.sort_by_key(|&(far, _)| far);
    asks.into_iter().map(|(_, ask)| ask).collect()
}

/// What the eight clients share with the run.
#[derive(Default)]
struct Told {
    join: AtomicBool,
    stop: AtomicBool,
    /// The first tick the clients move on.
    move_from: AtomicU64,
    answers: AtomicU64,
    refused: AtomicU64,
    /// The sum of the speeds the server told the moving clients, in mm/s, and how many it told.
    speed_sum: AtomicU64,
    speeds: AtomicU64,
}

/// The chunk a client is in, along x and z, as it works it out from the speeds it is told.
struct At {
    chunk: [AtomicI64; 2],
    y: i32,
}

/// Keeps `ASKED_AT_ONCE` wants waiting: lets go of what is answered and asks for the next.
async fn ask(mut load: (test_peers::Writes, test_peers::Reads), at: Arc<At>, view: Arc<[Ask]>, told: Arc<Told>) {
    let (asks, answers) = (&mut load.0, &mut load.1);
    let mut next = 0;
    let mut wanted = || {
        let ask = view[next % view.len()];
        next += 1;
        let [x, z] = at.chunk.each_ref().map(|c| i32::try_from(c.load(Relaxed)).expect("within the world"));
        match ask {
            Ask::Chunk([dx, dy, dz]) => Message::Want { pos: ChunkPos::new(x + dx, at.y + dy, z + dz), full: false },
            Ask::Column([dx, dz]) => Message::WantColumn { column: ColumnPos::new(x + dx, z + dz) },
        }
    };
    for _ in 0..ASKED_AT_ONCE {
        if asks.send(&wanted()).await.is_err() {
            return;
        }
    }
    while let Ok(answer) = answers.next().await {
        let (let_go, refused) = match answer {
            Message::ChunkState { pos, .. } => (Message::Unwant { pos }, false),
            Message::Refused { pos, .. } => (Message::Unwant { pos }, true),
            Message::ColumnState { column, .. } => (Message::UnwantColumn { column }, false),
            Message::ColumnRefused { column, .. } => (Message::UnwantColumn { column }, true),
            _ => continue,
        };
        told.answers.fetch_add(1, Relaxed);
        told.refused.fetch_add(u64::from(refused), Relaxed);
        if asks.send(&let_go).await.is_err() || asks.send(&wanted()).await.is_err() {
            return;
        }
    }
}

/// From `move_from` on, flies through everything toward `yaw` at full speed: an input for each tick told.
async fn fly(
    mut inputs: test_peers::Writes,
    session: test_peers::Told,
    at: Arc<At>,
    start: [i32; 2],
    yaw: u16,
    told: Arc<Told>,
) {
    let mut position = start.map(f64::from);
    let (mut seq, mut last, mut moving) = (0, 0, 0u32);
    while let Some(header) = session.next_actors().await {
        if header.tick <= last {
            continue;
        }
        let ticks = if last == 0 { 0.0 } else { f64::from(u32::try_from(header.tick - last).unwrap_or(0)) };
        last = header.tick;
        if header.tick < told.move_from.load(Relaxed) {
            continue;
        }
        let [vx, _, vz] = header.exact.velocity;
        for ((at, position), velocity) in at.chunk.iter().zip(&mut position).zip([vx, vz]) {
            *position += f64::from(velocity * VOXELS_PER_M) * ticks / f64::from(HZ);
            #[allow(clippy::cast_possible_truncation)] // a voxel within the world
            at.store((*position as i64) >> SHIFT, Relaxed);
        }
        moving += 1;
        // Past the second the speed builds up in.
        if moving > HZ {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // metres a second
            told.speed_sum.fetch_add((vx.hypot(vz) * 1000.0) as u64, Relaxed);
            told.speeds.fetch_add(1, Relaxed);
        }
        seq += 1;
        let input = Message::Input {
            seq,
            placement: header.placement,
            tick: header.tick + 2,
            input: MoveInput { forward: FULL_INPUT, yaw, ..MoveInput::default() },
            hand: None,
            build: None,
            mode: Some(MorkMovementMode::FlyThrough),
        };
        if inputs.send(&input).await.is_err() {
            return;
        }
    }
}

/// The eight clients' whole life, on one thread: they connect, ask to join when told, and ask and
/// fly until the pass stops them. Sends the ticks the server admitted them on.
fn clients(
    address: std::net::SocketAddr,
    players: &[Credential],
    corners: &[Corner],
    seed: u64,
    told: &Arc<Told>,
    joined: &mpsc::Sender<Vec<u64>>,
) {
    let view: Arc<[Ask]> = view().into();
    runtime().block_on(async {
        let mut announced = Vec::new();
        for player in players {
            announced.push(test_peers::announce(address, player).await.expect("announced"));
        }
        joined.send(Vec::new()).expect("the run waits");
        while !told.join.load(Relaxed) {
            tokio::time::sleep(Duration::from_millis(1)).await; // wall: pace
        }
        for client in &mut announced {
            client.ask_to_join().await.expect("asked");
        }
        let mut loads = Vec::new();
        for client in announced {
            loads.push(client.joined().await.expect("joined"));
        }
        joined.send(loads.iter().map(|load| load.joined_tick).collect()).expect("the run waits");
        for (n, (load, corner)) in loads.into_iter().zip(corners).enumerate() {
            let Load { asks, answers, inputs, told: session, .. } = load;
            let start = corner.voxel();
            let [x, z] = start;
            let at = Arc::new(At {
                chunk: start.map(|voxel| AtomicI64::new(i64::from(voxel >> SHIFT))),
                y: surface_height(seed, x, z) >> SHIFT,
            });
            tokio::spawn(ask((asks, answers), at.clone(), view.clone(), told.clone()));
            // Eight ways from their corners, so that each comes to squares of its own.
            let yaw = u16::try_from(n).expect("few") * (u16::MAX / 8 + 1);
            tokio::spawn(fly(inputs, session, at, start, yaw, told.clone()));
        }
        while !told.stop.load(Relaxed) {
            tokio::time::sleep(Duration::from_millis(10)).await; // wall: pace
        }
    });
}

/// The kernel's `USER_HZ`, which Linux fixes at a hundred on every architecture.
const USER_HZ: f64 = 100.0;

/// The names the CPU of this process's threads is added up under, by the start of each thread's name.
const GROUPS: [(&str, &str); 7] = [
    ("sim", mork_server::threads::SIM),
    ("generation", mork_server::threads::GENERATION),
    ("squares", mork_server::threads::SQUARES),
    ("network", mork_server::threads::NETWORK),
    ("saving", mork_server::threads::WRITER),
    ("clients", "bench-clients"),
    ("rest", ""),
];

/// The ticks of CPU in a `stat` line of `/proc`: what follows the name is split at blanks, of which
/// the twelfth and thirteenth are the time in user and kernel.
fn stat_ticks(stat: &str) -> Option<u64> {
    let mut fields = stat.rsplit_once(')')?.1.split_whitespace().skip(11);
    Some(fields.next()?.parse::<u64>().ok()? + fields.next()?.parse::<u64>().ok()?)
}

/// What the machine and this process's threads had used at one moment.
struct Usage {
    at: Instant,
    groups: [u64; GROUPS.len()],
    process: u64,
    host: u64,
}

impl Usage {
    fn now() -> Self {
        let mut groups = [0; GROUPS.len()];
        for task in std::fs::read_dir("/proc/self/task").expect("Linux lists the threads").flatten() {
            let Ok(stat) = std::fs::read_to_string(task.path().join("stat")) else { continue };
            let Some(name) = stat.split_once('(').and_then(|(_, rest)| rest.rsplit_once(')')) else { continue };
            let group = GROUPS.iter().position(|(_, start)| name.0.starts_with(start)).expect("the rest");
            groups[group] += stat_ticks(&stat).unwrap_or(0);
        }
        let process = stat_ticks(&std::fs::read_to_string("/proc/self/stat").expect("Linux")).expect("a stat line");
        let host = std::fs::read_to_string("/proc/stat").expect("Linux");
        let fields: Vec<u64> =
            host.lines().next().expect("the total").split_whitespace().skip(1).filter_map(|f| f.parse().ok()).collect();
        // user, nice, system, irq, softirq and steal: all but idle and waiting for the disk.
        let host = [0, 1, 2, 5, 6, 7].iter().filter_map(|&at| fields.get(at)).sum();
        Self { at: Instant::now(), groups, process, host } // wall: measure
    }

    /// The cores each thread group took since `then`, and those other processes took.
    fn since(&self, then: &Self) -> ([f64; GROUPS.len()], f64) {
        let ticks = (self.at - then.at).as_secs_f64().max(0.001) * USER_HZ;
        #[allow(clippy::cast_precision_loss)] // ticks of a few minutes
        let cores = |used: u64| used as f64 / ticks;
        // A thread that ended takes what it had used with it.
        let groups = std::array::from_fn(|n| cores(self.groups[n].saturating_sub(then.groups[n])));
        let others = (self.host - then.host).saturating_sub(self.process - then.process);
        (groups, cores(others))
    }
}

/// The server's tick as the stats have it: those it ran and those it skipped.
fn tick_of(stats: &ServerStats) -> u64 {
    stats.ticks + stats.missed_ticks // wall: count
}

/// What was read at one edge of a span.
struct Edge {
    stats: ServerStats,
    usage: Usage,
    answers: u64,
}

fn edge(server: &support::Server, told: &Told) -> Edge {
    Edge { stats: server.stats(), usage: Usage::now(), answers: told.answers.load(Relaxed) }
}

/// Waits until `done` of the server's stats, failing the pass once `PASS_GUARD` is over.
fn wait_until(server: &support::Server, started: Instant, what: &str, done: impl Fn(&ServerStats) -> bool) {
    while !done(&server.stats()) {
        // wall: measure
        assert!(started.elapsed() < PASS_GUARD, "the pass did not end: waiting for {what}");
        std::thread::sleep(Duration::from_millis(2)); // wall: pace
    }
}

/// What a pass recorded.
struct Pass {
    log: StageLog,
    /// The first tick the eight are in the world on.
    joined: u64,
    /// The first tick of the run's end: nothing waited on it.
    end: u64,
    /// At the start, the joins, the end of the joins and the end.
    edges: [Edge; 4],
    speed: f64,
    refused: u64,
}

fn run_pass(players: &Arc<Vec<Credential>>, corners: &Arc<Vec<Corner>>, seed: u64) -> Pass {
    let data = Arc::new(Scratch::new("square-table-world"));
    save(&data, players, corners);
    let server = support::start_server_in_world(data.clone(), STAGE_TICKS, scene(corners));
    server.record_stages();
    let started = Instant::now(); // wall: measure
    let told = Arc::new(Told { move_from: AtomicU64::new(u64::MAX), ..Told::default() });
    let first = edge(&server, &told);
    wait_until(&server, started, "10 s before the joins", |stats| {
        u128::from(tick_of(stats)) >= BEFORE.as_millis() * u128::from(HZ) / 1000
    });
    let (joined, ticks_joined) = mpsc::channel();
    let thread = {
        let (address, players, told) = (server.local_addr(), players.clone(), told.clone());
        let corners = corners.clone();
        std::thread::Builder::new()
            .name("bench-clients".into())
            .spawn(move || clients(address, &players, &corners[..PLAYERS], seed, &told, &joined))
            .expect("a thread")
    };
    let patience = Duration::from_secs(20);
    ticks_joined.recv_timeout(patience).expect("the clients connected"); // wall: pace
    let at_joins = edge(&server, &told);
    // Asked as a tick ends, so that all eight requests are in before the next begins.
    let now = tick_of(&server.stats());
    wait_until(&server, started, "a tick to end", |stats| tick_of(stats) > now);
    told.join.store(true, Relaxed);
    let welcomes = ticks_joined.recv_timeout(patience).expect("the clients joined"); // wall: pace
    assert!(welcomes.iter().all(|&tick| tick == welcomes[0]), "no pass: the eight joined on the ticks {welcomes:?}");
    // The tick welcomed is the one before the first they are in.
    let first_in = welcomes[0] + 1;
    told.move_from.store(first_in + JOINED_WITHIN, Relaxed);
    wait_until(&server, started, "the joins' span", |stats| tick_of(stats) >= first_in + JOINED_WITHIN);
    let after = edge(&server, &told);
    wait_until(&server, started, "the queue to empty", |stats| stats.squares_waiting == 0);
    let end = tick_of(&server.stats());
    wait_until(&server, started, "the last squares", |stats| tick_of(stats) > end + DUE_AFTER + 2);
    let last = edge(&server, &told);
    let log = server.take_stages().expect("recording");
    #[allow(clippy::cast_precision_loss)] // millimetres a second, a few thousand times
    let flown = told.speed_sum.load(Relaxed) as f64 / told.speeds.load(Relaxed).max(1) as f64 / 1000.0;
    let refused = told.refused.load(Relaxed);
    told.stop.store(true, Relaxed);
    thread.join().expect("the clients ran");
    server.stop();
    Pass { log, joined: first_in, end, edges: [first, at_joins, after, last], speed: flown, refused }
}

/// A square's life in the log: the tick it was handed out on and the one it was taken in on.
struct Life {
    square: [i64; 2],
    handed: u64,
    taken: Option<(u64, Duration, Duration, bool)>,
}

fn lives(ticks: &[TickStages]) -> Vec<Life> {
    let mut all: Vec<Life> = Vec::new();
    for tick in ticks {
        for taken in tick.squares.taken.iter().flatten() {
            if let Some(life) = all.iter_mut().rev().find(|life| life.square == taken.square && life.taken.is_none()) {
                life.taken = Some((tick.tick, taken.done_after, taken.took, taken.waited));
            }
        }
        if let Some(square) = tick.squares.handed {
            all.push(Life { square, handed: tick.tick, taken: None });
        }
    }
    all
}

/// Fails unless the pass showed the scene described.
fn assert_scene(pass: &Pass, lives: &[Life], corners: &[Corner]) {
    let ticks = pass.log.ticks();
    // Every square wanted as of `tick`: handed out by then, or waiting.
    let wanted = |tick: u64| {
        let handed = lives.iter().filter(|life| life.handed <= tick).count();
        let at = ticks.iter().rfind(|stages| stages.tick <= tick).expect("the tick ran");
        (handed + at.squares.waiting as usize, at.squares.waiting)
    };
    let before = wanted(pass.joined - 1);
    assert_eq!(before.0, 4 * MOBS, "no pass: the mobs do not ask for four squares each of their own");
    assert!(before.1 > 0, "no pass: the queue was not full as the joins came");
    let at_joins = wanted(pass.joined);
    assert_eq!(at_joins.0, 4 * (PLAYERS + MOBS), "no pass: the 256 bodies do not each have four squares of their own");
    let handed: HashSet<[i64; 2]> = lives.iter().map(|life| life.square).collect();
    for corner in corners {
        for square in corner.squares() {
            assert!(handed.contains(&square), "no pass: square {square:?} of {corner:?} was never handed out");
        }
    }
    let last = ticks.last().expect("ticks ran").tick;
    let missing = lives.iter().filter(|life| life.taken.is_none() && life.handed + DUE_AFTER + 2 <= last).count();
    assert_eq!(missing, 0, "no pass: lists missing at the end");
    assert!(pass.speed >= 19.0, "no pass: the eight moved at {:.1} m/s, not at 20", pass.speed);
    println!(
        "{PREFIX}: scene: {} squares wanted and {} waiting before the joins, {} and {} on the tick {} of the joins; \
         the eight then flew at {:.1} m/s; {} wants refused",
        before.0, before.1, at_joins.0, at_joins.1, pass.joined, pass.speed, pass.refused
    );
}

fn ms(of: Duration) -> f64 {
    of.as_secs_f64() * 1000.0
}

/// The figures of the ticks `from..=through`, which is one of the three spans.
fn span(pass: &Pass, n: usize, name: &str, from: u64, through: u64, clients: u64) {
    let ticks: Vec<&TickStages> = pass.log.ticks().iter().filter(|t| (from..=through).contains(&t.tick)).collect();
    let [start, end] = [&pass.edges[n], &pass.edges[n + 1]];
    let handed = ticks.iter().filter(|t| t.squares.handed.is_some()).count();
    let taken: Vec<_> = ticks.iter().flat_map(|t| t.squares.taken.iter().flatten()).collect();
    let (gap, _) = longest_gap(&ticks);
    let spread = |of: Vec<Duration>| {
        let mut of = of;
        of.sort_unstable();
        if of.is_empty() {
            return "none".into();
        }
        format!("{:.1}/{:.1} ms p99/longest", ms(percentile(&of, 0.99)), ms(percentile(&of, 1.0)))
    };
    let mut cpu: Vec<Duration> = ticks.iter().map(|t| t.busy_cpu).collect();
    cpu.sort_unstable();
    let (groups, others) = end.usage.since(&start.usage);
    let groups = GROUPS.iter().zip(groups).map(|((name, _), cores)| format!("{name} {cores:.2}")).collect::<Vec<_>>();
    let (was, is) = (&start.stats, &end.stats);
    println!(
        "{PREFIX}: {name}: ticks {from} to {through}, {} ran and {} skipped; tick CPU p50 {:.2} ms, p99 {:.2} ms",
        ticks.len(),
        is.missed_ticks - was.missed_ticks, // wall: count
        ms(percentile(&cpu, 0.5)),
        ms(percentile(&cpu, 0.99)),
    );
    println!(
        "{PREFIX}: {name}: squares handed out {handed}, taken in {}, longest gap between hand-outs while any waited \
         {gap} ticks; done after {}; the worker alone {}; the sim waited for {}, its longest wait so far {:.1} ms; \
         waiting at the end {}; a player's longest wait so far {} ticks",
        taken.len(),
        spread(taken.iter().map(|t| t.done_after).collect()),
        spread(taken.iter().map(|t| t.took).collect()),
        taken.iter().filter(|t| t.waited).count(),
        ms(is.square_overrun_longest), // wall: measure
        ticks.last().map_or(0, |t| t.squares.waiting),
        is.square_player_wait_longest,
    );
    let sum = |of: fn(&TickStages) -> u32| ticks.iter().map(|t| u64::from(of(t))).sum::<u64>();
    let many = ticks.len() as u64;
    let content = support::server_content();
    println!(
        "{PREFIX}: {name}: answers started {} of {} the clients could be given (at most {} out each, {} a tick); \
         answers the clients had {}; chunks sent to be generated {} of {}; far reads {} voxels in {many} ticks; \
         mobs read one tick in 15; made {} unwanted {} there {}",
        sum(|t| t.answers_started),
        many * u64::from(content.world.answers_per_tick).min(clients * u64::from(content.capacity.answers_in_flight)),
        content.capacity.answers_in_flight,
        content.world.answers_per_tick,
        end.answers - start.answers,
        sum(|t| t.chunks_sent),
        many * u64::from(content.world.chunk_loads_per_tick),
        is.reduced_reads - was.reduced_reads,
        is.squares_made - was.squares_made,
        is.squares_unwanted - was.squares_unwanted,
        is.squares_there,
    );
    println!("{PREFIX}: {name}: CPU in cores: {}; other processes {others:.2}", groups.join(", "));
}

/// The most ticks that ran from one hand-out to the next while a square waited, and the tick it
/// ran to.
fn longest_gap(ticks: &[&TickStages]) -> (u64, u64) {
    let (mut run, mut longest) = (0, (0, 0));
    let mut waited = false;
    for tick in ticks {
        run += 1;
        if waited && run > longest.0 {
            longest = (run, tick.tick);
        }
        waited = tick.squares.waiting > 0;
        if tick.squares.handed.is_some() || !waited {
            run = 0;
        }
    }
    longest
}

/// Prints whether each of the six limits held, and returns whether all did.
fn verdicts(number: usize, pass: &Pass, lives: &[Life], corners: &[Corner]) -> bool {
    let ticks: Vec<&TickStages> = pass.log.ticks().iter().collect();
    let taken = || lives.iter().filter_map(|life| life.taken.map(|taken| (life, taken)));
    let mut all = true;
    let mut say = |limit: usize, what: &str, held: bool, figure: String| {
        all &= held;
        let held = if held { "held" } else { "NOT held" };
        println!("{PREFIX}: pass {number}: limit {limit}, {what}: {held}: {figure}");
    };
    for (limit, what, most, of) in [
        (1, "done within 200 ms of its hand-out", DONE_WITHIN, 1),
        (2, "no square takes the worker more than 67 ms", TOOK_AT_MOST, 2),
    ] {
        let figure = |taken: (u64, Duration, Duration, bool)| if of == 1 { taken.1 } else { taken.2 };
        let (life, worst) = taken().max_by_key(|(_, taken)| figure(*taken)).expect("squares were taken");
        let over = taken().filter(|(_, taken)| figure(*taken) > most).count();
        let [x, z] = life.square;
        say(
            limit,
            what,
            over == 0,
            format!("{over} over; the longest {:.1} ms, square ({x}, {z}) of tick {}", ms(figure(worst)), life.handed),
        );
    }
    let due = |handed: u64| ticks.iter().find(|t| t.tick >= handed + DUE_AFTER).map(|t| t.tick);
    let late: Vec<&Life> = lives
        .iter()
        .filter(|life| match life.taken {
            Some((at, .., waited)) => waited || Some(at) != due(life.handed),
            None => due(life.handed).is_some_and(|due| due < ticks[ticks.len() - 1].tick),
        })
        .collect();
    let first = late.first().map_or_else(String::new, |life| {
        let [x, z] = life.square;
        let taken = life.taken.map_or_else(
            || "never taken".into(),
            |(at, .., waited)| format!("taken on tick {at}{}", if waited { " after a wait" } else { "" }),
        );
        format!("; the first: square ({x}, {z}) of tick {}, {taken}", life.handed)
    });
    say(
        3,
        "there on the first tick at D+K or later, with no wait",
        late.is_empty(),
        format!("{} of {} late{first}", late.len(), lives.len()),
    );
    let (gap, at) = longest_gap(&ticks);
    say(
        4,
        "a hand-out every second tick while squares wait",
        gap <= EVERY,
        format!("the longest gap {gap} ticks, to tick {at}"),
    );
    let skips: Vec<(u64, u64)> = ticks
        .windows(2)
        .filter(|two| two[1].tick > two[0].tick + 1)
        .map(|two| (two[0].tick + 1, two[1].tick - two[0].tick - 1))
        .collect();
    let skipped: u64 = skips.iter().map(|skip| skip.1).sum();
    let first = skips.first().map_or_else(String::new, |skip| format!("; the first at tick {}", skip.0));
    say(5, "no tick skipped", skipped == 0, format!("{skipped} skipped{first}"));
    let asked: Vec<[i64; 2]> = corners[..PLAYERS].iter().flat_map(|corner| corner.squares()).collect();
    let there = |square: &[i64; 2]| {
        let life = lives.iter().find(|life| life.square == *square).expect("handed out, as the scene's");
        life.taken.map_or(u64::MAX, |taken| taken.0)
    };
    let last = asked.iter().max_by_key(|square| there(square)).expect("the players' squares");
    let after = there(last).saturating_sub(pass.joined);
    let [x, z] = *last;
    say(
        6,
        "the eight's squares there within 70 ticks of the joins",
        after <= JOINED_WITHIN,
        format!("the last {after} ticks after the joins, square ({x}, {z})"),
    );
    all
}

#[test]
#[ignore = "a measurement, run by name through scripts/world.sh"]
fn bench() {
    #[allow(clippy::disallowed_methods, reason = "a short run by hand")]
    let passes = std::env::var("MORK_SQUARE_PASSES").map_or(PASSES, |v| v.parse().expect("a number"));
    assert!(passes > 0, "a run makes at least one pass");
    let started = Instant::now(); // wall: measure
    let (map, seed) = scene_map();
    let corners = Arc::new(found_corners(&map, seed));
    println!(
        "{PREFIX}: {passes} passes; corners found among {} squares in {:.1?}: the players' take {} to {}, the \
         mobs' {} to {}, in tenths of a nanosecond by the counts",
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
    let mut held = 0;
    let mut void = 0;
    for number in 1..=passes {
        let began = Instant::now(); // wall: measure
        let pass = run_pass(&players, &corners, seed);
        let lives = lives(pass.log.ticks());
        println!("{PREFIX}: pass {number} of {passes}");
        assert_scene(&pass, &lives, &corners);
        let last = pass.log.ticks().last().expect("ticks ran").tick;
        span(&pass, 0, "before the joins", 1, pass.joined - 1, 0);
        span(&pass, 1, "the joins", pass.joined, pass.joined + JOINED_WITHIN - 1, PLAYERS as u64);
        span(&pass, 2, "after", pass.joined + JOINED_WITHIN, last, PLAYERS as u64);
        let all = verdicts(number, &pass, &lives, &corners);
        let (_, others) = pass.edges[3].usage.since(&pass.edges[0].usage);
        if all {
            held += 1;
        } else if others > OTHERS_AT_MOST {
            void += 1;
        }
        println!(
            "{PREFIX}: pass {number}: {}; other processes took {others:.2} cores; the queue was empty on tick {}; \
             the pass took {:.1?}",
            match (all, others > OTHERS_AT_MOST) {
                (true, _) => "every limit held",
                (false, true) => "void: a limit not held while other processes took more than half a core",
                (false, false) => "a limit not held",
            },
            pass.end,
            began.elapsed() // wall: measure
        );
    }
    println!(
        "{PREFIX}: {held} of {passes} passes held every limit, {void} void; the run took {:.1?}",
        started.elapsed() // wall: measure
    );
}
