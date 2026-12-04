//! Headless scenarios of the join: a client and a server that agree, and each way they may not. A
//! refusal reaches the client through its view as a code, never as a connect failure, and the
//! client can join again afterwards.

mod support;

use mork_capi::state::{MorkConnState, MorkRefusal};
use mork_core::announcement::MorkAnnouncement;
use mork_core::identity::BUILD_ID;
use mork_core::net::client;
use mork_core::protocol::{JoinRefusal, Message};
use mork_core::session::MorkSessionSpec;
use support::{
    ScriptedClient, shipped_announcement, start_server, start_server_announcing, start_server_with, wait_for,
};

const TICK_HZ: u32 = 50;

/// Joins `server` as `client` and waits for the answer, whichever it is.
fn join(client: &mut ScriptedClient, server: &mork_server::Server) -> MorkConnState {
    client.connect(server.local_addr());
    client.pump_until("the answer to the hello", |view| {
        matches!(view.state, MorkConnState::Connected | MorkConnState::Declined)
    });
    client.view().state
}

#[test]
fn a_client_that_agrees_is_welcomed_and_told_what_the_server_is() {
    let server = start_server(TICK_HZ, None);
    let mut client = ScriptedClient::start(None);

    assert_eq!(join(&mut client, &server), MorkConnState::Connected);

    let view = client.view();
    assert_eq!(view.announcement, shipped_announcement());
    assert_eq!(view.announcement.build_id, BUILD_ID);
    assert_eq!(view.refusal, MorkRefusal::None);
    // The session block is sized from the announcement the view holds.
    client.begin_world(&MorkSessionSpec { resident_chunks: 4, spare_slots: 1, actors: 0, columns: 9, mesh_pages: 64 });
    client.end_world();
}

/// Joins as the shipped content with `skew` applied to what the server announces, and returns the
/// view's refusal and what the view then holds of the announcement.
fn refused_for_server_skew(skew: fn(&mut MorkAnnouncement)) -> (MorkRefusal, MorkAnnouncement) {
    let mut announced = shipped_announcement();
    skew(&mut announced);
    let server = start_server_announcing(&announced);
    let mut client = ScriptedClient::start(None);
    assert_eq!(join(&mut client, &server), MorkConnState::Declined);
    let view = client.view();
    (view.refusal, view.announcement)
}

#[test]
fn a_server_of_another_worldgen_version_is_refused_with_its_reason() {
    let (refusal, seen) = refused_for_server_skew(|server| server.worldgen_version += 1);
    assert_eq!(refusal, MorkRefusal::WorldgenVersion);
    assert_eq!(seen.worldgen_version, shipped_announcement().worldgen_version + 1, "the view shows what was announced");
}

#[test]
fn a_server_of_other_structural_content_is_refused_with_its_reason() {
    let (refusal, _) = refused_for_server_skew(|server| server.content.structural += 1);
    assert_eq!(refusal, MorkRefusal::StructuralContent);
}

#[test]
fn a_server_of_other_values_is_refused_with_its_reason() {
    let (refusal, _) = refused_for_server_skew(|server| server.content.full += 1);
    assert_eq!(refusal, MorkRefusal::FullContent);
}

#[test]
fn a_server_of_another_build_is_joined_all_the_same() {
    let mut announced = shipped_announcement();
    announced.build_id = [b'f'; BUILD_ID.len()];
    announced.build_id[BUILD_ID.len() - 1] = 0;
    let server = start_server_announcing(&announced);
    let mut client = ScriptedClient::start(None);

    assert_eq!(join(&mut client, &server), MorkConnState::Connected);
    assert_eq!(client.view().announcement.build_id, announced.build_id, "the build is told, not judged");
}

#[test]
fn a_client_of_another_protocol_version_is_declined_by_the_server_at_its_hello() {
    let server = start_server(TICK_HZ, None);
    let old = shipped_announcement().protocol_version - 1;
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");

    let answer = runtime.block_on(client::hello_as_version(server.local_addr(), old));

    assert!(
        matches!(answer, Ok(Message::Declined { reason: JoinRefusal::ProtocolVersion })),
        "a reason, not an announcement: {answer:?}"
    );
    let stats = wait_for("the server to count the decline", || server.stats(), |stats| stats.declined() == 1);
    assert_eq!(stats.declined_for(JoinRefusal::ProtocolVersion), 1);
    assert_eq!((stats.sessions_started, stats.sessions_ended_clean, stats.sessions_ended_lost), (1, 0, 0));
}

#[test]
fn a_server_of_another_protocol_version_declines_a_client_that_speaks_ours() {
    let mut announced = shipped_announcement();
    announced.protocol_version += 1;
    let server = start_server_announcing(&announced);
    let mut client = ScriptedClient::start(None);

    assert_eq!(join(&mut client, &server), MorkConnState::Declined);
    assert_eq!(client.view().refusal, MorkRefusal::ProtocolVersion);
}

#[test]
fn a_full_server_refuses_a_join_with_its_reason_and_a_freed_seat_is_taken_again() {
    let server = start_server_with(TICK_HZ, None, |mut content| {
        content.capacity.players = 1;
        content
    });
    let (mut first, mut second) = (ScriptedClient::start(None), ScriptedClient::start(None));

    assert_eq!(join(&mut first, &server), MorkConnState::Connected);
    assert_eq!(join(&mut second, &server), MorkConnState::Declined);
    assert_eq!(second.view().refusal, MorkRefusal::ServerFull);
    let stats = wait_for("the server to count the refusal", || server.stats(), |stats| stats.declined() == 1);
    assert_eq!(stats.declined_for(JoinRefusal::ServerFull), 1);
    assert_eq!(stats.connections.len(), 1, "the refused client took no seat");

    first.disconnect();
    first.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    wait_for("the seat to be free", || server.stats(), |stats| stats.seats_held == 0);
    assert_eq!(join(&mut second, &server), MorkConnState::Connected);
    assert_eq!(second.view().refusal, MorkRefusal::None);
}

#[test]
fn a_declined_client_may_join_another_server_and_a_refused_one_counts_the_reason() {
    let skewed = start_server_announcing(&MorkAnnouncement {
        worldgen_version: shipped_announcement().worldgen_version + 1,
        ..shipped_announcement()
    });
    let right = start_server(TICK_HZ, None);
    let mut client = ScriptedClient::start(None);

    assert_eq!(join(&mut client, &skewed), MorkConnState::Declined);
    // The client's refusal reaches the server before it has admitted anyone, and it counts it as
    // the decline it is, not as a clean session.
    let stats = wait_for("the server to count the decline", || skewed.stats(), |stats| stats.declined() == 1);
    assert_eq!(stats.declined_for(JoinRefusal::WorldgenVersion), 1);
    assert_eq!((stats.sessions_ended_clean, stats.sessions_ended_lost), (0, 0));

    assert_eq!(join(&mut client, &right), MorkConnState::Connected);
    assert_eq!(client.view().refusal, MorkRefusal::None, "a join starts afresh");
}
