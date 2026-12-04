//! The client side of the transport: a driver task on the core's runtime that turns commands
//! into QUIC sessions and session traffic into events.

use std::net::SocketAddr;

use quinn::Endpoint;
use tokio::select;

use super::socket;
use super::tls::{SERVER_NAME, client_config};
use super::{Failure, MorkFailure, read_frame};
use crate::protocol::{Frame, Tag};
use crate::shared::{Command, Event, Shared};

/// Serves commands until the runtime is dropped.
pub async fn drive(shared: &'static Shared) {
    let mut endpoint = socket::client(([0, 0, 0, 0], 0).into()).expect("a UDP socket can be bound");
    endpoint.set_default_client_config(client_config());
    loop {
        let Command::Connect(address) = shared.next_command().await else {
            continue;
        };
        match session(shared, &endpoint, address).await {
            Ok(()) => {}
            Err(Failure(failure)) => shared.emit(Event::Failed(failure)).await,
        }
    }
}

async fn session(shared: &Shared, endpoint: &Endpoint, address: SocketAddr) -> Result<(), Failure> {
    let connection = endpoint
        .connect(address, SERVER_NAME)
        .map_err(|_| Failure(MorkFailure::Connect))?
        .await
        .map_err(|_| Failure(MorkFailure::Connect))?;
    let (mut send, mut recv) = connection.open_bi().await?;
    send.write_all(&Frame::hello().encode()).await?;

    let announce = read_frame(&mut recv).await?;
    match announce.tag {
        Tag::Announce => {
            let event = Event::Announce {
                chunk_slots: announce.a,
                actor_slots: u32::try_from(announce.c).map_err(|_| Failure(MorkFailure::Protocol))?,
                seed: announce.b,
            };
            shared.emit(event).await;
        }
        Tag::Refused => {
            shared.emit(Event::Refused).await;
            connection.close(0u32.into(), b"refused");
            return Ok(());
        }
        _ => return Err(Failure(MorkFailure::Protocol)),
    }

    // The API thread sizes and freezes the session block, then says so.
    loop {
        match shared.next_command().await {
            Command::SessionReady => break,
            Command::Disconnect => return close(shared, &connection).await,
            Command::Connect(_) => {}
        }
    }
    send.write_all(&Frame::new(Tag::Ack, 0, 0, 0).encode()).await?;

    loop {
        select! {
            frame = read_frame(&mut recv) => {
                let frame = frame?;
                match frame.tag {
                    Tag::Digest => shared.emit(Event::Digest { index: frame.a, digest: frame.b }).await,
                    Tag::End => shared.emit(Event::End).await,
                    _ => return Err(Failure(MorkFailure::Protocol)),
                }
            }
            command = shared.next_command() => {
                if matches!(command, Command::Disconnect) {
                    return close(shared, &connection).await;
                }
            }
        }
    }
}

async fn close(shared: &Shared, connection: &quinn::Connection) -> Result<(), Failure> {
    connection.close(0u32.into(), b"bye");
    shared.emit(Event::Closed).await;
    Ok(())
}
