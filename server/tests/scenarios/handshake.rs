//! Headless scenarios of the join: a client and a server that agree, and each way they may not. A
//! decline reaches the client through its view as a code, never as a connect failure, and the
//! client can join again afterwards. Each decline's detail, what differed, reaches the client's
//! view, from which the client logs it, and the server's log, whichever side declined
//! (D-WKXBE4UQWRSC7MZS).

use crate::support::{
    ScriptedClient, content_announcement, server_log_line, start_server, start_server_announcing, start_server_with,
    wait_for,
};
use mork_capi::state::{MorkConnState, MorkDecline};
use mork_core::announcement::MorkAnnouncement;
use mork_core::identity::BUILD_ID;
use mork_core::net::client;
use mork_core::net::test_peers::decline_announced;
use mork_core::net::trust::Credential;
use mork_core::protocol::{Decline, Message, MorkDeclineDetail};
use mork_core::session::MorkSessionSpec;

const TICK_HZ: u32 = 50;

/// Joins `server` as `client` and waits for the answer, whichever it is.
fn join(client: &mut ScriptedClient, server: &mork_server::Server) -> MorkConnState {
    client.join(server.local_addr());
    client.view().state
}

/// The text a client's player key is logged by.
fn key_of(client: &ScriptedClient) -> String {
    client.player_folder().key().fingerprint().to_string()
}

/// A digest as both logs give it.
fn hex(digest: u64) -> String {
    format!("{digest:#018x}")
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
    assert_eq!(view.decline_detail, MorkDeclineDetail::NONE);
    // The session block is sized from the announcement the view holds.
    client.begin_world(&MorkSessionSpec { resident_chunks: 4, spare_slots: 1, actors: 0, columns: 9, mesh_pages: 64 });
    client.end_world();
}

/// Joins as the content, with `skew` applied to what the server announces, and returns the
/// view's decline and what the view then holds of the announcement; and checks that the client's
/// view and the server's log both give `detail`, the client having declined.
fn declined_for_server_skew(skew: fn(&mut MorkAnnouncement), detail: &str) -> (MorkDecline, MorkAnnouncement) {
    let mut announced = content_announcement();
    skew(&mut announced);
    let server = start_server_announcing(&announced);
    let mut client = ScriptedClient::start(None);
    let key = key_of(&client);
    assert_eq!(join(&mut client, &server), MorkConnState::Declined);
    let view = client.view();
    assert_eq!(view.decline_detail.text(), detail);
    let reason =
        Decline::all().into_iter().find(|reason| MorkDecline::from(*reason) == view.decline).expect("a reason");
    server_log_line(&[&key, &format!("declined by the client for {}: {detail}", reason.name())]);
    (view.decline, view.announcement)
}

