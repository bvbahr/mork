//! The C API's refusals, called as C calls them. One test: the API allows one live core per
//! process, so these steps must not run beside each other.

// The calls are the C API's, and C passes raw pointers.
#![allow(unsafe_code)]

use std::alloc::{Layout, alloc_zeroed, dealloc};
use std::ffi::c_void;
use std::ptr::{null, null_mut};

use mork_capi::state::{MORK_API_VERSION, MorkConfig, MorkCore, MorkResult};
use mork_capi::{mork_core_footprint, mork_core_init, mork_core_pump, mork_core_shutdown, mork_core_view};

fn config() -> MorkConfig {
    MorkConfig {
        api_version: MORK_API_VERSION,
        net_threads: 1,
        link_latency_ms: 0,
        link_loss_permille: 0,
        link_seed: 0,
        crash_log_path: null(),
    }
}

/// A zeroed block the size and alignment the core asks for.
struct Block(*mut u8, Layout);

impl Block {
    fn new() -> Self {
        // SAFETY: the config is valid.
        let footprint = unsafe { mork_core_footprint(&config()) };
        let layout = Layout::from_size_align(footprint.bytes, footprint.alignment).expect("a valid layout");
        // SAFETY: the layout has a non-zero size.
        Self(unsafe { alloc_zeroed(layout) }, layout)
    }

    fn init(&self) -> (MorkResult, *mut MorkCore) {
        init(self.0, self.1.size(), &config())
    }
}

impl Drop for Block {
    fn drop(&mut self) {
        // SAFETY: allocated with this layout, and every core in it has been shut down.
        unsafe { dealloc(self.0, self.1) };
    }
}

/// `mork_core_init` with whatever the caller says: the handle comes back with the result.
fn init(block: *mut u8, len: usize, config: *const MorkConfig) -> (MorkResult, *mut MorkCore) {
    let mut core: *mut MorkCore = null_mut();
    // SAFETY: the block, where there is one, is a live allocation of `len` bytes; the config is valid or null.
    let result = unsafe { mork_core_init(block.cast::<c_void>(), len, config, &raw mut core) };
    (result, core)
}

fn shutdown(core: *mut MorkCore) {
    // SAFETY: a handle from `init`, whose block is still allocated; shutting down twice is allowed.
    unsafe { mork_core_shutdown(core) };
}

#[test]
fn the_api_refuses_what_it_cannot_run_and_allows_one_core_at_a_time() {
    let (first, second) = (Block::new(), Block::new());

    for (what, (result, core), expected) in [
        ("no block", init(null_mut(), 0, &config()), MorkResult::BadBlock),
        ("a block too small", init(first.0, 8, &config()), MorkResult::BadBlock),
        ("no config", init(first.0, first.1.size(), null()), MorkResult::BadArgument),
    ] {
        assert_eq!(result, expected, "{what}");
        assert!(core.is_null(), "{what} leaves no handle");
    }

    let (result, live) = first.init();
    assert_eq!(result, MorkResult::Ok);
    let (result, other) = second.init();
    assert_eq!(result, MorkResult::AlreadyLive);
    assert!(other.is_null());
    // The live core was not disturbed by the refused init.
    // SAFETY: `live` is the live core.
    unsafe { mork_core_pump(live) };
    // SAFETY: as above.
    assert!(!unsafe { mork_core_view(live) }.is_null());

    shutdown(live);
    let (result, next) = second.init();
    assert_eq!(result, MorkResult::Ok, "a shut-down core makes room for the next");
    // A stale handle's second shutdown must not free the slot of the core that took its place.
    shutdown(live);
    assert_eq!(first.init().0, MorkResult::AlreadyLive);
    shutdown(next);
}
