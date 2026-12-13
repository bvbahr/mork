//! One image moves between sim and writer. Neither capture nor publication holds the exchange
//! lock. The supervisor never needs that lock, even if a thread stops making progress.
use mork_core::thread_cpu;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime};

use super::{Cut, WorldFile};
use crate::block::Shared;
use crate::sim::Sim;

/// The owner's maximum lost play. Draining and final publication together have the same bound.
const WINDOW: Duration = Duration::from_secs(60);
const EXIT_GRACE: Duration = Duration::from_secs(2);

#[cfg(test)]
mod tests;

#[derive(Default)]
struct Slot {
    file: Option<WorldFile>,
    requested: bool,
    success: bool,
    diagnostic: Option<std::io::Error>,
    closed: bool,
}

#[derive(Default)]
pub(crate) struct Exchange {
    slot: Mutex<Slot>,
    changed: Condvar,
    report: Condvar,
    watch: Mutex<Watch>,
    alarm: Condvar,
    #[cfg(test)]
    pub(crate) control: Control,
}

#[cfg(test)]
#[derive(Default, PartialEq)]
pub(crate) enum TickProbe {
    #[default]
    Normal,
    LateWake,
    Overrun,
    AwaitPublication,
}

#[cfg(test)]
#[derive(Default)]
pub(crate) struct Control {
    pub(crate) first_period_elapsed: bool,
    pub(crate) probe: TickProbe,
    pub(crate) begun: std::sync::atomic::AtomicUsize,
    now: Mutex<Option<Instant>>,
    after_capture: Option<Instant>,
    after_receive: Option<Instant>,
}

#[derive(Default)]
struct Watch {
    deadline: Option<Instant>,
    failed: bool,
    sim_done: bool,
    finished: bool,
}

impl Exchange {
    #[cfg_attr(not(test), allow(clippy::unused_self, reason = "only tests override the clock per exchange"))]
    fn now(&self) -> Instant {
        #[cfg(test)]
        if let Some(now) = *self.control.now.lock().expect("test clock") {
            return now;
        }
        Instant::now()
    }

    /// Keep only the latest pending detail if the output stalls. Neither the sim nor the writer
    /// waits for the log, even when the next publication is an immediate retry.
    pub(crate) fn diagnostics(&self, shared: &Shared, path: &std::path::Path) {
        loop {
            let slot = self.slot.lock().expect("exchange");
            let mut slot = self.report.wait_while(slot, |s| s.diagnostic.is_none() && !s.closed).expect("exchange");
            let Some(error) = slot.diagnostic.take() else { return };
            drop(slot);
            (shared.options.log)(format_args!(
                "Cannot save {}: {error}. Check storage and permissions.",
                path.display()
            ));
        }
    }

    pub(crate) fn write(&self, shared: &Shared) {
        loop {
            let mut slot = self.slot.lock().expect("exchange");
            while !slot.requested && !slot.closed {
                slot = self.changed.wait(slot).expect("exchange");
            }
            if slot.closed {
                return;
            }
            let mut file = slot.file.take().expect("request owns the image");
            slot.requested = false;
            drop(slot);
            let started = Instant::now();
            let result = file.publish();
            shared.stats.published(started.elapsed(), result.as_ref().ok().copied());
            let mut slot = self.slot.lock().expect("exchange");
            slot.success = result.is_ok();
            slot.file = Some(file);
            if let Err(error) = result {
                slot.diagnostic = Some(error);
                self.report.notify_one();
            }
            self.changed.notify_all();
        }
    }

    fn receive(&self, drain: bool) -> Option<(WorldFile, bool)> {
        let mut slot = self.slot.lock().expect("exchange");
        while slot.requested || slot.file.is_none() {
            if !drain {
                return None;
            }
            slot = self.changed.wait(slot).expect("exchange");
        }
        #[cfg(test)]
        if let Some(now) = self.control.after_receive {
            *self.control.now.lock().expect("test clock") = Some(now);
        }
        Some((slot.file.take().expect("returned"), slot.success))
    }

    pub(crate) fn close(&self) {
        self.slot.lock().expect("exchange").closed = true;
        self.changed.notify_all();
        self.report.notify_one();
        self.watch.lock().expect("watch").sim_done = true;
        self.alarm.notify_all();
    }

    /// The process owner can report expiry even when the writer cannot return to its join.
    pub(crate) fn drained(&self) -> bool {
        let watch = self.watch.lock().expect("watch");
        let watch = self.alarm.wait_while(watch, |watch| !watch.failed && !watch.sim_done).expect("watch");
        !watch.failed
    }

