//! The client side of the transport: a driver task on the core's runtime that turns commands
//! into QUIC sessions and session traffic into events.
//!
//! One task, the session's, writes the event ring, which has a single producer, and both streams
//! the client writes: the control stream, and the input stream it opens once welcomed. The control
//! stream is read by a task of its own, because a message is read in several awaits that `select!`
//! could cancel in the middle; it hands what it read to the session task over a bounded channel.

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
use super::tls::{SERVER_NAME, client_config};
use super::trust::{Credential, Fingerprint, Judgement, Offer, Pins, Verdict};
use super::{Failure, MorkFailure, close, read_frame, read_frame_if, socket, write_message};
use crate::announcement::MorkAnnouncement;
use crate::content::{CacheNotes, ContentCache, ContentOrigin, SharedContent};
use crate::identity::MorkContentIdentity;
use crate::protocol::{
    CloseCode, Decline, Message, MorkDeclineDetail, PROTOCOL_DIGEST, Tag, actors_in, builds_in, chunk_answer_in,
    column_answer_in, column_digests_in, digests_in, shared_content_in,
};
use crate::shared::{Command, Event, Shared};

/// How long the client waits for the server to close an ending connection, or retries a
/// connection refusal right after a trust probe while the probe's place is freed.
const GOODBYE_TIMEOUT: Duration = Duration::from_secs(2);

/// Pause between retries when a reconnect right after a trust probe is refused while the probe's
/// place on the server is still being freed.
const PROBE_RETRY_BACKOFF: Duration = Duration::from_millis(10);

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
    /// The content cache, which the join's content stage reads and places servers' content in.
    pub cache: ContentCache,
}

/// Serves commands until the runtime is dropped. The pins are read and written here, between
/// sessions or within one, never on the API thread.
pub async fn drive(shared: &'static Shared, link: Link) {
    loop {
        let outcome = match shared.next_command().await {
            Command::Connect { address } => session(shared, &link, address).await,
            Command::Forget(address) => forget(shared, &link, address).await,
            _ => continue,
        };
        if let Err(Failure(failure)) = outcome {
            shared.emit(Event::Failed(failure)).await;
        }
    }
}

/// Forgets the key pinned to `address`, so that the next join there asks the player afresh.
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

/// A join the server welcomed: what its session goes on with.
struct Joined {
    connection: quinn::Connection,
    send: quinn::SendStream,
    recv: quinn::RecvStream,
    /// Never finished, and dropped, which finishes it, only once the session is over: to the
    /// server, an input stream that ends before the goodbye arrives is a broken client.
    inputs: quinn::SendStream,
    scratch: Vec<u8>,
}

/// A join past its content stage: the content the server announced is in the cache, and the
/// client is to hold it before it asks for a seat.
struct Staged {
    connection: quinn::Connection,
    send: quinn::SendStream,
    recv: quinn::RecvStream,
    scratch: Vec<u8>,
}

/// How far a join got.
enum Joining {
    Staged(Staged),
    /// The join is over, and the event that says why is out: either side declined, or the server's
    /// key is not the one pinned to its address.
    Over,
    /// The server proved a key no pin names; the client left before saying anything, and the
    /// player is to be asked.
    Unknown(Fingerprint, Endpoint),
}

