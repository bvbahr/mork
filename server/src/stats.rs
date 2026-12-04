//! The server's counters: how the tick loop keeps its rate and how sessions end. Together with the
//! link's bandwidth counters they are what the performance budgets are measured with.

use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use mork_core::net::MorkLinkStats;

/// A snapshot of the server's counters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ServerStats {
    pub ticks: u64,
    /// Ticks skipped because the loop fell a whole period or more behind.
    pub missed_ticks: u64,
    /// How late ticks began, against their due time, in microseconds.
    pub lateness_us_total: u64,
    pub lateness_us_max: u64,
    /// How long each tick's work took, in microseconds.
    pub busy_us_total: u64,
    pub busy_us_max: u64,
    pub sessions_started: u64,
    /// Sessions the client ended with a goodbye.
    pub sessions_ended_clean: u64,
    /// Sessions that broke: a lost connection or a protocol breach.
    pub sessions_ended_lost: u64,
    pub link: MorkLinkStats,
}

#[derive(Debug, Default)]
pub(crate) struct Counters {
    ticks: AtomicU64,
    missed_ticks: AtomicU64,
    lateness_us_total: AtomicU64,
    lateness_us_max: AtomicU64,
    busy_us_total: AtomicU64,
    busy_us_max: AtomicU64,
    sessions_started: AtomicU64,
    sessions_ended_clean: AtomicU64,
    sessions_ended_lost: AtomicU64,
}

fn micros(duration: Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
}

impl Counters {
    pub(crate) fn record_tick(&self, lateness: Duration, busy: Duration, missed: u64) {
        self.ticks.fetch_add(1, Relaxed);
        self.missed_ticks.fetch_add(missed, Relaxed);
        self.lateness_us_total.fetch_add(micros(lateness), Relaxed);
        self.lateness_us_max.fetch_max(micros(lateness), Relaxed);
        self.busy_us_total.fetch_add(micros(busy), Relaxed);
        self.busy_us_max.fetch_max(micros(busy), Relaxed);
    }

    pub(crate) fn session_started(&self) {
        self.sessions_started.fetch_add(1, Relaxed);
    }

    /// Returns how many sessions have ended, this one included.
    pub(crate) fn session_ended(&self, clean: bool) -> u64 {
        let ended = if clean { &self.sessions_ended_clean } else { &self.sessions_ended_lost };
        ended.fetch_add(1, Relaxed);
        self.sessions_ended_clean.load(Relaxed) + self.sessions_ended_lost.load(Relaxed)
    }

    pub(crate) fn snapshot(&self, link: MorkLinkStats) -> ServerStats {
        ServerStats {
            ticks: self.ticks.load(Relaxed),
            missed_ticks: self.missed_ticks.load(Relaxed),
            lateness_us_total: self.lateness_us_total.load(Relaxed),
            lateness_us_max: self.lateness_us_max.load(Relaxed),
            busy_us_total: self.busy_us_total.load(Relaxed),
            busy_us_max: self.busy_us_max.load(Relaxed),
            sessions_started: self.sessions_started.load(Relaxed),
            sessions_ended_clean: self.sessions_ended_clean.load(Relaxed),
            sessions_ended_lost: self.sessions_ended_lost.load(Relaxed),
            link,
        }
    }
}

impl std::fmt::Display for ServerStats {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(
            f,
            "tick: ticks {} missed {} lateness_us total {} max {} busy_us total {} max {}",
            self.ticks,
            self.missed_ticks,
            self.lateness_us_total,
            self.lateness_us_max,
            self.busy_us_total,
            self.busy_us_max
        )?;
        writeln!(
            f,
            "sessions: started {} clean {} lost {}",
            self.sessions_started, self.sessions_ended_clean, self.sessions_ended_lost
        )?;
        write!(
            f,
            "link: sent {} datagrams {} bytes, received {} datagrams {} bytes, dropped {}",
            self.link.datagrams_sent,
            self.link.bytes_sent,
            self.link.datagrams_received,
            self.link.bytes_received,
            self.link.datagrams_dropped
        )
    }
}
