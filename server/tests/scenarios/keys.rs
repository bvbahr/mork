//! Who plays, and which server they play on: a player is the key their client holds, and a server
//! the key it proves it holds, which the player pins on first use (D-PGXHPDFUMPM7NPDX). These hold
//! that the same player comes back to their character, and that a server whose key changed, or
//! that the player would not trust, is never joined.

use std::ffi::c_char;

use crate::support::{
    ANY_PORT, Player, ScriptedClient, server_log_line, start_server, start_server_keyed, start_server_with, wait_for,
};
use mork_capi::state::{MorkConnState, MorkDecline, MorkPlayer, MorkTrustVerdict};
use mork_core::actors::position::MorkPosition;
use mork_core::movement::MoveInput;
use mork_core::net::test_peers::join_and_stall;
use mork_core::net::trust::{Credential, Fingerprint, Judgement};
use mork_core::protocol::CloseCode;
use mork_core::world::ChunkPos;
use mork_core::world::coords::CHUNK_EDGE_METRES;

const TICK_HZ: u32 = 30;
const FORWARD: MoveInput = MoveInput { forward: 127, strafe: 0, yaw: 0, pitch: 0, jump: false };
const STILL: MoveInput = MoveInput { forward: 0, strafe: 0, yaw: 0, pitch: 0, jump: false };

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

fn landed(client: &mut ScriptedClient) -> MorkPlayer {
    client.pump_until("the player to land", |view| view.player.tick > 0 && view.player.grounded != 0);
    client.player()
}

/// Walks the player away from where it landed and stops; where it then stands.
fn walk_away(client: &mut ScriptedClient) -> MorkPlayer {
    let landed = landed(client);
    hold(client, FORWARD, 30);
    hold(client, STILL, 10);
    let stands = client.player();
    assert!(distance(&landed.position, &stands.position) > 2.0, "the player did not walk away");
    stands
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
    let left = walk_away(&mut first);
    leave(&mut first);
    let player = first.player_folder();
    // The client is gone too, as when the game is quit: only the player's folder remains.
    drop(first);
    wait_for("the seat to be free", || server.stats(), |stats| stats.seats_taken == 0);

    let mut back = ScriptedClient::start_as(&player, None);
    back.enter(server.local_addr());
    let returned = landed(&mut back);
    assert!(
        distance(&returned.position, &left.position) < 1e-3,
        "the player came back at {:?}, not where they left at {:?}",
        metres(&returned.position),
        metres(&left.position)
    );

    let mut stranger = ScriptedClient::start(None);
    stranger.enter(server.local_addr());
    let new = landed(&mut stranger);
    assert!(distance(&new.position, &left.position) > 1.0, "a new player took the other's place");
    server.stop();
}

#[test]
fn a_player_who_joins_from_a_second_client_takes_their_character_over() {
    let server = start_server(TICK_HZ, None);
    let mut first = ScriptedClient::start(None);
    first.enter(server.local_addr());
    let left = walk_away(&mut first);

    let mut second = ScriptedClient::start_as(&first.player_folder(), None);
    second.enter(server.local_addr());
    first.pump_until("the first session to be told it was replaced", |view| view.state == MorkConnState::Replaced);
    let taken = landed(&mut second);
    assert!(distance(&taken.position, &left.position) < 1e-3, "the character was not taken over where it stood");

    let stats = wait_for("the first session to be counted", || server.stats(), |stats| stats.sessions_replaced == 1);
    assert_eq!((stats.seats_taken, stats.sessions_ended_lost), (1, 0), "one character, played once");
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
    let mut passing = ScriptedClient::start(None);
    passing.enter(address);
    leave(&mut passing);
    wait_for("the seat to be free", || server.stats(), |stats| stats.seats_taken == 0);

    let mut staying = ScriptedClient::start(None);
    staying.enter(address);
    assert_eq!(server.stats().characters_replaced, 1, "the character of the one who came and went was not replaced");
    landed(&mut staying);
    hold(&mut staying, STILL, u64::from(KEEP_AFTER_S * TICK_HZ) * 3 / 2);
    leave(&mut staying);
    wait_for("the seat to be free", || server.stats(), |stats| stats.seats_taken == 0);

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
fn a_new_server_is_asked_about_once_and_then_joined_on_its_pin() {
    let key = Credential::generate();
    let server = start_server_keyed(TICK_HZ, &key, ANY_PORT);
    let address = server.local_addr();
    let mut client = ScriptedClient::start(None);

    assert_eq!(connect_to_question(&mut client, address), MorkConnState::Trusting);
    let trust = client.view().trust;
    assert_eq!(trust.verdict, MorkTrustVerdict::Asked);
    // The text the server's operator reads in its log, where `main` prints the key's `Display`.
    assert_eq!(shown(&trust.offered), key.fingerprint().to_string(), "the player is shown the key the server proved");
    assert_eq!(shown(&trust.pinned), "", "a new server has no pin");
    assert_eq!(server.stats().sessions_started, 0, "nothing is said to a server the player has not trusted");

    client.trust(true);
    client.finish_join();
    assert_eq!(client.view().state, MorkConnState::Connected, "the trusted server welcomes the player");
    let pins = client.player_folder().pins();
    assert_eq!(pins.judge(address, key.fingerprint()).expect("the pins read"), Judgement::Pinned);
    leave(&mut client);

    assert_eq!(
        connect_to_question(&mut client, address),
        MorkConnState::Connected,
        "a pinned server is not asked about"
    );
    assert_eq!(client.view().trust.verdict, MorkTrustVerdict::None);
    server.stop();
}

#[test]
fn a_server_the_player_does_not_trust_is_never_joined_and_is_asked_about_again() {
    let server = start_server(TICK_HZ, None);
    let address = server.local_addr();
    let mut client = ScriptedClient::start(None);

    assert_eq!(connect_to_question(&mut client, address), MorkConnState::Trusting);
    let offered = client.view().trust.offered;
    client.trust(false);
    client.pump_until("the refusal", |view| view.state == MorkConnState::Untrusted);
    assert_eq!(client.view().trust.verdict, MorkTrustVerdict::Refused);
    let stats = server.stats();
    assert_eq!((stats.sessions_started, stats.seats_taken), (0, 0), "the server never heard from the player");
    let pins = client.player_folder().pins();
    let offered = Fingerprint::parse(&shown(&offered)).expect("the key's text reads back");
    assert_eq!(pins.judge(address, offered).expect("the pins read"), Judgement::Unknown);

    assert_eq!(connect_to_question(&mut client, address), MorkConnState::Trusting, "a refusal is not remembered");
    client.disconnect();
    client.pump_until("the question to be dropped", |view| view.state == MorkConnState::Closed);
    server.stop();
}

#[test]
fn a_server_that_comes_back_with_another_key_is_refused_without_a_question() {
    let kept = Credential::generate();
    let server = start_server_keyed(TICK_HZ, &kept, ANY_PORT);
    let address = server.local_addr();
    let player = Player::new();
    let mut client = ScriptedClient::start_as(&player, None);
    client.enter(address);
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
