//! Where the tests find compiled content: generated JSON is never in the repository
//! (D-AMIDXHPWYNKEHYTE), so the suite compiles every set under the checkout's `MORK_OUT` first
//! (`scripts/content.sh`), and a test reads the set it is about from there.

use std::path::PathBuf;

/// The measured view the run selected (`MORK_MEASURED_VIEW`, which the suite sets), none for the shipped tree.
#[must_use]
pub fn measured_view() -> Option<String> {
    std::env::var("MORK_MEASURED_VIEW").ok().filter(|view| !view.is_empty())
}

/// The folder of the compiled sets: the shipped tree's, or the selected measured view's, as
/// `scripts/env.sh`'s `content_root` has it.
#[must_use]
pub fn root() -> PathBuf {
    let out =
        std::env::var_os("MORK_OUT").expect("MORK_OUT names the checkout's build folder: run the tests under mise");
    let tree = match measured_view() {
        Some(view) => format!("content-{view}"),
        None => "content".to_owned(),
    };
    PathBuf::from(out).join(tree)
}

/// The compiled folder of the set `content/sets/<set>.content.ts`.
#[must_use]
pub fn compiled(set: &str) -> PathBuf {
    let folder = root().join(set);
    assert!(folder.is_dir(), "{} is not compiled: scripts/content.sh compiles it", folder.display());
    folder
}
