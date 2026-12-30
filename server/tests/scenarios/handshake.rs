//! Headless scenarios of the join: a client and a server that agree, and each way they may not. A
//! decline reaches the client through its view as a code, never as a connect failure, and the
//! client can join again afterwards. Each decline's detail, what differed, reaches the client's
//! view, from which the client logs it, and the server's log, whichever side declined
//! (D-WKXBE4UQWRSC7MZS).

use crate::support::{
    Player, ScriptedClient, content_announcement, server_content, server_log_line, start_server,
    start_server_announcing, start_server_with, wait_for,
};
use mork_capi::plan::MorkSessionLimits;
use mork_capi::state::{MorkConnState, MorkDecline, MorkResult};
use mork_core::announcement::MorkAnnouncement;
use mork_core::identity::{BuildId, MORK_BUILD_ID_BYTES};
use mork_core::net::client;
use mork_core::net::test_peers::{connect_silently, decline_announced, join_and_vanish};
use mork_core::net::trust::Credential;
use mork_core::protocol::{Decline, Message, MorkDeclineDetail};
use mork_core::session::MorkSessionSpec;
use mork_test_support::wall::HANG_GUARD;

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
fn a_server_of_another_build_is_joined_all_the_same() {
    let mut announced = content_announcement();
    announced.build_id = [b'f'; MORK_BUILD_ID_BYTES];
    announced.build_id[MORK_BUILD_ID_BYTES - 1] = 0;
    let server = start_server_announcing(&announced);
    let mut client = ScriptedClient::start(None);

    assert_eq!(join(&mut client, &server), MorkConnState::Connected);
    assert_eq!(client.view().announcement.build_id, announced.build_id, "the build is told, not judged");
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
    let build = announced.build().expect("a build is text");
    let detail = format!(
        "the protocol digest: client {}, server {}, server build {build}",
        hex(ours),
        hex(announced.protocol_digest)
    );
    assert_eq!(client.view().decline_detail.text(), detail, "the player is told which build the server runs");
    server_log_line(&[&key_of(&client), &format!("declined by the server for protocol_digest: {detail}")]);
}

#[test]
fn a_full_server_takes_back_a_player_whose_link_died_declines_a_stranger_at_its_hello_and_gives_a_freed_seat_again() {
    // The server's idle timeout outlasts the client's hang guard, so that only a takeover can free the dead link's place.
    let server = start_server_with(TICK_HZ, None, |mut content| {
        content.capacity.players = 2;
        content.capacity.joins_in_flight = 1;
        content.idle_timeout_ms = 2 * u32::try_from(HANG_GUARD.as_millis()).expect("a guard fits");
        content
    });
    let address = server.local_addr();
    let mut first = ScriptedClient::start(None);
    let mut stranger = ScriptedClient::start(None);
    let mut refused = ScriptedClient::start(None);

    // Two seats taken, one by a player whose link then dies.
    first.enter(address);
    let runtime = tokio::runtime::Runtime::new().expect("a runtime for the dark peer");
    let player = Player::new();
    let _dark = runtime.block_on(join_and_vanish(address, &player.key())).expect("joined");
    wait_for("both seats", || server.stats().seats_taken, |&seats| seats == 2);

    // The server is full of seats, yet the player takes theirs over: the dead session is superseded, not timed out.
    let mut returning = ScriptedClient::start_as(&player, None);
    returning.enter(address);
    let stats = wait_for("the dead session to be replaced", || server.stats(), |stats| stats.sessions_replaced == 1);
    assert_eq!((stats.seats_taken, stats.sessions_ended_lost), (2, 0), "taken over, not waited out");

    // A stranger is declined in answer to its hello, never announced to, so it has no content stage.
    wait_for("the dead session's place to be free", || server.free_connection_places(), |&places| places == 1);
    assert_eq!(join(&mut stranger, &server), MorkConnState::Declined);
    assert_eq!(stranger.view().decline, MorkDecline::ServerFull);
    let detail = "every seat is taken: capacity.players is 2";
    assert_eq!(stranger.view().decline_detail.text(), detail);
    assert_eq!(stranger.view().announcement, MorkAnnouncement::default(), "declined before it was announced to");
    server_log_line(&[&key_of(&stranger), "declined by the server for server_full", detail]);

    // Past the places the transport refuses, with its own detail: a silent peer holds the last one.
    let silent = runtime.block_on(connect_silently(address, &Credential::generate())).expect("connected");
    assert_eq!(join(&mut refused, &server), MorkConnState::Declined);
    assert_eq!(refused.view().decline, MorkDecline::ServerFull);
    assert_eq!(refused.view().decline_detail.text(), "the server refused a new connection");
    server_log_line(&["connection refused", "capacity.players is 2", "capacity.joins_in_flight is 1"]);
    runtime.block_on(silent.leave());
    wait_for("the silent peer's place to be free", || server.free_connection_places(), |&places| places == 1);
    let stats = server.stats();
    assert_eq!(stats.declined(), 1);
    assert_eq!(stats.connections.len(), 2, "the declined client took no seat");

    // A join straight after an orderly leave is admitted, whether the seat is still leaving or already vacant.
    first.disconnect();
    first.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    assert_eq!(join(&mut refused, &server), MorkConnState::Connected);
    assert_eq!(refused.view().decline, MorkDecline::None);
    assert_eq!(refused.view().decline_detail, MorkDeclineDetail::NONE, "a join starts afresh");
}

