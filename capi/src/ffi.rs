//! The C API: an opaque handle, plain data, no callbacks, one thread.
//!
//! C cannot see Rust's types, so this module is where each guard Rust's compiler would give is
//! made by hand. Every exported function follows this checklist:
//!
//! - It starts with `panic_hook::install()`, so a panic anywhere leaves a crash log and aborts
//!   (D-WAITJHUJJGGWCIPM). Handle-taking functions get that from `enter`.
//! - It returns a `MorkResult` marked `#[must_use = ".."]`, which cbindgen turns into
//!   `MORK_NODISCARD`, so the C compiler makes the caller look at an error. The one exception is
//!   `mork_core_view`, which returns a borrowed pointer, null on an error, and carries the
//!   attribute too.
//! - A function taking a `MorkCore*` goes through `enter` (or `live_core`): a null, stale or
//!   shut-down handle is an error without being dereferenced, and so is a call from a thread
//!   other than init's, which a flag of the thread tells and nothing in the block.
//! - No struct or enum the header lays out is read or written through a pointer before the digest
//!   is known to agree. A function that takes no handle asks `agreed` first: until
//!   `mork_core_check_digest` has agreed, it is `MorkResult_DigestMismatch`. A function that takes
//!   one touches them only inside `enter`, as a handle comes only from init, which asks `agreed`.
//! - Everything from C is validated before Rust believes it: pointers for null, strings for UTF-8,
//!   integers for range. Enums never come in from C, as a value Rust's types forbid is undefined
//!   behaviour, and no `bool` crosses the API either way: a flag is a `u8`, 0 or 1, and any other
//!   value from C is refused.
//! - An out-param is written only on success, mostly by `deliver`, so a call that fails leaves it
//!   as it was. The exceptions are `why` and the content calls' `decline`, which say why a call
//!   failed: a call that takes one writes it on every return, but `decline` only once the call
//!   reaches the core its handle names, which decides it: not for a refused handle, nor for a null
//!   pointer refused before the handle is checked.
//! - Nothing allocated by Rust is handed over: what the client reads through a pointer it is given,
//!   the view, the content, a chunk, the terrain or the actors, is borrowed from a block the client
//!   lent, and how long it lives is in its function's doc comment.

// Raw pointers from C are the whole job of this module.
#![allow(unsafe_code)]

use core::cell::Cell;
use core::ffi::{CStr, c_char, c_void};
use core::ptr::{NonNull, null, null_mut};
use std::net::SocketAddr;
use std::path::Path;
use std::str::FromStr;
use std::sync::atomic::Ordering::{AcqRel, Acquire, Release};
use std::sync::atomic::{AtomicBool, AtomicPtr};
use std::time::Duration;

use mork_core::actors::position::MorkPosition;
use mork_core::actors::table::{MorkActorMesh, MorkActorsView, MorkFirstPersonEye};
use mork_core::content::{CacheNotes, MorkSessionTuning};
use mork_core::crack_grids::MorkCrackGrids;
use mork_core::folders;
use mork_core::identity::MorkContentIdentity;
use mork_core::metrics::MorkSummary;
use mork_core::movement::{Action, MorkMovementMode, MoveInput, pitch_is_valid};
use mork_core::panic_hook;
use mork_core::replica::{MorkLightCheck, MorkLightFrame, MorkLightSample};
use mork_core::view_choice::{MorkViewSetting, ViewSaid};
use mork_core::world::cone::MorkBounds;
use mork_core::world::{ChunkPos, ColumnPos};

use crate::actors::{Actors, ContentFailure, MorkContent};
use crate::beams::MorkBeams;
use crate::cracks::{MORK_CRACKS_SHOWN, MorkCrack, MorkStruckPlant};
use crate::lights::MorkLightSlots;
use crate::plan::{MorkSessionLimits, MorkSessionPlan, Unplanned};
use crate::profile::MorkProfileCause;
use crate::settings::{
    MORK_BUILD_ID_BYTES, MORK_CACHE_WHY_BYTES, MORK_UI_SCRIPT_BYTES, MorkSettings, MorkText, MorkUiSettings,
};
use crate::state::{
    self, Controls, CoreApi, MORK_ACTION_GET_UP, MORK_ACTION_GRAB, MORK_ACTION_LET_GO, MORK_ACTION_LIE_DOWN,
    MORK_ACTION_NONE, MORK_COLUMN_PLANTS, MorkAim, MorkBuild, MorkChunk, MorkColumnPos, MorkConfig, MorkCore,
    MorkDecline, MorkFootprint, MorkPlantInstance, MorkResult, MorkTerrain, MorkView, MorkWalked,
};
use crate::timings::{MORK_TIMINGS, MorkRecent, MorkRecentHeap};
use crate::walk_report::{MORK_BUILDS_REPORT_BYTES, MORK_WALK_REPORT_BYTES};

/// The core that is live in this process, if any. The block is the client's memory, and a second
/// init over a live core would zero it under the runtime, so the C API allows one at a time.
static LIVE: AtomicPtr<MorkCore> = AtomicPtr::new(null_mut());

/// Whether a client in this process has had its digest agreed by `mork_core_check_digest`. Set
/// only by an agreement and never cleared: the library and the client's header do not change
/// while the process runs.
static DIGEST_AGREED: AtomicBool = AtomicBool::new(false);

/// `MorkResult::DigestMismatch` until `mork_core_check_digest` has agreed: a struct the header lays
/// out crosses soundly only then.
fn agreed() -> Result<(), MorkResult> {
    if DIGEST_AGREED.load(Acquire) { Ok(()) } else { Err(MorkResult::DigestMismatch) }
}

thread_local! {
    /// Whether this thread initialised the live core. It lives with the thread, not in the process
    /// block, so that asking it never reads memory a caller on another thread may be freeing or
    /// initialising.
    static OWNS_CORE: Cell<bool> = const { Cell::new(false) };
}

/// A flag from C, which crosses the API as a `u8`: 1 or 0, and `None` for anything else, which the
/// call returns `MorkResult_BadArgument` for.
const fn flag(value: u8) -> Option<bool> {
    match value {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

/// An action from C, which crosses the API as a `u8` (`MORK_ACTION_NONE`, `MORK_ACTION_GRAB`,
/// `MORK_ACTION_LET_GO`, `MORK_ACTION_LIE_DOWN`, `MORK_ACTION_GET_UP`): `None` for any other, which the call
/// returns `MorkResult_BadArgument` for.
const fn action_of(value: u8) -> Option<Action> {
    match value {
        MORK_ACTION_NONE => Some(Action::None),
        MORK_ACTION_GRAB => Some(Action::Grab),
        MORK_ACTION_LET_GO => Some(Action::LetGo),
        MORK_ACTION_LIE_DOWN => Some(Action::LieDown),
        MORK_ACTION_GET_UP => Some(Action::GetUp),
        _ => None,
    }
}

const _: () = assert!(
    matches!(action_of(MORK_ACTION_NONE), Some(Action::None))
        && matches!(action_of(MORK_ACTION_GRAB), Some(Action::Grab))
        && matches!(action_of(MORK_ACTION_LET_GO), Some(Action::LetGo))
        && action_of(MORK_ACTION_LET_GO + 1).is_none()
        && matches!(action_of(MORK_ACTION_LIE_DOWN), Some(Action::LieDown))
        && matches!(action_of(MORK_ACTION_GET_UP), Some(Action::GetUp))
        && action_of(MORK_ACTION_GET_UP + 1).is_none()
);

/// Writes `value` to `out`, when the call succeeded: a call that fails leaves `out` as it was.
/// `out` must not be null, which the caller has checked before doing any work.
///
/// # Safety
/// `out` must be valid for a write.
unsafe fn deliver<T>(out: *mut T, value: Result<T, MorkResult>) -> MorkResult {
    match value {
        Ok(value) => {
            // SAFETY: the caller guarantees `out` is valid for a write.
            unsafe { out.write(value) };
            MorkResult::Ok
        }
        Err(error) => error,
    }
}

/// The live core a handle from C names, when the calling thread may use it.
///
/// # Safety
/// `core` must be null, or a pointer that was once a handle from `mork_core_init`; it is only
/// dereferenced once it is the live core.
unsafe fn live_core(core: *const MorkCore) -> Result<NonNull<MorkCore>, MorkResult> {
    panic_hook::install();
    let core = NonNull::new(core.cast_mut()).ok_or(MorkResult::BadArgument)?;
    // A handle that is not the live core is stale, shut down or made up, and its block may be gone.
    if LIVE.load(Acquire) != core.as_ptr() {
        return Err(MorkResult::BadArgument);
    }
    // Only the thread that ran init may touch the block, so any other gets an error before it does.
    if !OWNS_CORE.get() {
        return Err(MorkResult::WrongThread);
    }
    Ok(core)
}

/// Runs `call` on the API of the live core `core` names; the error if it names none.
///
/// # Safety
/// As `live_core`.
unsafe fn enter(core: *mut MorkCore, call: impl FnOnce(&mut CoreApi) -> MorkResult) -> MorkResult {
    // SAFETY: the caller guarantees the handle; `live_core` checked it, and this thread owns the core.
    unsafe { live_core(core) }.map_or_else(|error| error, |core| call(unsafe { CoreApi::of(core) }))
}

/// Whether this core was built beside a header that carries `api_digest`, which a client passes
/// its own `MORK_API_DIGEST` as: `MorkResult_Ok` when it does, `MorkResult_DigestMismatch` for a
/// client whose header carries a different digest. A call that takes or fills a struct the header
/// lays out is sound only when the two digests agree, so a client asks this before any other: until
/// it has agreed once in the process, every call that does so and takes no handle is
/// `MorkResult_DigestMismatch` too. It takes a number, which crosses the same whatever either
/// header says, and so do the folder calls and the build id call, which take only bytes and need no
/// agreement.
#[must_use = "an error means the client and the core may lay out what crosses the API differently"]
#[unsafe(no_mangle)]
pub extern "C" fn mork_core_check_digest(api_digest: u32) -> MorkResult {
    panic_hook::install();
    match state::check_digest(api_digest) {
        Ok(()) => {
            DIGEST_AGREED.store(true, Release);
            MorkResult::Ok
        }
        Err(error) => error,
    }
}

/// Reads the client's content from `content_dir` into `out`, which is written only on
/// `MorkResult_Ok`. `why` (when not null) is written on every return, as a NUL-terminated string
/// cut short to `why_len` bytes at a character boundary: the reason on `MorkResult_BadContent`,
/// empty otherwise. `MorkResult_DigestMismatch` until `mork_core_check_digest` has agreed.
///
/// # Safety
/// `content_dir` must be null or a NUL-terminated string, `out` null or valid for a write, and
/// `why` null or valid for writes of `why_len` bytes.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_load_settings(
    content_dir: *const c_char,
    out: *mut MorkSettings,
    why: *mut c_char,
    why_len: usize,
) -> MorkResult {
    panic_hook::install();
    // SAFETY: from the caller.
    unsafe { explain(why, why_len, "") };
    if let Err(error) = agreed() {
        return error;
    }
    // SAFETY: the caller promises a null or NUL-terminated string.
    let Some(folder) = (unsafe { path_arg(content_dir) }) else {
        return MorkResult::BadArgument;
    };
    if out.is_null() {
        return MorkResult::BadArgument;
    }
    let loaded = MorkSettings::load(folder).map_err(|error| {
        // SAFETY: from the caller.
        unsafe { explain(why, why_len, &error.to_string()) };
        MorkResult::BadContent
    });
    // SAFETY: non-null, and the caller promises it is valid for a write.
    unsafe { deliver(out, loaded) }
}

/// Reads the UI mod from `content_dir`: its settings into `out`, and its script's text into
/// `script`, which must hold `MORK_UI_SCRIPT_BYTES`; `out->script_bytes` says how much of it the
/// text takes, with no NUL after it. `why` is written as `mork_core_load_settings` writes it: the
/// reason on `MorkResult_BadContent`, empty otherwise. `out` and `script` are written only on
/// `MorkResult_Ok`. `MorkResult_DigestMismatch` until `mork_core_check_digest` has agreed.
///
/// # Safety
/// `content_dir` must be null or a NUL-terminated string, `out` null or valid for a write,
/// `script` null or valid for writes of `script_capacity` bytes, and `why` null or valid for
/// writes of `why_len` bytes.
#[must_use = "an error means `out` and `script` were not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_load_ui(
    content_dir: *const c_char,
    out: *mut MorkUiSettings,
    script: *mut u8,
    script_capacity: usize,
    why: *mut c_char,
    why_len: usize,
) -> MorkResult {
    panic_hook::install();
    // SAFETY: from the caller.
    unsafe { explain(why, why_len, "") };
    if let Err(error) = agreed() {
        return error;
    }
    // SAFETY: the caller promises a null or NUL-terminated string.
    let Some(folder) = (unsafe { path_arg(content_dir) }) else {
        return MorkResult::BadArgument;
    };
    if out.is_null() || script.is_null() || script_capacity < MORK_UI_SCRIPT_BYTES {
        return MorkResult::BadArgument;
    }
    let loaded = MorkUiSettings::load(folder)
        .map(|(settings, source)| {
            // SAFETY: the caller promises `script_capacity` bytes, which the content check has
            // bounded the text below; Rust's vector does not overlap the client's memory.
            unsafe { core::ptr::copy_nonoverlapping(source.as_ptr(), script, source.len()) };
            settings
        })
        .map_err(|error| {
            // SAFETY: from the caller.
            unsafe { explain(why, why_len, &error.to_string()) };
            MorkResult::BadContent
        });
    // SAFETY: non-null, and the caller promises it is valid for a write.
    unsafe { deliver(out, loaded) }
}

