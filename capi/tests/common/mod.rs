//! What the C API's test binaries share: the test content and the config of a core on it.

use std::ffi::{CStr, CString};
use std::path::PathBuf;
use std::ptr::null;

use mork_capi::state::MorkConfig;
use mork_core::content::{ClientContent, Local, MorkRemoteEasing, MorkViewOffers};

/// The test content pack under the local files every set has (common.ts), which the core's
/// mechanisms are tested on.
pub fn content_folder() -> PathBuf {
    mork_test_support::content::compiled("test")
}

/// The player of the tests that join no server: a key in the target's temporary folder, made by
/// the first run and read by the next, which no pin is ever written beside.
pub fn idle_player() -> &'static CStr {
    static FOLDER: std::sync::LazyLock<CString> = std::sync::LazyLock::new(|| {
        CString::new(concat!(env!("CARGO_TARGET_TMPDIR"), "/c_api-idle-player")).expect("no NUL in a path")
    });
    &FOLDER
}

/// The content cache of the cores of the tests: a folder in the target's temporary folder, which
/// the tests' processes share, as the cache is made to be shared.
pub fn idle_cache() -> &'static CStr {
    static FOLDER: std::sync::LazyLock<CString> = std::sync::LazyLock::new(|| {
        CString::new(concat!(env!("CARGO_TARGET_TMPDIR"), "/c_api-cache")).expect("no NUL in a path")
    });
    &FOLDER
}

/// The pixels the tests' cores are started to check: a few, as the check's arguments are what they test.
pub const CHECK_PIXELS: u32 = 4;

/// The config of a core on the test content, as the idle player with the shared cache, started to
/// check `CHECK_PIXELS` by a light curve.
pub fn config() -> MorkConfig {
    let client = ClientContent::load(&content_folder()).expect("the test content loads");
    MorkConfig {
        net_threads: 1,
        worker_threads: 1,
        link_latency_ms: 0,
        link_loss_permille: 0,
        link_seed: 0,
        crash_log_path: null(),
        player_dir: idle_player().as_ptr(),
        cache_dir: idle_cache().as_ptr(),
        remote_easing: MorkRemoteEasing { blend_per_s: 12, turn_left_percent: 5, step_ms: 200, snap_m: 3 },
        input_lead_margin_ticks: client.input_lead_margin_ticks,
        pump: client.pump,
        profiling: client.profiling,
        content_cache_entries: client.content_cache_entries,
        view_offers: MorkViewOffers::of(&client.world.view_distance),
        check_pixels: CHECK_PIXELS,
        check_light_exponent: 1.5,
        trust_key: null(),
        shade_in_step: 1,
    }
}
