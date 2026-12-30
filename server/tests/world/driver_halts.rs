//! Where fast players wait for chunks (task/driver-halts): a server of the `new-ground` set, the base set on the
//! new ground, with the content's own loads a tick, and players who cross the map kilometres apart, along the
//! land. A player is moved only while the chunks round it are held, and each case tells how many ticks each
//! mover's step waited, in what halts, for which chunks and why, what the loads of a tick went to, and what the
//! tick took. It is all read from what the server wrote down on each tick (`mork_server::residency_record`,
//! L-A6Q3EPAB6T55TS2G); nothing is asserted of the figures, only that the case showed what it names, else it is
//! void.
//!
//! No movement of the game takes a player over the ground at 20 m/s: walking is 5 m/s, flight 10, and flying
//! through blocks 20. The movers here fly through blocks, which nothing stops, and rise and sink to keep their
//! feet on the land, so the chunk they are in changes up and down as a car's would. A walker does the same at a
//! quarter of the input. Unlike a car they reach their speed in a third of a second, touch nothing, and ask for no
//! view: the tick is lighter than in play, and no want of a view takes a generation thread's time. A chunk's load
//! takes its ticks whatever the threads do (D-EPAZAW7B2F6GAWUE), so halts counted in ticks hold on a loaded host,
//! as long as no tick is skipped, and a case is void in which one was; the tick's time does not.
//!
//! `MORK_DRIVER_CASE` names one case, `drivers`, `driver`, `walkers`, `drivers-joins` or `eight-drivers`; unset,
//! all run one after another. `MORK_DRIVER_DUMP` names a folder to write each mover's ticks into. Run by name
//! through `scripts/world.sh`: `--ignored --exact driver_halts::bench`.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use mork_core::net::trust::Credential;
use mork_server::residency_record;
use mork_test_support::Scratch;

use super::support;

#[path = "driver_halts/clients.rs"]
mod clients;
#[path = "driver_halts/halts.rs"]
mod halts;
#[path = "driver_halts/places.rs"]
mod places;
#[path = "driver_halts/record.rs"]
mod record;
#[path = "driver_halts/report.rs"]
mod report;

use clients::{tick_of, wait_until};
use places::Way;

const PREFIX: &str = "driver halts";
const HZ: u64 = 30;
const CAR_M_PER_S: f32 = 20.0;
/// Ticks of moving before the window opens, in which the speed builds up.
const WARM: u64 = HZ;
/// Ticks the movers stand, once every chunk round them is held, before they are told to move.
const STOOD: u64 = HZ;
/// A returning player knocks this often, and stays this long.
const JOIN_EVERY: u64 = 3 * HZ;
const STAYS: Duration = Duration::from_secs(2);
const GUARD: Duration = Duration::from_secs(120);
/// Room for the record's events, many times what the longest case writes.
const EVENTS: usize = 2_000_000;

#[derive(Clone, Copy)]
struct Case {
    name: &'static str,
    movers: usize,
    /// The movers walk at the player's walking speed, else drive at `CAR_M_PER_S`.
    walk: bool,
    /// How long the window is.
    seconds: u16,
    joins: bool,
}

const fn case(name: &'static str, movers: usize, walk: bool, seconds: u16, joins: bool) -> Case {
    Case { name, movers, walk, seconds, joins }
}

const CASES: [Case; 5] = [
    case("drivers", 2, false, 30, false),
    case("driver", 1, false, 30, false),
    case("walkers", 8, true, 90, false),
    case("drivers-joins", 2, false, 30, true),
    case("eight-drivers", 8, false, 30, false),
];

impl Case {
    fn speed(self) -> f32 {
        if self.walk { support::player_habitus().walk_speed } else { CAR_M_PER_S }
    }

    fn ticks(self) -> u64 {
        u64::from(self.seconds) * HZ
    }
}

/// The players of a case: the movers, and those who come back.
struct Players {
    movers: Vec<Credential>,
    returners: Vec<Credential>,
}

impl Players {
    fn of(case: Case) -> Self {
        let some = |count| (0..count).map(|_| Credential::generate()).collect();
        Self { movers: some(case.movers), returners: some(if case.joins { places::JOINERS } else { 0 }) }
    }
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime")
}

/// Writes a save into `data` with the server's own writer: a character for each player, then stood where the
/// player is to start or come back.
fn save(data: &Arc<Scratch>, players: &Players, ways: &[Arc<Way>]) {
    // Seats for all to be made at once, whether or not the one before has gone yet.
    let server = support::start_server_in_world(data.clone(), 0, |mut content| {
        content.capacity.players = 16;
        content.capacity.actors = 32;
        content
    });
    let all = || players.movers.iter().chain(&players.returners);
    runtime().block_on(async {
        for player in all() {
            drop(clients::join(server.local_addr(), player).await);
        }
    });
    server.stop();
    let config = support::server_content().config();
    let at = ways.iter().map(|way| way.start).chain((0..players.returners.len()).map(places::joiner_place));
    for (player, at) in all().zip(at) {
        let voxel = places::standing(at);
        mork_server::operator::place_character(support::shared(), &config, data.path(), player.fingerprint(), voxel)
            .expect("placed");
    }
}

