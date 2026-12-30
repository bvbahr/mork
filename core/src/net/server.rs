//! The server side of the transport: accepts connections, speaks the control stream and the tick
//! datagrams, and reads the input stream. What the server does with a session is the server crate's business.

use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use quinn::{Connection, Endpoint, Incoming, RecvStream, SendStream, VarInt};
use tokio::sync::mpsc;
use tokio::time::timeout_at;

use super::conditioner::LinkConditions;
use super::counters::LinkCounters;
use super::tls::server_config;
use super::trust::{Credential, Fingerprint};
use super::{Failure, MorkFailure, close, read_frame_if, socket, write_message};
use crate::announcement::MorkAnnouncement;
use crate::build::Build;
use crate::movement::{Action, MOVEMENT_MODES, MorkModeAdmission, MorkMovementMode, MoveInput};
use crate::protocol::{CloseCode, Decline, Message, MorkDeclineDetail, Tag, encode_shared_content_header};

pub struct Listener {
    endpoint: Endpoint,
    counters: Arc<LinkCounters>,
}

impl Listener {
    /// Listens as the server whose key `server` holds. Must be called inside the runtime.
    pub fn bind(
        address: SocketAddr,
        server: &Credential,
        conditions: Option<LinkConditions>,
        content: &crate::content::ServerConfig,
    ) -> io::Result<Self> {
        let counters = Arc::new(LinkCounters::default());
        let config = server_config(server, content);
        let endpoint = socket::open(address, Some(config), conditions, counters.clone())?;
        Ok(Self { endpoint, counters })
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.endpoint.local_addr().expect("a bound socket has an address")
    }

    pub fn link_counters(&self) -> Arc<LinkCounters> {
        self.counters.clone()
    }

    /// The next connection attempt; `None` once the listener is closed.
    pub async fn accept(&self) -> Option<Pending> {
        self.endpoint.accept().await.map(Pending)
    }

    /// Refuses new connections, ends the open ones, and waits for the endpoint to flush.
    pub async fn close(&self) {
        self.endpoint.close(VarInt::from_u32(CloseCode::Done as u32), &[]);
        self.endpoint.wait_idle().await;
    }
}

/// A connection attempt, not yet established.
pub struct Pending(Incoming);

impl Pending {
    /// Rejects before allocating a connection or starting a handshake.
    pub fn refuse(self) {
        self.0.refuse();
    }

    /// Completes the QUIC handshake, in which the client proves it holds its player's key, and
    /// waits for the client's control stream.
    pub async fn establish(self) -> Result<Session, Failure> {
        let connection = self.0.await?;
        // The server's verifier takes no client without a key it can fingerprint.
        let player = Fingerprint::of_peer(&connection).ok_or(Failure(MorkFailure::Protocol))?;
        let (send, recv) = connection.accept_bi().await?;
        Ok(Session::new(connection, player, send, recv))
    }
}

/// How long a declined client may take to acknowledge the answer before the server closes anyway.
const DECLINE_PATIENCE: Duration = Duration::from_secs(2);

/// How a client's visit ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SessionEnd {
    /// The client said goodbye.
    Clean,
    /// The join was declined, by the server at the hello, for another protocol or a full server's
    /// seats, or at the join when it has no seat, or by the client on the announcement; no place
    /// in the world was taken.
    Declined(Decline),
    /// The connection broke or the client broke the protocol.
    Lost,
    /// A later join of the same player took its place, while it played or while its join waited.
    Replaced,
}

/// What one connection has carried on the wire since its QUIC handshake, with the time base that
/// turns it into a rate. The QUIC handshake is left out: it is paid once per join, and its
/// certificates, counted in a rate, would overstate what playing costs, which is what the
/// bandwidth budget is about. The join's messages that follow it are counted: they are a few
/// hundred bytes, against the kilobytes a second of play.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Traffic {
    pub sent_bytes: u64,
    pub received_bytes: u64,
    /// How long the connection has existed since its QUIC handshake.
    pub age: Duration,
}

