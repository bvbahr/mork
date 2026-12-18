//! Wall time in tests (D-XZPKTZAKR3B25SHE): a test asserts nothing a host's speed decides, so the
//! wall time it measures is a `Wall`, or `Laps` of them, and a rate over it a `Kbit`, which print
//! and cannot be compared, and the default limit it puts on a wait is `HANG_GUARD`, which tells a
//! hang from a slow host. A clock read anywhere else in test code, a shorter guard among them, says
//! why on its line (`scripts/wall-check.sh`).

use std::fmt;
use std::time::{Duration, Instant};

/// The longest one wait of a test may take: past it the wait is a hang, not a slow host. It is
/// several times the slowest step seen on a loaded host or a shared runner, never a bound on how
/// fast a step is: at about twice a step's time, a guard of 20 s aborted the join among seven idle
/// players on CI. nextest's `terminate-after` guards the whole process beyond it
/// (`.config/nextest.toml`).
pub const HANG_GUARD: Duration = Duration::from_secs(60);

/// A stretch of wall time a test measured, for its output: it prints and reports, and nothing
/// compares it, so no assertion can hold a host's speed.
///
/// ```
/// let took = mork_test_support::wall::Stopwatch::start().wall();
/// took.report("join.seconds");
/// println!("joined in {took}");
/// ```
///
/// Comparing two fails to compile:
///
/// ```compile_fail
/// let took = mork_test_support::wall::Stopwatch::start().wall();
/// assert!(took < took);
/// ```
///
/// So does comparing one with a `Duration`:
///
/// ```compile_fail
/// let took = mork_test_support::wall::Stopwatch::start().wall();
/// assert!(took < std::time::Duration::from_secs(5));
/// ```
///
/// And taking the `Duration` back out of it:
///
/// ```compile_fail
/// let took: std::time::Duration = mork_test_support::wall::Stopwatch::start().wall().into();
/// ```
#[derive(Clone, Copy)]
pub struct Wall(Duration);

impl Wall {
    /// Prints the time as the figure `name`, in seconds, the unit of a span timed once: one sample,
    /// which the measured run's comparison shows and never flags.
    pub fn report(self, name: &str) {
        report(name, self.0.as_secs_f64(), "s");
    }
}

impl fmt::Display for Wall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.2?}", self.0)
    }
}

impl fmt::Debug for Wall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// A rate a test measured over wall time, in kilobits a second: bytes over a stretch of wall time
/// follow the host's speed as the stretch does, so like a `Wall` it prints and reports, and nothing
/// compares it.
///
/// ```compile_fail
/// let rate = mork_test_support::wall::Kbit::of(1000, mork_test_support::wall::Stopwatch::start().wall());
/// assert!(rate < rate);
/// ```
#[derive(Clone, Copy, Default)]
pub struct Kbit(u64);

impl Kbit {
    /// `bytes` carried over `over`; none over a stretch too short to read.
    pub fn of(bytes: u64, over: Wall) -> Self {
        // Bits per millisecond are kilobits per second.
        let millis = u64::try_from(over.0.as_millis()).unwrap_or(u64::MAX);
        Self((bytes * 8).checked_div(millis).unwrap_or(0))
    }

    /// The higher of the two: the peak of rates sampled one after another.
    #[must_use]
    pub fn peak(self, other: Self) -> Self {
        Self(self.0.max(other.0))
    }

    /// Prints the rate as the figure `name`.
    pub fn report(self, name: &str) {
        report(name, self.0, "kbit/s");
    }
}

impl fmt::Display for Kbit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} kbit/s", self.0)
    }
}

mod sealed {
    pub trait Sealed {}
}

/// A number a figure can carry. Only the numbers here implement it, and no other crate can, so no figure
/// line can hold prose, which the measured run's reader (`tools/harness/src/figures.rs#world_figures`)
/// refuses the whole run for.
pub trait Figure: sealed::Sealed + fmt::Display + Copy {
    /// Whether the reader takes the value: a finite number of zero or more.
    fn reads(&self) -> bool;
}

