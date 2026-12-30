//! The client side of the transport: a driver task on the core's runtime that turns commands
//! into QUIC sessions and session traffic into events.
//!
//! One task, the session's, writes the event ring, which has a single producer, and both streams
//! the client writes: the control stream, and the input stream it opens once welcomed. Once joined
//! it writes each a piece at a time (`Outgoing`), so that a stream the server gives no credit holds
//! back neither the other nor the datagrams. The control stream is read by a task of its own,
//! because a message is read in several awaits that `select!` could cancel in the middle; it hands
//! what it read to the session task over a bounded channel.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use quinn::{ConnectionError, Endpoint};
use tokio::select;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::timeout;

use super::conditioner::LinkConditions;
use super::counters::LinkCounters;
use super::outgoing::Outgoing;
use super::tls::{SERVER_NAME, client_config};
use super::trust::{Credential, Fingerprint, Judgement, Offer, Pins, Verdict};
use super::{Failure, MorkFailure, close, read_frame, read_frame_if, socket, write_message};
use crate::announcement::MorkAnnouncement;
use crate::content::{CacheNotes, ContentCache, ContentOrigin, SharedContent};
use crate::identity::MorkContentIdentity;
use crate::protocol::{
    ActorsHeader, CloseCode, Decline, Message, MorkDeclineDetail, PROTOCOL_DIGEST, Part, PartRecords, Tag, actors_in,
    actors_part_in, builds_in, chunk_answer_in, column_answer_in, column_digests_in, cracks_in, digests_in, edits_in,
    shared_content_in,
};
use crate::shared::{Command, DeclineDetails, Event, QueuedInput, Shared};

/// How long the client waits for the server to close an ending connection, or retries a
/// connection refusal right after a trust probe or cancelled join while its place is freed.
const GOODBYE_TIMEOUT: Duration = Duration::from_secs(2);

/// Initial pause before retrying a `CONNECTION_REFUSED` right after a trust probe, short enough
/// to catch a probe place the server releases a moment later.
const PROBE_RETRY_INITIAL_BACKOFF: Duration = Duration::from_millis(10);

/// Cap on the exponential retry pause after a trust probe. Each refused attempt opens its own
/// `Endpoint` whose closed connection drains for ~3 s in Quinn, so capping at 200 ms bounds the
/// concurrent draining endpoints (and their UDP sockets and receive buffers) across
/// `GOODBYE_TIMEOUT` when a server is genuinely full.
const PROBE_RETRY_MAX_BACKOFF: Duration = Duration::from_millis(200);

/// Next retry pause in the capped exponential backoff schedule for post-probe refusals.
fn next_probe_retry_backoff(current: Duration) -> Duration {
    current.saturating_mul(2).min(PROBE_RETRY_MAX_BACKOFF)
}

/// Answers the stream reader may have ahead of the session task. Each holds an inbox buffer, so
/// the reader also waits for one of those.
const ANSWERS_AHEAD: usize = 4;

/// What the driver needs to open its endpoints.
#[derive(Clone)]
pub struct Link {
    pub counters: Arc<LinkCounters>,
    pub conditions: Option<LinkConditions>,
    /// The player's key, which every server is shown.
    pub player: Arc<Credential>,
    /// The servers the player trusts.
    pub pins: Arc<Pins>,
    /// The key the client's launcher vouches for: a server offering it at an address no pin names
    /// is trusted for the client's life, unasked and unpinned (D-PGXHPDFUMPM7NPDX).
    pub vouched: Option<Fingerprint>,
    /// The content cache, which the join's content stage reads and places servers' content in.
    pub cache: ContentCache,
}

/// A trust probe or cancelled join that just ended at `address` may still be releasing its
/// connection place on the server; a reconnect to the same address retries `CONNECTION_REFUSED`
/// until `until`.
#[derive(Clone, Copy)]
struct ProbeRetry {
    address: SocketAddr,
    until: tokio::time::Instant,
}

/// Serves commands until the runtime is dropped. The pins are read and written here, between
/// sessions or within one, never on the API thread.
pub async fn drive(shared: &'static Shared, link: Link) {
    let mut probe_retry = None;
    loop {
        let outcome = match shared.next_command().await {
            Command::Connect { address } => session(shared, &link, address, &mut probe_retry).await,
            Command::Forget(address) => forget(shared, &link, address).await,
            _ => continue,
        };
        if let Err(Failure(failure)) = outcome {
            shared.emit(Event::Failed(failure)).await;
        }
    }
}

/// Forgets the key pinned to `address`, so that the next join there is judged as on first use. The
/// launcher's vouch is no pin and outlasts it.
async fn forget(shared: &Shared, link: &Link, address: SocketAddr) -> Result<(), Failure> {
    link.pins.forget(address).map_err(|_| Failure(MorkFailure::Pins))?;
    shared.emit(Event::Forgotten).await;
    Ok(())
}

/// What a server answers to a hello that claims `protocol_digest`, for a test to stand in for a
/// client of another protocol: this core can speak no protocol but its own. It trusts any server,
/// as a player of its own with no pins, so no shipped build has it.
#[cfg(feature = "test-hooks")]
pub async fn hello_with_digest(address: SocketAddr, protocol_digest: u64) -> Result<Message, Failure> {
    let endpoint = open_endpoint(
        &Link {
            counters: Arc::default(),
            conditions: None,
            player: Arc::new(Credential::generate()),
            pins: Arc::new(Pins::at(std::path::PathBuf::new())),
            vouched: None,
            cache: ContentCache::new(std::path::Path::new(""), 1),
        },
        address,
    )?;
    let connection = endpoint.connect(address, SERVER_NAME).map_err(|_| Failure(MorkFailure::Connect))?.await?;
    let (mut send, mut recv) = connection.open_bi().await?;
    let mut scratch = Vec::new();
    write_message(&mut send, &Message::Hello { protocol_digest }, &mut scratch).await?;
    read_frame(&mut recv, &mut scratch).await?;
    let answer = Message::decode(&scratch).ok_or(Failure(MorkFailure::Protocol));
    close(&connection, CloseCode::Done);
    answer
}

fn open_endpoint(link: &Link, address: SocketAddr) -> Result<Endpoint, Failure> {
    let unspecified: SocketAddr = if address.is_ipv4() { ([0, 0, 0, 0], 0).into() } else { ([0u16; 8], 0).into() };
    let mut endpoint = socket::open(unspecified, None, link.conditions, link.counters.clone())
        .map_err(|_| Failure(MorkFailure::Connect))?;
    endpoint.set_default_client_config(client_config(&link.player));
    Ok(endpoint)
}

/// The control stream's reader, as the session task holds it.
struct Answers {
    task: Option<JoinHandle<Result<(), Failure>>>,
    events: mpsc::Receiver<Event>,
}

impl Answers {
    fn start(shared: &'static Shared, recv: quinn::RecvStream) -> Self {
        let (to_session, events) = mpsc::channel(ANSWERS_AHEAD);
        Self { task: Some(tokio::spawn(read_answers(shared, recv, to_session))), events }
    }

    /// Ends the reader and gives back the inbox buffers of the answers it never delivered. The
    /// reader claims a buffer only once it holds a channel slot and sends the answer in the same
    /// step, so each buffer is either in the channel, which this empties, or already an event on
    /// the ring, which the API thread frees. The reader has ended before the channel is emptied:
    /// one aborted while it ran goes on to its next await, and could send after it otherwise.
    async fn end(mut self, shared: &Shared) {
        if let Some(task) = self.task.take() {
            task.abort();
            // Its result is the session's to judge while it lives (`serve`); here it only ends.
            let _ = task.await;
        }
        self.events.close();
        while let Ok(event) = self.events.try_recv() {
            if let Some(parcel) = event.parcel() {
                shared.inbox.free(parcel.buffer);
            }
        }
    }
}

/// A join past its content stage: the content the server announced is in the cache, and the
/// client is to hold it before it asks for a seat.
struct Staged {
    endpoint: Endpoint,
    connection: quinn::Connection,
    send: quinn::SendStream,
    recv: quinn::RecvStream,
    scratch: Vec<u8>,
}

/// How a cancelled `join` left the transport.
enum CancelledJoin {
    /// Cancelled during post-refusal backoff with no connection attempt in flight; keep any
    /// existing `ProbeRetry` window intact without extending it.
    InBackoff,
    /// Cancelled while a QUIC `Initial` was in flight; the unestablished attempt drains in the
    /// background (without `wait_idle`, so an unanswered peer still cancels immediately), and
    /// `ProbeRetry` is opened for the address in case the server already took a place.
    Connecting,
    /// Cancelled after a QUIC connection was established; close and drain `Endpoint` and open
    /// `ProbeRetry` before emitting `Event::Closed`.
    Established(Endpoint),
}

/// How far a join got.
enum Joining {
    Staged(Staged),
    /// The join is over, and the event that says why is out: either side declined.
    Over,
    /// `Command::Disconnect` arrived while joining.
    Cancelled(CancelledJoin),
    /// The server proved a key different from the one pinned to its address; the probe is closing,
    /// and its endpoint is drained before the verdict is reported.
    Changed {
        offered: Fingerprint,
        pinned: Fingerprint,
        endpoint: Endpoint,
    },
    /// The server proved a key no pin names and the launcher does not vouch for; the client left
    /// before saying anything, and the player is to be asked.
    Unknown(Fingerprint, Endpoint),
}

fn open_probe_retry(address: SocketAddr, probe_retry: &mut Option<ProbeRetry>) {
    *probe_retry = Some(ProbeRetry { address, until: tokio::time::Instant::now() + GOODBYE_TIMEOUT });
    #[cfg(test)]
    probe_hook::record_probe_retry_open();
}

/// Waits for a closing trust probe or cancelled join's endpoint to go idle before the next event
/// or connection, and opens the refusal retry window for `address` in case the server is still
/// releasing its place.
async fn drain_probe(endpoint: Endpoint, address: SocketAddr, probe_retry: &mut Option<ProbeRetry>) {
    #[cfg(test)]
    let drain_guard = probe_hook::start_drain(&endpoint);
    endpoint.wait_idle().await;
    #[cfg(test)]
    drain_guard.finish(&endpoint);
    open_probe_retry(address, probe_retry);
}

/// A session with the server at `address`, from the join on.
async fn session(
    shared: &'static Shared,
    link: &Link,
    address: SocketAddr,
    probe_retry: &mut Option<ProbeRetry>,
) -> Result<(), Failure> {
    let staged = loop {
        // A disconnect queued while `drain_probe` awaited must end the session before consuming
        // `probe_retry` or opening a new endpoint and transmitting an undrained `Initial`.
        if disconnect_queued(shared) {
            shared.emit(Event::Closed).await;
            return Ok(());
        }
        // Keep `probe_retry` intact until `join` completes without cancellation, so a disconnect
        // before connecting never wipes an unexpired refusal-retry window.
        let retry_until = probe_retry.filter(|retry| retry.address == address).map(|retry| retry.until);
        let joining = match join(shared, link, address, retry_until).await {
            Ok(joining) => joining,
            Err(failure) => {
                *probe_retry = None;
                return Err(failure);
            }
        };
        match joining {
            Joining::Staged(staged) => {
                *probe_retry = None;
                break staged;
            }
            Joining::Over => {
                *probe_retry = None;
                return Ok(());
            }
            Joining::Cancelled(cancelled) => {
                match cancelled {
                    CancelledJoin::InBackoff => {}
                    CancelledJoin::Connecting => open_probe_retry(address, probe_retry),
                    CancelledJoin::Established(endpoint) => {
                        drain_probe(endpoint, address, probe_retry).await;
                    }
                }
                shared.emit(Event::Closed).await;
                return Ok(());
            }
            Joining::Changed { offered, pinned, endpoint } => {
                drain_probe(endpoint, address, probe_retry).await;
                shared.offer(Offer { offered, pinned: Some(pinned) });
                shared.emit(Event::Trust(Verdict::Changed)).await;
                return Ok(());
            }
            // The player may take as long as they like to answer, so no connection is held
            // meanwhile: a key trusted is pinned, and the join begins again, where the server
            // must prove that same key.
            Joining::Unknown(offered, endpoint) => {
                shared.offer(Offer { offered, pinned: None });
                shared.emit(Event::Trust(Verdict::Asked)).await;
                let answer = trust_answered(shared).await;
                drain_probe(endpoint, address, probe_retry).await;
                match answer {
                    Some(true) => link.pins.pin(address, offered).map_err(|_| Failure(MorkFailure::Pins))?,
                    Some(false) => {
                        shared.emit(Event::Trust(Verdict::Refused)).await;
                        return Ok(());
                    }
                    None => {
                        shared.emit(Event::Closed).await;
                        return Ok(());
                    }
                }
            }
        }
    };
    // The client's answer is the command taken here, a disconnect among them, so no other task
    // takes commands meanwhile.
    let Some(mut staged) = content_held(shared, staged).await? else {
        return Ok(());
    };
    let inputs = select! {
        biased;
        () = disconnect_asked(shared) => {
            close(&staged.connection, CloseCode::Done);
            drain_probe(staged.endpoint, address, probe_retry).await;
            shared.emit(Event::Closed).await;
            return Ok(());
        }
        welcomed = welcome(shared, &mut staged) => welcomed?,
    };
    let Some(mut inputs) = inputs else {
        return Ok(());
    };
    let Staged { endpoint: _, connection, mut send, recv, mut scratch } = staged;
    let mut answers = Answers::start(shared, recv);
    let outcome = serve(shared, &connection, &mut send, &mut inputs, &mut answers, &mut scratch).await;
    answers.end(shared).await;
    shared.clear_rtt();
    shared.emit(outcome?).await;
    Ok(())
}

async fn disconnect_asked(shared: &Shared) {
    while !matches!(shared.next_command().await, Command::Disconnect) {}
}

/// Whether a `Command::Disconnect` is already queued in `shared`, draining any ignored commands
/// ahead of it without waiting.
fn disconnect_queued(shared: &Shared) -> bool {
    while let Some(command) = shared.try_next_command() {
        if matches!(command, Command::Disconnect) {
            return true;
        }
    }
    false
}

/// Whether the player trusts the server they were asked about; `None` when they gave the join up.
async fn trust_answered(shared: &Shared) -> Option<bool> {
    loop {
        match shared.next_command().await {
            Command::Trust(trusted) => return Some(trusted),
            Command::Disconnect => return None,
            _ => {}
        }
    }
}

