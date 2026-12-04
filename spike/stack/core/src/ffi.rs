//! The C API. Opaque handle, plain data, no callbacks, main thread only.
//! Refusals are a null or zero result; a panic aborts (see `panic_hook`).

use core::ffi::c_void;
use core::ptr::NonNull;

use crate::state::{self, MorkConfig, MorkCore, MorkFootprint, MorkView};
use crate::{panic_hook, worldgen};

/// What the block must be like for `config`; zeroed when the config is refused.
///
/// # Safety
/// `config` must be null or point to a valid `MorkConfig`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_footprint(config: *const MorkConfig) -> MorkFootprint {
    // SAFETY: the caller guarantees validity.
    let config = unsafe { config.as_ref() };
    config
        .and_then(state::footprint)
        .unwrap_or(MorkFootprint { bytes: 0, alignment: 0 })
}

/// Initialises the core inside the client's block; null when the config or block is refused.
///
/// # Safety
/// `block` must be valid for `len` bytes and stay owned by the core until shutdown;
/// `config` must be null or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_init(
    block: *mut c_void,
    len: usize,
    config: *const MorkConfig,
) -> *mut MorkCore {
    panic_hook::install();
    // SAFETY: the caller guarantees validity.
    let Some(config) = (unsafe { config.as_ref() }) else {
        return core::ptr::null_mut();
    };
    // SAFETY: the caller guarantees the block.
    unsafe { state::init(block.cast(), len, config) }.map_or(core::ptr::null_mut(), NonNull::as_ptr)
}

/// Advances the core one tick.
///
/// # Safety
/// `core` must come from `mork_core_init` and not be shut down.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_pump(core: *mut MorkCore) {
    // SAFETY: the caller guarantees the handle.
    unsafe { &mut *core }.pump();
}

/// Borrowed view, valid until the next pump or shutdown.
///
/// # Safety
/// `core` must come from `mork_core_init` and not be shut down.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_view(core: *const MorkCore) -> *const MorkView {
    // SAFETY: the caller guarantees the handle.
    unsafe { &*core }.view()
}

/// Ends the core's life. The block is the client's to free afterwards.
///
/// # Safety
/// `core` must come from `mork_core_init` and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_shutdown(core: *mut MorkCore) {
    // The core owns nothing outside the block, so there is nothing to release.
    let _ = core;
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
