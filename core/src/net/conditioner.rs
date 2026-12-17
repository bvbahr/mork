//! The link conditioner: a socket wrapper that delays and discards the datagrams an endpoint
//! sends, so tests and playtests can run a real session over a bad link. Conditions apply to the
//! sending side; a link with both endpoints conditioned has the sum of their latencies as its
//! round trip, and each direction its own loss.
//!
//! The dice are seeded, so a scenario that fails can be run again with the same loss pattern,
//! though thread timing still decides which datagram meets which die.

use std::collections::VecDeque;
use std::io::{self, IoSliceMut};
use std::net::{IpAddr, SocketAddr};
use std::num::NonZeroU32;
use std::pin::Pin;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::Duration;

use quinn::udp::{EcnCodepoint, RecvMeta, Transmit};
use quinn::{AsyncUdpSocket, UdpPoller};
use tokio::sync::Notify;
use tokio::time::{Instant, sleep_until};

use super::counters::LinkCounters;

/// Datagrams that may wait out their latency at once; more than this is a link no real one resembles,
/// and the surplus is dropped like a full router queue. Their payload slots are made when the
/// conditioned socket is, and no datagram is copied into a new allocation after that.
const DELAY_QUEUE_SLOTS: usize = 4096;
/// The payload a slot holds: past the largest UDP payload quinn sends by default (1452); a larger
/// datagram is dropped, and counted so.
const SLOT_BYTES: usize = 1536;

pub const MAX_LATENCY: Duration = Duration::from_secs(10);

/// How long a full bandwidth queue takes to drain at its rate unless asked otherwise: a router's
/// buffer of about a round trip.
const QUEUE_DELAY_MS: u32 = 100;
/// The least the bandwidth queue holds, whatever the rate: a few full datagrams, so a slow link still
/// admits one. It makes the queue longer than asked below 480 kbit/s at 100 ms (160 ms at 300).
const QUEUE_FLOOR_BYTES: u128 = 6_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinkConditions {
    /// Added to every datagram this endpoint sends.
    pub latency: Duration,
    /// The chance, 0 to 1, that a datagram this endpoint sends is discarded.
    pub loss: f64,
    pub seed: u64,
    /// The most this endpoint sends, in kilobits a second (1000 bits); what exceeds it waits in a queue
    /// of fixed size and is dropped when that is full. `None` is unlimited.
    pub rate_kbit: Option<NonZeroU32>,
    /// How long, in milliseconds at the rate, the queue behind the limit holds before it drops; `None` is
    /// 100. A floor of 6000 bytes applies.
    pub queue_ms: Option<NonZeroU32>,
}

impl LinkConditions {
    pub fn new(latency: Duration, loss: f64, seed: u64) -> Option<Self> {
        let conditions = Self { latency, loss, seed, rate_kbit: None, queue_ms: None };
        conditions.is_valid().then_some(conditions)
    }

    /// These conditions with a bandwidth limit; 0 lifts it.
    #[must_use]
    pub fn with_rate_kbit(self, kbit_per_s: u32) -> Self {
        Self { rate_kbit: NonZeroU32::new(kbit_per_s), ..self }
    }

    /// These conditions with a queue of `ms` milliseconds at the rate; 0 is the default.
    #[must_use]
    pub fn with_queue_ms(self, ms: u32) -> Self {
        Self { queue_ms: NonZeroU32::new(ms), ..self }
    }

    pub fn is_valid(&self) -> bool {
        self.latency <= MAX_LATENCY && (0.0..=1.0).contains(&self.loss)
    }

    pub fn is_clean(&self) -> bool {
        self.latency.is_zero() && self.loss == 0.0 && self.rate_kbit.is_none()
    }
}

const NANOS: u128 = 1_000_000_000;

