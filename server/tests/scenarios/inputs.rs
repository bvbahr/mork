//! A client's input stream as a hostile client writes it. Whatever a stream of inputs cannot be ends
//! that client's session as a breach, and no other's; what a stream of inputs can be, however out
//! of order its numbers and ticks, is judged input by input and the session goes on.

use std::time::Duration;

use crate::support::{Player, ScriptedClient, start_server, wait_for};
use mork_core::movement::MoveInput;
use mork_core::net::test_peers::{InputWriter, join_with_inputs};
use mork_core::protocol::{CloseCode, Message, Tag};
use mork_core::world::ChunkPos;

const TICK_HZ: u32 = 30;

/// Longer than any session takes to answer, short of the step limit the scenarios give up at.
const PATIENCE: Duration = Duration::from_secs(20);

fn input(seq: u32, tick: u64) -> Message {
    Message::Input { seq, tick, input: MoveInput::default(), hand: None, build: None }
}

/// Joins a server beside a stranger, misbehaves on the input stream as `misbehave` says, and
/// checks that the server closes that session as a breach and frees its seat alone, while the
/// stranger, who joined first, still hears the ticks.
fn refused_as_a_breach(misbehave: impl AsyncFnOnce(&mut InputWriter)) {
    let server = start_server(TICK_HZ, None);
    let runtime = tokio::runtime::Runtime::new().expect("a runtime for the hostile client");
    let mut stranger = ScriptedClient::start(None);
    stranger.enter(server.local_addr());
    let closed = runtime.block_on(async {
        let mut hostile = join_with_inputs(server.local_addr(), &Player::new().key()).await.expect("joined");
        misbehave(&mut hostile).await;
        // wall: guard
        tokio::time::timeout(PATIENCE, hostile.closed_with()).await.expect("the server closed the session")
    });
    assert_eq!(closed, Some(CloseCode::Violation), "the hostile client was not told it broke the protocol");
    // The hostile client's seat is freed, and only its seat.
    wait_for(
        "the breach to be counted and its seat freed",
        || server.stats(),
        |stats| stats.sessions_ended_lost == 1 && stats.seats_taken == 1,
    );
    let heard = stranger.view().last_server_tick;
    stranger.pump_until("the stranger to hear on", |view| view.last_server_tick > heard + 2);
    server.stop();
}

#[test]
fn an_input_stream_the_client_resets_ends_its_session() {
    refused_as_a_breach(async |hostile| {
        hostile.send(&input(1, hostile.joined_tick)).await.expect("sent");
        hostile.reset().expect("reset");
    });
}

#[test]
fn an_input_stream_the_client_finishes_ends_its_session() {
    refused_as_a_breach(async |hostile| {
        hostile.send(&input(1, hostile.joined_tick)).await.expect("sent");
        hostile.finish().expect("finished");
    });
}

#[test]
fn a_byte_that_is_no_tag_on_the_input_stream_ends_its_session() {
    refused_as_a_breach(async |hostile| hostile.send_bytes(&[0xff]).await.expect("sent"));
}

#[test]
fn a_control_message_on_the_input_stream_ends_its_session() {
    refused_as_a_breach(async |hostile| {
        hostile.send(&Message::Want { pos: ChunkPos::new(0, 0, 0), full: true }).await.expect("sent");
    });
}

#[test]
fn a_large_message_on_the_input_stream_is_refused_at_its_tag_before_its_body_comes() {
    // A chunk's answer is the largest message there is; only its tag is ever sent, so the server
    // can end the session only by refusing it at the tag.
    refused_as_a_breach(async |hostile| hostile.send_bytes(&[Tag::ChunkState as u8]).await.expect("sent"));
}

#[test]
fn an_input_that_does_not_decode_ends_its_session() {
    refused_as_a_breach(async |hostile| {
        let mut bytes = input(1, hostile.joined_tick).encode();
        // The last byte is the look's, which an input without a build has none of.
        *bytes.last_mut().expect("bytes") = 1;
        hostile.send_bytes(&bytes).await.expect("sent");
    });
}

#[test]
fn an_input_stream_half_a_message_long_ends_its_session_when_it_ends() {
    refused_as_a_breach(async |hostile| {
        let bytes = input(1, hostile.joined_tick).encode();
        hostile.send_bytes(&bytes[..bytes.len() / 2]).await.expect("sent");
        hostile.finish().expect("finished");
    });
}

/// Reads the server's acknowledgements until one says `seq` applied, and returns every applied
/// number it heard on the way.
async fn applied_until(hostile: &InputWriter, seq: u32) -> Vec<u32> {
    let mut heard = Vec::new();
    while heard.last() != Some(&seq) {
        heard.push(hostile.next_applied_seq().await.expect("the session went on"));
    }
    heard
}

#[test]
fn inputs_out_of_order_or_far_ahead_are_judged_one_by_one_and_the_session_goes_on() {
    let server = start_server(TICK_HZ, None);
    let runtime = tokio::runtime::Runtime::new().expect("a runtime for the hostile client");
    let (heard, stats) = runtime.block_on(async {
        let mut hostile = join_with_inputs(server.local_addr(), &Player::new().key()).await.expect("joined");
        let tick = hostile.joined_tick;
        // A number that goes back is a repeat, and a tick before an earlier input's is late; one
        // stamped far past the lead is refused. None of them is a breach.
        for message in [input(5, tick + 2), input(3, tick + 3), input(6, tick), input(7, tick + 1_000_000)] {
            hostile.send(&message).await.expect("sent");
        }
        // wall: guard
        let mut heard = tokio::time::timeout(PATIENCE, applied_until(&hostile, 6)).await.expect("6 applied");
        hostile.send(&input(8, tick)).await.expect("sent");
        // wall: guard
        heard.extend(tokio::time::timeout(PATIENCE, applied_until(&hostile, 8)).await.expect("8 applied"));
        // Read while the hostile client is still connected: dropping it leaves without a goodbye,
        // which the server counts as a session lost.
        (heard, server.stats())
    });
    assert!(heard.iter().all(|seq| [0, 5, 6, 8].contains(seq)), "applied what the sim drops or refuses: {heard:?}");
    assert_eq!(stats.inputs_refused, 1, "the input stamped past the lead");
    assert_eq!(stats.sessions_ended_lost, 0);
    server.stop();
}