/// The ticks a case's window covers and the returning players' visits, as (asked, let in).
struct Played {
    window: std::ops::Range<u64>,
    visits: Vec<(u64, u64)>,
    /// The server's figures as the window opened and as it closed.
    edges: [mork_server::stats::ServerStats; 2],
}

/// Joins the movers, waits for the ground round them, moves them over the window and has the returning players
/// come meanwhile.
async fn play(server: &support::Server, case: Case, players: Players, ways: &[Arc<Way>]) -> Played {
    let address = server.local_addr();
    let from = Arc::new(AtomicU64::new(u64::MAX));
    let mut movers = tokio::task::JoinSet::new();
    let mut joined = 0;
    for (player, way) in players.movers.iter().zip(ways) {
        let load = clients::join(address, player).await;
        joined = load.joined_tick;
        movers.spawn(clients::drive(load, way.clone(), case.speed(), from.clone()));
    }
    wait_until(server, GUARD, "the ground round the movers", |stats| {
        tick_of(stats) > joined + STOOD && stats.residency_settled
    })
    .await;
    let start = tick_of(&server.stats()) + 2;
    from.store(start, Relaxed);
    let window = start + WARM..start + WARM + case.ticks();
    wait_until(server, GUARD, "the window", |stats| tick_of(stats) >= window.start).await;
    let opened = server.stats();
    let mut visits = tokio::task::JoinSet::new();
    let mut returners = players.returners.into_iter();
    let mut next = window.start;
    while next + JOIN_EVERY <= window.end {
        let Some(player) = returners.next() else { break };
        wait_until(server, GUARD, "a return", |stats| tick_of(stats) >= next).await;
        visits.spawn(clients::visit(address, player, tick_of(&server.stats()), STAYS));
        next += JOIN_EVERY;
    }
    let length = Duration::from_secs(u64::from(case.seconds)) + GUARD;
    wait_until(server, length, "the window's end", |stats| tick_of(stats) > window.end).await;
    let closed = server.stats();
    let visits = visits.join_all().await;
    movers.abort_all();
    Played { window, visits, edges: [opened, closed] }
}

/// Runs `case` and prints it; returns why it was void, if it was.
fn run(case: Case) -> Vec<String> {
    let began = Instant::now(); // wall: measure
    let players = Players::of(case);
    // Past the window's end the movers go on until they are stopped.
    let metres = case.speed() * (f32::from(case.seconds) + 30.0);
    let ways: Vec<Arc<Way>> = places::ways(case.movers, metres).into_iter().map(Arc::new).collect();
    let data = Arc::new(Scratch::new("driver-halts-world"));
    save(&data, &players, &ways);
    let stage_ticks = u32::try_from(case.ticks() + 100 * HZ).expect("few minutes");
    let server = support::start_server_in_world(data.clone(), stage_ticks, |content| content);
    server.record_stages();
    residency_record::start(EVENTS);
    let returners = players.returners.len();
    let played = runtime().block_on(play(&server, case, players, &ways));
    let record = residency_record::take();
    let stages = server.take_stages().expect("recording");
    server.stop();
    let void = report::print(&report::Shown { case, ways: &ways, played: &played, record: &record, stages: &stages });
    let short = returners > 0 && played.visits.len() < 8;
    let void: Vec<String> =
        void.into_iter().chain(short.then(|| format!("{} returns, under 8", played.visits.len()))).collect();
    let verdict = if void.is_empty() { "it showed what it names".into() } else { format!("VOID: {}", void.join("; ")) };
    println!("{PREFIX}: {}: {verdict}; the case took {:.1?}", case.name, began.elapsed()); // wall: measure
    void
}

#[test]
#[ignore = "a measurement, run by name through scripts/world.sh"]
fn bench() {
    // Its own set, whatever `scripts/world.sh` names for the other world tests.
    support::choose_content("new-ground");
    assert!(support::shared().worldgen().is_faceted(), "{PREFIX}: the set is not on the new ground");
    #[allow(clippy::disallowed_methods, reason = "the case is the run's, not the server's")]
    let named = std::env::var("MORK_DRIVER_CASE").ok();
    let cases: Vec<Case> =
        CASES.into_iter().filter(|case| named.as_deref().is_none_or(|name| name == case.name)).collect();
    assert!(!cases.is_empty(), "MORK_DRIVER_CASE is drivers, driver, walkers, drivers-joins or eight-drivers");
    let started = Instant::now(); // wall: measure
    let void: Vec<&str> = cases.iter().filter(|&&case| !run(case).is_empty()).map(|case| case.name).collect();
    println!("{PREFIX}: the run took {:.1?}", started.elapsed()); // wall: measure
    assert!(void.is_empty(), "{PREFIX}: void cases: {void:?}");
}
