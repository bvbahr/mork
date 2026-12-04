//! The server side of the transport: accepts connections and speaks the control stream and the
//! tick datagrams. What the server does with a session is the server crate's business.

use std::io;
use std::net::SocketAddr;
use std::sync::Arc;

use bytes::Bytes;
use quinn::{Connection, Endpoint, Incoming, RecvStream, SendStream, VarInt};

use super::conditioner::LinkConditions;
use super::counters::LinkCounters;
use super::tls::server_config;
use super::{Failure, MorkFailure, close, read_frame, socket, write_frame};
use crate::protocol::{CloseCode, Frame, Tag};

pub struct Listener {
    endpoint: Endpoint,
    counters: Arc<LinkCounters>,
}

impl Listener {
    /// Must be called inside the runtime.
    pub fn bind(address: SocketAddr, conditions: Option<LinkConditions>) -> io::Result<Self> {
        let counters = Arc::new(LinkCounters::default());
        let endpoint = socket::open(address, Some(server_config()), conditions, counters.clone())?;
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
    /// Completes the QUIC handshake and waits for the client's control stream.
    pub async fn establish(self) -> Result<Session, Failure> {
        let connection = self.0.await?;
        let (send, recv) = connection.accept_bi().await?;
        Ok(Session { connection, send, recv })
    }
}

/// How a client's visit ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SessionEnd {
    /// The client said goodbye.
    Clean,
    /// The connection broke or the client broke the protocol.
    Lost,
}

pub struct Session {
    connection: Connection,
    send: SendStream,
    recv: RecvStream,
}

impl Session {
    /// Reads the client's `Hello` and welcomes it. `tick` is asked for only once the hello is in,
    /// so the welcome carries the tick the client really joins on.
    pub async fn greet(&mut self, tick_hz: u32, tick: impl FnOnce() -> u64) -> Result<(), Failure> {
        let hello = read_frame(&mut self.recv).await?;
        if hello.tag != Tag::Hello {
            return Err(Failure(MorkFailure::Protocol));
        }
        write_frame(&mut self.send, Frame::welcome(tick_hz, tick())).await?;
        Ok(())
    }

    pub fn ticker(&self) -> Ticker {
        Ticker(self.connection.clone())
    }

    /// Waits for the client to leave, then closes the connection.
    pub async fn until_end(mut self) -> SessionEnd {
        let (end, code) = match read_frame(&mut self.recv).await {
            Ok(frame) if frame.tag == Tag::Bye => (SessionEnd::Clean, CloseCode::Done),
            _ => (SessionEnd::Lost, CloseCode::Violation),
        };
        close(&self.connection, code);
        end
    }
}

/// Sends tick datagrams to one client.
#[derive(Clone)]
pub struct Ticker(Connection);

impl Ticker {
    /// False once the connection is gone, so the caller can forget it.
    pub fn send(&self, tick: u64) -> bool {
        let datagram = Bytes::copy_from_slice(&Frame::tick(tick).encode());
        self.0.send_datagram(datagram).is_ok()
    }
}
