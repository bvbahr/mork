//! Folders a test writes into: a player's key and pins, a server's key. Each is the test's own, so
//! tests that run at once never share one, and it is removed when the test is done with it, a test
//! that panics included. The harness, which takes no dependency on the workspace
//! (tools/harness/Cargo.toml), compiles this file into its tests by path, so it uses std alone.

use std::fs::DirBuilder;
use std::hash::{BuildHasher, RandomState};
use std::io::ErrorKind;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::Relaxed;

pub struct Scratch(PathBuf);

impl Scratch {
    /// A new, empty folder under the system's temporary folder, named after `what`, which only its
    /// owner may enter. The temporary folder is shared with every user of the machine: a name
    /// another could guess lets them place a folder or a link there first, so the name is
    /// unpredictable, and a folder that is there already is never taken over but passed by.
    #[must_use]
    pub fn new(what: &str) -> Self {
        let root = std::env::temp_dir();
        loop {
            let path = root.join(format!("mork-{what}-{:016x}", unpredictable()));
            match private_folder().create(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => panic!("no scratch folder can be made in {}: {error}", root.display()),
            }
        }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }
}

/// The folder is used as its path, so that the guard stays where its test holds it. A folder made
/// and used in one expression is removed at that expression's end: bind it first.
impl Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A number no other process can foresee: std's hasher is keyed from the system's randomness.
fn unpredictable() -> u64 {
    static MADE: AtomicU64 = AtomicU64::new(0);
    RandomState::new().hash_one(MADE.fetch_add(1, Relaxed))
}

#[cfg(unix)]
fn private_folder() -> DirBuilder {
    use std::os::unix::fs::DirBuilderExt;
    let mut builder = DirBuilder::new();
    builder.mode(0o700);
    builder
}

/// Elsewhere a new folder takes its parent's access, which is the user's own.
#[cfg(not(unix))]
fn private_folder() -> DirBuilder {
    DirBuilder::new()
}