macro_rules! unsigned_figures {
    ($($number:ty),*) => {$(
        impl sealed::Sealed for $number {}

        impl Figure for $number {
            fn reads(&self) -> bool {
                true
            }
        }
    )*};
}

unsigned_figures!(u8, u16, u32, u64, u128, usize);

impl sealed::Sealed for f64 {}

impl Figure for f64 {
    fn reads(&self) -> bool {
        self.is_finite() && *self >= 0.0
    }
}

/// The line a measured run reads for the figure `name` of `value` in `unit`: three words after `figure`.
///
/// # Panics
/// On a name or unit that is not one word, or a value the reader would refuse (a negative or not finite
/// `f64`): a figure that does not read voids the run, so the test fails at the source instead.
pub fn figure_line(name: &str, value: impl Figure, unit: &str) -> String {
    let word = |text: &str| !text.is_empty() && !text.contains(char::is_whitespace);
    assert!(word(name) && word(unit), "a figure's name and unit are one word each: {name:?} in {unit:?}");
    assert!(value.reads(), "the figure {name} is {value}, not a finite number of zero or more");
    format!("figure {name} {value} {unit}")
}

/// How far a quantity rose, for a figure: none when it fell, as a figure is a number of zero or more.
pub fn rise(by: i64) -> u64 {
    u64::try_from(by).unwrap_or(0)
}

/// Prints `value` as the figure `name` in `unit`, on a line of its own that a measured run reads
/// (`figure <name> <value> <unit>`). It asserts nothing about the run.
pub fn report(name: &str, value: impl Figure, unit: &str) {
    println!("{}", figure_line(name, value, unit));
}

/// Measures wall time from when it was started.
pub struct Stopwatch(Instant);

impl Stopwatch {
    pub fn start() -> Self {
        Self(Instant::now())
    }

    /// The wall time since the start.
    pub fn wall(&self) -> Wall {
        Wall(self.0.elapsed())
    }
}

/// A span measured in steps, each from the end of the one before, so that a span over its budget
/// says which step its time went to. The whole is the steps' sum, so the two never disagree. A
/// budget matches a figure by its name's end after a dot (`plan.rs#names`), so a step is named
/// apart from every budgeted figure, lest the budget judge the step.
pub struct Laps {
    started: Instant,
    last: Instant,
    steps: Vec<(&'static str, Duration)>,
}

impl Laps {
    pub fn start() -> Self {
        let now = Instant::now();
        Self { started: now, last: now, steps: Vec::new() }
    }

    /// Ends the step `name` now.
    pub fn lap(&mut self, name: &'static str) {
        let now = Instant::now();
        self.steps.push((name, now - self.last));
        self.last = now;
    }

    /// Ends the step `name` now and starts a new span from the same instant, so no gap falls
    /// between the two.
    #[must_use]
    pub fn lap_and_continue(&mut self, name: &'static str) -> Self {
        self.lap(name);
        Self { started: self.last, last: self.last, steps: Vec::new() }
    }

    /// Whether this span started at the exact instant `other`'s last step ended.
    pub fn continues(&self, other: &Self) -> bool {
        self.started == other.last
    }

    /// The names of the steps lapped so far, in order.
    pub fn step_names(&self) -> Vec<&'static str> {
        self.steps.iter().map(|(step, _)| *step).collect()
    }

    /// The span, from its start to the end of its last step.
    pub fn wall(&self) -> Wall {
        Wall(self.last - self.started)
    }

    /// Prints the span as the figure `name`, and each step as `<name>.<step>`, all in seconds as
    /// `Wall::report` prints.
    pub fn report(&self, name: &str) {
        for (figure, took) in self.figures(name) {
            took.report(&figure);
        }
    }

    fn figures(&self, name: &str) -> Vec<(String, Wall)> {
        let steps = self.steps.iter().map(|(step, took)| (format!("{name}.{step}"), Wall(*took)));
        std::iter::once((name.to_owned(), self.wall())).chain(steps).collect()
    }
}

