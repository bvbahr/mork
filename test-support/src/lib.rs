//! What the workspace's tests share and its binaries never link.
//!
//! `CountingAllocator` is the global allocator of a test binary that asserts what a stretch of code
//! allocates (D-PSG42SGCEEZ762OS): everything mork owns lives in blocks sized up front, so steady
//! play must not grow the heap, and the API thread must not touch it at all. A binary installs it
//! with `#[global_allocator] static COUNTING: CountingAllocator = CountingAllocator;`, and runs its
//! tests one at a time, since the process's counts are shared by every thread in it.

// An allocator is unsafe by its trait's contract; it only counts, and hands every call to the system's.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicI64, AtomicU64};

static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
static FREES: AtomicU64 = AtomicU64::new(0);
/// The bytes allocated and not yet freed, as one counter, so that one read of it is a moment's
/// true value; two totals read one after the other would be two moments.
static LIVE_BYTES: AtomicI64 = AtomicI64::new(0);

thread_local! {
    /// Allocations made by this thread. A `const` cell with no destructor, so reading it never
    /// allocates, which an allocator must not do.
    static THREAD_ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
    /// The bytes this thread allocated less those it freed, so the other tests running meanwhile
    /// do not show in what one thread's stretch of code left allocated.
    static THREAD_LIVE_BYTES: Cell<i64> = const { Cell::new(0) };
}

/// Counts every allocation and free, in the process and per thread, and leaves the work to `System`.
pub struct CountingAllocator;

/// An allocation's size as the live count's type: no allocation is larger than `isize::MAX`.
fn signed(bytes: usize) -> i64 {
    i64::try_from(bytes).unwrap_or(i64::MAX)
}

fn count_allocation(bytes: usize) {
    ALLOCATIONS.fetch_add(1, Relaxed);
    LIVE_BYTES.fetch_add(signed(bytes), Relaxed);
    // A thread being torn down has no counter left; its allocations still count in the process's.
    let _ = THREAD_ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
    let _ = THREAD_LIVE_BYTES.try_with(|live| live.set(live.get() + signed(bytes)));
}

fn count_free(bytes: usize) {
    FREES.fetch_add(1, Relaxed);
    LIVE_BYTES.fetch_sub(signed(bytes), Relaxed);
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
            count_free(layout.size());
            count_allocation(new_size);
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
        Self { allocations: ALLOCATIONS.load(Relaxed), frees: FREES.load(Relaxed) }
    }

    /// What happened between `earlier` and this reading.
    #[must_use]
    pub fn since(&self, earlier: &Self) -> Self {
        Self { allocations: self.allocations - earlier.allocations, frees: self.frees - earlier.frees }
    }
}

/// The bytes the process holds allocated now.
pub fn live_bytes() -> i64 {
    LIVE_BYTES.load(Relaxed)
}

/// Allocations the calling thread has made since it started.
pub fn thread_allocations() -> u64 {
    THREAD_ALLOCATIONS.with(Cell::get)
}

/// The bytes the calling thread has allocated and freed again itself, net: a stretch of code on
/// one thread that leaves nothing allocated leaves this where it was.
pub fn thread_live_bytes() -> i64 {
    THREAD_LIVE_BYTES.with(Cell::get)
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
