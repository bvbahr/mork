//! Measuring durations the way the performance budgets are stated: as percentiles. The budgets
//! name p99s, which a total and a maximum cannot give, so durations are counted into a histogram
//! whose size is fixed by its type. Recording allocates nothing and takes no lock, so it can sit on
//! a hot path, and a histogram can live in a block the client lends.
//!
//! A percentile is known only to its bucket, so it is reported as the bucket's bounds: the truth
//! lies between them, and a budget is judged on the upper one.

use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use std::time::Duration;

/// Buckets per doubling of the value, as a power of two: a bucket spans at most 1/64 of the values
/// in it, which is finer than a budget is ever judged to.
const SUB_BITS: u32 = 6;
const SUBS: u64 = 1 << SUB_BITS;
/// Longest duration kept apart, in microseconds, about 12 days; anything longer counts as this.
pub const MAX_MICROS: u64 = (1 << 40) - 1;
const BUCKETS: usize = bucket_of(MAX_MICROS) + 1;

/// The bucket a value, in microseconds, is counted in: exact below `SUBS`, then `SUBS` buckets per
/// doubling.
// Bucket numbers are below `BUCKETS`, a few thousand: they fit any `usize`.
#[allow(clippy::cast_possible_truncation)]
const fn bucket_of(micros: u64) -> usize {
    if micros < SUBS {
        return micros as usize;
    }
    let shift = micros.ilog2() - SUB_BITS;
    let sub = (micros >> shift) & (SUBS - 1);
    ((shift as u64 + 1) * SUBS + sub) as usize
}

/// The smallest and the largest value, in microseconds, that land in `bucket`.
const fn bounds_of(bucket: usize) -> (u64, u64) {
    let bucket = bucket as u64;
    if bucket < SUBS {
        return (bucket, bucket);
    }
    let shift = bucket / SUBS - 1;
    let lowest = (SUBS | (bucket % SUBS)) << shift;
    (lowest, lowest + (1 << shift) - 1)
}

/// What a histogram has counted, summed up for a report: plain data, so the C client can read it.
/// Each percentile is the pair of bounds of the bucket it fell in, in microseconds.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkSummary {
    pub count: u64,
    pub p50_low_us: u64,
    pub p50_high_us: u64,
    pub p95_low_us: u64,
    pub p95_high_us: u64,
    pub p99_low_us: u64,
    pub p99_high_us: u64,
    pub max_us: u64,
    pub mean_us: u64,
}

impl std::fmt::Display for MorkSummary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "p50 {}..{} p95 {}..{} p99 {}..{} max {} mean {} us, {} counted",
            self.p50_low_us,
            self.p50_high_us,
            self.p95_low_us,
            self.p95_high_us,
            self.p99_low_us,
            self.p99_high_us,
            self.max_us,
            self.mean_us,
            self.count
        )
    }
}

/// The bounds of the bucket that `fraction` (0 to 1) of `count` values did not exceed; zeros when
/// nothing was counted. Neither bound lies above the largest value seen.
fn percentile_of(counts: impl Iterator<Item = u64>, count: u64, max_micros: u64, fraction: f64) -> (u64, u64) {
    if count == 0 {
        return (0, 0);
    }
    // A count of samples is far below 2^53, exact in an f64, and its share is between 0 and it.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let wanted = ((count as f64 * fraction.clamp(0.0, 1.0)).ceil() as u64).max(1);
    let mut seen = 0;
    for (bucket, counted) in counts.enumerate() {
        seen += counted;
        if seen >= wanted {
            let (low, high) = bounds_of(bucket);
            return (low.min(max_micros), high.min(max_micros));
        }
    }
    // Counts read while others record can fall short of the total read before them.
    (max_micros, max_micros)
}

fn summarise(counts: impl Iterator<Item = u64> + Clone, total_micros: u64, max_micros: u64) -> MorkSummary {
    let count = counts.clone().sum();
    let (p50_low_us, p50_high_us) = percentile_of(counts.clone(), count, max_micros, 0.5);
    let (p95_low_us, p95_high_us) = percentile_of(counts.clone(), count, max_micros, 0.95);
    let (p99_low_us, p99_high_us) = percentile_of(counts, count, max_micros, 0.99);
    MorkSummary {
        count,
        p50_low_us,
        p50_high_us,
        p95_low_us,
        p95_high_us,
        p99_low_us,
        p99_high_us,
        max_us: max_micros,
        mean_us: total_micros.checked_div(count).unwrap_or(0),
    }
}

#[derive(Debug)]
pub struct Histogram {
    buckets: [AtomicU64; BUCKETS],
    total_micros: AtomicU64,
    max_micros: AtomicU64,
    /// The durations counted, beside their buckets' sum, so that the running totals are two loads.
    count: AtomicU64,
}

