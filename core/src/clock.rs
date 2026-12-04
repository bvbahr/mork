//! One monotonic clock for the core's threads, so timestamps stamped by the API thread and by the
//! workers subtract directly.

use std::sync::OnceLock;
use std::time::Instant;

static EPOCH: OnceLock<Instant> = OnceLock::new();

/// Fixes the epoch. Called at init, so reading the clock later allocates nothing.
pub fn start() {
    EPOCH.get_or_init(Instant::now);
}

/// Nanoseconds since `start`.
pub fn now_ns() -> u64 {
    let epoch = EPOCH.get().copied().unwrap_or_else(Instant::now);
    u64::try_from(epoch.elapsed().as_nanos()).unwrap_or(u64::MAX)
}