/// Connects, judges the key the server proved it holds against the player's pins, and only then
/// says hello, judges what the server announced and runs the content stage.
///
/// A server may never answer a join; `Command::Disconnect` cancels it at any await point. Once a
/// live QUIC connection is open, cancellation closes it and returns its endpoint to drain; while
/// `connecting` is in flight, it drops the unestablished attempt and opens `ProbeRetry` for the
/// address without awaiting `wait_idle`.
async fn join(
    shared: &'static Shared,
    link: &Link,
    address: SocketAddr,
    retry_until: Option<tokio::time::Instant>,
) -> Result<Joining, Failure> {
    // What a previous join announced, failed at or was declined for is not this one's.
    shared.announce(MorkAnnouncement::default());
    shared.serve_with(None);
    shared.record_details(&DeclineDetails::alike(MorkDeclineDetail::NONE));
    let mut backoff = PROBE_RETRY_INITIAL_BACKOFF;
    let (endpoint, connection) = loop {
        // Each attempt opens its own endpoint so a refused handshake's ~3 s initial close timer
        // never lingers on the endpoint a subsequent probe may drain (L-VW2O3TL4FQFTGS4G).
        let endpoint = open_endpoint(link, address)?;
        #[cfg(test)]
        probe_hook::record_connect_attempt();
        let connecting = endpoint.connect(address, SERVER_NAME).map_err(|_| Failure(MorkFailure::Connect))?;
        let connected = select! {
            biased;
            connected = connecting => connected,
            () = disconnect_asked(shared) => return Ok(Joining::Cancelled(CancelledJoin::Connecting)),
        };
        match connected {
            Ok(connection) => break (endpoint, connection),
            Err(ConnectionError::ConnectionClosed(close))
                if close.error_code == quinn::TransportErrorCode::CONNECTION_REFUSED =>
            {
                drop(endpoint);
                // If a trust probe just ended, the server's probe task may still be releasing its
                // place; retry `CONNECTION_REFUSED` with capped exponential backoff within the
                // carried window so a genuinely full server does not pile up draining endpoints.
                if let Some(deadline) = retry_until {
                    let now = tokio::time::Instant::now();
                    if now < deadline {
                        let pause = backoff.min(deadline - now);
                        backoff = next_probe_retry_backoff(backoff);
                        #[cfg(test)]
                        probe_hook::enter_backoff();
                        select! {
                            biased;
                            () = disconnect_asked(shared) => return Ok(Joining::Cancelled(CancelledJoin::InBackoff)),
                            () = tokio::time::sleep(pause) => continue,
                        }
                    }
                }
                let detail = MorkDeclineDetail::of(format_args!("the server refused a new connection"));
                shared.decline(Decline::ServerFull, DeclineDetails::unsent(detail)).await;
                return Ok(Joining::Over);
            }
            Err(_) => return Err(Failure(MorkFailure::Connect)),
        }
    };
    // The client's verifier takes no server without a key it can fingerprint.
    let offered = Fingerprint::of_peer(&connection).ok_or(Failure(MorkFailure::Protocol))?;
    match link.pins.judge(address, offered).map_err(|_| Failure(MorkFailure::Pins))? {
        Judgement::Pinned => {}
        // The launcher's word stands for the player's answer, for this client's life only.
        Judgement::Unknown if link.vouched == Some(offered) => {}
        Judgement::Unknown => {
            close(&connection, CloseCode::Done);
            return Ok(Joining::Unknown(offered, endpoint));
        }
        Judgement::Changed { pinned } => {
            close(&connection, CloseCode::Done);
            return Ok(Joining::Changed { offered, pinned, endpoint });
        }
    }
    let staged = select! {
        biased;
        () = disconnect_asked(shared) => {
            close(&connection, CloseCode::Done);
            return Ok(Joining::Cancelled(CancelledJoin::Established(endpoint)));
        }
        staged = handshake_and_fetch(shared, link, &connection, offered) => staged?,
    };
    let Some((send, recv, scratch)) = staged else {
        return Ok(Joining::Over);
    };
    shared.serve_with(Some(offered));
    Ok(Joining::Staged(Staged { endpoint, connection, send, recv, scratch }))
}

/// Opens the control stream, exchanges `Hello` / `Announce`, and runs the content fetch on an
/// established, trusted connection.
async fn handshake_and_fetch(
    shared: &Shared,
    link: &Link,
    connection: &quinn::Connection,
    offered: Fingerprint,
) -> Result<Option<(quinn::SendStream, quinn::RecvStream, Vec<u8>)>, Failure> {
    let (mut send, mut recv) = connection.open_bi().await?;
    let mut scratch = Vec::new();
    write_message(&mut send, &Message::Hello { protocol_digest: PROTOCOL_DIGEST }, &mut scratch).await?;

    read_frame(&mut recv, &mut scratch).await?;
    let announced = match Message::decode(&scratch) {
        Some(Message::Announce { announcement }) => {
            shared.announce(announcement);
            if let Some((reason, detail)) = MorkAnnouncement::of_this_core().disagreement(&announcement) {
                leave(connection, &mut send, &Message::Declined { reason, detail }, &mut scratch).await;
                shared.decline(reason, DeclineDetails::alike(detail)).await;
                return Ok(None);
            }
            announcement.content
        }
        // The server's decline of the hello: another protocol, or every seat taken.
        Some(Message::Declined { reason, detail }) => {
            let _ = send.finish();
            await_server_close(connection).await;
            shared.decline(reason, DeclineDetails::unsent(detail)).await;
            return Ok(None);
        }
        _ => return Err(Failure(MorkFailure::Protocol)),
    };
    if let Some((reason, detail)) =
        fetch(shared, &link.cache, &mut send, &mut recv, &mut scratch, announced, offered).await?
    {
        leave(connection, &mut send, &Message::Declined { reason, detail }, &mut scratch).await;
        shared.decline(reason, DeclineDetails::alike(detail)).await;
        return Ok(None);
    }
    Ok(Some((send, recv, scratch)))
}

/// The join's content stage on the wire (slice/cache DESIGN part 4, "The fetch and the content
/// stage"): the cache's entry of the `announced` content, of this server or the install, verified
/// through the one load; else the server's own, asked for once, read into the join's scratch,
/// verified through the one load and placed under the server's key. A payload that does not load
/// in this build, or loads as other content than announced, is a reason to decline the join, and
/// nothing is placed; a placing that fails is the cache's own failure, not the server's, and its
/// detail names the file and the system's error. The payload and what it loaded as are freed
/// before this returns (`load_fetched`).
async fn fetch(
    shared: &Shared,
    cache: &ContentCache,
    send: &mut quinn::SendStream,
    recv: &mut quinn::RecvStream,
    scratch: &mut Vec<u8>,
    announced: MorkContentIdentity,
    server: Fingerprint,
) -> Result<Option<(Decline, MorkDeclineDetail)>, Failure> {
    // What the cache could not tidy here goes untold: the net thread has no log of its own.
    if cache.load(announced, Some(server), &mut CacheNotes::default()).is_ok() {
        return Ok(None);
    }
    write_message(send, &Message::ContentWant, scratch).await?;
    read_frame_if(recv, scratch, |tag| tag == Tag::SharedContent).await?;
    load_fetched(shared, cache, scratch, announced, server)
}

/// The fetch's payload, read into `scratch`, loaded and placed in the cache under `server`'s key
/// when it is the `announced` content, as `fetch` says; `scratch` and what the payload loaded as
/// are freed on every way out.
///
/// It must stay free of `.await`: with none, it runs on one thread from start to end, so that
/// thread's own live bytes show the payload freed (D-NQZOY45L24TQMRQ7), which no event of quinn's
/// orders on a shared runtime.
fn load_fetched(
    shared: &Shared,
    cache: &ContentCache,
    scratch: &mut Vec<u8>,
    announced: MorkContentIdentity,
    server: Fingerprint,
) -> Result<Option<(Decline, MorkDeclineDetail)>, Failure> {
    let refused = shared_content_in(scratch).ok_or(Failure(MorkFailure::Protocol)).and_then(|payload| {
        match SharedContent::from_payload(payload) {
            Err(why) => Ok(Some((Decline::ContentUnusable, MorkDeclineDetail::of(format_args!("{why}"))))),
            Ok(loaded) => {
                let identity = MorkContentIdentity::of(&loaded);
                if identity != announced {
                    let detail = MorkDeclineDetail::of(format_args!(
                        "the content: announced structural {:#018x} full {:#018x}, sent structural {:#018x} full {:#018x}",
                        announced.structural, announced.full, identity.structural, identity.full
                    ));
                    return Ok(Some((Decline::ContentMismatch, detail)));
                }
                let mut notes = CacheNotes::default();
                cache.place(ContentOrigin::Server(server), &loaded, &mut notes).map(|_| None).map_err(|error| {
                    let detail = MorkDeclineDetail::of(format_args!("{error}"));
                    shared.record_details(&DeclineDetails::unsent(detail));
                    Failure(MorkFailure::Cache)
                })
            }
        }
    });
    // Its room is the payload's, up to the bound: none of it is kept past the stage.
    *scratch = Vec::new();
    refused
}

/// Tells the client the content is in the cache, and waits for its answer: a `Join` once it holds
/// the content, which asks the server for a seat; a decline for its load, which the server is
/// told; or a disconnect, which gives the join up. The server ending the connection meanwhile, out
/// of patience, ends the join.
async fn content_held(shared: &Shared, mut staged: Staged) -> Result<Option<Staged>, Failure> {
    shared.emit(Event::AwaitingContent).await;
    let Staged { connection, send, scratch, .. } = &mut staged;
    loop {
        select! {
            biased;
            command = shared.next_command() => match command {
                Command::Join => {
                    write_message(send, &Message::Join, scratch).await?;
                    return Ok(Some(staged));
                }
                Command::DeclineJoin(reason) => {
                    let told = Message::Declined { reason, detail: shared.told_detail() };
                    leave(connection, send, &told, scratch).await;
                    // The API thread recorded both texts before the command.
                    shared.emit(Event::Declined(reason)).await;
                    return Ok(None);
                }
                Command::Disconnect => {
                    leave(connection, send, &Message::Bye, scratch).await;
                    shared.emit(Event::Closed).await;
                    return Ok(None);
                }
                _ => {}
            },
            _ = connection.closed() => return Err(Failure(MorkFailure::Transport)),
        }
    }
}

/// The session a welcome opens, unless the actor it makes the player is not one of the `slots` the server announced
/// it keeps: every actor the client holds is bounded by them, the player's own with the rest.
fn connected(welcome: &Message, slots: u32) -> Option<Event> {
    let &Message::Welcome {
        tick_hz,
        ramp_cap,
        tick,
        terrain_seed,
        actor,
        input_lead_ticks,
        stale_after_ticks,
        expiry_ticks,
        game_time_at_start_ms,
        admissions,
    } = welcome
    else {
        return None;
    };
    (u32::from(actor) < slots).then_some(Event::Connected {
        tick_hz,
        tick,
        terrain_seed,
        ramp_cap,
        actor,
        input_lead_ticks,
        stale_after_ticks,
        expiry_ticks,
        game_time_at_start_ms,
        admissions,
    })
}

/// The code the server closed `connection` with, if it is the server that ended it.
fn closed_as(connection: &quinn::Connection) -> Option<CloseCode> {
    match connection.close_reason()? {
        ConnectionError::ApplicationClosed(closed) => CloseCode::from_code(closed.error_code.into_inner()),
        _ => None,
    }
}

/// Takes the join to its session, as `answered_join` says, or to the server's close for a later join of the same
/// player. That close may come before the welcome or right behind it, and then whichever step meets it first fails.
async fn welcome(shared: &Shared, staged: &mut Staged) -> Result<Option<quinn::SendStream>, Failure> {
    match answered_join(shared, staged).await {
        Err(Failure(MorkFailure::Transport)) if closed_as(&staged.connection) == Some(CloseCode::Replaced) => {
            shared.emit(Event::Replaced).await;
            Ok(None)
        }
        outcome => outcome,
    }
}

/// Reads the server's answer to a join: its welcome, after which the session goes on, or its decline where it would
/// have welcomed. Says `Connected` last, when nothing is left that can fail.
async fn answered_join(shared: &Shared, staged: &mut Staged) -> Result<Option<quinn::SendStream>, Failure> {
    let Staged { connection, send, recv, scratch, .. } = staged;
    read_frame(recv, scratch).await?;
    let connected = match Message::decode(scratch) {
        Some(welcome @ Message::Welcome { .. }) => {
            connected(&welcome, shared.announced().actors).ok_or(Failure(MorkFailure::Protocol))?
        }
        // A server with no place left says so where it would have welcomed, or, with every seat
        // held by other players, at the hello.
        Some(Message::Declined { reason, detail }) => {
            let _ = send.finish();
            await_server_close(connection).await;
            shared.decline(reason, DeclineDetails::unsent(detail)).await;
            return Ok(None);
        }
        _ => return Err(Failure(MorkFailure::Protocol)),
    };
    // Opened before the player can move, so that every input has it. Never finished, and dropped
    // (which finishes it) only once the session is over: to the server, an input stream that ends
    // before the goodbye arrives is a broken client.
    let inputs = connection.open_uni().await?;
    shared.publish_rtt(connection.rtt());
    // What is queued is a session's that has ended: the API thread queues none for this one
    // before it hears it is connected.
    while shared.try_next_input().is_some() {}
    shared.emit(connected).await;
    Ok(Some(inputs))
}