impl Traffic {
    /// Kilobits a second the connection has sent since its QUIC handshake; zero before it has an age.
    #[must_use]
    pub fn sent_kbit_per_s(&self) -> u64 {
        // Bits per millisecond are kilobits per second.
        let millis = u64::try_from(self.age.as_millis()).unwrap_or(u64::MAX);
        (self.sent_bytes * 8).checked_div(millis).unwrap_or(0)
    }
}

/// A connection's wire traffic since its QUIC handshake, read from quinn's own counters for it.
#[derive(Clone)]
struct Meter {
    connection: Connection,
    started: Instant,
    /// What the counters held when the QUIC handshake was done.
    handshake_sent: u64,
    handshake_received: u64,
}

impl Meter {
    /// Starts metering a connection whose QUIC handshake is done, before the join's messages.
    fn new(connection: Connection) -> Self {
        let stats = connection.stats();
        Self {
            connection,
            started: Instant::now(),
            handshake_sent: stats.udp_tx.bytes,
            handshake_received: stats.udp_rx.bytes,
        }
    }

    fn traffic(&self) -> Traffic {
        let stats = self.connection.stats();
        Traffic {
            sent_bytes: stats.udp_tx.bytes - self.handshake_sent,
            received_bytes: stats.udp_rx.bytes - self.handshake_received,
            age: self.started.elapsed(),
        }
    }
}

/// Whether a client sends messages of `tag` on its control stream: any other is a breach, refused at
/// its tag byte before its body is read, so that no client has the server buffer a message, a
/// payload of `SharedContent` among them, that it would only refuse.
fn a_client_sends(tag: Tag) -> bool {
    matches!(
        tag,
        Tag::Hello
            | Tag::Bye
            | Tag::Want
            | Tag::Unwant
            | Tag::WantColumn
            | Tag::UnwantColumn
            | Tag::Join
            | Tag::Declined
            | Tag::ContentWant
    )
}

/// The client's next message on its control stream, of a kind a client sends.
async fn read_client_message(stream: &mut RecvStream, frame: &mut Vec<u8>) -> Result<Message, Failure> {
    read_frame_if(stream, frame, a_client_sends).await?;
    Message::decode(frame).ok_or(Failure(MorkFailure::Protocol))
}

/// Messages the client may have sent before the session task gets to them.
const INBOUND_MESSAGES: usize = 64;

/// What a welcome tells a client of its seat, as `Message::Welcome` says each.
pub struct Welcome {
    pub tick_hz: u32,
    pub ramp_cap: u8,
    /// The tick the sim admitted the client on: it hears every tick after it and none before.
    pub tick: u64,
    pub terrain_seed: u64,
    pub actor: u16,
    pub input_lead_ticks: u32,
    pub stale_after_ticks: u32,
    pub expiry_ticks: u8,
    pub game_time_at_start_ms: u64,
    pub admissions: [MorkModeAdmission; MOVEMENT_MODES],
}

pub struct Session {
    connection: Connection,
    /// The key the client proved it holds, which names the player.
    player: Fingerprint,
    send: SendStream,
    /// The control stream, read by a task of its own: reading a message takes several awaits, so
    /// a caller that also waits on a timer must not be the one reading.
    inbound: mpsc::Receiver<Result<Message, Failure>>,
    meter: Meter,
    /// What a message is encoded into, kept for the next one.
    outgoing: Vec<u8>,
}

impl Session {
    fn new(connection: Connection, player: Fingerprint, send: SendStream, mut recv: RecvStream) -> Self {
        let meter = Meter::new(connection.clone());
        let (to_session, inbound) = mpsc::channel(INBOUND_MESSAGES);
        tokio::spawn(async move {
            let mut frame = Vec::new();
            loop {
                let message = read_client_message(&mut recv, &mut frame).await;
                let last = message.is_err();
                if to_session.send(message).await.is_err() || last {
                    break;
                }
            }
        });
        Self { connection, player, send, inbound, meter, outgoing: Vec::new() }
    }