/// The path a C string names; `None` for null or not UTF-8.
///
/// # Safety
/// `text` must be null or a NUL-terminated string that outlives the returned path.
unsafe fn path_arg<'a>(text: *const c_char) -> Option<&'a Path> {
    if text.is_null() {
        return None;
    }
    // SAFETY: non-null, and the caller promises a NUL-terminated string.
    unsafe { CStr::from_ptr(text) }.to_str().ok().map(Path::new)
}

/// The asset folder a C string names: `Ok(None)` for null, which is no folder, and an error for a
/// string that is not UTF-8.
///
/// # Safety
/// As `path_arg`.
unsafe fn assets_arg<'a>(text: *const c_char) -> Result<Option<&'a Path>, MorkResult> {
    if text.is_null() {
        return Ok(None);
    }
    // SAFETY: from the caller.
    unsafe { path_arg(text) }.map(Some).ok_or(MorkResult::BadArgument)
}

/// Says why a content call failed: `text` to `why`, as `explain` writes it, and to `decline`, when
/// not null, `said`: whether the failure is a reason to decline a join. Each content call writes
/// both on every return once it reaches the core its handle names, `MorkDecline_None` and empty
/// first, and `why` on every other return too.
///
/// # Safety
/// `why` as `explain`'s; `decline` null or valid for a write.
unsafe fn report(why: *mut c_char, why_len: usize, decline: *mut MorkDecline, said: MorkDecline, text: &str) {
    // SAFETY: from the caller.
    unsafe {
        explain(why, why_len, text);
        if !decline.is_null() {
            decline.write(said);
        }
    }
}

/// The result of a content call that failed with `failure`, which `why` and `decline` are told.
///
/// # Safety
/// As `report`.
unsafe fn failed(why: *mut c_char, why_len: usize, decline: *mut MorkDecline, failure: &ContentFailure) -> MorkResult {
    // SAFETY: from the caller.
    unsafe { report(why, why_len, decline, failure.decline, &failure.why) };
    failure.result
}

/// `failed`, for a content call that read the cache: what it could not tidy follows the reason.
///
/// # Safety
/// As `report`.
unsafe fn failed_with_notes(
    why: *mut c_char,
    why_len: usize,
    decline: *mut MorkDecline,
    failure: &ContentFailure,
    notes: &CacheNotes,
) -> MorkResult {
    // SAFETY: from the caller.
    unsafe {
        let result = failed(why, why_len, decline, failure);
        explain_with_notes(why, why_len, &failure.why, notes);
        result
    }
}

/// Writes `text` to `why` (when not null) as a NUL-terminated string, cut short to `why_len`
/// bytes at a character boundary. Each call that takes a `why` writes it on every return, empty
/// first, so that a caller never reads bytes the core left unwritten.
///
/// # Safety
/// `why` must be null or valid for writes of `why_len` bytes.
unsafe fn explain(why: *mut c_char, why_len: usize, text: &str) {
    if why.is_null() || why_len == 0 {
        return;
    }
    let kept = text.floor_char_boundary(why_len - 1);
    // SAFETY: the caller promises `why_len` writable bytes, and `kept + 1 <= why_len`.
    unsafe {
        why.cast::<u8>().copy_from_nonoverlapping(text.as_ptr(), kept);
        why.add(kept).write(0);
    }
}

/// What the process block must be like for `config`, stored in `out` on `MorkResult_Ok`.
/// `MorkResult_DigestMismatch` until `mork_core_check_digest` has agreed.
///
/// # Safety
/// `config` must be null or point to a valid `MorkConfig`; `out` null or valid for a write.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_footprint(config: *const MorkConfig, out: *mut MorkFootprint) -> MorkResult {
    panic_hook::install();
    if let Err(error) = agreed() {
        return error;
    }
    // SAFETY: the caller guarantees validity.
    let Some(config) = (unsafe { config.as_ref() }) else {
        return MorkResult::BadArgument;
    };
    if out.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: non-null, and the caller promises it is valid for a write.
    unsafe { deliver(out, state::footprint(config)) }
}

/// Initialises the core inside the process block, starts its runtime and stores its handle in
/// `out`, which is written only on `MorkResult_Ok`. One core lives per process: a second init
/// before the first is shut down is `MorkResult_AlreadyLive`. The calling thread becomes the only
/// one that may call the API. `why` is written as `mork_core_load_settings` writes it: on
/// `MorkResult_NoPlayerKey`, `MorkResult_PlayerKeyMalformed`, `MorkResult_PlayerKeyExposed` or
/// `MorkResult_PlayerFolderNotPrivate`, one for each cause the player's key cannot be used for, the
/// core's words for the client's log of what is wrong with it (which file and why; for an exposed
/// key or a folder that is not private, also what mends it); on `MorkResult_StartFailed`,
/// which startup failed and the system's reason; empty otherwise. The player is told the words
/// named by `start_failures.json`. `MorkResult_BadArgument` for a `trust_key` that is no key, and, with the
/// path in `why`, for a `player_dir` too long for the view settings file in it to be held.
/// `MorkResult_DigestMismatch`
/// until `mork_core_check_digest` has agreed.
///
/// # Safety
/// `block` must be valid for `len` bytes and on success stay owned by the core until shutdown; `config` must
/// be null or valid, with a null or NUL-terminated `crash_log_path`, `player_dir` and `trust_key`; `out` null
/// or valid for a write; `why` null or valid for writes of `why_len` bytes.
#[must_use = "an error means there is no core and `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_init(
    block: *mut c_void,
    len: usize,
    config: *const MorkConfig,
    out: *mut *mut MorkCore,
    why: *mut c_char,
    why_len: usize,
) -> MorkResult {
    panic_hook::install();
    // SAFETY: from the caller.
    unsafe { explain(why, why_len, "") };
    if let Err(error) = agreed() {
        return error;
    }
    // SAFETY: the caller guarantees validity.
    let Some(config) = (unsafe { config.as_ref() }) else {
        return MorkResult::BadArgument;
    };
    if out.is_null() {
        return MorkResult::BadArgument;
    }
    let Some(block) = NonNull::new(block.cast::<MorkCore>()) else {
        return MorkResult::BadBlock;
    };
    if LIVE.compare_exchange(null_mut(), block.as_ptr(), AcqRel, Acquire).is_err() {
        return MorkResult::AlreadyLive;
    }
    // SAFETY: the caller guarantees the config's string.
    if let Some(path) = unsafe { state::crash_log(config) } {
        panic_hook::set_crash_log(path);
    }
    // SAFETY: the caller guarantees the block.
    let started = unsafe { state::init(block.as_ptr().cast(), len, config) };
    let started = match started {
        Ok(core) => {
            OWNS_CORE.set(true);
            Ok(core.as_ptr())
        }
        Err(error) => {
            LIVE.store(null_mut(), Release);
            // SAFETY: from the caller.
            unsafe { explain(why, why_len, &error.why) };
            Err(error.result)
        }
    };
    // SAFETY: non-null, and the caller promises it is valid for a write.
    unsafe { deliver(out, started) }
}

/// Starts connecting to `address`, "ip:port". Progress shows in the view after pumps. It needs no
/// content held: once the server's announcement is judged, the join's content stage fetches the
/// announced content into the cache when it holds none of it, and the view shows
/// `MorkConnState_AwaitingContent` until the client holds it (`mork_core_join`). Only between joins,
/// in the states `mork_core_forget_server` names; `MorkResult_BadState` otherwise.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `address` must be null or a
/// NUL-terminated string.
#[must_use = "an error means no connection is being made"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_connect(core: *mut MorkCore, address: *const c_char) -> MorkResult {
    panic_hook::install();
    if address.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: non-null, and the caller promises a NUL-terminated string.
    let text = unsafe { CStr::from_ptr(address) };
    let Some(address) = text.to_str().ok().and_then(|text| SocketAddr::from_str(text).ok()) else {
        return MorkResult::BadArgument;
    };
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, |api| api.connect(address)) }
}

/// Answers a view in `MorkConnState_Trusting`: whether the player trusts the key the view's
/// `trust.offered` names. A key trusted is pinned to the server's address, and the join goes on;
/// one not trusted ends it in `MorkConnState_Untrusted`. `trusted` is 1 or 0; anything else is
/// `MorkResult_BadArgument`. `MorkResult_BadState` in any other state.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means the question is still open"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_trust(core: *mut MorkCore, trusted: u8) -> MorkResult {
    let Some(trusted) = flag(trusted) else { return MorkResult::BadArgument };
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, |api| api.trust(trusted)) }
}

