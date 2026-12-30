//! Who plays, and which server they play on: a player is the key their client holds, and a server
//! the key it proves it holds, which the player pins on first use (D-PGXHPDFUMPM7NPDX). These hold
//! that the same player comes back to their character, and that a server whose key changed, or
//! that the player would not trust, is never joined.

use std::ffi::c_char;

use crate::support::{
    ANY_PORT, Player, ScriptedClient, server_log_line, shared, start_server, start_server_keyed, start_server_with,
    wait_for,
};
use mork_capi::state::{MorkConnState, MorkDecline, MorkPlayer, MorkTrustVerdict};
use mork_core::actors::position::MorkPosition;
use mork_core::movement::{MorkMovementMode, MoveInput};
use mork_core::net::test_peers::join_and_stall;
use mork_core::net::trust::{Credential, Fingerprint, Judgement};
use mork_core::predict::MorkPredictionCounts;
use mork_core::protocol::CloseCode;
use mork_core::session::MorkSessionSpec;
use mork_core::world::ChunkPos;
use mork_core::world::coords::CHUNK_EDGE_METRES;

const TICK_HZ: u32 = 30;
const FORWARD: MoveInput =
    MoveInput { forward: 127, strafe: 0, yaw: 0, pitch: 0, jump: false, descend: false, ..MoveInput::neutral() };
const STILL: MoveInput = MoveInput { forward: 0, ..FORWARD };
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

fn metres(at: &MorkPosition) -> [f64; 3] {
    std::array::from_fn(|axis| f64::from(at.chunk[axis]) * f64::from(CHUNK_EDGE_METRES) + f64::from(at.offset[axis]))
}

fn distance(from: &MorkPosition, to: &MorkPosition) -> f64 {
    let (from, to) = (metres(from), metres(to));
    (0..3).map(|axis| (to[axis] - from[axis]).powi(2)).sum::<f64>().sqrt()
}

/// Sends `input` for each of the next `ticks` ticks, one a tick as a client plays.
fn hold(client: &mut ScriptedClient, input: MoveInput, ticks: u64) {
    for _ in 0..ticks {
        let heard = client.view().last_server_tick;
        client.pump_until("the next tick", |view| view.last_server_tick > heard);
        client.walk(input);
    }
}

/// A key as the view carries its text.
fn shown(text: &[c_char]) -> String {
    text.iter().take_while(|char| **char != 0).map(|char| char::from(char.to_ne_bytes()[0])).collect()
}

fn standing(client: &mut ScriptedClient) -> MorkPlayer {
    client.stepping()
}

/// The facings a player is left with across sessions, distinct from each other and from the spawn facing (0),
/// and a nonzero pitch that must not survive into the next session.
const LEFT_FACING: u16 = 0x4000;
const TAKEN_FACING: u16 = 0x8000;
const LEFT_PITCH: i16 = -1000;

/// Lifts a player standing on `ground` straight up in Fly with `facing`, nonzero pitch and upward velocity so
/// nothing of pitch, mode or momentum may survive into the next session.
fn lift_into_pitched_flight(client: &mut ScriptedClient, ground: &MorkPlayer, facing: u16) {
    assert_eq!(client.choose_mode(MorkMovementMode::Fly).mode, MorkMovementMode::Fly);
    let rise = MoveInput { yaw: facing, pitch: LEFT_PITCH, jump: true, ..STILL };
    let hovering = wait_for(
        "pitched vertical flight",
        || {
            hold(client, rise, 1);
            client.player()
        },
        |p| {
            p.mode == MorkMovementMode::Fly
                && p.pitch == LEFT_PITCH
                && p.velocity[1] > 3.0
                && ground.position.to(&p.position)[1] > 0.5
        },
    );
    let [dx, _, dz] = ground.position.to(&hovering.position);
    assert!(dx.abs() < 1e-3 && dz.abs() < 1e-3, "vertical flight drifted horizontally: ({dx}, {dz})");
}

