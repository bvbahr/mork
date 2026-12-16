//! The demo's horde (`content/sets/demo-horde.content.ts`), the told slice's tracer: two players join a server of
//! the set the demo servers run, and each is told every zombie its content stands about the spawn, every word within
//! the floor interval, for as long as they follow it. What the told wire guarantees is the sender's module tests' and
//! the shared world's horde hold; this holds the set the owner plays to it. Its own binary, because its scenario runs
//! on that set, and a process runs on one content set.

mod support;

use std::collections::BTreeSet;
use std::time::Duration;

use mork_capi::state::MorkConnState;
use mork_core::content::{ClientContent, Local};
use mork_core::protocol::ActorWire;
use mork_core::session::MorkSessionSpec;
use mork_core::world::coords::VOXEL_METRES;
use mork_test_support::wall::HangGuard;
use support::{ScriptedClient, content_folder, server_content, shared, start_server};

const SET: &str = "demo-horde";
/// The slice's criterion: a horde of at least 48.
const LEAST_HORDE: usize = 48;
/// How long the players follow the horde once each is told all of it: two seconds of ticks, four floor intervals.
const FOLLOWED_TICKS: u64 = 60;
/// A player who reads the told set: no chunks wanted, and no actors drawn.
const SPEC: MorkSessionSpec = MorkSessionSpec {
    resident_chunks: 4,
    spare_slots: 2,
    actors: 0,
    columns: 9,
    mesh_pages: 64,
    predicted_builds: 0,
    predicted_slots: 0,
};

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
    let client = ClientContent::load(&content_folder()).expect("the set's client content loads");
    let horde = content.world.mobs.len();
    assert!(horde >= LEAST_HORDE, "the set stands {horde} mobs, fewer than the horde's {LEAST_HORDE}");
    assert!(
        client.world.remote_actors >= content.capacity.actors,
        "the set's client draws {} actors, fewer than the {} the server may tell it of",
        client.world.remote_actors,
        content.capacity.actors
    );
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
    for player in &mut players {
        player.enter(server.local_addr());
        player.begin_world(&SPEC);
    }
    stand_until(&mut players, "every player to be told the whole horde, the ground about them held", |_, player| {
        zombies(player, kind).1.len() == horde && server.stats().residency_settled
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

    // Followed for a while, each player holds every zombie, each word within the floor interval, and the told wire
    // leaves out and sheds no actor; and the sim steps every zombie, none standing still on ground it does not hold.
    // Each player's window is its own newest tick moving on, so a player that stops hearing never ends it.
    let floor = u64::from(content.tick_hz / 2);
    let before = server.stats();
    let until = players.each_mut().map(|player| zombies(player, kind).0 + FOLLOWED_TICKS);
    let mut samples = [0_u64; 2];
    stand_until(&mut players, "the players to follow the horde", |n, player| {
        let (newest, told) = zombies(player, kind);
        assert_eq!(identities(&told), expected, "player {n} holds the horde as the first did");
        let oldest = told.iter().map(|(word, _)| newest - word).max().unwrap_or(0);
        assert!(oldest <= floor, "player {n} holds a zombie unheard for {oldest} ticks, past the floor of {floor}");
        samples[n] += 1;
        newest >= until[n]
    });
    let after = server.stats();
    assert!(after.mobs_hunting > before.mobs_hunting, "the horde hunted");
    let stalled = after.mobs_stalled - before.mobs_stalled;
    assert_eq!(stalled, 0, "zombies stood still for want of the ground about them for {stalled} mob-ticks");
    let (untold, shed) = (after.actors_untold - before.actors_untold, after.actors_shed - before.actors_shed);
    assert_eq!((untold, shed), (0, 0), "the told wire left out {untold} actors and shed {shed}");
    println!("followed the horde of {horde} for {FOLLOWED_TICKS} ticks, samples {samples:?}");

    for player in &mut players {
        player.disconnect();
        player.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    }
    // The counters a demo server prints on stop.
    println!("{}", server.stop());
}