/// Starts forgetting the key the player trusted at `address`, "ip:port", so that the next join
/// there is judged as on first use: it asks them whether to trust the key the server offers, unless
/// `MorkConfig`'s `trust_key` vouches for it, as forgetting a pin withdraws no vouch. It is for a
/// player who has heard from the server's operator that its key changed: a changed key is refused,
/// never asked about. The known servers file is read and written on the core's runtime, never on the
/// calling thread: the view is `MorkConnState_Forgetting`, and after pumps `MorkConnState_Forgotten`,
/// or `MorkConnState_Failed` with `MorkFailure_Pins` when the file could not be read or written,
/// which then is left as it was. An address with no key pinned has none to forget, and ends
/// `Forgotten` too.
///
/// Only between joins: in the states `mork_core_connect` takes (`Idle`, `Closed`, `Failed`,
/// `Declined`, `Untrusted`, `Replaced`, `Forgotten`) with no session's block in the core's hands;
/// otherwise `MorkResult_BadState`, so no join is ever in flight while the file changes.
/// `MorkResult_BadArgument` when `address` is null or not "ip:port"; `MorkResult_QueueFull` when
/// the runtime's queue is full, to pump and retry.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `address` must be null or a
/// NUL-terminated string.
#[must_use = "an error means nothing is being forgotten"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_forget_server(core: *mut MorkCore, address: *const c_char) -> MorkResult {
    panic_hook::install();
    if address.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: non-null, and the caller promises a NUL-terminated string.
    let text = unsafe { CStr::from_ptr(address) };
    let Some(address) = text.to_str().ok().and_then(|text| SocketAddr::from_str(text).ok()) else {
        return MorkResult::BadArgument;
    };
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, |api| api.forget_server(address)) }
}

/// Writes `text` (a path, a build id) to `out` as a NUL-terminated string; `MorkResult_BadArgument`,
/// with nothing written, when `out` is null or `capacity` leaves no room for it.
///
/// # Safety
/// `out` must be null or valid for writes of `capacity` bytes.
unsafe fn write_text(text: &str, out: *mut c_char, capacity: usize) -> MorkResult {
    if out.is_null() || text.len() >= capacity {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller promises `capacity` writable bytes, and `text.len() + 1 <= capacity`.
    unsafe {
        out.cast::<u8>().copy_from_nonoverlapping(text.as_ptr(), text.len());
        out.add(text.len()).write(0);
    }
    MorkResult::Ok
}

/// Writes the path of the player's known servers file to `out`, NUL-terminated: the file the player
/// is to mend by hand when it is damaged (`MorkFailure_Pins`).
/// `MorkResult_BadArgument`, with nothing written, when `out` is null or `capacity` too small;
/// `MorkResult_BadState` once the core is shut down.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` null or valid for writes of
/// `capacity` bytes.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_known_servers(core: *mut MorkCore, out: *mut c_char, capacity: usize) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe {
        enter(core, |api| {
            let Some(known_servers) = api.known_servers() else {
                return MorkResult::BadState;
            };
            // The path came from the player folder's text, so it is text.
            let Some(path) = known_servers.to_str() else {
                return MorkResult::BadArgument;
            };
            // SAFETY: from the caller.
            write_text(path, out, capacity)
        })
    }
}

/// Writes the player's folder to `out`, NUL-terminated: the folder the system names for the
/// player's key and the servers they trust, which a client passes as `MorkConfig::player_dir`
/// unless its player names another. Every client asks for it here, so that the player who changes
/// clients keeps their key and their trusted servers. It needs no core, and, as it crosses only
/// bytes, no agreed digest.
/// `MorkResult_NoPlayerFolder` when the system names none; `MorkResult_BadArgument`, with nothing
/// written, when `out` is null or `capacity` too small.
///
/// # Safety
/// `out` must be null or valid for writes of `capacity` bytes.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_player_folder(out: *mut c_char, capacity: usize) -> MorkResult {
    panic_hook::install();
    // A folder that is not text cannot cross the API, so the system has named none the client can use.
    let Some(folder) = folders::player_folder().and_then(|folder| folder.into_os_string().into_string().ok()) else {
        return MorkResult::NoPlayerFolder;
    };
    // SAFETY: from the caller.
    unsafe { write_text(&folder, out, capacity) }
}

/// Writes the core's build id to `out`, NUL-terminated: the stamp name of the build this core is,
/// which a client logs among its start lines, so that it never works the id out itself
/// (D-SD7M4DRPYS7VCG7N). It needs no core and, as it crosses only bytes, no agreed digest.
/// `MorkResult_BadArgument`, with nothing written, when `out` is null or `capacity` is below
/// `MORK_BUILD_ID_BYTES`, which a buffer of that many bytes always holds the id in.
///
/// # Safety
/// `out` must be null or valid for writes of `capacity` bytes.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_build_id(out: *mut c_char, capacity: usize) -> MorkResult {
    panic_hook::install();
    if capacity < MORK_BUILD_ID_BYTES {
        return MorkResult::BadArgument;
    }
    // SAFETY: from the caller.
    unsafe { write_text(crate::BUILD.text(), out, capacity) }
}

/// Leaves the session in an orderly way; the view shows `MorkConnState_Closed` once it is done. A
/// join still `MorkConnState_Connecting` is given up, as a server may never answer it, and so is
/// one `MorkConnState_Trusting` or `MorkConnState_AwaitingContent`; the held content stays held.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means the session was not left"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_disconnect(core: *mut MorkCore) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, CoreApi::disconnect) }
}

/// Answers a view in `MorkConnState_AwaitingContent` once the client holds the announced content:
/// asks the server for a seat. The view shows `MorkConnState_Connecting` until the server welcomes
/// the client, `MorkConnState_Connected`, or declines. `MorkResult_BadState` in any other state, and
/// unless the held content is the announced identity loaded from the client's own content or from
/// this server's (the view's `held_content_matches`): content of that identity another server sent
/// is not this server's to vouch for. `MorkResult_QueueFull` when the runtime's queue is full, to
/// pump and retry.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means no seat was asked for"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_join(core: *mut MorkCore) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, CoreApi::join) }
}

/// Answers a view in `MorkConnState_AwaitingContent` whose content load failed: declines the join
/// with `decline`, the `MorkDecline` code the failed `mork_core_content_footprint` or
/// `mork_core_content_load` wrote, and tells the server what the core kept from that failure: the
/// asset pack and its digests, or the content's file and the value refused, never a folder of the
/// client's. The view shows `MorkConnState_Declined` once it is sent. `MorkDecline_None` gives the
/// join up without a decline, as `mork_core_disconnect` does. `MorkResult_BadArgument` for a code
/// no decline has; `MorkResult_BadState` in any other state; `MorkResult_QueueFull` as for
/// `mork_core_join`.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means the join was not declined"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_decline_join(core: *mut MorkCore, decline: u32) -> MorkResult {
    let reason = match MorkDecline::of_code(decline) {
        Ok(reason) => reason,
        Err(error) => return error,
    };
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, |api| api.decline_join(reason)) }
}

/// Answers a view in `MorkConnState_AwaitingContent` whose announcement holds more actor slots than the `most` the
/// client draws (`MorkSessionSpec::remote_actors`): declines the join with `MorkDecline_TooManyActors`, and tells the
/// server both counts. `MorkResult_BadArgument` when the announcement fits the most, or when `most` is 0, a client
/// that draws no actor of the server's, which no announcement is too many for; `MorkResult_BadState` and
/// `MorkResult_QueueFull` as for `mork_core_decline_join`.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means the join was not declined"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_decline_join_for_actors(core: *mut MorkCore, most: u32) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, |api| api.decline_join_for_actors(most)) }
}

/// Merges what the runtime has produced. Bounded synchronous work.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means the core is gone or called from the wrong thread"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_pump(core: *mut MorkCore) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe {
        enter(core, |api| {
            api.pump();
            MorkResult::Ok
        })
    }
}

/// Borrowed view, valid until the next pump or shutdown; null for a null, stale or shut-down
/// handle, or a call from the wrong thread.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "null means the core is gone or called from the wrong thread"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_view(core: *const MorkCore) -> *const MorkView {
    // SAFETY: the caller guarantees the handle; `live_core` checked it, and this thread owns the core.
    unsafe { live_core(core) }.map_or(null(), |core| core::ptr::from_ref(unsafe { CoreApi::view_of(core) }))
}

/// The session for the announced server and the held content: the farthest view distance the content offers that the
/// server lets the client see and `limits` holds, its spec and what its block must be like, stored in `out` on
/// `MorkResult_Ok` and kept for `mork_core_session_begin`. `MorkResult_NoRoom` when not even the shortest offer fits,
/// which `mork_core_decline_join_for_view_distance` then tells the server. `MorkResult_BadState` until the content is
/// loaded, as the session's world reads the palette and worldgen from it, and with actors while it is held without
/// their kinds, as their table is sized for them; `MorkResult_OtherContent` while content of another identity than
/// the announcement's is held.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `tuning` and `limits` null or valid; `out` null or valid
/// for a write.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_session_plan(
    core: *mut MorkCore,
    tuning: *const MorkSessionTuning,
    limits: *const MorkSessionLimits,
    out: *mut MorkSessionPlan,
) -> MorkResult {
    panic_hook::install();
    if out.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, `tuning` and `limits` null or valid, and `out` is valid for a write.
    unsafe {
        enter(core, |api| {
            let (Some(tuning), Some(limits)) = (tuning.as_ref(), limits.as_ref()) else {
                return MorkResult::BadArgument;
            };
            let plan = api.session_plan(tuning, limits).map_err(|unplanned| match unplanned {
                Unplanned::NothingFits(..) => MorkResult::NoRoom,
                Unplanned::Call(result) => result,
            });
            deliver(out, plan)
        })
    }
}

/// Answers a view in `MorkConnState_AwaitingContent` for which `mork_core_session_plan` found no view distance that
/// fits: declines the join with `MorkDecline_NoViewDistanceFits`, and tells the server what bound it.
/// `MorkResult_BadArgument` when the last plan found none such; `MorkResult_BadState` and `MorkResult_QueueFull` as
/// for `mork_core_decline_join`.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means the join was not declined"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_decline_join_for_view_distance(core: *mut MorkCore) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, CoreApi::decline_join_for_view_distance) }
}

/// Writes the user's cache folder to `out`, NUL-terminated: the folder the system names for mork's
/// cached files, which a client passes as `MorkConfig::cache_dir` unless its player names another,
/// as it does the player's folder (`mork_core_player_folder`). It needs no core, and, as it crosses
/// only bytes, no agreed digest.
/// `MorkResult_NoCacheFolder` when the system names none; `MorkResult_BadArgument`, with nothing
/// written, when `out` is null or `capacity` too small.
///
/// # Safety
/// `out` must be null or valid for writes of `capacity` bytes.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_cache_folder(out: *mut c_char, capacity: usize) -> MorkResult {
    panic_hook::install();
    // A folder that is not text cannot cross the API, so the system has named none the client can use.
    let Some(folder) = folders::cache_folder().and_then(|folder| folder.into_os_string().into_string().ok()) else {
        return MorkResult::NoCacheFolder;
    };
    // SAFETY: from the caller.
    unsafe { write_text(&folder, out, capacity) }
}

/// Writes to `why` (when not null) what a content call that read or wrote the cache says: `reason`, cut
/// short as `explain` cuts it, so that `notes`, what the cache could not tidy, follow it whole on a line
/// of their own; either may be empty. `why_len` holds `MORK_CACHE_WHY_BYTES`, which the call checked.
///
/// # Safety
/// `why` must be null or valid for writes of `why_len` bytes.
unsafe fn explain_with_notes(why: *mut c_char, why_len: usize, reason: &str, notes: &CacheNotes) {
    let notes = notes.to_string();
    let text = match (reason.is_empty(), notes.is_empty()) {
        (_, true) => reason.to_owned(),
        (true, false) => notes,
        (false, false) => {
            let room = why_len.saturating_sub(notes.len() + 2);
            format!("{}\n{notes}", &reason[..reason.floor_char_boundary(room)])
        }
    };
    // SAFETY: from the caller.
    unsafe { explain(why, why_len, &text) };
}

