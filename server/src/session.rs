//! A client's session on the network runtime: the handshake, then a task that carries between the
//! connection and the client's lane. It decodes the control stream into the lane's ring of wants,
//! carries the input stream's inputs into its ring of them, sends what the sim left in the outbox,
//! and delivers chunk answers paced to the content's stream rate. It holds no world state, and
//! nothing is allocated for a client before its join is answered.

use std::pin::pin;
use std::time::Duration;

use bytes::Bytes;
use mork_core::announcement::MorkAnnouncement;
use mork_core::content::ServerCapacityContent;
use mork_core::net::server::{Closer, Inputs, Pending, Session, SessionEnd, Welcome};
use mork_core::net::trust::Fingerprint;
use mork_core::net::{Failure, MorkFailure};
use mork_core::protocol::{Decline, Message, MorkDeclineDetail};
use tokio::time::{Instant, sleep_until, timeout_at};

use crate::block::Shared;
use crate::devtools::admissions;
use crate::gate::{Full, Outcome};
use crate::lane::{AnswerKind, Lane, Phase, Want, every_seat_held_by_another};
use crate::pacer::Pacer;
use crate::server::{Active, InFlight, ServerOptions};

/// How a client's join ended.
enum Joined {
    /// Holds this seat, and has not been welcomed yet.
    Admitted { seat: usize, tick: u64, actor: u16 },
    /// Declined for this reason, by the server or by the client, before it took a seat.
    Declined(Decline),
    /// A later join of the same player took its place while it waited for a seat.
    Replaced,
    /// The client left cleanly during the content stage before asking for a seat.
    Left,
    /// Neither joined nor declined within `content_patience_ms`: of its arrival for the hello and
    /// the announcement, of the announcement for the content stage.
    GivenUp,
}

/// Serves a connection, holding its place among the joins in flight until its join is answered.
/// A connection that has not said hello and taken the announcement within `content_patience_ms`
/// of its arrival is let go, as one whose content stage ran out of it is: a peer that keeps a
/// connection alive and says nothing, or reads nothing, holds no place for longer.
pub(crate) async fn serve_session(pending: Pending, active: Active, in_flight: InFlight) {
    let hello_by = active.hello_by;
    let shared = in_flight.0.clone();
    let patience_ms = shared.options.content.content_patience_ms;
    let Ok(established) = timeout_at(hello_by, pending.establish()).await else {
        (shared.options.log)(format_args!(
            "a connection let go: no control stream within content_patience_ms, {patience_ms} ms"
        ));
        return;
    };
    let Ok(mut session) = established else {
        return;
    };
    shared.stats.session_started();
    let joined = join(&mut session, &shared, hello_by).await;
    drop(in_flight);
    let end = match joined {
        Ok(Joined::Admitted { seat, tick, actor }) => {
            let lane = &shared.lanes[seat];
            lane.attach(session.ticker(), session.player());
            let closer = session.closer();
            let end = until_superseded(play(&mut session, &shared, lane, tick, actor), lane, &closer).await;
            // The seat is the sim's to free: it is told the client is gone, out of the ring, which
            // may hold asks that no slot is left to answer.
            lane.leave();
            end
        }
        Ok(Joined::Declined(reason)) => SessionEnd::Declined(reason),
        Ok(Joined::Replaced) => SessionEnd::Replaced,
        Ok(Joined::Left) => SessionEnd::Clean,
        Ok(Joined::GivenUp) | Err(_) => SessionEnd::Lost,
    };
    let ended = shared.stats.session_ended(end, session.traffic());
    drop(active);
    session.end(end);
    if shared.options.stop_after_sessions.is_some_and(|limit| ended >= limit) {
        shared.stop();
    }
}