#[test]
fn a_server_of_another_worldgen_version_is_declined_with_its_reason() {
    let ours = content_announcement().worldgen_version;
    let detail = format!("the worldgen version: client {ours}, server {}", ours + 1);
    let (decline, seen) = declined_for_server_skew(|server| server.worldgen_version += 1, &detail);
    assert_eq!(decline, MorkDecline::WorldgenVersion);
    assert_eq!(seen.worldgen_version, ours + 1, "the view shows what was announced");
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
fn a_client_of_another_protocol_is_declined_by_the_server_at_its_hello() {
    let server = start_server(TICK_HZ, None);
    let ours = content_announcement().protocol_digest;
    let other = ours ^ 1;
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");

    let answer = runtime.block_on(client::hello_with_digest(server.local_addr(), other));

    let detail = format!("the protocol digest: client {}, server {}", hex(other), hex(ours));
    let Ok(Message::Declined { reason: Decline::ProtocolDigest, detail: told }) = answer else {
        panic!("a reason, not an announcement: {answer:?}");
    };
    assert_eq!(told.text(), detail, "the client is told what differed");
    server_log_line(&[&format!("declined by the server for protocol_digest: {detail}")]);
    let stats = wait_for("the server to count the decline", || server.stats(), |stats| stats.declined() == 1);
    assert_eq!(stats.declined_for(Decline::ProtocolDigest), 1);
    assert_eq!((stats.sessions_started, stats.sessions_ended_clean, stats.sessions_ended_lost), (1, 0, 0));
}

#[test]
fn a_server_of_another_protocol_declines_a_client_that_speaks_ours() {
    let mut announced = content_announcement();
    announced.protocol_digest ^= 1;
    let server = start_server_announcing(&announced);
    let mut client = ScriptedClient::start(None);

    assert_eq!(join(&mut client, &server), MorkConnState::Declined);
    assert_eq!(client.view().decline, MorkDecline::ProtocolDigest);
    let ours = content_announcement().protocol_digest;
    let detail = format!("the protocol digest: client {}, server {}", hex(ours), hex(announced.protocol_digest));
    assert_eq!(client.view().decline_detail.text(), detail);
    server_log_line(&[&key_of(&client), &format!("declined by the server for protocol_digest: {detail}")]);
}

#[test]
fn a_full_server_declines_a_join_with_its_reason_and_a_freed_seat_is_taken_again() {
    let server = start_server_with(TICK_HZ, None, |mut content| {
        content.capacity.players = 2;
        content.capacity.joins_in_flight = 1;
        content
    });
    let mut first = ScriptedClient::start(None);
    let mut waiting = ScriptedClient::start(None);
    let mut refused = ScriptedClient::start(None);

    first.reach_content_stage(server.local_addr());
    assert_eq!(first.view().state, MorkConnState::AwaitingContent);
    assert_eq!(server.stats().seats_taken, 0, "the first connection is still joining");
    // Either attempt can arrive first. One waits for the join gate, but the other must
    // hear the refusal before we release it.
    waiting.connect(server.local_addr());
    refused.connect(server.local_addr());
    let (left, _) = wait_for(
        "one refusal while the join gate is held",
        || (waiting.view().state, refused.view().state),
        |&(a, b)| a == MorkConnState::Declined || b == MorkConnState::Declined,
    );
    if left == MorkConnState::Declined {
        std::mem::swap(&mut waiting, &mut refused);
    }
    assert_eq!(refused.view().decline, MorkDecline::ServerFull);
    assert_eq!(server.stats().sessions_started, 1);
    server_log_line(&["connection refused", "capacity.players is 2"]);

    first.finish_join();
    assert_eq!(first.view().state, MorkConnState::Connected);
    waiting.pump_to(MorkConnState::Trusting);
    waiting.trust(true);
    waiting.finish_join();
    assert_eq!(waiting.view().state, MorkConnState::Connected);
    assert_eq!(join(&mut refused, &server), MorkConnState::Declined);
    assert_eq!(refused.view().decline, MorkDecline::ServerFull);
    assert_eq!(refused.view().decline_detail.text(), "the server refused a new connection");
    let stats = server.stats();
    assert_eq!(stats.sessions_started, 2, "refused before the third session");
    assert_eq!(stats.declined(), 0, "no join reached the sim");
    assert_eq!(stats.connections.len(), 2, "the declined client took no seat");

    first.disconnect();
    first.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    wait_for(
        "both the seat and the connection place to be free",
        || (server.stats().seats_taken, server.free_connection_places()),
        |&counts| counts == (1, 1),
    );
    assert_eq!(join(&mut refused, &server), MorkConnState::Connected);
    assert_eq!(refused.view().decline, MorkDecline::None);
    assert_eq!(refused.view().decline_detail, MorkDeclineDetail::NONE, "a join starts afresh");
}

/// The reasons a client declines for once it has the server's content in hand: the server logs
/// the detail the client sends as it logs any other (the content calls' `why` is the client's).
#[test]
fn a_client_that_declines_for_the_server_s_content_has_its_detail_logged_by_the_server() {
    let server = start_server(TICK_HZ, None);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");
    for (reason, said) in [
        (Decline::AssetPackMissing, "the asset folder lacks skelly.body"),
        (Decline::ContentUnusable, "the content takes 9 bytes, past the client's content_block_budget_kib of 8"),
    ] {
        let player = Credential::generate();
        let detail = MorkDeclineDetail::of(format_args!("{said}"));
        runtime.block_on(decline_announced(server.local_addr(), &player, reason, detail)).expect("declined");
        let by = format!("declined by the client for {}: {said}", reason.name());
        server_log_line(&[&player.fingerprint().to_string(), &by]);
    }
    let stats = wait_for("the server to count the declines", || server.stats(), |stats| stats.declined() == 2);
    assert_eq!(stats.declined_for(Decline::AssetPackMissing), 1);
    assert_eq!(stats.declined_for(Decline::ContentUnusable), 1);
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