/// Whether `why` is null or holds `MORK_CACHE_WHY_BYTES`, as the content calls that read or write the
/// cache need, so that what the cache could not tidy is never cut.
fn cache_why(why: *const c_char, why_len: usize) -> bool {
    why.is_null() || why_len >= MORK_CACHE_WHY_BYTES
}

/// Loads the shared content of `content_dir`, the client's own folder, and places it in the content
/// cache as the client's own entry, replacing one of its identity, which it stores in
/// `out_identity` on `MorkResult_Ok`: the identity `mork_core_content_footprint` and
/// `mork_core_content_load` then read it by. A folder whose content does not load is
/// `MorkResult_BadContent`; a cache that cannot be written, `MorkResult_CacheUnusable`, the start
/// failure `MorkStartFailure_CacheUnusable`. `why`, when not null, must hold `MORK_CACHE_WHY_BYTES`,
/// else the call is `MorkResult_BadArgument`, and is written on every return, as
/// `mork_core_load_settings` writes it: the reason of a failure, naming the file and the system's
/// error, and after it, on any return, what the cache could not tidy, a path and the system's error a
/// line, at most `MAX_CACHE_NOTES` and then a line saying the cache stopped tidying, which the client
/// logs; or empty.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `content_dir` null or a NUL-terminated
/// string; `out_identity` null or valid for a write; `why` null or valid for writes of `why_len` bytes.
#[must_use = "an error means no content was placed and `out_identity` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_content_seed(
    core: *mut MorkCore,
    content_dir: *const c_char,
    out_identity: *mut MorkContentIdentity,
    why: *mut c_char,
    why_len: usize,
) -> MorkResult {
    panic_hook::install();
    // SAFETY: from the caller.
    unsafe { explain(why, why_len, "") };
    // SAFETY: the caller promises null or a NUL-terminated string.
    let Some(content_dir) = (unsafe { path_arg(content_dir) }) else {
        return MorkResult::BadArgument;
    };
    if out_identity.is_null() || !cache_why(why, why_len) {
        return MorkResult::BadArgument;
    }
    let mut notes = CacheNotes::default();
    // SAFETY: the caller guarantees the handle, `out_identity` and `why`.
    unsafe {
        enter(core, |api| {
            let seeded = api.seed_content(content_dir, &mut notes);
            match seeded {
                Ok(identity) => {
                    explain_with_notes(why, why_len, "", &notes);
                    deliver(out_identity, Ok(identity))
                }
                Err(error) => {
                    explain_with_notes(why, why_len, &error.why, &notes);
                    error.result
                }
            }
        })
    }
}

/// What the content block must be like for the content `identity`, read from the content cache: the
/// client's own entry of it, else the one of the server the last join's content stage reached, and
/// no other server's; with the client's own files from `content_dir`, its own folder, and the
/// unpacked assets in `assets_dir`, stored in `out` on `MorkResult_Ok`; a null `assets_dir`
/// measures the content without its actor kinds. An entry of `identity` missing from the cache, or
/// no longer its key, is `MorkResult_BadContent` and `MorkDecline_None`; content whose block is past
/// `allowance_bytes`, what the client's memory budget leaves it, is `MorkResult_BadContent`. `why` is written as
/// `mork_core_content_seed` writes it, and `decline`, when not null, on every return but those of a
/// refused handle or a null `out`: whether the failure is a reason to decline the join at hand,
/// `MorkDecline_None` when it is not.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `content_dir` and `assets_dir` null or
/// NUL-terminated strings; `out` and `decline` null or valid for a write; `why` null or valid for
/// writes of `why_len` bytes.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_content_footprint(
    core: *mut MorkCore,
    identity: MorkContentIdentity,
    content_dir: *const c_char,
    assets_dir: *const c_char,
    allowance_bytes: u64,
    out: *mut MorkFootprint,
    decline: *mut MorkDecline,
    why: *mut c_char,
    why_len: usize,
) -> MorkResult {
    panic_hook::install();
    // SAFETY: from the caller.
    unsafe { explain(why, why_len, "") };
    if out.is_null() {
        return MorkResult::BadArgument;
    }
    let mut notes = CacheNotes::default();
    // SAFETY: the caller guarantees the handle, the strings, `out`, `decline` and `why`.
    unsafe {
        enter(core, |api| {
            report(why, why_len, decline, MorkDecline::None, "");
            let (Some(content_dir), Ok(assets_dir)) = (path_arg(content_dir), assets_arg(assets_dir)) else {
                return MorkResult::BadArgument;
            };
            if !cache_why(why, why_len) {
                return MorkResult::BadArgument;
            }
            let measured = api.content_footprint(identity, content_dir, assets_dir, allowance_bytes, &mut notes);
            match measured {
                Ok(footprint) => {
                    explain_with_notes(why, why_len, "", &notes);
                    deliver(out, Ok(footprint))
                }
                Err(failure) => failed_with_notes(why, why_len, decline, &failure, &notes),
            }
        })
    }
}

/// Loads the content `identity` into `block`, sized by `mork_core_content_footprint`, from where
/// that reads it: what `mork_core_content` reads, and the actor kinds it names from the unpacked
/// assets in `assets_dir`, or none when `assets_dir` is null. The block stays the core's until
/// `mork_core_content_release` succeeds or `mork_core_shutdown` returns. A second load before a
/// release is `MorkResult_BadState`. `why` and `decline` are written as
/// `mork_core_content_footprint` writes them, a null `block` standing for its null `out`.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `block` valid for `len` bytes; the
/// strings null or NUL-terminated; `decline` null or valid for a write; `why` null or valid for
/// writes of `why_len` bytes.
#[must_use = "an error means no content was loaded"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_content_load(
    core: *mut MorkCore,
    block: *mut c_void,
    len: usize,
    identity: MorkContentIdentity,
    content_dir: *const c_char,
    assets_dir: *const c_char,
    decline: *mut MorkDecline,
    why: *mut c_char,
    why_len: usize,
) -> MorkResult {
    panic_hook::install();
    // SAFETY: from the caller.
    unsafe { explain(why, why_len, "") };
    if block.is_null() {
        return MorkResult::BadBlock;
    }
    let mut notes = CacheNotes::default();
    // SAFETY: the caller guarantees the handle, the block, the strings, `decline` and `why`.
    unsafe {
        enter(core, |api| {
            report(why, why_len, decline, MorkDecline::None, "");
            let (Some(content_dir), Ok(assets_dir)) = (path_arg(content_dir), assets_arg(assets_dir)) else {
                return MorkResult::BadArgument;
            };
            if !cache_why(why, why_len) {
                return MorkResult::BadArgument;
            }
            let loaded = api.load_content(block.cast(), len, identity, content_dir, assets_dir, &mut notes);
            match loaded {
                Ok(()) => {
                    explain_with_notes(why, why_len, "", &notes);
                    MorkResult::Ok
                }
                Err(failure) => failed_with_notes(why, why_len, decline, &failure, &notes),
            }
        })
    }
}

/// The held content, borrowed until `mork_core_content_release` succeeds or `mork_core_shutdown`
/// returns; null while none is held, and for a null, stale or shut-down handle, or a call from the
/// wrong thread.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "null means no content is held, the core is gone or called from the wrong thread"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_content(core: *const MorkCore) -> *const MorkContent {
    // SAFETY: the caller guarantees the handle; `live_core` checked it, and this thread owns the core.
    let content = unsafe { live_core(core) }.ok().and_then(|core| unsafe { CoreApi::content_of(core) });
    content.map_or(null(), core::ptr::from_ref)
}

/// Gives the content block back to the client. The block's lifetime rule: the core reads it until
/// this call succeeds or `mork_core_shutdown` returns, and refuses it, `MorkResult_BadState`, while
/// anything may still read the block:
/// a session open or ending (the view's `session` not `Absent`), whose world reads the palette and
/// worldgen from it. The net task reads nothing of the block, so in any connection state with no
/// session, `Connecting`, `Closing` and `AwaitingContent` among them, the block may go back.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means the block is still the core's"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_content_release(core: *mut MorkCore) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, CoreApi::release_content) }
}

/// Runs `call` on the actors of the live core `core` names.
///
/// # Safety
/// As `live_core`.
unsafe fn with_actors(core: *mut MorkCore, call: impl FnOnce(&mut Actors) -> MorkResult) -> MorkResult {
    // SAFETY: from the caller.
    unsafe { enter(core, |api| api.actors().map_or_else(|error| error, call)) }
}

/// The number of actor kinds the content loaded, stored in `out`; kinds are numbered from 0 in
/// the content's order.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` null or valid for a write.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_actor_kinds(core: *mut MorkCore, out: *mut u32) -> MorkResult {
    if out.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, and `out` is valid for a write.
    unsafe { with_actors(core, |actors| deliver(out, actors.kind_count())) }
}

/// The number of meshes each actor kind is drawn by, stored in `out`: its own, level 0, and one for each level
/// the client's content derives from it, nearest first (`MorkActorsView::level_count`).
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` null or valid for a write.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_actor_levels(core: *mut MorkCore, out: *mut u32) -> MorkResult {
    if out.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, and `out` is valid for a write.
    unsafe { with_actors(core, |actors| deliver(out, actors.level_count())) }
}

/// Kind `kind`'s mesh at level `level`, stored in `out`: level 0 is the whole mesh, each next one a mesh derived
/// from it, which may keep all its detail (a mixed-bone kind repeats the original, and a part the derivation cannot
/// merge keeps its geometry).
/// `MorkResult_BadArgument` for a level `mork_core_actor_levels` does not count. Borrowed from the content block, so
/// valid until the content is released.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` null or valid for a write.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_actor_mesh(
    core: *mut MorkCore,
    kind: u32,
    level: u32,
    out: *mut MorkActorMesh,
) -> MorkResult {
    if out.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, and `out` is valid for a write.
    unsafe { with_actors(core, |actors| deliver(out, actors.mesh(kind, level))) }
}

/// Stands the client's own crowd, which a bench or trial sets and ordinary play does not, of `count` actors on a
/// grid whose low corner is `corner`, in the session's table, all of the actor kind `kind` or of mixed kinds for
/// `MORK_ACTOR_KIND_MIXED`, and stores the grid's side in metres in `side`. The core scripts the crowd itself in each
/// `mork_core_actors_pump`, so that no client steers an actor: its walks, attacks, flinches and
/// glances at the camera are the same for the same count and kind. Needs an open session with
/// actors, else `MorkResult_BadState`, which it is also when the session's crowd already stands.
/// `MorkResult_NoRoom` when the session's actors or its table's free slots are fewer than `count`,
/// and `MorkResult_BadArgument` for a null `corner` or `side`, an unknown `kind`, or a corner that
/// would place the grid off the world; a refused crowd leaves no actor behind.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `corner` null or valid; `side` null or
/// valid for a write.
#[must_use = "an error means no crowd was stood"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_crowd_stand(
    core: *mut MorkCore,
    count: u32,
    kind: u32,
    corner: *const MorkPosition,
    side: *mut f32,
) -> MorkResult {
    if side.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle and `corner` null or valid, and `side` is valid for a write.
    unsafe {
        with_actors(core, |actors| {
            let Some(corner) = corner.as_ref() else {
                return MorkResult::BadArgument;
            };
            deliver(side, actors.stand_crowd(count, kind, corner))
        })
    }
}

