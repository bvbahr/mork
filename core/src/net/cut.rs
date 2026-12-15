//! A socket whose link a test can cut, as a dead link is: from then on nothing leaves it and nothing
//! reaches the endpoint, yet it stays bound, so that the peer's sends meet no ICMP unreachable,
//! which would end the connection early.

use std::io::{self, IoSliceMut};
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, ready};

use quinn::udp::{RecvMeta, Transmit};
use quinn::{AsyncUdpSocket, UdpPoller};

/// Cuts the link of the socket it was made with.
#[derive(Clone, Debug, Default)]
pub(super) struct Cut(Arc<AtomicBool>);

impl Cut {
    pub(super) fn cut(&self) {
        self.0.store(true, Ordering::Release);
    }

    fn is_cut(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

#[derive(Debug)]
pub(super) struct CuttableSocket {
    inner: Arc<dyn AsyncUdpSocket>,
    cut: Cut,
}

impl CuttableSocket {
    pub(super) fn new(inner: Arc<dyn AsyncUdpSocket>, cut: Cut) -> Self {
        Self { inner, cut }
    }
}

impl AsyncUdpSocket for CuttableSocket {
    fn create_io_poller(self: Arc<Self>) -> Pin<Box<dyn UdpPoller>> {
        self.inner.clone().create_io_poller()
    }

    /// Succeeds and goes nowhere once cut.
    fn try_send(&self, transmit: &Transmit) -> io::Result<()> {
        if self.cut.is_cut() {
            return Ok(());
        }
        self.inner.try_send(transmit)
    }

    /// Reads and discards what arrives once cut, so that the kernel's buffer does not fill.
    fn poll_recv(
        &self,
        cx: &mut Context,
        buffers: &mut [IoSliceMut<'_>],
        meta: &mut [RecvMeta],
    ) -> Poll<io::Result<usize>> {
        loop {
            let received = ready!(self.inner.poll_recv(cx, buffers, meta))?;
            if !self.cut.is_cut() {
                return Poll::Ready(Ok(received));
            }
        }
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.inner.local_addr()
    }

    fn max_transmit_segments(&self) -> usize {
        self.inner.max_transmit_segments()
    }

    fn max_receive_segments(&self) -> usize {
        self.inner.max_receive_segments()
    }

    fn may_fragment(&self) -> bool {
        self.inner.may_fragment()
    }
}
