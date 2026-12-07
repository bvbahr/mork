//! Clients that misbehave as no client of this core does, for a server's tests to stand in for one.
//! Each trusts any server that proves its key, as a player with no pins.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use quinn::{Connection, ConnectionError, Endpoint, RecvStream, SendStream, TransportConfig, VarInt};

use super::tls::{SERVER_NAME, client_config};
use super::trust::Credential;
use super::{Failure, MorkFailure, read_message, socket, write_message};
use crate::protocol::{CloseCode, Message, PROTOCOL_VERSION};
use crate::world::ChunkPos;

/// A session whose client stopped reading its control stream. It stays open until it is dropped
/// or the server closes it.
pub struct Stalled {
    connection: Connection,
    /// Held unread, so that the server's answers fill the window and stay there.
    _streams: (SendStream, RecvStream),
    _endpoint: Endpoint,
}

impl Stalled {
    /// How the server closed the session, once it has.
    pub fn closed_with(&self) -> Option<CloseCode> {
        match self.connection.close_reason()? {
            ConnectionError::ApplicationClosed(closed) => CloseCode::from_code(closed.error_code.into_inner()),
            _ => None,
        }
    }

    /// Whether the server has said it has more to send than the stalled window takes.
    pub fn holds_the_server_back(&self) -> bool {
        self.connection.stats().frame_rx.stream_data_blocked > 0
    }
}

/// Joins the server at `address` as `player`, asks for every chunk of `wants` whole, and never
/// reads the control stream again, having given it room for no more than `window` bytes: the
/// server's answers back up behind it while the connection itself stays alive.
pub async fn join_and_stall(
    address: SocketAddr,
    player: &Credential,
    window: u32,
    wants: impl IntoIterator<Item = ChunkPos>,
) -> Result<Stalled, Failure> {
    let failed = |_| Failure(MorkFailure::Connect);
    let endpoint = socket::open((Ipv4Addr::LOCALHOST, 0).into(), None, None, Arc::default()).map_err(failed)?;
    let mut transport = TransportConfig::default();
    transport.stream_receive_window(VarInt::from_u32(window));
    // The server's idle timeout must not be what ends a stalled session.
    transport.keep_alive_interval(Some(Duration::from_millis(500)));
    let mut config = client_config(player);
    config.transport_config(Arc::new(transport));
    let connection =
        endpoint.connect_with(config, address, SERVER_NAME).map_err(|_| Failure(MorkFailure::Connect))?.await?;
    let (mut send, mut recv) = connection.open_bi().await?;
    let mut bytes = Vec::new();
    write_message(&mut send, &Message::Hello { protocol_version: PROTOCOL_VERSION }, &mut bytes).await?;
    let Message::Announce { .. } = read_message(&mut recv, &mut bytes).await? else {
        return Err(Failure(MorkFailure::Protocol));
    };
    write_message(&mut send, &Message::Join, &mut bytes).await?;
    let Message::Welcome { .. } = read_message(&mut recv, &mut bytes).await? else {
        return Err(Failure(MorkFailure::Protocol));
    };
    for pos in wants {
        write_message(&mut send, &Message::Want { pos, full: true }, &mut bytes).await?;
    }
    Ok(Stalled { connection, _streams: (send, recv), _endpoint: endpoint })
}
