//! A locked world and its one reusable checkpoint. The store stays with the sim; only this
//! object goes to the writer. A failed open gives the caller no handle with which to publish.

use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use mork_core::content::SharedContent;
use mork_core::identity::MorkContentIdentity;
use mork_core::world::store::{ChunkStore, SavedChunk};

mod codec;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
pub struct Seeds {
    pub terrain: u64,
    pub secret: u64,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Cut {
    pub game_ms: u64,
    /// Unix seconds at clean stop, never added to game time.
    pub stopped_at: Option<u64>,
}

struct Image {
    structural: u64,
    seeds: Seeds,
    cut: Cut,
    chunks: Box<[SavedChunk]>,
    used: usize,
}

impl Image {
    fn new(structural: u64, seeds: Seeds, capacity: usize) -> Self {
        Self {
            structural,
            seeds,
            cut: Cut::default(),
            chunks: (0..capacity).map(|_| SavedChunk::empty()).collect(),
            used: 0,
        }
    }
}

struct WorldLock(File);

impl Drop for WorldLock {
    fn drop(&mut self) {
        // Close alone can leave a concurrent fork holding the lock until exec, even with
        // close-on-exec. Release explicitly so an immediate reopen need not race that child.
        let _ = self.0.unlock();
    }
}

pub struct WorldFile {
    _lock: WorldLock,
    #[cfg(unix)]
    directory: File,
    committed: PathBuf,
    draft: PathBuf,
    image: Image,
    #[cfg(test)]
    at: fn(&str),
}

impl WorldFile {
    /// Only absence calls `create`. The returned store and image must stay paired: unchanged
    /// slots are already present in both and will not be copied at the next cut.
    pub fn open(
        folder: &Path,
        shared: &SharedContent,
        capacity: u32,
        create: impl FnOnce() -> Seeds,
    ) -> io::Result<(Self, ChunkStore)> {
        Self::open_with(folder, shared, capacity, create, |path| File::open(path))
    }

    fn open_with(
        folder: &Path,
        shared: &SharedContent,
        capacity: u32,
        create: impl FnOnce() -> Seeds,
        reader: impl FnOnce(&Path) -> io::Result<File>,
    ) -> io::Result<(Self, ChunkStore)> {
        let lock =
            OpenOptions::new().read(true).write(true).create(true).truncate(false).open(folder.join("world.lock"))?;
        lock.try_lock().map_err(|error| {
            let error = io::Error::from(error);
            io::Error::new(
                error.kind(),
                format!("Cannot lock {}. Stop any other world owner first: {error}", folder.display()),
            )
        })?;
        let lock = WorldLock(lock);
        let committed = folder.join("world.save");
        let structural = MorkContentIdentity::of(shared).structural;
        let (image, store) = match fs::symlink_metadata(&committed) {
            Err(error) if error.kind() == ErrorKind::NotFound => {
                let seeds = create();
                let store = ChunkStore::new(seeds.terrain, shared.worldgen(), shared.table().kinds, capacity as usize);
                (Image::new(structural, seeds, capacity as usize), store)
            }
            Err(error) => return Err(error),
            Ok(metadata) => {
                if !metadata.is_file() {
                    return Err(io::Error::other(format!("{} is not a regular save file", committed.display())));
                }
                reader(&committed).and_then(|file| codec::read(file, shared, structural, capacity)).map_err(
                    |error| {
                        let error = if error.kind() == ErrorKind::UnexpectedEof {
                            io::Error::new(ErrorKind::InvalidData, "truncated world save")
                        } else {
                            error
                        };
                        io::Error::new(error.kind(), format!("Cannot load {}: {error}", committed.display()))
                    },
                )?
            }
        };
        let world = Self {
            _lock: lock,
            #[cfg(unix)]
            directory: File::open(folder)?,
            committed,
            draft: folder.join("world.tmp"),
            image,
            #[cfg(test)]
            at: |_| {},
        };
        Ok((world, store))
    }

    pub fn seeds(&self) -> Seeds {
        self.image.seeds
    }

    pub fn cut(&self) -> Cut {
        self.image.cut
    }

    /// Sim boundary only. No disk access, encoding or allocation.
    pub fn capture(&mut self, store: &mut ChunkStore, cut: Cut) {
        self.image.used = store.capture(&mut self.image.chunks);
        self.image.cut = cut;
    }

    /// Writer only. A directory sync failure is a failure even though the name has changed.
    pub fn publish(&mut self) -> io::Result<()> {
        // Never open a previous draft for writing: it might even name the same file as the save.
        match fs::remove_file(&self.draft) {
            Ok(()) => (),
            Err(error) if error.kind() == ErrorKind::NotFound => (),
            Err(error) => return Err(error),
        }
        let mut options = OpenOptions::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.write(true).create_new(true).open(&self.draft)?;
        codec::write(&mut file, &self.image, || {
            #[cfg(test)]
            (self.at)("partial");
        })?;
        file.sync_all()?;
        drop(file);
        fs::rename(&self.draft, &self.committed)?;
        #[cfg(test)]
        (self.at)("replaced");
        #[cfg(unix)]
        self.directory.sync_all()?;
        Ok(())
    }
}
