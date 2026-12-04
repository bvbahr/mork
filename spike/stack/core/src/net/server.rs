//! The server side: accepts sessions, announces capacities, then streams chunk digests the
//! client checks against its own worldgen.

use std::net::SocketAddr;
use std::time::Duration;

use quinn::{Connection, Endpoint};

use super::socket;
use super::tls::server_config;
use super::{Failure, MorkFailure, read_frame};
use crate::protocol::{Frame, Tag};
use crate::state::MORK_API_VERSION;
use crate::worldgen::{self, CHUNK_VOLUME};

/// What one server instance offers its sessions.
#[derive(Clone, Copy)]
pub struct ServerParams {
    pub chunk_slots: u32,
    pub actor_slots: u32,
    pub seed: u64,
    /// Digest frames streamed per session.
    pub digests: u32,
    pub digest_interval: Duration,
}

pub struct SessionSummary {
    pub peer: SocketAddr,
    pub digests_sent: u32,
}

pub fn bind(address: SocketAddr) -> std::io::Result<Endpoint> {
    socket::server(server_config(), address)
}

/// Serves `sessions` sessions one after another, reporting each as it ends.
pub async fn serve(endpoint: &Endpoint, params: ServerParams, sessions: u32, mut done: impl FnMut(SessionSummary)) {
    for _ in 0..sessions {
        let Some(incoming) = endpoint.accept().await else {
            return;
        };
        let Ok(connection) = incoming.await else {
            continue;
        };
        let peer = connection.remote_address();
        if let Ok(digests_sent) = handle(&connection, params).await {
            done(SessionSummary { peer, digests_sent });
        }
    }
}

async fn handle(connection: &Connection, params: ServerParams) -> Result<u32, Failure> {
    let (mut send, mut recv) = connection.accept_bi().await?;
    let hello = read_frame(&mut recv).await?;
    if hello.tag != Tag::Hello {
        return Err(Failure(MorkFailure::Protocol));
    }
    if hello.a != MORK_API_VERSION {
        send.write_all(&Frame::new(Tag::Refused, MORK_API_VERSION, 0, 0).encode()).await?;
        connection.closed().await;
        return Ok(0);
    }
    send.write_all(&Frame::announce(params.chunk_slots, params.actor_slots, params.seed).encode()).await?;
    if read_frame(&mut recv).await?.tag != Tag::Ack {
        return Err(Failure(MorkFailure::Protocol));
    }

    let mut chunk = [0u8; CHUNK_VOLUME];
    for index in 0..params.digests {
        worldgen::generate_walk_chunk(params.seed, index, &mut chunk);
        let digest = worldgen::chunk_digest(&chunk);
        send.write_all(&Frame::new(Tag::Digest, index, digest, 0).encode()).await?;
        tokio::time::sleep(params.digest_interval).await;
    }
    send.write_all(&Frame::new(Tag::End, 0, 0, 0).encode()).await?;
    connection.closed().await;
    Ok(params.digests)
}
