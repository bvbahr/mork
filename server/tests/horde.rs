//! The demo's horde (`content/sets/demo-horde.content.ts`), the told slice's tracer: two players join a server of
//! the set the demo servers run, and each is told every zombie its content stands about the spawn, every word within
//! the floor interval, for as long as they follow it. What the told wire guarantees is the sender's module tests' and
//! the shared world's horde hold; this holds the set the owner plays to it. Its own binary, because its scenario runs
//! on that set, and a process runs on one content set.

mod support;

use std::collections::BTreeSet;
use std::time::Duration;

use mork_capi::state::MorkConnState;
use mork_core::actors::compose::FigureInput;
use mork_core::content::{ClientContent, Local};
use mork_core::protocol::ActorWire;
use mork_core::session::MorkSessionSpec;
use mork_core::world::coords::VOXEL_METRES;
use mork_test_support::wall::HangGuard;
use support::{FloorWindows, ScriptedClient, Window, server_content, shared, start_server};

const SET: &str = "demo-horde";
/// The slice's criterion: a horde of at least 48.
const LEAST_HORDE: usize = 48;
/// How long the players follow the horde once each is told all of it: two seconds of ticks, four floor intervals.
const FOLLOWED_TICKS: u64 = 60;
/// A player who reads the told set: no chunks wanted, and no actors drawn.
const SPEC: MorkSessionSpec = MorkSessionSpec {
    squares: 0,
    square_buildings: 0,
    square_doors: 0,
    resident_chunks: 4,
    spare_slots: 2,
    actors: 0,
    remote_actors: 0,
    columns: 9,
    mesh_pages: 64,
    predicted_builds: 0,
    predicted_slots: 0,
};

/// The most of the server's actors the base set's client draws: what a base-set client joining this server holds.
fn base_remote_actors() -> u32 {
    ClientContent::load(&mork_test_support::content::compiled("base"))
        .expect("the base client loads")
        .world
        .remote_actors
}

/// The zombies of `kind` in `player`'s told set, each with the tick of its word, and the newest tick.
fn zombies(player: &mut ScriptedClient, kind: u8) -> (u64, Vec<(u64, ActorWire)>) {
    let (newest, told) = player.told_actors();
    (newest, told.into_iter().filter(|(_, wire)| wire.kind == kind).collect())
}

/// The (id, incarnation) of each of `told`.
fn identities(told: &[(u64, ActorWire)]) -> BTreeSet<(u16, u8)> {
    told.iter().map(|(_, wire)| (wire.id, wire.incarnation)).collect()
}

/// Every player says it stands, and the pump goes on, until `done` holds of all of them at once.
fn stand_until(players: &mut [ScriptedClient], what: &str, mut done: impl FnMut(usize, &mut ScriptedClient) -> bool) {
    let guard = HangGuard::start();
    loop {
        let mut all = true;
        for (n, player) in players.iter_mut().enumerate() {
            player.stand();
            all &= done(n, player);
        }
        if all {
            return;
        }
        guard.check(what);
        std::thread::sleep(Duration::from_millis(1)); // wall: pace
    }
}