/// A session with the server at `address`, from the join on.
async fn session(shared: &'static Shared, link: &Link, address: SocketAddr) -> Result<(), Failure> {
    let mut probe = None;
    let staged = loop {
        // A server may never answer a join; the client may give it up meanwhile, which drops the
        // join and its connection. No command but that one is taken while joining.
        let joining = select! {
            biased;
            joining = join(shared, link, address, probe.take()) => joining?,
            () = disconnect_asked(shared) => {
                shared.emit(Event::Closed).await;
                return Ok(());
            }
        };
        match joining {
            Joining::Staged(staged) => break staged,
            Joining::Over => return Ok(()),
            // The player may take as long as they like to answer, so no connection is held
            // meanwhile: a key trusted is pinned, and the join begins again, where the server
            // must prove that same key.
            Joining::Unknown(offered, endpoint) => {
                shared.offer(Offer { offered, pinned: None });
                shared.emit(Event::Trust(Verdict::Asked)).await;
                match trust_answered(shared).await {
                    Some(true) => {
                        link.pins.pin(address, offered).map_err(|_| Failure(MorkFailure::Pins))?;
                        probe = Some(endpoint);
                    }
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
    let Some(staged) = content_held(shared, staged).await? else {
        return Ok(());
    };
    let welcomed = select! {
        biased;
        welcomed = welcome(shared, staged) => welcomed?,
        () = disconnect_asked(shared) => {
            shared.emit(Event::Closed).await;
            return Ok(());
        }
    };
    let Some(Joined { connection, mut send, recv, mut inputs, mut scratch }) = welcomed else {
        return Ok(());
    };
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
async fn join(
    shared: &'static Shared,
    link: &Link,
    address: SocketAddr,
    mut probe: Option<Endpoint>,
) -> Result<Joining, Failure> {
    // What a previous join announced, failed at or was declined for is not this one's.
    shared.announce(MorkAnnouncement::default());
    shared.serve_with(None);
    shared.tell_detail(MorkDeclineDetail::NONE);
    // Wait for our own trust probe to drain before opening the new connection, so one client never
    // holds two places on a full server at once. If the server's probe task is still releasing its
    // place (or a sibling probe is closing), retry `CONNECTION_REFUSED` briefly within `GOODBYE_TIMEOUT`.
    let had_probe = if let Some(probe) = probe.take() {
        probe.wait_idle().await;
        true
    } else {
        false
    };
    let endpoint = open_endpoint(link, address)?;
    let retry_until = had_probe.then(|| tokio::time::Instant::now() + GOODBYE_TIMEOUT);
    let connection = loop {
        let connecting = endpoint.connect(address, SERVER_NAME).map_err(|_| Failure(MorkFailure::Connect))?;
        match connecting.await {
            Ok(connection) => break connection,
            Err(ConnectionError::ConnectionClosed(close))
                if close.error_code == quinn::TransportErrorCode::CONNECTION_REFUSED =>
            {
                if let Some(deadline) = retry_until {
                    let now = tokio::time::Instant::now();
                    if now < deadline {
                        tokio::time::sleep(PROBE_RETRY_BACKOFF.min(deadline - now)).await;
                        continue;
                    }
                }
                let detail = MorkDeclineDetail::of(format_args!("the server refused a new connection"));
                shared.decline(Decline::ServerFull, detail).await;
                return Ok(Joining::Over);
            }
            Err(_) => return Err(Failure(MorkFailure::Connect)),
        }
    };
    // The client's verifier takes no server without a key it can fingerprint.
    let offered = Fingerprint::of_peer(&connection).ok_or(Failure(MorkFailure::Protocol))?;
    match link.pins.judge(address, offered).map_err(|_| Failure(MorkFailure::Pins))? {
        Judgement::Pinned => {}
        Judgement::Unknown => {
            close(&connection, CloseCode::Done);
            return Ok(Joining::Unknown(offered, endpoint));
        }
        Judgement::Changed { pinned } => {
            close(&connection, CloseCode::Done);
            shared.offer(Offer { offered, pinned: Some(pinned) });
            shared.emit(Event::Trust(Verdict::Changed)).await;
            return Ok(Joining::Over);
        }
    }
    let (mut send, mut recv) = connection.open_bi().await?;
    let mut scratch = Vec::new();
    write_message(&mut send, &Message::Hello { protocol_digest: PROTOCOL_DIGEST }, &mut scratch).await?;

    read_frame(&mut recv, &mut scratch).await?;
    let announced = match Message::decode(&scratch) {
        Some(Message::Announce { announcement }) => {
            shared.announce(announcement);
            if let Some((reason, detail)) = MorkAnnouncement::of_this_core().disagreement(&announcement) {
                leave(&connection, &mut send, &Message::Declined { reason, detail }, &mut scratch).await;
                shared.decline(reason, detail).await;
                return Ok(Joining::Over);
            }
            announcement.content
        }
        Some(Message::Declined { reason, detail }) => {
            let _ = send.finish();
            await_server_close(&connection).await;
            shared.decline(reason, detail).await;
            return Ok(Joining::Over);
        }
        _ => return Err(Failure(MorkFailure::Protocol)),
    };
    if let Some((reason, detail)) =
        fetch(shared, &link.cache, &mut send, &mut recv, &mut scratch, announced, offered).await?
    {
        leave(&connection, &mut send, &Message::Declined { reason, detail }, &mut scratch).await;
        shared.decline(reason, detail).await;
        return Ok(Joining::Over);
    }
    shared.serve_with(Some(offered));
    Ok(Joining::Staged(Staged { connection, send, recv, scratch }))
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
                    shared.tell_detail(MorkDeclineDetail::of(format_args!("{error}")));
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
                    let detail = shared.decline_detail();
                    leave(connection, send, &Message::Declined { reason, detail }, scratch).await;
                    shared.decline(reason, detail).await;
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

/// Reads the server's answer to a join: its welcome, after which the session goes on, or its
/// decline where it would have welcomed.
async fn welcome(shared: &Shared, staged: Staged) -> Result<Option<Joined>, Failure> {
    let Staged { connection, mut send, mut recv, mut scratch } = staged;
    read_frame(&mut recv, &mut scratch).await?;
    let connected = match Message::decode(&scratch) {
        Some(Message::Welcome {
            tick_hz,
            tick,
            terrain_seed,
            actor,
            input_lead_ticks,
            stale_after_ticks,
            game_time_at_start_ms,
            admissions,
        }) => Event::Connected {
            tick_hz,
            tick,
            terrain_seed,
            actor,
            input_lead_ticks,
            stale_after_ticks,
            game_time_at_start_ms,
            admissions,
        },
        // A server with no place left says so where it would have welcomed.
        Some(Message::Declined { reason, detail }) => {
            let _ = send.finish();
            await_server_close(&connection).await;
            shared.decline(reason, detail).await;
            return Ok(None);
        }
        _ => return Err(Failure(MorkFailure::Protocol)),
    };
    // Opened before the player can move, so that every input has it.
    let inputs = connection.open_uni().await?;
    shared.publish_rtt(connection.rtt());
    shared.emit(connected).await;
    Ok(Some(Joined { connection, send, recv, inputs, scratch }))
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

/// Handles a datagram from the server.
async fn on_datagram(shared: &Shared, bytes: &[u8], newest_actors: &mut u64) -> Result<(), Failure> {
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
        Some(Tag::Builds) => {
            // Validated on arrival and ignored for now; matched to predicted builds in sub-step 3.
            let _ = builds_in(bytes).ok_or(Failure(MorkFailure::Protocol))?;
        }
        Some(Tag::Actors) => {
            let (header, actors) = actors_in(bytes).ok_or(Failure(MorkFailure::Protocol))?;
            // A snapshot that overtook this one on the way already said what is newer; one a test loses is gone.
            if header.tick > *newest_actors && !shared.ignores_actors() {
                *newest_actors = header.tick;
                let count = u8::try_from(actors.len()).expect("a datagram holds at most MAX_ACTORS");
                shared.emit(Event::ActorsFrame { header, count }).await;
                for actor in actors {
                    shared.emit(Event::Actor(actor)).await;
                }
                shared.record_actors_queued(header.tick);
            }
        }
        _ => match Message::decode(bytes) {
            Some(Message::Tick { tick }) => shared.record_tick(tick),
            Some(Message::Edit(edit)) => shared.emit(Event::Edit(edit)).await,
            Some(Message::ColumnEdit(edit)) => shared.emit(Event::ColumnEdit(edit)).await,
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
    let mut newest_actors = 0;
    loop {
        select! {
            datagram = connection.read_datagram() => match datagram {
                Ok(bytes) => {
                    // Before the datagram's events, so that what a frame lets the client do is judged by a
                    // round trip as new as the frame.
                    shared.publish_rtt(connection.rtt());
                    on_datagram(shared, &bytes, &mut newest_actors).await?;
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
            command = shared.next_command() => match command {
                Command::Disconnect => {
                    say_goodbye(connection, send, scratch).await;
                    return Ok(Event::Closed);
                }
                Command::Want { pos, full } => {
                    write_message(send, &Message::Want { pos, full }, scratch).await?;
                }
                Command::WantColumn(column) => {
                    write_message(send, &Message::WantColumn { column }, scratch).await?;
                }
                Command::Unwant(pos) => {
                    write_message(send, &Message::Unwant { pos }, scratch).await?;
                }
                Command::UnwantColumn(column) => {
                    write_message(send, &Message::UnwantColumn { column }, scratch).await?;
                }
                Command::Input { seq, placement, tick, input, hand, build, mode } => {
                    let input = Message::Input { seq, placement, tick, input, hand, build, mode };
                    write_message(inputs, &input, scratch).await?;
                }
                Command::Connect { .. }
                | Command::Trust(_)
                | Command::Forget(_)
                | Command::Join
                | Command::DeclineJoin(_) => {}
            }
        }
    }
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
mod tests {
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
        let mut newest_actors = 0;
        let run = |bytes: &[u8], newest: &mut u64| {
            let mut fut = std::pin::pin!(on_datagram(&shared, bytes, newest));
            match fut.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(result) => result,
                Poll::Pending => panic!("Builds datagram handling never awaits"),
            }
        };

        let valid = Message::Builds(vec![
            BuildOutcome::Landed { seq: 9999, version: 3 },
            BuildOutcome::Denied { seq: 10000, reason: Denied::Taken },
            BuildOutcome::Dropped { first: 10001, last: 10005 },
        ])
        .encode();
        assert!(run(&valid, &mut newest_actors).is_ok(), "unknown seqs are ignored cleanly");
        assert!(shared.poll_event().is_none(), "no failure or unexpected event emitted");

        let mut malformed = valid;
        malformed[1] = 200; // past MAX_BUILD_OUTCOMES
        assert!(matches!(run(&malformed, &mut newest_actors), Err(Failure(MorkFailure::Protocol))));

        let mut zero_seq = Message::Builds(vec![BuildOutcome::Landed { seq: 1, version: 1 }]).encode();
        zero_seq[2..6].fill(0);
        assert!(matches!(run(&zero_seq, &mut newest_actors), Err(Failure(MorkFailure::Protocol))));
    }

    fn test_server_config() -> crate::content::ServerConfig {
        use crate::content::Local;
        crate::content::ServerContent::load(&compiled("test")).expect("test server config loads").config()
    }

    fn test_announcement(shared_content: &SharedContent) -> MorkAnnouncement {
        MorkAnnouncement { content: MorkContentIdentity::of(shared_content), ..MorkAnnouncement::of_this_core() }
    }

    fn test_link(folder: &Scratch, shared_content: &SharedContent) -> Link {
        let cache = ContentCache::new(&folder.path().join("cache"), 4);
        let mut notes = CacheNotes::default();
        cache.place(ContentOrigin::Install, shared_content, &mut notes).expect("install content placed");
        Link {
            counters: Arc::default(),
            conditions: None,
            player: Arc::new(Credential::generate()),
            pins: Arc::new(Pins::at(folder.path().join("pins"))),
            cache,
        }
    }

    async fn next_event(shared: &Shared) -> Event {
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

    /// After a client leave (`Bye`) or a server decline (`Declined`), the client does not report
    /// `Closed` or `Declined` until the server closes the connection (after freeing its place).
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
                        tick: 1,
                        terrain_seed: 1,
                        actor: 0,
                        input_lead_ticks: 8,
                        stale_after_ticks: 8,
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

                    listener.close().await;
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

            driver.abort();
            server_task.await.expect("server task");
        });
    }

    /// After trusting a server, `join` awaits the probe's close before connecting and retries
    /// `CONNECTION_REFUSED` with backoff while a probe's server place is still being freed.
    #[test]
    fn reconnecting_after_trust_does_not_hold_two_places_and_retries_refusal() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        use tokio::sync::{Notify, Semaphore};

        use super::super::server::{Listener, SessionEnd, Welcome};
        use crate::movement::{MOVEMENT_MODES, MorkModeAdmission};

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
            let places = Arc::new(Semaphore::new(1));
            let refusals = Arc::new(AtomicUsize::new(0));
            let release_probe = Arc::new(Notify::new());

            let server_task = {
                let (places, refusals, release_probe) = (places.clone(), refusals.clone(), release_probe.clone());
                tokio::spawn(async move {
                    loop {
                        let Some(pending) = listener.accept().await else { break };
                        let Ok(permit) = places.clone().try_acquire_owned() else {
                            pending.refuse();
                            if refusals.fetch_add(1, Ordering::AcqRel) + 1 >= 2 {
                                release_probe.notify_one();
                            }
                            continue;
                        };
                        let release_probe = release_probe.clone();
                        tokio::spawn(async move {
                            let Ok(mut session) = pending.establish().await else {
                                // Probe closed by client; hold its place until two reconnect attempts
                                // have been refused so a single retry cannot mask the race.
                                release_probe.notified().await;
                                drop(permit);
                                return;
                            };
                            session.receive_hello().await.expect("hello");
                            session.announce(&announcement).await.expect("ann");
                            assert!(matches!(session.next_message().await, Ok(Message::Join)));
                            session
                                .welcome(Welcome {
                                    tick_hz: 30,
                                    tick: 1,
                                    terrain_seed: 1,
                                    actor: 0,
                                    input_lead_ticks: 8,
                                    stale_after_ticks: 8,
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
            };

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
            assert!(shared.send_command(Command::Join));
            assert!(matches!(next_event(shared).await, Event::Connected { .. }));
            assert!(shared.send_command(Command::Disconnect));
            assert!(matches!(next_event(shared).await, Event::Closed));

            driver.abort();
            server_task.abort();
        });
    }
}
