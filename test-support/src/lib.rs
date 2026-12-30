//! What the workspace's tests share and its binaries never link.
//!
//! `CountingAllocator` is the global allocator of a test binary that asserts what a stretch of code
//! allocates (D-PSG42SGCEEZ762OS): everything mork owns lives in blocks sized up front, so steady
//! play must not grow the heap, and the API thread must not touch it at all. A binary installs it
//! with `#[global_allocator] static COUNTING: CountingAllocator = CountingAllocator;`. It counts the
//! process's totals through `mork_heap`, the shipped client's counter, and its threads and groups
//! on top. The counts are the process's, shared by every thread in it, so each test needs the
//! process to itself: the suite's runner gives every test one (`.config/nextest.toml`), and a run
//! of such a binary by itself needs `--test-threads 1`. A test that judges the server's kinds of
//! thread apart names their prefixes with `name_groups` and reads each group's counts; the threads
//! are told apart by name because the code under test starts them.
//!
//! `Scratch` is a folder a test writes into and that is removed after it.
//!
//! `sources` reads the workspace's Rust sources as Rust, for the tests that hold which files a digest of source covers.
//!
//! `account` is where a long run's wall time went, phase by phase.
//!
//! `perf` is a thread's own cycle and instruction counts, for the diagnostics that ask why a stretch of work was slow.
//!
//! `wall` is the wall time a test may measure, and the one limit it may put on it.

// An allocator is unsafe by its trait's contract; it only counts, and hands every call to the system's.
#![allow(unsafe_code)]

pub mod account;
pub mod assets;
pub mod content;
pub mod perf;
mod scratch;
pub mod sources;
pub mod wall;

pub use scratch::Scratch;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicI64, AtomicU64};

use mork_heap::HeapCounts;

/// The kinds of thread whose heap use a test judges apart from the rest of the process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Sim,
    Generation,
    Network,
    /// The client core's net runtime, in a process that runs a client beside a server.
    ClientNetwork,
}

/// The name each group's threads start with.
#[derive(Clone, Copy, Debug)]
pub struct GroupNames {
    pub sim: &'static str,
    pub generation: &'static str,
    pub network: &'static str,
    pub client_network: &'static str,
}

/// The groups, and the one for every thread that is in none of them.
const GROUPS: usize = 5;
const OTHER: u8 = 4;
/// What a thread's group is before it has been looked up.
const UNKNOWN: u8 = u8::MAX;

static NAMES: OnceLock<GroupNames> = OnceLock::new();
static GROUP_ALLOCATIONS: [AtomicU64; GROUPS] = [const { AtomicU64::new(0) }; GROUPS];
static GROUP_LIVE_BYTES: [AtomicI64; GROUPS] = [const { AtomicI64::new(0) }; GROUPS];
static GROUP_PEAK_BYTES: [AtomicI64; GROUPS] = [const { AtomicI64::new(0) }; GROUPS];

thread_local! {
    /// Allocations made by this thread. A `const` cell with no destructor, so reading it never
    /// allocates, which an allocator must not do.
    static THREAD_ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
    /// The bytes this thread allocated less those it freed, so the other tests running meanwhile
    /// do not show in what one thread's stretch of code left allocated.
    static THREAD_LIVE_BYTES: Cell<i64> = const { Cell::new(0) };
    /// The bytes this thread asked for, freed or not, so a copy made and dropped again still shows.
    static THREAD_BYTES: Cell<u64> = const { Cell::new(0) };
    static THREAD_GROUP: Cell<u8> = const { Cell::new(UNKNOWN) };
}

/// Counts every allocation and free, in the process, per thread and per group of threads, and
/// leaves the work to `System`.
pub struct CountingAllocator;

/// An allocation's size as the live count's type: no allocation is larger than `isize::MAX`.
fn signed(bytes: usize) -> i64 {
    i64::try_from(bytes).unwrap_or(i64::MAX)
}

/// Names the threads of each group; until it is called every thread counts as no group's. Once.
pub fn name_groups(names: GroupNames) {
    NAMES.set(names).expect("the groups are named once");
}

/// The group of the calling thread, from its name, looked up on its first allocation.
fn group_of_this_thread() -> usize {
    THREAD_GROUP
        .try_with(|cell| {
            if cell.get() == UNKNOWN {
                let Some(names) = NAMES.get() else { return OTHER };
                // Whatever the lookup allocates counts as no group's.
                cell.set(OTHER);
                let current = std::thread::current();
                let name = current.name().unwrap_or("");
                let group = if name.starts_with(names.sim) {
                    Group::Sim as u8
                } else if name.starts_with(names.generation) {
                    Group::Generation as u8
                } else if name.starts_with(names.network) {
                    Group::Network as u8
                } else if name.starts_with(names.client_network) {
                    Group::ClientNetwork as u8
                } else {
                    OTHER
                };
                cell.set(group);
            }
            cell.get()
        })
        .map_or(OTHER as usize, usize::from)
}

