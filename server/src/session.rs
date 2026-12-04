//! A client's session on the network runtime: the handshake, then a task that carries between the
//! connection and the client's lane. It decodes the control stream into the lane's input ring,
//! sends what the sim left in the outbox, and delivers chunk answers paced to the content's stream
//! rate. It holds no world state, and nothing is allocated for a client before its join is answered.

use std::sync::Arc;

use bytes::Bytes;
use mork_core::net::server::{Pending, Session, SessionEnd};
use mork_core::net::{Failure, MorkFailure};
use mork_core::protocol::{JoinRefusal, Message};
use tokio::time::{Instant, sleep_until};

use crate::block::Shared;
use crate::gate::Outcome;
use crate::lane::{AnswerKind, Input, Lane, Phase};
use crate::pacer::Pacer;

/// How a client's join ended.
enum Joined {
    /// Holds this seat, and has not been welcomed yet.
    Admitted { seat: usize, tick: u64 },
    /// Refused for this reason, by the server or by the client, before it held a seat.
    Declined(JoinRefusal),
}

pub(crate) async fn serve_session(pending: Pending, shared: Arc<Shared>) {
    let Ok(mut session) = pending.establish().await else {
        return;
    };
    shared.stats.session_started();
    let end = match join(&mut session, &shared).await {
        Ok(Joined::Admitted { seat, tick }) => {
            let lane = &shared.lanes[seat];
            lane.attach(session.ticker());
            let content = &shared.options.content;
            let end = match session.welcome(content.tick_hz, tick, content.world.terrain_seed).await {
                Ok(()) => serve(&mut session, &shared, lane).await,
                Err(_) => SessionEnd::Lost,
            };
            // The seat is the sim's to free: it is told the client is gone, as the last input.
            push_input(&shared, lane, Input::Leave).await;
            end
        }
        Ok(Joined::Declined(reason)) => SessionEnd::Declined(reason),
        Err(_) => SessionEnd::Lost,
    };
    session.end(end);
    let ended = shared.stats.session_ended(end, session.traffic());
    if shared.options.stop_after_sessions.is_some_and(|limit| ended >= limit) {
        shared.stop();
    }
}

/// Takes the client's hello and tells it what this server is. The client then judges that and
/// asks to join or declines, and only a join asks the sim for a seat: a client that will not stay
/// costs the server nothing, and a full server would still say why the client cannot play.
async fn join(session: &mut Session, shared: &Shared) -> Result<Joined, Failure> {
    let announcement = &shared.options.announcement;
    let client_version = session.receive_hello().await?;
    if let Some(reason) = announcement.protocol_disagreement(client_version) {
        session.decline(reason).await;
        return Ok(Joined::Declined(reason));
    }
    session.announce(announcement).await?;
    match session.next_message().await? {
        Message::Join => {}
        Message::Declined { reason } => return Ok(Joined::Declined(reason)),
        _ => return Err(Failure(MorkFailure::Protocol)),
    }
    let outcome = match shared.gates.iter().find(|gate| gate.claim()) {
        Some(gate) => gate.answer().await,
        None => Outcome::Full,
    };
    match outcome {
        Outcome::Admitted { seat, tick } => Ok(Joined::Admitted { seat, tick }),
        Outcome::Full => {
            session.decline(JoinRefusal::ServerFull).await;
            Ok(Joined::Declined(JoinRefusal::ServerFull))
        }
    }
}

/// Carries the client's asks to the sim and the sim's answers to the client, until it leaves.
async fn serve(session: &mut Session, shared: &Shared, lane: &Lane) -> SessionEnd {
    let ticker = session.ticker();
    let mut pacer = Pacer::new(u64::from(shared.options.content.world.stream_kbit_per_s), Instant::now());
    let mut paying = false;
    loop {
        while let Some(datagram) = lane.outbox.pop() {
            if !ticker.send(Bytes::copy_from_slice(datagram.as_slice())) {
                return SessionEnd::Lost;
            }
        }
        let mut due = None;
        if let Some(at) = lane.next_deliverable() {
            if !paying {
                // Time that passed with nothing to send is not a debt on the answers that follow.
                pacer.rest(Instant::now(), session.traffic().sent_bytes);
                paying = true;
            }
            if pacer.due() <= Instant::now() {
                // What the wire has carried since the last answer may put this one off. It is read
                // only once the answer is due: right after a send the wire has not carried it yet.
                pacer.observe(session.traffic().sent_bytes);
            }
            if pacer.due() <= Instant::now() {
                let Ok(sent) = deliver(session, lane, at).await else {
                    return SessionEnd::Lost;
                };
                shared.stats.chunk_served(sent as u64);
                pacer.charge(Instant::now(), sent as u64);
                continue;
            }
            due = Some(pacer.due());
        } else {
            paying = false;
        }
        tokio::select! {
            message = session.next_message() => match message {
                Ok(Message::Want { pos, full }) => {
                    if !push_input(shared, lane, Input::Want { pos, full }).await {
                        return SessionEnd::Lost;
                    }
                }
                Ok(Message::Bye) => return SessionEnd::Clean,
                _ => return SessionEnd::Lost,
            },
            () = lane.wake.notified() => {}
            () = sleep_until(due.unwrap_or_else(Instant::now)), if due.is_some() => {}
        }
    }
}

/// Puts an input in the client's ring, and waits while it is full, so that a client asking
/// faster than the sim takes is not read from. False when the server stops meanwhile.
async fn push_input(shared: &Shared, lane: &Lane, input: Input) -> bool {
    if lane.inputs.push(input) {
        return true;
    }
    shared.stats.input_pushed_back();
    loop {
        let room = lane.room.notified();
        tokio::pin!(room);
        room.as_mut().enable();
        if lane.inputs.push(input) {
            return true;
        }
        tokio::select! {
            () = room => {}
            () = shared.stopped() => return false,
        }
    }
}

/// Sends the answer in slot `at` on the control stream, frees the slot, and returns how many bytes it took.
async fn deliver(session: &mut Session, lane: &Lane, at: usize) -> Result<usize, Failure> {
    let slot = &lane.answers[at];
    let message = {
        let mut answer = slot.answer();
        match answer.kind {
            AnswerKind::Refused(reason) => Message::Refused { pos: answer.pos, reason },
            AnswerKind::Generate { .. } | AnswerKind::Edited => Message::ChunkState {
                pos: answer.pos,
                state: answer.state,
                payload: std::mem::take(&mut answer.payload),
            },
        }
    };
    let sent = session.send(&message).await;
    if let Message::ChunkState { payload, .. } = message {
        // The slot keeps the buffer it was built with.
        slot.answer().payload = payload;
    }
    slot.pass_to(Phase::Free);
    sent
}