/// Takes the client's hello and tells it what this server is, unless it declines the hello: for
/// another protocol, or as full when every seat is held by another player's session, which costs
/// the stranger no content. The client then judges what it is told, takes the server's content if
/// it lacks it (the content stage), and asks to join or declines; only a join asks the sim for a
/// seat: a client that will not stay, or is still fetching, costs the server no seat, and a full
/// server would still say why the client cannot play.
async fn join(session: &mut Session, shared: &Shared, hello_by: Instant) -> Result<Joined, Failure> {
    // The slots the server's table holds and the view distance it lets clients follow are its own, whatever a test
    // announces of it.
    let announcement = shared
        .options
        .announcement
        .with_actors(shared.options.content.capacity.actors)
        .with_view_distance(shared.options.content.world.view_distance);
    let Ok(hello) = timeout_at(hello_by, session.receive_hello()).await else {
        (shared.options.log)(format_args!(
            "join of {} given up: no hello within content_patience_ms, {} ms",
            session.player(),
            shared.options.content.content_patience_ms
        ));
        return Ok(Joined::GivenUp);
    };
    let client_digest = hello?;
    if let Some((reason, detail)) = MorkAnnouncement::protocol_disagreement(client_digest, &announcement) {
        return Ok(decline(session, shared, reason, detail, Some(hello_by)).await);
    }
    let capacity = &shared.options.content.capacity;
    if every_seat_held_by_another(&shared.lanes, session.player()) {
        let detail = full_detail(Full::Seats, capacity);
        return Ok(decline(session, shared, Decline::ServerFull, detail, Some(hello_by)).await);
    }
    let Ok(announced) = timeout_at(hello_by, session.announce(&announcement)).await else {
        (shared.options.log)(format_args!(
            "join of {} given up: the announcement not taken within content_patience_ms, {} ms",
            session.player(),
            shared.options.content.content_patience_ms
        ));
        return Ok(Joined::GivenUp);
    };
    announced?;
    if let Some(answered) = content_stage(session, shared).await? {
        return Ok(answered);
    }
    let full = match seat_asked(session.player(), shared).await {
        Some(Outcome::Admitted { seat, tick, actor }) => return Ok(Joined::Admitted { seat, tick, actor }),
        Some(Outcome::Full(full)) => full_detail(full, capacity),
        Some(Outcome::Replaced) => {
            (shared.options.log)(format_args!(
                "join of {} replaced by a later join of the same player",
                session.player()
            ));
            return Ok(Joined::Replaced);
        }
        // A join the sim did not take in time is told what a full server says: there is no place
        // for the player now, and there may be later.
        None => MorkDeclineDetail::of(format_args!(
            "no seat was given within join_patience_ms, {} ms",
            shared.options.content.join_patience_ms
        )),
    };
    Ok(decline(session, shared, Decline::ServerFull, full, None).await)
}

/// What a decline for a full server says, by what was full.
fn full_detail(full: Full, capacity: &ServerCapacityContent) -> MorkDeclineDetail {
    match full {
        Full::Seats => {
            MorkDeclineDetail::of(format_args!("every seat is taken: capacity.players is {}", capacity.players))
        }
        Full::Actors => MorkDeclineDetail::of(format_args!(
            "no place is left for the player's actor: capacity.actors is {}",
            capacity.actors
        )),
        Full::Characters => MorkDeclineDetail::of(format_args!(
            "every character is kept or played now: capacity.characters is {}",
            capacity.characters
        )),
        Full::Walled => MorkDeclineDetail::of(format_args!(
            "no vacant seat's spawn has a column with room for the player: built over to the world's top"
        )),
    }
}

/// The join's content stage on the server's side: answers one `ContentWant` with the shared
/// content, and waits, `content_patience_ms` from the announcement at most, for the client's join,
/// decline, or goodbye. `None` once the client asks to join; a second `ContentWant` is a breach. The
/// payload's send is within the patience too: a client that asks and does not read holds no place
/// past it.
async fn content_stage(session: &mut Session, shared: &Shared) -> Result<Option<Joined>, Failure> {
    let patience_ms = shared.options.content.content_patience_ms;
    let deadline = Instant::now() + Duration::from_millis(u64::from(patience_ms));
    let given_up = |session: &Session, why: &str| {
        (shared.options.log)(format_args!(
            "join of {} given up: {why} within content_patience_ms, {patience_ms} ms",
            session.player()
        ));
        Ok(Some(Joined::GivenUp))
    };
    let mut sent = false;
    loop {
        let Ok(message) = timeout_at(deadline, session.next_message()).await else {
            return given_up(session, "neither a join nor a decline");
        };
        match message? {
            Message::Join => return Ok(None),
            Message::Declined { reason, detail } => {
                log_decline(shared, session.player(), "client", reason, detail);
                return Ok(Some(Joined::Declined(reason)));
            }
            Message::Bye => return Ok(Some(Joined::Left)),
            Message::ContentWant if !sent => {
                sent = true;
                let Ok(sent_bytes) = timeout_at(deadline, session.send_shared_content(shared.payload.clone())).await
                else {
                    return given_up(session, "the content not taken");
                };
                let bytes = sent_bytes?;
                shared.stats.content_sent(u64::try_from(bytes).expect("a message's length is a u64"));
            }
            _ => return Err(Failure(MorkFailure::Protocol)),
        }
    }
}

/// Declines the join for `reason`, telling the client what differed, and logs it; the telling is
/// within the join's bound `by` when given (`Session::decline`).
async fn decline(
    session: &mut Session,
    shared: &Shared,
    reason: Decline,
    detail: MorkDeclineDetail,
    by: Option<Instant>,
) -> Joined {
    log_decline(shared, session.player(), "server", reason, detail);
    session.decline(reason, detail, by).await;
    Joined::Declined(reason)
}

