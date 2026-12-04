//! A counting global allocator: allocations and bytes per lifecycle phase, on every thread.
//!
//! Workers allocate on their own threads, so the counters are process-wide atomics. The
//! frozen phase must stay at zero (D-PSG42SGCEEZ762OS); the other phases show what setup costs.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed};

/// The lifecycle phases the memory budget is reported in.
#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MorkPhase {
    /// Process block: init, worker start, and the time between sessions.
    Process = 0,
    /// Session block provided, content loading.
    Session = 1,
    /// Frozen: core code, on any thread, must not allocate any more.
    Frozen = 2,
}

pub const MORK_PHASE_COUNT: usize = 3;

static PHASE: AtomicU8 = AtomicU8::new(MorkPhase::Process as u8);

struct Counter {
    allocs: AtomicU64,
    bytes: AtomicU64,
}

impl Counter {
    const fn new() -> Self {
        Self { allocs: AtomicU64::new(0), bytes: AtomicU64::new(0) }
    }
}

static COUNTERS: [Counter; MORK_PHASE_COUNT] = [const { Counter::new() }; MORK_PHASE_COUNT];

pub struct CountingAllocator;

impl CountingAllocator {
    fn record(bytes: usize) {
        let counter = &COUNTERS[PHASE.load(Relaxed) as usize];
        counter.allocs.fetch_add(1, Relaxed);
        counter.bytes.fetch_add(bytes as u64, Relaxed);
    }
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        Self::record(layout.size());
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        Self::record(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        Self::record(new_size);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

pub fn set_phase(phase: MorkPhase) {
    PHASE.store(phase as u8, Relaxed);
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MorkAllocCounters {
    pub allocs: u64,
    pub bytes: u64,
}

/// Cumulative allocation counts, indexed by `MorkPhase`.
#[repr(C)]
pub struct MorkAllocReport {
    pub phases: [MorkAllocCounters; MORK_PHASE_COUNT],
}

pub fn report() -> MorkAllocReport {
    MorkAllocReport {
        phases: std::array::from_fn(|phase| MorkAllocCounters {
            allocs: COUNTERS[phase].allocs.load(Relaxed),
            bytes: COUNTERS[phase].bytes.load(Relaxed),
        }),
    }
}
