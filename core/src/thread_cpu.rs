//! The CPU time the calling thread has used: the clock a thread's own work is timed on, where the
//! wall clock would also count its waits, for a CPU and for locks and other threads
//! (D-CBCY4M2MH23FPM7A). It reads the clock the C
//! client's `thread_cpu_ns` reads (client/src/platform.c), so a budget means the same on both sides;
//! the client's report names it by `CLOCK`, which the core writes into a timing's line
//! (`mork_core_timing_line`).

// The clock is the system's, read through its C interface.
#![allow(unsafe_code)]

use std::time::Duration;

/// What `used` counts by, as a report names it: where the system counts a thread's CPU only at each
/// scheduler tick, a short span reads as nothing or a whole tick, and the name says so.
#[cfg(windows)]
pub const CLOCK: &str = "thread cpu, per scheduler tick";
#[cfg(not(windows))]
pub const CLOCK: &str = "thread cpu";

/// The CPU time the calling thread has used since it started, or `None` when the system will not
/// say. A thread that sleeps or waits for a CPU uses none, so the difference of two readings is the
/// thread's own work between them.
#[cfg(not(windows))]
pub fn used() -> Option<Duration> {
    let mut used = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `used` is a valid timespec the call writes, and the clock id is a constant it knows.
    if unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &raw mut used) } != 0 {
        return None;
    }
    Some(Duration::new(u64::try_from(used.tv_sec).ok()?, u32::try_from(used.tv_nsec).ok()?))
}

/// The CPU time the calling thread has used since it started, or `None` when the system will not
/// say. A thread that sleeps or waits for a CPU uses none, so the difference of two readings is the
/// thread's own work between them. `GetThreadTimes` is counted at each scheduler tick;
/// `QueryThreadCycleTime` is finer but counts cycles at a rate Windows does not tell, which would make
/// its durations a guess.
#[cfg(windows)]
pub fn used() -> Option<Duration> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};

    /// A `FILETIME` counts 100 ns units.
    const UNIT_NANOS: u64 = 100;
    let units = |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    let (mut created, mut exited, mut kernel, mut user) =
        (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: the pseudo-handle names the calling thread, and the four FILETIMEs are valid for the
    // call to write.
    let read = unsafe {
        GetThreadTimes(GetCurrentThread(), &raw mut created, &raw mut exited, &raw mut kernel, &raw mut user)
    };
    if read == 0 {
        return None;
    }
    Some(Duration::from_nanos((units(kernel) + units(user)).saturating_mul(UNIT_NANOS)))
}

/// The CPU the calling thread has used since `started`, its own earlier reading of `used`: the one
/// way a span of a thread's work is timed. `None` when either reading is missing or the clock ran
/// back; a scope timed so is then not counted, rather than counted on another clock. A span that
/// was never started costs no reading: one takes a microsecond on the reference machine.
pub fn since(started: Option<Duration>) -> Option<Duration> {
    let started = started?;
    used()?.checked_sub(started)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_uses_the_threads_cpu_and_a_sleep_does_not() {
        let read = || used().expect("the system tells a thread's CPU");
        let between = |later: Duration, earlier: Duration| {
            later.checked_sub(earlier).expect("a thread's CPU clock does not run back")
        };
        let before = read();
        std::thread::sleep(Duration::from_millis(20)); // wall: pace
        let asleep = read();
        // Spin until the wall clock has moved well past a scheduler tick, so that a coarse clock moves too.
        let spun = std::time::Instant::now(); // wall: pace
        let mut sum = 0_u64;
        // wall: pace
        while spun.elapsed() < Duration::from_millis(40) {
            sum = std::hint::black_box(sum.wrapping_add(1));
        }
        let (slept, worked) = (between(asleep, before), between(read(), asleep));
        // Windows counts a thread's CPU at each scheduler tick, about 15.6 ms, so a sleep may read as one.
        assert!(slept < Duration::from_millis(17), "a 20 ms sleep used {slept:?} of CPU");
        assert!(worked > Duration::ZERO, "40 ms of spinning used no CPU");
    }

    #[test]
    fn a_span_needs_its_start() {
        assert!(since(used()).is_some(), "a span from this thread's own reading");
        assert_eq!(since(None), None, "a start the system would not tell");
    }
}
