//! The C API. Opaque handle, plain data, no callbacks, main thread only.
//! Refusals are a null, zero or `MorkResult`; a panic aborts (see `panic_hook`).
//! Every function taking a `MorkCore*` needs one from `mork_core_init` that is not shut down.

// Every function here shares one safety contract, stated in the module doc: a live handle.
#![allow(clippy::missing_safety_doc)]

use core::ffi::c_void;
use core::ptr::NonNull;

use crate::alloc_track::{self, MorkAllocReport};
use crate::payload::{self, MorkKind};
use crate::session::{MorkSessionSpec, MorkSlotView};
use crate::state::{self, MorkConfig, MorkCore, MorkFootprint, MorkResult, MorkView};
use crate::{clock, panic_hook};

/// What the process block must be like for `config`; zeroed when the config is refused.
///
/// # Safety
/// `config` must be null or point to a valid `MorkConfig`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_footprint(config: *const MorkConfig) -> MorkFootprint {
    // SAFETY: the caller guarantees validity.
    let config = unsafe { config.as_ref() };
    config.and_then(state::footprint).unwrap_or(MorkFootprint { bytes: 0, alignment: 0 })
}

/// Initialises the core inside the client's block and starts its workers; null when the
/// config or block is refused.
///
/// # Safety
/// `block` must be valid for `len` bytes and stay owned by the core until shutdown;
/// `config` must be null or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_init(block: *mut c_void, len: usize, config: *const MorkConfig) -> *mut MorkCore {
    panic_hook::install();
    // SAFETY: the caller guarantees validity.
    let Some(config) = (unsafe { config.as_ref() }) else {
        return core::ptr::null_mut();
    };
    // SAFETY: the caller guarantees the block.
    unsafe { state::init(block.cast(), len, config) }.map_or(core::ptr::null_mut(), NonNull::as_ptr)
}

/// The session block `spec` needs; zeroed when the spec is refused.
///
/// # Safety
/// `spec` must be null or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_session_footprint(core: *const MorkCore, spec: *const MorkSessionSpec) -> MorkFootprint {
    // SAFETY: the caller guarantees the handle and spec.
    match unsafe { spec.as_ref() } {
        Some(spec) => unsafe { &*core }.session_footprint(spec),
        None => MorkFootprint { bytes: 0, alignment: 0 },
    }
}

/// Hands the core the session block, sized by `mork_core_session_footprint`.
///
/// # Safety
/// `block` must be valid for `len` bytes and stay untouched until the view shows the session
/// Closed; `spec` must be null or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_session_begin(
    core: *mut MorkCore,
    block: *mut c_void,
    len: usize,
    spec: *const MorkSessionSpec,
) -> MorkResult {
    // SAFETY: the caller guarantees the handle, block and spec.
    match unsafe { spec.as_ref() } {
        Some(spec) => unsafe { (&mut *core).session_begin(block.cast(), len, spec) },
        None => MorkResult::BadArgument,
    }
}

/// Ends loading; core threads allocate nothing after this.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_freeze(core: *mut MorkCore) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { &mut *core }.freeze()
}

/// Asks the workers to produce the output for `key` into `slot`, which must be Free. Slots
/// below the spec's chunk_slots take chunk output, the rest mesh output.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_request(core: *mut MorkCore, slot: u32, key: u64) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { &mut *core }.request(slot, key)
}

/// Asks the workers to drop a slot in flight; it still completes, as Cancelled or, if the
/// worker got there first, Ready.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_cancel(core: *mut MorkCore, slot: u32) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { &mut *core }.cancel(slot)
}

/// Returns a slot whose completion a pump delivered, so it can be requested again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_release(core: *mut MorkCore, slot: u32) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { &mut *core }.release(slot)
}

/// The slot's state and, when Ready, its bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_slot(core: *const MorkCore, slot: u32) -> MorkSlotView {
    // SAFETY: the caller guarantees the handle.
    unsafe { &*core }.slot(slot)
}

/// Leaves the session. The session block is the client's again once the view shows Closed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_disconnect(core: *mut MorkCore) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { &mut *core }.disconnect()
}

/// Delivers finished slots into the view. Bounded synchronous work.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_pump(core: *mut MorkCore) {
    // SAFETY: the caller guarantees the handle.
    unsafe { &mut *core }.pump();
}

/// Borrowed view, valid until the next pump or shutdown.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_view(core: *const MorkCore) -> *const MorkView {
    // SAFETY: the caller guarantees the handle.
    unsafe { &*core }.view()
}

/// Stops the workers, even with a session active and jobs in flight. The blocks are the
/// client's to free afterwards, the view reads ShutDown and every other call is refused.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_shutdown(core: *mut MorkCore) {
    // SAFETY: the caller guarantees the handle.
    unsafe { &mut *core }.shutdown();
}

/// Cumulative allocation counts per phase, on every core thread, since the process began.
///
/// # Safety
/// `out` must be valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_alloc_report(out: *mut MorkAllocReport) {
    // SAFETY: the caller guarantees `out`.
    unsafe { out.write(alloc_track::report()) };
}

/// The core's clock, nanoseconds, the one that stamps the slots' timings.
#[unsafe(no_mangle)]
pub extern "C" fn mork_core_now_ns() -> u64 {
    clock::now_ns()
}

/// Allocates on the calling thread, to prove the allocation counters see it.
#[cfg(feature = "debug-api")]
#[unsafe(no_mangle)]
pub extern "C" fn mork_core_debug_allocate() {
    std::hint::black_box(Box::new([0u8; 64]));
}

/// The slot's payload whatever its state: reading it while Writing is the race a sanitizer
/// must report.
#[cfg(feature = "debug-api")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_debug_payload(core: *const MorkCore, slot: u32) -> *const u8 {
    // SAFETY: the caller guarantees the handle.
    unsafe { &*core }.debug_payload(slot)
}

/// Writes one byte past the end of the session block, from the core's side.
#[cfg(feature = "debug-api")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_debug_overrun(core: *const MorkCore) {
    // SAFETY: the caller guarantees the handle.
    unsafe { &*core }.debug_overrun();
}

/// Makes the next close report Closed without waiting for the workers: the early-close bug,
/// which the mid-write checks must catch.
#[cfg(feature = "debug-api")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_debug_close_early(core: *mut MorkCore) {
    // SAFETY: the caller guarantees the handle.
    unsafe { &mut *core }.debug_close_early();
}

/// What a request for (kind, key) must produce.
#[repr(C)]
pub struct MorkExpected {
    pub bytes: u32,
    pub digest: u64,
}

/// The size and digest of the output for (kind, key), to check a Ready slot against. The
/// digest is the fold the client's `payload.h` computes over the output's 64-bit words.
///
/// # Safety
/// `out` must be valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_expected(kind: MorkKind, key: u64, out: *mut MorkExpected) {
    let bytes = payload::size_of_output(kind, key);
    let (digest, _) = payload::generate(kind, key, bytes, |_| true);
    // SAFETY: the caller guarantees `out`.
    unsafe { out.write(MorkExpected { bytes: bytes as u32, digest }) };
}