    fn arm(&self, deadline: Instant) -> bool {
        let mut watch = self.watch.lock().expect("watch");
        if watch.failed || watch.deadline.is_some_and(|old| self.now() >= old) {
            return false;
        }
        watch.deadline = Some(deadline);
        self.alarm.notify_all();
        true
    }

    #[cfg(test)]
    pub(crate) fn expire(&self) {
        // Advance through both the deadline and the emergency cleanup grace, without sleeping.
        let now = Instant::now(); // wall: synthetic
        assert!(self.arm(now.checked_sub(EXIT_GRACE).expect("synthetic expiry")));
    }

    pub(crate) fn fail(&self) {
        self.watch.lock().expect("watch").failed = true;
        self.alarm.notify_all();
    }

    /// Remain armed through shutdown, including runtime cleanup, worker joins and terminal output.
    pub(crate) fn finish(&self, report_failure: impl FnOnce()) -> bool {
        // The writer is joined. Release the world outside the mutex, still under supervision.
        let file = self.slot.lock().expect("exchange").file.take();
        drop(file);
        let mut watch = self.watch.lock().expect("watch");
        if watch.failed || watch.deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            // Even a timeout first noticed here must be supervised while reporting it.
            watch.failed = true;
            self.alarm.notify_all();
            drop(watch);
            report_failure();
            watch = self.watch.lock().expect("watch");
        }
        watch.finished = true;
        self.alarm.notify_one();
        !watch.failed
    }

    pub(crate) fn supervise(&self, shared: &Shared) {
        let mut watch = self.watch.lock().expect("watch");
        while !watch.finished {
            if watch.failed || watch.deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                let now = Instant::now();
                let exit = watch.deadline.unwrap_or(now).min(now) + EXIT_GRACE;
                watch.failed = true;
                self.alarm.notify_all();
                drop(watch);
                // No I/O, runtime waits or joins on this path. Even a stuck cleanup must exit.
                shared.signal_stop();
                let watch = self.watch.lock().expect("watch");
                let (watch, _) = self
                    .alarm
                    .wait_timeout_while(watch, exit.saturating_duration_since(Instant::now()), |watch| !watch.finished)
                    .expect("watch");
                if !watch.finished {
                    std::process::exit(1);
                }
                return;
            }
            watch = if let Some(deadline) = watch.deadline {
                self.alarm.wait_timeout(watch, deadline.saturating_duration_since(Instant::now())).expect("watch").0
            } else {
                self.alarm.wait(watch).expect("watch")
            };
        }
    }
}

struct Schedule {
    confirmed: Instant,
    captured: Instant,
    period: Duration,
    retry: bool,
}

impl Schedule {
    fn deadline(&self) -> Instant {
        self.confirmed + WINDOW
    }

    fn admit(&self, now: Instant, due: Instant) -> bool {
        now.max(due) < self.deadline()
    }

    fn in_time(&self, now: Instant) -> bool {
        now < self.deadline()
    }

    fn stop_deadline(&self, drain: Instant) -> Instant {
        if self.retry { drain.min(self.deadline()) } else { drain }
    }

    fn complete(&mut self, now: Instant, success: bool, drain: Option<Instant>) -> bool {
        if now >= drain.unwrap_or_else(|| self.deadline()) || (!success && self.retry) {
            return false;
        }
        self.retry = !success;
        if success {
            self.confirmed = self.captured;
        }
        true
    }

    fn requested(&self, boundary: Instant) -> bool {
        self.retry || boundary >= self.captured + self.period
    }
}

pub(crate) struct Saves<'a> {
    shared: &'a Shared,
    schedule: Schedule,
    file: Option<WorldFile>,
}

impl Drop for Saves<'_> {
    fn drop(&mut self) {
        // If the writer owns the file it returns it to this same slot on completion.
        if let Some(file) = self.file.take() {
            self.shared.saves.slot.lock().expect("exchange").file = Some(file);
        }
    }
}

impl<'a> Saves<'a> {
    pub(crate) fn launch(shared: &'a Shared, file: WorldFile, start: Instant) -> Self {
        let period = Duration::from_secs(shared.options.content.world.checkpoint_s.into());
        #[cfg(not(test))]
        let captured = start;
        #[cfg(test)]
        let captured = if shared.saves.control.first_period_elapsed {
            start.checked_sub(period).expect("synthetic period")
        } else {
            start
        };
        let schedule = Schedule { confirmed: start, captured, period, retry: false };
        shared.stats.confirm(file.cut().game_ms);
        assert!(shared.saves.arm(schedule.deadline()));
        Self { shared, schedule, file: Some(file) }
    }

