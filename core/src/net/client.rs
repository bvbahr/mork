//! The client side of the transport: a driver task on the core's runtime that turns commands
//! into QUIC sessions and session traffic into events.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use quinn::{ConnectionError, Endpoint};
use tokio::select;
use tokio::time::timeout;

use super::conditioner::LinkConditions;
use super::counters::LinkCounters;
use super::tls::{SERVER_NAME, client_config};
use super::{Failure, MorkFailure, close, read_message, socket, write_message};
use crate::protocol::{CloseCode, Message};
use crate::shared::{Command, Event, Shared};

/// How long a goodbye may take to be acknowledged before the client leaves anyway.
const GOODBYE_TIMEOUT: Duration = Duration::from_secs(2);

/// What the driver needs to open its endpoints.
#[derive(Clone)]
pub struct Link {
    pub counters: Arc<LinkCounters>,
    pub conditions: Option<LinkConditions>,
}

/// Serves commands until the runtime is dropped.
pub async fn drive(shared: &'static Shared, link: Link) {
    loop {
        let Command::Connect(address) = shared.next_command().await else {
            continue;
        };
        if let Err(Failure(failure)) = session(shared, &link, address).await {
            shared.emit(Event::Failed(failure)).await;
        }
    }
}

fn open_endpoint(link: &Link, address: SocketAddr) -> Result<Endpoint, Failure> {
    let unspecified: SocketAddr = if address.is_ipv4() { ([0, 0, 0, 0], 0).into() } else { ([0u16; 8], 0).into() };
    let mut endpoint = socket::open(unspecified, None, link.conditions, link.counters.clone())
        .map_err(|_| Failure(MorkFailure::Connect))?;
    endpoint.set_default_client_config(client_config());
    Ok(endpoint)
}

async fn session(shared: &'static Shared, link: &Link, address: SocketAddr) -> Result<(), Failure> {
    let endpoint = open_endpoint(link, address)?;
    let connection = endpoint
        .connect(address, SERVER_NAME)
        .map_err(|_| Failure(MorkFailure::Connect))?
        .await
        .map_err(|_| Failure(MorkFailure::Connect))?;
    let (mut send, mut recv) = connection.open_bi().await?;
    write_message(&mut send, &Message::Hello).await?;

    let Message::Welcome { tick_hz, tick, terrain_seed } = read_message(&mut recv).await? else {
        return Err(Failure(MorkFailure::Protocol));
    };
    shared.emit(Event::Connected { tick_hz, tick, terrain_seed }).await;

    // The control stream is read by a task of its own: a message is read in several awaits, which
    // `select!` could cancel in the middle.
    let mut answers = Some(tokio::spawn(read_answers(shared, recv)));
    let outcome = serve(shared, &connection, &mut send, &mut answers).await;
    if let Some(answers) = answers {
        answers.abort();
    }
    outcome
}

/// Turns the server's answers on the control stream into events until the stream ends.
async fn read_answers(shared: &'static Shared, mut recv: quinn::RecvStream) -> Result<(), Failure> {
    loop {
        match read_message(&mut recv).await {
            Ok(Message::ChunkState { pos, state, payload }) => {
                let parcel = if payload.is_empty() {
                    None
                } else {
                    Some(shared.park(&payload).await.ok_or(Failure(MorkFailure::Protocol))?)
                };
                shared.emit(Event::ChunkState { pos, state, parcel }).await;
            }
            Ok(_) => return Err(Failure(MorkFailure::Protocol)),
            // The stream ending is the connection's business, which the datagram side reports.
            Err(Failure(MorkFailure::Transport)) => return Ok(()),
            Err(failure) => return Err(failure),
        }
    }
}

/// Handles a datagram from the server.
async fn on_datagram(shared: &Shared, bytes: &[u8]) -> Result<(), Failure> {
    match Message::decode(bytes) {
        Some(Message::Tick { tick }) => shared.record_tick(tick),
        Some(Message::Edit(edit)) => shared.emit(Event::Edit(edit)).await,
        Some(Message::Digests(digests)) => {
            for digest in digests {
                shared.emit(Event::Digest { pos: digest.pos, state: digest.state }).await;
            }
        }
        _ => return Err(Failure(MorkFailure::Protocol)),
    }
    Ok(())
}

async fn serve(
    shared: &'static Shared,
    connection: &quinn::Connection,
    send: &mut quinn::SendStream,
    answers: &mut Option<tokio::task::JoinHandle<Result<(), Failure>>>,
) -> Result<(), Failure> {
    loop {
        select! {
            datagram = connection.read_datagram() => match datagram {
                Ok(bytes) => on_datagram(shared, &bytes).await?,
                Err(ConnectionError::ApplicationClosed(closed)) => {
                    return match CloseCode::from_code(closed.error_code.into_inner()) {
                        Some(CloseCode::Done) => {
                            shared.emit(Event::Closed).await;
                            Ok(())
                        }
                        _ => Err(Failure(MorkFailure::Protocol)),
                    };
                }
                Err(_) => return Err(Failure(MorkFailure::Transport)),
            },
            finished = async { answers.as_mut().expect("guarded").await }, if answers.is_some() => {
                *answers = None;
                // A task that panicked is the core's bug, and ends the session like a broken stream.
                finished.map_err(|_| Failure(MorkFailure::Transport))??;
            }
            command = shared.next_command() => match command {
                Command::Disconnect => {
                    say_goodbye(connection, send).await;
                    shared.emit(Event::Closed).await;
                    return Ok(());
                }
                Command::Want { pos, full } => write_message(send, &Message::Want { pos, full }).await?,
                Command::Connect(_) => {}
            }
        }
    }
}

/// Leaves in a way the server can tell from a lost connection: the goodbye is reliable, so loss
/// delays it and does not turn it into a timeout on the server.
async fn say_goodbye(connection: &quinn::Connection, send: &mut quinn::SendStream) {
    if write_message(send, &Message::Bye).await.is_ok() && send.finish().is_ok() {
        // Either an acknowledgement or the server's own close means the goodbye arrived.
        let _ = timeout(GOODBYE_TIMEOUT, send.stopped()).await;
    }
    close(connection, CloseCode::Done);
}
