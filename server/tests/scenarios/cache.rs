//! The join's content stage against a real server (cache DESIGN part 5): a client holds the content a
//! server announces, from its cache when that server's or the install's entry is there, else fetched
//! from the server once and kept under its key, and joins; or declines for why it cannot.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use mork_capi::state::{MorkConnState, MorkDecline};
use mork_core::announcement::MorkAnnouncement;
use mork_core::content::{ContentCache, ContentOrigin, MAX_CONTENT_PATIENCE_MS, MAX_SHARED_CONTENT_BYTES};
use mork_core::identity::MorkContentIdentity;
use mork_core::net::MorkFailure;
use mork_core::net::test_peers::{connect_silently, hello_taking_nothing, want_content, want_content_unread};
use mork_core::net::trust::Credential;
use mork_core::protocol::{CloseCode, Decline, Message, PROTOCOL_DIGEST};
use mork_test_support::{Scratch, assets};

use crate::support::{
    ScriptedClient, ScriptedServer, content_announcement, content_folder, payload_changing, payload_texts, server_log,
    server_log_line, start_server, start_server_announcing, start_server_in, start_server_of, wait_for,
};

const TICK_HZ: u32 = 30;
/// A set other than the scenarios' own, whose content a client of them holds none of until it
/// fetches it. Its asset pack `skelly.skewed` is in no asset folder.
const OTHER: &str = "test-skewed";

/// The entries of `client`'s cache under `owner`, whole ones only.
fn entries(client: &ScriptedClient, owner: ContentOrigin) -> Vec<PathBuf> {
    let any = MorkContentIdentity { structural: 0, full: 0 };
    let path = ContentCache::new(client.cache_folder(), 8).entry_path(owner, any);
    let folder = path.parent().expect("an entry is in its owner's folder");
    let Ok(listed) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut whole: Vec<PathBuf> = listed
        .map(|entry| entry.expect("the folder lists").path())
        .filter(|path| !path.to_string_lossy().contains(".partial"))
        .collect();
    whole.sort();
    whole
}