/// Stands the client's own crowd as `mork_core_crowd_stand` does, of `counts[kind]` actors of each of the `kinds`
/// kinds `counts` points to (`MorkContent::actor_counts`), in a placement that is the same for the same counts, so
/// that each kind comes out as counted. `MorkResult_BadArgument` also for a null `counts` or a count for a kind the
/// content does not have.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `counts` null or valid for reads of `kinds` numbers;
/// `corner` null or valid; `side` null or valid for a write.
#[must_use = "an error means no crowd was stood"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_crowd_stand_counts(
    core: *mut MorkCore,
    counts: *const u32,
    kinds: u32,
    corner: *const MorkPosition,
    side: *mut f32,
) -> MorkResult {
    if side.is_null() || counts.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, `counts`, `corner` and `side`.
    unsafe {
        with_actors(core, |actors| {
            let Some(corner) = corner.as_ref() else {
                return MorkResult::BadArgument;
            };
            let counts = std::slice::from_raw_parts(counts, kinds as usize);
            deliver(side, actors.stand_crowd_counts(counts, corner))
        })
    }
}

/// Advances every actor by `dt` seconds and composes the frame's view relative to `camera`.
/// With `first_person`, the player's own actor is drawn as seen from that eye, which the camera looks
/// out from: it faces the eye's yaw and looks along its pitch, its body stands below the eye, and what
/// the eye sits in is not drawn. With null it is drawn whole, as any player, so a camera elsewhere
/// shows it from outside. A `first_person` with a number that is not finite, or a pitch past a
/// quarter turn, is a `MorkResult_BadArgument`.
/// Bounded synchronous work, which allocates nothing.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `camera` null or valid; `first_person`
/// null or valid.
#[must_use = "an error means the view is the previous frame's"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_actors_pump(
    core: *mut MorkCore,
    dt: f32,
    camera: *const MorkPosition,
    first_person: *const MorkFirstPersonEye,
) -> MorkResult {
    // SAFETY: the caller guarantees the handle, and `camera` and `first_person` null or valid.
    unsafe {
        enter(core, |api| {
            let Some(camera) = camera.as_ref() else {
                return MorkResult::BadArgument;
            };
            api.pump_actors(dt, *camera, first_person.as_ref().copied())
        })
    }
}

/// The last pumped frame of the actors, stored in `out`. Its arrays are borrowed from the session
/// block: valid until the next actor call or the session's end.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` null or valid for a write.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_actors_view(core: *mut MorkCore, out: *mut MorkActorsView) -> MorkResult {
    if out.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, and `out` is valid for a write.
    unsafe { with_actors(core, |actors| deliver(out, actors.view())) }
}

/// `at` moved by `dx`, `dy`, `dz` metres, with its offset kept inside its chunk, stored in `out`.
/// The one place a client does chunk arithmetic, so it never does its own. `MorkResult_BadArgument`
/// for a move longer than a kilometre on an axis, or past the world's last chunk;
/// `MorkResult_DigestMismatch` until `mork_core_check_digest` has agreed.
///
/// # Safety
/// `at` must be null or valid; `out` null or valid for a write.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_position_moved(
    at: *const MorkPosition,
    dx: f32,
    dy: f32,
    dz: f32,
    out: *mut MorkPosition,
) -> MorkResult {
    panic_hook::install();
    if let Err(error) = agreed() {
        return error;
    }
    // SAFETY: the caller guarantees validity.
    let Some(at) = (unsafe { at.as_ref() }) else {
        return MorkResult::BadArgument;
    };
    if out.is_null() || !at.is_valid() {
        return MorkResult::BadArgument;
    }
    let moved = at.moved([dx, dy, dz]).filter(MorkPosition::is_valid);
    // SAFETY: non-null, and the caller promises it is valid for a write.
    unsafe { deliver(out, moved.ok_or(MorkResult::BadArgument)) }
}

/// The metres from `from` to `to` on each axis, stored in `out[0..3]`: exact enough in f32 for
/// positions near each other, as a camera and what it looks at are. `MorkResult_DigestMismatch`
/// until `mork_core_check_digest` has agreed.
///
/// # Safety
/// `from` and `to` must be null or valid; `out` null or valid for writes of three floats.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_position_to(
    from: *const MorkPosition,
    to: *const MorkPosition,
    out: *mut f32,
) -> MorkResult {
    panic_hook::install();
    if let Err(error) = agreed() {
        return error;
    }
    // SAFETY: the caller guarantees validity.
    let (Some(from), Some(to)) = (unsafe { from.as_ref() }, unsafe { to.as_ref() }) else {
        return MorkResult::BadArgument;
    };
    if out.is_null() || !from.is_valid() || !to.is_valid() {
        return MorkResult::BadArgument;
    }
    // SAFETY: non-null, and the caller promises three writable floats.
    unsafe { out.cast::<[f32; 3]>().write_unaligned(from.to(to)) };
    MorkResult::Ok
}

/// Starts holding the server's world in `block`, once connected and with no session ending. The
/// block stays the core's until the view's `session` shows `Absent` after `mork_core_session_end`,
/// or `mork_core_shutdown` has returned. The session is the one `mork_core_session_plan` last planned,
/// for the world the view's `announcement` describes, and the view shows its view distance as the one
/// in use. `BadState` without a plan since the connection; a block too small or misaligned is `BadBlock`.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `block` must be valid for `len` bytes.
#[must_use = "an error means no session was started"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_session_begin(core: *mut MorkCore, block: *mut c_void, len: usize) -> MorkResult {
    panic_hook::install();
    if block.is_null() {
        return MorkResult::BadBlock;
    }
    // SAFETY: the caller guarantees the handle and the block.
    unsafe { enter(core, |api| api.begin_planned(block.cast(), len)) }
}

/// Starts giving the session's block back and returns at once. The block is the client's again
/// when the view's `session` shows `Absent`, which the pump brings about once the workers have
/// cancelled what they hold; `mork_core_shutdown` waits for that itself.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means the core is gone or called from the wrong thread"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_session_end(core: *mut MorkCore) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe {
        enter(core, |api| {
            api.end_session();
            MorkResult::Ok
        })
    }
}

/// Asks the server for the chunk at chunk coordinates (x, y, z), and for its edits from then on.
/// On new ground, `MorkResult_OutsideView` before `mork_core_look_from`, and for a chunk whose own map square or one
/// of its nine columns' is not among those the view distance touches.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means the chunk was not asked for"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_want_chunk(core: *mut MorkCore, x: i32, y: i32, z: i32) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, |api| api.want_chunk(ChunkPos::new(x, y, z))) }
}

/// Lets the chunk at chunk coordinates (x, y, z) go: the session's room for it is free for another,
/// and the server tells no more of it. A chunk not wanted is let go already.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means the chunk is still held"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_unwant_chunk(core: *mut MorkCore, x: i32, y: i32, z: i32) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, |api| api.unwant_chunk(ChunkPos::new(x, y, z))) }
}

/// Says where the client looks from, the chunk at chunk coordinates (x, y, z); it sees the view distance in use
/// (`MorkView::view_distance_m`) from there. The chunks the session holds follow from then on, a part of the way each
/// pump: the nearest that are missing are asked for first, and when the session has no room for one, the chunk
/// farthest outside the view distance is let go. The view's world stats say how much of it is held. A client that
/// looks from somewhere leaves `mork_core_want_chunk` and `mork_core_unwant_chunk` alone. `MorkResult_BadState`
/// without an open session; `MorkResult_NoRoom` when the session was sized for less, or on new ground when the view
/// distance is wider than a map square.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means the chunks do not follow"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_look_from(core: *mut MorkCore, x: i32, y: i32, z: i32) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, |api| api.look_in_use(ChunkPos::new(x, y, z))) }
}

/// Takes the offer at `choice` of the `MorkViewSetting` `setting` as the player's (`MorkView::choices`), and looks
/// from where `mork_core_look_from` last said as far as it has the session see. A view distance farther than the
/// session's is taken and shows once the client has rejoined (`MorkViewChoices::rejoin_owed`).
/// `MorkResult_BadArgument` for a value no setting has, a place past its list and a view distance that cannot be had;
/// `MorkResult_BadState` without an open session; `MorkResult_NoRoom` when the session holds less than it was sized
/// for. The choice is written to the player's folder by `mork_core_keep_view_settings`, not here.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means the choice was not taken"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_choose_view(core: *mut MorkCore, setting: u32, choice: u32) -> MorkResult {
    let Some(setting) = MorkViewSetting::from_code(setting) else {
        return MorkResult::BadArgument;
    };
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, |api| api.choose_view(setting, choice)) }
}

/// Writes the player's choice of view to their folder when it is not what the file there holds, and stores 1 in
/// `wrote` once written, 0 when there was nothing to write. It writes and syncs on the calling thread: a client calls
/// it when the player is done choosing. On `MorkResult_ViewSettingsUnwritten` `why` is the file and the system's
/// reason, NUL-terminated and cut to `why_len`, and the next call tries again; empty otherwise.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `wrote` null or valid for a write; `why` null or valid for
/// writes of `why_len` bytes.
#[must_use = "an error means the choice is not kept and `wrote` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_keep_view_settings(
    core: *mut MorkCore,
    wrote: *mut u8,
    why: *mut c_char,
    why_len: usize,
) -> MorkResult {
    panic_hook::install();
    // SAFETY: from the caller.
    unsafe { explain(why, why_len, "") };
    if wrote.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, `why`, and `wrote`, which is valid for a write.
    unsafe {
        enter(core, |api| {
            let mut said = ViewSaid::new();
            let kept = api.keep_view_settings(&mut said).map(u8::from);
            explain(why, why_len, said.as_str());
            deliver(wrote, kept)
        })
    }
}

/// Writes to `why` why the player's view settings file could not be read at init, naming it, NUL-terminated and cut to
/// `why_len`: the player then has content's default, and the next keep replaces the file. Empty when it could be read.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `why` null or valid for writes of `why_len` bytes.
#[must_use = "an error means the core is gone or called from the wrong thread"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_view_settings_fault(
    core: *mut MorkCore,
    why: *mut c_char,
    why_len: usize,
) -> MorkResult {
    // SAFETY: from the caller.
    unsafe { explain(why, why_len, "") };
    // SAFETY: the caller guarantees the handle and `why`.
    unsafe {
        enter(core, |api| {
            explain(why, why_len, api.view_settings_fault());
            MorkResult::Ok
        })
    }
}

