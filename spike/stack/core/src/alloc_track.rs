//! A tagging global allocator: counts allocations and bytes per phase and per owner.
//!
//! Owner is a property of the calling thread (and, within a thread, of a scope). Everything on
//! the API caller's thread is `Core`; the async runtime's workers and any scope that wraps
//! third-party setup are `Runtime`, the named exception of D-PSG42SGCEEZ762OS.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering::Relaxed};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Owner {
    Core = 0,
    Runtime = 1,
}

/// The lifecycle phases the memory budget is reported in.
#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MorkPhase {
    /// Process block: init, and the time between sessions.
    Process = 0,
    /// Connected, waiting for the server's capacities.
    Handshake = 1,
    /// Session block provided, content loading.
    Session = 2,
    /// Frozen: core-owned code must not allocate any more.
    Frozen = 3,
}

pub const MORK_PHASE_COUNT: usize = 4;

thread_local! {
    static OWNER: Cell<Owner> = const { Cell::new(Owner::Core) };
}

static PHASE: AtomicU8 = AtomicU8::new(MorkPhase::Process as u8);

struct Counter {
    allocs: AtomicU64,
    bytes: AtomicU64,
}

impl Counter {
    const fn new() -> Self {
        Self { allocs: AtomicU64::new(0), bytes: AtomicU64::new(0) }
    }

    fn record(&self, bytes: usize) {
        self.allocs.fetch_add(1, Relaxed);
        self.bytes.fetch_add(bytes as u64, Relaxed);
    }

    fn read(&self) -> MorkAllocCounters {
        MorkAllocCounters { allocs: self.allocs.load(Relaxed), bytes: self.bytes.load(Relaxed) }
    }
}

/// Indexed `[owner][phase]`.
static COUNTERS: [[Counter; MORK_PHASE_COUNT]; 2] =
    [const { [const { Counter::new() }; MORK_PHASE_COUNT] }; 2];

pub struct TrackingAllocator;

impl TrackingAllocator {
    fn record(bytes: usize) {
        // A thread being torn down has no owner left to ask; it counts as the core's.
        let owner = OWNER.try_with(Cell::get).unwrap_or(Owner::Core);
        COUNTERS[owner as usize][PHASE.load(Relaxed) as usize].record(bytes);
    }
}

unsafe impl GlobalAlloc for TrackingAllocator {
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
static ALLOCATOR: TrackingAllocator = TrackingAllocator;

pub fn set_phase(phase: MorkPhase) {
    PHASE.store(phase as u8, Relaxed);
}

/// Marks the calling thread as the runtime's: for threads the runtime starts.
pub fn mark_thread_as_runtime() {
    OWNER.with(|owner| owner.set(Owner::Runtime));
}

/// Runs `f` with this thread's allocations attributed to the runtime.
pub fn as_runtime<R>(f: impl FnOnce() -> R) -> R {
    let previous = OWNER.with(|owner| owner.replace(Owner::Runtime));
    let result = f();
    OWNER.with(|owner| owner.set(previous));
    result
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
    pub core: [MorkAllocCounters; MORK_PHASE_COUNT],
    pub runtime: [MorkAllocCounters; MORK_PHASE_COUNT],
}

pub fn report() -> MorkAllocReport {
    let read = |owner: Owner| std::array::from_fn(|phase| COUNTERS[owner as usize][phase].read());
    MorkAllocReport { core: read(Owner::Core), runtime: read(Owner::Runtime) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Phase is process-wide and tests run in parallel, so this checks totals only.
    #[test]
    fn attributes_by_scope() {
        let total = |counters: &[MorkAllocCounters; MORK_PHASE_COUNT]| counters.iter().map(|c| c.allocs).sum::<u64>();
        let before = report();
        let kept = std::hint::black_box(Box::new([0u8; 64]));
        let mid = report();
        let scoped = as_runtime(|| std::hint::black_box(Box::new([0u8; 64])));
        let after = report();
        assert!(total(&mid.core) > total(&before.core));
        assert!(total(&after.runtime) > total(&mid.runtime));
        drop((kept, scoped));
    }
}