/// Walks the player away from where it stood facing `facing`, stops at rest on the ground, then lifts straight up in Fly
/// with a nonzero pitch and upward velocity so nothing of pitch, mode or momentum may survive into the next session;
/// returns the ground pose beneath it (exact horizontal x, z and saved yaw).
fn walk_away(client: &mut ScriptedClient, facing: u16) -> MorkPlayer {
    let stood = standing(client);
    hold(client, MoveInput { yaw: facing, ..FORWARD }, 30);
    // The way goes over ledges, and an input that comes a tick late carries the player on over one more: how long it
    // falls is not the test's to say.
    let ground = landed_at_rest(client, facing);
    assert!(distance(&stood.position, &ground.position) > 2.0, "the player did not walk away");
    assert_eq!(ground.yaw, facing, "the player was left facing the way it walked");
    lift_into_pitched_flight(client, &ground, facing);
    ground
}

/// What the server tells of a player taken up again before the player has sent an input: over where it was left,
/// facing as left, upright and walking, with nothing of the old session's pitch, flight, upward momentum or placement.
fn restored(client: &mut ScriptedClient, left: &MorkPlayer) {
    client.pump_until("the first word of the player", |view| view.player.tick > 0);
    let back = client.player();
    let [dx, _, dz] = left.position.to(&back.position);
    assert!(dx.abs() < 1e-3 && dz.abs() < 1e-3, "the player came back elsewhere horizontally: ({dx}, {dz})");
    assert_eq!(
        (back.yaw, back.pitch, back.mode),
        (left.yaw, 0, MorkMovementMode::Walk),
        "not facing as left, or not upright and walking"
    );
    assert_eq!((back.velocity[0], back.velocity[2]), (0.0, 0.0), "horizontal momentum survived");
    assert!(back.velocity[1] <= 0.0, "upward flight momentum survived: {:?}", back.velocity);
    assert_eq!(
        (back.placement, back.barred, back.told_position),
        (0, 0, mork_core::protocol::told_position(&back.position)),
        "{back:?}"
    );
}

/// Stands still in Walk until the player has landed at rest on the ground.
fn landed_at_rest(client: &mut ScriptedClient, yaw: u16) -> MorkPlayer {
    let rest = client.walk(MoveInput { yaw, ..STILL });
    client.pump_until("the player to land at rest", |view| {
        view.player.applied_seq >= rest
            && view.player.grounded != 0
            && view.player.velocity.iter().all(|s| s.abs() < 1e-3)
    });
    client.player()
}

fn leave(client: &mut ScriptedClient) {
    client.disconnect();
    client.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
}

/// Connects and waits for the trust question, or for the join to go past where it is asked.
fn connect_to_question(client: &mut ScriptedClient, address: std::net::SocketAddr) -> MorkConnState {
    client.connect(address);
    client.pump_until("the server's key to be judged", |view| {
        matches!(view.state, MorkConnState::Trusting | MorkConnState::Untrusted | MorkConnState::AwaitingContent)
    });
    // A key the player trusts leads on to the content, and the join goes on to the server's answer.
    if client.view().state == MorkConnState::AwaitingContent {
        client.finish_join();
    }
    client.view().state
}

#[test]
fn a_player_who_comes_back_stands_where_they_left_and_a_new_player_at_the_spawn() {
    let server = start_server(TICK_HZ, None);
    let mut first = ScriptedClient::start(None);
    first.enter(server.local_addr());
    // Hold a world in the first session so prediction accumulates history that an in-process rejoin must clear.
    first.begin_world(&SPEC);
    let left = walk_away(&mut first, LEFT_FACING);
    assert!(first.view().prediction.counts.eligible > 0, "first session ran prediction before leaving");
    first.end_world();
    leave(&mut first);
    wait_for("the seat to be free", || server.stats(), |stats| stats.seats_taken == 0);

    // Rejoin in-process on the same client: prediction state starts clean, and the character lands where left.
    first.enter(server.local_addr());
    let prediction = first.view().prediction;
    assert_eq!(
        (prediction.lead_ticks, prediction.clipped, prediction.pending, prediction.counts),
        (0, 0, 0, MorkPredictionCounts::default()),
        "in-process rejoin did not clear prediction history: {prediction:?}"
    );
    restored(&mut first, &left);
    let returned = landed_at_rest(&mut first, left.yaw);
    assert!(
        distance(&returned.position, &left.position) < 1e-3,
        "the player came back at {:?}, not where they left at {:?}",
        metres(&returned.position),
        metres(&left.position)
    );

    // Walk to a second ground point with a different yaw and lift into pitched flight before a second client
    // of the same player takes the character over: proves supersede teardown saves the live pose rather than
    // falling back to session 1's clean-leave record.
    let taken_from = walk_away(&mut first, TAKEN_FACING);
    assert!(distance(&left.position, &taken_from.position) > 2.0, "the second session moved away from left");
    let mut second = ScriptedClient::start_as(&first.player_folder(), None);
    second.enter(server.local_addr());
    first.pump_until("the first session to be told it was replaced", |view| view.state == MorkConnState::Replaced);
    restored(&mut second, &taken_from);
    let taken = landed_at_rest(&mut second, taken_from.yaw);
    assert!(
        distance(&taken.position, &taken_from.position) < 1e-3,
        "the character was not taken over where it stood: {:?} vs {:?}",
        metres(&taken.position),
        metres(&taken_from.position)
    );
    let stats = wait_for("the first session to be counted", || server.stats(), |stats| stats.sessions_replaced == 1);
    assert_eq!((stats.seats_taken, stats.sessions_ended_lost), (1, 0), "one character, played once");

    let mut stranger = ScriptedClient::start(None);
    stranger.enter(server.local_addr());
    let new = standing(&mut stranger);
    assert!(distance(&new.position, &left.position) > 1.0, "a new player took the first session's place");
    assert!(distance(&new.position, &taken_from.position) > 1.0, "a new player took the taken-over place");
    server.stop();
}