    pub fn player(&self) -> Fingerprint {
        self.player
    }

    /// The client's next message on the control stream.
    pub async fn next_message(&mut self) -> Result<Message, Failure> {
        self.inbound.recv().await.unwrap_or(Err(Failure(MorkFailure::Transport)))
    }

    /// Reads the client's `Hello`, and returns the digest of the protocol it speaks.
    pub async fn receive_hello(&mut self) -> Result<u64, Failure> {
        match self.next_message().await? {
            Message::Hello { protocol_digest } => Ok(protocol_digest),
            _ => Err(Failure(MorkFailure::Protocol)),
        }
    }

    /// How many frames of stream data, and how many datagrams, the connection has put on the wire.
    #[cfg(test)]
    pub(crate) fn frames_sent(&self) -> [u64; 2] {
        let sent = self.connection.stats();
        [sent.frame_tx.stream, sent.udp_tx.datagrams]
    }

    /// Sends `message` on the control stream, and returns how many bytes it took.
    pub async fn send(&mut self, message: &Message) -> Result<usize, Failure> {
        write_message(&mut self.send, message, &mut self.outgoing).await
    }

    /// Sends the server's shared content, `payload`, as one `SharedContent` message: the fixed body
    /// written here, then the payload handed to the stream as it is, not copied per connection.
    /// Returns how many bytes the message took.
    pub async fn send_shared_content(&mut self, payload: Bytes) -> Result<usize, Failure> {
        self.outgoing.clear();
        encode_shared_content_header(&mut self.outgoing, payload.len());
        self.send.write_all(&self.outgoing).await?;
        let bytes = self.outgoing.len() + payload.len();
        self.send.write_chunk(payload).await?;
        Ok(bytes)
    }

    /// Tells the client what this server is, for it to judge before it asks to join.
    pub async fn announce(&mut self, announcement: &MorkAnnouncement) -> Result<(), Failure> {
        self.send(&Message::Announce { announcement: *announcement }).await.map(drop)
    }

    /// Welcomes the client to its seat.
    pub async fn welcome(&mut self, welcome: Welcome) -> Result<(), Failure> {
        let Welcome {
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
        } = welcome;
        let welcome = Message::Welcome {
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
        };
        self.send(&welcome).await.map(drop)
    }

    /// Tells the client why it may not join and what differed, and waits for the client to have the
    /// answer: the caller frees its connection place and then ends the connection via `end`, so
    /// the close neither overtakes the answer nor reaches the client while the place is still held.
    /// The answer's send is within `DECLINE_PATIENCE` too, and by `by` when given, the join's own
    /// bound, whichever ends first: a client that takes no bytes keeps the server no longer.
    pub async fn decline(&mut self, reason: Decline, detail: MorkDeclineDetail, by: Option<tokio::time::Instant>) {
        let told = async {
            if self.send(&Message::Declined { reason, detail }).await.is_ok() && self.send.finish().is_ok() {
                let _ = self.send.stopped().await;
            }
        };
        let patience = tokio::time::Instant::now() + DECLINE_PATIENCE;
        let _ = timeout_at(by.map_or(patience, |by| by.min(patience)), told).await;
    }

    /// The client's input stream, to be read beside the control stream.
    pub fn inputs(&self) -> Inputs {
        Inputs { connection: self.connection.clone(), stream: None, frame: Vec::new() }
    }

    pub fn ticker(&self) -> Ticker {
        Ticker { connection: self.connection.clone(), meter: self.meter.clone() }
    }

    pub fn traffic(&self) -> Traffic {
        self.meter.traffic()
    }

    /// Closes a connection whose session never got going. The tick loop's ticker holds the
    /// connection too, so only closing it, not dropping the session, stops the ticks, which the
    /// loop then notices and forgets.
    pub fn abandon(&self) {
        close(&self.connection, CloseCode::Violation);
    }

    /// Closes the connection, saying how the session ended.
    pub fn end(&self, end: SessionEnd) {
        close(&self.connection, end.code());
    }