/// The owners whose folders `client`'s cache holds: `install`, and each server's key.
fn owners(client: &ScriptedClient) -> Vec<String> {
    let Ok(listed) = std::fs::read_dir(client.cache_folder().join("content")) else {
        return Vec::new();
    };
    let mut names: Vec<String> =
        listed.map(|entry| entry.expect("the folder lists").file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// How many times the server has sent its content.
fn sent(server: &mork_server::Server) -> u64 {
    server.stats().content_sent
}

/// Connects to `address` as a player who trusts it, and waits for the view to show `state`.
fn connect_to(client: &mut ScriptedClient, address: SocketAddr, state: MorkConnState) {
    client.connect(address);
    client.pump_to(MorkConnState::Trusting);
    client.trust(true);
    client.pump_to(state);
}

/// Leaves the session in an orderly way.
fn leave(client: &mut ScriptedClient) {
    client.disconnect();
    client.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
}

/// The client's decline detail, as its log has it.
fn detail(client: &mut ScriptedClient) -> String {
    client.view().decline_detail.text().to_string()
}

/// A content identity as the core writes one in a detail.
fn hex(value: u64) -> String {
    format!("{value:#018x}")
}

/// That the server's log holds none of the client's folders: what a client declines with names
/// the content's files and packs, never where it keeps them (B-OJRN6UC4H47BCUOS).
fn server_log_holds_no_client_path(client: &ScriptedClient) {
    let folders =
        [client.cache_folder().to_path_buf(), content_folder(), assets::unpacked(mork_core::actors::stamp::STAMP_FILE)];
    for line in server_log() {
        for folder in &folders {
            let folder = folder.to_string_lossy();
            assert!(!line.contains(folder.as_ref()), "the server logged a client's folder: {line}");
        }
    }
}

#[test]
fn a_client_fetches_a_server_s_content_once_and_a_client_of_the_same_cache_fetches_nothing() {
    let server = start_server_of(OTHER, |content| content);
    let mut first = ScriptedClient::start(None);
    assert!(entries(&first, ContentOrigin::Server(server.key)).is_empty(), "the cache holds none of it");

    first.enter(server.local_addr());
    assert_eq!(sent(&server.server), 1, "the server sent its content to the client that lacked it");
    assert_eq!(first.held_content(), Some(server.identity()), "the client plays on the server's content");
    assert_eq!(entries(&first, ContentOrigin::Server(server.key)).len(), 1, "kept under the server's key");

    let mut second = ScriptedClient::start_sharing_cache(&first);
    second.enter(server.local_addr());
    assert_eq!(sent(&server.server), 1, "the second client found it in the cache they share");
    assert_eq!(second.held_content(), Some(server.identity()));
}

#[test]
fn a_cache_entry_changed_on_disk_is_removed_and_fetched_again() {
    let server = start_server_of(OTHER, |content| content);
    let mut client = ScriptedClient::start(None);
    client.enter(server.local_addr());
    leave(&mut client);
    let [entry] = entries(&client, ContentOrigin::Server(server.key)).try_into().expect("one entry");
    let mut bytes = std::fs::read(&entry).expect("the entry reads");
    let last = bytes.len() - 1;
    bytes[last] ^= 0x20;
    std::fs::write(&entry, &bytes).expect("the entry is changed");

    client.enter(server.local_addr());
    assert_eq!(sent(&server.server), 2, "the changed entry did not verify, and was fetched again");
    let [again] = entries(&client, ContentOrigin::Server(server.key)).try_into().expect("one entry");
    assert_eq!(again, entry);
    assert_ne!(std::fs::read(&again).expect("the entry reads"), bytes, "the entry is whole again");
}

#[test]
fn a_client_of_the_base_content_plays_on_another_server_s_palette() {
    let server = start_server_of(OTHER, |content| content);
    let mut client = ScriptedClient::start(None);
    let own = client.held_content().expect("the client holds its own content");
    assert_ne!(own, server.identity(), "the set's content is not the client's");

    client.reach_content_stage(server.local_addr());
    let view = client.view();
    assert_eq!((view.held_content_matches, view.announcement.content), (0, server.identity()));
    assert!(client.answer_content_stage().is_none(), "the server's content loads");
    client.pump_until("the welcome", |view| view.state == MorkConnState::Connected);
    let held = client.core().content().expect("content is held");
    assert_eq!(held.identity, server.identity());
    assert_eq!(held.blocks, server.served.table(), "the session's palette is the server's");
}

#[test]
fn a_seeded_client_joins_a_server_of_its_own_content_without_a_fetch() {
    let server = start_server(TICK_HZ, None);
    let mut client = ScriptedClient::start(None);
    client.reach_content_stage(server.local_addr());
    assert_eq!(client.view().held_content_matches, 1, "the install's content is any server's");
    assert!(client.answer_content_stage().is_none());
    client.pump_until("the welcome", |view| view.state == MorkConnState::Connected);
    assert_eq!(sent(&server), 0, "nothing was fetched");
}

#[test]
fn a_second_server_of_the_same_content_is_fetched_from_again_without_a_restart() {
    let (first, second) = (start_server_of(OTHER, |content| content), start_server_of(OTHER, |content| content));
    assert_eq!(first.identity(), second.identity());
    let mut client = ScriptedClient::start(None);
    client.enter(first.local_addr());
    leave(&mut client);

    client.reach_content_stage(second.local_addr());
    assert_eq!(
        client.view().held_content_matches,
        0,
        "content of the identity another server sent is not this server's to vouch for"
    );
    assert!(client.answer_content_stage().is_none());
    client.pump_until("the welcome", |view| view.state == MorkConnState::Connected);
    assert_eq!((sent(&first.server), sent(&second.server)), (1, 1), "each server sent its own");
    for server in [&first, &second] {
        assert_eq!(entries(&client, ContentOrigin::Server(server.key)).len(), 1, "an entry under each key");
    }
}

#[test]
fn a_second_server_announcing_the_identity_held_from_another_is_fetched_from_and_declined_when_it_lies() {
    let first = start_server_of(OTHER, |content| content);
    let mut client = ScriptedClient::start(None);
    client.enter(first.local_addr());
    leave(&mut client);
    // It announces what the client holds from the first, as a forged digest would, and sends its own.
    let forger = start_server_announcing(&MorkAnnouncement { content: first.identity(), ..content_announcement() });

    connect_to(&mut client, forger.local_addr(), MorkConnState::Declined);
    assert_eq!(sent(&forger), 1, "the client did not take what it held from the first for the forger's");
    assert_eq!(client.view().decline, MorkDecline::ContentMismatch);
}

#[test]
fn a_server_whose_content_is_not_what_it_announced_is_declined_and_nothing_is_kept() {
    let ours = content_announcement().content;
    let announced = MorkContentIdentity { full: ours.full + 1, ..ours };
    let server = start_server_announcing(&MorkAnnouncement { content: announced, ..content_announcement() });
    let mut client = ScriptedClient::start(None);

    connect_to(&mut client, server.local_addr(), MorkConnState::Declined);
    assert_eq!(client.view().decline, MorkDecline::ContentMismatch);
    let told = detail(&mut client);
    for identity in [announced, ours] {
        assert!(told.contains(&hex(identity.full)), "the client's log holds both identities: {told}");
    }
    assert_eq!(owners(&client), ["install"], "nothing was placed");
    server_log_line(&["declined by the client for content_mismatch", &told]);
    let stats = wait_for("the server to count the decline", || server.stats(), |stats| stats.declined() == 1);
    assert_eq!(stats.declined_for(Decline::ContentMismatch), 1);
    server_log_holds_no_client_path(&client);
}

#[test]
fn a_payload_that_does_not_load_here_is_declined_as_unusable_naming_the_file_and_the_value() {
    let ours = content_announcement().content;
    let announced = MorkContentIdentity { full: ours.full + 1, ..ours };
    let payload = payload_changing("worldgen.json", |text| text.replace("\"mork.test:dirt\"", "\"mork.test:nothing\""));
    let server = ScriptedServer::start(MorkAnnouncement { content: announced, ..content_announcement() }, payload);
    let mut client = ScriptedClient::start(None);

    connect_to(&mut client, server.address, MorkConnState::Declined);
    assert_eq!(client.view().decline, MorkDecline::ContentUnusable);
    let told = detail(&mut client);
    assert!(told.contains("worldgen.json") && told.contains("mork.test:nothing"), "{told}");
    assert!(entries(&client, ContentOrigin::Server(server.key)).is_empty(), "nothing was placed");
    let said = wait_for("the decline to reach the server", || server.said(), |said| !said.is_empty());
    assert!(
        matches!(&said[..], [Message::Declined { reason: Decline::ContentUnusable, detail }] if detail.text() == told),
        "the server was told the client's detail: {said:?}"
    );
}

#[test]
fn a_client_whose_asset_folder_lacks_a_pack_the_server_wants_declines_and_fetches_no_asset_pack() {
    let server = start_server_of(OTHER, |content| content);
    let mut client = ScriptedClient::start(None);
    client.load_actors();

    client.reach_content_stage(server.local_addr());
    let failure = client.answer_content_stage().expect("the load fails");
    assert_eq!(failure.decline, MorkDecline::AssetPackMissing);
    client.pump_until("the decline to be sent", |view| view.state == MorkConnState::Declined);
    assert_eq!(client.view().decline, MorkDecline::AssetPackMissing);
    let told = detail(&mut client);
    let wanted = &server.served.assets().asset_packs["skelly.skewed"];
    assert!(told.contains("skelly.skewed") && told.contains(wanted.as_str()), "the pack and its digest: {told}");
    assert!(failure.why.contains("skelly.skewed"), "the client's own log names the pack: {}", failure.why);
    server_log_line(&["declined by the client for asset_pack_missing", &told]);
    assert_eq!(sent(&server.server), 1, "the shared content only: no asset pack is sent");
    server_log_holds_no_client_path(&client);
}

#[test]
fn a_cache_that_cannot_hold_the_server_s_content_fails_the_join_without_a_decline() {
    let server = start_server_of(OTHER, |content| content);
    let mut client = ScriptedClient::start(None);
    // A file where the server's folder in the cache would be: no entry can be placed under it.
    let owner =
        ContentCache::new(client.cache_folder(), 8).entry_path(ContentOrigin::Server(server.key), server.identity());
    let folder = owner.parent().expect("an entry is in its owner's folder");
    std::fs::write(folder, b"in the way").expect("the file is written");

    connect_to(&mut client, server.local_addr(), MorkConnState::Failed);
    assert_eq!(client.view().failure, MorkFailure::Cache);
    let told = detail(&mut client);
    // The detail is bounded: a long temporary path leaves room for little of the system's error.
    let cache = client.cache_folder().to_string_lossy().into_owned();
    assert!(told.starts_with(&cache) && told.len() > cache.len(), "the client's log names the file: {told}");
    let stats =
        wait_for("the server to end the session", || server.server.stats(), |stats| stats.sessions_ended_lost == 1);
    assert_eq!(stats.declined(), 0, "the server is not at fault, and is not declined");
}

#[test]
fn a_client_that_leaves_at_the_content_stage_keeps_its_content_and_later_joins_without_a_fetch() {
    let server = start_server_of(OTHER, |content| content);
    let mut client = ScriptedClient::start(None);
    let own = client.held_content();

    client.reach_content_stage(server.local_addr());
    leave(&mut client);
    assert_eq!(client.held_content(), own, "the content held is still held");
    client.release_content();

    client.join(server.local_addr());
    assert_eq!(client.view().state, MorkConnState::Connected);
    assert_eq!(sent(&server.server), 1, "the content fetched at the first stage is in the cache");
    assert_eq!(client.held_content(), Some(server.identity()));
}

#[test]
fn a_client_with_no_asset_folder_joins_and_holds_no_kinds() {
    let server = start_server_of(OTHER, |content| content);
    let mut client = ScriptedClient::start(None);
    client.enter(server.local_addr());
    let kinds = client.core().actors().expect("the actors").kind_count().unwrap_or(0);
    assert_eq!(kinds, 0, "no asset folder, no kinds");
}

/// Copies the compiled content folder `from`, its `ui` folder included, into `to`.
fn copy_content(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).expect("the folder lists") {
        let path = entry.expect("the folder lists").path();
        let target = to.join(path.file_name().expect("a named entry"));
        if path.is_dir() {
            std::fs::create_dir_all(&target).expect("the folder is made");
            copy_content(&path, &target);
        } else {
            std::fs::copy(&path, &target).expect("the file is copied");
        }
    }
}

#[test]
fn a_server_sends_only_its_shared_files_never_its_local_ones_or_its_ui() {
    // The set's local files are other than the client's; its UI script is made another here.
    let folder = Scratch::new("closed-fetch");
    copy_content(&mork_test_support::content::compiled(OTHER), folder.path());
    let marker = "-- the server's own UI, which no client is sent";
    let script = folder.path().join("ui").join("base.luau");
    let text = std::fs::read_to_string(&script).expect("the UI script reads");
    std::fs::write(&script, format!("{text}\n{marker}\n")).expect("the UI script is written");
    for local in ["client.json", "ui.json", "ui/base.luau"] {
        let theirs = std::fs::read_to_string(folder.path().join(local)).expect("the server's file reads");
        let ours = std::fs::read_to_string(content_folder().join(local)).expect("the client's file reads");
        assert_ne!(theirs, ours, "the server's {local} is other than the client's");
    }
    let server = start_server_in(folder.path(), |content| content);

    let texts = payload_texts(server.served.payload());
    for (name, text) in &texts {
        let file = std::fs::read_to_string(folder.path().join(name)).expect("a shared file reads");
        assert_eq!(*text, file, "{name} is sent as the server's folder has it");
        assert!(!text.contains(marker), "no UI script is in {name}");
    }
    let mut client = ScriptedClient::start(None);
    client.enter(server.local_addr());
    assert_eq!(sent(&server.server), 1);
    let held = *client.core().content().expect("content is held");
    let own = *ScriptedClient::start(None).core().content().expect("content is held");
    assert_eq!(held.identity, server.identity(), "the shared content is the server's");
    assert_eq!(
        (held.place_block, held.actor_kind),
        (own.place_block, own.actor_kind),
        "the local references are the client's own folder's, not the server's client.json"
    );
}

/// A runtime for misbehaving peers that goes on running them between the test's own waits: their
/// connections are driven, their pings sent and their writes flushed while the test does other
/// things, as a real peer's would be. A runtime on the test's thread would leave them frozen in
/// between, and what they wrote last unsent.
fn peer_runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().expect("a runtime")
}

