//! Where the tests find the pinned skelly-assets: the suite unpacks them, with the release's manifest
//! beside them, under the checkout's `MORK_OUT` before any test runs (`scripts/test.sh`,
//! `assets_unpack` in `scripts/env.sh`), and a test reads them from there.

use std::path::PathBuf;

/// The folder the pinned asset packs are unpacked into, which must hold the stamp `stamp_file` names: the core's
/// `actors::stamp::STAMP_FILE`, passed in, as this crate is below the core and cannot name it.
#[must_use]
pub fn unpacked(stamp_file: &str) -> PathBuf {
    let out =
        std::env::var_os("MORK_OUT").expect("MORK_OUT names the checkout's build folder: run the tests under mise");
    let folder = PathBuf::from(out).join("assets");
    assert!(folder.join(stamp_file).exists(), "{} is not unpacked: mise run assets unpacks it", folder.display());
    folder
}