    /// Stage a completed publication before the next scheduler sample. Collection itself stays
    /// nonblocking, just as when the worker finishes between two real wakes.
    #[cfg(test)]
    fn await_result(&self) {
        if self.file.is_none() {
            let exchange = &self.shared.saves;
            let slot = exchange.slot.lock().expect("exchange");
            let (slot, timeout) = exchange
                .changed
                .wait_timeout_while(slot, mork_test_support::wall::HANG_GUARD, |s| s.requested || s.file.is_none()) // wall: guard
                .expect("exchange");
            drop(slot);
            assert!(!timeout.timed_out(), "the writer never returned the image");
        }
    }

    fn collect(&mut self, drain: Option<Instant>) -> bool {
        let exchange = &self.shared.saves;
        if self.file.is_none()
            && let Some((file, success)) = exchange.receive(drain.is_some())
        {
            let game_ms = file.cut().game_ms;
            self.file = Some(file);
            let now = exchange.now();
            self.shared.stats.checkpoint_age(now.saturating_duration_since(self.schedule.confirmed));
            if !self.schedule.complete(now, success, drain) {
                return false;
            }
            if success {
                if drain.is_none() && !self.shared.saves.arm(self.schedule.deadline()) {
                    return false;
                }
                self.shared.stats.confirm(game_ms);
            }
        }
        true
    }

    pub(crate) fn admit(&mut self, due: Instant) -> Option<Instant> {
        #[cfg(test)]
        if self.shared.saves.control.probe == TickProbe::AwaitPublication {
            self.await_result();
        }
        if !self.collect(None) {
            return None;
        }
        let now = self.shared.saves.now();
        #[cfg(test)]
        let now = if self.shared.saves.control.probe == TickProbe::LateWake {
            self.schedule.deadline() + self.schedule.period
        } else {
            now
        };
        self.schedule.admit(now, due).then_some(now)
    }

    pub(crate) fn finished(&self) -> Instant {
        #[cfg(test)]
        if self.shared.saves.control.probe == TickProbe::Overrun {
            return self.schedule.deadline();
        }
        self.shared.saves.now()
    }

    pub(crate) fn in_time(&self, now: Instant) -> bool {
        self.schedule.in_time(now)
    }

    fn capture(&mut self, sim: &mut Sim, tick: u64, stopped_at: Option<u64>, deadline: Instant) -> bool {
        let exchange = &self.shared.saves;
        if exchange.now() >= deadline {
            return false;
        }
        let options = &self.shared.options;
        let Ok(game_ms) =
            u64::try_from(options.day.game_ms(options.game_time_at_start_ms, options.content.tick_hz, tick))
        else {
            return false;
        };
        let file = self.file.as_mut().expect("capture owns the image");
        let started = thread_cpu::used();
        let captured = sim.capture(file, tick, Cut { game_ms, stopped_at });
        self.shared.stats.captured(thread_cpu::since(started), captured.refreshed);
        #[cfg(test)]
        if let Some(now) = exchange.control.after_capture {
            *exchange.control.now.lock().expect("test clock") = Some(now);
        }
        // A copy or either lock acquisition can consume the retry's remaining time. Serialize
        // the handoff with expiry and sample again only once both locks are ours.
        let mut slot = exchange.slot.lock().expect("exchange");
        let watch = exchange.watch.lock().expect("watch");
        if watch.failed || exchange.now() >= deadline {
            return false;
        }
        assert!(slot.file.is_none());
        slot.file = self.file.take();
        slot.requested = true;
        exchange.changed.notify_one();
        true
    }

    pub(crate) fn boundary(&mut self, sim: &mut Sim, tick: u64, boundary: Instant) -> bool {
        if !self.collect(None) {
            return false;
        }
        if self.file.is_some() && self.schedule.requested(boundary) {
            self.schedule.captured = boundary;
            return self.capture(sim, tick, None, self.schedule.deadline());
        }
        true
    }

    pub(crate) fn stop(mut self, sim: &mut Sim, tick: u64) -> bool {
        let exchange = &self.shared.saves;
        let drain = exchange.now() + WINDOW;
        let outstanding = self.schedule.stop_deadline(drain);
        if !exchange.arm(outstanding) || !self.collect(Some(outstanding)) {
            return false;
        }
        let Ok(stamp) = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH) else {
            return false;
        };
        // Collection may have resolved a retry or made the final cut the one allowed retry.
        let deadline = self.schedule.stop_deadline(drain);
        if !exchange.arm(deadline) || !self.capture(sim, tick, Some(stamp.as_secs()), deadline) {
            return false;
        }
        let (file, success) = exchange.receive(true).expect("drained");
        let success = success && exchange.now() < deadline && !exchange.watch.lock().expect("watch").failed;
        if success {
            self.shared.stats.confirm(file.cut().game_ms);
        }
        self.file = Some(file);
        success
    }
}