/// A stream window smaller than any chunk's answer, so that the first one the server sends backs up.
const STALLED_WINDOW: u32 = 600;

#[test]
fn a_player_whose_client_stopped_reading_takes_their_character_over_and_strangers_still_join() {
    let server = start_server(TICK_HZ, None);
    let address = server.local_addr();
    let runtime = tokio::runtime::Runtime::new().expect("a runtime for the stalled clients");
    let stall = |player: &Player| {
        let wants = (0..8).flat_map(|x| (0..8).map(move |y| ChunkPos::new(x, y, 0)));
        let stalled = runtime.block_on(join_and_stall(address, &player.key(), STALLED_WINDOW, wants)).expect("joined");
        wait_for("the server to be blocked", || stalled.blocks_the_server(), |blocked| *blocked);
        stalled
    };
    let player = Player::new();
    let stalled = stall(&player);
    let other = stall(&Player::new());

    // Taken over within the join's patience, or it would have been declined.
    ScriptedClient::start_as(&player, None).enter(address);
    wait_for("the stalled session to be closed", || stalled.closed_with(), Option::is_some);
    assert_eq!(stalled.closed_with(), Some(CloseCode::Replaced), "the stalled client was not told why");

    ScriptedClient::start(None).enter(address);
    assert_eq!(other.closed_with(), None, "a stranger joined only once no session was stalled");
    assert_eq!(server.stats().sessions_replaced, 1);
    server.stop();
}

#[test]
fn a_full_table_gives_a_new_player_the_place_of_one_who_came_and_went_but_not_of_one_who_stayed() {
    const KEEP_AFTER_S: u32 = 1;
    let server = start_server_with(TICK_HZ, None, |mut content| {
        content.capacity.players = 1;
        content.capacity.characters = 1;
        content.players.keep_character_after_s = KEEP_AFTER_S;
        content
    });
    let address = server.local_addr();
    let kit = shared().items().spawn_kit();
    let spawn_kit = kit.items();
    let spawn_wielded = spawn_kit[0];
    assert_ne!(spawn_kit[1], spawn_wielded, "the second slot holds a different item");
    let mut passing = ScriptedClient::start(None);
    passing.enter(address);
    let changed = passing.choose_hand(1);
    passing.pump_until("the passing player's hand to change", |view| view.player.applied_seq >= changed);
    assert_eq!(passing.player().wielded, spawn_kit[1]);
    leave(&mut passing);

    let mut staying = ScriptedClient::start(None);
    staying.enter(address);
    assert_eq!(server.stats().characters_replaced, 1, "the character of the one who came and went was not replaced");
    standing(&mut staying);
    assert_eq!(staying.player().wielded, spawn_wielded, "a replaced character starts with the spawn kit's first slot");
    hold(&mut staying, STILL, u64::from(KEEP_AFTER_S * TICK_HZ) * 3 / 2);
    leave(&mut staying);

    let mut stranger = ScriptedClient::start(None);
    stranger.join(address);
    assert_eq!(stranger.view().state, MorkConnState::Declined);
    assert_eq!(stranger.view().decline, MorkDecline::ServerFull);
    // The seat is free: what is full is the table of characters, and both logs say so.
    let detail = "every character is kept or played now: capacity.characters is 1";
    assert_eq!(stranger.view().decline_detail.text(), detail);
    let stranger_key = stranger.player_folder().key().fingerprint().to_string();
    server_log_line(&[&stranger_key, "declined by the server for server_full", detail]);

    staying.enter(address);
    assert_eq!(server.stats().characters_replaced, 1);
    server.stop();
}