#[test]
fn a_client_that_declines_a_server_may_join_another_and_the_declined_server_counts_the_reason() {
    let ours_worldgen = content_announcement().worldgen_version;
    let skewed =
        start_server_announcing(&MorkAnnouncement { worldgen_version: ours_worldgen + 1, ..content_announcement() });
    let right = start_server(TICK_HZ, None);
    let mut client = ScriptedClient::start(None);
    let key = key_of(&client);

    // Declined for another worldgen version: both client view and server log carry the reason and detail.
    assert_eq!(join(&mut client, &skewed), MorkConnState::Declined);
    let detail = format!("the worldgen version: client {ours_worldgen}, server {}", ours_worldgen + 1);
    let view = client.view();
    assert_eq!(view.decline, MorkDecline::WorldgenVersion);
    assert_eq!(view.decline_detail.text(), detail);
    assert_eq!(view.announcement.worldgen_version, ours_worldgen + 1, "the view shows what was announced");
    server_log_line(&[&key, &format!("declined by the client for worldgen_version: {detail}")]);
    // The client's decline reaches the server before it has admitted anyone, and it counts it as
    // the decline it is, not as a clean session.
    let stats = wait_for("the server to count the decline", || skewed.stats(), |stats| stats.declined() == 1);
    assert_eq!(stats.declined_for(Decline::WorldgenVersion), 1);
    assert_eq!((stats.sessions_ended_clean, stats.sessions_ended_lost), (0, 0));

    // A seeded client joining a matching server starts afresh with no fetch, sees the full announcement,
    // and sizes its session block from it.
    client.reach_content_stage(right.local_addr());
    assert_eq!(client.view().held_content_matches, 1, "the install's content is any server's");
    assert!(client.answer_content_stage().is_none());
    client.pump_until("the welcome", |view| view.state == MorkConnState::Connected);
    let view = client.view();
    assert_eq!(
        view.announcement,
        content_announcement()
            .with_actors(server_content().capacity.actors)
            .with_view_distance(server_content().world.view_distance),
        "the server adds the actor slots its table holds and the view distance it lets clients follow"
    );
    assert_eq!(view.announcement.build_id, BuildId::UNSTAMPED.field());
    assert_eq!(view.decline, MorkDecline::None, "a join starts afresh");
    assert_eq!(view.decline_detail, MorkDeclineDetail::NONE);
    assert_eq!(right.stats().content_sent, 0, "nothing was fetched");
    client.begin_world(&MorkSessionSpec {
        squares: 0,
        square_buildings: 0,
        square_doors: 0,
        resident_chunks: 4,
        spare_slots: 1,
        actors: 0,
        remote_actors: 0,
        columns: 9,
        mesh_pages: 64,
        predicted_builds: 0,
        predicted_slots: 0,
    });
    client.end_world();

    // A client of another protocol is declined by `right` at its hello with detail logged and counted.
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");
    let ours_proto = content_announcement().protocol_digest;
    let other_proto = ours_proto ^ 1;
    let sessions_before = right.stats().sessions_started;
    let answer = runtime.block_on(client::hello_with_digest(right.local_addr(), other_proto));
    let build = content_announcement().build().expect("a build is text").to_owned();
    let proto_detail =
        format!("the protocol digest: client {}, server {}, server build {build}", hex(other_proto), hex(ours_proto));
    let Ok(Message::Declined { reason: Decline::ProtocolDigest, detail: told }) = answer else {
        panic!("a reason, not an announcement: {answer:?}");
    };
    assert_eq!(told.text(), proto_detail, "the client is told what differed");
    server_log_line(&[&format!("declined by the server for protocol_digest: {proto_detail}")]);
    let stats = wait_for("the server to count the protocol decline", || right.stats(), |stats| stats.declined() == 1);
    assert_eq!(stats.declined_for(Decline::ProtocolDigest), 1);
    assert_eq!(
        (stats.sessions_started - sessions_before, stats.sessions_ended_clean, stats.sessions_ended_lost),
        (1, 0, 0)
    );

    // Content-stage declines sent by a client are logged with their detail and counted by `right`.
    let declined_before = right.stats().declined();
    for (reason, said) in [
        (Decline::AssetPackMissing, "the asset folder lacks skelly.body"),
        (Decline::ContentUnusable, "the content takes 9 bytes, more than this client's memory budget leaves it"),
    ] {
        let player = Credential::generate();
        let detail = MorkDeclineDetail::of(format_args!("{said}"));
        runtime.block_on(decline_announced(right.local_addr(), &player, reason, detail)).expect("declined");
        let by = format!("declined by the client for {}: {said}", reason.name());
        server_log_line(&[&player.fingerprint().to_string(), &by]);
    }
    let stats = wait_for(
        "the server to count the content declines",
        || right.stats(),
        |stats| stats.declined() == declined_before + 2,
    );
    assert_eq!(stats.declined_for(Decline::AssetPackMissing), 1);
    assert_eq!(stats.declined_for(Decline::ContentUnusable), 1);

    // A client that draws fewer actors than the server announces declines it at the content stage, before any
    // session block, saying the slots and its most; the client that joined above drew none, and was not declined.
    client.disconnect();
    client.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    let slots = server_content().capacity.actors;
    let most = slots - 1;
    client.reach_content_stage(right.local_addr());
    assert_eq!(client.core().decline_join_for_actors(slots), MorkResult::BadArgument, "the slots fit");
    assert_eq!(client.core().decline_join_for_actors(most), MorkResult::Ok);
    client.pump_to(MorkConnState::Declined);
    let view = client.view();
    assert_eq!(view.decline, MorkDecline::TooManyActors);
    let said = format!("the actor slots: the server announces {slots}, this client draws at most {most}");
    assert_eq!(view.decline_detail.text(), said);
    server_log_line(&[&key, &format!("declined by the client for too_many_actors: {said}")]);
    let stats =
        wait_for("the server to count the decline", || right.stats(), |stats| stats.declined() == declined_before + 3);
    assert_eq!(stats.declined_for(Decline::TooManyActors), 1);

    a_client_whose_memory_holds_no_view_distance_declines_the_server(&mut client, &right, &key);
}

