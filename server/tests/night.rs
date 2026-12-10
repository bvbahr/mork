//! Night falls on the server's clock (slice/night, DESIGN part 1): a client draws the sky of the newest
//! server tick it heard, computed from the shared day and the game time the server's welcome tells, so
//! that its sky is the server's at that tick whichever datagrams carried it. Its own binary, because
//! every scenario here runs on the test set with a day short enough to watch
//! (content/sets/test-nightfall.jsonnet), and a process runs on one content set.

mod support;

use std::cell::Cell;

use mork_capi::sky::MorkSky;
use mork_capi::state::MorkView;
use mork_core::world::day::{Day, LEVEL_THOUSANDTHS, MS_PER_DAY};
use mork_server::Server;
use support::{ScriptedClient, shared, start_server};

const TICK_HZ: u32 = 30;
/// Ticks a scenario watches the sky for: two seconds, 48 game minutes at the set's 1440x.
const WATCHED_TICKS: u64 = 60;

fn day() -> Day {
    shared().time().day()
}

/// The sky the server's sim is under at `tick`: its day, from the game time at its tick 0, which the
/// test server starts at the day's start, as a new world does.
fn servers_sky(tick: u64) -> MorkSky {
    let day = day();
    MorkSky::at(&day, u64::from(day.start_ms()), TICK_HZ, tick)
}

/// A server, and a player in it, to whom the server sends an actors frame each tick beside its `Tick`.
fn session() -> (Server, ScriptedClient) {
    support::choose_content("test-nightfall");
    let server = start_server(TICK_HZ, None);
    let mut client = ScriptedClient::start(None);
    client.enter(server.local_addr());
    (server, client)
}

/// Every pump's sky is the server's at the view's clock tick, with no `Tick` heard: the actors frames
/// alone carry the clock, and the sky moves with them.
#[test]
fn the_clients_sky_is_the_servers_at_every_tick() {
    let (server, mut client) = session();
    client.ignore_ticks(true);
    let (heard, from) = (client.view().ticks_received, client.view().clock_tick);
    let same = |view: &MorkView| view.sky == servers_sky(view.clock_tick);
    let mut skies = Vec::new();
    client.pump_until("the clock to move on actors frames alone", |view| {
        assert!(same(view), "the sky at tick {} is the server's: {:?}", view.clock_tick, view.sky);
        assert_eq!(view.ticks_received, heard, "no Tick is heard");
        view.clock_tick >= from + WATCHED_TICKS
    });
    for _ in 0..WATCHED_TICKS {
        let view = client.view();
        assert!(same(view), "the sky at tick {} is the server's: {:?}", view.clock_tick, view.sky);
        skies.push(view.sky.level_thousandths);
    }
    let first = servers_sky(from).level_thousandths;
    assert!(skies.iter().all(|level| *level < first), "the sky fell from {first} as the ticks went on: {skies:?}");
    // And with the Ticks heard again, they carry it too.
    client.ignore_ticks(false);
    client.pump_until("a Tick to be heard", |view| view.ticks_received > heard);
    let view = client.view();
    assert!(same(view) && view.clock_tick >= view.last_server_tick);
    server.stop();
}

/// The sky falls to the night's level exactly at the server tick the day says, never rising on the way.
#[test]
fn night_falls_on_the_servers_clock() {
    let (server, mut client) = session();
    let night = day().phases().iter().map(|phase| phase.sky_level).min().expect("phases");
    let night_thousandths = u32::from(night) * LEVEL_THOUSANDTHS;
    // The first tick of the world's first game day whose game time is the night phase's.
    let day_ticks = u64::from(MS_PER_DAY) * u64::from(TICK_HZ) / (u64::from(day().game_time_factor()) * 1000);
    let nightfall =
        (0..day_ticks).find(|tick| servers_sky(*tick).level_thousandths == night_thousandths).expect("night falls");
    assert!(client.view().clock_tick < nightfall, "the client joined before night, at tick {nightfall}");
    let last = Cell::new(client.view().sky.level_thousandths);
    client.pump_until("night to fall", |view| {
        let (tick, level) = (view.clock_tick, view.sky.level_thousandths);
        assert!(level <= last.get(), "the sky never rises toward night: {} then {level} at tick {tick}", last.get());
        assert_eq!(level == night_thousandths, tick >= nightfall, "night at tick {tick}, falling at {nightfall}");
        assert_eq!(view.sky, servers_sky(tick), "the sky at tick {tick} is the server's");
        last.set(level);
        level == night_thousandths
    });
    server.stop();
}
