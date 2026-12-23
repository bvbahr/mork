//! A file written whole and put in place in one step: how the player's keys and pins (`net::trust`) are
//! written. A writer that may not use the heap has `publication::WholeFile`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use ring::rand::{SecureRandom, SystemRandom};

/// The folder a file written here is in.
pub(crate) fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    }
}

/// A file written whole and only its owner may read, where the filesystem keeps Unix modes, beside
/// the path it is for. `place` puts it at that path in one step, in place of any file there, so
/// that a crash, or another process reading, finds the old file or the new one whole; dropped
/// unplaced, it is removed. Each draft has a name no other takes, and is made new, so that nothing
/// already at that name, a link among them, is written through. Placing renames, which every
/// filesystem can, unlike a hard link.
pub(crate) struct Draft<'a> {
    file: Option<File>,
    written: PathBuf,
    path: &'a Path,
    placed: bool,
}

impl<'a> Draft<'a> {
    pub(crate) fn write(path: &'a Path, bytes: &[u8]) -> io::Result<Self> {
        let mut nonce = [0; 8];
        SystemRandom::new().fill(&mut nonce).map_err(|_| io::Error::other("the system gave no random bytes"))?;
        let mut written = path.as_os_str().to_owned();
        written.push(format!(".{:016x}.new", u64::from_ne_bytes(nonce)));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let written = PathBuf::from(written);
        let file = options.open(&written)?;
        let draft = Self { file: Some(file), written, path, placed: false };
        let mut file = draft.file();
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(draft)
    }

    pub(crate) fn file(&self) -> &File {
        self.file.as_ref().expect("a draft holds its file until it is placed")
    }

    pub(crate) fn place(mut self) -> io::Result<()> {
        drop(self.file.take());
        fs::rename(&self.written, self.path)?;
        self.placed = true;
        // Windows has no handle to sync a folder by; NTFS journals the new name.
        #[cfg(unix)]
        File::open(folder_of(self.path))?.sync_all()?;
        Ok(())
    }
}

impl Drop for Draft<'_> {
    fn drop(&mut self) {
        if !self.placed {
            drop(self.file.take());
            // Nothing is left to read it from; a file that cannot be removed is only clutter.
            let _ = fs::remove_file(&self.written);
        }
    }
}

#[cfg(test)]
mod tests {
    use mork_test_support::Scratch;

    use super::*;

    #[test]
    fn a_draft_dropped_unplaced_leaves_nothing() {
        let scratch = Scratch::new("draft");
        fs::create_dir_all(scratch.path()).expect("the folder is made");
        let path = scratch.path().join("file");
        drop(Draft::write(&path, b"half").expect("written"));
        assert_eq!(fs::read_dir(scratch.path()).expect("the folder reads").count(), 0);
    }
}