/// How a run of measured wall times spread: how many, their median, their 99th percentile and the
/// most, for a test's output.
pub struct Spread {
    count: usize,
    p50: Duration,
    p99: Duration,
    max: Duration,
}

impl Spread {
    pub fn of(walls: impl IntoIterator<Item = Wall>) -> Self {
        let mut times: Vec<Duration> = walls.into_iter().map(|wall| wall.0).collect();
        times.sort_unstable();
        Self {
            count: times.len(),
            p50: percentile(&times, 0.5),
            p99: percentile(&times, 0.99),
            max: times.last().copied().unwrap_or_default(),
        }
    }

    /// Prints the median and the 99th percentile as the figures `<name>.p50` and `<name>.p99`, in
    /// microseconds, as a statistic over samples is; a single span (`Wall::report`) is in seconds, so
    /// a comparison tells the two apart by their unit.
    pub fn report(&self, name: &str) {
        report(&format!("{name}.p50"), self.p50.as_micros(), "us");
        report(&format!("{name}.p99"), self.p99.as_micros(), "us");
    }
}

/// The value at `share` of the way through `sorted`, in ascending order; the default for none.
#[must_use]
pub fn percentile<T: Copy + Default>(sorted: &[T], share: f64) -> T {
    // A share of a short list's length, rounded down to an index in it.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
    let index = ((sorted.len() as f64 - 1.0) * share).floor() as usize;
    sorted.get(index).copied().unwrap_or_default()
}

impl fmt::Display for Spread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "p50 {:.2?} p99 {:.2?} max {:.2?} of {}", self.p50, self.p99, self.max, self.count)
    }
}

/// A wait's guard: the wait panics once it has taken `HANG_GUARD`, saying what it waited for and,
/// when the wait tells it, how far it came and how long ago that last moved, so that a hang reads
/// apart from slowness.
pub struct HangGuard {
    started: Instant,
    progress: Option<Progress>,
}

/// How far a wait has come: `done` of `of`, last changed at `changed`.
struct Progress {
    done: u64,
    of: u64,
    changed: Instant,
}

impl HangGuard {
    pub fn start() -> Self {
        Self { started: Instant::now(), progress: None }
    }

    /// Notes that the wait has come to `done` of `of`.
    pub fn saw(&mut self, (done, of): (u64, u64)) {
        match &mut self.progress {
            Some(progress) if (progress.done, progress.of) == (done, of) => {}
            progress => *progress = Some(Progress { done, of, changed: Instant::now() }),
        }
    }

    /// Panics if the wait for `what` has taken `HANG_GUARD`.
    pub fn check(&self, what: impl fmt::Display) {
        let took = self.started.elapsed();
        if took < HANG_GUARD {
            return;
        }
        match &self.progress {
            Some(Progress { done, of, changed }) => panic!(
                "gave up waiting for {what} after {took:.1?}: {done} of {of}, unchanged for {:.1?}",
                changed.elapsed()
            ),
            None => panic!("gave up waiting for {what} after {took:.1?}"),
        }
    }

    /// The wall time since the wait began.
    pub fn wall(&self) -> Wall {
        Wall(self.started.elapsed())
    }
}

#[cfg(test)]
mod tests {
    use mork_harness::figures::{Measured, world_figures};

    use super::*;

    #[test]
    fn a_guard_names_the_wait_its_progress_and_how_long_that_stood_still() {
        let long_ago = Instant::now().checked_sub(HANG_GUARD).expect("the clock reaches back a guard"); // wall: synthetic
        let guard = HangGuard { started: long_ago, progress: Some(Progress { done: 3, of: 27, changed: long_ago }) };
        let said = std::panic::catch_unwind(|| guard.check("the chunks meshed")).expect_err("the guard gives up");
        let said = said.downcast_ref::<String>().expect("a formatted message");
        assert!(said.starts_with("gave up waiting for the chunks meshed after "), "{said}");
        assert!(said.contains(": 3 of 27, unchanged for "), "{said}");
    }