/// A stream window that takes the announcement but not the payload after it: the server's send of
/// the payload waits on the client's window, under the content's patience.
const STALLED_WINDOW: u32 = 1024;

/// How long the server may take to close a stalled peer's connection: past both patiences, the
/// content's of a second here and the decline's of two, with room for a loaded host.
const LET_GO_WITHIN: Duration = Duration::from_secs(10);

/// Every way a connection can stall its join holds its place among the joins in flight only for a
/// patience: one that never says hello, one that says hello and takes no bytes, so that neither
/// the announcement nor a decline can be sent it, one that asks for the content and never reads
/// it, and one that takes the content and never joins. They stall together, one place each, on
/// one server, so that the scenario takes the longest patience once and not each in turn.
#[test]
fn a_connection_that_stalls_its_join_anywhere_is_let_go_after_a_patience_and_its_place_freed() {
    let patience = mork_core::content::MIN_CONTENT_PATIENCE_MS;
    let server = start_server_of(OTHER, |mut content| {
        content.content_patience_ms = patience;
        content.capacity.joins_in_flight = 5;
        content
    });
    assert!(patience < MAX_CONTENT_PATIENCE_MS);
    assert!(server.served.payload().len() > 2 * STALLED_WINDOW as usize, "the payload does not fit the window");
    let address = server.local_addr();
    let runtime = peer_runtime();
    let [silent, unannounced, undeclined, unread, lingering] = std::array::from_fn(|_| Credential::generate());
    let started = Instant::now();
    let silent = runtime.block_on(connect_silently(address, &silent)).expect("connected");
    let stalled = runtime.block_on(async {
        [
            (hello_taking_nothing(address, &unannounced, PROTOCOL_DIGEST).await.expect("hello"), &unannounced),
            (hello_taking_nothing(address, &undeclined, PROTOCOL_DIGEST ^ 1).await.expect("hello"), &undeclined),
            (want_content_unread(address, &unread, STALLED_WINDOW).await.expect("the stage"), &unread),
            (want_content(address, &lingering, 1).await.expect("the stage"), &lingering),
        ]
    });
    assert_eq!(stalled[3].0.payloads, vec![server.served.payload().len()]);

    let silent_closed = runtime.block_on(async { tokio::time::timeout(LET_GO_WITHIN, silent.closed()).await });
    assert!(silent_closed.is_ok(), "the silent connection was let go");
    for (peer, player) in &stalled {
        let closed = runtime.block_on(async { tokio::time::timeout(LET_GO_WITHIN, peer.closed()).await });
        assert!(closed.is_ok(), "{} was let go", player.fingerprint());
    }
    assert!(started.elapsed() >= Duration::from_millis(patience.into()), "each was let go only after a patience");
    server_log_line(&["a connection let go", "no control stream", "content_patience_ms"]);
    let given_up = |player: &Credential, why: &str| {
        server_log_line(&[&player.fingerprint().to_string(), "given up", why, "content_patience_ms"]);
    };
    given_up(&unannounced, "the announcement not taken");
    given_up(&unread, "the content not taken");
    given_up(&lingering, "neither a join nor a decline");
    server_log_line(&[&undeclined.fingerprint().to_string(), "declined by the server for protocol_digest"]);
    // Every place is free again: a client joins, and no session was started for the silent one.
    let mut client = ScriptedClient::start(None);
    client.enter(address);
    assert_eq!(client.view().state, MorkConnState::Connected);
}