/// Tells the server what the player wants for server tick `tick`: `forward` and `strafe` from -127
/// to 127 along and across the facing `yaw`, in 65536ths of a turn, looking `pitch` of those steps
/// above level (below it when negative), at most `MORK_MAX_PITCH` either way, and a jump if `jump`
/// is 1 (0 for none). A pitch past straight up or down, or a jump that is neither, is
/// `MorkResult_BadArgument`. `action` is what the player wants on this tick alone: `MORK_ACTION_NONE`,
/// `MORK_ACTION_GRAB` or `MORK_ACTION_LET_GO` on a ladder, `MORK_ACTION_LIE_DOWN` or `MORK_ACTION_GET_UP` of its
/// stance; `grabbing` is 1 while the key that grabs is held, which keeps a grab that found no ladder waiting for
/// one; any other value of either is `MorkResult_BadArgument`. An input that carries an action is applied on a tick
/// of its own. A positive `strafe` is to the player's left, a negative one to its
/// right; a quarter turn of `yaw` turns the facing from +z toward +x. Others see the player's body
/// bend to its pitch.
/// The server holds an input until its tick, applies a late one at its next, and refuses one more
/// than the view's `input_lead_ticks` ahead. A player that sends nothing for the content's
/// `stale_after_ticks` stands still. `hand`, when not null, is the slot of the player's kit it
/// takes into the hand as that tick begins, which it keeps until it chooses again, across sessions
/// too; an empty slot empties the hand, and the view's player and every actor row say what it
/// wields once the server has applied it. A slot at or past the content's `kit_slots` is
/// `MorkResult_BadArgument`. `build`, when not null, is the block the player breaks or
/// places as that tick begins: the server makes it of the world where its look meets the voxel
/// from where the player stands as that tick begins and the rules allow it, and ignores it
/// otherwise, and the chunk says which as any edit's does. One that looks nowhere or places a
/// block that cannot be placed is `MorkResult_BadArgument` here. `jump` rises and `descend` sinks a
/// player that flies; a walker jumps off the ground and does nothing for `descend`. `mode`, when not
/// null, is the `MorkMovementMode` the player asks to move in from that tick on, which the server
/// grants or denies as the view's `mode_admissions` say, and the view's player says which it moves
/// in; a value no mode has is `MorkResult_BadArgument`. The input's sequence number is stored in
/// `seq`, and the view's player says what became of it.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `hand`, `build` and `mode` null or valid;
/// `seq` null or valid for a write.
#[must_use = "an error means the input was not sent"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_send_input(
    core: *mut MorkCore,
    tick: u64,
    forward: i8,
    strafe: i8,
    yaw: u16,
    pitch: i16,
    jump: u8,
    descend: u8,
    action: u8,
    grabbing: u8,
    hand: *const u8,
    build: *const MorkBuild,
    mode: *const u32,
    seq: *mut u32,
) -> MorkResult {
    let (Some(jump), Some(descend), Some(grabbing), Some(action)) =
        (flag(jump), flag(descend), flag(grabbing), action_of(action))
    else {
        return MorkResult::BadArgument;
    };
    if !pitch_is_valid(pitch) {
        return MorkResult::BadArgument;
    }
    if seq.is_null() {
        return MorkResult::BadArgument;
    }
    let input = MoveInput { forward, strafe, yaw, pitch, jump, descend, action, grabbing };
    // SAFETY: the caller guarantees the handle, `hand`, `build` and `mode` null or valid, and `seq`
    // is valid for a write. `build` and `mode` are read only once the handle is checked (the
    // checklist above).
    unsafe {
        enter(core, |api| {
            let build = match build.as_ref().map(MorkBuild::checked) {
                Some(None) => return MorkResult::BadArgument,
                Some(build) => build,
                None => None,
            };
            let mode = match mode.as_ref().map(|&value| MorkMovementMode::of(value)) {
                Some(None) => return MorkResult::BadArgument,
                Some(mode) => mode,
                None => None,
            };
            deliver(seq, api.send_input(tick, input, hand.as_ref().copied(), build, mode))
        })
    }
}

/// The player's walk for this frame, which the client makes once a frame with what the player holds: the
/// core stamps the input with the tick a round trip ahead of the client's clock (the view's `prediction`
/// has the round trip and the lead), sends it, and shows the player where the server will say it stands by
/// then: the view's player `position`. The controls are `mork_core_send_input`'s, but no `tick`. `out`'s
/// `outcome` says what came of it: `MorkWalkOutcome_Sent`, with the input's `seq` and `tick`;
/// `MorkWalkOutcome_Skipped`, when this frame has no attempt left or no world is held yet, which spends
/// nothing; or `MorkWalkOutcome_Full`, when the queue to the server was full: the attempt is spent, and the
/// client offers the hand, the build and the mode again with the next frame's. `MorkResult_BadState`
/// until the server has said where the player is, and while the player is barred (`MorkPlayer::barred`).
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `hand`, `build` and `mode` null or valid;
/// `out` null or valid for a write.
#[must_use = "an error means the walk was not made"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_walk(
    core: *mut MorkCore,
    forward: i8,
    strafe: i8,
    yaw: u16,
    pitch: i16,
    jump: u8,
    descend: u8,
    action: u8,
    grabbing: u8,
    hand: *const u8,
    build: *const MorkBuild,
    mode: *const u32,
    out: *mut MorkWalked,
) -> MorkResult {
    let (Some(jump), Some(descend), Some(grabbing), Some(action)) =
        (flag(jump), flag(descend), flag(grabbing), action_of(action))
    else {
        return MorkResult::BadArgument;
    };
    if !pitch_is_valid(pitch) || out.is_null() {
        return MorkResult::BadArgument;
    }
    let input = MoveInput { forward, strafe, yaw, pitch, jump, descend, action, grabbing };
    // SAFETY: as `mork_core_send_input`, and `out` is valid for a write.
    unsafe {
        enter(core, |api| {
            let build = match build.as_ref().map(MorkBuild::checked) {
                Some(None) => return MorkResult::BadArgument,
                Some(build) => build,
                None => None,
            };
            let mode = match mode.as_ref().map(|&value| MorkMovementMode::of(value)) {
                Some(None) => return MorkResult::BadArgument,
                Some(mode) => mode,
                None => None,
            };
            deliver(out, api.walk(Controls { input, hand: hand.as_ref().copied(), build, mode }))
        })
    }
}

/// What the player aims at looking along `direction[0..3]` (of any length but none, else
/// `MorkResult_BadArgument`) from its eyes, at `told_position` of the send horizon (or
/// `told_position` while the server's pose is shown), as far as it reaches, stored in `out`: the
/// first block of the chunks the client holds with writing predicted builds laid over them, the
/// voxel a block placed against it would go in, and the look the direction was rounded to, which a
/// build aimed so carries for the server to judge it along. The eyes and the reach are of the
/// player's actor kind in the session's held content, which the server judges a build by.
/// `MorkResult_BadState` until a session holds the world and the server has said where the player
/// is.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `direction` null or valid for three
/// floats, `out` null or valid for a write.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_aim(core: *mut MorkCore, direction: *const f32, out: *mut MorkAim) -> MorkResult {
    if direction.is_null() || out.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: non-null, and the caller promises three floats.
    let direction = unsafe { direction.cast::<[f32; 3]>().read() };
    // SAFETY: the caller guarantees the handle, and `out` is valid for a write.
    unsafe { enter(core, |api| deliver(out, api.aim(direction).map(MorkAim::from))) }
}

/// The chunk at chunk coordinates (x, y, z) as the client holds it, stored in `out` on
/// `MorkResult_Ok` and valid until the next pump; `MorkResult_NotHeld` while it has not arrived.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` null or valid for a write.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_chunk(
    core: *mut MorkCore,
    x: i32,
    y: i32,
    z: i32,
    out: *mut MorkChunk,
) -> MorkResult {
    if out.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, and `out` is valid for a write.
    unsafe { enter(core, |api| deliver(out, api.chunk(ChunkPos::new(x, y, z)).map(MorkChunk::from))) }
}

/// The mesh pages of the chunks held, stored in `out`: what to copy to the GPU and what to draw.
/// It names the same pages again at every call until `mork_core_terrain_taken` says they are
/// copied. Valid until the next pump.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` null or valid for a write.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_terrain(core: *mut MorkCore, out: *mut MorkTerrain) -> MorkResult {
    if out.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, and `out` is valid for a write.
    unsafe { enter(core, |api| deliver(out, api.terrain())) }
}

/// Says the client has copied the pages and taken the live pages by sector that the last
/// `mork_core_terrain` gave.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means nothing was marked copied"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_terrain_taken(core: *mut MorkCore) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, CoreApi::terrain_taken) }
}

/// Fills `out` with the cracks to draw (`MorkCrackGrids`): the chunks with a cracked voxel and their
/// grids, from the cracks the server has told of and no predicted build writes. Grid 0 and the grids
/// past the chunks' are left as they were. `MorkResult_BadState` while no session's world is held.
/// Bounded synchronous work, which allocates nothing.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` null or an initialised
/// `MorkCrackGrids`, as zeroed memory is, that nothing else reads or writes during the call.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_crack_grids(core: *mut MorkCore, out: *mut MorkCrackGrids) -> MorkResult {
    // SAFETY: the caller guarantees the handle, and `out` null or initialised and its own.
    unsafe {
        enter(core, |api| match out.as_mut() {
            Some(out) => api.crack_grids(out),
            None => MorkResult::BadArgument,
        })
    }
}

/// Takes the `count` cracks of `cracks` into the client's table as if the server had told of them now,
/// for a measurement or a shot, which fills the table itself. One of a chunk not held is passed over.
/// Like any other, each is gone once it has not been given again for a while.
/// `MorkResult_BadArgument`, and none taken, for a `count` over `MORK_CRACKS_SHOWN` or a stage
/// outside 1 to `MORK_CRACK_STAGES`; `MorkResult_BadState` while no session's world is held.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `cracks` null or valid for `count` reads.
#[must_use = "an error means no crack was taken"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_show_cracks(
    core: *mut MorkCore,
    cracks: *const MorkCrack,
    count: u32,
) -> MorkResult {
    // SAFETY: the caller guarantees the handle, and `cracks` null or valid for `count` reads.
    unsafe {
        enter(core, |api| {
            if count == 0 {
                return MorkResult::Ok;
            }
            if cracks.is_null() || count as usize > MORK_CRACKS_SHOWN {
                return MorkResult::BadArgument;
            }
            api.show_cracks(std::slice::from_raw_parts(cracks, count as usize))
        })
    }
}

/// Takes the damage of `count` plants into the client's table as `mork_core_show_cracks` takes cracks.
/// One of a column not followed is passed over. `MorkResult_BadArgument`, and none taken, for a `count`
/// over `MORK_CRACKS_SHOWN`, a stage outside 1 to `MORK_CRACK_STAGES`, a side from `MORK_PLANT_SIDES` on
/// or a cell from `MORK_COLUMN_PLANTS` on; `MorkResult_BadState` while no session's world is held.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `plants` null or valid for `count` reads.
#[must_use = "an error means no plant was taken"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_show_struck_plants(
    core: *mut MorkCore,
    plants: *const MorkStruckPlant,
    count: u32,
) -> MorkResult {
    // SAFETY: the caller guarantees the handle, and `plants` null or valid for `count` reads.
    unsafe {
        enter(core, |api| {
            if count == 0 {
                return MorkResult::Ok;
            }
            if plants.is_null() || count as usize > MORK_CRACKS_SHOWN {
                return MorkResult::BadArgument;
            }
            api.show_struck_plants(std::slice::from_raw_parts(plants, count as usize))
        })
    }
}

