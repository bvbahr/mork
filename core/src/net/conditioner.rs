//! The link conditioner: a socket wrapper that delays and discards the datagrams an endpoint
//! sends, so tests and playtests can run a real session over a bad link. Conditions apply to the
//! sending side; a link with both endpoints conditioned has the sum of their latencies as its
//! round trip, and each direction its own loss.
//!
//! The dice are seeded, so a scenario that fails can be run again with the same loss pattern,
//! though thread timing still decides which datagram meets which die.

use std::io::{self, IoSliceMut};
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::Relaxed;
use std::task::{Context, Poll};
use std::time::Duration;

use quinn::udp::{EcnCodepoint, RecvMeta, Transmit};
use quinn::{AsyncUdpSocket, UdpPoller};
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep_until};

use super::counters::LinkCounters;

/// Datagrams that may wait out their latency at once; more than this is a link no real one resembles,
/// and the surplus is dropped like a full router queue.
const DELAY_QUEUE_SLOTS: usize = 8192;

pub const MAX_LATENCY: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinkConditions {
    /// Added to every datagram this endpoint sends.
    pub latency: Duration,
    /// The chance, 0 to 1, that a datagram this endpoint sends is discarded.
    pub loss: f64,
    pub seed: u64,
}

impl LinkConditions {
    pub fn new(latency: Duration, loss: f64, seed: u64) -> Option<Self> {
        let conditions = Self { latency, loss, seed };
        conditions.is_valid().then_some(conditions)
    }

    pub fn is_valid(&self) -> bool {
        self.latency <= MAX_LATENCY && (0.0..=1.0).contains(&self.loss)
    }

    pub fn is_clean(&self) -> bool {
        self.latency.is_zero() && self.loss == 0.0
    }
}

/// splitmix64 behind an atomic counter: lock-free, and one stream per socket.
#[derive(Debug)]
struct Dice {
    state: AtomicU64,
    loss: f64,
}

impl Dice {
    const GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;

    fn new(seed: u64, loss: f64) -> Self {
        Self { state: AtomicU64::new(seed), loss }
    }

    fn drops(&self) -> bool {
        let mut z = self.state.fetch_add(Self::GAMMA, Relaxed).wrapping_add(Self::GAMMA);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        // The top 53 bits make a uniform f64 in [0, 1).
        #[allow(clippy::cast_precision_loss)]
        let roll = (z >> 11) as f64 / (1u64 << 53) as f64;
        roll < self.loss
    }
}

struct Delayed {
    due: Instant,
    destination: SocketAddr,
    ecn: Option<EcnCodepoint>,
    src_ip: Option<IpAddr>,
    payload: Vec<u8>,
}

/// Sends each delayed datagram when its time comes. Latency is constant, so due times are in queue order.
async fn deliver(inner: Arc<dyn AsyncUdpSocket>, mut queue: mpsc::Receiver<Delayed>) {
    while let Some(datagram) = queue.recv().await {
        sleep_until(datagram.due).await;
        // A socket that is not ready loses the datagram, as a real link would.
        let _ = inner.try_send(&Transmit {
            destination: datagram.destination,
            ecn: datagram.ecn,
            contents: &datagram.payload,
            segment_size: None,
            src_ip: datagram.src_ip,
        });
    }
}

#[derive(Debug)]
pub(super) struct ConditionedSocket {
    inner: Arc<dyn AsyncUdpSocket>,
    counters: Arc<LinkCounters>,
    dice: Dice,
    latency: Duration,
    delayed: mpsc::Sender<Delayed>,
}

impl ConditionedSocket {
    /// Must be called inside the runtime, which runs the delivery task.
    pub(super) fn new(inner: Arc<dyn AsyncUdpSocket>, counters: Arc<LinkCounters>, conditions: LinkConditions) -> Self {
        let (delayed, queue) = mpsc::channel(DELAY_QUEUE_SLOTS);
        tokio::spawn(deliver(inner.clone(), queue));
        Self {
            inner,
            counters,
            dice: Dice::new(conditions.seed, conditions.loss),
            latency: conditions.latency,
            delayed,
        }
    }
}

impl AsyncUdpSocket for ConditionedSocket {
    fn create_io_poller(self: Arc<Self>) -> Pin<Box<dyn UdpPoller>> {
        self.inner.clone().create_io_poller()
    }

    fn try_send(&self, transmit: &Transmit) -> io::Result<()> {
        if self.dice.drops() {
            self.counters.count_dropped();
            return Ok(());
        }
        if self.latency.is_zero() {
            return self.inner.try_send(transmit);
        }
        let datagram = Delayed {
            due: Instant::now() + self.latency,
            destination: transmit.destination,
            ecn: transmit.ecn,
            src_ip: transmit.src_ip,
            payload: transmit.contents.to_vec(),
        };
        if self.delayed.try_send(datagram).is_err() {
            self.counters.count_dropped();
        }
        Ok(())
    }

    fn poll_recv(
        &self,
        cx: &mut Context,
        buffers: &mut [IoSliceMut<'_>],
        meta: &mut [RecvMeta],
    ) -> Poll<io::Result<usize>> {
        self.inner.poll_recv(cx, buffers, meta)
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.inner.local_addr()
    }

    // One datagram per transmit: a batch would be dropped or delayed as a whole.
    fn max_transmit_segments(&self) -> usize {
        1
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
    fn loss_of_zero_never_drops_and_one_always_drops() {
        let never = Dice::new(1, 0.0);
        let always = Dice::new(1, 1.0);
        assert!((0..1000).all(|_| !never.drops()));
        assert!((0..1000).all(|_| always.drops()));
    }

    #[test]
    fn the_same_seed_gives_the_same_losses_near_the_asked_rate() {
        let run = |seed| {
            let dice = Dice::new(seed, 0.25);
            (0..10_000).map(|_| dice.drops()).collect::<Vec<_>>()
        };
        let first = run(7);
        assert_eq!(first, run(7));
        assert_ne!(first, run(8));
        let dropped = first.iter().filter(|dropped| **dropped).count();
        assert!((2300..2700).contains(&dropped), "dropped {dropped} of 10000 at 25%");
    }

    #[test]
    fn conditions_outside_their_range_are_refused() {
        assert!(LinkConditions::new(Duration::from_millis(50), 0.1, 0).is_some());
        assert!(LinkConditions::new(Duration::ZERO, 1.5, 0).is_none());
        assert!(LinkConditions::new(Duration::ZERO, f64::NAN, 0).is_none());
        assert!(LinkConditions::new(MAX_LATENCY + Duration::from_secs(1), 0.0, 0).is_none());
    }
}