/// A bandwidth bottleneck: a serialized transmitter that sends `bytes_per_s` bytes a second, with a
/// bounded backlog of `queue_bytes` waiting for it. The backlog is a count, not storage: the
/// datagrams wait in the delay queue, whose slots are fixed.
#[derive(Debug)]
struct Bottleneck {
    bytes_per_s: u128,
    queue_bytes: u128,
    /// When the transmitter has sent everything admitted so far.
    free_at: Instant,
}

impl Bottleneck {
    fn new(kbit_per_s: NonZeroU32, queue_ms: Option<NonZeroU32>, now: Instant) -> Self {
        let bytes_per_s = u128::from(kbit_per_s.get()) * 125;
        let queue_ms = u128::from(queue_ms.map_or(QUEUE_DELAY_MS, NonZeroU32::get));
        let queue_bytes = (bytes_per_s * queue_ms / 1000).max(QUEUE_FLOOR_BYTES);
        Self { bytes_per_s, queue_bytes, free_at: now }
    }

    /// When the last byte of a datagram of `bytes` offered at `now` has been sent, or `None` when
    /// the backlog and the datagram would exceed the queue and the datagram is dropped. The
    /// backlog's byte-time (nanoseconds times bytes a second) is compared with the queue's whole,
    /// and the transmission time is rounded up, so the rate is never exceeded.
    fn admit(&mut self, now: Instant, bytes: usize) -> Option<Instant> {
        let bytes = bytes as u128;
        let backlog = self.free_at.saturating_duration_since(now).as_nanos();
        if backlog * self.bytes_per_s + bytes * NANOS > self.queue_bytes * NANOS {
            return None;
        }
        let nanos = (bytes * NANOS).div_ceil(self.bytes_per_s);
        self.free_at = self.free_at.max(now) + Duration::from_nanos(u64::try_from(nanos).unwrap_or(u64::MAX));
        Some(self.free_at)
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

#[derive(Debug)]
struct Delayed {
    due: Instant,
    destination: SocketAddr,
    ecn: Option<EcnCodepoint>,
    src_ip: Option<IpAddr>,
    slot: Box<[u8]>,
    len: usize,
}

/// The datagrams waiting out their time, in due order (latency is constant and the transmitter is
/// serial), and the payload slots not holding one. Both are sized when the socket is made: a datagram
/// takes a free slot and the slot comes back when it has been sent, so admission and delivery
/// allocate nothing.
#[derive(Debug)]
struct Wire {
    free: Vec<Box<[u8]>>,
    waiting: VecDeque<Delayed>,
}

impl Wire {
    fn new(slots: usize) -> Self {
        Self {
            free: (0..slots).map(|_| vec![0; SLOT_BYTES].into_boxed_slice()).collect(),
            waiting: VecDeque::with_capacity(slots),
        }
    }

    /// Keeps a copy of `transmit` to send at `due`, or says there is no slot for it.
    fn admit(&mut self, due: Instant, transmit: &Transmit) -> bool {
        let len = transmit.contents.len();
        if len > SLOT_BYTES {
            return false;
        }
        let Some(mut slot) = self.free.pop() else {
            return false;
        };
        slot[..len].copy_from_slice(transmit.contents);
        self.waiting.push_back(Delayed {
            due,
            destination: transmit.destination,
            ecn: transmit.ecn,
            src_ip: transmit.src_ip,
            slot,
            len,
        });
        true
    }

    fn next(&mut self) -> Option<Delayed> {
        self.waiting.pop_front()
    }

    fn release(&mut self, slot: Box<[u8]>) {
        self.free.push(slot);
    }
}

#[derive(Debug)]
struct Delay {
    wire: Mutex<Wire>,
    /// Woken when a datagram is admitted to an empty wire.
    wake: Notify,
    /// Set when the conditioned socket is dropped: the delivery task ends once the wire is empty,
    /// which frees the inner socket and the slots.
    closed: AtomicBool,
}

/// Sends each delayed datagram when its time comes, and returns when the wire is empty and closed.
async fn deliver(inner: Arc<dyn AsyncUdpSocket>, delay: Arc<Delay>) {
    loop {
        // `closed` is read under the wire's lock: a datagram admitted before the close is then on the
        // wire here, so an empty wire seen with `closed` set has nothing left to send.
        let (next, closed) = {
            let mut wire = delay.wire.lock().unwrap_or_else(PoisonError::into_inner);
            (wire.next(), delay.closed.load(Acquire))
        };
        let Some(datagram) = next else {
            if closed {
                return;
            }
            // A wake sent before this wait is kept, so a close between the check and here is not missed.
            delay.wake.notified().await;
            continue;
        };
        sleep_until(datagram.due).await;
        // A socket that is not ready loses the datagram, as a real link would.
        let _ = inner.try_send(&Transmit {
            destination: datagram.destination,
            ecn: datagram.ecn,
            contents: &datagram.slot[..datagram.len],
            segment_size: None,
            src_ip: datagram.src_ip,
        });
        delay.wire.lock().unwrap_or_else(PoisonError::into_inner).release(datagram.slot);
    }
}

#[derive(Debug)]
pub(super) struct ConditionedSocket {
    inner: Arc<dyn AsyncUdpSocket>,
    counters: Arc<LinkCounters>,
    dice: Dice,
    latency: Duration,
    bottleneck: Option<Mutex<Bottleneck>>,
    delay: Arc<Delay>,
}

impl Drop for ConditionedSocket {
    fn drop(&mut self) {
        self.delay.closed.store(true, Release);
        self.delay.wake.notify_one();
    }
}

impl ConditionedSocket {
    /// Must be called inside the runtime, which runs the delivery task.
    pub(super) fn new(inner: Arc<dyn AsyncUdpSocket>, counters: Arc<LinkCounters>, conditions: LinkConditions) -> Self {
        let delay = Arc::new(Delay {
            wire: Mutex::new(Wire::new(DELAY_QUEUE_SLOTS)),
            wake: Notify::new(),
            closed: AtomicBool::new(false),
        });
        tokio::spawn(deliver(inner.clone(), delay.clone()));
        Self {
            inner,
            counters,
            dice: Dice::new(conditions.seed, conditions.loss),
            latency: conditions.latency,
            bottleneck: conditions
                .rate_kbit
                .map(|rate| Mutex::new(Bottleneck::new(rate, conditions.queue_ms, Instant::now()))),
            delay,
        }
    }

    /// Sends `transmit`, offered at `now`, after the limit and the latency; drops it when the
    /// queue behind the limit or the wire is full.
    fn offer(&self, now: Instant, transmit: &Transmit) {
        let sent_at = match &self.bottleneck {
            None => now,
            Some(bottleneck) => {
                let admitted =
                    bottleneck.lock().unwrap_or_else(PoisonError::into_inner).admit(now, transmit.contents.len());
                let Some(sent_at) = admitted else {
                    self.counters.count_tail_dropped();
                    return;
                };
                sent_at
            }
        };
        if !self.delay.wire.lock().unwrap_or_else(PoisonError::into_inner).admit(sent_at + self.latency, transmit) {
            self.counters.count_dropped();
            return;
        }
        self.delay.wake.notify_one();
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
        if self.latency.is_zero() && self.bottleneck.is_none() {
            return self.inner.try_send(transmit);
        }
        self.offer(Instant::now(), transmit);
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
    use quinn::Runtime;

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

    const DATAGRAM: usize = 1200;

    /// The instant the synthetic ones are counted from.
    fn anchor() -> Instant {
        Instant::now() // wall: synthetic
    }

    fn bottleneck(kbit: u32, now: Instant) -> Bottleneck {
        Bottleneck::new(NonZeroU32::new(kbit).expect("a rate"), None, now)
    }

    #[test]
    fn an_overloaded_bottleneck_sends_at_its_rate() {
        let start = anchor();
        let mut link = bottleneck(500, start);
        // Offered four times the rate for ten seconds, a datagram every 4.8 ms.
        let mut sent = Vec::new();
        for step in 0..2_083u32 {
            let now = start + Duration::from_micros(4_800) * step;
            if let Some(done) = link.admit(now, DATAGRAM) {
                sent.push(done);
            }
        }
        let window = Duration::from_secs(10);
        let sent_in_window = sent.iter().filter(|done| **done <= start + window).count();
        let bytes = sent_in_window * DATAGRAM;
        assert!(bytes.abs_diff(625_000) <= DATAGRAM, "{bytes} B sent in 10 s at 500 kbit/s");
        // Back to back: each leaves a datagram's transmission time after the one before.
        assert!(sent.windows(2).all(|pair| pair[1] - pair[0] == Duration::from_micros(19_200)));
    }

    #[test]
    fn the_queue_holds_its_bound_and_drops_the_rest() {
        let start = anchor();
        let mut link = bottleneck(500, start);
        // 100 ms at 62.5 kB/s is 6250 bytes: five datagrams of 1200 fit, a sixth does not.
        let admitted = (0..20).filter(|_| link.admit(start, DATAGRAM).is_some()).count();
        assert_eq!(admitted, 5);
        // The queue is never above its bound at any offer, however the datagrams come.
        for step in 0..1_000u32 {
            let now = start + Duration::from_micros(700) * step;
            link.admit(now, DATAGRAM);
            let queued = (link.free_at.max(now) - now).as_micros() * 62_500 / 1_000_000;
            assert!(queued <= link.queue_bytes, "{queued} bytes queued");
        }
    }

    #[test]
    fn the_queue_floor_holds_five_datagrams_at_300_kbit_and_a_deeper_queue_more() {
        let start = anchor();
        let mut link = bottleneck(300, start);
        // 100 ms at 37.5 kB/s is 3750 bytes, below the floor: 6000 bytes, which is 160 ms.
        assert_eq!(link.queue_bytes, 6_000);
        let admitted = (0..20).filter(|_| link.admit(start, DATAGRAM).is_some()).count();
        assert_eq!(admitted, 5);
        assert_eq!(link.free_at - start, Duration::from_millis(160));
        // 250 ms at 62.5 kB/s is 15 625 bytes: thirteen datagrams of 1200.
        let mut deep = Bottleneck::new(NonZeroU32::new(500).expect("a rate"), NonZeroU32::new(250), start);
        assert_eq!(deep.queue_bytes, 15_625);
        assert_eq!((0..20).filter(|_| deep.admit(start, DATAGRAM).is_some()).count(), 13);
    }

    #[test]
    fn a_transmission_time_is_rounded_up_so_the_rate_is_not_exceeded() {
        let start = anchor();
        // 1 byte at 1000 bytes a second is exactly a millisecond; 1 byte at 3 kB/s is 333 333.33 ns.
        let mut third = Bottleneck::new(NonZeroU32::new(24).expect("a rate"), None, start);
        assert_eq!(third.admit(start, 1), Some(start + Duration::from_nanos(333_334)));
    }

    #[test]
    fn the_wire_reuses_its_slots_and_allocates_nothing_in_steady_state() {
        let mut wire = Wire::new(4);
        let start = anchor();
        let destination = "127.0.0.1:9".parse().expect("address");
        let payload = [7u8; DATAGRAM];
        let transmit = Transmit { destination, ecn: None, contents: &payload, segment_size: None, src_ip: None };
        let before = mork_test_support::thread_allocations();
        for round in 0..50u32 {
            let due = start + Duration::from_millis(u64::from(round));
            // All four slots in use, a fifth refused, then all four back.
            assert!((0..4).all(|_| wire.admit(due, &transmit)));
            assert!(!wire.admit(due, &transmit), "a fifth datagram found a slot");
            while let Some(datagram) = wire.next() {
                assert_eq!(&datagram.slot[..datagram.len], &payload[..]);
                wire.release(datagram.slot);
            }
        }
        assert_eq!(mork_test_support::thread_allocations() - before, 0, "the wire allocated");
        assert!(!wire.admit(start, &Transmit { contents: &[0; SLOT_BYTES + 1], ..transmit }), "an oversized datagram");
    }

    #[test]
    fn a_slow_link_still_admits_a_datagram_and_an_idle_one_forgets_its_queue() {
        let start = anchor();
        let mut slow = bottleneck(8, start);
        assert!(slow.admit(start, DATAGRAM).is_some());
        let mut link = bottleneck(500, start);
        assert!(link.admit(start, DATAGRAM).is_some());
        // A second later nothing waits: a datagram leaves one transmission time after it came.
        let later = start + Duration::from_secs(1);
        assert_eq!(link.admit(later, DATAGRAM), Some(later + Duration::from_micros(19_200)));
    }

    #[tokio::test]
    async fn a_full_bandwidth_queue_drops_and_counts() {
        let receiver = std::net::UdpSocket::bind("127.0.0.1:0").expect("bind");
        let destination = receiver.local_addr().expect("address");
        let sender = std::net::UdpSocket::bind("127.0.0.1:0").expect("bind");
        let inner = quinn::TokioRuntime.wrap_udp_socket(sender).expect("wrap");
        let counters = Arc::new(LinkCounters::default());
        let conditions = LinkConditions::new(Duration::ZERO, 0.0, 1).expect("valid").with_rate_kbit(500);
        let socket = ConditionedSocket::new(inner, counters.clone(), conditions);
        let payload = [7u8; DATAGRAM];
        // Twenty offered at one instant, so no time passes for the queue to drain: five fit.
        let now = anchor();
        for _ in 0..20 {
            let transmit = Transmit { destination, ecn: None, contents: &payload, segment_size: None, src_ip: None };
            socket.offer(now, &transmit);
        }
        let stats = counters.snapshot();
        assert_eq!(stats.datagrams_tail_dropped, 15, "{stats:?}");
        assert_eq!(stats.datagrams_dropped, stats.datagrams_tail_dropped);
    }

    #[tokio::test]
    async fn a_dropped_socket_ends_its_delivery_task_and_frees_its_pool() {
        let receiver = std::net::UdpSocket::bind("127.0.0.1:0").expect("bind");
        let destination = receiver.local_addr().expect("address");
        let counters = Arc::new(LinkCounters::default());
        let conditions = LinkConditions::new(Duration::from_millis(5), 0.0, 1).expect("valid");
        let payload = [7u8; DATAGRAM];
        let mut pools = Vec::new();
        for attempt in 0..50 {
            let sender = std::net::UdpSocket::bind("127.0.0.1:0").expect("bind");
            let inner = quinn::TokioRuntime.wrap_udp_socket(sender).expect("wrap");
            let socket = ConditionedSocket::new(inner.clone(), counters.clone(), conditions);
            // Some sockets close with a datagram still waiting out its latency: it is sent first.
            if attempt % 2 == 0 {
                let transmit =
                    Transmit { destination, ecn: None, contents: &payload, segment_size: None, src_ip: None };
                socket.offer(anchor(), &transmit);
            }
            pools.push((Arc::downgrade(&socket.delay), Arc::downgrade(&inner)));
        }
        // Each task holds its pool and its socket until it ends; the sockets are gone with it.
        // wall: guard
        tokio::time::timeout(Duration::from_secs(30), async {
            while pools.iter().any(|(delay, inner)| delay.strong_count() + inner.strong_count() > 0) {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("every delivery task ended and freed its pool and socket");
    }

    #[test]
    fn conditions_outside_their_range_are_refused() {
        assert!(LinkConditions::new(Duration::from_millis(50), 0.1, 0).is_some());
        assert!(LinkConditions::new(Duration::ZERO, 1.5, 0).is_none());
        assert!(LinkConditions::new(Duration::ZERO, f64::NAN, 0).is_none());
        assert!(LinkConditions::new(MAX_LATENCY + Duration::from_secs(1), 0.0, 0).is_none());
    }
}