/// Standing trees and loose rocks in faceted chunk column `(cx, cz)`, stored in
/// `out[0..*out_count]` (at most `MORK_COLUMN_PLANTS` entries), with `*out_ready = 1` when the
/// owning map square is built and `0` when it was queued for a worker thread and the caller should
/// ask again on a later frame. On non-faceted worlds writes `*out_count = 0` and `*out_ready = 1`.
/// Zero allocation on warm squares. `MorkResult_BadArgument` when any out-pointer is null;
/// `MorkResult_BadState` while no session's world is held.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` null or valid for writes of
/// `MORK_COLUMN_PLANTS` entries; `out_count` and `out_ready` null or valid for a write.
#[must_use = "an error means `out`, `out_count` and `out_ready` were not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_column_plants(
    core: *mut MorkCore,
    cx: i32,
    cz: i32,
    out: *mut MorkPlantInstance,
    out_count: *mut u32,
    out_ready: *mut u8,
) -> MorkResult {
    if out.is_null() || out_count.is_null() || out_ready.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, and that `out`, `out_count` and `out_ready` are valid for writes.
    unsafe {
        enter(core, |api| {
            let mut plants = [MorkPlantInstance::default(); MORK_COLUMN_PLANTS];
            match api.column_plants(ColumnPos::new(cx, cz), &mut plants) {
                Ok((count, ready)) => {
                    std::ptr::copy_nonoverlapping(plants.as_ptr(), out, count as usize);
                    out_count.write(count);
                    out_ready.write(u8::from(ready));
                    MorkResult::Ok
                }
                Err(error) => error,
            }
        })
    }
}

/// Drains chunk columns whose standing-plant removal mask changed since the last call into `out`
/// (up to `cap` entries), writing the number written to `out_count` and setting `*out_overflow`
/// to 1 when the dirty list overflowed so the caller should reset its plant cache.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` valid for writes of `cap` entries
/// when `cap > 0`; `out_count` and `out_overflow` non-null and valid for writes.
#[must_use = "an error means `out`, `out_count` and `out_overflow` were not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_drain_dirty_plant_columns(
    core: *mut MorkCore,
    out: *mut MorkColumnPos,
    cap: u32,
    out_count: *mut u32,
    out_overflow: *mut u8,
) -> MorkResult {
    if out_count.is_null() || out_overflow.is_null() || (cap > 0 && out.is_null()) {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, and that `out` (`cap` entries), `out_count`, and
    // `out_overflow` are valid for writes.
    unsafe {
        enter(core, |api| {
            let slice = if cap == 0 { &mut [] } else { std::slice::from_raw_parts_mut(out, cap as usize) };
            match api.drain_dirty_plant_columns(slice) {
                Ok((count, overflow)) => {
                    out_count.write(count);
                    out_overflow.write(u8::from(overflow));
                    MorkResult::Ok
                }
                Err(error) => error,
            }
        })
    }
}

/// The light slots (`MorkLightSlots`), stored in `out`: each actor's published carried light and
/// which slots changed since `mork_core_light_slots_taken` last said they were copied. It names the
/// same changes again at every call until then. Valid until the next pump.
/// `MorkResult_BadState` while no session's world is held.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` null or valid for a write.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_light_slots(core: *mut MorkCore, out: *mut MorkLightSlots) -> MorkResult {
    if out.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, and `out` is valid for a write.
    unsafe { enter(core, |api| deliver(out, api.light_slots())) }
}

/// The beams (`MorkBeams`), stored in `out`: each light slot's cone light, its pose this pump and its
/// box. A slot's box is new where `mork_core_light_slots` names the slot among its changes. Valid
/// until the next pump. `MorkResult_BadState` while no session's world is held.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` null or valid for a write.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_beams(core: *mut MorkCore, out: *mut MorkBeams) -> MorkResult {
    if out.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, and `out` is valid for a write.
    unsafe { enter(core, |api| deliver(out, api.beams())) }
}

/// How many of the crowd, or while no crowd stands of the server's actors other than the players, the last pump
/// drew at the nearest level of detail relative to `camera` a beam lights, by the box it is drawn with, stored in
/// `out`: what a bench shows its beam fell on. Of those, how many the client's renderer left out of what it submitted,
/// stored in `out_left_out`: `submitted` holds a word for each of the table's first `rows` rows, 0 for one left out,
/// and a row past them counts as left out. Bounded synchronous work, a walk for each such actor inside a beam, which
/// allocates nothing. `MorkResult_BadState` while no session's world is held.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `camera` null or valid; `submitted` null or valid for
/// `rows` reads; `out` and `out_left_out` null or valid for a write.
#[must_use = "an error means `out` and `out_left_out` were not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_near_crowd_beamed(
    core: *mut MorkCore,
    camera: *const MorkPosition,
    submitted: *const u32,
    rows: u32,
    out: *mut u32,
    out_left_out: *mut u32,
) -> MorkResult {
    if out.is_null() || out_left_out.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, `camera` null or valid, `submitted` null or valid for `rows` reads,
    // and `out` and `out_left_out` valid for a write.
    unsafe {
        enter(core, |api| {
            let Some(camera) = camera.as_ref().filter(|camera| camera.is_valid()) else {
                return MorkResult::BadArgument;
            };
            let submitted = match rows {
                0 => &[][..],
                _ if submitted.is_null() => return MorkResult::BadArgument,
                _ => std::slice::from_raw_parts(submitted, rows as usize),
            };
            match api.near_crowd_beamed(camera, submitted) {
                Ok((beamed, left_out)) => {
                    out.write(beamed);
                    out_left_out.write(left_out);
                    MorkResult::Ok
                }
                Err(error) => error,
            }
        })
    }
}

/// How many of the server's actors the last pump drew within `metres` of the player's own, measured level, stored in
/// `out`: what a bench shows a horde that hunts its player has come to. The player's own and the client's crowd do not
/// count, and it is 0 while the player's own is not drawn. A pass over the actors drawn, which allocates nothing.
/// `MorkResult_BadArgument` for `metres` that is negative or not finite, `MorkResult_BadState` while no session's
/// world is held.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` null or valid for a write.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_told_near_own(core: *mut MorkCore, metres: f32, out: *mut u32) -> MorkResult {
    if out.is_null() || !metres.is_finite() || metres < 0.0 {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, and `out` is valid for a write.
    unsafe { enter(core, |api| deliver(out, api.told_near_own(metres))) }
}

/// How many of the server's actors other than the players the last pump carried over the ground, stored in `out`: what
/// a bench shows a horde walks while it is measured. One counts whose way since its last word is walked through the
/// ground the client holds and went on, level, no slower than the crowd's slowest walker; one that stands and is eased
/// to its place does not. The pump counts them, and this reads the count. `MorkResult_BadState` while no session's
/// world is held.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` null or valid for a write.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_told_carried(core: *mut MorkCore, out: *mut u32) -> MorkResult {
    if out.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, and `out` is valid for a write.
    unsafe { enter(core, |api| deliver(out, api.told_carried())) }
}

/// FFI marshaling body of `mork_core_actor_shades`, kept apart so crate tests can exercise all
/// three outputs (`words`, `out_used`, `out_walked`) against live shade records without touching
/// the process-global handle.
///
/// # Safety
/// Same pointer validity requirements as `mork_core_actor_shades`, with `out_used` and `out_walked`
/// already checked non-null.
#[allow(clippy::too_many_arguments)] // mirrors mork_core_actor_shades's C signature
pub(crate) unsafe fn actor_shades_into(
    api: &CoreApi,
    camera: *const MorkPosition,
    boxes: *const MorkBounds,
    submitted: *const u32,
    rows: u32,
    words: *mut u32,
    capacity: u32,
    out_used: *mut u32,
    out_walked: *mut u32,
) -> MorkResult {
    // SAFETY: caller guarantees pointer validity for the declared counts and non-null out-params.
    unsafe {
        let Some(camera) = camera.as_ref().filter(|camera| camera.is_valid()) else {
            return MorkResult::BadArgument;
        };
        if rows == 0 {
            out_used.write(0);
            out_walked.write(0);
            return MorkResult::Ok;
        }
        if boxes.is_null() || submitted.is_null() || words.is_null() {
            return MorkResult::BadArgument;
        }
        let boxes = std::slice::from_raw_parts(boxes, rows as usize);
        if !boxes.iter().all(|b| b.low.iter().chain(&b.high).all(|at| at.is_finite())) {
            return MorkResult::BadArgument;
        }
        let submitted = std::slice::from_raw_parts(submitted, rows as usize);
        let words = std::slice::from_raw_parts_mut(words, capacity as usize);
        match api.actor_shades(camera, boxes, submitted, words) {
            Ok((used, walked)) => {
                out_used.write(used);
                out_walked.write(walked);
                MorkResult::Ok
            }
            Err(error) => error,
        }
    }
}

/// Packs the published per-bone flashlight shade records for the `rows` drawn actors into `words`,
/// storing the words written in `out_used` and the count of submitted actors in a live beam that
/// had no valid record (and will walk on the GPU) in `out_walked`. Both are 0 when no session's
/// world or actors' table is held, when `rows` is 0, or when no beam is live.
///
/// The layout is `2 * rows` header words (`[shaded_mask, first_word | (words_per_record << 24)]`
/// per row, zeroed for unsubmitted rows) followed by compacted per-beam bone bit-records for
/// submitted rows only. Bounded synchronous work, which allocates nothing.
///
/// `MorkResult_BadArgument` for a null `out_used` or `out_walked`, an invalid `camera`, non-finite
/// `boxes`, a null `boxes`, `submitted` or `words` with `rows > 0`, or `rows` past the actors'
/// table's drawn rows; `MorkResult_NoRoom` when `capacity` cannot hold the packed words. Every
/// error leaves `words`, `out_used` and `out_walked` untouched.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `camera` null or valid; `boxes` and
/// `submitted` null or valid for `rows` reads; `words` null or valid for `capacity` writes;
/// `out_used` and `out_walked` null or valid for writes.
#[must_use = "an error means `words`, `out_used` and `out_walked` were not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_actor_shades(
    core: *mut MorkCore,
    camera: *const MorkPosition,
    boxes: *const MorkBounds,
    submitted: *const u32,
    rows: u32,
    words: *mut u32,
    capacity: u32,
    out_used: *mut u32,
    out_walked: *mut u32,
) -> MorkResult {
    panic_hook::install();
    if out_used.is_null() || out_walked.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, pointers null or valid for their counts, and
    // `out_used`/`out_walked` valid for writes.
    unsafe {
        enter(core, |api| actor_shades_into(api, camera, boxes, submitted, rows, words, capacity, out_used, out_walked))
    }
}

/// Says the client has copied the light slots' changes through `through`, a `sequence` that
/// `mork_core_light_slots` gave. One past the latest is `MorkResult_BadArgument` and takes nothing.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means nothing was marked copied"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_light_slots_taken(core: *mut MorkCore, through: u64) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, |api| api.light_slots_taken(through)) }
}