#[test]
fn a_second_content_want_on_one_connection_ends_it() {
    let server = start_server_of(OTHER, |content| content);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");
    let stage = runtime.block_on(want_content(server.local_addr(), &Credential::generate(), 2)).expect("a stage");
    assert_eq!(stage.payloads.len(), 1, "the content is sent once a connection");
    assert_eq!(runtime.block_on(stage.closed()), Some(CloseCode::Violation));
    let stats = wait_for("the session to end", || server.server.stats(), |stats| stats.sessions_ended_lost == 1);
    assert_eq!(stats.content_sent, 1);
}

#[test]
fn a_payload_past_the_bound_is_refused_and_ends_the_connection() {
    let ours = content_announcement().content;
    let announced = MorkContentIdentity { full: ours.full + 1, ..ours };
    let server = ScriptedServer::start(
        MorkAnnouncement { content: announced, ..content_announcement() },
        vec![b' '; MAX_SHARED_CONTENT_BYTES + 1],
    );
    let mut client = ScriptedClient::start(None);
    connect_to(&mut client, server.address, MorkConnState::Failed);
    assert_eq!(client.view().failure, MorkFailure::Protocol);
    assert_eq!(owners(&client), ["install"], "nothing was placed");
}

#[test]
fn a_fetching_client_holds_no_seat_and_one_that_joins_first_takes_the_last() {
    let server = start_server_of(OTHER, |mut content| {
        content.capacity.players = 2;
        content
    });
    let mut seated = ScriptedClient::start(None);
    seated.enter(server.local_addr());
    let mut fetching = ScriptedClient::start(None);
    fetching.reach_content_stage(server.local_addr());
    assert_eq!(server.server.stats().seats_taken, 1, "the client at its content stage holds no seat");

    let mut first = ScriptedClient::start(None);
    first.enter(server.local_addr());
    assert!(fetching.answer_content_stage().is_none());
    fetching.pump_until("the answer to the join", |view| view.state == MorkConnState::Declined);
    assert_eq!(fetching.view().decline, MorkDecline::ServerFull);
    assert_eq!(sent(&server.server), 3, "each client of its own cache fetched");
}

