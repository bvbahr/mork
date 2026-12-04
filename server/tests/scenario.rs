//! Headless scenarios: a scripted client against a real server over real QUIC on loopback, with the
//! link conditioner in the core's transport making the link bad where a scenario asks for it. The
//! assertions read the server's tick and bandwidth counters and the client's view.

mod support;

use std::time::Duration;

use mork_core::net::LinkConditions;
use mork_core::protocol::FRAME_LEN;
use mork_core::state::{MorkConnState, MorkView};
use support::{ScriptedClient, start_server, wait_for};

const TICK_HZ: u32 = 50;
/// Ticks a bad-link scenario lets pass: enough that a fifth lost leaves a gap with near certainty.
const TICKS_TO_SPAN: u64 = 80;
/// What one tick datagram may cost on the wire, headers included, when nothing else is sent.
const TICK_WIRE_BYTES_LIMIT: u64 = 200;

/// How many ticks the server has made since it welcomed the client, as far as the client can tell.
fn ticks_sent(view: &MorkView) -> u64 {
    view.last_server_tick.saturating_sub(view.join_tick)
}

#[test]
fn a_client_joins_hears_the_ticks_and_leaves_cleanly() {
    let server = start_server(TICK_HZ, None);
    let mut client = ScriptedClient::start(None);

    client.connect(server.local_addr());
    client.pump_until("the welcome", |view| view.state == MorkConnState::Connected);
    assert_eq!(client.view().server_tick_hz, TICK_HZ);
    client.pump_until("ten ticks", |view| view.ticks_received >= 10);
    // The handshake costs far more than a tick, so the cost of ticks is read between two moments of steady state.
    let before = server.stats();
    client.pump_until("thirty more ticks", |view| view.ticks_received >= 40);
    let after = server.stats();
    client.disconnect();
    client.pump_until("the session to close", |view| view.state == MorkConnState::Closed);

    let view = client.view();
    let heard = view.ticks_received;
    // Loopback loses nothing; a tick or two may be sent before the server counts the client in.
    assert!(ticks_sent(view) <= heard + 2, "ticks went missing on a clean link");
    assert_eq!(view.link.datagrams_dropped, 0);

    let ticks = after.ticks - before.ticks;
    let bytes = after.link.bytes_sent - before.link.bytes_sent;
    assert!(bytes >= ticks * FRAME_LEN as u64, "the tick payloads alone are more than the bytes sent");
    assert!(bytes <= ticks * TICK_WIRE_BYTES_LIMIT, "{bytes} bytes for {ticks} ticks is more than a tick should cost");

    let stats = wait_for("the server to count the goodbye", || server.stats(), |stats| stats.sessions_ended_clean == 1);
    assert_eq!((stats.sessions_started, stats.sessions_ended_lost), (1, 0));
    assert!(stats.ticks >= heard, "the server ticked {} times and the client heard {heard}", stats.ticks);
    assert!(stats.link.bytes_received > 0 && stats.link.datagrams_received > 0);
    assert!(stats.lateness_us_max >= stats.lateness_us_total / stats.ticks.max(1));
    server.stop();
}

#[test]
fn a_session_runs_over_a_slow_lossy_link_and_still_ends_cleanly() {
    let latency = Duration::from_millis(25);
    let link = |seed| LinkConditions::new(latency, 0.2, seed);
    let server = start_server(TICK_HZ, link(1));
    let mut client = ScriptedClient::start(link(2));

    client.connect(server.local_addr());
    let joined_after = client.pump_until("the welcome", |view| view.state == MorkConnState::Connected);
    // The handshake and the hello each cross the link twice, and each crossing costs the sender's latency.
    assert!(joined_after >= latency * 3, "joined in {joined_after:?} over a link of {latency:?} each way");

    client.pump_until("the server to tick on", |view| ticks_sent(view) >= TICKS_TO_SPAN);
    let view = client.view();
    let span = ticks_sent(view);
    assert!(view.ticks_received > 0, "no tick got through a link that loses a fifth");
    assert!(view.ticks_received < span, "all {span} ticks arrived over a link that loses a fifth");

    client.disconnect();
    client.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    let stats = wait_for("the server to count the goodbye", || server.stats(), |stats| stats.sessions_ended_clean == 1);
    assert!(stats.link.datagrams_dropped > 0, "the server's link conditioner dropped nothing");
    assert_eq!(stats.sessions_ended_lost, 0);
    server.stop();
}

#[test]
fn a_client_that_quits_while_connected_still_says_goodbye() {
    let server = start_server(TICK_HZ, None);
    let mut client = ScriptedClient::start(None);
    client.connect(server.local_addr());
    client.pump_until("the welcome", |view| view.state == MorkConnState::Connected);

    // Shutting the core down is what closing the window does.
    drop(client);

    let stats = wait_for("the server to count the goodbye", || server.stats(), |stats| stats.sessions_ended_clean == 1);
    assert_eq!((stats.sessions_started, stats.sessions_ended_lost), (1, 0));
    server.stop();
}
