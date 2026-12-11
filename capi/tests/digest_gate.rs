//! The digest gate, in a process where nothing has agreed a digest yet: a binary of its own, as
//! `c_api.rs`'s tests agree theirs and an agreement holds for the rest of the process.

// The calls are the C API's, and C passes raw pointers.
#![allow(unsafe_code)]

use std::ffi::{CString, c_void};
use std::mem::MaybeUninit;
use std::path::Path;
use std::ptr::{null, null_mut};

use mork_capi::settings::{MORK_UI_SCRIPT_BYTES, MorkSettings, MorkUiSettings};
use mork_capi::state::{MORK_API_DIGEST, MorkConfig, MorkCore, MorkFootprint, MorkResult};
use mork_capi::{
    mork_core_check_digest, mork_core_footprint, mork_core_init, mork_core_load_settings, mork_core_load_ui,
    mork_position_moved, mork_position_to,
};
use mork_core::actors::position::MorkPosition;
use mork_core::content::{ClientContent, Local};

/// What every byte of an out-param holds before a call, to see whether the call wrote it.
const SENTINEL: u8 = 0x5e;

/// A value of `T` whose every byte is `SENTINEL`, for a call that must leave it as it was.
fn untouched<T>() -> MaybeUninit<T> {
    let mut value = MaybeUninit::<T>::uninit();
    // SAFETY: the pointer is the value's own, valid for writes of `size_of::<T>()` bytes.
    unsafe { value.as_mut_ptr().cast::<u8>().write_bytes(SENTINEL, size_of::<T>()) };
    value
}

/// Whether every byte of `value`, made by `untouched`, is still `SENTINEL`.
fn unwritten<T>(value: &MaybeUninit<T>) -> bool {
    // SAFETY: `untouched` wrote every byte, and a call that wrote any wrote a whole value.
    let bytes = unsafe { std::slice::from_raw_parts(value.as_ptr().cast::<u8>(), size_of::<T>()) };
    bytes.iter().all(|&byte| byte == SENTINEL)
}

/// A config the core runs: the test content's, so that the calls are refused for the gate alone.
fn config(content: &Path) -> MorkConfig {
    let client = ClientContent::load(content).expect("the test content loads");
    MorkConfig {
        net_threads: 1,
        worker_threads: 1,
        link_latency_ms: 0,
        link_loss_permille: 0,
        link_seed: 0,
        crash_log_path: null(),
        player_dir: null(),
        cache_dir: null(),
        remote_easing: client.world.remote_easing,
        pump: client.pump,
        profiling: client.profiling,
        content_cache_entries: client.content_cache_entries,
    }
}

/// Each call that takes or fills a struct the header lays out and takes no handle, with arguments
/// it accepts but for init's block, which is too small: its name, its result, and whether it left
/// its out-params as they were, a reason it was given written empty.
fn handle_less_calls(content: &CString, config: &MorkConfig) -> Vec<(&'static str, MorkResult, bool)> {
    let mut why = [b'?'.cast_signed(); 64];
    why[63] = 0;
    let why_len = why.len();
    let at = MorkPosition { chunk: [0, 0, 0], offset: [7.5, 0.0, 0.25] };
    let mut calls = Vec::new();

    let mut settings = untouched::<MorkSettings>();
    // SAFETY: a NUL-terminated folder, and out-params valid for writes of their sizes.
    let result = unsafe { mork_core_load_settings(content.as_ptr(), settings.as_mut_ptr(), why.as_mut_ptr(), why_len) };
    calls.push(("load_settings", result, unwritten(&settings) && why[0] == 0));

    let mut ui = untouched::<MorkUiSettings>();
    let mut script = untouched::<[u8; MORK_UI_SCRIPT_BYTES]>();
    // SAFETY: as above, and the script holds `MORK_UI_SCRIPT_BYTES`.
    let result = unsafe {
        mork_core_load_ui(
            content.as_ptr(),
            ui.as_mut_ptr(),
            script.as_mut_ptr().cast::<u8>(),
            MORK_UI_SCRIPT_BYTES,
            why.as_mut_ptr(),
            why_len,
        )
    };
    calls.push(("load_ui", result, unwritten(&ui) && unwritten(&script) && why[0] == 0));

    let mut footprint = untouched::<MorkFootprint>();
    // SAFETY: a valid config and out-param.
    let result = unsafe { mork_core_footprint(config, footprint.as_mut_ptr()) };
    calls.push(("footprint", result, unwritten(&footprint)));

    let mut block = [0u64; 8];
    let mut core = untouched::<*mut MorkCore>();
    // SAFETY: a live block of its size, a valid config, and a null `why` asks for no reason.
    let result = unsafe {
        mork_core_init(
            block.as_mut_ptr().cast::<c_void>(),
            size_of_val(&block),
            config,
            core.as_mut_ptr(),
            null_mut(),
            0,
        )
    };
    calls.push(("init", result, unwritten(&core)));

    let mut moved = untouched::<MorkPosition>();
    // SAFETY: a valid position and out-param.
    let result = unsafe { mork_position_moved(&raw const at, 1.0, 0.0, 0.0, moved.as_mut_ptr()) };
    calls.push(("position_moved", result, unwritten(&moved)));

    let mut metres = untouched::<[f32; 3]>();
    // SAFETY: valid positions, and three writable floats.
    let result = unsafe { mork_position_to(&raw const at, &raw const at, metres.as_mut_ptr().cast::<f32>()) };
    calls.push(("position_to", result, unwritten(&metres)));

    calls
}

/// Holds each call to being refused for the digest and writing nothing, `when`.
fn assert_refused(content: &CString, config: &MorkConfig, when: &str) {
    for (call, result, unwritten) in handle_less_calls(content, config) {
        assert_eq!(result, MorkResult::DigestMismatch, "{call}, {when}");
        assert!(unwritten, "{call} writes nothing but an empty reason, {when}");
    }
}

/// Holds each call to running, `when`: init to the block it was given, too small.
fn assert_running(content: &CString, config: &MorkConfig, when: &str) {
    for (call, result, _) in handle_less_calls(content, config) {
        let expected = if call == "init" { MorkResult::BadBlock } else { MorkResult::Ok };
        assert_eq!(result, expected, "{call}, {when}");
    }
}

#[test]
fn the_calls_without_a_handle_are_refused_until_the_digest_is_agreed() {
    let folder = mork_test_support::content::compiled("test");
    let content = CString::new(folder.to_str().expect("a UTF-8 path")).expect("no NUL in a path");
    let config = config(&folder);

    assert_refused(&content, &config, "before any check");
    assert_eq!(mork_core_check_digest(MORK_API_DIGEST.wrapping_add(1)), MorkResult::DigestMismatch);
    assert_refused(&content, &config, "after a check that disagreed");

    assert_eq!(mork_core_check_digest(MORK_API_DIGEST), MorkResult::Ok);
    assert_running(&content, &config, "once agreed");
    assert_eq!(mork_core_check_digest(!MORK_API_DIGEST), MorkResult::DigestMismatch, "a later mismatch is still told");
    assert_running(&content, &config, "after a later mismatch: an agreement is never taken back");
}