/// Turns the server's answers on the control stream into events until the connection ends.
async fn read_answers(
    shared: &'static Shared,
    mut recv: quinn::RecvStream,
    to_session: mpsc::Sender<Event>,
) -> Result<(), Failure> {
    let protocol = || Failure(MorkFailure::Protocol);
    let mut frame = Vec::new();
    loop {
        match read_frame(&mut recv, &mut frame).await {
            Ok(()) => {}
            // The connection ending is the datagram side's to report; a stream that ends while it
            // lives is a breach (`read_exact`).
            Err(Failure(MorkFailure::Transport)) => return Ok(()),
            Err(failure) => return Err(failure),
        }
        // The slot comes first: nothing awaits between taking a buffer and sending its event.
        let Ok(slot) = to_session.reserve().await else { return Ok(()) };
        match Tag::from_byte(frame[0]) {
            Some(Tag::ChunkState) => {
                let answer = chunk_answer_in(&frame).ok_or_else(protocol)?;
                let parcel = if answer.payload.is_empty() {
                    None
                } else {
                    Some(shared.park(answer.payload).await.ok_or_else(protocol)?)
                };
                slot.send(Event::ChunkState { pos: answer.pos, state: answer.state, parcel });
            }
            Some(Tag::ColumnState) => {
                let answer = column_answer_in(&frame).ok_or_else(protocol)?;
                let parcel = if answer.payload.is_empty() {
                    None
                } else {
                    Some(shared.park(answer.payload).await.ok_or_else(protocol)?)
                };
                slot.send(Event::ColumnState { column: answer.column, state: answer.state, parcel });
            }
            Some(Tag::Refused) => match Message::decode(&frame) {
                Some(Message::Refused { pos, reason }) => slot.send(Event::Refused { pos, reason }),
                _ => return Err(protocol()),
            },
            Some(Tag::ColumnRefused) => match Message::decode(&frame) {
                Some(Message::ColumnRefused { column, reason }) => slot.send(Event::ColumnRefused { column, reason }),
                _ => return Err(protocol()),
            },
            _ => return Err(protocol()),
        }
    }
}

/// The ticks of parts the client remembers: a power of two beyond the told wire's longest expiry (`MAX_EXPIRY_TICKS`),
/// so that a part is judged against every tick its words can still matter for.
const PART_TICKS: usize = 256;
const _: () = assert!(PART_TICKS > crate::told::MAX_EXPIRY_TICKS as usize);

/// Which parts of the recent ticks of actors the client has heard, so that each part is taken once and in whatever
/// order its tick comes: a part of an older tick is as much news as a newer one, as the capi's told set orders the
/// words of each slot by their ticks (the per-slot watermarks, D-PLHL4VJV6T22U665). A part of a tick older than the
/// window, or one the window has already seen, is dropped. A part naming a slot past the server's announced actor
/// capacity is a failure of the protocol.
struct Parts {
    /// The server's actor slots, from its announcement.
    slots: u32,
    newest: u64,
    /// What each recent tick is known by: tick `t` is entry `t % PART_TICKS`.
    ticks: [TickParts; PART_TICKS],
}

#[derive(Clone, Copy)]
struct TickParts {
    tick: u64,
    heard: bool,
    last: u8,
    /// A bit for each part heard: part `i` is bit `i`.
    parts: u16,
}

impl TickParts {
    const NONE: Self = Self { tick: 0, heard: false, last: 0, parts: 0 };
}

impl Parts {
    /// The parts of a server with `slots` actor slots, none heard.
    fn of(slots: u32) -> Self {
        Self { slots, newest: 0, ticks: [TickParts::NONE; PART_TICKS] }
    }

    fn entry_of(tick: u64) -> usize {
        usize::try_from(tick % PART_TICKS as u64).expect("an index of the window")
    }

    /// Whether the part is news, noting it: not heard before, and of a tick within the window. The parts of a tick
    /// must agree on its last, or the server has broken the protocol.
    fn take(&mut self, tick: u64, part: Part) -> Result<bool, Failure> {
        if self.newest.saturating_sub(tick) >= PART_TICKS as u64 {
            return Ok(false);
        }
        let entry = &mut self.ticks[Self::entry_of(tick)];
        if entry.heard && tick < entry.tick {
            return Ok(false);
        }
        if !entry.heard || tick > entry.tick {
            *entry = TickParts { tick, heard: true, last: part.last, parts: 0 };
        } else if part.last != entry.last {
            return Err(Failure(MorkFailure::Protocol));
        }
        let bit = 1 << part.index;
        let news = entry.parts & bit == 0;
        entry.parts |= bit;
        self.newest = self.newest.max(tick);
        Ok(news)
    }

    /// Whether every part of `tick` has been heard.
    fn whole(&self, tick: u64) -> bool {
        let entry = &self.ticks[Self::entry_of(tick)];
        entry.heard && entry.tick == tick && u32::from(entry.parts) == (1 << (u32::from(entry.last) + 1)) - 1
    }
}

/// A part's tick, its place among the tick's, and the own state part 0 carries.
struct PartHeard {
    tick: u64,
    part: Part,
    header: Option<ActorsHeader>,
}

/// Delivers a part of a tick's actors: its announcement, then its actors, then its departures, unless the part is
/// not news (`Parts::take`) or a test loses it (`Shared::ignores_actors`), which is gone.
async fn on_part(
    shared: &Shared,
    parts: &mut Parts,
    heard: PartHeard,
    records: PartRecords<'_>,
) -> Result<(), Failure> {
    let PartHeard { tick, part, header } = heard;
    if shared.ignores_actors() || !parts.take(tick, part)? {
        return Ok(());
    }
    let (actors, departures) = (records.actors(), records.departures());
    let past = |slot: u16| u32::from(slot) >= parts.slots;
    if records.actors().any(|actor| past(actor.id)) || records.departures().any(|departure| past(departure.slot)) {
        return Err(Failure(MorkFailure::Protocol));
    }
    let actor_count = u8::try_from(actors.len()).expect("a part holds at most 255 actors");
    let departure_count = u8::try_from(departures.len()).expect("a part holds at most 255 departures");
    shared.emit(Event::ActorsPart { tick, part, header, actors: actor_count, departures: departure_count }).await;
    for actor in actors {
        shared.emit(Event::Actor(actor)).await;
    }
    for departure in departures {
        shared.emit(Event::Departure(departure)).await;
    }
    if parts.whole(tick) {
        shared.record_actors_queued(tick);
    }
    Ok(())
}

/// Handles a datagram from the server.
async fn on_datagram(shared: &Shared, bytes: &[u8], parts: &mut Parts) -> Result<(), Failure> {
    match bytes.first().copied().and_then(Tag::from_byte) {
        Some(Tag::Digests) => {
            for digest in digests_in(bytes).ok_or(Failure(MorkFailure::Protocol))? {
                shared.emit(Event::Digest { pos: digest.pos, state: digest.state }).await;
            }
        }
        Some(Tag::ColumnDigests) => {
            for digest in column_digests_in(bytes).ok_or(Failure(MorkFailure::Protocol))? {
                shared.emit(Event::ColumnDigest { column: digest.column, state: digest.state }).await;
            }
        }
        Some(Tag::Edits) => {
            for record in edits_in(bytes).ok_or(Failure(MorkFailure::Protocol))? {
                shared.emit(Event::Edits(record)).await;
            }
        }
        Some(Tag::Cracks) => {
            let (tick, _, cracks) = cracks_in(bytes).ok_or(Failure(MorkFailure::Protocol))?;
            for word in cracks {
                shared.emit(Event::Crack { tick, word }).await;
            }
        }
        Some(Tag::Builds) => {
            for outcome in builds_in(bytes).ok_or(Failure(MorkFailure::Protocol))? {
                shared.emit(Event::BuildOutcome(outcome)).await;
            }
        }
        Some(Tag::Actors) => {
            let (header, records) = actors_in(bytes).ok_or(Failure(MorkFailure::Protocol))?;
            let part = Part { index: 0, last: header.last_part };
            on_part(shared, parts, PartHeard { tick: header.tick, part, header: Some(header) }, records).await?;
        }
        Some(Tag::ActorsPart) => {
            let (tick, part, records) = actors_part_in(bytes).ok_or(Failure(MorkFailure::Protocol))?;
            on_part(shared, parts, PartHeard { tick, part, header: None }, records).await?;
        }
        _ => match Message::decode(bytes) {
            Some(Message::Tick { tick }) => shared.record_tick(tick),
            _ => return Err(Failure(MorkFailure::Protocol)),
        },
    }
    Ok(())
}

/// Serves a joined session until it ends, and gives back the event that says it ended well, for
/// the caller to send once the reader has ended: what the session says last, it says last.
async fn serve(
    shared: &'static Shared,
    connection: &quinn::Connection,
    send: &mut quinn::SendStream,
    inputs: &mut quinn::SendStream,
    answers: &mut Answers,
    scratch: &mut Vec<u8>,
) -> Result<Event, Failure> {
    let mut parts = Parts::of(shared.announced().actors);
    // Each stream's message on its way. No branch waits for more than a piece of one, and the next
    // is taken only once it is through, so a full stream holds back its own messages alone.
    let (mut control, mut upstream) = (Outgoing::default(), Outgoing::default());
    loop {
        select! {
            datagram = connection.read_datagram() => match datagram {
                Ok(bytes) => {
                    // Before the datagram's events, so that what a frame lets the client do is judged by a
                    // round trip as new as the frame.
                    shared.publish_rtt(connection.rtt());
                    on_datagram(shared, &bytes, &mut parts).await?;
                }
                Err(ConnectionError::ApplicationClosed(closed)) => {
                    return match CloseCode::from_code(closed.error_code.into_inner()) {
                        Some(CloseCode::Done) => Ok(Event::Closed),
                        Some(CloseCode::Replaced) => Ok(Event::Replaced),
                        Some(CloseCode::Violation) | None => Err(Failure(MorkFailure::Protocol)),
                    };
                }
                Err(_) => return Err(Failure(MorkFailure::Transport)),
            },
            Some(event) = answers.events.recv() => shared.emit(event).await,
            finished = async { answers.task.as_mut().expect("guarded").await }, if answers.task.is_some() => {
                answers.task = None;
                // What the reader delivered before it ended still counts.
                while let Ok(event) = answers.events.try_recv() {
                    shared.emit(event).await;
                }
                // A task that panicked is the core's bug, and ends the session like a broken stream.
                finished.map_err(|_| Failure(MorkFailure::Transport))??;
            }
            written = control.write_some(send), if !control.is_through() => written?,
            written = upstream.write_some(inputs), if !upstream.is_through() => written?,
            command = shared.next_command(), if control.is_through() => match command {
                Command::Disconnect => {
                    send_queued_inputs(shared, inputs, &mut upstream).await?;
                    say_goodbye(connection, send, scratch).await;
                    return Ok(Event::Closed);
                }
                Command::Want { pos, full } => control.put(&Message::Want { pos, full }),
                Command::WantColumn(column) => control.put(&Message::WantColumn { column }),
                Command::Unwant(pos) => control.put(&Message::Unwant { pos }),
                Command::UnwantColumn(column) => control.put(&Message::UnwantColumn { column }),
                Command::Connect { .. }
                | Command::Trust(_)
                | Command::Forget(_)
                | Command::Join
                | Command::DeclineJoin(_) => {}
            },
            input = shared.next_input(), if upstream.is_through() => upstream.put(&input_message(input)),
        }
    }
}

fn input_message(queued: QueuedInput) -> Message {
    let QueuedInput { seq, placement, tick, input, hand, build, mode } = queued;
    Message::Input { seq, placement, tick, input, hand, build, mode }
}

/// Writes the inputs queued before the player left, what it last did among them, before the
/// goodbye is written. That is no promise of the order they are read in: they are on another
/// stream, so the network, or the server, which reads the two apart, may take the goodbye first,
/// and the last of them are then lost.
///
/// A server that gives them no credit holds the player no longer than `GOODBYE_TIMEOUT`, and the
/// leaving goes on. A write that fails ends the session with that failure.
async fn send_queued_inputs(
    shared: &Shared,
    stream: &mut quinn::SendStream,
    upstream: &mut Outgoing,
) -> Result<(), Failure> {
    let all = async {
        loop {
            upstream.flush(stream).await?;
            let Some(input) = shared.try_next_input() else { return Ok::<(), Failure>(()) };
            upstream.put(&input_message(input));
        }
    };
    // Only the time running out is let pass.
    timeout(GOODBYE_TIMEOUT, all).await.unwrap_or(Ok(()))
}

/// Leaves in a way the server can tell from a lost connection: the goodbye is reliable, so loss
/// delays it and does not turn it into a timeout on the server.
async fn say_goodbye(connection: &quinn::Connection, send: &mut quinn::SendStream, scratch: &mut Vec<u8>) {
    leave(connection, send, &Message::Bye, scratch).await;
}

/// Ends the session with `farewell`, a `Bye` or the join's `Declined`, waiting for the server to
/// close the connection (after freeing its place) before reporting the end.
async fn leave(
    connection: &quinn::Connection,
    send: &mut quinn::SendStream,
    farewell: &Message,
    scratch: &mut Vec<u8>,
) {
    if write_message(send, farewell, scratch).await.is_ok() && send.finish().is_ok() {
        await_server_close(connection).await;
    } else {
        close(connection, CloseCode::Done);
    }
}

/// Waits for the server's close, which arrives only after the server has freed the session's
/// connection place, closing on our own side if `GOODBYE_TIMEOUT` elapses first.
async fn await_server_close(connection: &quinn::Connection) {
    if timeout(GOODBYE_TIMEOUT, connection.closed()).await.is_err() {
        close(connection, CloseCode::Done);
    }
}

#[cfg(test)]
mod stall_tests;

#[cfg(test)]
mod probe_hook {
    use std::net::SocketAddr;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use quinn::Endpoint;
    use tokio::sync::Notify;

    use super::{CloseCode, Duration, SERVER_NAME, close, timeout};

    #[derive(Clone, Copy, Debug)]
    pub(super) struct DrainRecord {
        pub(super) open_before: usize,
        pub(super) open_after: usize,
    }

    pub(super) struct ProbeObserver {
        hold_addr: Option<SocketAddr>,
        hold_armed: Mutex<bool>,
        hold_entered: Arc<Notify>,
        release_hold: Arc<Notify>,
        backoff_entered: Arc<Notify>,
        connect_attempts: AtomicUsize,
        probe_retry_opens: AtomicUsize,
        drains: Mutex<Vec<DrainRecord>>,
    }

    impl ProbeObserver {
        pub(super) fn new(hold_addr: Option<SocketAddr>) -> Arc<Self> {
            Arc::new(Self {
                hold_addr,
                hold_armed: Mutex::new(false),
                hold_entered: Arc::new(Notify::new()),
                release_hold: Arc::new(Notify::new()),
                backoff_entered: Arc::new(Notify::new()),
                connect_attempts: AtomicUsize::new(0),
                probe_retry_opens: AtomicUsize::new(0),
                drains: Mutex::new(Vec::new()),
            })
        }

        /// Arms a real QUIC connection on the next `drain_probe` endpoint so `wait_idle` cannot
        /// complete until `release_hold()` is called.
        pub(super) fn arm_hold(&self) {
            *self.hold_armed.lock().expect("lock") = true;
        }

