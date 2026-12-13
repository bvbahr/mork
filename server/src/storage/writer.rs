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
    closed: bool,
}

#[derive(Default)]
pub(crate) struct Exchange {
    slot: Mutex<Slot>,
    changed: Condvar,
    watch: Mutex<Watch>,
    alarm: Condvar,
    #[cfg(test)]
    pub(crate) first_period_elapsed: bool,
}

#[derive(Default)]
struct Watch {
    deadline: Option<Instant>,
    failed: bool,
    sim_done: bool,
    finished: bool,
}

impl Exchange {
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
            if let Err(error) = &result {
                (shared.options.log)(format_args!(
                    "Cannot save {}: {error}. Check storage and permissions.",
                    file.committed.display()
                ));
            }
            let mut slot = self.slot.lock().expect("exchange");
            slot.success = result.is_ok();
            slot.file = Some(file);
            self.changed.notify_one();
        }
    }

    fn send(&self, file: WorldFile) {
        let mut slot = self.slot.lock().expect("exchange");
        assert!(slot.file.is_none());
        slot.file = Some(file);
        slot.requested = true;
        self.changed.notify_one();
    }

    fn receive(&self, drain: bool) -> Option<(WorldFile, bool)> {
        let mut slot = self.slot.lock().expect("exchange");
        while slot.requested || slot.file.is_none() {
            if !drain {
                return None;
            }
            slot = self.changed.wait(slot).expect("exchange");
        }
        Some((slot.file.take().expect("returned"), slot.success))
    }

    pub(crate) fn close(&self) {
        self.slot.lock().expect("exchange").closed = true;
        self.changed.notify_all();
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
        if watch.failed || watch.deadline.is_some_and(|old| Instant::now() >= old) {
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

    /// Remain armed through shutdown, including runtime cleanup and worker joins.
    pub(crate) fn finish(&self) -> bool {
        // The writer is joined. Release the world outside the mutex, still under supervision.
        let file = self.slot.lock().expect("exchange").file.take();
        drop(file);
        let mut watch = self.watch.lock().expect("watch");
        watch.finished = true;
        self.alarm.notify_one();
        !watch.failed && watch.deadline.is_none_or(|deadline| Instant::now() < deadline)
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

    fn complete(&mut self, now: Instant, success: bool) -> bool {
        if !self.in_time(now) || (!success && self.retry) {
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
        let captured = if shared.saves.first_period_elapsed {
            start.checked_sub(period).expect("synthetic period")
        } else {
            start
        };
        let schedule = Schedule { confirmed: start, captured, period, retry: false };
        shared.stats.confirm(file.cut().game_ms);
        assert!(shared.saves.arm(schedule.deadline()));
        Self { shared, schedule, file: Some(file) }
    }

    fn collect(&mut self, drain: bool) -> bool {
        if self.file.is_none()
            && let Some((file, success)) = self.shared.saves.receive(drain)
        {
            let game_ms = file.cut().game_ms;
            self.file = Some(file);
            let now = Instant::now();
            self.shared.stats.checkpoint_age(now.saturating_duration_since(self.schedule.confirmed));
            if !self.schedule.complete(now, success) {
                return false;
            }
            if success {
                if !drain && !self.shared.saves.arm(self.schedule.deadline()) {
                    return false;
                }
                self.shared.stats.confirm(game_ms);
            }
        }
        true
    }

    pub(crate) fn admit(&mut self, due: Instant) -> Option<Instant> {
        if !self.collect(false) {
            return None;
        }
        let now = Instant::now();
        self.schedule.admit(now, due).then_some(now)
    }

    pub(crate) fn in_time(&self, now: Instant) -> bool {
        self.schedule.in_time(now)
    }

    fn capture(&mut self, sim: &mut Sim, tick: u64, stopped_at: Option<u64>) -> bool {
        let options = &self.shared.options;
        let Ok(game_ms) =
            u64::try_from(options.day.game_ms(options.game_time_at_start_ms, options.content.tick_hz, tick))
        else {
            return false;
        };
        let mut file = self.file.take().expect("capture owns the image");
        let started = thread_cpu::used();
        sim.capture(&mut file, tick, Cut { game_ms, stopped_at });
        self.shared.stats.captured(thread_cpu::since(started));
        self.shared.saves.send(file);
        true
    }

    pub(crate) fn boundary(&mut self, sim: &mut Sim, tick: u64, boundary: Instant) -> bool {
        if !self.collect(false) {
            return false;
        }
        if self.file.is_some() && self.schedule.requested(boundary) {
            self.schedule.captured = boundary;
            return self.capture(sim, tick, None);
        }
        true
    }

    pub(crate) fn stop(mut self, sim: &mut Sim, tick: u64) -> bool {
        if !self.shared.saves.arm(Instant::now() + WINDOW) || !self.collect(true) {
            return false;
        }
        let Ok(stamp) = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH) else {
            return false;
        };
        if !self.capture(sim, tick, Some(stamp.as_secs())) {
            return false;
        }
        let (file, success) = self.shared.saves.receive(true).expect("drained");
        if success {
            self.shared.stats.confirm(file.cut().game_ms);
        }
        self.file = Some(file);
        success
    }
}