fn count_thread_bytes(bytes: usize) {
    let bytes = u64::try_from(bytes).unwrap_or(u64::MAX);
    let _ = THREAD_BYTES.try_with(|asked| asked.set(asked.get().saturating_add(bytes)));
}

fn count_allocation(bytes: usize) {
    mork_heap::count_allocation(bytes);
    count_thread_bytes(bytes);
    record_allocation(signed(bytes));
}

/// Count a successful realloc as one change, not a dip followed by a rise: the latter
/// could hide a concurrent allocation at the peak.
fn record_allocation(delta: i64) {
    let group = group_of_this_thread();
    GROUP_ALLOCATIONS[group].fetch_add(1, Relaxed);
    let now = GROUP_LIVE_BYTES[group].fetch_add(delta, Relaxed) + delta;
    GROUP_PEAK_BYTES[group].fetch_max(now, Relaxed);
    // A thread being torn down has no counter left; its allocations still count in the process's.
    let _ = THREAD_ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
    let _ = THREAD_LIVE_BYTES.try_with(|live| live.set(live.get() + delta));
}

fn count_free(bytes: usize) {
    mork_heap::count_free(bytes);
    GROUP_LIVE_BYTES[group_of_this_thread()].fetch_sub(signed(bytes), Relaxed);
    let _ = THREAD_LIVE_BYTES.try_with(|live| live.set(live.get() - signed(bytes)));
}

// SAFETY: every call is passed on to `System` unchanged; the counting touches only atomics and a
// thread-local cell, and allocates nothing.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's contract is `System`'s.
        let at = unsafe { System.alloc(layout) };
        if !at.is_null() {
            count_allocation(layout.size());
        }
        at
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's contract is `System`'s.
        let at = unsafe { System.alloc_zeroed(layout) };
        if !at.is_null() {
            count_allocation(layout.size());
        }
        at
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        // SAFETY: the caller's contract is `System`'s.
        unsafe { System.dealloc(at, layout) };
        count_free(layout.size());
    }

    /// A reallocation is a new allocation and the free of the old one, however `System` does it.
    unsafe fn realloc(&self, at: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: the caller's contract is `System`'s.
        let moved = unsafe { System.realloc(at, layout, new_size) };
        if !moved.is_null() {
            mork_heap::count_free(layout.size());
            mork_heap::count_allocation(new_size);
            count_thread_bytes(new_size);
            record_allocation(signed(new_size) - signed(layout.size()));
        }
        moved
    }
}

/// How many allocations and frees the whole process had made when it was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    pub allocations: u64,
    pub frees: u64,
}

impl Counts {
    pub fn now() -> Self {
        let HeapCounts { allocations, frees, .. } = HeapCounts::now();
        Self { allocations, frees }
    }

    /// What happened between `earlier` and this reading.
    #[must_use]
    pub fn since(&self, earlier: &Self) -> Self {
        Self { allocations: self.allocations - earlier.allocations, frees: self.frees - earlier.frees }
    }
}

/// The bytes the process holds allocated now.
pub fn live_bytes() -> i64 {
    HeapCounts::now().live_bytes
}

/// Allocations the calling thread has made since it started.
pub fn thread_allocations() -> u64 {
    THREAD_ALLOCATIONS.with(Cell::get)
}

/// The bytes the calling thread has asked for since it started, freed or not.
pub fn thread_allocated_bytes() -> u64 {
    THREAD_BYTES.with(Cell::get)
}

/// The bytes the calling thread has allocated and freed again itself, net: a stretch of code on
/// one thread that leaves nothing allocated leaves this where it was.
pub fn thread_live_bytes() -> i64 {
    THREAD_LIVE_BYTES.with(Cell::get)
}

/// Allocations the threads of `group` have made since the groups were named.
pub fn group_allocations(group: Group) -> u64 {
    GROUP_ALLOCATIONS[group as usize].load(Relaxed)
}

/// High water of `group_live_bytes` since naming. Like the live count this charges a free to
/// the thread doing it, not to the original allocator. Compare in an isolated test process.
pub fn group_peak_bytes(group: Group) -> i64 {
    GROUP_PEAK_BYTES[group as usize].load(Relaxed)
}

/// The bytes the threads of `group` have allocated less those they have freed.
pub fn group_live_bytes(group: Group) -> i64 {
    GROUP_LIVE_BYTES[group as usize].load(Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[global_allocator]
    static COUNTING: CountingAllocator = CountingAllocator;

    /// The negative control of every test that asserts nothing was allocated.
    #[test]
    fn an_allocation_counts_in_its_thread_and_in_the_process() {
        let (before, thread_before, live_before) = (Counts::now(), thread_allocations(), live_bytes());
        let kept = std::hint::black_box(vec![0_u8; 100]);
        // The harness's own threads may allocate meanwhile, so the process's counts are bounds.
        assert_eq!(thread_allocations() - thread_before, 1);
        assert!(Counts::now().since(&before).allocations >= 1);
        assert!(live_bytes() - live_before >= 100);
        let live_kept = live_bytes();
        drop(kept);
        assert!(Counts::now().since(&before).frees >= 1);
        assert!(live_bytes() < live_kept);
    }
}
