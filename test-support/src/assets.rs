//! Where the tests find the pinned skelly-assets: the suite unpacks them, with the release's manifest
//! beside them, under the checkout's `MORK_OUT` before any test runs (`scripts/test.sh`, `mork-assets
//! unpack`), and a test reads them from there.

use std::path::PathBuf;

/// The folder the pinned asset packs are unpacked into.
#[must_use]
pub fn unpacked() -> PathBuf {
    let out =
        std::env::var_os("MORK_OUT").expect("MORK_OUT names the checkout's build folder: run the tests under mise");
    let folder = PathBuf::from(out).join("assets");
    assert!(
        folder.join(".unpacked").exists(),
        "{} is not unpacked: run `mork-assets unpack` (mise run test does)",
        folder.display()
    );
    folder
}