    /// What closes the connection from outside the task that serves the session.
    pub fn closer(&self) -> Closer {
        Closer(self.connection.clone())
    }
}

impl SessionEnd {
    fn code(self) -> CloseCode {
        match self {
            Self::Clean | Self::Declined(_) => CloseCode::Done,
            Self::Lost => CloseCode::Violation,
            Self::Replaced => CloseCode::Replaced,
        }
    }
}

/// Closes a session's connection from outside the task that serves it, which needs nothing of
/// that task: whatever it waits on the connection for fails at once, a write the peer gives no
/// room for among them.
#[derive(Clone)]
pub struct Closer(Connection);

impl Closer {
    pub fn close(&self, end: SessionEnd) {
        close(&self.0, end.code());
    }
}

/// The stream a welcomed client opens for its inputs, apart from the control stream, which the
/// server stops reading while the client asks for chunks faster than it answers them.
pub struct Inputs {
    connection: Connection,
    /// `None` until the client has opened it.
    stream: Option<RecvStream>,
    /// What a message is read into, kept for the next one.
    frame: Vec<u8>,
}

impl Inputs {
    /// The client's next input, waiting first for it to open the stream. That the stream carries
    /// inputs only is held here alone. An input is read in several awaits, so a call must not be
    /// cancelled while the stream is still wanted: what it had read would be lost. Fails with
    /// `Transport` once the connection ends, and with `Protocol` for anything a stream of whole
    /// inputs cannot be: another message, refused at its tag before its body is read, an input
    /// that does not decode, or the stream's end, whether the client finished it or reset it.
    pub async fn next(&mut self) -> Result<Input, Failure> {
        let stream = match &mut self.stream {
            Some(stream) => stream,
            None => self.stream.insert(self.connection.accept_uni().await?),
        };
        read_frame_if(stream, &mut self.frame, |tag| tag == Tag::Input).await?;
        match Message::decode(&self.frame) {
            Some(Message::Input { seq, placement, tick, input, hand, build, mode }) => {
                Ok(Input { seq, placement, tick, input, hand, build, mode })
            }
            _ => Err(Failure(MorkFailure::Protocol)),
        }
    }
}

/// An input as the server reads it off the input stream: what a client's player wants for a tick,
/// as the client stamped it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Input {
    /// Counts the client's inputs from 1; the sim applies them in this order.
    pub seq: u32,
    /// The placement of the player's actor the input was made for (`Message::Input`).
    pub placement: u32,
    /// The tick the input was made for.
    pub tick: u64,
    pub input: MoveInput,
    /// The kit slot the player takes into the hand as that tick begins, if the player chose one;
    /// the server checks it against the kit before the input reaches the sim.
    pub hand: Option<u8>,
    /// The block the player breaks or places as that tick begins.
    pub build: Option<Build>,
    /// The movement mode the player asks to move in from that tick on, if it chose one; the sim
    /// grants it or denies it.
    pub mode: Option<MorkMovementMode>,
}

impl Input {
    /// Whether it carries a build or a ladder action, which the sim applies to a tick of its own: the inputs behind
    /// it wait.
    pub fn keeps_place(&self) -> bool {
        self.build.is_some() || self.input.action != Action::None
    }
}

/// Sends datagrams to one client, and can say what the connection has carried.
#[derive(Clone)]
pub struct Ticker {
    connection: Connection,
    meter: Meter,
}

impl Ticker {
    /// Sends an encoded message as a datagram; the caller encodes it once for all it tells. False
    /// once the connection is gone, so the caller can forget it. Any refused send reads as gone,
    /// one too large as well: no datagram message is larger than `MAX_DATAGRAM_BYTES`, which
    /// every connection carries whose client takes DATAGRAM frames that large, as this core's
    /// does; a client that takes less is forgotten as gone at its first full datagram.
    pub fn send(&self, datagram: Bytes) -> bool {
        self.connection.send_datagram(datagram).is_ok()
    }

