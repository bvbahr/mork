//! Clients that misbehave as no client of this core does, for a server's tests to stand in for one.
//! Each trusts any server that proves its key, as a player with no pins.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use quinn::{Connection, ConnectionError, Endpoint, RecvStream, SendStream, TransportConfig, VarInt};

use super::tls::{SERVER_NAME, client_config};
use super::trust::Credential;
use super::{Failure, MorkFailure, read_message, socket, write_message};
use crate::movement::ActorState;
use crate::protocol::{ActorsHeader, CloseCode, Decline, Message, MorkDeclineDetail, PROTOCOL_DIGEST, actors_in};
use crate::world::ChunkPos;

/// A session whose client asked for chunks and reads its control stream no more: the server's
/// answers wait there in the window the client gave it, or back up behind a window too small for
/// them. It stays open until it is dropped or the server closes it.
pub struct Unread {
    connection: Connection,
    /// Held unread, so that the server's answers fill the window and stay there.
    _streams: (SendStream, RecvStream),
    inputs: Option<SendStream>,
    _endpoint: Endpoint,
}

impl Unread {
    /// How the server closed the session, once it has.
    pub fn closed_with(&self) -> Option<CloseCode> {
        match self.connection.close_reason()? {
            ConnectionError::ApplicationClosed(closed) => CloseCode::from_code(closed.error_code.into_inner()),
            _ => None,
        }
    }

    /// Whether the server has said it is blocked: it has more to send than the stalled window takes.
    pub fn blocks_the_server(&self) -> bool {
        self.connection.stats().frame_rx.stream_data_blocked > 0
    }

    /// Exercise the negotiated credit on a loopback fixture. Extra stream requests stay local,
    /// as does the oversized send. Three legal frames together exceed the test's receive queue.
    pub async fn check_credit(&mut self, receive_bytes: u32) -> Result<(), Failure> {
        use std::task::{Context, Waker};

        let connection = &self.connection;
        assert!(connection.remote_address().ip().is_loopback());
        let inputs = connection.open_uni().await?;
        let mut cx = Context::from_waker(Waker::noop());
        for _ in 0..32 {
            assert!(std::pin::pin!(connection.open_bi()).poll(&mut cx).is_pending());
            assert!(std::pin::pin!(connection.open_uni()).poll(&mut cx).is_pending());
        }
        let limit = connection.max_datagram_size().expect("datagrams enabled");
        let queue = receive_bytes as usize;
        assert!(limit < queue && limit * 2 > queue, "the advertised frame fits the queue just once");
        let oversized = bytes::Bytes::from(vec![0; limit + 1]);
        assert!(matches!(connection.send_datagram(oversized.clone()), Err(quinn::SendDatagramError::TooLarge)));
        // Quinn charges its in-memory record too, not just the advertised wire overhead.
        let payload = limit * 3 / 4;
        assert!(payload * 2 > queue);
        for _ in 0..3 {
            connection.send_datagram(oversized.slice(..payload)).expect("one legal frame");
        }
        self.inputs = Some(inputs);
        Ok(())
    }

    /// Writes what is no input: a breach that ends the session while the server's answers
    /// still wait on the control stream.
    pub async fn breach_the_input_stream(&mut self) -> Result<(), Failure> {
        let inputs = self.inputs.as_mut().expect("input stream opened by check_credit");
        write_message(inputs, &Message::Bye, &mut Vec::new()).await.map(drop)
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
) -> Result<Unread, Failure> {
    join_and_leave_unread(address, player, window, wants).await
}

/// A stream window larger than every answer a test asks for.
const AMPLE_WINDOW: u32 = 1 << 30;

/// Joins the server at `address` as `player` and asks for every chunk of `wants` whole, with room
/// on the control stream for all their answers, which it never reads: the server sends them all.
pub async fn join_and_want(
    address: SocketAddr,
    player: &Credential,
    wants: impl IntoIterator<Item = ChunkPos>,
) -> Result<Unread, Failure> {
    join_and_leave_unread(address, player, AMPLE_WINDOW, wants).await
}

async fn join_and_leave_unread(
    address: SocketAddr,
    player: &Credential,
    window: u32,
    wants: impl IntoIterator<Item = ChunkPos>,
) -> Result<Unread, Failure> {
    let mut transport = TransportConfig::default();
    transport.stream_receive_window(VarInt::from_u32(window));
    let mut welcomed = welcome(address, player, transport).await?;
    for pos in wants {
        write_message(&mut welcomed.send, &Message::Want { pos, full: true }, &mut welcomed.bytes).await?;
    }
    Ok(Unread {
        connection: welcomed.connection,
        inputs: None,
        _streams: (welcomed.send, welcomed.recv),
        _endpoint: welcomed.endpoint,
    })
}

/// A client past the server's announcement that neither joins nor declines: it asked for the
/// content as often as it was told to, read what it was sent, and waits. Open until it is dropped
/// or the server closes it.
pub struct AtContentStage {
    connection: Connection,
    _streams: (SendStream, RecvStream),
    endpoint: Endpoint,
    /// The bytes of each payload the server sent.
    pub payloads: Vec<usize>,
}

impl AtContentStage {
    /// Leaves as a client does that gives the join up, closing the connection at once rather than
    /// letting the server wait out its idle timeout.
    pub async fn leave(self) {
        super::close(&self.connection, CloseCode::Done);
        self.endpoint.wait_idle().await;
    }

