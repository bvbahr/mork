//! Headless scenarios of the join: a client and a server that agree, and each way they may not. A
//! decline reaches the client through its view as a code, never as a connect failure, and the
//! client can join again afterwards.

use crate::support::{
    ScriptedClient, content_announcement, start_server, start_server_announcing, start_server_with, wait_for,
};
use mork_capi::state::{MorkConnState, MorkDecline};
use mork_core::announcement::MorkAnnouncement;
use mork_core::identity::BUILD_ID;
use mork_core::net::client;
use mork_core::protocol::{Decline, Message};
use mork_core::session::MorkSessionSpec;

const TICK_HZ: u32 = 50;

/// Joins `server` as `client` and waits for the answer, whichever it is.
fn join(client: &mut ScriptedClient, server: &mork_server::Server) -> MorkConnState {
    client.join(server.local_addr());
    client.view().state
}

#[test]
fn a_client_that_agrees_is_welcomed_and_told_what_the_server_is() {
    let server = start_server(TICK_HZ, None);
    let mut client = ScriptedClient::start(None);

    assert_eq!(join(&mut client, &server), MorkConnState::Connected);

    let view = client.view();
    assert_eq!(view.announcement, content_announcement());
    assert_eq!(view.announcement.build_id, BUILD_ID);
    assert_eq!(view.decline, MorkDecline::None);
    // The session block is sized from the announcement the view holds.
    client.begin_world(&MorkSessionSpec { resident_chunks: 4, spare_slots: 1, actors: 0, columns: 9, mesh_pages: 64 });
    client.end_world();
}

/// Joins as the content, with `skew` applied to what the server announces, and returns the
/// view's decline and what the view then holds of the announcement.
fn declined_for_server_skew(skew: fn(&mut MorkAnnouncement)) -> (MorkDecline, MorkAnnouncement) {
    let mut announced = content_announcement();
    skew(&mut announced);
    let server = start_server_announcing(&announced);
    let mut client = ScriptedClient::start(None);
    assert_eq!(join(&mut client, &server), MorkConnState::Declined);
    let view = client.view();
    (view.decline, view.announcement)
}

#[test]
fn a_server_of_another_worldgen_version_is_declined_with_its_reason() {
    let (decline, seen) = declined_for_server_skew(|server| server.worldgen_version += 1);
    assert_eq!(decline, MorkDecline::WorldgenVersion);
    assert_eq!(seen.worldgen_version, content_announcement().worldgen_version + 1, "the view shows what was announced");
}

#[test]
fn a_server_of_other_structural_content_is_declined_with_its_reason() {
    let (decline, _) = declined_for_server_skew(|server| server.content.structural += 1);
    assert_eq!(decline, MorkDecline::StructuralContent);
}

#[test]
fn a_server_of_other_values_is_declined_with_its_reason() {
    let (decline, _) = declined_for_server_skew(|server| server.content.full += 1);
    assert_eq!(decline, MorkDecline::FullContent);
}

#[test]
fn a_server_of_another_build_is_joined_all_the_same() {
    let mut announced = content_announcement();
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
    let old = content_announcement().protocol_version - 1;
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");

    let answer = runtime.block_on(client::hello_as_version(server.local_addr(), old));

    assert!(
        matches!(answer, Ok(Message::Declined { reason: Decline::ProtocolVersion })),
        "a reason, not an announcement: {answer:?}"
    );
    let stats = wait_for("the server to count the decline", || server.stats(), |stats| stats.declined() == 1);
    assert_eq!(stats.declined_for(Decline::ProtocolVersion), 1);
    assert_eq!((stats.sessions_started, stats.sessions_ended_clean, stats.sessions_ended_lost), (1, 0, 0));
}

#[test]
fn a_server_of_another_protocol_version_declines_a_client_that_speaks_ours() {
    let mut announced = content_announcement();
    announced.protocol_version += 1;
    let server = start_server_announcing(&announced);
    let mut client = ScriptedClient::start(None);

    assert_eq!(join(&mut client, &server), MorkConnState::Declined);
    assert_eq!(client.view().decline, MorkDecline::ProtocolVersion);
}

#[test]
fn a_full_server_declines_a_join_with_its_reason_and_a_freed_seat_is_taken_again() {
    let server = start_server_with(TICK_HZ, None, |mut content| {
        content.capacity.players = 1;
        content
    });
    let (mut first, mut second) = (ScriptedClient::start(None), ScriptedClient::start(None));

    assert_eq!(join(&mut first, &server), MorkConnState::Connected);
    assert_eq!(join(&mut second, &server), MorkConnState::Declined);
    assert_eq!(second.view().decline, MorkDecline::ServerFull);
    let stats = wait_for("the server to count the decline", || server.stats(), |stats| stats.declined() == 1);
    assert_eq!(stats.declined_for(Decline::ServerFull), 1);
    assert_eq!(stats.connections.len(), 1, "the declined client took no seat");

    first.disconnect();
    first.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    wait_for("the seat to be free", || server.stats(), |stats| stats.seats_taken == 0);
    assert_eq!(join(&mut second, &server), MorkConnState::Connected);
    assert_eq!(second.view().decline, MorkDecline::None);
}

#[test]
fn a_client_that_declines_a_server_may_join_another_and_the_declined_server_counts_the_reason() {
    let skewed = start_server_announcing(&MorkAnnouncement {
        worldgen_version: content_announcement().worldgen_version + 1,
        ..content_announcement()
    });
    let right = start_server(TICK_HZ, None);
    let mut client = ScriptedClient::start(None);

    assert_eq!(join(&mut client, &skewed), MorkConnState::Declined);
    // The client's decline reaches the server before it has admitted anyone, and it counts it as
    // the decline it is, not as a clean session.
    let stats = wait_for("the server to count the decline", || skewed.stats(), |stats| stats.declined() == 1);
    assert_eq!(stats.declined_for(Decline::WorldgenVersion), 1);
    assert_eq!((stats.sessions_ended_clean, stats.sessions_ended_lost), (0, 0));

    assert_eq!(join(&mut client, &right), MorkConnState::Connected);
    assert_eq!(client.view().decline, MorkDecline::None, "a join starts afresh");
}
