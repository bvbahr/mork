//! Headless scenarios: a scripted client against a real server over real QUIC on loopback, with the
//! link conditioner in the core's transport making the link bad where a scenario asks for it. The
//! assertions read the server's tick and bandwidth counters and the client's view.

use std::time::{Duration, Instant};

use crate::support::{ScriptedClient, assert_tick_budget, start_server, wait_for};
use mork_capi::state::{MorkConnState, MorkView};
use mork_core::net::LinkConditions;
use mork_core::protocol::Message;

/// What a tick datagram's payload is, before the transport adds its headers.
fn tick_payload_bytes() -> usize {
    Message::Tick { tick: 0 }.encode().len()
}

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

    client.enter(server.local_addr());
    assert_eq!(client.view().server_tick_hz, TICK_HZ);
    client.pump_until("ten ticks", |view| view.ticks_received >= 10);
    // The handshake costs far more than a tick, so costs are read between two moments of steady state.
    let before = server.stats();
    client.pump_until("thirty more ticks", |view| view.ticks_received >= 40);
    let after = server.stats();
    client.disconnect();
    client.pump_until("the session to close", |view| view.state == MorkConnState::Closed);

    let view = client.view();
    assert_eq!(view.link.datagrams_dropped, 0);
    let (heard, span) = (view.ticks_received, ticks_sent(view));

    let ticks = after.ticks - before.ticks;
    let bytes = after.link.bytes_sent - before.link.bytes_sent;
    assert!(bytes >= ticks * tick_payload_bytes() as u64, "the tick payloads alone are more than the bytes sent");
    assert!(bytes <= ticks * TICK_WIRE_BYTES_LIMIT, "{bytes} bytes for {ticks} ticks is more than a tick should cost");

    let [then] = before.connections[..] else { panic!("one client is connected, not {:?}", before.connections) };
    let [now] = after.connections[..] else { panic!("one client is connected, not {:?}", after.connections) };
    // The connection's own counter carries the same ticks.
    let sent = now.sent_bytes - then.sent_bytes;
    assert!(
        (ticks * tick_payload_bytes() as u64..=ticks * TICK_WIRE_BYTES_LIMIT).contains(&sent),
        "the connection sent {sent} bytes for {ticks} ticks"
    );

    let stats = wait_for("the server to count the goodbye", || server.stats(), |stats| stats.sessions_ended_clean == 1);
    assert_eq!((stats.sessions_started, stats.sessions_ended_lost), (1, 0));
    // Loopback loses nothing, and the server counts the client in before it names the join tick: the
    // client hears every tick after the join tick, in the order it was sent, and no other. A period
    // the sim overran is numbered and not run (D-ACRGUUGY43XFEXGW), so on a loaded host the numbers
    // run ahead of the ticks heard by no more than the periods the sim counts as missed.
    let missed = stats.missed_ticks; // wall: count
    assert!(
        (span.saturating_sub(missed)..=span).contains(&heard),
        "{heard} ticks heard in {span} periods, of which the sim missed {missed} in all, on a clean link"
    );
    assert!(stats.ticks >= heard, "the server ticked {} times and the client heard {heard}", stats.ticks);
    assert!(stats.link.bytes_received > 0 && stats.link.datagrams_received > 0);
    assert_eq!(stats.ended.connections, 1);
    assert!(stats.ended.sent_bytes >= tick_payload_bytes() as u64 * heard);
    // A connection's age only grows, so load can only make this safer.
    // wall: guard
    assert!(stats.ended.age >= now.age.saturating_sub(then.age), "the connection ended younger than it was measured");

    // The tick budget is a percentile: the loop's work fits it at p99 on the sim thread's CPU, read
    // from a histogram, not derived from a total and a maximum. Every tick's work is counted by the
    // wall clock too. When ticks start is the sim's clock's, which its own tests hold on synthetic
    // instants, and how late they start on a host is the measured scenario's.
    let last = server.stop();
    assert_tick_budget(&last, TICK_HZ);
    assert_eq!(last.busy_wall.count(), last.ticks); // wall: count
}

#[test]
fn a_session_runs_over_a_slow_lossy_link_and_still_ends_cleanly() {
    let latency = Duration::from_millis(25);
    let link = |seed| LinkConditions::new(latency, 0.2, seed);
    let server = start_server(TICK_HZ, link(1));
    let mut client = ScriptedClient::start(link(2));

    let joining = Instant::now(); // wall: guard
    client.enter(server.local_addr());
    // The handshake and the hello each cross the link twice, and each crossing costs the sender's
    // latency; a first join pays the handshake once more, after the player trusts the server. A
    // delay the link conditioner owns, so load only lengthens the join.
    let joined_after = joining.elapsed(); // wall: guard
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
    client.enter(server.local_addr());

    // Shutting the core down is what closing the window does.
    drop(client);

    let stats = wait_for("the server to count the goodbye", || server.stats(), |stats| stats.sessions_ended_clean == 1);
    assert_eq!((stats.sessions_started, stats.sessions_ended_lost), (1, 0));
    server.stop();
}

#[test]
fn a_client_that_quits_while_leaving_does_not_cut_its_goodbye_short() {
    // The latency makes the goodbye take long enough that the shutdown arrives in the middle of it.
    let link = LinkConditions::new(Duration::from_millis(40), 0.0, 3);
    let server = start_server(TICK_HZ, link);
    let mut client = ScriptedClient::start(link);
    client.enter(server.local_addr());

    client.disconnect();
    assert_eq!(client.view().state, MorkConnState::Closing);
    drop(client);

    let stats = wait_for("the server to count the goodbye", || server.stats(), |stats| stats.sessions_ended_clean == 1);
    assert_eq!((stats.sessions_started, stats.sessions_ended_lost), (1, 0));
    server.stop();
}