    /// Waits for the server to close the connection, and says how, if by a code of the protocol's.
    pub async fn closed(&self) -> Option<CloseCode> {
        match self.connection.closed().await {
            ConnectionError::ApplicationClosed(closed) => CloseCode::from_code(closed.error_code.into_inner()),
            _ => None,
        }
    }
}

/// A connection to a server that never opens its control stream, kept alive by its pings, so that
/// only the server's own patience can end it. Open until it is dropped or the server closes it.
pub struct Silent {
    connection: Connection,
    endpoint: Endpoint,
}

impl Silent {
    /// Waits for the server to close the connection.
    pub async fn closed(&self) {
        self.connection.closed().await;
    }

    /// Leaves as a client does that gives the join up, closing the connection at once rather than
    /// relying on the endpoint's drop to close it.
    pub async fn leave(self) {
        super::close(&self.connection, CloseCode::Done);
        self.endpoint.wait_idle().await;
    }
}

/// Connects to the server at `address` as `player` and says nothing.
pub async fn connect_silently(address: SocketAddr, player: &Credential) -> Result<Silent, Failure> {
    let failed = |_| Failure(MorkFailure::Connect);
    let endpoint = socket::open((Ipv4Addr::LOCALHOST, 0).into(), None, None, Arc::default()).map_err(failed)?;
    let mut transport = TransportConfig::default();
    transport.keep_alive_interval(Some(Duration::from_millis(500)));
    let mut config = client_config(player);
    config.transport_config(Arc::new(transport));
    let connection =
        endpoint.connect_with(config, address, SERVER_NAME).map_err(|_| Failure(MorkFailure::Connect))?.await?;
    Ok(Silent { connection, endpoint })
}

/// Says hello to the server at `address` as `player`, reads its announcement, asks for its
/// content on a control stream whose window takes `window` bytes, and reads nothing more: the
/// server's send of a payload larger than the window waits on the client.
pub async fn want_content_unread(
    address: SocketAddr,
    player: &Credential,
    window: u32,
) -> Result<AtContentStage, Failure> {
    let mut transport = TransportConfig::default();
    transport.stream_receive_window(VarInt::from_u32(window));
    let (connection, mut send, mut recv, endpoint) = hello(address, player, transport).await?;
    let mut bytes = Vec::new();
    let Message::Announce { .. } = read_message(&mut recv, &mut bytes).await? else {
        return Err(Failure(MorkFailure::Protocol));
    };
    write_message(&mut send, &Message::ContentWant, &mut bytes).await?;
    Ok(AtContentStage { connection, _streams: (send, recv), endpoint, payloads: Vec::new() })
}

/// Says hello to the server at `address` as `player`, reads its announcement, and asks for its
/// content `wants` times, reading each answer, as a client of this core asks once: it then waits,
/// joining nothing. Asking stops at the first answer that does not come.
pub async fn want_content(address: SocketAddr, player: &Credential, wants: usize) -> Result<AtContentStage, Failure> {
    let (connection, mut send, mut recv, endpoint) = hello(address, player, TransportConfig::default()).await?;
    let mut bytes = Vec::new();
    let Message::Announce { .. } = read_message(&mut recv, &mut bytes).await? else {
        return Err(Failure(MorkFailure::Protocol));
    };
    let mut payloads = Vec::new();
    for _ in 0..wants {
        if write_message(&mut send, &Message::ContentWant, &mut bytes).await.is_err() {
            break;
        }
        match read_message(&mut recv, &mut bytes).await {
            Ok(Message::SharedContent { payload }) => payloads.push(payload.len()),
            Ok(_) => return Err(Failure(MorkFailure::Protocol)),
            Err(_) => break,
        }
    }
    Ok(AtContentStage { connection, _streams: (send, recv), endpoint, payloads })
}

/// Says hello to the server at `address` as `player` and declines what it announces for `reason`,
/// telling it `detail`, as a client does that cannot play there; any reason, those this core's
/// client does not send among them. Returns once the server has ended the session.
pub async fn decline_announced(
    address: SocketAddr,
    player: &Credential,
    reason: Decline,
    detail: MorkDeclineDetail,
) -> Result<(), Failure> {
    let (connection, mut send, mut recv, _endpoint) = hello(address, player, TransportConfig::default()).await?;
    let mut bytes = Vec::new();
    let Message::Announce { .. } = read_message(&mut recv, &mut bytes).await? else {
        return Err(Failure(MorkFailure::Protocol));
    };
    write_message(&mut send, &Message::Declined { reason, detail }, &mut bytes).await?;
    send.finish().map_err(|_| Failure(MorkFailure::Transport))?;
    connection.closed().await;
    Ok(())
}

/// A session whose link has died: its peer vanished without a word, and what the server sends it
/// goes nowhere. Open until it is dropped, which sends no close either.
pub struct Vanished {
    _connection: Connection,
    _streams: (SendStream, RecvStream),
    _endpoint: Endpoint,
}

/// Joins the server at `address` as `player`, then goes dark: from then on the peer sends nothing
/// and reads nothing, and it never says goodbye. Only the server's own idle timeout, or a takeover,
/// ends the session. It offers no idle timeout of its own: QUIC applies the lower of the two sides',
/// which would otherwise end the server's session at quinn's default 30 s.
pub async fn join_and_vanish(address: SocketAddr, player: &Credential) -> Result<Vanished, Failure> {
    let (endpoint, link) =
        socket::open_cuttable((Ipv4Addr::LOCALHOST, 0).into()).map_err(|_| Failure(MorkFailure::Connect))?;
    let mut transport = TransportConfig::default();
    transport.max_idle_timeout(None);
    let welcomed = welcome_on(endpoint, address, player, transport).await?;
    link.cut();
    Ok(Vanished {
        _connection: welcomed.connection,
        _streams: (welcomed.send, welcomed.recv),
        _endpoint: welcomed.endpoint,
    })
}

/// A session past its welcome, its control stream not read again.
struct Welcomed {
    connection: Connection,
    send: SendStream,
    recv: RecvStream,
    endpoint: Endpoint,
    bytes: Vec<u8>,
    /// The tick the server said the client joins on.
    tick: u64,
    /// The actor the server said the player is.
    actor: u16,
}

/// Connects to the server at `address` as `player`, on a connection with `transport`, and says
/// hello: the connection, its control stream and the endpoint it is held on.
async fn hello(
    address: SocketAddr,
    player: &Credential,
    transport: TransportConfig,
) -> Result<(Connection, SendStream, RecvStream, Endpoint), Failure> {
    hello_speaking(address, player, transport, PROTOCOL_DIGEST).await
}

/// An endpoint on a free local port, over a plain socket.
fn open_endpoint() -> Result<Endpoint, Failure> {
    socket::open((Ipv4Addr::LOCALHOST, 0).into(), None, None, Arc::default()).map_err(|_| Failure(MorkFailure::Connect))
}

/// `hello`, saying it speaks the protocol of `protocol_digest`.
async fn hello_speaking(
    address: SocketAddr,
    player: &Credential,
    transport: TransportConfig,
    protocol_digest: u64,
) -> Result<(Connection, SendStream, RecvStream, Endpoint), Failure> {
    hello_on(open_endpoint()?, address, player, transport, protocol_digest).await
}

/// `hello_speaking`, on `endpoint`.
async fn hello_on(
    endpoint: Endpoint,
    address: SocketAddr,
    player: &Credential,
    mut transport: TransportConfig,
    protocol_digest: u64,
) -> Result<(Connection, SendStream, RecvStream, Endpoint), Failure> {
    // The server's idle timeout must not be what ends a misbehaving session.
    transport.keep_alive_interval(Some(Duration::from_millis(500)));
    let mut config = client_config(player);
    config.transport_config(Arc::new(transport));
    let connection =
        endpoint.connect_with(config, address, SERVER_NAME).map_err(|_| Failure(MorkFailure::Connect))?.await?;
    let (mut send, recv) = connection.open_bi().await?;
    write_message(&mut send, &Message::Hello { protocol_digest }, &mut Vec::new()).await?;
    Ok((connection, send, recv, endpoint))
}

/// Says hello to the server at `address` as `player`, speaking the protocol of `protocol_digest`,
/// on a control stream whose receive window is closed: the server can send it nothing, neither an
/// announcement nor a decline, and only its own patience ends the connection.
pub async fn hello_taking_nothing(
    address: SocketAddr,
    player: &Credential,
    protocol_digest: u64,
) -> Result<AtContentStage, Failure> {
    let mut transport = TransportConfig::default();
    transport.stream_receive_window(VarInt::from_u32(0));
    let (connection, send, recv, endpoint) = hello_speaking(address, player, transport, protocol_digest).await?;
    Ok(AtContentStage { connection, _streams: (send, recv), endpoint, payloads: Vec::new() })
}

/// Says hello and joins the server at `address` as `player`, on a connection with `transport`.
async fn welcome(address: SocketAddr, player: &Credential, transport: TransportConfig) -> Result<Welcomed, Failure> {
    welcome_on(open_endpoint()?, address, player, transport).await
}

/// `welcome`, on `endpoint`.
async fn welcome_on(
    endpoint: Endpoint,
    address: SocketAddr,
    player: &Credential,
    transport: TransportConfig,
) -> Result<Welcomed, Failure> {
    let mut announced = announce_on(endpoint, address, player, transport).await?;
    announced.ask_to_join().await?;
    announced.welcomed().await
}

/// A client of a load: it asks and moves as a player's does, and makes nothing of what it is sent,
/// so that a server is measured beside clients that cost little. It is past the server's
/// announcement and has not asked for a place, so that several may ask at once.
pub struct Announced {
    connection: Connection,
    send: SendStream,
    recv: RecvStream,
    endpoint: Endpoint,
    bytes: Vec<u8>,
}

/// Connects to the server at `address` as `player` and waits for its announcement.
pub async fn announce(address: SocketAddr, player: &Credential) -> Result<Announced, Failure> {
    announce_on(open_endpoint()?, address, player, TransportConfig::default()).await
}

async fn announce_on(
    endpoint: Endpoint,
    address: SocketAddr,
    player: &Credential,
    transport: TransportConfig,
) -> Result<Announced, Failure> {
    let (connection, send, mut recv, endpoint) =
        hello_on(endpoint, address, player, transport, PROTOCOL_DIGEST).await?;
    let mut bytes = Vec::new();
    let Message::Announce { .. } = read_message(&mut recv, &mut bytes).await? else {
        return Err(Failure(MorkFailure::Protocol));
    };
    Ok(Announced { connection, send, recv, endpoint, bytes })
}

impl Announced {
    /// Asks for a place.
    pub async fn ask_to_join(&mut self) -> Result<(), Failure> {
        write_message(&mut self.send, &Message::Join, &mut self.bytes).await.map(drop)
    }