#[test]
fn a_server_that_comes_back_with_another_key_is_refused_without_a_question() {
    let kept = Credential::generate();
    let server = start_server_keyed(TICK_HZ, &kept, ANY_PORT);
    let address = server.local_addr();
    let player = Player::new();
    let mut client = ScriptedClient::start_as(&player, None);

    // Refusing trust leaves no pin, starts no session, and asks again next time.
    assert_eq!(connect_to_question(&mut client, address), MorkConnState::Trusting);
    let trust = client.view().trust;
    assert_eq!(trust.verdict, MorkTrustVerdict::Asked);
    // The text the server's operator reads in its log, where `main` prints the key's `Display`.
    assert_eq!(shown(&trust.offered), kept.fingerprint().to_string(), "the player is shown the key the server proved");
    assert_eq!(shown(&trust.pinned), "", "a new server has no pin");
    assert_eq!(server.stats().sessions_started, 0, "nothing is said to a server the player has not trusted");
    let offered = Fingerprint::parse(&shown(&trust.offered)).expect("the key's text reads back");
    client.trust(false);
    client.pump_until("the refusal", |view| view.state == MorkConnState::Untrusted);
    assert_eq!(client.view().trust.verdict, MorkTrustVerdict::Refused);
    let stats = server.stats();
    assert_eq!((stats.sessions_started, stats.seats_taken), (0, 0), "the server never heard from the player");
    assert_eq!(player.pins().judge(address, offered).expect("the pins read"), Judgement::Unknown);

    // Asked again, dropping the question leaves no pin either.
    assert_eq!(connect_to_question(&mut client, address), MorkConnState::Trusting, "a refusal is not remembered");
    client.disconnect();
    client.pump_until("the question to be dropped", |view| view.state == MorkConnState::Closed);

    // Trusting pins the server's key, and the next join connects on its pin without asking.
    assert_eq!(connect_to_question(&mut client, address), MorkConnState::Trusting);
    client.trust(true);
    client.finish_join();
    assert_eq!(client.view().state, MorkConnState::Connected, "the trusted server welcomes the player");
    assert_eq!(player.pins().judge(address, kept.fingerprint()).expect("the pins read"), Judgement::Pinned);
    leave(&mut client);
    assert_eq!(
        connect_to_question(&mut client, address),
        MorkConnState::Connected,
        "a pinned server is not asked about"
    );
    assert_eq!(client.view().trust.verdict, MorkTrustVerdict::None);
    leave(&mut client);
    server.stop();

    // Started again on its key, it is the same server.
    let server = start_server_keyed(TICK_HZ, &kept, address);
    assert_eq!(connect_to_question(&mut client, address), MorkConnState::Connected);
    leave(&mut client);
    server.stop();

    let other = Credential::generate();
    let server = start_server_keyed(TICK_HZ, &other, address);
    for _ in 0..2 {
        assert_eq!(
            connect_to_question(&mut client, address),
            MorkConnState::Untrusted,
            "a changed key is never asked about"
        );
        let trust = client.view().trust;
        assert_eq!(trust.verdict, MorkTrustVerdict::Changed);
        assert_eq!(shown(&trust.offered), other.fingerprint().to_string(), "the player is shown the key now offered");
        assert_eq!(shown(&trust.pinned), kept.fingerprint().to_string(), "and the one they trusted");
    }
    assert_eq!(server.stats().sessions_started, 0, "nothing is said to a server whose key changed");
    let pins = player.pins();
    assert_eq!(pins.judge(address, kept.fingerprint()).expect("the pins read"), Judgement::Pinned, "the pin is kept");
    server.stop();
}
