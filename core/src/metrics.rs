//! Measuring durations the way the performance budgets are stated: as percentiles. The budgets
//! name p99s, which a total and a maximum cannot give, so durations are counted into a histogram
//! whose size is fixed when it is made. Recording allocates nothing and takes no lock, so it can
//! sit on a hot path.

use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

/// Buckets per doubling of the value: a percentile is at most 1/8 above the truth.
const SUB_BITS: u32 = 3;
const SUBS: u64 = 1 << SUB_BITS;
/// Longest duration kept apart, in microseconds, about 12 days; anything longer counts as this.
const MAX_MICROS: u64 = (1 << 40) - 1;
const BUCKETS: usize = bucket_of(MAX_MICROS) + 1;

/// The bucket a value, in microseconds, is counted in: exact below `SUBS`, then `SUBS` buckets per
/// doubling.
// Bucket numbers are below `BUCKETS`, a few hundred: they fit any `usize`.
#[allow(clippy::cast_possible_truncation)]
const fn bucket_of(micros: u64) -> usize {
    if micros < SUBS {
        return micros as usize;
    }
    let shift = micros.ilog2() - SUB_BITS;
    let sub = (micros >> shift) & (SUBS - 1);
    ((shift as u64 + 1) * SUBS + sub) as usize
}

/// The largest value, in microseconds, that lands in `bucket`.
const fn upper_bound(bucket: usize) -> u64 {
    let bucket = bucket as u64;
    if bucket < SUBS {
        return bucket;
    }
    let shift = bucket / SUBS - 1;
    let lowest = (SUBS | (bucket % SUBS)) << shift;
    lowest + (1 << shift) - 1
}

#[derive(Debug)]
pub struct Histogram {
    buckets: Box<[AtomicU64]>,
    total_micros: AtomicU64,
    max_micros: AtomicU64,
}

impl Default for Histogram {
    fn default() -> Self {
        Self {
            buckets: (0..BUCKETS).map(|_| AtomicU64::new(0)).collect(),
            total_micros: AtomicU64::new(0),
            max_micros: AtomicU64::new(0),
        }
    }
}

impl Histogram {
    pub fn record(&self, duration: Duration) {
        let micros = u64::try_from(duration.as_micros()).unwrap_or(MAX_MICROS).min(MAX_MICROS);
        self.buckets[bucket_of(micros)].fetch_add(1, Relaxed);
        self.total_micros.fetch_add(micros, Relaxed);
        self.max_micros.fetch_max(micros, Relaxed);
    }

    pub fn snapshot(&self) -> Distribution {
        Distribution {
            buckets: self.buckets.iter().map(|bucket| bucket.load(Relaxed)).collect(),
            total_micros: self.total_micros.load(Relaxed),
            max_micros: self.max_micros.load(Relaxed),
        }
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

    #[must_use]
    pub fn mean(&self) -> Duration {
        Duration::from_micros(self.total_micros.checked_div(self.count()).unwrap_or(0))
    }

    /// The duration that `fraction` (0 to 1) of the counted ones did not exceed, rounded up to the
    /// bucket's top; zero when nothing was counted.
    #[must_use]
    pub fn percentile(&self, fraction: f64) -> Duration {
        let count = self.count();
        if count == 0 {
            return Duration::ZERO;
        }
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let wanted = ((count as f64 * fraction.clamp(0.0, 1.0)).ceil() as u64).max(1);
        let mut seen = 0;
        for (bucket, counted) in self.buckets.iter().enumerate() {
            seen += counted;
            if seen >= wanted {
                // A bucket's top can lie above the largest value actually seen.
                return Duration::from_micros(upper_bound(bucket).min(self.max_micros));
            }
        }
        self.max()
    }
}

impl std::fmt::Display for Distribution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "p50 {} p99 {} max {} mean {} us",
            self.percentile(0.5).as_micros(),
            self.percentile(0.99).as_micros(),
            self.max().as_micros(),
            self.mean().as_micros()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bucket_holds_the_values_that_map_to_it() {
        for micros in (0..5000).chain([1 << 20, MAX_MICROS]) {
            let bucket = bucket_of(micros);
            assert!(upper_bound(bucket) >= micros, "{micros} above its bucket's top");
            assert!(bucket == 0 || upper_bound(bucket - 1) < micros, "{micros} below its bucket's bottom");
        }
    }

    #[test]
    fn percentiles_are_close_to_the_truth_and_never_below_it() {
        let histogram = Histogram::default();
        for micros in 1..=1000 {
            histogram.record(Duration::from_micros(micros));
        }
        let seen = histogram.snapshot();
        assert_eq!(seen.count(), 1000);
        let p99 = seen.percentile(0.99).as_micros();
        assert!((990..=990 + 990 / 8).contains(&p99), "p99 was {p99}");
        let p50 = seen.percentile(0.5).as_micros();
        assert!((500..=500 + 500 / 8).contains(&p50), "p50 was {p50}");
        assert_eq!(seen.max(), Duration::from_micros(1000));
        assert_eq!(seen.mean(), Duration::from_micros(500));
    }

    #[test]
    fn nothing_counted_is_zero_and_the_extremes_are_kept() {
        assert_eq!(Distribution::default().percentile(0.99), Duration::ZERO);
        let histogram = Histogram::default();
        histogram.record(Duration::from_secs(10_000_000));
        assert_eq!(histogram.snapshot().count(), 1);
    }
}
