//! Folders a test writes into: a player's key and pins, a server's key. Each is the test's own, so
//! tests that run at once never share one, and it is removed when the test is done with it.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::Relaxed;

pub struct Scratch(PathBuf);

impl Scratch {
    /// A new, empty folder under the system's temporary folder, named after `what` and the process.
    #[must_use]
    pub fn new(what: &str) -> Self {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let name = format!("mork-{what}-{}-{}", std::process::id(), MADE.fetch_add(1, Relaxed));
        let path = std::env::temp_dir().join(name);
        // Only a process of the same id, long gone, could have left it.
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
