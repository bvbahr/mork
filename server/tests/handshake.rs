//! Headless scenarios of the join: a client and a server that agree, and each way they may not. A
//! refusal reaches the client through its view as a code, never as a connect failure, and the
//! client can join again afterwards.

mod support;

use mork_capi::state::MorkConnState;
use mork_core::announcement::MorkAnnouncement;
use mork_core::identity::BUILD_ID;
use mork_core::protocol::JoinRefusal;
use mork_core::session::MorkSessionSpec;
use support::{ScriptedClient, shipped_announcement, start_server, start_server_announcing, wait_for};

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
    assert_eq!(view.refusal, 0);
    // The session block is sized from the announcement the view holds.
    client.begin_world(&MorkSessionSpec { resident_chunks: 4, spare_slots: 1 });
    client.end_world();
}

/// Joins as the shipped content with `skew` applied to what the server announces, and returns the
/// view's refusal and what the view then holds of the announcement.
fn refused_for_server_skew(skew: fn(&mut MorkAnnouncement)) -> (u32, MorkAnnouncement) {
    let mut announced = shipped_announcement();
    skew(&mut announced);
    let server = start_server_announcing(&announced);
    let mut client = ScriptedClient::start(None);
    assert_eq!(join(&mut client, &server), MorkConnState::Declined);
    let view = client.view();
    (view.refusal, view.announcement)
}

fn code(refusal: JoinRefusal) -> u32 {
    u32::from(refusal as u8)
}

#[test]
fn a_server_of_another_worldgen_version_is_refused_with_its_reason() {
    let (refusal, seen) = refused_for_server_skew(|server| server.worldgen_version += 1);
    assert_eq!(refusal, code(JoinRefusal::WorldgenVersion));
    assert_eq!(seen.worldgen_version, shipped_announcement().worldgen_version + 1, "the view shows what was announced");
}

#[test]
fn a_server_of_other_structural_content_is_refused_with_its_reason() {
    let (refusal, _) = refused_for_server_skew(|server| server.content.structural += 1);
    assert_eq!(refusal, code(JoinRefusal::StructuralContent));
}

#[test]
fn a_server_of_other_values_is_refused_with_its_reason() {
    let (refusal, _) = refused_for_server_skew(|server| server.content.full += 1);
    assert_eq!(refusal, code(JoinRefusal::FullContent));
}

#[test]
fn a_server_of_another_build_is_joined_all_the_same() {
    let mut announced = shipped_announcement();
    announced.build_id = [b'f'; BUILD_ID.len()];
    let server = start_server_announcing(&announced);
    let mut client = ScriptedClient::start(None);

    assert_eq!(join(&mut client, &server), MorkConnState::Connected);
    assert_eq!(client.view().announcement.build_id, announced.build_id, "the build is told, not judged");
}

#[test]
fn a_client_of_another_protocol_version_is_declined_by_the_server_at_its_hello() {
    let server = start_server(TICK_HZ, None);
    let old =
        MorkAnnouncement { protocol_version: shipped_announcement().protocol_version - 1, ..shipped_announcement() };
    let mut client = ScriptedClient::start_as(None, &old);

    assert_eq!(join(&mut client, &server), MorkConnState::Declined);

    let view = client.view();
    assert_eq!(view.refusal, code(JoinRefusal::ProtocolVersion), "a reason, not a connect failure");
    assert_eq!(view.announcement, MorkAnnouncement::default(), "the server said nothing but no");
    let stats = wait_for("the server to count the decline", || server.stats(), |stats| stats.sessions_declined == 1);
    assert_eq!((stats.sessions_started, stats.sessions_ended_clean, stats.sessions_ended_lost), (1, 0, 0));
}

#[test]
fn a_server_of_another_protocol_version_declines_a_client_that_speaks_ours() {
    let mut announced = shipped_announcement();
    announced.protocol_version += 1;
    let server = start_server_announcing(&announced);
    let mut client = ScriptedClient::start(None);

    assert_eq!(join(&mut client, &server), MorkConnState::Declined);
    assert_eq!(client.view().refusal, code(JoinRefusal::ProtocolVersion));
}

#[test]
fn a_declined_client_may_join_another_server_and_a_refused_one_leaves_cleanly() {
    let skewed = start_server_announcing(&MorkAnnouncement {
        worldgen_version: shipped_announcement().worldgen_version + 1,
        ..shipped_announcement()
    });
    let right = start_server(TICK_HZ, None);
    let mut client = ScriptedClient::start(None);

    assert_eq!(join(&mut client, &skewed), MorkConnState::Declined);
    // The client's own refusal ends the session with a goodbye, which the server counts.
    let stats = wait_for("the server to count the goodbye", || skewed.stats(), |stats| stats.sessions_ended_clean == 1);
    assert_eq!((stats.sessions_declined, stats.sessions_ended_lost), (0, 0));

    assert_eq!(join(&mut client, &right), MorkConnState::Connected);
    assert_eq!(client.view().refusal, 0, "a join starts afresh");
}