        pub(super) async fn wait_hold_entered(&self) {
            const HANG_GUARD: Duration = Duration::from_secs(5);
            // wall: guard
            timeout(HANG_GUARD, self.hold_entered.notified())
                .await
                .expect("timed out waiting for drain_probe to enter wait_idle");
        }

        pub(super) fn release_hold(&self) {
            self.release_hold.notify_one();
        }

        pub(super) async fn wait_backoff_entered(&self) {
            const HANG_GUARD: Duration = Duration::from_secs(5);
            // wall: guard
            timeout(HANG_GUARD, self.backoff_entered.notified())
                .await
                .expect("timed out waiting for join to enter backoff");
        }

        pub(super) fn connect_attempts(&self) -> usize {
            self.connect_attempts.load(Ordering::Acquire)
        }

        pub(super) fn probe_retry_opens(&self) -> usize {
            self.probe_retry_opens.load(Ordering::Acquire)
        }

        pub(super) fn drains(&self) -> Vec<DrainRecord> {
            self.drains.lock().expect("lock").clone()
        }
    }

    pub(super) fn enter_backoff() {
        if let Ok(obs) = OBSERVER.try_with(Arc::clone) {
            obs.backoff_entered.notify_one();
        }
    }

    pub(super) fn record_connect_attempt() {
        if let Ok(obs) = OBSERVER.try_with(Arc::clone) {
            obs.connect_attempts.fetch_add(1, Ordering::AcqRel);
        }
    }

    pub(super) fn record_probe_retry_open() {
        if let Ok(obs) = OBSERVER.try_with(Arc::clone) {
            obs.probe_retry_opens.fetch_add(1, Ordering::AcqRel);
        }
    }

    tokio::task_local! {
        pub(super) static OBSERVER: Arc<ProbeObserver>;
    }

    pub(super) struct DrainGuard {
        observer: Option<Arc<ProbeObserver>>,
        open_before: usize,
    }

    pub(super) fn start_drain(endpoint: &Endpoint) -> DrainGuard {
        let open_before = endpoint.open_connections();
        let observer = OBSERVER.try_with(Arc::clone).ok();
        if let Some(obs) = &observer {
            let should_hold = {
                let mut armed = obs.hold_armed.lock().expect("lock");
                std::mem::replace(&mut *armed, false)
            };
            if should_hold {
                let hold_addr = obs.hold_addr.expect("hold_addr set when arm_hold is used");
                // Synchronously inserts a connection into `endpoint` before `wait_idle` is polled,
                // so `open_connections() >= 1` immediately and `wait_idle` cannot resolve early.
                let connecting = endpoint.connect(hold_addr, SERVER_NAME).expect("hold connect");
                let entered = obs.hold_entered.clone();
                let release = obs.release_hold.clone();
                tokio::spawn(async move {
                    let conn = connecting.await.expect("hold handshake");
                    entered.notify_one();
                    release.notified().await;
                    close(&conn, CloseCode::Done);
                });
            }
        }
        DrainGuard { observer, open_before }
    }

    impl DrainGuard {
        pub(super) fn finish(self, endpoint: &Endpoint) {
            if let Some(obs) = self.observer {
                obs.drains
                    .lock()
                    .expect("lock")
                    .push(DrainRecord { open_before: self.open_before, open_after: endpoint.open_connections() });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::protocol::ChunkVersions;
    use mork_test_support::content::compiled;
    use mork_test_support::{Scratch, thread_live_bytes};

    use super::*;
    use crate::inbox::INBOX_BUFFERS;
    use crate::protocol::encode_shared_content_header;
    use crate::world::ChunkPos;
    use crate::world::store::ChunkState;

    /// A `SharedContent` frame of `payload`, as `fetch` reads it into its scratch.
    fn frame(payload: &[u8]) -> Vec<u8> {
        let mut frame = Vec::new();
        encode_shared_content_header(&mut frame, payload.len());
        frame.extend_from_slice(payload);
        frame
    }

    /// What a load of a fetched payload comes to: a decline, or none, or a failure.
    type Ended = Result<Option<Decline>, MorkFailure>;

    /// The fetch's payload and what it loaded as are freed on the thread that loads it, whether it
    /// is placed, refused, not a frame at all or cannot be placed: the thread's own live bytes fall
    /// by the scratch's room at least.
    #[test]
    fn a_fetched_payload_is_freed_whether_it_loads_or_not() {
        let content = SharedContent::load(&compiled("test")).expect("the test content pack loads");
        let announced = MorkContentIdentity::of(&content);
        let other = MorkContentIdentity { structural: !announced.structural, full: !announced.full };
        let (shared, folder, server) = (Shared::new(), Scratch::new("fetched-content"), Fingerprint([7; 32]));
        let cache = ContentCache::new(&folder.path().join("cache"), 4);
        // A cache whose folder is a file, where nothing can be placed.
        let blocked = folder.path().join("blocked");
        std::fs::write(&blocked, "").expect("the file is written");
        let unplaceable = ContentCache::new(&blocked, 4);
        let content_frame = frame(content.payload());
        let cases: [(&str, &ContentCache, Vec<u8>, MorkContentIdentity, Ended); 5] = [
            ("content that loads", &cache, content_frame.clone(), announced, Ok(None)),
            (
                "content that does not load",
                &cache,
                frame(b"not content"),
                announced,
                Ok(Some(Decline::ContentUnusable)),
            ),
            ("other content than announced", &cache, content_frame.clone(), other, Ok(Some(Decline::ContentMismatch))),
            ("no frame", &cache, b"x".to_vec(), announced, Err(MorkFailure::Protocol)),
            ("content that cannot be placed", &unplaceable, content_frame, announced, Err(MorkFailure::Cache)),
        ];
        for (what, cache, mut scratch, announced, ended) in cases {
            let (before, room) = (thread_live_bytes(), i64::try_from(scratch.capacity()).expect("a small payload"));
            let refused = load_fetched(&shared, cache, &mut scratch, announced, server);
            let fell = before - thread_live_bytes();
            let refused =
                refused.map(|refused| refused.map(|(decline, _)| decline)).map_err(|Failure(failure)| failure);
            assert_eq!(refused, ended, "{what}");
            assert_eq!(scratch.capacity(), 0, "{what}: the scratch keeps its room");
            assert!(fell >= room, "{what}: the thread's live bytes fell by {fell}, less than the scratch's {room}");
        }
        let mut notes = CacheNotes::default();
        assert!(cache.load(announced, Some(server), &mut notes).is_ok(), "the content that loads is placed");
    }

    /// A reader aborted while it runs goes on to its next await, sending what it holds on the way.
    /// The end of the session waits for it, so the answer it sends after the abort is in the channel
    /// the end empties, and its inbox buffer comes back.
    #[test]
    fn a_reader_aborted_while_it_runs_has_its_buffer_freed() {
        use std::future::Future;
        use std::sync::Barrier;
        use std::task::Poll;

        let shared: &'static Shared = Box::leak(Box::new(Shared::new()));
        let (running, release) = (Arc::new(Barrier::new(2)), Arc::new(Barrier::new(2)));
        let (to_session, events) = mpsc::channel(ANSWERS_AHEAD);
        let reader = {
            let (running, release) = (Arc::clone(&running), Arc::clone(&release));
            async move {
                let slot = to_session.reserve().await.expect("the session holds the channel");
                // Blocked here, the reader is mid-poll when it is aborted, past any await.
                running.wait();
                release.wait();
                let parcel = shared.inbox.put(&[1]);
                assert!(parcel.is_some(), "a buffer is free");
                let state = ChunkState { version: 1, hash: 0 };
                slot.send(Event::ChunkState { pos: ChunkPos::new(0, 0, 0), state, parcel });
                std::future::pending::<Result<(), Failure>>().await
            }
        };
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).build().expect("a runtime");
        runtime.block_on(async {
            let answers = Answers { task: Some(tokio::spawn(reader)), events };
            running.wait();
            let mut ending = std::pin::pin!(answers.end(shared));
            let first = std::future::poll_fn(|context| Poll::Ready(ending.as_mut().poll(context))).await;
            // Let go first, so that a failure leaves no reader blocked.
            release.wait();
            assert!(first.is_pending(), "the end waits for the aborted reader to end");
            ending.await;
        });
        let free = std::iter::from_fn(|| shared.inbox.put(&[0])).count();
        assert_eq!(free, INBOX_BUFFERS, "every buffer is free once the session has ended");
    }

    #[test]
    fn builds_datagram_decodes_cleanly_ignoring_unknown_seqs_and_refuses_malformed() {
        use std::future::Future;
        use std::task::{Context, Poll, Waker};

        use crate::build::Denied;
        use crate::protocol::BuildOutcome;

        let shared = Shared::new();
        let mut newest_actors = Parts::of(SLOTS);
        let run = |bytes: &[u8], parts: &mut Parts| {
            let mut fut = std::pin::pin!(on_datagram(&shared, bytes, parts));
            match fut.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(result) => result,
                Poll::Pending => panic!("Builds datagram handling never awaits"),
            }
        };

        let expected = [
            BuildOutcome::Landed { seq: 9999, version: 3, others: ChunkVersions::NONE },
            BuildOutcome::Denied { seq: 10000, reason: Denied::Taken },
            BuildOutcome::Dropped { first: 10001, last: 10005 },
        ];
        let valid = Message::Builds(expected.to_vec()).encode();
        assert!(run(&valid, &mut newest_actors).is_ok(), "valid Builds datagram emits one event per entry");
        let mut emitted = Vec::new();
        while let Some(event) = shared.poll_event() {
            match event {
                Event::BuildOutcome(outcome) => emitted.push(outcome),
                _ => panic!("expected only BuildOutcome events"),
            }
        }
        assert_eq!(emitted, expected);

        let mut malformed = valid;
        malformed[1] = 200; // past MAX_BUILD_OUTCOMES
        assert!(matches!(run(&malformed, &mut newest_actors), Err(Failure(MorkFailure::Protocol))));
        assert!(shared.poll_event().is_none(), "malformed count emits nothing");

        let mut zero_seq =
            Message::Builds(vec![BuildOutcome::Landed { seq: 1, version: 1, others: ChunkVersions::NONE }]).encode();
        zero_seq[2..6].fill(0);
        assert!(matches!(run(&zero_seq, &mut newest_actors), Err(Failure(MorkFailure::Protocol))));
        assert!(shared.poll_event().is_none(), "malformed entry emits nothing");
    }

    /// The actor slots of the servers the tests read.
    const SLOTS: u32 = 64;

    /// What a test hears of the actors datagrams `on_datagram` was given: each part's tick and index with the ids of
    /// its actors, and its departures' slots, in the order the events came.
    #[derive(Debug, PartialEq)]
    struct Heard {
        tick: u64,
        part: u8,
        actors: Vec<u16>,
        departures: Vec<u16>,
    }

    /// The client's reading of datagrams of actors, one at a time, and the parts it queued.
    struct Reading {
        shared: Shared,
        parts: Parts,
    }

    impl Reading {
        fn new() -> Self {
            Self { shared: Shared::new(), parts: Parts::of(SLOTS) }
        }

        fn read(&mut self, message: &Message) -> Result<(), Failure> {
            use std::future::Future;
            use std::task::{Context, Poll, Waker};

            let bytes = message.encode();
            let mut fut = std::pin::pin!(on_datagram(&self.shared, &bytes, &mut self.parts));
            match fut.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(result) => result,
                Poll::Pending => panic!("actors datagram handling never awaits"),
            }
        }

        /// The first part of `tick`, of the tick's `last` + 1 parts.
        fn part_zero(&mut self, tick: u64, last: u8, actors: &[u16], departures: &[u16]) -> Result<(), Failure> {
            let header = crate::protocol::ActorsHeader { tick, last_part: last, ..Default::default() };
            self.read(&Message::Actors { header, actors: wires(actors), departures: gone(tick, departures) })
        }

        /// A later part of `tick`.
        fn part(&mut self, tick: u64, index: u8, last: u8, actors: &[u16], departures: &[u16]) -> Result<(), Failure> {
            let part = crate::protocol::Part { index, last };
            self.read(&Message::ActorsPart { tick, part, actors: wires(actors), departures: gone(tick, departures) })
        }

        /// The parts queued since the last call.
        fn heard(&self) -> Vec<Heard> {
            let mut heard: Vec<Heard> = Vec::new();
            while let Some(event) = self.shared.poll_event() {
                match event {
                    Event::ActorsPart { tick, part, .. } => {
                        heard.push(Heard { tick, part: part.index, actors: Vec::new(), departures: Vec::new() });
                    }
                    Event::Actor(wire) => heard.last_mut().expect("after its part").actors.push(wire.id),
                    Event::Departure(departure) => {
                        heard.last_mut().expect("after its part").departures.push(departure.slot);
                    }
                    _ => panic!("only parts were sent"),
                }
            }
            heard
        }
    }

    fn wires(ids: &[u16]) -> Vec<crate::protocol::ActorWire> {
        ids.iter().map(|&id| crate::protocol::ActorWire { id, ..Default::default() }).collect()
    }

    fn gone(tick: u64, slots: &[u16]) -> Vec<crate::protocol::Departure> {
        slots.iter().map(|&slot| crate::protocol::Departure { slot, tick: tick - 1 }).collect()
    }

    fn heard(tick: u64, part: u8, actors: &[u16], departures: &[u16]) -> Heard {
        Heard { tick, part, actors: actors.to_vec(), departures: departures.to_vec() }
    }

    #[test]
    fn the_parts_of_a_tick_are_each_taken_in_whatever_order_they_come() {
        let mut reading = Reading::new();
        // The tick's second part, then its first, then the next tick's alone: no part waits for another.
        reading.part(10, 1, 1, &[5], &[7]).expect("part 1");
        reading.part_zero(10, 1, &[2, 3], &[]).expect("part 0");
        reading.part_zero(11, 0, &[2], &[]).expect("a tick of one part");
        assert_eq!(reading.heard(), [heard(10, 1, &[5], &[7]), heard(10, 0, &[2, 3], &[]), heard(11, 0, &[2], &[])]);
    }