impl Default for Histogram {
    fn default() -> Self {
        Self {
            buckets: std::array::from_fn(|_| AtomicU64::new(0)),
            total_micros: AtomicU64::new(0),
            max_micros: AtomicU64::new(0),
            count: AtomicU64::new(0),
        }
    }
}

/// What a histogram has counted in all since it was made or cleared: the microseconds and the
/// durations. Two reads' difference is what was counted between them, which a reader per frame takes
/// without summing the buckets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub micros: u64,
    pub count: u64,
}

impl Totals {
    /// What was counted between `earlier` and this read of the same histogram; nothing when it was
    /// cleared between them.
    #[must_use]
    pub const fn since(self, earlier: Self) -> Self {
        Self { micros: self.micros.saturating_sub(earlier.micros), count: self.count.saturating_sub(earlier.count) }
    }
}

/// The whole microseconds a duration counts as, in a histogram and wherever else a duration it
/// counts is kept beside it, so the two agree to the microsecond up to the smaller of their bounds.
#[must_use]
pub fn micros(duration: Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(MAX_MICROS).min(MAX_MICROS)
}

impl Histogram {
    pub fn record(&self, duration: Duration) {
        let micros = micros(duration);
        self.buckets[bucket_of(micros)].fetch_add(1, Relaxed);
        self.total_micros.fetch_add(micros, Relaxed);
        self.max_micros.fetch_max(micros, Relaxed);
        // Last, and releasing the adds before it: a reader that sees the count sees its micros.
        self.count.fetch_add(1, Release);
    }

    /// The running totals, read in place: two loads. A duration another thread is recording may be
    /// in the micros and not yet the count, never the reverse, so a reader that waits for the count
    /// to grow takes every duration's micros with it or before it.
    pub fn totals(&self) -> Totals {
        let count = self.count.load(Acquire);
        Totals { micros: self.total_micros.load(Relaxed), count }
    }

    pub fn snapshot(&self) -> Distribution {
        Distribution {
            buckets: self.buckets.iter().map(|bucket| bucket.load(Relaxed)).collect(),
            total_micros: self.total_micros.load(Relaxed),
            max_micros: self.max_micros.load(Relaxed),
        }
    }

    /// The summary of what has been counted so far, read in place: it allocates nothing.
    pub fn summary(&self) -> MorkSummary {
        let counts = self.buckets.iter().map(|bucket| bucket.load(Relaxed));
        summarise(counts, self.total_micros.load(Relaxed), self.max_micros.load(Relaxed))
    }

    /// Forgets everything counted, so that what follows is counted on its own: a measured window's
    /// start. It allocates nothing and takes no lock, so a duration recorded by another thread while
    /// it runs may be kept in part (any of its bucket, its total and its count, and not the others),
    /// and the count stay one off the buckets' sum for the window; the thread that clears records
    /// nothing meanwhile, and a window of hundreds of durations does not feel one.
    pub fn clear(&self) {
        for bucket in &self.buckets {
            bucket.store(0, Relaxed);
        }
        self.total_micros.store(0, Relaxed);
        self.max_micros.store(0, Relaxed);
        self.count.store(0, Relaxed);
    }
}

/// What a histogram had counted when it was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Distribution {
    buckets: Vec<u64>,
    total_micros: u64,
    max_micros: u64,
}

impl Default for Distribution {
    fn default() -> Self {
        Histogram::default().snapshot()
    }
}

impl Distribution {
    #[must_use]
    pub fn count(&self) -> u64 {
        self.buckets.iter().sum()
    }

    #[must_use]
    pub fn max(&self) -> Duration {
        Duration::from_micros(self.max_micros)
    }

    /// Everything counted, summed: what a span of work took in all, as the difference of two reads.
    #[must_use]
    pub fn total(&self) -> Duration {
        Duration::from_micros(self.total_micros)
    }

    #[must_use]
    pub fn mean(&self) -> Duration {
        Duration::from_micros(self.total_micros.checked_div(self.count()).unwrap_or(0))
    }

    /// The upper bound of the duration that `fraction` (0 to 1) of the counted ones did not exceed:
    /// never below the truth, so a budget judged on it is never flattered. Zero when nothing was counted.
    #[must_use]
    pub fn percentile(&self, fraction: f64) -> Duration {
        let (_, high) = percentile_of(self.buckets.iter().copied(), self.count(), self.max_micros, fraction);
        Duration::from_micros(high)
    }

    #[must_use]
    pub fn summary(&self) -> MorkSummary {
        summarise(self.buckets.iter().copied(), self.total_micros, self.max_micros)
    }

