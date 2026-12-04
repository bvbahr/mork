//! QUIC endpoints over UDP sockets.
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
use quinn::{AsyncUdpSocket, Endpoint, EndpointConfig, ServerConfig, TokioRuntime, UdpPoller};

const PLAIN_UDP_VAR: &str = "MORK_PLAIN_UDP";

fn use_plain_sockets() -> bool {
    std::env::var_os(PLAIN_UDP_VAR).is_some()
}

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
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => continue,
                Err(error) => return Poll::Ready(Err(error)),
            }
        }
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.io.local_addr()
    }
}

fn plain_endpoint(address: SocketAddr, server_config: Option<ServerConfig>) -> io::Result<Endpoint> {
    let socket = UdpSocket::bind(address)?;
    socket.set_nonblocking(true)?;
    let io = tokio::net::UdpSocket::from_std(socket)?;
    Endpoint::new_with_abstract_socket(
        EndpointConfig::default(),
        server_config,
        Arc::new(PlainUdpSocket { io }),
        Arc::new(TokioRuntime),
    )
}

/// Must be called inside the runtime.
pub fn client(address: SocketAddr) -> io::Result<Endpoint> {
    if use_plain_sockets() {
        plain_endpoint(address, None)
    } else {
        Endpoint::client(address)
    }
}

/// Must be called inside the runtime.
pub fn server(config: ServerConfig, address: SocketAddr) -> io::Result<Endpoint> {
    if use_plain_sockets() {
        plain_endpoint(address, Some(config))
    } else {
        Endpoint::server(config, address)
    }
}