#[test]
fn two_clients_placing_one_entry_at_once_both_reach_the_join_and_the_cache_holds_one_whole_entry() {
    // A server that answers neither until both have asked, so that both miss the cache they share,
    // both fetch, and both place the one entry.
    let set = start_server_of(OTHER, |content| content);
    let announcement = MorkAnnouncement::of_this_build(set.served);
    let server = ScriptedServer::start_answering_together(announcement, set.served.payload().to_vec(), 2);
    let mut one = ScriptedClient::start(None);
    let mut other = ScriptedClient::start_sharing_cache(&one);
    for client in [&mut one, &mut other] {
        client.connect(server.address);
        client.pump_to(MorkConnState::Trusting);
        client.trust(true);
    }
    for client in [&mut one, &mut other] {
        client.pump_to(MorkConnState::AwaitingContent);
        assert_eq!(client.view().held_content_matches, 0, "the client holds other content");
        assert!(client.answer_content_stage().is_none(), "the client loads the entry and asks to join");
        assert_eq!(client.held_content(), Some(set.identity()));
    }
    let [entry] = entries(&one, ContentOrigin::Server(server.key)).try_into().expect("one whole entry");
    let cache = ContentCache::new(one.cache_folder(), 8);
    assert_eq!(cache.entry_path(ContentOrigin::Server(server.key), set.identity()), entry);
    let said = wait_for("both joins to reach the server", || server.said(), |said| said.len() == 2);
    assert!(said.iter().all(|message| matches!(message, Message::Join)), "{said:?}");
}