    /// The session the server admits, once `ask_to_join` asked for it: its halves, each for a
    /// task of its own.
    pub async fn joined(self) -> Result<Load, Failure> {
        let welcomed = self.welcomed().await?;
        let inputs = welcomed.connection.open_uni().await?;
        Ok(Load {
            joined_tick: welcomed.tick,
            asks: Writes { stream: welcomed.send, bytes: welcomed.bytes },
            answers: Reads { stream: welcomed.recv, bytes: Vec::new() },
            inputs: Writes { stream: inputs, bytes: Vec::new() },
            told: Told { connection: welcomed.connection, actor: welcomed.actor, _endpoint: welcomed.endpoint },
        })
    }

    async fn welcomed(mut self) -> Result<Welcomed, Failure> {
        let Message::Welcome { tick, actor, .. } = read_message(&mut self.recv, &mut self.bytes).await? else {
            return Err(Failure(MorkFailure::Protocol));
        };
        let Self { connection, send, recv, endpoint, bytes } = self;
        Ok(Welcomed { connection, send, recv, endpoint, bytes, tick, actor })
    }
}

/// A load client's session.
pub struct Load {
    /// The tick the server said the client joins on.
    pub joined_tick: u64,
    /// The control stream, for wants.
    pub asks: Writes,
    /// The control stream's answers, which the server waits on unless they are read.
    pub answers: Reads,
    pub inputs: Writes,
    pub told: Told,
}

/// A stream a load client writes.
pub struct Writes {
    stream: SendStream,
    bytes: Vec<u8>,
}

impl Writes {
    pub async fn send(&mut self, message: &Message) -> Result<(), Failure> {
        write_message(&mut self.stream, message, &mut self.bytes).await.map(drop)
    }
}

/// A stream a load client reads.
pub struct Reads {
    stream: RecvStream,
    bytes: Vec<u8>,
}

impl Reads {
    pub async fn next(&mut self) -> Result<Message, Failure> {
        read_message(&mut self.stream, &mut self.bytes).await
    }
}

/// The datagrams the server tells a session by; the session lasts as long as this does.
pub struct Told {
    connection: Connection,
    /// The client's own actor.
    actor: u16,
    _endpoint: Endpoint,
}

impl Told {
    /// The header of the next tick's `Actors` with the client's own actor as the server has it, `None` once
    /// the connection has ended.
    pub async fn next_actors(&self) -> Option<(ActorsHeader, ActorState)> {
        loop {
            let datagram = self.connection.read_datagram().await.ok()?;
            if let Some((header, records)) = actors_in(&datagram)
                && let Some(own) = records.actors().find(|told| told.id == self.actor)
            {
                return Some((header, own.state));
            }
        }
    }
}

/// A welcomed session that writes its input stream as a test tells it to, bytes no client of this
/// core would send among them.
pub struct InputWriter {
    connection: Connection,
    inputs: SendStream,
    /// Held so that the control stream stays open: only the input stream misbehaves.
    _streams: (SendStream, RecvStream),
    _endpoint: Endpoint,
    /// The tick the server said the client joins on.
    pub joined_tick: u64,
    bytes: Vec<u8>,
}

/// Joins the server at `address` as `player` and opens the input stream, writing nothing on it yet.
pub async fn join_with_inputs(address: SocketAddr, player: &Credential) -> Result<InputWriter, Failure> {
    let welcomed = welcome(address, player, TransportConfig::default()).await?;
    let inputs = welcomed.connection.open_uni().await?;
    Ok(InputWriter {
        connection: welcomed.connection,
        inputs,
        _streams: (welcomed.send, welcomed.recv),
        _endpoint: welcomed.endpoint,
        joined_tick: welcomed.tick,
        bytes: welcomed.bytes,
    })
}

impl InputWriter {
    /// Writes `message` on the input stream, whatever it is.
    pub async fn send(&mut self, message: &Message) -> Result<(), Failure> {
        write_message(&mut self.inputs, message, &mut self.bytes).await.map(drop)
    }

