//! The C API. Opaque handle, plain data, no callbacks, main thread only.
//! Refusals are a `MorkResult` or a null; a panic aborts (see `mork_core::panic_hook`).
//! Every function taking a `MorkCore*` needs one from `mork_core_init` that is not shut down;
//! a null handle is refused.

// Raw pointers from C are the whole job of this module.
#![allow(unsafe_code)]

use core::ffi::{CStr, c_char, c_void};
use core::ptr::{NonNull, null_mut};
use std::net::SocketAddr;
use std::path::Path;
use std::str::FromStr;
use std::sync::atomic::AtomicPtr;
use std::sync::atomic::Ordering::{AcqRel, Acquire, Release};

use mork_core::panic_hook;

use crate::settings::MorkSettings;
use crate::state::{self, CoreApi, MorkConfig, MorkCore, MorkFootprint, MorkResult, MorkView};

/// The core that is live in this process, if any. The block is the client's memory, and a second
/// init over a live core would zero it under the runtime, so the C API allows one at a time.
static LIVE: AtomicPtr<MorkCore> = AtomicPtr::new(null_mut());

/// Reads the client's content from `content_dir` into `out`. On `MorkResult_BadContent`, `why`
/// (when not null) holds the reason as a NUL-terminated string, cut short to `why_len` bytes.
///
/// # Safety
/// `content_dir` must be null or a NUL-terminated string, `out` null or valid for a write, and
/// `why` null or valid for writes of `why_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_load_settings(
    content_dir: *const c_char,
    out: *mut MorkSettings,
    why: *mut c_char,
    why_len: usize,
) -> MorkResult {
    if content_dir.is_null() || out.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: non-null, and the caller promises a NUL-terminated string.
    let Ok(folder) = unsafe { CStr::from_ptr(content_dir) }.to_str() else {
        return MorkResult::BadArgument;
    };
    match MorkSettings::load(Path::new(folder)) {
        Ok(settings) => {
            // SAFETY: non-null, and the caller promises it is valid for a write.
            unsafe { out.write(settings) };
            MorkResult::Ok
        }
        Err(error) => {
            if !why.is_null() && why_len > 0 {
                let text = error.to_string();
                let kept = text.len().min(why_len - 1);
                // SAFETY: the caller promises `why_len` writable bytes, and `kept + 1 <= why_len`.
                unsafe {
                    why.cast::<u8>().copy_from_nonoverlapping(text.as_ptr(), kept);
                    why.add(kept).write(0);
                }
            }
            MorkResult::BadContent
        }
    }
}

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

/// Initialises the core inside the client's block, starts its runtime and stores its handle in
/// `out`; `out` is null whenever the result is not `MorkResult_Ok`. One core lives per process:
/// a second init before the first is shut down is `MorkResult_AlreadyLive`.
///
/// # Safety
/// `block` must be valid for `len` bytes and stay owned by the core until shutdown; `config` must
/// be null or valid, with a null or NUL-terminated `crash_log_path`; `out` null or valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_init(
    block: *mut c_void,
    len: usize,
    config: *const MorkConfig,
    out: *mut *mut MorkCore,
) -> MorkResult {
    // SAFETY: the caller guarantees `out` is null or valid for a write.
    let Some(out) = (unsafe { out.as_mut() }) else {
        return MorkResult::BadArgument;
    };
    *out = null_mut();
    // SAFETY: the caller guarantees validity.
    let Some(config) = (unsafe { config.as_ref() }) else {
        return MorkResult::BadArgument;
    };
    let Some(block) = NonNull::new(block.cast::<MorkCore>()) else {
        return MorkResult::BadBlock;
    };
    if LIVE.compare_exchange(null_mut(), block.as_ptr(), AcqRel, Acquire).is_err() {
        return MorkResult::AlreadyLive;
    }
    // A panic through the C API leaves the core untrustworthy, so it aborts (D-WAITJHUJJGGWCIPM); a Rust
    // caller of `state::init`, a test above all, keeps its own panics.
    // SAFETY: the caller guarantees the config's string.
    panic_hook::install(unsafe { state::crash_log(config) });
    // SAFETY: the caller guarantees the block.
    match unsafe { state::init(block.as_ptr().cast(), len, config) } {
        Ok(core) => {
            *out = core.as_ptr();
            MorkResult::Ok
        }
        Err(refusal) => {
            LIVE.store(null_mut(), Release);
            refusal
        }
    }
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
    // SAFETY: the caller guarantees the handle, and the API is main-thread only; the view is only read.
    NonNull::new(core.cast_mut()).map_or(core::ptr::null(), |core| unsafe { CoreApi::view_of(core) })
}

/// Stops the runtime and lets another core be initialised. The block is the client's to free
/// afterwards.
///
/// # Safety
/// `core` must be null or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_shutdown(core: *mut MorkCore) {
    // SAFETY: the caller guarantees the handle.
    if let Some(api) = unsafe { api(core) } {
        api.shutdown();
        // Only the live core's shutdown frees the slot; a stale handle must not free another's.
        let _ = LIVE.compare_exchange(core, null_mut(), AcqRel, Acquire);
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