#[test]
fn two_players_at_the_demo_horde_s_spawn_are_told_every_zombie_of_it() {
    support::choose_content(SET);
    let content = server_content();
    let horde = content.world.mobs.len();
    assert!(horde >= LEAST_HORDE, "the set stands {horde} mobs, fewer than the horde's {LEAST_HORDE}");
    let (reach, seats) = (content.world.sim_reach, content.players);
    for (key, mob) in &content.world.mobs {
        let (dx, dz) = (mob.x - seats.spawn_x, mob.z - seats.spawn_z);
        #[allow(clippy::cast_precision_loss)] // a few voxels
        let metres = (dx as f32).hypot(dz as f32) * VOXEL_METRES;
        #[allow(clippy::cast_precision_loss)] // a few metres
        let within = metres <= reach.horizontal_m as f32;
        assert!(within, "{key} stands {metres} m from the spawn, past the sim's reach");
    }
    let kinds: Vec<u8> = content
        .world
        .mobs
        .values()
        .map(|mob| shared().actors().kind_number(&mob.kind).expect("a mob's kind is one of the set's"))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let [kind] = kinds[..] else { panic!("the horde is of one kind, not of {kinds:?}") };

    let server = start_server(content.tick_hz, None);
    let mut players = [ScriptedClient::start(None), ScriptedClient::start(None)];
    // The first draws the server's actors as the base client does, up to the base set's most; the second only reads
    // its told set.
    let drawing = MorkSessionSpec { remote_actors: base_remote_actors(), ..SPEC };
    for (n, player) in players.iter_mut().enumerate() {
        player.enter(server.local_addr());
        if n == 0 {
            player.load_actors();
            player.begin_world(&drawing);
        } else {
            player.begin_world(&SPEC);
        }
    }
    stand_until(&mut players, "every player to be told the whole horde, the ground about them held", |_, player| {
        zombies(player, kind).1.len() == horde && server.stats().residency_settled
    });
    // A base-set client draws all of them, not the 15 its table once held: a row of the zombies' figure each.
    stand_until(&mut players[..1], "the drawing player to draw the whole horde", |_, player| {
        let mobs = player.others_inputs().iter().filter(|input| matches!(input.figure, FigureInput::Mob(_))).count();
        mobs == horde
    });

    // The first to join stands at the spawn, and the horde about it within the sim's reach up and down too.
    let spawn = players[0].player().position;
    let (_, told) = zombies(&mut players[0], kind);
    for (_, zombie) in &told {
        let up = spawn.to(&zombie.state.position)[1].abs();
        #[allow(clippy::cast_precision_loss)] // a few metres
        let within = up <= reach.vertical_m as f32;
        assert!(within, "zombie {} stands {up} m above or below the spawn, past the sim's reach", zombie.id);
    }
    let expected = identities(&told);
    assert_eq!(expected.len(), horde, "each zombie told once");

    // Followed for FOLLOWED_TICKS the server issues, each player holds every zombie, each word within the floor
    // interval wherever its window is whole, and the told wire leaves out and sheds no actor; and the sim steps every
    // zombie, none waiting for its ground nor left unwanted. The sender serves a class once in each floor interval of
    // issued ticks, but a client's silence counts periods, the skipped ones too, so only windows the client judges
    // complete and the server skipped no period in are held to the floor; the rest are counted, and each player must
    // have been held to it at least once, so that a run is never judged on nothing. Each player's own newest tick must
    // also move on by FOLLOWED_TICKS, so a player that stops hearing never ends the wait.
    let floor = u64::from(content.tick_hz / 2);
    let before = server.stats();
    let until = players.each_mut().map(|player| zombies(player, kind).0 + FOLLOWED_TICKS);
    let mut windows = [FloorWindows::new(floor), FloorWindows::new(floor)];
    let mut samples = [0_u64; 2];
    stand_until(&mut players, "the players to follow the horde", |n, player| {
        let (newest, told) = zombies(player, kind);
        assert_eq!(identities(&told), expected, "player {n} holds the horde as the first did");
        let oldest = told.iter().map(|(word, _)| newest - word).max().unwrap_or(0);
        let window = windows[n].note_under(newest, oldest, player.told_complete(), &server);
        assert_ne!(
            window,
            Window::Past,
            "player {n} holds a zombie unheard for {oldest} ticks, past the floor of {floor}"
        );
        samples[n] += 1;
        newest >= until[n] && server.stats().ticks >= before.ticks + FOLLOWED_TICKS && windows[n].qualifying > 0
    });
    let after = server.stats();
    assert!(after.mobs_hunting > before.mobs_hunting, "the horde hunted");
    let (waiting, unwanted) = (after.mobs_waiting - before.mobs_waiting, after.mobs_unwanted - before.mobs_unwanted);
    assert_eq!((waiting, unwanted), (0, 0), "zombies stood for {waiting} mob-ticks waiting and {unwanted} unwanted");
    let (untold, shed) = (after.actors_untold - before.actors_untold, after.actors_shed - before.actors_shed);
    assert_eq!((untold, shed), (0, 0), "the told wire left out {untold} actors and shed {shed}");
    println!("followed the horde of {horde} for {FOLLOWED_TICKS} ticks, samples {samples:?}");
    for (n, windows) in windows.iter().enumerate() {
        println!("player {n}: {}", windows.counts());
    }

    for player in &mut players {
        player.disconnect();
        player.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    }
    // The counters a demo server prints on stop.
    println!("{}", server.stop());
}

/// Samples one per tick from `from` through `to`, a complete set whose stalest word is `silence` behind, and the
/// server's skipped periods as `missed` says of each tick; the last sample's judgement.
fn sampled(windows: &mut FloorWindows, from: u64, to: u64, silence: u64, missed: impl Fn(u64) -> u64) -> Window {
    (from..=to).fold(Window::Unobserved, |_, tick| windows.note(tick, silence, true, missed(tick)))
}

#[test]
fn a_set_past_the_floor_in_a_whole_window_is_caught() {
    let mut windows = FloorWindows::new(15);
    assert_eq!(sampled(&mut windows, 100, 140, 15, |_| 0), Window::Within);
    assert_eq!(sampled(&mut windows, 141, 141, 16, |_| 0), Window::Past, "a sender that fell behind is caught");
}

#[test]
fn a_set_the_clock_skipped_periods_under_is_not_held_to_the_floor() {
    let mut windows = FloorWindows::new(15);
    // Two periods skipped at tick 130: a word of the sender's 14th tick back is 16 periods old.
    let skipping = |tick: u64| if tick >= 130 { 2 } else { 0 };
    assert_eq!(sampled(&mut windows, 100, 129, 15, skipping), Window::Within);
    for tick in 130..=145 {
        assert_eq!(windows.note(tick, 16, true, skipping(tick)), Window::Skipped, "tick {tick}");
    }
    // Once the window is clear of the skip, the floor holds again.
    assert_eq!(windows.note(146, 16, true, 2), Window::Past);
}

#[test]
fn a_tick_sampled_again_is_no_new_window() {
    let mut windows = FloorWindows::new(15);
    assert_eq!(sampled(&mut windows, 100, 140, 3, |_| 0), Window::Within);
    let held = windows.qualifying;
    for _ in 0..1000 {
        assert_eq!(windows.note(140, 3, true, 0), Window::Within);
    }
    assert_eq!(windows.qualifying, held, "a receiver frozen on one tick adds no window");
}

#[test]
fn an_incomplete_set_and_one_too_young_to_have_a_window_are_counted_not_dropped() {
    let mut windows = FloorWindows::new(15);
    assert_eq!(windows.note(100, 0, true, 0), Window::Unobserved);
    for tick in 101..=115 {
        assert_eq!(windows.note(tick, 0, true, 0), Window::Unobserved, "tick {tick}");
    }
    assert_eq!(windows.note(116, 3, false, 0), Window::Incomplete);
    assert_eq!(windows.note(117, 3, true, 0), Window::Within);
    assert_eq!((windows.qualifying, windows.incomplete, windows.skipped, windows.unobserved), (1, 1, 0, 16));
}