    /// Writes `bytes` on the input stream as they are.
    pub async fn send_bytes(&mut self, bytes: &[u8]) -> Result<(), Failure> {
        self.inputs.write_all(bytes).await?;
        Ok(())
    }

    /// Ends the input stream as a stream ends when its writer is done.
    pub fn finish(&mut self) -> Result<(), Failure> {
        self.inputs.finish()?;
        Ok(())
    }

    /// Abandons the input stream, as a writer does that gives up on it.
    pub fn reset(&mut self) -> Result<(), Failure> {
        self.inputs.reset(VarInt::from_u32(0))?;
        Ok(())
    }

    /// The `applied_seq` of the next `Actors` the server sends, from which a test reads what of
    /// its inputs the sim took. `None` once the connection has ended.
    pub async fn next_applied_seq(&self) -> Option<u32> {
        loop {
            let datagram = self.connection.read_datagram().await.ok()?;
            if let Some((header, _)) = actors_in(&datagram) {
                return Some(header.applied_seq);
            }
        }
    }

    /// How the server closed the session, waiting for it to.
    pub async fn closed_with(&self) -> Option<CloseCode> {
        match self.connection.closed().await {
            ConnectionError::ApplicationClosed(closed) => CloseCode::from_code(closed.error_code.into_inner()),
            _ => None,
        }
    }
}
