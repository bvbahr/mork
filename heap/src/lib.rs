//! The Rust heap, counted: every allocation and free Rust's global allocator hands the system, as
//! process totals; what C code allocates through its own library is not among them. One mechanism
//! for every reader: the shipped client's library installs `CountingAllocator` (its `heap-counts`
//! feature), and the tests' allocator (`mork_test_support::CountingAllocator`) counts through
//! `count_allocation` and `count_free`,
//! keeping its threads' and groups' counts on top, so the client's rows and the allocation tests read
//! one count. A crate of its own, depending on nothing, so the client's library and test-support both
//! reach it, and test-support stays out of every binary.
//!
//! The counts start at zero with the process and are never cleared: a reader takes the difference of
//! two readings (`HeapCounts::since`). Where no counting allocator is installed they stay zero.

// An allocator is unsafe by its trait's contract; it only counts, and hands every call to the system's.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicI64, AtomicU64};

static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
static FREES: AtomicU64 = AtomicU64::new(0);
/// The bytes asked for, freed or not.
static BYTES: AtomicU64 = AtomicU64::new(0);
/// The bytes allocated and not yet freed, as one counter, so that one read of it is a moment's
/// true value; two totals read one after the other would be two moments.
static LIVE_BYTES: AtomicI64 = AtomicI64::new(0);

/// An allocation's size as the live count's type: no allocation is larger than `isize::MAX`.
fn signed(bytes: usize) -> i64 {
    i64::try_from(bytes).unwrap_or(i64::MAX)
}

/// Counts an allocation of `bytes` the system made. It allocates nothing, as an allocator must not.
pub fn count_allocation(bytes: usize) {
    ALLOCATIONS.fetch_add(1, Relaxed);
    BYTES.fetch_add(u64::try_from(bytes).unwrap_or(u64::MAX), Relaxed);
    LIVE_BYTES.fetch_add(signed(bytes), Relaxed);
}

/// Counts the free of an allocation of `bytes`. It allocates nothing.
pub fn count_free(bytes: usize) {
    FREES.fetch_add(1, Relaxed);
    LIVE_BYTES.fetch_sub(signed(bytes), Relaxed);
}

/// What the Rust heap had counted when it was read: each a load of its own, so a count another
/// thread is making may be in one and not yet in another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeapCounts {
    pub allocations: u64,
    pub frees: u64,
    /// The bytes asked for.
    pub bytes: u64,
    /// The bytes allocated and not yet freed.
    pub live_bytes: i64,
}

impl HeapCounts {
    pub fn now() -> Self {
        Self {
            allocations: ALLOCATIONS.load(Relaxed),
            frees: FREES.load(Relaxed),
            bytes: BYTES.load(Relaxed),
            live_bytes: LIVE_BYTES.load(Relaxed),
        }
    }

    /// What was allocated, freed and asked for between `earlier` and this reading, with the live
    /// bytes of this one.
    #[must_use]
    pub const fn since(&self, earlier: &Self) -> Self {
        Self {
            allocations: self.allocations.saturating_sub(earlier.allocations),
            frees: self.frees.saturating_sub(earlier.frees),
            bytes: self.bytes.saturating_sub(earlier.bytes),
            live_bytes: self.live_bytes,
        }
    }
}

/// The global allocator that counts the process's heap and leaves the work to `System`.
pub struct CountingAllocator;

// SAFETY: every call is passed on to `System` unchanged; the counting touches only atomics, and
// allocates nothing.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[global_allocator]
    static COUNTING: CountingAllocator = CountingAllocator;

    #[test]
    fn an_allocation_and_its_free_are_counted_in_the_process() {
        let before = HeapCounts::now();
        let kept = std::hint::black_box(vec![0_u8; 100]);
        // The harness's own threads may allocate meanwhile, so the counts are bounds.
        let held = HeapCounts::now().since(&before);
        assert!(held.allocations >= 1 && held.bytes >= 100, "{held:?}");
        assert!(held.live_bytes - before.live_bytes >= 100, "{held:?}");
        drop(kept);
        let after = HeapCounts::now().since(&before);
        assert!(after.frees >= 1 && after.live_bytes < held.live_bytes, "{after:?}");
    }
}