    pub fn traffic(&self) -> Traffic {
        self.meter.traffic()
    }
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, UdpSocket};

    use quinn::{EndpointConfig, TokioRuntime};
    use quinn_proto::RandomConnectionIdGenerator;
    use tokio::time::timeout;

    use super::*;
    use crate::net::tls::{SERVER_NAME, client_config};
    use crate::protocol::MAX_DATAGRAM_BYTES;

    const IDLE: Duration = Duration::from_secs(5);

    /// The longest connection id QUIC allows, which the ceiling is derived for.
    const LONGEST_CID_BYTES: usize = 20;

    /// A ticker's send that quinn refuses reads as the connection gone, so the ceiling must be no
    /// more than a connection between this core's client and server carries. The client's ids are
    /// the longest, and the path has not yet grown past the least MTU, so the connection carries
    /// the ceiling exactly: a change of quinn's overheads or of the derivation shows here.
    #[tokio::test]
    async fn a_connection_carries_the_datagram_ceiling_and_limits_a_hostile_peers_credit() {
        let mut content = crate::content::tests_support::base_server();
        content.capacity.datagram_send_bytes = crate::content::min_datagram_send_bytes();
        content.capacity.stream_receive_bytes = 1024;
        content.capacity.receive_bytes = 2560;
        content.capacity.send_bytes = 512;
        let listener = Listener::bind((Ipv4Addr::LOCALHOST, 0).into(), &Credential::generate(), None, &content)
            .expect("a listener");
        let mut config = EndpointConfig::default();
        config.cid_generator(|| Box::new(RandomConnectionIdGenerator::new(LONGEST_CID_BYTES)));
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).expect("a client socket");
        let mut caller = Endpoint::new(config, None, socket, Arc::new(TokioRuntime)).expect("a client endpoint");
        caller.set_default_client_config(client_config(&Credential::generate()));
        let address = listener.local_addr();
        let (client, server) = tokio::join!(
            async { caller.connect(address, SERVER_NAME).expect("a connect").await.expect("a connection") },
            async { listener.accept().await.expect("an attempt").0.await.expect("a connection") },
        );
        assert_eq!(server.max_datagram_size(), Some(MAX_DATAGRAM_BYTES));
        assert_eq!(server.datagram_send_buffer_space(), MAX_DATAGRAM_BYTES);

        let ticker = Ticker { meter: Meter::new(server.clone()), connection: server };
        let datagram = Bytes::from(vec![7; MAX_DATAGRAM_BYTES]);
        assert!(ticker.send(datagram.clone()), "the connection is gone");
        // wall: guard
        let heard = timeout(IDLE, client.read_datagram()).await.expect("in time").expect("the datagram");
        assert_eq!(heard, datagram);
        check_hostile_credit(&client, &ticker.connection, content.capacity).await;
    }

    /// Neither end reads. Each write offers more than a full window, so the accepted prefix
    /// measures credit before any acknowledgement can replenish it on this single-thread runtime.
    async fn check_hostile_credit(
        client: &Connection,
        server: &Connection,
        cap: crate::content::ServerCapacityContent,
    ) {
        let excess = vec![0; cap.receive_bytes as usize + 1];
        let mut outbound = server.open_uni().await.expect("server stream");
        assert_eq!(outbound.write(&excess).await.expect("server send"), cap.send_bytes as usize);

        // The two protocol streams cannot exhaust more than two windows. Grant one extra
        // stream after negotiation to expose the independent connection limit.
        server.set_max_concurrent_uni_streams(2_u32.into());
        let (mut control, _answers) = client.open_bi().await.expect("control");
        let mut inputs = client.open_uni().await.expect("inputs");
        let mut extra = client.open_uni().await.expect("extra stream");
        let window = cap.stream_receive_bytes as usize;
        assert_eq!(control.write(&excess).await.expect("control send"), window);
        assert_eq!(inputs.write(&excess).await.expect("inputs send"), window);
        assert_eq!(extra.write(&excess).await.expect("aggregate credit"), cap.receive_bytes as usize - 2 * window);
    }
}
