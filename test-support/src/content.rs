//! Where the tests find compiled content: generated JSON is never in the repository
//! (D-4YGMDV6C6WHJW46H), so the suite compiles every set under the checkout's `MORK_OUT` first
//! (`scripts/content.sh`), and a test reads the set it is about from there.

use std::path::PathBuf;

/// The compiled folder of the set `content/sets/<set>.content.ts`.
#[must_use]
pub fn compiled(set: &str) -> PathBuf {
    let out =
        std::env::var_os("MORK_OUT").expect("MORK_OUT names the checkout's build folder: run the tests under mise");
    let folder = PathBuf::from(out).join("content").join(set);
    assert!(folder.is_dir(), "{} is not compiled: scripts/content.sh compiles it", folder.display());
    folder
}