/// Writes to the server's log that `player`'s join was declined, by which side, why and what
/// differed, so that the operator can find the cause (D-WKXBE4UQWRSC7MZS).
fn log_decline(shared: &Shared, player: Fingerprint, by: &str, reason: Decline, detail: MorkDeclineDetail) {
    (shared.options.log)(format_args!("join of {player} declined by the {by} for {}: {detail}", reason.name()));
}

/// Asks the sim for a seat for `player`, and waits for its answer no longer than the content's
/// join patience: a join that never got a gate, or that the sim did not answer in time, is given
/// up, so that no join holds a gate, a place for one, or its client, for longer. Giving up waits
/// out a tick deciding the join, but not the ticks that put it back.
async fn seat_asked(player: Fingerprint, shared: &Shared) -> Option<Outcome> {
    let deadline = Instant::now() + Duration::from_millis(u64::from(shared.options.content.join_patience_ms));
    let _place = timeout_at(deadline, shared.joining.acquire()).await.ok()?.expect("the semaphore is never closed");
    // A place is held per gate, and a gate is let go when its join's answer is read or the join
    // is given up.
    let gate = shared.gates.iter().find(|gate| gate.claim(player)).expect("a place is held for each gate");
    match timeout_at(deadline, gate.answer()).await {
        Ok(outcome) => Some(outcome),
        Err(_) => gate.give_up().await,
    }
}

/// What a server of `options` tells the client it seats on `tick` as `actor`.
pub(crate) fn welcome_to(options: &ServerOptions, tick: u64, actor: u16) -> Welcome {
    let content = &options.content;
    Welcome {
        tick_hz: content.tick_hz,
        ramp_cap: options.ramp_cap,
        tick,
        terrain_seed: content.world.terrain_seed,
        actor,
        input_lead_ticks: content.players.input_lead_ticks,
        stale_after_ticks: content.players.stale_after_ticks,
        expiry_ticks: content.expiry_ticks(),
        game_time_at_start_ms: options.game_time_at_start_ms,
        admissions: admissions(content.devtools.grant, options.habitus_table.player()),
    }
}

/// Welcomes the client to its seat, then carries its two streams until it leaves.
async fn play(session: &mut Session, shared: &Shared, lane: &Lane, tick: u64, actor: u16) -> SessionEnd {
    let welcome = session.welcome(welcome_to(&shared.options, tick, actor));
    if welcome.await.is_err() {
        return SessionEnd::Lost;
    }
    // The two are read side by side in this task, and both end with it.
    let (inputs, player) = (session.inputs(), session.player());
    tokio::select! {
        end = serve(session, shared, lane) => end,
        end = carry_inputs(inputs, player, shared, lane) => end,
    }
}

/// Plays the session out, unless the sim supersedes it for a later join of the same player. Then
/// the connection is closed here, on the network side, rather than waiting for the session to
/// notice: one blocked on a client that gives the stream no room would never look, and the join
/// that waits for the character would wait with it. What the session waits on then fails at once.
async fn until_superseded(playing: impl Future<Output = SessionEnd>, lane: &Lane, closer: &Closer) -> SessionEnd {
    let mut playing = pin!(playing);
    tokio::select! {
        end = &mut playing => return end,
        () = lane.superseded() => {}
    }
    closer.close(SessionEnd::Replaced);
    playing.await;
    SessionEnd::Replaced
}

/// The want a control message makes, if it is one.
fn want_of(message: &Message) -> Option<Want> {
    match *message {
        Message::Want { pos, full } => Some(Want::Chunk { pos, full }),
        Message::WantColumn { column } => Some(Want::Column(column)),
        Message::Unwant { pos } => Some(Want::NoChunk(pos)),
        Message::UnwantColumn { column } => Some(Want::NoColumn(column)),
        _ => None,
    }
}

/// Carries the client's inputs to the sim, in the order it sent them. A full ring waits for the
/// sim's next take, a tick away at most, and holds back nothing but the inputs behind it. Ends
/// only for a client that broke the protocol: a connection that ends is the control stream's to
/// tell of, which knows a goodbye from a loss. An input that decodes but chooses a hand the kit
/// has no slot for is a breach too, judged here so that the sim takes only slots there are, and
/// logged, as only the content tells it from a well-formed input.
async fn carry_inputs(mut inputs: Inputs, player: Fingerprint, shared: &Shared, lane: &Lane) -> SessionEnd {
    let slots = shared.options.spawn_kit.slots();
    loop {
        let input = match inputs.next().await {
            Ok(input) => input,
            Err(Failure(MorkFailure::Transport)) => return std::future::pending().await,
            Err(_) => return SessionEnd::Lost,
        };
        if let Some(slot) = input.hand.filter(|&slot| usize::from(slot) >= slots) {
            (shared.options.log)(format_args!(
                "input of {player} broke the protocol: hand {slot} is past the kit's slots, items.kit_slots {slots}"
            ));
            return SessionEnd::Lost;
        }
        if !lane.inputs.push(input) {
            shared.stats.input_pushed_back();
            while !lane.inputs.push(input) {
                lane.input_room.notified().await;
            }
        }
    }
}

