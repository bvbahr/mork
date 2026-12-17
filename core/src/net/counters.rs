//! Bandwidth counters at the UDP socket: what truly crosses the wire, headers and
//! retransmissions included. Both the server and the client read them; budgets are measured with them.

use std::io::{self, IoSliceMut};
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::Relaxed;
use std::task::{Context, Poll};

use quinn::udp::{RecvMeta, Transmit};
use quinn::{AsyncUdpSocket, UdpPoller};

/// A snapshot of a link's counters, plain data for the C API.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkLinkStats {
    pub datagrams_sent: u64,
    pub bytes_sent: u64,
    pub datagrams_received: u64,
    pub bytes_received: u64,
    /// Datagrams the link conditioner discarded before they reached the wire.
    pub datagrams_dropped: u64,
    /// Of those, the datagrams a full bandwidth queue refused (`LinkConditions::rate_kbit`).
    pub datagrams_tail_dropped: u64,
}

#[derive(Debug, Default)]
pub struct LinkCounters {
    datagrams_sent: AtomicU64,
    bytes_sent: AtomicU64,
    datagrams_received: AtomicU64,
    bytes_received: AtomicU64,
    datagrams_dropped: AtomicU64,
    datagrams_tail_dropped: AtomicU64,
}

impl LinkCounters {
    pub fn snapshot(&self) -> MorkLinkStats {
        MorkLinkStats {
            datagrams_sent: self.datagrams_sent.load(Relaxed),
            bytes_sent: self.bytes_sent.load(Relaxed),
            datagrams_received: self.datagrams_received.load(Relaxed),
            bytes_received: self.bytes_received.load(Relaxed),
            datagrams_dropped: self.datagrams_dropped.load(Relaxed),
            datagrams_tail_dropped: self.datagrams_tail_dropped.load(Relaxed),
        }
    }

    pub(super) fn count_dropped(&self) {
        self.datagrams_dropped.fetch_add(1, Relaxed);
    }

    /// A datagram the bandwidth queue refused: also one of the dropped.
    pub(super) fn count_tail_dropped(&self) {
        self.count_dropped();
        self.datagrams_tail_dropped.fetch_add(1, Relaxed);
    }

    fn count_sent(&self, datagrams: u64, bytes: u64) {
        self.datagrams_sent.fetch_add(datagrams, Relaxed);
        self.bytes_sent.fetch_add(bytes, Relaxed);
    }

    fn count_received(&self, datagrams: u64, bytes: u64) {
        self.datagrams_received.fetch_add(datagrams, Relaxed);
        self.bytes_received.fetch_add(bytes, Relaxed);
    }
}

/// Wraps a socket and counts what it sends and receives. A batched transmit (GSO) or a coalesced
/// receive (GRO) counts every datagram in it.
#[derive(Debug)]
pub(super) struct CountingSocket {
    inner: Arc<dyn AsyncUdpSocket>,
    counters: Arc<LinkCounters>,
}

impl CountingSocket {
    pub(super) fn new(inner: Arc<dyn AsyncUdpSocket>, counters: Arc<LinkCounters>) -> Self {
        Self { inner, counters }
    }
}

fn datagrams_in(len: usize, segment_size: Option<usize>) -> u64 {
    match segment_size {
        Some(size) if size > 0 => len.div_ceil(size) as u64,
        _ => 1,
    }
}

impl AsyncUdpSocket for CountingSocket {
    fn create_io_poller(self: Arc<Self>) -> Pin<Box<dyn UdpPoller>> {
        self.inner.clone().create_io_poller()
    }

    fn try_send(&self, transmit: &Transmit) -> io::Result<()> {
        self.inner.try_send(transmit)?;
        self.counters
            .count_sent(datagrams_in(transmit.contents.len(), transmit.segment_size), transmit.contents.len() as u64);
        Ok(())
    }

    fn poll_recv(
        &self,
        cx: &mut Context,
        buffers: &mut [IoSliceMut<'_>],
        meta: &mut [RecvMeta],
    ) -> Poll<io::Result<usize>> {
        let received = std::task::ready!(self.inner.poll_recv(cx, buffers, meta))?;
        for meta in &meta[..received] {
            self.counters.count_received(datagrams_in(meta.len, Some(meta.stride)), meta.len as u64);
        }
        Poll::Ready(Ok(received))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_batch_counts_each_datagram() {
        assert_eq!(datagrams_in(3000, Some(1200)), 3);
        assert_eq!(datagrams_in(1200, Some(1200)), 1);
        assert_eq!(datagrams_in(500, None), 1);
    }
}