    #[test]
    fn a_part_heard_twice_is_dropped_whole_and_one_of_an_older_tick_is_taken_once() {
        let mut reading = Reading::new();
        reading.part_zero(10, 1, &[2], &[]).expect("part 0");
        reading.part_zero(10, 1, &[2], &[]).expect("part 0 again");
        reading.part(10, 1, 1, &[5], &[]).expect("part 1");
        reading.part(10, 1, 1, &[5], &[]).expect("part 1 again");
        reading.part_zero(11, 0, &[], &[]).expect("the next tick");
        reading.part(10, 1, 1, &[6], &[]).expect("a part of the tick before, heard");
        reading.part_zero(9, 0, &[8], &[]).expect("a tick the client has not heard, reordered behind two");
        reading.part_zero(9, 0, &[8], &[]).expect("and again");
        assert_eq!(
            reading.heard(),
            [heard(10, 0, &[2], &[]), heard(10, 1, &[5], &[]), heard(11, 0, &[], &[]), heard(9, 0, &[8], &[])]
        );
    }

    #[test]
    fn a_part_of_a_tick_the_window_has_left_is_dropped_and_the_window_holds_the_longest_expiry() {
        let mut reading = Reading::new();
        let window = PART_TICKS as u64;
        reading.part_zero(1000, 0, &[2], &[]).expect("a word");
        reading.part_zero(1000 - window + 1, 0, &[3], &[]).expect("the oldest tick the window holds");
        reading.part_zero(1000 - window, 0, &[4], &[]).expect("one the window has left");
        assert_eq!(reading.heard(), [heard(1000, 0, &[2], &[]), heard(1000 - window + 1, 0, &[3], &[])]);
        // A tick that took the place of the one before it in the window is not the older one's.
        reading.part_zero(1000 + window, 0, &[5], &[]).expect("a tick a window on");
        reading.part_zero(1000, 0, &[6], &[]).expect("the tick it replaced");
        assert_eq!(reading.heard(), [heard(1000 + window, 0, &[5], &[])]);
    }

    #[test]
    fn a_part_naming_a_slot_past_the_announced_capacity_is_a_failure_of_the_protocol() {
        let mut reading = Reading::new();
        let last = u16::try_from(SLOTS - 1).expect("a slot");
        reading.part_zero(10, 0, &[last], &[]).expect("the last slot");
        assert!(matches!(reading.part_zero(11, 0, &[last + 1], &[]), Err(Failure(MorkFailure::Protocol))));
        assert!(matches!(reading.part_zero(12, 0, &[], &[last + 1]), Err(Failure(MorkFailure::Protocol))));
        assert_eq!(reading.heard(), [heard(10, 0, &[last], &[])], "a refused part emits nothing");
    }

    #[test]
    fn the_newest_tick_is_within_the_window_at_the_top_of_the_ticks_and_the_window_ends_where_it_says() {
        let (mut parts, part) = (Parts::of(SLOTS), Part { index: 0, last: 0 });
        let window = PART_TICKS as u64;
        assert!(parts.take(u64::MAX, part).expect("the newest tick"), "it is heard, not outside a window");
        assert!(parts.take(u64::MAX - window + 1, part).expect("the oldest the window holds"));
        assert!(!parts.take(u64::MAX - window, part).expect("one the window has left"), "dropped");
    }

    #[test]
    fn a_welcome_names_an_actor_of_the_announced_slots_or_is_not_one() {
        use crate::movement::{MOVEMENT_MODES, MorkModeAdmission};

        let welcome = |actor| Message::Welcome {
            tick_hz: 30,
            ramp_cap: 3,
            tick: 1,
            terrain_seed: 1,
            actor,
            input_lead_ticks: 8,
            stale_after_ticks: 8,
            expiry_ticks: 48,
            game_time_at_start_ms: 0,
            admissions: [MorkModeAdmission::Admitted; MOVEMENT_MODES],
        };
        let last = u16::try_from(SLOTS - 1).expect("a slot");
        assert!(matches!(
            connected(&welcome(last), SLOTS),
            Some(Event::Connected { actor, ramp_cap: 3, .. }) if actor == last
        ));
        assert!(connected(&welcome(last + 1), SLOTS).is_none(), "the first slot past the announced");
        assert!(connected(&welcome(0), 0).is_none(), "a server that announced no slots has no actor for the player");
        assert!(connected(&Message::Join, SLOTS).is_none(), "only a welcome opens a session");
    }

    #[test]
    fn a_part_that_never_comes_leaves_the_next_tick_heard_and_the_tick_never_whole() {
        let mut reading = Reading::new();
        reading.part_zero(10, 2, &[2], &[]).expect("part 0");
        assert!(!reading.parts.whole(10));
        reading.part(10, 2, 2, &[4], &[]).expect("part 2; part 1 is lost");
        assert!(!reading.parts.whole(10), "a tick lacking a part is not whole");
        reading.part_zero(11, 2, &[2], &[]).expect("the next tick");
        reading.part(11, 1, 2, &[3], &[]).expect("its part 1");
        reading.part(11, 2, 2, &[4], &[]).expect("its part 2");
        assert!(reading.parts.whole(11));
        assert!(!reading.parts.whole(10), "the earlier tick stays short");
        let ticks: Vec<_> = reading.heard().iter().map(|part| (part.tick, part.part)).collect();
        assert_eq!(ticks, [(10, 0), (10, 2), (11, 0), (11, 1), (11, 2)]);
    }

    #[test]
    fn ticks_of_no_actors_at_the_floor_are_heard_like_any_other() {
        let mut reading = Reading::new();
        let floor = 15;
        reading.part_zero(100, 0, &[2], &[]).expect("a word");
        for tick in 101..=100 + floor {
            reading.part_zero(tick, 0, &[], &[]).expect("a silent tick");
            assert!(reading.parts.whole(tick));
        }
        let ticks: Vec<_> = reading.heard().iter().map(|part| (part.tick, part.actors.len())).collect();
        assert_eq!(ticks.len(), 16);
        assert_eq!((ticks[0], ticks[1], ticks[15]), ((100, 1), (101, 0), (115, 0)));
    }

    #[test]
    fn a_part_that_disagrees_with_its_tick_on_the_last_is_a_failure_of_the_protocol() {
        let mut reading = Reading::new();
        reading.part_zero(10, 1, &[], &[]).expect("part 0 of two");
        assert!(matches!(reading.part(10, 1, 2, &[], &[]), Err(Failure(MorkFailure::Protocol))));
        assert!(matches!(reading.part(10, 3, 3, &[], &[]), Err(Failure(MorkFailure::Protocol))));
    }

    pub(super) fn test_server_config() -> crate::content::ServerConfig {
        use crate::content::Local;
        crate::content::ServerContent::load(&compiled("test")).expect("test server config loads").config()
    }

    pub(super) fn test_announcement(shared_content: &SharedContent) -> MorkAnnouncement {
        MorkAnnouncement { content: MorkContentIdentity::of(shared_content), ..MorkAnnouncement::of_this_core() }
            .with_actors(SLOTS)
    }

    pub(super) fn test_link(folder: &Scratch, shared_content: &SharedContent) -> Link {
        let cache = ContentCache::new(&folder.path().join("cache"), 4);
        let mut notes = CacheNotes::default();
        cache.place(ContentOrigin::Install, shared_content, &mut notes).expect("install content placed");
        Link {
            counters: Arc::default(),
            conditions: None,
            player: Arc::new(Credential::generate()),
            pins: Arc::new(Pins::at(folder.path().join("pins"))),
            vouched: None,
            cache,
        }
    }

    pub(super) async fn next_event(shared: &Shared) -> Event {
        const HANG_GUARD: Duration = Duration::from_secs(5);
        // wall: guard
        timeout(HANG_GUARD, async {
            loop {
                if let Some(event) = shared.poll_event() {
                    return event;
                }
                tokio::time::sleep(Duration::from_millis(1)).await; // wall: pace
            }
        })
        .await
        .expect("timed out waiting for client event")
    }

    /// A failure that only the player may see, as the cache's is with the file it names, leaves
    /// nothing in the text of what the server was told, as nothing was told.
    #[test]
    fn a_failure_only_the_player_sees_leaves_nothing_in_the_told_detail() {
        let content = SharedContent::load(&compiled("test")).expect("the test content pack loads");
        let announced = MorkContentIdentity::of(&content);
        let (shared, folder) = (Shared::new(), Scratch::new("told-nothing"));
        // A cache whose folder is a file, where nothing can be placed.
        let blocked = folder.path().join("blocked");
        std::fs::write(&blocked, "").expect("the file is written");
        let cache = ContentCache::new(&blocked, 4);
        let mut scratch = frame(content.payload());
        let failed = load_fetched(&shared, &cache, &mut scratch, announced, Fingerprint([7; 32]));
        assert!(matches!(failed, Err(Failure(MorkFailure::Cache))), "nothing can be placed");
        let logged = shared.decline_detail();
        let name = folder.path().file_name().expect("a name").to_string_lossy().into_owned();
        assert!(logged.text().contains(&name), "the player is told which folder: {}", logged.text());
        assert_eq!(shared.told_detail(), MorkDeclineDetail::NONE);
    }

    /// Serves a session up to the client's decline of its join, and returns the detail it was sent.
    async fn hear_decline(
        listener: &super::super::server::Listener,
        announcement: &MorkAnnouncement,
    ) -> MorkDeclineDetail {
        let mut session = listener.accept().await.expect("accept").establish().await.expect("establish");
        session.receive_hello().await.expect("hello");
        session.announce(announcement).await.expect("ann");
        let Ok(Message::Declined { reason, detail }) = session.next_message().await else {
            panic!("the client declines the join")
        };
        session.end(super::super::server::SessionEnd::Declined(reason));
        detail
    }

    /// Joins the server at `address` and declines at its content stage, with a text to log and another to send.
    async fn decline_the_join(shared: &Shared, address: SocketAddr) -> DeclineDetails {
        let details = DeclineDetails {
            logged: MorkDeclineDetail::of(format_args!("past the 313373 bytes this computer leaves")),
            told: MorkDeclineDetail::of(format_args!("past what this client's memory leaves")),
        };
        assert!(shared.send_command(Command::Connect { address }));
        assert!(matches!(next_event(shared).await, Event::AwaitingContent));
        shared.record_details(&details);
        assert!(shared.send_command(Command::DeclineJoin(Decline::ContentUnusable)));
        assert!(matches!(next_event(shared).await, Event::Declined(Decline::ContentUnusable)));
        details
    }

    /// After a client leave (`Bye`) or a server decline (`Declined`), the client does not report
    /// `Closed` or `Declined` until the server closes the connection (after freeing its place).
    /// What the client then holds as told to the server is nothing for the server's decline, and for
    /// its own the text on the wire, never the one it logs.
    #[test]
    fn client_waits_for_server_close_after_leave_and_decline() {
        use std::sync::atomic::{AtomicBool, Ordering};

        use tokio::sync::Notify;

        use super::super::server::{Listener, SessionEnd, Welcome};
        use crate::movement::{MOVEMENT_MODES, MorkModeAdmission};

        let shared_content = SharedContent::load(&compiled("test")).expect("test shared content");
        let announcement = test_announcement(&shared_content);
        let config = test_server_config();
        let server_key = Credential::generate();
        let folder = Scratch::new("delayed-close");
        let link = test_link(&folder, &shared_content);
        let shared: &'static Shared = Box::leak(Box::new(Shared::new()));

        let runtime =
            tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");

        runtime.block_on(async {
            let listener = Listener::bind(([127, 0, 0, 1], 0).into(), &server_key, None, &config).expect("bind");
            let addr = listener.local_addr();
            // Pin the server key up front so both joins go straight to Hello.
            link.pins.pin(addr, server_key.fingerprint()).expect("pin");

            let bye_seen = Arc::new(Notify::new());
            let allow_leave_close = Arc::new(Notify::new());
            let leave_freed = Arc::new(AtomicBool::new(false));

            let decline_sent = Arc::new(Notify::new());
            let allow_decline_close = Arc::new(Notify::new());
            let decline_freed = Arc::new(AtomicBool::new(false));

            let server_task = {
                let (bye_seen, allow_leave_close, leave_freed) =
                    (bye_seen.clone(), allow_leave_close.clone(), leave_freed.clone());
                let (decline_sent, allow_decline_close, decline_freed) =
                    (decline_sent.clone(), allow_decline_close.clone(), decline_freed.clone());
                tokio::spawn(async move {
                    // Session 1: accept, welcome, wait for Bye, delay close until allowed.
                    let mut s1 = listener.accept().await.expect("s1").establish().await.expect("s1 est");
                    s1.receive_hello().await.expect("s1 hello");
                    s1.announce(&announcement).await.expect("s1 ann");
                    assert!(matches!(s1.next_message().await, Ok(Message::Join)));
                    s1.welcome(Welcome {
                        tick_hz: 30,
                        ramp_cap: 0,
                        tick: 1,
                        terrain_seed: 1,
                        actor: 0,
                        input_lead_ticks: 8,
                        stale_after_ticks: 8,
                        expiry_ticks: 48,
                        game_time_at_start_ms: 0,
                        admissions: [MorkModeAdmission::Admitted; MOVEMENT_MODES],
                    })
                    .await
                    .expect("s1 welcome");
                    assert!(matches!(s1.next_message().await, Ok(Message::Bye)));
                    bye_seen.notify_one();
                    allow_leave_close.notified().await;
                    leave_freed.store(true, Ordering::Release);
                    s1.end(SessionEnd::Clean);

                    // Session 2: accept, send Declined, delay close until allowed.
                    let mut s2 = listener.accept().await.expect("s2").establish().await.expect("s2 est");
                    s2.receive_hello().await.expect("s2 hello");
                    s2.announce(&announcement).await.expect("s2 ann");
                    assert!(matches!(s2.next_message().await, Ok(Message::Join)));
                    let detail = MorkDeclineDetail::of(format_args!("full"));
                    s2.decline(Decline::ServerFull, detail, None).await;
                    decline_sent.notify_one();
                    allow_decline_close.notified().await;
                    decline_freed.store(true, Ordering::Release);
                    s2.end(SessionEnd::Declined(Decline::ServerFull));

                    let sent = hear_decline(&listener, &announcement).await;
                    listener.close().await;
                    sent
                })
            };

            let driver = tokio::spawn(drive(shared, link));

            // Case 1: Leave
            assert!(shared.send_command(Command::Connect { address: addr }));
            assert!(matches!(next_event(shared).await, Event::AwaitingContent));
            assert!(shared.send_command(Command::Join));
            assert!(matches!(next_event(shared).await, Event::Connected { .. }));
            assert!(shared.send_command(Command::Disconnect));
            bye_seen.notified().await;
            // Give the client transport a chance to receive Quinn's ACK for Bye before we allow close.
            tokio::time::sleep(Duration::from_millis(50)).await; // wall: pace
            assert!(shared.poll_event().is_none(), "client reported Closed before the server closed the connection");
            allow_leave_close.notify_one();
            assert!(matches!(next_event(shared).await, Event::Closed));
            assert!(leave_freed.load(Ordering::Acquire), "server had freed its place before client saw Closed");

            // Case 2: Server decline
            assert!(shared.send_command(Command::Connect { address: addr }));
            assert!(matches!(next_event(shared).await, Event::AwaitingContent));
            assert!(shared.send_command(Command::Join));
            decline_sent.notified().await;
            tokio::time::sleep(Duration::from_millis(50)).await; // wall: pace
            assert!(shared.poll_event().is_none(), "client reported Declined before the server closed the connection");
            allow_decline_close.notify_one();
            assert!(matches!(next_event(shared).await, Event::Declined(Decline::ServerFull)));
            assert!(decline_freed.load(Ordering::Acquire), "server had freed its place before client saw Declined");
            assert_eq!(shared.told_detail(), MorkDeclineDetail::NONE, "nothing was for the server");

            // Case 3: Client decline
            let details = decline_the_join(shared, addr).await;
            let sent = server_task.await.expect("server task");
            assert_eq!(sent, details.told, "the server is sent the told text");
            assert_eq!(shared.told_detail(), sent, "what is held as told is the text on the wire");
            assert_eq!(shared.decline_detail(), details.logged);

            driver.abort();
        });
    }