/// Carries the client's chunk asks to the sim and the sim's answers to the client, until it leaves.
async fn serve(session: &mut Session, shared: &Shared, lane: &Lane) -> SessionEnd {
    let ticker = session.ticker();
    let mut pacer = Pacer::new(u64::from(shared.options.content.world.stream_kbit_per_s), Instant::now());
    let mut paying = false;
    // A want read while its ring was full. The stream is not read while it is pushed back, so that
    // the client alone waits, but everything else goes on: answers must keep leaving, since that
    // is what frees the slots the sim is waiting for before it takes more.
    let mut pushed_back: Option<Want> = None;
    loop {
        if pushed_back.is_some_and(|want| lane.wants.push(want)) {
            pushed_back = None;
        }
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
            // What the wire has carried since the last answer may put this one off.
            pacer.observe(Instant::now(), || session.traffic().sent_bytes);
            if pacer.is_due(Instant::now()) {
                match deliver(session, lane, at).await {
                    Ok(Some(sent)) => {
                        shared.stats.chunk_served(sent as u64);
                        pacer.charge(Instant::now(), sent as u64);
                    }
                    Ok(None) => shared.stats.answer_dropped(),
                    Err(_) => return SessionEnd::Lost,
                }
                continue;
            }
            due = Some(pacer.due());
        } else {
            paying = false;
        }
        tokio::select! {
            message = session.next_message(), if pushed_back.is_none() => match message {
                Ok(Message::Bye) => return SessionEnd::Clean,
                Ok(message) => {
                    let Some(want) = want_of(&message) else { return SessionEnd::Lost };
                    if !lane.wants.push(want) {
                        shared.stats.want_pushed_back();
                        pushed_back = Some(want);
                    }
                }
                Err(_) => return SessionEnd::Lost,
            },
            () = lane.wake.notified() => {}
            () = lane.want_room.notified(), if pushed_back.is_some() => {}
            () = sleep_until(due.unwrap_or_else(Instant::now)), if due.is_some() => {}
        }
    }
}

/// Sends the answer in slot `at` on the control stream, gives the slot back to the sim, and
/// returns how many bytes it took; `None` for an answer the client let go of, which is not sent.
async fn deliver(session: &mut Session, lane: &Lane, at: usize) -> Result<Option<usize>, Failure> {
    let slot = &lane.answers[at];
    if slot.is_dropped() {
        slot.pass_to(Phase::Done);
        return Ok(None);
    }
    let (message, chunk) = {
        let mut answer = slot.answer();
        let message = match answer.kind {
            AnswerKind::Refused(reason) => Message::Refused { pos: answer.pos, reason },
            AnswerKind::ColumnRefused(reason) => Message::ColumnRefused { column: answer.pos.column(), reason },
            AnswerKind::Generate { full: false, .. } => {
                Message::ChunkState { pos: answer.pos, state: answer.state, payload: Vec::new() }
            }
            AnswerKind::Generate { full: true, .. } | AnswerKind::Edited => Message::ChunkState {
                pos: answer.pos,
                state: answer.state,
                payload: std::mem::take(&mut lane.chunk(answer.chunk.expect("it carries blocks")).encoded),
            },
            AnswerKind::Column => Message::ColumnState {
                column: answer.pos.column(),
                state: answer.state,
                payload: std::mem::take(&mut answer.heights),
            },
        };
        (message, answer.chunk)
    };
    let lent = Lent { lane, at, chunk, message };
    let sent = session.send(&lent.message).await;
    drop(lent);
    slot.pass_to(Phase::Done);
    sent.map(Some)
}

/// An answer's message on its way to the client, with the buffer lent to it from its slot or its
/// chunk buffer. However the message is done with, sent or dropped with a session that ends while
/// the send waits, the buffer goes back to where it was lent from, keeping its capacity: the
/// next answer there is built without allocating.
struct Lent<'a> {
    lane: &'a Lane,
    at: usize,
    chunk: Option<u32>,
    message: Message,
}

impl Drop for Lent<'_> {
    fn drop(&mut self) {
        match (&mut self.message, self.chunk) {
            (Message::ChunkState { payload, .. }, Some(chunk)) => {
                self.lane.chunk(chunk).encoded = std::mem::take(payload);
            }
            (Message::ColumnState { payload, .. }, _) => {
                self.lane.answers[self.at].answer().heights = std::mem::take(payload);
            }
            _ => {}
        }
    }
}