/// The never-darker check (D-YFHP4XFISQ2KNXGW, D-3X5JCTHQJTKKMLS6): judges `count` pixels of a
/// check run's picture of `frame`, each the light its colour is built from, the point it shows and
/// (for an actor) its drawn row and bone, against the sim's light there, and stores what it found
/// in `out`. A frame not drawn from a settled view, or drawn at another epoch than the replica's
/// now, is not judged: `out` says it was not settled. The epoch covers the world and its lights,
/// not actor poses: actor parts are judged by the newest pumped poses, so a picture must be judged
/// before actors are pumped again, as the window client does.
/// `MorkResult_BadArgument` for a null `frame` or `out`, a null `samples` with `count > 0`, more
/// pixels than `MorkConfig::check_pixels`, a core started without them, or a sample whose brightness
/// is not within 0 to 1, whose `surface` is no mark a stage writes (`MORK_LIGHT_SAMPLE_*`), whose point is
/// not finite or lies past the view distance, or an actor sample under a live beam naming a row or
/// bone not in the frame's poses; `MorkResult_BadState` while no connected session's world is held.
/// Either leaves `out` untouched.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `frame` null or valid for a read;
/// `samples` null or valid for `count` reads; `out` null or valid for a write.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_check_light(
    core: *mut MorkCore,
    frame: *const MorkLightFrame,
    samples: *const MorkLightSample,
    count: u32,
    out: *mut MorkLightCheck,
) -> MorkResult {
    if frame.is_null() || out.is_null() || (samples.is_null() && count > 0) {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, `frame` valid for a read, `samples` valid for
    // `count` reads, and `out` valid for a write. `frame` and `samples` are read only once the
    // handle is checked (the checklist above).
    unsafe {
        enter(core, |api| {
            let samples = if count == 0 { &[][..] } else { std::slice::from_raw_parts(samples, count as usize) };
            deliver(out, api.check_light(&*frame, samples))
        })
    }
}

/// Counts `nanos` for the timing whose `MorkTiming` code is `timing`. Only the client's own timings
/// take one; the core's own and unknown codes are `BadArgument`.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means the duration was not counted"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_record_timing(core: *mut MorkCore, timing: u32, nanos: u64) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, |api| api.record_timing(timing, Duration::from_nanos(nanos))) }
}

/// What the timing whose `MorkTiming` code is `timing` has counted so far, stored in `out` on
/// `MorkResult_Ok`. Each percentile comes as the bounds of the bucket it fell in.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` null or valid for a write.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_timing_summary(
    core: *mut MorkCore,
    timing: u32,
    out: *mut MorkSummary,
) -> MorkResult {
    if out.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, and `out` is valid for a write.
    unsafe { enter(core, |api| deliver(out, api.timing_summary(timing))) }
}

/// The line a report prints for the timing whose `MorkTiming` code is `timing`, stored in `out` on
/// `MorkResult_Ok`: its name, the clock it is read on and what it has counted so far, in the core's
/// words, as a profile holds it (D-GFA2WEPZTFD5MWA7); empty while it has counted nothing. The codes
/// are those below `MORK_TIMINGS`, and one that names no timing is `MorkResult_BadArgument`.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` null or valid for a write.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_timing_line(core: *mut MorkCore, timing: u32, out: *mut MorkText) -> MorkResult {
    if out.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, and `out` is valid for a write.
    unsafe { enter(core, |api| deliver(out, api.timing_line(timing))) }
}

/// Forgets what every timing has counted, the workers' too, so that what the client measures from
/// here on is counted on its own: a measured window's start. Each percentile and count read after
/// it covers only what came after.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means the timings were not cleared"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_timings_clear(core: *mut MorkCore) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, |api| api.clear_timings()) }
}

/// Clears the prediction, build and walk-report counts at a settled or measured window's start,
/// keeping the replay ring, send horizon and mid-session walk state intact.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means the prediction counts were not cleared"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_prediction_counts_clear(core: *mut MorkCore) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe {
        enter(core, |api| {
            api.clear_prediction_counts();
            MorkResult::Ok
        })
    }
}

/// Begins a frame that began at `start_ns`, in nanoseconds on the client's monotonic clock: what the
/// timings count from here on is the new frame's row, the oldest row kept being taken over, until the
/// next call. A client calls it once a frame, after it records the frame interval that ends the
/// frame before, and passes the reading that interval ends at, so a row holds its frame's interval
/// to the next and the rows' starts are the intervals' own.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means the frame's timings are counted in the frame before"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_frame_begin(core: *mut MorkCore, start_ns: u64) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, |api| api.begin_frame(start_ns)) }
}

/// Keeps `bytes`, the process's resident bytes as the client just read them, in the row of the frame
/// under way and of the frames after it, until the next reading. Reading them is a system call, so a
/// client reads them now and then, not every frame; rows before the first reading after the rows were
/// made or cleared hold none. A reading before the first `mork_core_frame_begin` has no row to be
/// kept in and is dropped: a client reads them after a frame's begin.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means the rows do not hold the reading"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_frame_resident(core: *mut MorkCore, bytes: u64) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe { enter(core, |api| api.note_resident(bytes)) }
}

/// What each of the `count` timings whose `MorkTiming` codes are in `timings` counted over the whole
/// frames that began at most `window_ms` before the frame under way, stored in `out` by place on
/// `MorkResult_Ok`: the frames, how many of them counted it, the time they spanned, and its mean and
/// worst a counted frame. The window is walked once for all of them. `MorkResult_BadArgument`, with
/// nothing written, for a code that names no timing, a null array, or a `count` of none or past
/// `MORK_TIMINGS`.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `timings` null or valid for reads of
/// `count` codes; `out` null or valid for writes of `count` figures.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_recent_frames(
    core: *mut MorkCore,
    timings: *const u32,
    count: usize,
    window_ms: u32,
    out: *mut MorkRecent,
) -> MorkResult {
    if timings.is_null() || out.is_null() || count == 0 || count > MORK_TIMINGS {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle; `timings` and `out` are non-null, and the caller
    // promises `count` codes to read and `count` figures to write.
    unsafe {
        enter(core, |api| {
            let (codes, out) = (std::slice::from_raw_parts(timings, count), std::slice::from_raw_parts_mut(out, count));
            api.recent_frames(codes, window_ms, out)
        })
    }
}

/// What the Rust heap counted over the same frames as `mork_core_recent_frames`'s of `window_ms`,
/// and the resident bytes read in them, stored in `out` on `MorkResult_Ok`.
/// `MorkResult_BadArgument`, with nothing written, for a null `out`.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` null or valid for a write.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_recent_heap(
    core: *mut MorkCore,
    window_ms: u32,
    out: *mut MorkRecentHeap,
) -> MorkResult {
    if out.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: the caller guarantees the handle, and `out` is non-null and valid for a write.
    unsafe { enter(core, |api| api.recent_heap(window_ms, &mut *out)) }
}

/// Writes a play profile to the player's folder: what made it (this build, the content held, the
/// machine, `gpu`, the GPU that drew as the client names it, `gpu_trail`, the frames after its own
/// that a frame's GPU times are recorded in, when, and `cause`, a `MorkProfileCause` code), the
/// timings' summaries for the run so far, and the rows of the frames kept, oldest first, the frame
/// under way marked as the one the profile is written in. It removes the oldest profiles past those
/// the client's content keeps. On `MorkResult_Ok` the file's path is written to `path`,
/// NUL-terminated. `gpu` is taken as UTF-8, what is not read as the replacement character.
/// `MorkResult_BadArgument`, with nothing written, for a code no cause has, a null `gpu`, or a `path`
/// null or with too little `capacity` for the file's path; `MorkResult_ProfileUnwritten` when the
/// system would not write it. `why`, when not null, is written on every return: the file and the system's
/// error of a failure; on success what older profiles could not be removed, a line each, which the
/// client logs; or empty.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `gpu` null or a NUL-terminated string;
/// `path` null or valid for writes of `capacity` bytes; `why` null or valid for writes of `why_len`
/// bytes.
#[must_use = "an error means no profile was written and `path` was not"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_write_profile(
    core: *mut MorkCore,
    cause: u32,
    gpu: *const c_char,
    gpu_trail: u32,
    path: *mut c_char,
    capacity: usize,
    why: *mut c_char,
    why_len: usize,
) -> MorkResult {
    panic_hook::install();
    // SAFETY: from the caller.
    unsafe { explain(why, why_len, "") };
    let Some(cause) = MorkProfileCause::from_code(cause) else {
        return MorkResult::BadArgument;
    };
    if gpu.is_null() || path.is_null() {
        return MorkResult::BadArgument;
    }
    // SAFETY: non-null, and the caller promises a NUL-terminated string. A driver's name need not be
    // UTF-8, or may be cut inside a character, and is no less the GPU's for it.
    let gpu = String::from_utf8_lossy(unsafe { CStr::from_ptr(gpu) }.to_bytes());
    // SAFETY: the caller guarantees the handle, `path` and `why`.
    unsafe {
        enter(core, |api| {
            let (taken, file) = api.profile_file();
            // The path is the player folder's text and a name of digits, so it is text.
            let Some(file_text) = file.to_str().filter(|text| text.len() < capacity) else {
                return MorkResult::BadArgument;
            };
            // Before the text, so the file holds the mark: whether or not the file is written, its
            // making stalls the frame, and a quit's profile marks a last frame that stalls no other.
            api.mark_capture();
            let text = api.profile(cause, &gpu, gpu_trail, taken);
            // SAFETY (each call below): from the caller.
            match api.write_profile(&file, &text) {
                Ok(untidy) => {
                    explain(why, why_len, &untidy);
                    write_text(file_text, path, capacity)
                }
                Err(error) => {
                    explain(why, why_len, &error.why);
                    error.result
                }
            }
        })
    }
}

/// Writes the visit's walk report (`walk moving: ...\nwalk stationary: ...\n`) to `out`,
/// NUL-terminated: the moving-phase counts derived via `MorkPredictionCounts::since` and the path
/// walked from the server's own words, keeping the last open-world snapshot after the session ends.
/// `MorkResult_BadArgument`, with nothing written, when `out` is null or `capacity` is too small
/// (`MORK_WALK_REPORT_BYTES` always fits).
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` null or valid for writes of
/// `capacity` bytes.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_walk_report(core: *mut MorkCore, out: *mut c_char, capacity: usize) -> MorkResult {
    // SAFETY: the caller guarantees the handle and `out` buffer.
    unsafe {
        enter(core, |api| {
            let mut buf = [0u8; MORK_WALK_REPORT_BYTES];
            let Some(len) = api.walk_report(&mut buf) else {
                return MorkResult::BadArgument;
            };
            let text = std::str::from_utf8(&buf[..len]).expect("walk report is ASCII");
            write_text(text, out, capacity)
        })
    }
}

/// Writes the visit's predicted-builds summary line (`builds predicted: ...\n`) to `out`,
/// NUL-terminated, keeping the last open-world snapshot after the session ends.
/// `MorkResult_BadArgument`, with nothing written, when `out` is null or `capacity` is too small
/// (`MORK_BUILDS_REPORT_BYTES` always fits).
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`; `out` null or valid for writes of
/// `capacity` bytes.
#[must_use = "an error means `out` was not written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_builds_report(core: *mut MorkCore, out: *mut c_char, capacity: usize) -> MorkResult {
    // SAFETY: the caller guarantees the handle and `out` buffer.
    unsafe {
        enter(core, |api| {
            let mut buf = [0u8; MORK_BUILDS_REPORT_BYTES];
            let Some(len) = api.builds_report(&mut buf) else {
                return MorkResult::BadArgument;
            };
            let text = std::str::from_utf8(&buf[..len]).expect("builds report is ASCII");
            write_text(text, out, capacity)
        })
    }
}

/// Stops the runtime and lets another core be initialised. The block is the client's to free
/// afterwards; a call with the handle is an error from then on.
///
/// # Safety
/// `core` must be null or a handle from `mork_core_init`.
#[must_use = "an error means the core was not shut down"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_core_shutdown(core: *mut MorkCore) -> MorkResult {
    // SAFETY: the caller guarantees the handle.
    unsafe {
        enter(core, |api| {
            api.shutdown();
            OWNS_CORE.set(false);
            LIVE.store(null_mut(), Release);
            MorkResult::Ok
        })
    }
}