    /// After trusting a server, `join` awaits the probe's close before connecting and retries
    /// `CONNECTION_REFUSED` with backoff while a probe's server place is still being freed.
    #[test]
    fn reconnecting_after_trust_does_not_hold_two_places_and_retries_refusal() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        use super::super::server::Listener;

        let shared_content = SharedContent::load(&compiled("test")).expect("test shared content");
        let announcement = test_announcement(&shared_content);
        let config = test_server_config();
        let server_key = Credential::generate();
        let folder = Scratch::new("concurrent-probe");
        let link = test_link(&folder, &shared_content);
        let shared: &'static Shared = Box::leak(Box::new(Shared::new()));

        let runtime =
            tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");

        runtime.block_on(async {
            let listener = Listener::bind(([127, 0, 0, 1], 0).into(), &server_key, None, &config).expect("bind");
            let addr = listener.local_addr();
            let accepts = Arc::new(AtomicUsize::new(0));
            let refusals = Arc::new(AtomicUsize::new(0));
            let server_task = spawn_probe_holding_server(listener, announcement, accepts, refusals.clone());
            let driver = tokio::spawn(drive(shared, link));

            assert!(shared.send_command(Command::Connect { address: addr }));
            assert!(matches!(next_event(shared).await, Event::Trust(Verdict::Asked)));
            assert!(shared.send_command(Command::Trust(true)));
            let event = next_event(shared).await;
            match event {
                Event::AwaitingContent => {}
                Event::Declined(reason) => {
                    panic!("expected AwaitingContent after trust retry, got Declined({reason:?})")
                }
                Event::Failed(failure) => panic!("expected AwaitingContent after trust retry, got Failed({failure:?})"),
                _ => panic!("expected AwaitingContent after trust retry, got unexpected event"),
            }
            assert!(refusals.load(Ordering::Acquire) >= 2, "reconnect retried CONNECTION_REFUSED");
            assert!(shared.send_command(Command::Join));
            assert!(matches!(next_event(shared).await, Event::Connected { .. }));
            assert!(shared.send_command(Command::Disconnect));
            assert!(matches!(next_event(shared).await, Event::Closed));

            driver.abort();
            server_task.abort();
        });
    }

    /// A key the launcher vouches for is trusted at an address no pin names, unasked and unpinned;
    /// a pin judges before the vouch, so another key pinned there still refuses it.
    #[test]
    fn a_vouched_key_joins_unasked_and_unpinned_unless_another_is_pinned() {
        use super::super::server::{Listener, SessionEnd};

        let shared_content = SharedContent::load(&compiled("test")).expect("test shared content");
        let announcement = test_announcement(&shared_content);
        let config = test_server_config();
        let server_key = Credential::generate();
        let folder = Scratch::new("vouched-key");
        let link = Link { vouched: Some(server_key.fingerprint()), ..test_link(&folder, &shared_content) };
        let pins = link.pins.clone();
        let shared: &'static Shared = Box::leak(Box::new(Shared::new()));

        let runtime =
            tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");

        runtime.block_on(async {
            let listener = Listener::bind(([127, 0, 0, 1], 0).into(), &server_key, None, &config).expect("bind");
            let addr = listener.local_addr();
            let server_task = tokio::spawn(async move {
                while let Some(pending) = listener.accept().await {
                    tokio::spawn(async move {
                        // A probe the client leaves at once ends here.
                        let Ok(mut session) = pending.establish().await else { return };
                        session.receive_hello().await.expect("hello");
                        session.announce(&announcement).await.expect("ann");
                        assert!(matches!(session.next_message().await, Ok(Message::Bye)), "the client leaves");
                        session.end(SessionEnd::Clean);
                    });
                }
            });
            let driver = tokio::spawn(drive(shared, link));

            assert!(shared.send_command(Command::Connect { address: addr }));
            assert!(matches!(next_event(shared).await, Event::AwaitingContent), "the vouched key is not asked about");
            assert!(shared.send_command(Command::Disconnect));
            assert!(matches!(next_event(shared).await, Event::Closed));
            assert_eq!(pins.judge(addr, server_key.fingerprint()).expect("pins"), Judgement::Unknown, "nothing pinned");

            let pinned = Credential::generate().fingerprint();
            pins.pin(addr, pinned).expect("pin other key");
            assert!(shared.send_command(Command::Connect { address: addr }));
            assert!(matches!(next_event(shared).await, Event::Trust(Verdict::Changed)), "a pin judges first");
            assert_eq!(shared.offered(), Offer { offered: server_key.fingerprint(), pinned: Some(pinned) });

            assert!(shared.send_command(Command::Forget(addr)));
            assert!(matches!(next_event(shared).await, Event::Forgotten));
            assert!(shared.send_command(Command::Connect { address: addr }));
            assert!(matches!(next_event(shared).await, Event::AwaitingContent), "forgetting a pin keeps the vouch");
            assert!(shared.send_command(Command::Disconnect));
            assert!(matches!(next_event(shared).await, Event::Closed));
            assert_eq!(pins.judge(addr, server_key.fingerprint()).expect("pins"), Judgement::Unknown, "nothing pinned");

            driver.abort();
            server_task.abort();
        });
    }

    #[derive(Clone, Copy)]
    enum ProbeExit {
        Changed,
        Refused,
        GivenUp,
    }

    fn spawn_hold_listener(
        server_key: &Credential,
        config: &crate::content::ServerConfig,
    ) -> (SocketAddr, JoinHandle<()>) {
        use super::super::server::Listener;

        let listener = Listener::bind(([127, 0, 0, 1], 0).into(), server_key, None, config).expect("hold bind");
        let addr = listener.local_addr();
        let task = tokio::spawn(async move {
            while let Some(pending) = listener.accept().await {
                tokio::spawn(async move {
                    let _ = pending.establish().await;
                });
            }
        });
        (addr, task)
    }

    /// Spawns a one-place test server that holds the first probe's place until two reconnect
    /// attempts have been refused, counting accepted connections and refusals.
    fn spawn_probe_holding_server(
        listener: super::super::server::Listener,
        announcement: MorkAnnouncement,
        accepts: Arc<std::sync::atomic::AtomicUsize>,
        refusals: Arc<std::sync::atomic::AtomicUsize>,
    ) -> JoinHandle<()> {
        use std::sync::atomic::{AtomicBool, Ordering};

        use tokio::sync::{Notify, Semaphore};

        use super::super::server::{SessionEnd, Welcome};
        use crate::movement::{MOVEMENT_MODES, MorkModeAdmission};

        let places = Arc::new(Semaphore::new(1));
        let release_probe = Arc::new(Notify::new());
        let held_first_probe = Arc::new(AtomicBool::new(false));
        tokio::spawn(async move {
            loop {
                let Some(pending) = listener.accept().await else { break };
                accepts.fetch_add(1, Ordering::AcqRel);
                let Ok(permit) = places.clone().try_acquire_owned() else {
                    pending.refuse();
                    if refusals.fetch_add(1, Ordering::AcqRel) + 1 >= 2 {
                        release_probe.notify_one();
                    }
                    continue;
                };
                let (release_probe, held_first_probe) = (release_probe.clone(), held_first_probe.clone());
                tokio::spawn(async move {
                    let Ok(mut session) = pending.establish().await else {
                        if !held_first_probe.swap(true, Ordering::AcqRel) {
                            // Hold the first probe's place until two reconnect attempts
                            // have been refused so a single retry cannot mask the race.
                            release_probe.notified().await;
                        }
                        drop(permit);
                        return;
                    };
                    session.receive_hello().await.expect("hello");
                    session.announce(&announcement).await.expect("ann");
                    assert!(matches!(session.next_message().await, Ok(Message::Join)));
                    session
                        .welcome(Welcome {
                            tick_hz: 30,
                            ramp_cap: 0,
                            tick: 1,
                            terrain_seed: 1,
                            actor: 0,
                            input_lead_ticks: 8,
                            stale_after_ticks: 8,
                            expiry_ticks: 48,
                            game_time_at_start_ms: 0,
                            admissions: [MorkModeAdmission::Admitted; MOVEMENT_MODES],
                        })
                        .await
                        .expect("welcome");
                    assert!(matches!(session.next_message().await, Ok(Message::Bye)));
                    drop(permit);
                    session.end(SessionEnd::Clean);
                });
            }
        })
    }

    /// Pins one trust-probe exit: the client waits for the probe's endpoint to go idle before
    /// emitting its exit event (verified deterministically by holding a connection open on the
    /// probe endpoint during `drain_probe`), and the reconnect that follows (across `Forget` for a
    /// changed key) retries `CONNECTION_REFUSED` while the probe's server place is still held.
    fn assert_probe_exit_drains_and_retries_refusal(exit: ProbeExit) {
        use std::sync::atomic::{AtomicUsize, Ordering};

        use super::super::server::Listener;

        let shared_content = SharedContent::load(&compiled("test")).expect("test shared content");
        let announcement = test_announcement(&shared_content);
        let config = test_server_config();
        let server_key = Credential::generate();
        let folder = Scratch::new("probe-exit-drain");
        let link = test_link(&folder, &shared_content);
        let shared: &'static Shared = Box::leak(Box::new(Shared::new()));

        let runtime =
            tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");

        runtime.block_on(async {
            let listener = Listener::bind(([127, 0, 0, 1], 0).into(), &server_key, None, &config).expect("bind");
            let addr = listener.local_addr();
            if matches!(exit, ProbeExit::Changed) {
                link.pins.pin(addr, Credential::generate().fingerprint()).expect("pin other key");
            }

            let (hold_addr, hold_task) = spawn_hold_listener(&server_key, &config);
            let observer = probe_hook::ProbeObserver::new(Some(hold_addr));
            observer.arm_hold();

            let accepts = Arc::new(AtomicUsize::new(0));
            let refusals = Arc::new(AtomicUsize::new(0));
            let server_task = spawn_probe_holding_server(listener, announcement, accepts, refusals.clone());
            let driver = tokio::spawn(probe_hook::OBSERVER.scope(observer.clone(), drive(shared, link)));

            assert!(shared.send_command(Command::Connect { address: addr }));
            match exit {
                ProbeExit::Changed => {
                    observer.wait_hold_entered().await;
                    assert!(
                        observer.drains().is_empty() && shared.poll_event().is_none(),
                        "client reported Changed before its probe endpoint went idle"
                    );
                    observer.release_hold();
                    assert!(matches!(next_event(shared).await, Event::Trust(Verdict::Changed)));
                    assert!(shared.send_command(Command::Forget(addr)));
                    assert!(matches!(next_event(shared).await, Event::Forgotten));
                }
                ProbeExit::Refused => {
                    assert!(matches!(next_event(shared).await, Event::Trust(Verdict::Asked)));
                    assert!(shared.send_command(Command::Trust(false)));
                    observer.wait_hold_entered().await;
                    assert!(
                        observer.drains().is_empty() && shared.poll_event().is_none(),
                        "client reported Refused before its probe endpoint went idle"
                    );
                    observer.release_hold();
                    assert!(matches!(next_event(shared).await, Event::Trust(Verdict::Refused)));
                }
                ProbeExit::GivenUp => {
                    assert!(matches!(next_event(shared).await, Event::Trust(Verdict::Asked)));
                    assert!(shared.send_command(Command::Disconnect));
                    observer.wait_hold_entered().await;
                    assert!(
                        observer.drains().is_empty() && shared.poll_event().is_none(),
                        "client reported Closed before its probe endpoint went idle"
                    );
                    observer.release_hold();
                    assert!(matches!(next_event(shared).await, Event::Closed));
                }
            }

            let drains = observer.drains();
            assert_eq!(drains.len(), 1, "first probe drained once");
            assert_eq!(drains[0].open_after, 0, "first probe endpoint had no open connections after drain");

            assert!(shared.send_command(Command::Connect { address: addr }));
            match next_event(shared).await {
                Event::Trust(Verdict::Asked) => {}
                Event::Declined(reason) => {
                    panic!("expected Verdict::Asked after probe retry, got Declined({reason:?})")
                }
                Event::Failed(failure) => {
                    panic!("expected Verdict::Asked after probe retry, got Failed({failure:?})")
                }
                _ => panic!("expected Verdict::Asked after probe retry, got unexpected event"),
            }
            assert!(refusals.load(Ordering::Acquire) >= 2, "reconnect retried CONNECTION_REFUSED");

            assert!(shared.send_command(Command::Trust(true)));
            assert!(matches!(next_event(shared).await, Event::AwaitingContent));
            assert!(shared.send_command(Command::Join));
            assert!(matches!(next_event(shared).await, Event::Connected { .. }));
            assert!(shared.send_command(Command::Disconnect));
            assert!(matches!(next_event(shared).await, Event::Closed));

            let drains = observer.drains();
            assert_eq!(drains.len(), 2, "re-probe also drained once");
            assert!(
                drains[1].open_before <= 1,
                "re-probe endpoint must not carry refused handshakes' close timers (saw {} open)",
                drains[1].open_before
            );
            assert_eq!(drains[1].open_after, 0, "re-probe endpoint had no open connections after drain");

            driver.abort();
            server_task.abort();
            hold_task.abort();
        });
    }

    #[test]
    fn changed_key_probe_drains_and_carries_refusal_retry_across_forget() {
        assert_probe_exit_drains_and_retries_refusal(ProbeExit::Changed);
    }

    #[test]
    fn refused_unknown_key_probe_drains_and_carries_refusal_retry() {
        assert_probe_exit_drains_and_retries_refusal(ProbeExit::Refused);
    }

    #[test]
    fn given_up_unknown_key_probe_drains_and_carries_refusal_retry() {
        assert_probe_exit_drains_and_retries_refusal(ProbeExit::GivenUp);
    }

    /// A re-probe after retried `CONNECTION_REFUSED` attempts drains only its own endpoint, never
    /// inheriting the refused handshakes' ~3 s initial close timers (L-VW2O3TL4FQFTGS4G).
    #[test]
    fn reprobe_after_refusal_retries_drains_own_endpoint_only() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        use super::super::server::Listener;

        let shared_content = SharedContent::load(&compiled("test")).expect("test shared content");
        let announcement = test_announcement(&shared_content);
        let config = test_server_config();
        let server_key = Credential::generate();
        let folder = Scratch::new("reprobe-own-endpoint");
        let link = test_link(&folder, &shared_content);
        let shared: &'static Shared = Box::leak(Box::new(Shared::new()));

        let runtime =
            tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");

        runtime.block_on(async {
            let listener = Listener::bind(([127, 0, 0, 1], 0).into(), &server_key, None, &config).expect("bind");
            let addr = listener.local_addr();
            let observer = probe_hook::ProbeObserver::new(None);

            let accepts = Arc::new(AtomicUsize::new(0));
            let refusals = Arc::new(AtomicUsize::new(0));
            let server_task = spawn_probe_holding_server(listener, announcement, accepts, refusals.clone());
            let driver = tokio::spawn(probe_hook::OBSERVER.scope(observer.clone(), drive(shared, link)));

            // First probe is refused by the player, opening the refusal retry window.
            assert!(shared.send_command(Command::Connect { address: addr }));
            assert!(matches!(next_event(shared).await, Event::Trust(Verdict::Asked)));
            assert!(shared.send_command(Command::Trust(false)));
            assert!(matches!(next_event(shared).await, Event::Trust(Verdict::Refused)));

            // Re-probe retries >= 2 CONNECTION_REFUSED attempts, then exits immediately on refusal.
            assert!(shared.send_command(Command::Connect { address: addr }));
            assert!(matches!(next_event(shared).await, Event::Trust(Verdict::Asked)));
            assert!(refusals.load(Ordering::Acquire) >= 2, "re-probe retried CONNECTION_REFUSED");
            assert!(shared.send_command(Command::Trust(false)));
            assert!(matches!(next_event(shared).await, Event::Trust(Verdict::Refused)));

            let drains = observer.drains();
            assert_eq!(drains.len(), 2);
            assert!(
                drains[1].open_before <= 1,
                "re-probe endpoint carried {} open connections into drain_probe (refused handshakes leaked)",
                drains[1].open_before
            );
            assert_eq!(drains[1].open_after, 0);

            driver.abort();
            server_task.abort();
        });
    }

    /// `Command::Disconnect` arriving while `drain_probe` awaits after `Command::Trust(true)` ends
    /// cleanly without sending an undrained `Initial` and preserves `probe_retry` for the next
    /// `Connect` to the same address.
    #[test]
    fn disconnect_during_trust_drain_preserves_probe_retry_and_sends_no_initial() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        use super::super::server::Listener;

        let shared_content = SharedContent::load(&compiled("test")).expect("test shared content");
        let announcement = test_announcement(&shared_content);
        let config = test_server_config();
        let server_key = Credential::generate();
        let folder = Scratch::new("disconnect-during-drain");
        let link = test_link(&folder, &shared_content);
        let shared: &'static Shared = Box::leak(Box::new(Shared::new()));

        let runtime =
            tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");

        runtime.block_on(async {
            let listener = Listener::bind(([127, 0, 0, 1], 0).into(), &server_key, None, &config).expect("bind");
            let addr = listener.local_addr();
            let (hold_addr, hold_task) = spawn_hold_listener(&server_key, &config);
            let observer = probe_hook::ProbeObserver::new(Some(hold_addr));
            observer.arm_hold();

            let accepts = Arc::new(AtomicUsize::new(0));
            let refusals = Arc::new(AtomicUsize::new(0));
            let server_task = spawn_probe_holding_server(listener, announcement, accepts.clone(), refusals.clone());
            let driver = tokio::spawn(probe_hook::OBSERVER.scope(observer.clone(), drive(shared, link)));

            assert!(shared.send_command(Command::Connect { address: addr }));
            assert!(matches!(next_event(shared).await, Event::Trust(Verdict::Asked)));
            assert!(shared.send_command(Command::Trust(true)));

            // Queue Disconnect while drain_probe is blocked awaiting wait_idle.
            observer.wait_hold_entered().await;
            assert!(shared.send_command(Command::Disconnect));
            assert!(shared.poll_event().is_none(), "client emitted event before drain_probe finished");
            observer.release_hold();

            assert!(matches!(next_event(shared).await, Event::Closed));
            assert_eq!(accepts.load(Ordering::Acquire), 1, "Disconnect during drain must not send a new Initial");
            assert_eq!(refusals.load(Ordering::Acquire), 0, "no reconnect attempt was made before Closed");

            // The key was pinned and probe_retry was preserved, so the next Connect retries
            // CONNECTION_REFUSED while the first probe's place is still held.
            assert!(shared.send_command(Command::Connect { address: addr }));
            match next_event(shared).await {
                Event::AwaitingContent => {}
                Event::Declined(reason) => {
                    panic!("expected AwaitingContent after preserved probe_retry, got Declined({reason:?})")
                }
                Event::Failed(failure) => {
                    panic!("expected AwaitingContent after preserved probe_retry, got Failed({failure:?})")
                }
                _ => panic!("expected AwaitingContent after preserved probe_retry, got unexpected event"),
            }
            assert!(refusals.load(Ordering::Acquire) >= 2, "reconnect retried CONNECTION_REFUSED");
            assert!(shared.send_command(Command::Join));
            assert!(matches!(next_event(shared).await, Event::Connected { .. }));
            assert!(shared.send_command(Command::Disconnect));
            assert!(matches!(next_event(shared).await, Event::Closed));

            driver.abort();
            server_task.abort();
            hold_task.abort();
        });
    }

    async fn wait_notified(notify: &tokio::sync::Notify, what: &str) {
        const HANG_GUARD: Duration = Duration::from_secs(5);
        // wall: guard
        timeout(HANG_GUARD, notify.notified()).await.unwrap_or_else(|_| panic!("timed out waiting for {what}"));
    }

    pub(super) fn test_welcome() -> super::super::server::Welcome {
        use crate::movement::{MOVEMENT_MODES, MorkModeAdmission};
        super::super::server::Welcome {
            tick_hz: 30,
            ramp_cap: 0,
            tick: 1,
            terrain_seed: 1,
            actor: 0,
            input_lead_ticks: 8,
            stale_after_ticks: 8,
            expiry_ticks: 48,
            game_time_at_start_ms: 0,
            admissions: [MorkModeAdmission::Admitted; MOVEMENT_MODES],
        }
    }

    fn spawn_backoff_cancel_server(
        listener: super::super::server::Listener,
        announcement: MorkAnnouncement,
        accepts: Arc<std::sync::atomic::AtomicUsize>,
        allow_release: Arc<std::sync::atomic::AtomicBool>,
        reconnect_refusals: Arc<std::sync::atomic::AtomicUsize>,
    ) -> JoinHandle<()> {
        use std::sync::atomic::{AtomicBool, Ordering};

        use tokio::sync::{Notify, Semaphore};

        use super::super::server::SessionEnd;

        let places = Arc::new(Semaphore::new(1));
        let release_probe = Arc::new(Notify::new());
        let held_first_probe = Arc::new(AtomicBool::new(false));
        tokio::spawn(async move {
            loop {
                let Some(pending) = listener.accept().await else { break };
                accepts.fetch_add(1, Ordering::AcqRel);
                let Ok(permit) = places.clone().try_acquire_owned() else {
                    pending.refuse();
                    if allow_release.load(Ordering::Acquire)
                        && reconnect_refusals.fetch_add(1, Ordering::AcqRel) + 1 >= 2
                    {
                        release_probe.notify_one();
                    }
                    continue;
                };
                let (release_probe, held_first_probe) = (release_probe.clone(), held_first_probe.clone());
                tokio::spawn(async move {
                    let Ok(mut session) = pending.establish().await else {
                        if !held_first_probe.swap(true, Ordering::AcqRel) {
                            release_probe.notified().await;
                        }
                        drop(permit);
                        return;
                    };
                    session.receive_hello().await.expect("hello");
                    session.announce(&announcement).await.expect("ann");
                    assert!(matches!(session.next_message().await, Ok(Message::Join)));
                    session.welcome(test_welcome()).await.expect("welcome");
                    assert!(matches!(session.next_message().await, Ok(Message::Bye)));
                    drop(permit);
                    session.end(SessionEnd::Clean);
                });
            }
        })
    }

    /// `Command::Disconnect` arriving during post-probe `CONNECTION_REFUSED` backoff cancels
    /// without starting another attempt (no extra `accept()`) and preserves an unexpired
    /// `probe_retry` for the next `Connect` to the same address.
    #[test]
    fn disconnect_during_join_backoff_preserves_probe_retry() {
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

        use super::super::server::Listener;

        let shared_content = SharedContent::load(&compiled("test")).expect("test shared content");
        let announcement = test_announcement(&shared_content);
        let config = test_server_config();
        let server_key = Credential::generate();
        let folder = Scratch::new("disconnect-during-join-backoff");
        let link = test_link(&folder, &shared_content);
        let shared: &'static Shared = Box::leak(Box::new(Shared::new()));

        let runtime =
            tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");

        runtime.block_on(async {
            let listener = Listener::bind(([127, 0, 0, 1], 0).into(), &server_key, None, &config).expect("bind");
            let addr = listener.local_addr();
            let observer = probe_hook::ProbeObserver::new(None);
            let accepts = Arc::new(AtomicUsize::new(0));
            let allow_release = Arc::new(AtomicBool::new(false));
            let reconnect_refusals = Arc::new(AtomicUsize::new(0));
            let server_task = spawn_backoff_cancel_server(
                listener,
                announcement,
                accepts.clone(),
                allow_release.clone(),
                reconnect_refusals.clone(),
            );
            let driver = tokio::spawn(probe_hook::OBSERVER.scope(observer.clone(), drive(shared, link)));

            // Probe and trust so `join()` enters post-probe `CONNECTION_REFUSED` backoff.
            assert!(shared.send_command(Command::Connect { address: addr }));
            assert!(matches!(next_event(shared).await, Event::Trust(Verdict::Asked)));
            assert!(shared.send_command(Command::Trust(true)));

            // Synchronize on entering the backoff sleep before sending `Disconnect`.
            observer.wait_backoff_entered().await;
            assert!(shared.send_command(Command::Disconnect));
            assert!(matches!(next_event(shared).await, Event::Closed));
            assert_eq!(
                observer.connect_attempts(),
                2,
                "Disconnect during backoff must not start another connect attempt"
            );
            assert_eq!(accepts.load(Ordering::Acquire), 2, "Disconnect during backoff must not trigger another accept");
            assert_eq!(
                observer.probe_retry_opens(),
                1,
                "Disconnect during backoff must keep the existing ProbeRetry window without extending it"
            );

            // `probe_retry` must still be intact, so an immediate reconnect retries while the
            // probe's place is still held.
            allow_release.store(true, Ordering::Release);
            assert!(shared.send_command(Command::Connect { address: addr }));
            match next_event(shared).await {
                Event::AwaitingContent => {}
                Event::Declined(reason) => {
                    panic!("expected AwaitingContent after preserved probe_retry, got Declined({reason:?})")
                }
                Event::Failed(failure) => {
                    panic!("expected AwaitingContent after preserved probe_retry, got Failed({failure:?})")
                }
                _ => panic!("expected AwaitingContent after preserved probe_retry, got unexpected event"),
            }
            assert!(reconnect_refusals.load(Ordering::Acquire) >= 2, "reconnect retried CONNECTION_REFUSED");
            assert!(shared.send_command(Command::Join));
            assert!(matches!(next_event(shared).await, Event::Connected { .. }));
            assert!(shared.send_command(Command::Disconnect));
            assert!(matches!(next_event(shared).await, Event::Closed));

            driver.abort();
            server_task.abort();
        });
    }

    #[derive(Clone, Copy)]
    enum CancelStage {
        MidJoin,
        MidWelcome,
    }

    fn spawn_live_cancel_server(
        listener: super::super::server::Listener,
        announcement: MorkAnnouncement,
        stage: CancelStage,
        stage_reached: Arc<tokio::sync::Notify>,
        server_saw_close: Arc<tokio::sync::Notify>,
        refusals: Arc<std::sync::atomic::AtomicUsize>,
    ) -> JoinHandle<()> {
        use std::sync::atomic::{AtomicBool, Ordering};

        use tokio::sync::{Notify, Semaphore};

        use super::super::server::SessionEnd;

        let places = Arc::new(Semaphore::new(1));
        let release_first = Arc::new(Notify::new());
        let first_session = Arc::new(AtomicBool::new(true));
        tokio::spawn(async move {
            loop {
                let Some(pending) = listener.accept().await else { break };
                let Ok(permit) = places.clone().try_acquire_owned() else {
                    pending.refuse();
                    if refusals.fetch_add(1, Ordering::AcqRel) + 1 >= 2 {
                        release_first.notify_one();
                    }
                    continue;
                };
                let is_first = first_session.swap(false, Ordering::AcqRel);
                let (stage_reached, server_saw_close, release_first) =
                    (stage_reached.clone(), server_saw_close.clone(), release_first.clone());
                tokio::spawn(async move {
                    let mut session = pending.establish().await.expect("establish");
                    session.receive_hello().await.expect("hello");
                    if is_first {
                        if matches!(stage, CancelStage::MidWelcome) {
                            session.announce(&announcement).await.expect("ann");
                            assert!(matches!(session.next_message().await, Ok(Message::Join)));
                        }
                        stage_reached.notify_one();
                        // Observe the client closing its live connection while the server still
                        // holds the single connection place.
                        assert!(session.next_message().await.is_err(), "cancelled client closed connection");
                        server_saw_close.notify_one();
                        release_first.notified().await;
                        drop(permit);
                        session.end(SessionEnd::Lost);
                        return;
                    }
                    session.announce(&announcement).await.expect("ann");
                    assert!(matches!(session.next_message().await, Ok(Message::Join)));
                    session.welcome(test_welcome()).await.expect("welcome");
                    assert!(matches!(session.next_message().await, Ok(Message::Bye)));
                    drop(permit);
                    session.end(SessionEnd::Clean);
                });
            }
        })
    }

    /// Pins cancelling a live connection mid-`join()` (after handshake) or mid-`welcome()`: the
    /// client closes the live connection, awaits `endpoint.wait_idle()` before emitting
    /// `Event::Closed`, and opens `ProbeRetry` so an immediate reconnect retries
    /// `CONNECTION_REFUSED` while the server frees the cancelled join's place.
    fn assert_live_cancel_drains_and_sets_probe_retry(stage: CancelStage) {
        use std::sync::atomic::{AtomicUsize, Ordering};

        use tokio::sync::Notify;

        use super::super::server::Listener;

        let shared_content = SharedContent::load(&compiled("test")).expect("test shared content");
        let announcement = test_announcement(&shared_content);
        let config = test_server_config();
        let server_key = Credential::generate();
        let folder = Scratch::new("disconnect-live-join-cancel");
        let link = test_link(&folder, &shared_content);
        let shared: &'static Shared = Box::leak(Box::new(Shared::new()));

        let runtime =
            tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");

        runtime.block_on(async {
            let listener = Listener::bind(([127, 0, 0, 1], 0).into(), &server_key, None, &config).expect("bind");
            let addr = listener.local_addr();
            link.pins.pin(addr, server_key.fingerprint()).expect("pin");

            let (hold_addr, hold_task) = spawn_hold_listener(&server_key, &config);
            let observer = probe_hook::ProbeObserver::new(Some(hold_addr));
            let stage_reached = Arc::new(Notify::new());
            let server_saw_close = Arc::new(Notify::new());
            let refusals = Arc::new(AtomicUsize::new(0));
            let server_task = spawn_live_cancel_server(
                listener,
                announcement,
                stage,
                stage_reached.clone(),
                server_saw_close.clone(),
                refusals.clone(),
            );
            let driver = tokio::spawn(probe_hook::OBSERVER.scope(observer.clone(), drive(shared, link)));

            assert!(shared.send_command(Command::Connect { address: addr }));
            if matches!(stage, CancelStage::MidWelcome) {
                assert!(matches!(next_event(shared).await, Event::AwaitingContent));
                assert!(shared.send_command(Command::Join));
            }
            wait_notified(&stage_reached, "server to reach cancel stage").await;

            observer.arm_hold();
            assert!(shared.send_command(Command::Disconnect));
            observer.wait_hold_entered().await;
            assert!(
                observer.drains().is_empty() && shared.poll_event().is_none(),
                "client reported Closed before cancelled endpoint went idle"
            );
            wait_notified(&server_saw_close, "server to observe live connection close").await;
            observer.release_hold();

            assert!(matches!(next_event(shared).await, Event::Closed));
            let drains = observer.drains();
            assert_eq!(drains.len(), 1, "cancelled connection drained once");
            assert_eq!(drains[0].open_after, 0, "cancelled endpoint had no open connections after drain");

            // Immediate reconnect must retry CONNECTION_REFUSED while the server still holds the
            // cancelled join's place.
            assert!(shared.send_command(Command::Connect { address: addr }));
            match next_event(shared).await {
                Event::AwaitingContent => {}
                Event::Declined(reason) => {
                    panic!("expected AwaitingContent after cancel probe_retry, got Declined({reason:?})")
                }
                Event::Failed(failure) => {
                    panic!("expected AwaitingContent after cancel probe_retry, got Failed({failure:?})")
                }
                _ => panic!("expected AwaitingContent after cancel probe_retry, got unexpected event"),
            }
            assert!(refusals.load(Ordering::Acquire) >= 2, "reconnect retried CONNECTION_REFUSED");
            assert!(shared.send_command(Command::Join));
            assert!(matches!(next_event(shared).await, Event::Connected { .. }));
            assert!(shared.send_command(Command::Disconnect));
            assert!(matches!(next_event(shared).await, Event::Closed));

            driver.abort();
            server_task.abort();
            hold_task.abort();
        });
    }

    #[test]
    fn disconnect_during_join_after_connect_drains_and_sets_probe_retry() {
        assert_live_cancel_drains_and_sets_probe_retry(CancelStage::MidJoin);
    }

    #[test]
    fn disconnect_during_welcome_drains_and_sets_probe_retry() {
        assert_live_cancel_drains_and_sets_probe_retry(CancelStage::MidWelcome);
    }

    fn spawn_connecting_cancel_server(
        listener: super::super::server::Listener,
        announcement: MorkAnnouncement,
        first_accepted: Arc<tokio::sync::Notify>,
        refusals: Arc<std::sync::atomic::AtomicUsize>,
    ) -> JoinHandle<()> {
        use std::sync::atomic::{AtomicBool, Ordering};

        use tokio::sync::{Notify, Semaphore};

        use super::super::server::SessionEnd;

        let places = Arc::new(Semaphore::new(1));
        let release_first = Arc::new(Notify::new());
        let first_attempt = Arc::new(AtomicBool::new(true));
        tokio::spawn(async move {
            loop {
                let Some(pending) = listener.accept().await else { break };
                let Ok(permit) = places.clone().try_acquire_owned() else {
                    pending.refuse();
                    if refusals.fetch_add(1, Ordering::AcqRel) + 1 >= 2 {
                        release_first.notify_one();
                    }
                    continue;
                };
                let is_first = first_attempt.swap(false, Ordering::AcqRel);
                let (first_accepted, release_first) = (first_accepted.clone(), release_first.clone());
                tokio::spawn(async move {
                    if is_first {
                        // Hold the single connection place before `pending.establish()`, so the
                        // client stays in `connecting` while the server already owns a place.
                        first_accepted.notify_one();
                        release_first.notified().await;
                        drop(pending);
                        drop(permit);
                        return;
                    }
                    let mut session = pending.establish().await.expect("establish");
                    session.receive_hello().await.expect("hello");
                    session.announce(&announcement).await.expect("ann");
                    assert!(matches!(session.next_message().await, Ok(Message::Join)));
                    session.welcome(test_welcome()).await.expect("welcome");
                    assert!(matches!(session.next_message().await, Ok(Message::Bye)));
                    drop(permit);
                    session.end(SessionEnd::Clean);
                });
            }
        })
    }

    /// `Command::Disconnect` arriving while `connecting` is still awaiting after `listener.accept()`
    /// took a connection place does not await `wait_idle` on the unestablished attempt, and opens
    /// `ProbeRetry` for the address before `Event::Closed` so an immediate reconnect retries
    /// `CONNECTION_REFUSED` instead of declining with `ServerFull`.
    #[test]
    fn disconnect_during_connecting_opens_probe_retry_without_wait_idle() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        use tokio::sync::Notify;

        use super::super::server::Listener;

        let shared_content = SharedContent::load(&compiled("test")).expect("test shared content");
        let announcement = test_announcement(&shared_content);
        let config = test_server_config();
        let server_key = Credential::generate();
        let folder = Scratch::new("disconnect-during-connecting");
        let link = test_link(&folder, &shared_content);
        let shared: &'static Shared = Box::leak(Box::new(Shared::new()));

        let runtime =
            tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");

        runtime.block_on(async {
            let listener = Listener::bind(([127, 0, 0, 1], 0).into(), &server_key, None, &config).expect("bind");
            let addr = listener.local_addr();
            // Pinned server: `probe_retry` starts as `None` (no prior trust probe).
            link.pins.pin(addr, server_key.fingerprint()).expect("pin");

            let observer = probe_hook::ProbeObserver::new(None);
            let first_accepted = Arc::new(Notify::new());
            let refusals = Arc::new(AtomicUsize::new(0));
            let server_task =
                spawn_connecting_cancel_server(listener, announcement, first_accepted.clone(), refusals.clone());
            let driver = tokio::spawn(probe_hook::OBSERVER.scope(observer.clone(), drive(shared, link)));

            assert!(shared.send_command(Command::Connect { address: addr }));
            wait_notified(&first_accepted, "server to accept Initial while connecting").await;

            assert!(shared.send_command(Command::Disconnect));
            assert!(matches!(next_event(shared).await, Event::Closed));
            assert!(observer.drains().is_empty(), "unestablished connecting cancel must not await wait_idle");
            assert_eq!(observer.probe_retry_opens(), 1, "cancelling in-flight connecting must open ProbeRetry");

            // Immediate reconnect must retry CONNECTION_REFUSED while the server still holds the
            // accepted-but-unestablished place.
            assert!(shared.send_command(Command::Connect { address: addr }));
            match next_event(shared).await {
                Event::AwaitingContent => {}
                Event::Declined(reason) => {
                    panic!("expected AwaitingContent after connecting cancel probe_retry, got Declined({reason:?})")
                }
                Event::Failed(failure) => {
                    panic!("expected AwaitingContent after connecting cancel probe_retry, got Failed({failure:?})")
                }
                _ => panic!("expected AwaitingContent after connecting cancel probe_retry, got unexpected event"),
            }
            assert!(refusals.load(Ordering::Acquire) >= 2, "reconnect retried CONNECTION_REFUSED");
            assert!(shared.send_command(Command::Join));
            assert!(matches!(next_event(shared).await, Event::Connected { .. }));
            assert!(shared.send_command(Command::Disconnect));
            assert!(matches!(next_event(shared).await, Event::Closed));

            driver.abort();
            server_task.abort();
        });
    }

    /// A refusal retry window opened by a trust probe at one address does not apply when the next
    /// `Connect` targets a different address.
    #[test]
    fn probe_retry_does_not_apply_to_another_address() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        use super::super::server::Listener;

        let shared_content = SharedContent::load(&compiled("test")).expect("test shared content");
        let announcement = test_announcement(&shared_content);
        let config = test_server_config();
        let server_key_a = Credential::generate();
        let server_key_b = Credential::generate();
        let folder = Scratch::new("probe-retry-scoping");
        let link = test_link(&folder, &shared_content);
        let shared: &'static Shared = Box::leak(Box::new(Shared::new()));

        let runtime =
            tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");

        runtime.block_on(async {
            let listener_a = Listener::bind(([127, 0, 0, 1], 0).into(), &server_key_a, None, &config).expect("bind a");
            let addr_a = listener_a.local_addr();
            let accepts_a = Arc::new(AtomicUsize::new(0));
            let refusals_a = Arc::new(AtomicUsize::new(0));
            let server_a = spawn_probe_holding_server(listener_a, announcement, accepts_a, refusals_a);

            let listener_b = Listener::bind(([127, 0, 0, 1], 0).into(), &server_key_b, None, &config).expect("bind b");
            let addr_b = listener_b.local_addr();
            let refusals_b = Arc::new(AtomicUsize::new(0));
            let server_b = {
                let refusals_b = refusals_b.clone();
                tokio::spawn(async move {
                    while let Some(pending) = listener_b.accept().await {
                        // Counted first: the client may hear the refusal before this task runs on.
                        refusals_b.fetch_add(1, Ordering::AcqRel);
                        pending.refuse();
                    }
                })
            };

            let driver = tokio::spawn(drive(shared, link));

            // Probe server A and refuse it, opening a ProbeRetry window scoped to addr_a.
            assert!(shared.send_command(Command::Connect { address: addr_a }));
            assert!(matches!(next_event(shared).await, Event::Trust(Verdict::Asked)));
            assert!(shared.send_command(Command::Trust(false)));
            assert!(matches!(next_event(shared).await, Event::Trust(Verdict::Refused)));

            // Connecting to server B must fail on the first CONNECTION_REFUSED without retrying.
            assert!(shared.send_command(Command::Connect { address: addr_b }));
            assert!(matches!(next_event(shared).await, Event::Declined(Decline::ServerFull)));
            assert_eq!(refusals_b.load(Ordering::Acquire), 1, "different address must not retry CONNECTION_REFUSED");

            driver.abort();
            server_a.abort();
            server_b.abort();
        });
    }

    /// Post-probe refusal backoff doubles from `PROBE_RETRY_INITIAL_BACKOFF` up to
    /// `PROBE_RETRY_MAX_BACKOFF`, keeping total attempts over `GOODBYE_TIMEOUT` bounded so
    /// concurrently draining endpoints cannot pile up when a server is genuinely full.
    #[test]
    fn probe_retry_backoff_is_bounded_over_goodbye_window() {
        let mut elapsed = Duration::ZERO;
        let mut backoff = PROBE_RETRY_INITIAL_BACKOFF;
        let mut delays = Vec::new();
        while let Some(remaining) = GOODBYE_TIMEOUT.checked_sub(elapsed).filter(|r| !r.is_zero()) {
            let pause = backoff.min(remaining);
            assert!(pause <= PROBE_RETRY_MAX_BACKOFF, "retry pause {pause:?} exceeded cap");
            delays.push(pause);
            elapsed += pause;
            backoff = next_probe_retry_backoff(backoff);
        }

        // First retries double from 10 ms and cap at 200 ms.
        assert_eq!(
            &delays[..6],
            &[
                Duration::from_millis(10),
                Duration::from_millis(20),
                Duration::from_millis(40),
                Duration::from_millis(80),
                Duration::from_millis(160),
                Duration::from_millis(200),
            ],
        );
        // Further steps stay at the cap even at saturation.
        assert_eq!(next_probe_retry_backoff(PROBE_RETRY_MAX_BACKOFF), PROBE_RETRY_MAX_BACKOFF);
        assert_eq!(next_probe_retry_backoff(Duration::MAX), PROBE_RETRY_MAX_BACKOFF);

        // Initial attempt plus retries stay few across the full 2 s window (15 attempts: 1 initial
        // + 14 retries, with the final retry clamped to the remaining 90 ms).
        let attempts = delays.len() + 1;
        assert_eq!(attempts, 15, "unexpected attempt count over GOODBYE_TIMEOUT: {delays:?}");
    }
}
