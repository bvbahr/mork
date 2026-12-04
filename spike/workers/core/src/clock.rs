//! One monotonic clock for the core and, through `mork_core_now_ns`, the client, so that
//! timestamps stamped by workers and by the client subtract directly.

use std::sync::OnceLock;
use std::time::Instant;

static EPOCH: OnceLock<Instant> = OnceLock::new();

/// Fixes the epoch; allocates nothing.
pub fn start() {
    EPOCH.get_or_init(Instant::now);
}

/// Nanoseconds since `start`, never zero so that zero can mean "not stamped".
pub fn now_ns() -> u64 {
    let epoch = EPOCH.get().copied().unwrap_or_else(Instant::now);
    epoch.elapsed().as_nanos() as u64 + 1
}