/// The decline is at the content stage; the server is told what the shortest view distance takes and which limit it
/// passed, and the player's own log keeps the limit's amount too. A plan that found one leaves nothing to decline
/// for.
fn a_client_whose_memory_holds_no_view_distance_declines_the_server(
    client: &mut ScriptedClient,
    right: &mork_server::Server,
    key: &str,
) {
    let declined_before = right.stats().declined();
    client.reach_content_stage(right.local_addr());
    let limits = |allowance_bytes| MorkSessionLimits {
        allowance_bytes,
        client_bytes_per_page: 0,
        client_bytes_per_chunk: 0,
        client_bytes_per_actor: 0,
        client_bytes_of_kinds: 0,
        gpu_mesh_pages: u32::MAX,
        least_horizontal_m: 0,
    };
    client.plan_session(&limits(u64::MAX)).expect("a session that fits");
    assert_eq!(client.core().decline_join_for_view_distance(), MorkResult::BadArgument, "a view distance fits");
    // An allowance whose digits no other number of the line holds.
    let allowance = 313_373;
    assert!(client.plan_session(&limits(allowance)).is_err(), "nothing fits in that memory");
    assert_eq!(client.core().decline_join_for_view_distance(), MorkResult::Ok);
    client.pump_to(MorkConnState::Declined);
    let view = client.view();
    assert_eq!(view.decline, MorkDecline::NoViewDistanceFits);
    let logged = view.decline_detail.text().to_owned();
    let amount = format!("past the allowance of {allowance}");
    assert!(logged.contains(&amount), "{logged}");
    let said = logged.replace(&amount, "more than this client's memory allowance");
    let line = server_log_line(&[key, "declined by the client for no_view_distance_fits: "]);
    assert!(line.contains(&said), "the server is told the need and the limit's name: {line}");
    assert!(!line.contains(&allowance.to_string()), "the server is told the allowance: {line}");
    let stats =
        wait_for("the server to count the decline", || right.stats(), |stats| stats.declined() == declined_before + 1);
    assert_eq!(stats.declined_for(Decline::NoViewDistanceFits), 1);
}
