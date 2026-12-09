//! A folder is made whole beside its place and renamed into it, so a reader never sees half of one. Its
//! maker holds an exclusive lock beside it, so two makers never make the same one at once: the build
//! tools' one way of putting a folder in place (mork-content's sets, mork-assets' unpacked asset packs).
//! The lock and the half-made folder are named by the place's whole name with `.lock` and `.partial`
//! added: `art.v2` gives `art.v2.lock` and `art.v2.partial`, never `art.lock`.

use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

/// The error of `path` with its path in its words, as the tools report it.
fn at(path: &Path, error: &io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}

/// `place` with `.<extension>` added to its whole name. A place with no name of its own (`.`, `..`, `/`)
/// has nothing beside it to name, and is refused.
fn beside(place: &Path, extension: &str) -> io::Result<PathBuf> {
    if place.file_name().is_none() {
        let why = format!("{} names no folder a lock or a half-made folder can sit beside", place.display());
        return Err(io::Error::new(io::ErrorKind::InvalidInput, why));
    }
    Ok(place.with_added_extension(extension))
}

/// Waits for and takes an exclusive lock on `<place>.lock`, making the folder it is in, and holds it
/// until the file answered is dropped. The file stays after a crash, harmlessly: the kernel lets go of
/// the lock when the process ends, however it ends.
pub fn lock(place: &Path) -> io::Result<File> {
    let path = beside(place, "lock")?;
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|error| at(parent, &error))?;
    }
    let file =
        OpenOptions::new().write(true).create(true).truncate(false).open(&path).map_err(|error| at(&path, &error))?;
    file.lock().map_err(|error| at(&path, &error))?;
    Ok(file)
}

/// A folder being made beside its place, `<place>.partial`, empty when made: what a maker that stopped
/// left there is removed first. Dropped unplaced, it is removed, so a maker that fails leaves nothing
/// half-made. Its maker holds the place's lock, or one over every folder it places.
pub struct Partial {
    path: PathBuf,
    place: PathBuf,
    placed: bool,
}

impl Partial {
    /// Makes `<place>.partial` empty, removing what is there.
    pub fn new(place: &Path) -> io::Result<Self> {
        let path = beside(place, "partial")?;
        match std::fs::remove_dir_all(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(at(&path, &error)),
            _ => {}
        }
        std::fs::create_dir_all(&path).map_err(|error| at(&path, &error))?;
        Ok(Self { path, place: place.to_path_buf(), placed: false })
    }

    /// The folder being made.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Puts the folder in its place: whatever is there is removed, then the folder is renamed in, so a
    /// reader in between finds no folder, never half of one.
    pub fn place(mut self) -> io::Result<()> {
        let place = &self.place;
        match std::fs::remove_dir_all(place) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(at(place, &error)),
            _ => {}
        }
        std::fs::rename(&self.path, place).map_err(|error| at(place, &error))?;
        self.placed = true;
        Ok(())
    }
}

impl Drop for Partial {
    fn drop(&mut self) {
        if !self.placed {
            // Nothing is left to read it; a folder that cannot be removed is removed by the next maker.
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}