    /// What was counted between `earlier` and this read of the same histogram: a window held
    /// between two snapshots. Its largest value is not known, only its bucket, so the maximum is that
    /// bucket's upper bound, never above the largest value this read had seen: never below the truth,
    /// as a percentile is not.
    #[must_use]
    pub fn since(&self, earlier: &Self) -> Self {
        let buckets: Vec<u64> =
            self.buckets.iter().zip(&earlier.buckets).map(|(now, then)| now.saturating_sub(*then)).collect();
        let max_micros = buckets
            .iter()
            .rposition(|counted| *counted > 0)
            .map_or(0, |bucket| bounds_of(bucket).1.min(self.max_micros));
        Self { buckets, total_micros: self.total_micros.saturating_sub(earlier.total_micros), max_micros }
    }
}

impl std::fmt::Display for Distribution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.summary().fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bucket_holds_the_values_that_map_to_it() {
        for micros in (0..20_000).chain([1 << 20, MAX_MICROS]) {
            let (low, high) = bounds_of(bucket_of(micros));
            assert!((low..=high).contains(&micros), "{micros} outside its bucket {low}..={high}");
        }
        for bucket in 1..BUCKETS {
            assert_eq!(bounds_of(bucket - 1).1 + 1, bounds_of(bucket).0, "a gap or an overlap before bucket {bucket}");
        }
    }

    #[test]
    fn the_running_totals_are_what_the_summary_counts_and_their_difference_what_came_between() {
        let histogram = Histogram::default();
        histogram.record(Duration::from_micros(7));
        let earlier = histogram.totals();
        for micros in [5, 1_000_000, 12] {
            histogram.record(Duration::from_micros(micros));
        }
        let totals = histogram.totals();
        let summary = histogram.summary();
        assert_eq!(totals, Totals { micros: 1_000_024, count: summary.count });
        assert_eq!(totals.since(earlier), Totals { micros: 1_000_017, count: 3 });
        histogram.clear();
        assert_eq!(histogram.totals(), Totals::default());
        assert_eq!(histogram.totals().since(totals), Totals::default(), "a clear between two reads counts nothing");
    }

    #[test]
    fn a_bucket_spans_at_most_a_sixty_fourth_of_its_values() {
        for bucket in 0..BUCKETS {
            let (low, high) = bounds_of(bucket);
            assert!((high - low) * SUBS <= low, "bucket {bucket} spans {low}..={high}");
        }
    }

    #[test]
    fn percentiles_hold_the_truth_between_their_bounds() {
        let histogram = Histogram::default();
        for micros in 1..=1000 {
            histogram.record(Duration::from_micros(micros));
        }
        let summary = histogram.summary();
        assert_eq!(summary, histogram.snapshot().summary(), "read in place and from a snapshot alike");
        assert_eq!(summary.count, 1000);
        assert!((summary.p99_low_us..=summary.p99_high_us).contains(&990), "{summary}");
        assert!((summary.p95_low_us..=summary.p95_high_us).contains(&950), "{summary}");
        assert!((summary.p50_low_us..=summary.p50_high_us).contains(&500), "{summary}");
        assert_eq!((summary.max_us, summary.mean_us), (1000, 500));
        assert_eq!(histogram.snapshot().percentile(0.99), Duration::from_micros(summary.p99_high_us));
    }

    #[test]
    fn nothing_counted_is_zero_and_the_extremes_are_kept() {
        assert_eq!(Distribution::default().percentile(0.99), Duration::ZERO);
        assert_eq!(Histogram::default().summary(), MorkSummary::default());
        let histogram = Histogram::default();
        histogram.record(Duration::from_secs(10_000_000));
        assert_eq!(histogram.snapshot().count(), 1);
        assert_eq!(histogram.summary().p99_high_us, MAX_MICROS);
    }

    #[test]
    fn a_window_between_two_snapshots_counts_only_what_came_between() {
        let histogram = Histogram::default();
        for micros in 1..=100 {
            histogram.record(Duration::from_micros(micros * 100));
        }
        let before = histogram.snapshot();
        for micros in 1..=10 {
            histogram.record(Duration::from_micros(micros));
        }
        let window = histogram.snapshot().since(&before);
        assert_eq!(window.count(), 10);
        assert_eq!(window.total(), Duration::from_micros(55));
        assert_eq!(window.max(), Duration::from_micros(10), "the window's largest bucket, not the run's largest value");
        assert_eq!(window.percentile(0.99), Duration::from_micros(10));
        assert_eq!(histogram.snapshot().since(&histogram.snapshot()), Distribution::default());
    }

    #[test]
    fn a_cleared_histogram_counts_afresh() {
        let histogram = Histogram::default();
        histogram.record(Duration::from_millis(40));
        histogram.clear();
        assert_eq!(histogram.summary(), MorkSummary::default());
        histogram.record(Duration::from_micros(7));
        let summary = histogram.summary();
        assert_eq!((summary.count, summary.max_us, summary.p99_high_us), (1, 7, 7));
    }
}
