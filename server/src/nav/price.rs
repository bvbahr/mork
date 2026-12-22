//! Throwaway: what a tick of the sim spends on routes, one row a tick, for `scenario::route_budgets`. The stages are
//! timed as DESIGN.md's prototype table had them: the monotonic clock round each, the tick by the thread's CPU, and a
//! fixed spin before and after it that tells which clock the processor ran at.
#![allow(clippy::all, clippy::pedantic, clippy::disallowed_methods, dead_code, reason = "a prototype, never merged")]

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use mork_core::thread_cpu;

/// What is timed. The first three always, the rest where the clocks are asked for, as each costs what it times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Part {
    Goals,
    Builds,
    /// The headings mobs read as they step, outside the builds.
    Heading,
    /// One look over the followers not yet found.
    Look,
    /// One column's scan, and one edge's test.
    Scan,
    Edge,
    /// The choice of the next goal, clearing the box for it included.
    Choose,
    Clear,
    /// What each tick does of slots, waits and wanted goals before it builds.
    Before,
}

pub const PARTS: [&str; 9] = ["goals", "builds", "heading", "look", "scan", "edge", "choose", "clear", "before"];

/// One tick, in nanoseconds but for the counts.
#[derive(Clone, Copy, Debug, Default)]
pub struct Row {
    pub tick: u64,
    pub cpu: u64,
    pub spin_before: u64,
    pub spin_after: u64,
    pub builds_cpu: u64,
    pub units: u64,
    pub graph_units: u64,
    /// Followers looked for.
    pub sought: u64,
    pub budget: u64,
    pub hunters: u64,
    pub routed: u64,
    pub wanted: u64,
    /// By `PARTS`: all of it, how often, and the longest one.
    pub spent: [u64; PARTS.len()],
    pub times: [u64; PARTS.len()],
    pub longest: [u64; PARTS.len()],
}

static KEEPING: AtomicBool = AtomicBool::new(false);
static CLOCKS: AtomicBool = AtomicBool::new(false);
static ROWS: Mutex<Vec<Row>> = Mutex::new(Vec::new());

thread_local! {
    static NOW: RefCell<Row> = RefCell::new(Row::default());
}

/// Keeps a row a tick from now on, with a clock round every part where `clocks`; those kept before are dropped.
pub fn keep(clocks: bool) {
    drop(take());
    CLOCKS.store(clocks, Ordering::Relaxed);
    KEEPING.store(true, Ordering::Relaxed);
}

/// The rows kept, and no more of them.
pub fn take() -> Vec<Row> {
    KEEPING.store(false, Ordering::Relaxed);
    std::mem::take(&mut *ROWS.lock().unwrap_or_else(PoisonError::into_inner))
}

fn nanos(time: Duration) -> u64 {
    u64::try_from(time.as_nanos()).unwrap_or(u64::MAX)
}

/// A fixed piece of integer work, by the thread's CPU: the one DESIGN.md's table was scaled by.
fn spin() -> u64 {
    let started = thread_cpu::used();
    let mut x = 0x9E37_79B9_7F4A_7C15_u64;
    for n in 0..30_000_u64 {
        x = std::hint::black_box((x ^ n).wrapping_mul(0xBF58_476D_1CE4_E5B9));
    }
    std::hint::black_box(x);
    thread_cpu::since(started).map_or(0, nanos)
}

pub(crate) fn begin(tick: u64) {
    if KEEPING.load(Ordering::Relaxed) {
        let spin_before = spin();
        NOW.with_borrow_mut(|row| *row = Row { tick, spin_before, ..Row::default() });
    }
}

pub(crate) fn end(cpu: Option<Duration>) {
    if KEEPING.load(Ordering::Relaxed) {
        let spin_after = spin();
        let row = NOW.with_borrow(|row| Row { cpu: cpu.map_or(0, nanos), spin_after, ..*row });
        ROWS.lock().unwrap_or_else(PoisonError::into_inner).push(row);
    }
}

pub(crate) fn note(set: impl FnOnce(&mut Row)) {
    if KEEPING.load(Ordering::Relaxed) {
        NOW.with_borrow_mut(set);
    }
}

pub(crate) fn timed<T>(part: Part, run: impl FnOnce() -> T) -> T {
    let always = matches!(part, Part::Goals | Part::Builds | Part::Heading);
    if !(if always { KEEPING.load(Ordering::Relaxed) } else { CLOCKS.load(Ordering::Relaxed) }) {
        return run();
    }
    let started = Instant::now();
    let done = run();
    let took = nanos(started.elapsed());
    NOW.with_borrow_mut(|row| {
        let at = part as usize;
        row.spent[at] += took;
        row.times[at] += 1;
        row.longest[at] = row.longest[at].max(took);
    });
    done
}

/// `timed`, and by the thread's CPU too, which leaves out what ran in its place.
pub(crate) fn timed_builds(run: impl FnOnce()) {
    let started = thread_cpu::used();
    timed(Part::Builds, run);
    let took = thread_cpu::since(started).map_or(0, nanos);
    note(|row| row.builds_cpu = took);
}

static CHOICE: AtomicBool = AtomicBool::new(false);

/// The next server started first prints what the choice of the next goal takes at sizes no scenario reaches.
pub fn ask_choice() {
    CHOICE.store(true, Ordering::Relaxed);
}

pub(crate) fn choice_asked() -> bool {
    CHOICE.swap(false, Ordering::Relaxed)
}

/// What `timed` reads into a part that takes no time, the median of a thousand.
pub fn clock_cost() -> u64 {
    let mut reads: Vec<u64> = (0..1000).map(|_| nanos(Instant::now().elapsed())).collect();
    reads.sort_unstable();
    reads[500]
}
