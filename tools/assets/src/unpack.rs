//! The packs unpacked into a folder the client loads from: the core reads plain files, so the
//! archives the pin verifies are opened once here, not by every client start.

use std::path::Path;
use std::process::Command;

use crate::cache::{Cache, CacheError};
use crate::pin::Pin;

/// Names what a folder was unpacked from, so a folder from another pin is never taken for this one.
const STAMP: &str = ".unpacked";

fn io(path: &Path, error: &std::io::Error) -> CacheError {
    CacheError::Io(format!("{}: {error}", path.display()))
}

/// What the stamp of a folder unpacked from `pin` says: every pack's digest.
fn stamp_of(pin: &Pin) -> String {
    pin.packs.iter().fold(String::new(), |stamp, (name, file)| stamp + name + " " + &file.sha256 + "\n")
}

/// Unpacks every pack of `pin`, which must already be in `cache`, into `dir`; false when `dir`
/// already holds them. The folder is made beside `dir` and renamed into place, so a reader never
/// sees half of it.
pub fn unpack(cache: &Cache, pin: &Pin, dir: &Path) -> Result<bool, CacheError> {
    let stamp = stamp_of(pin);
    if std::fs::read_to_string(dir.join(STAMP)).is_ok_and(|held| held == stamp) {
        return Ok(false);
    }
    let partial = dir.with_extension("partial");
    let _ = std::fs::remove_dir_all(&partial);
    std::fs::create_dir_all(&partial).map_err(|error| io(&partial, &error))?;
    for file in pin.packs.values() {
        let archive = cache.path_of(file);
        let status = Command::new("tar")
            .arg("-xzf")
            .arg(&archive)
            .arg("-C")
            .arg(&partial)
            .status()
            .map_err(|error| CacheError::Tool(format!("tar: {error}")))?;
        if !status.success() {
            return Err(CacheError::Tool(format!("tar could not unpack {}: {status}", archive.display())));
        }
    }
    std::fs::write(partial.join(STAMP), stamp).map_err(|error| io(&partial, &error))?;
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|error| io(dir, &error))?;
    }
    std::fs::rename(&partial, dir).map_err(|error| io(dir, &error))?;
    Ok(true)
}
