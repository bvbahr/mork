//! QUIC endpoints over UDP sockets, layered: the OS socket, the bandwidth counters, then the
//! link conditioner when asked for, so the counters see what the wire sees.
//!
//! quinn's own socket layer turns on ECN and packet-info options and fails if the OS refuses
//! one. Wine does not implement them on Windows sockets, so with `MORK_PLAIN_UDP` set the
//! endpoints use plain datagram sockets instead: no ECN, no GSO, no destination addresses.
//! Real Windows takes the default path.

use std::io::{self, IoSliceMut};
use std::net::{SocketAddr, UdpSocket};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, ready};

use quinn::udp::{RecvMeta, Transmit};
use quinn::{AsyncUdpSocket, Endpoint, EndpointConfig, Runtime, ServerConfig, TokioRuntime, UdpPoller};

use super::conditioner::{ConditionedSocket, LinkConditions};
use super::counters::{CountingSocket, LinkCounters};
#[cfg(feature = "test-hooks")]
use super::cut::{Cut, CuttableSocket};

const PLAIN_UDP_VAR: &str = "MORK_PLAIN_UDP";

#[derive(Debug)]
struct PlainUdpSocket {
    io: tokio::net::UdpSocket,
}

#[derive(Debug)]
struct WritablePoller(Arc<PlainUdpSocket>);

impl UdpPoller for WritablePoller {
    fn poll_writable(self: Pin<&mut Self>, cx: &mut Context) -> Poll<io::Result<()>> {
        self.0.io.poll_send_ready(cx)
    }
}

impl AsyncUdpSocket for PlainUdpSocket {
    fn create_io_poller(self: Arc<Self>) -> Pin<Box<dyn UdpPoller>> {
        Box::pin(WritablePoller(self))
    }

    fn try_send(&self, transmit: &Transmit) -> io::Result<()> {
        self.io.try_send_to(transmit.contents, transmit.destination).map(|_| ())
    }

    fn poll_recv(
        &self,
        cx: &mut Context,
        buffers: &mut [IoSliceMut<'_>],
        meta: &mut [RecvMeta],
    ) -> Poll<io::Result<usize>> {
        loop {
            ready!(self.io.poll_recv_ready(cx))?;
            match self.io.try_recv_from(&mut buffers[0]) {
                Ok((len, addr)) => {
                    meta[0] = RecvMeta { addr, len, stride: len, ecn: None, dst_ip: None };
                    return Poll::Ready(Ok(1));
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                Err(error) => return Poll::Ready(Err(error)),
            }
        }
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.io.local_addr()
    }
}

fn plain_socket(socket: UdpSocket) -> io::Result<Arc<dyn AsyncUdpSocket>> {
    socket.set_nonblocking(true)?;
    Ok(Arc::new(PlainUdpSocket { io: tokio::net::UdpSocket::from_std(socket)? }))
}

/// Opens an endpoint on `address`; a server config makes it accept connections. Must be called
/// inside the runtime. `counters` counts the endpoint's traffic from the first datagram.
pub fn open(
    address: SocketAddr,
    server_config: Option<ServerConfig>,
    conditions: Option<LinkConditions>,
    counters: Arc<LinkCounters>,
) -> io::Result<Endpoint> {
    let mut socket = os_socket(address, counters.clone())?;
    if let Some(conditions) = conditions.filter(|conditions| !conditions.is_clean()) {
        socket = Arc::new(ConditionedSocket::new(socket, counters, conditions));
    }
    endpoint_on(socket, server_config)
}

/// Opens a client endpoint on `address` whose link the returned `Cut` can cut. Must be called
/// inside the runtime.
#[cfg(feature = "test-hooks")]
pub(super) fn open_cuttable(address: SocketAddr) -> io::Result<(Endpoint, Cut)> {
    let cut = Cut::default();
    let socket = Arc::new(CuttableSocket::new(os_socket(address, Arc::default())?, cut.clone()));
    Ok((endpoint_on(socket, None)?, cut))
}

/// The OS socket on `address`, its traffic counted by `counters`.
fn os_socket(address: SocketAddr, counters: Arc<LinkCounters>) -> io::Result<Arc<dyn AsyncUdpSocket>> {
    let socket = UdpSocket::bind(address)?;
    let socket = if std::env::var_os(PLAIN_UDP_VAR).is_some() {
        plain_socket(socket)?
    } else {
        TokioRuntime.wrap_udp_socket(socket)?
    };
    Ok(Arc::new(CountingSocket::new(socket, counters)))
}

fn endpoint_on(socket: Arc<dyn AsyncUdpSocket>, server_config: Option<ServerConfig>) -> io::Result<Endpoint> {
    Endpoint::new_with_abstract_socket(EndpointConfig::default(), server_config, socket, Arc::new(TokioRuntime))
}
