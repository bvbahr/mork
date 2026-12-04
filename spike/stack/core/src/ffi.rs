//! The C API. Opaque handle, plain data, no callbacks, main thread only.
//! Refusals are a null, zero or `MorkResult`; a panic aborts (see `panic_hook`).
//! Every function taking a `MorkCore*` needs one from `mork_core_init` that is not shut down.

use core::ffi::{c_char, c_void};
use core::ptr::NonNull;

use crate::alloc_track::{self, MorkAllocReport};
use crate::state::{self, MorkConfig, MorkCore, MorkFootprint, MorkResult, MorkView};
use crate::{panic_hook, worldgen};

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

/// Initialises the core inside the client's block and starts its runtime; null when the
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

/// Starts connecting to `address`, "ip:port". Progress shows in the view after pumps.
///
/// # Safety
/// `address` must be null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_connect(core: *mut MorkCore, address: *const c_char) -> MorkResult {
    // SAFETY: the caller guarantees the handle and string.
    unsafe { &mut *core }.connect(address)
}

/// The session block the server's announced capacities need; zeroed until the view shows
/// `MorkConnState_AwaitingSession`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_session_footprint(core: *const MorkCore) -> MorkFootprint {
    // SAFETY: the caller guarantees the handle.
    unsafe { &*core }.session_footprint()
}

/// Hands the core the session block, sized by `mork_core_session_footprint`.
///
/// # Safety
/// `block` must be valid for `len` bytes and stay untouched until `mork_core_disconnect`
/// returns or the view shows the connection ended.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_session_begin(core: *mut MorkCore, block: *mut c_void, len: usize) -> MorkResult {
    // SAFETY: the caller guarantees the handle and block.
    unsafe { (&mut *core).session_begin(block.cast(), len) }
}

/// Ends loading and tells the server to stream; core-owned code allocates nothing after this.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_freeze(core: *mut MorkCore) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { &mut *core }.freeze()
}

/// Leaves the session; the session block is the client's again once this returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_disconnect(core: *mut MorkCore) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { &mut *core }.disconnect()
}

/// Merges what the runtime has produced. Bounded synchronous work.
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

/// Stops the runtime. The blocks are the client's to free afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_shutdown(core: *mut MorkCore) {
    // SAFETY: the caller guarantees the handle.
    unsafe { &mut *core }.shutdown();
}

/// Cumulative allocation counts per phase and owner since the process began.
///
/// # Safety
/// `out` must be valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_alloc_report(out: *mut MorkAllocReport) {
    // SAFETY: the caller guarantees `out`.
    unsafe { out.write(alloc_track::report()) };
}

/// Digest of the `edge`³ block of chunks around the origin chunk; zero when `edge` is refused.
#[unsafe(no_mangle)]
pub extern "C" fn mork_core_worldgen_digest(seed: u64, edge: u32) -> u64 {
    worldgen::block_digest(seed, edge).unwrap_or(0)
}

/// Panics on purpose, to show the panic hook.
#[cfg(feature = "debug-api")]
#[unsafe(no_mangle)]
pub extern "C" fn mork_core_debug_panic() {
    panic_hook::install();
    panic!("deliberate panic from mork_core_debug_panic");
}
