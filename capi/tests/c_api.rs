//! The C API's refusals, called as C calls them. One test touches a live core: the API allows
//! one per process, so those steps must not run beside each other.

// The calls are the C API's, and C passes raw pointers.
#![allow(unsafe_code)]

use std::alloc::{Layout, alloc_zeroed, dealloc};
use std::ffi::c_void;
use std::ptr::{null, null_mut};

use mork_capi::state::{MORK_API_VERSION, MorkConfig, MorkCore, MorkFootprint, MorkResult};
use mork_capi::{mork_core_footprint, mork_core_init, mork_core_pump, mork_core_shutdown, mork_core_view};

/// What an out-param holds before a call, to see whether the call wrote it.
const SENTINEL: usize = 0x05e4_71e1;

fn config() -> MorkConfig {
    MorkConfig {
        api_version: MORK_API_VERSION,
        net_threads: 1,
        worker_threads: 1,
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
        let footprint = footprint(&config()).expect("the config is accepted");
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

fn footprint(config: &MorkConfig) -> Result<MorkFootprint, MorkResult> {
    let mut footprint = MorkFootprint { bytes: SENTINEL, alignment: SENTINEL };
    // SAFETY: the config and the out-param are valid.
    match unsafe { mork_core_footprint(config, &raw mut footprint) } {
        MorkResult::Ok => Ok(footprint),
        refusal => {
            assert_eq!((footprint.bytes, footprint.alignment), (SENTINEL, SENTINEL), "a refusal writes nothing");
            Err(refusal)
        }
    }
}

/// `mork_core_init` with whatever the caller says: the handle comes back with the result.
fn init(block: *mut u8, len: usize, config: *const MorkConfig) -> (MorkResult, *mut MorkCore) {
    let mut core = SENTINEL as *mut MorkCore;
    // SAFETY: the block, where there is one, is a live allocation of `len` bytes; the config is valid or null.
    let result = unsafe { mork_core_init(block.cast::<c_void>(), len, config, &raw mut core) };
    if result != MorkResult::Ok {
        assert_eq!(core as usize, SENTINEL, "a refusal writes no handle");
        return (result, null_mut());
    }
    (result, core)
}

fn shutdown(core: *mut MorkCore) -> MorkResult {
    // SAFETY: a handle from `init`, whose block is still allocated; a stale one is refused unread.
    unsafe { mork_core_shutdown(core) }
}

fn pump(core: *mut MorkCore) -> MorkResult {
    // SAFETY: as `shutdown`.
    unsafe { mork_core_pump(core) }
}

#[test]
fn the_api_refuses_what_it_cannot_run_and_allows_one_core_at_a_time() {
    let (first, second) = (Block::new(), Block::new());

    for (what, (result, core), expected) in [
        ("no block", init(null_mut(), 0, &config()), MorkResult::BadBlock),
        ("a block too small", init(first.0, 8, &config()), MorkResult::BadBlock),
        ("no config", init(first.0, first.1.size(), null()), MorkResult::BadArgument),
        (
            "another API version",
            init(first.0, first.1.size(), &MorkConfig { api_version: MORK_API_VERSION + 1, ..config() }),
            MorkResult::VersionMismatch,
        ),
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
    assert_eq!(pump(live), MorkResult::Ok);
    // SAFETY: `live` is the live core.
    assert!(!unsafe { mork_core_view(live) }.is_null());

    assert_eq!(shutdown(live), MorkResult::Ok);
    // The block of the shut-down core is as good as freed: nothing may read it again.
    assert_eq!(pump(live), MorkResult::BadArgument, "a pump after shutdown is refused");
    // SAFETY: a refused handle is not dereferenced.
    assert!(unsafe { mork_core_view(live) }.is_null(), "so is the view");
    assert_eq!(shutdown(live), MorkResult::BadArgument, "and a second shutdown");
    let (result, next) = second.init();
    assert_eq!(result, MorkResult::Ok, "a shut-down core makes room for the next");
    // A stale handle's calls must not touch the core that took the slot.
    assert_eq!(shutdown(live), MorkResult::BadArgument);
    assert_eq!(first.init().0, MorkResult::AlreadyLive);
    assert_eq!(pump(null_mut()), MorkResult::BadArgument, "a null handle is refused");

    // The core answers its own thread only.
    let handle = next as usize;
    let from_elsewhere = std::thread::spawn(move || {
        let core = handle as *mut MorkCore;
        // SAFETY: the core is live, and the API refuses this thread before it reads the core.
        (pump(core), unsafe { mork_core_view(core) }.is_null(), shutdown(core))
    })
    .join()
    .expect("the thread ends");
    assert_eq!(from_elsewhere, (MorkResult::WrongThread, true, MorkResult::WrongThread));
    assert_eq!(shutdown(next), MorkResult::Ok);
}

#[test]
fn the_footprint_tells_a_version_mismatch_from_a_bad_config() {
    assert!(footprint(&config()).is_ok());
    assert_eq!(footprint(&MorkConfig { api_version: 0, ..config() }).err(), Some(MorkResult::VersionMismatch));
    assert_eq!(footprint(&MorkConfig { net_threads: 0, ..config() }).err(), Some(MorkResult::BadArgument));
    // SAFETY: null is allowed for both.
    assert_eq!(unsafe { mork_core_footprint(null(), null_mut()) }, MorkResult::BadArgument);
}
