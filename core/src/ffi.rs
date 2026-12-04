//! The C API. Opaque handle, plain data, no callbacks, main thread only.
//! Refusals are a null or a `MorkResult`; a panic aborts (see `panic_hook`).
//! Every function taking a `MorkCore*` needs one from `mork_core_init` that is not shut down;
//! a null handle is refused.

// Raw pointers from C are the whole job of this module.
#![allow(unsafe_code)]

use core::ffi::{CStr, c_char, c_void};
use core::ptr::NonNull;
use std::net::SocketAddr;
use std::str::FromStr;

use crate::panic_hook;
use crate::state::{self, CoreApi, MorkConfig, MorkCore, MorkFootprint, MorkResult, MorkView};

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
/// `config` must be null or valid, with a null or NUL-terminated `crash_log_path`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_init(block: *mut c_void, len: usize, config: *const MorkConfig) -> *mut MorkCore {
    // SAFETY: the caller guarantees validity.
    let Some(config) = (unsafe { config.as_ref() }) else {
        return core::ptr::null_mut();
    };
    // A panic through the C API leaves the core untrustworthy, so it aborts (D-WAITJHUJJGGWCIPM); a Rust
    // caller of `state::init`, a test above all, keeps its own panics.
    // SAFETY: the caller guarantees the config's string.
    panic_hook::install(unsafe { state::crash_log(config) });
    // SAFETY: the caller guarantees the block.
    unsafe { state::init(block.cast(), len, config) }.map_or(core::ptr::null_mut(), NonNull::as_ptr)
}

/// Starts connecting to `address`, "ip:port". Progress shows in the view after pumps.
///
/// # Safety
/// `core` must be null or a live handle; `address` must be null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_connect(core: *mut MorkCore, address: *const c_char) -> MorkResult {
    if address.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: non-null, and the caller promises a NUL-terminated string.
    let text = unsafe { CStr::from_ptr(address) };
    let Some(address) = text.to_str().ok().and_then(|text| SocketAddr::from_str(text).ok()) else {
        return MorkResult::BadArgument;
    };
    // SAFETY: the caller guarantees the handle.
    unsafe { api(core) }.map_or(MorkResult::BadArgument, |api| api.connect(address))
}

/// Leaves the session in an orderly way; the view shows `MorkConnState_Closed` once it is done.
///
/// # Safety
/// `core` must be null or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_disconnect(core: *mut MorkCore) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { api(core) }.map_or(MorkResult::BadArgument, CoreApi::disconnect)
}

/// Merges what the runtime has produced. Bounded synchronous work.
///
/// # Safety
/// `core` must be null or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_pump(core: *mut MorkCore) {
    // SAFETY: the caller guarantees the handle.
    if let Some(api) = unsafe { api(core) } {
        api.pump();
    }
}

/// Borrowed view, valid until the next pump or shutdown; null for a null handle.
///
/// # Safety
/// `core` must be null or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_view(core: *const MorkCore) -> *const MorkView {
    // SAFETY: the caller guarantees the handle.
    unsafe { api(core.cast_mut()) }.map_or(core::ptr::null(), |api| core::ptr::from_ref(api.view()))
}

/// Stops the runtime. The block is the client's to free afterwards.
///
/// # Safety
/// `core` must be null or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_shutdown(core: *mut MorkCore) {
    // SAFETY: the caller guarantees the handle.
    if let Some(api) = unsafe { api(core) } {
        api.shutdown();
    }
}

/// The API side of a handle from C; `None` for null.
///
/// # Safety
/// `core` must be null or a live handle.
unsafe fn api<'a>(core: *mut MorkCore) -> Option<&'a mut CoreApi> {
    // SAFETY: the caller guarantees the handle, and the API is main-thread only.
    NonNull::new(core).map(|core| unsafe { CoreApi::of(core) })
}
