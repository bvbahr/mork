//! Spaces one client's chunk answers so that what its connection puts on the wire stays within
//! the content's stream rate (D-CBCY4M2MH23FPM7A). An answer is charged at its size when it is
//! sent; what the connection has really sent, headers, ticks and retransmissions included, is
//! read back from the transport and trued up against those charges, so the rate holds for the
//! bytes that count and not for the ones the server guessed.

use std::time::Duration;

use tokio::time::Instant;

/// How finely tokio's timer wakes a sleeping task: a limit of the runtime.
const TIMER_GRAIN: Duration = Duration::from_millis(1);

pub(crate) struct Pacer {
    kbit_per_s: u64,
    /// When the next answer may go out.
    due: Instant,
    /// Everything charged so far, and the correction already made for the difference between it
    /// and what the wire has carried. Both only grow, so a reading that lags the sends is
    /// corrected by the next one.
    charged: u64,
    trued: i64,
}

impl Pacer {
    pub(crate) fn new(kbit_per_s: u64, now: Instant) -> Self {
        Self { kbit_per_s, due: now, charged: 0, trued: 0 }
    }

    pub(crate) fn due(&self) -> Instant {
        self.due
    }

    /// Whether the next answer may go out at `now`. One due within the timer's grain goes now: a
    /// sleep for it would last the whole grain, which would cap the answers at one a grain however
    /// small they are, and charging from when it was due keeps the rate on average.
    pub(crate) fn is_due(&self, now: Instant) -> bool {
        self.due <= now + TIMER_GRAIN
    }

    fn time_of(&self, bytes: u64) -> Duration {
        // Bytes at kilobits a second: eight bits a byte, a thousand bits a kilobit, microseconds.
        Duration::from_micros(bytes * 8000 / self.kbit_per_s)
    }

    /// An answer of `bytes` goes out at `now`: the next may follow once these have been carried.
    pub(crate) fn charge(&mut self, now: Instant, bytes: u64) {
        self.due = self.due.max(now) + self.time_of(bytes);
        self.charged += bytes;
    }

    /// Trues the charges up against `wire_total`, what the connection has sent in all by `now`,
    /// once the time charged is over; the total is read only then. Before then the wire has yet to
    /// carry what was charged, and a reading would take back a charge that answers within the
    /// timer's grain still owe.
    pub(crate) fn observe(&mut self, now: Instant, wire_total: impl FnOnce() -> u64) {
        if self.due > now {
            return;
        }
        let wire_total = wire_total();
        let surplus = i64::try_from(wire_total).unwrap_or(i64::MAX) - i64::try_from(self.charged).unwrap_or(i64::MAX);
        let correction = surplus - self.trued;
        self.trued = surplus;
        let time = self.time_of(correction.unsigned_abs());
        self.due = if correction >= 0 { self.due + time } else { self.due.checked_sub(time).unwrap_or(self.due) };
    }

    /// A pacer that has caught up forgets what the wire carried in the quiet time: ticks sent
    /// while nothing was asked for are not a debt on the next answers.
    pub(crate) fn rest(&mut self, now: Instant, wire_total: u64) {
        if self.due <= now {
            self.due = now;
            self.trued =
                i64::try_from(wire_total).unwrap_or(i64::MAX) - i64::try_from(self.charged).unwrap_or(i64::MAX);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_spaced_by_their_time_on_the_wire() {
        let start = Instant::now(); // wall: synthetic
        let mut pacer = Pacer::new(8000, start);
        // A megabyte a second at 8 Mbit/s: a thousand bytes take a millisecond.
        pacer.charge(start, 1000);
        assert_eq!(pacer.due(), start + Duration::from_millis(1));
        pacer.charge(start, 1000);
        assert_eq!(pacer.due(), start + Duration::from_millis(2));
        // A late answer does not bank the time it was idle.
        let later = start + Duration::from_secs(1);
        pacer.charge(later, 1000);
        assert_eq!(pacer.due(), later + Duration::from_millis(1));
    }

    #[test]
    fn answers_smaller_than_the_timers_grain_go_out_together_and_keep_the_rate() {
        let start = Instant::now(); // wall: synthetic
        let mut pacer = Pacer::new(8000, start);
        // A hundred bytes take a tenth of a millisecond: the ten due within the grain go out with the
        // one due now, before a sleep is worth it.
        let sent = std::iter::from_fn(|| pacer.is_due(start).then(|| pacer.charge(start, 100))).take(100).count();
        assert_eq!(sent, 11, "the answers due within the grain, and the one due now");
        assert_eq!(pacer.due(), start + Duration::from_micros(1100), "each is still charged its time");
    }

    #[test]
    fn what_the_wire_carried_beyond_the_charge_is_paid_for_once() {
        let start = Instant::now(); // wall: synthetic
        let mut pacer = Pacer::new(8000, start);
        pacer.charge(start, 1000);
        // Once its millisecond is over, the wire has carried the answer and 500 bytes of headers.
        let paid = start + Duration::from_millis(1);
        pacer.observe(paid, || 1500);
        assert_eq!(pacer.due(), start + Duration::from_micros(1500));
        pacer.observe(paid + Duration::from_micros(500), || 1500);
        assert_eq!(pacer.due(), start + Duration::from_micros(1500), "a reading is not charged twice");
    }

    #[test]
    fn the_wire_is_not_read_while_the_time_charged_is_not_over() {
        let start = Instant::now(); // wall: synthetic
        let mut pacer = Pacer::new(8000, start);
        // Answers due within the grain go out at once, before the wire has carried any of them.
        while pacer.is_due(start) {
            pacer.charge(start, 100);
            pacer.observe(start, || panic!("the wire was read before the answers had their time"));
        }
        assert_eq!(pacer.due(), start + Duration::from_micros(1100), "each is still charged its time");
    }

    #[test]
    fn a_reading_that_lags_is_made_good_by_the_next() {
        let start = Instant::now(); // wall: synthetic
        let mut pacer = Pacer::new(8000, start);
        pacer.charge(start, 1000);
        let paid = start + Duration::from_millis(1);
        pacer.observe(paid, || 0);
        assert_eq!(pacer.due(), start, "nothing has gone out yet, so the answer has cost nothing yet");
        pacer.observe(paid, || 1100);
        assert_eq!(pacer.due(), start + Duration::from_micros(1100));
    }

    #[test]
    fn a_pacer_that_has_caught_up_does_not_owe_the_quiet_time() {
        let start = Instant::now(); // wall: synthetic
        let mut pacer = Pacer::new(8000, start);
        pacer.charge(start, 1000);
        let later = start + Duration::from_secs(60);
        pacer.rest(later, 1000 + 100_000);
        pacer.observe(later, || 1000 + 100_000);
        assert_eq!(pacer.due(), later);
        pacer.charge(later, 1000);
        pacer.observe(later + Duration::from_millis(1), || 102_000 + 200);
        assert_eq!(pacer.due(), later + Duration::from_micros(1200));
    }

    #[test]
    fn a_pacer_still_paying_keeps_what_it_owes() {
        let start = Instant::now(); // wall: synthetic
        let mut pacer = Pacer::new(8000, start);
        pacer.charge(start, 10_000);
        pacer.rest(start + Duration::from_millis(1), 10_000);
        assert_eq!(pacer.due(), start + Duration::from_millis(10));
    }
}
