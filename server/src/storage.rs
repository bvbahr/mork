//! A locked world and its one reusable checkpoint. The store stays with the sim; only this
//! object goes to the writer. A failed open gives the caller no handle with which to publish.

use mork_core::publication::Publication;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind};
use std::num::NonZeroU32;
use std::path::Path;

use crate::characters::SavedCharacters;
use crate::sim::herds::{Herd, HerdId};
use mork_core::content::{ServerConfig, SharedContent};
use mork_core::identity::MorkContentIdentity;
use mork_core::movement::ActorState;
use mork_core::world::plants::{PlantRemovalStore, SavedPlantRemoval};
use mork_core::world::store::{Captured, ChunkStore, SavedChunk};

mod codec;
#[cfg(test)]
pub(crate) mod tests;
pub(crate) mod writer;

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

/// Herd table and member limits a save image is sized and validated against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HerdRoom {
    pub(crate) herds: usize,
    pub(crate) members: u32,
    pub(crate) per_herd: u32,
}

impl HerdRoom {
    pub(crate) const NONE: Self = Self { herds: 0, members: 0, per_herd: 0 };

    pub(crate) fn of(content: &ServerConfig, has_herds: bool) -> Self {
        if !has_herds {
            return Self::NONE;
        }
        let limits = content.world.herds.expect("the load requires world.herds where a kind has herd");
        Self { herds: limits.max_herds as usize, members: limits.max_members, per_herd: limits.max_per_herd }
    }
}

/// Plant removal capacities (`DigReserve` + `FellingPool`) a save image is sized and validated
/// against. Both are zero on non-faceted worlds, allocating zero bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PlantRoom {
    pub(crate) dig: usize,
    pub(crate) fell: usize,
}

impl PlantRoom {
    pub(crate) const NONE: Self = Self { dig: 0, fell: 0 };

    pub(crate) fn of(content: &ServerConfig, has_plants: bool) -> Self {
        if !has_plants {
            return Self::NONE;
        }
        Self { dig: content.world.max_edited_chunks as usize, fell: content.world.max_felled_columns as usize }
    }

    pub(crate) const fn total(self) -> usize {
        self.dig + self.fell
    }

