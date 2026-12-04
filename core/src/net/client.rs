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
use super::{Failure, MorkFailure, read_frame, socket, write_frame};
use crate::protocol::{Frame, Tag};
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
        shared.reset_ticks();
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

async fn session(shared: &Shared, link: &Link, address: SocketAddr) -> Result<(), Failure> {
    let endpoint = open_endpoint(link, address)?;
    let connection = endpoint
        .connect(address, SERVER_NAME)
        .map_err(|_| Failure(MorkFailure::Connect))?
        .await
        .map_err(|_| Failure(MorkFailure::Connect))?;
    let (mut send, mut recv) = connection.open_bi().await?;
    write_frame(&mut send, Frame::hello()).await?;

    let reply = read_frame(&mut recv).await?;
    match reply.tag {
        Tag::Welcome => shared.emit(Event::Connected { tick_hz: reply.a, tick: reply.b }).await,
        Tag::Refused => {
            shared.emit(Event::Refused).await;
            connection.close(0u32.into(), b"refused");
            return Ok(());
        }
        _ => return Err(Failure(MorkFailure::Protocol)),
    }

    loop {
        select! {
            datagram = connection.read_datagram() => match datagram {
                Ok(bytes) => match Frame::decode(&bytes) {
                    Some(frame) if frame.tag == Tag::Tick => shared.record_tick(frame.b),
                    _ => return Err(Failure(MorkFailure::Protocol)),
                },
                // The server ended the session on purpose.
                Err(ConnectionError::ApplicationClosed(closed)) if closed.error_code == 0u32.into() => {
                    shared.emit(Event::Closed).await;
                    return Ok(());
                }
                Err(_) => return Err(Failure(MorkFailure::Transport)),
            },
            command = shared.next_command() => {
                if matches!(command, Command::Disconnect) {
                    say_goodbye(&connection, &mut send).await;
                    shared.emit(Event::Closed).await;
                    return Ok(());
                }
            }
        }
    }
}

/// Leaves in a way the server can tell from a lost connection: the goodbye is reliable, so loss
/// delays it and does not turn it into a timeout on the server.
async fn say_goodbye(connection: &quinn::Connection, send: &mut quinn::SendStream) {
    if write_frame(send, Frame::bye()).await.is_ok() && send.finish().is_ok() {
        // Either an acknowledgement or the server's own close means the goodbye arrived.
        let _ = timeout(GOODBYE_TIMEOUT, send.stopped()).await;
    }
    connection.close(0u32.into(), b"bye");
}