    #[test]
    fn only_progress_that_moves_restarts_its_stillness() {
        let long_ago = Instant::now().checked_sub(HANG_GUARD).expect("the clock reaches back a guard"); // wall: synthetic
        let mut guard = HangGuard { started: long_ago, progress: Some(Progress { done: 1, of: 2, changed: long_ago }) };
        guard.saw((1, 2));
        assert_eq!(guard.progress.as_ref().expect("noted").changed, long_ago, "the same progress is no change");
        guard.saw((2, 2));
        assert!(guard.progress.as_ref().expect("noted").changed > long_ago, "moved progress is a change");
    }

    #[test]
    fn a_spread_orders_its_walls() {
        let walls = [3, 1, 2].map(|ms| Wall(Duration::from_millis(ms)));
        assert_eq!(Spread::of(walls).to_string(), "p50 2.00ms p99 2.00ms max 3.00ms of 3");
    }

    #[test]
    fn a_span_in_laps_is_the_sum_of_its_steps_each_named_under_it() {
        let mut laps = Laps::start();
        laps.lap("connect");
        let mut tail = laps.lap_and_continue("held");
        assert!(tail.continues(&laps), "the continued span starts at the exact instant the last lap ended");
        tail.lap("meshed");
        let steps: Duration = laps.steps.iter().map(|(_, took)| *took).sum();
        assert_eq!(laps.wall().0, steps);
        assert_eq!(laps.wall().0 + tail.wall().0, tail.last - laps.started);
        assert_eq!(laps.step_names(), ["connect", "held"]);
        assert_eq!(tail.step_names(), ["meshed"]);
        let names: Vec<_> = laps.figures("join").into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["join", "join.connect", "join.held"]);
    }

    /// The line a test prints is the line the measured run reads, through the reader itself
    /// (`mork_harness::figures`), so neither can drift from the other unseen.
    #[test]
    fn a_figure_line_is_read_by_the_measured_runs_reader() {
        let lines = [
            figure_line("floor.0.qualifying", 954_u64, "samples"),
            figure_line("floor.0.oldest", 14_u64, "ticks"),
            figure_line("walk.mean_walked", 2.5_f64, "m"),
            figure_line("tick.cpu.p99", u128::MAX, "us"),
            figure_line("zero", 0_u8, "bytes"),
        ];
        let read = world_figures(&lines.join("\n")).expect("the reader takes every line");
        assert_eq!(read.len(), lines.len());
        assert_eq!(read["floor.0.qualifying"], Measured { value: 954.0, unit: "samples".to_owned() });
        assert_eq!(read["walk.mean_walked"].value, 2.5);
        assert_eq!(read["zero"].unit, "bytes");
    }

    #[test]
    fn a_figure_that_would_not_read_is_refused_where_it_is_made() {
        let refused = |what: fn() -> String| std::panic::catch_unwind(what).is_err();
        assert!(refused(|| figure_line("a", f64::NAN, "s")));
        assert!(refused(|| figure_line("a", f64::INFINITY, "s")));
        assert!(refused(|| figure_line("a", -1.0_f64, "s")));
        assert!(refused(|| figure_line("a b", 1_u64, "s")), "a name of two words");
        assert!(refused(|| figure_line("a", 1_u64, "mob ticks")), "a unit of two words");
        assert!(refused(|| figure_line("a", 1_u64, "")), "no unit");
    }

    #[test]
    fn a_rate_is_the_bits_a_millisecond_and_a_peak_the_higher() {
        let second = Wall(Duration::from_secs(1));
        let (low, high) = (Kbit::of(1000, second), Kbit::of(4000, second));
        assert_eq!(low.to_string(), "8 kbit/s");
        assert_eq!(low.peak(high).to_string(), "32 kbit/s");
        assert_eq!(Kbit::of(1000, Wall(Duration::ZERO)).to_string(), "0 kbit/s", "too short to read");
    }
}