    pub(crate) const fn bytes(self) -> usize {
        self.total() * size_of::<SavedPlantRemoval>()
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Room {
    chunks: u32,
    characters: usize,
    slots: usize,
    mobs: usize,
    herds: HerdRoom,
    plants: PlantRoom,
    tick_hz: u32,
}

impl Room {
    pub(crate) fn new(content: &ServerConfig, slots: usize, has_herds: bool, has_plants: bool) -> Self {
        Self {
            chunks: content.world.max_edited_chunks,
            characters: content.capacity.characters as usize,
            slots,
            mobs: content.capacity.mob_room(),
            herds: HerdRoom::of(content, has_herds),
            plants: PlantRoom::of(content, has_plants),
            tick_hz: content.tick_hz,
        }
    }

    pub(crate) fn bytes(self) -> usize {
        self.chunks as usize * SavedChunk::BYTES
            + SavedCharacters::bytes(self.characters, self.slots)
            + self.mobs * size_of::<SavedMob>()
            + self.herds.herds * size_of::<Herd>()
            + self.plants.bytes()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SavedMob {
    pub(crate) kind: u8,
    pub(crate) state: ActorState,
    pub(crate) herd: Option<HerdId>,
}

/// The herd table as kept in the reusable checkpoint image: preallocated rows, the next
/// never-reused herd id, and the last herd served by the unfolding round-robin.
pub(crate) struct SavedHerds {
    pub(crate) rows: Vec<Herd>,
    pub(crate) next_id: NonZeroU32,
    pub(crate) last_served: Option<HerdId>,
}

impl SavedHerds {
    pub(crate) fn new(max_herds: usize) -> Self {
        Self { rows: Vec::with_capacity(max_herds), next_id: NonZeroU32::MIN, last_served: None }
    }
}

pub(crate) struct Image {
    pub(crate) characters: SavedCharacters,
    pub(crate) mobs: Vec<SavedMob>,
    pub(crate) herds: SavedHerds,
    pub(crate) plant_removals: Box<[SavedPlantRemoval]>,
    pub(crate) plant_removals_used: usize,
    tick_hz: u32,
    structural: u64,
    seeds: Seeds,
    cut: Cut,
    chunks: Box<[SavedChunk]>,
    used: usize,
}

impl Image {
    pub(crate) fn edited(&self) -> &[SavedChunk] {
        &self.chunks[..self.used]
    }

    pub(crate) fn removed_plants(&self) -> &[SavedPlantRemoval] {
        &self.plant_removals[..self.plant_removals_used]
    }

    fn new(structural: u64, seeds: Seeds, room: Room) -> Self {
        let plant_removals = if room.plants.total() == 0 {
            Box::from([])
        } else {
            vec![SavedPlantRemoval::EMPTY; room.plants.total()].into_boxed_slice()
        };
        Self {
            characters: SavedCharacters::new(room.characters, room.slots),
            mobs: Vec::with_capacity(room.mobs),
            herds: SavedHerds::new(room.herds.herds),
            plant_removals,
            plant_removals_used: 0,
            tick_hz: room.tick_hz,
            structural,
            seeds,
            cut: Cut::default(),
            chunks: (0..room.chunks).map(|_| SavedChunk::empty()).collect(),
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
    committed: Box<Path>,
    publication: Publication,
    pub(crate) image: Image,
    pub(crate) created: bool,
    #[cfg(test)]
    pub(crate) at: fn(&str) -> io::Result<()>,
}

/// The committed save's name in the data folder.
pub(crate) const COMMITTED: &str = "world.save";
/// The draft a publication writes beside it before it replaces the committed save.
pub(crate) const DRAFT: &str = "world.tmp";

impl WorldFile {
    /// Whether `folder` holds a committed save, judged as `open` does and without locking or
    /// creating anything: a dangling link is something there, for `open` to refuse.
    pub(crate) fn exists(folder: &Path) -> io::Result<bool> {
        match fs::symlink_metadata(folder.join(COMMITTED)) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Only absence calls `create`. The returned stores and image must stay paired: unchanged
    /// slots are already present in both and will not be copied at the next cut.
    pub fn open(
        folder: &Path,
        shared: &SharedContent,
        room: Room,
        create: impl FnOnce() -> Seeds,
    ) -> io::Result<(Self, ChunkStore, PlantRemovalStore)> {
        Self::open_with(folder, shared, room, create, |path| File::open(path))
    }

    fn open_with(
        folder: &Path,
        shared: &SharedContent,
        room: Room,
        create: impl FnOnce() -> Seeds,
        reader: impl FnOnce(&Path) -> io::Result<File>,
    ) -> io::Result<(Self, ChunkStore, PlantRemovalStore)> {
        // Resolve once, including the verbatim prefix for long Windows paths.
        let folder = fs::canonicalize(folder)?;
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
        let committed = folder.join(COMMITTED);
        let structural = MorkContentIdentity::of(shared).structural;
        let created;
        let (image, store, plants) = match fs::symlink_metadata(&committed) {
            Err(error) if error.kind() == ErrorKind::NotFound => {
                created = true;
                let seeds = create();
                let store =
                    ChunkStore::new(seeds.terrain, shared.worldgen(), shared.table().kinds, room.chunks as usize);
                let plants = PlantRemovalStore::new(room.plants.dig, room.plants.fell);
                (Image::new(structural, seeds, room), store, plants)
            }
            Err(error) => return Err(error),
            Ok(metadata) => {
                created = false;
                if !metadata.is_file() {
                    return Err(io::Error::other(format!("{} is not a regular save file", committed.display())));
                }
                reader(&committed).and_then(|file| codec::read(file, shared, structural, room)).map_err(|error| {
                    let error = if error.kind() == ErrorKind::UnexpectedEof {
                        io::Error::new(ErrorKind::InvalidData, "truncated world save")
                    } else {
                        error
                    };
                    io::Error::new(error.kind(), format!("Cannot load {}: {error}", committed.display()))
                })?
            }
        };
        let world = Self {
            _lock: lock,
            created,
            #[cfg(unix)]
            directory: File::open(&folder)?,
            publication: Publication::new(&folder.join(DRAFT), &committed)?,
            committed: committed.into_boxed_path(),
            image,
            #[cfg(test)]
            at: |_| Ok(()),
        };
        Ok((world, store, plants))
    }

    pub(crate) fn take_log_path(&mut self) -> Box<Path> {
        std::mem::replace(&mut self.committed, Box::from(Path::new("")))
    }

    pub(crate) fn path_bytes(&self) -> usize {
        self.committed.as_os_str().len() + self.publication.bytes()
    }

    pub fn seeds(&self) -> Seeds {
        self.image.seeds
    }

    pub fn cut(&self) -> Cut {
        self.image.cut
    }

    /// Sim boundary only. No disk access, encoding or allocation. Says how many chunk slots it
    /// copied: those edited since the cut before.
    pub fn capture(&mut self, store: &mut ChunkStore, plants: &mut PlantRemovalStore, cut: Cut) -> Captured {
        let captured = store.capture(&mut self.image.chunks);
        self.image.used = captured.used;
        let captured_plants = plants.capture(&mut self.image.plant_removals);
        self.image.plant_removals_used = captured_plants.used;
        self.image.cut = cut;
        captured
    }

    /// Writer only. A directory sync failure is a failure even though the name has changed.
    pub fn publish(&mut self) -> io::Result<u64> {
        let mut file = self.publication.create_draft()?;
        let bytes = codec::write(&mut file, &self.image, || {
            #[cfg(test)]
            (self.at)("partial")?;
            Ok(())
        })?;
        file.sync_all()?;
        drop(file);
        self.publication.replace()?;
        #[cfg(test)]
        (self.at)("replaced")?;
        #[cfg(unix)]
        self.directory.sync_all()?;
        Ok(bytes)
    }

    /// Read the committed save without taking the world lock, for verifying disk state mid-run.
    #[cfg(test)]
    pub(crate) fn inspect(
        folder: &Path,
        shared: &SharedContent,
        room: Room,
    ) -> io::Result<(Image, ChunkStore, PlantRemovalStore)> {
        let structural = MorkContentIdentity::of(shared).structural;
        codec::read(File::open(folder.join(COMMITTED))?, shared, structural, room)
    }
}
