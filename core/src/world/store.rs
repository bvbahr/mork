//! The authority's chunk store (D-XKHGXTMKAA3T5NQO). Chunks nobody edited are not stored: they are
//! the terrain seed. A chunk once edited is stored whole, with a version that rises on every edit
//! and the hash of its blocks, from a pool sized at start (D-PSG42SGCEEZ762OS).

use std::cell::RefCell;
use std::collections::HashMap;

use super::block::{BlockId, KINDS};
use super::chunk::{Blocks, air};
use super::codec;
use super::coords::{ChunkPos, VOLUME, VoxelPos};
use super::hash::chunk_hash;
use super::worldgen::Generator;

const _: () = assert!(VOLUME <= 1 << 16, "an edit names its voxel in sixteen bits");

/// What a chunk is at a moment: how many times it has been edited, and the hash of its blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkState {
    pub version: u32,
    pub hash: u64,
}

/// One edit, as the fast path tells clients about it: the version it moves the chunk to, and the
/// hash the chunk has then, so a client that applied it can tell whether it got the same chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditEvent {
    pub pos: ChunkPos,
    pub version: u32,
    pub index: u16,
    pub block: BlockId,
    pub hash: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    OutOfWorld,
    UnknownBlock,
    /// Every pooled chunk is an edited one already; the edit is refused, never the pool grown.
    StoreFull,
}

thread_local! {
    /// One generator per thread that generates, so the lattices are not rebuilt for every chunk.
    static GENERATOR: RefCell<Generator> = RefCell::new(Generator::new());
}

/// Chunk `pos` of the terrain seed's world, as generated. Safe from any thread.
pub fn generated_chunk(terrain_seed: u64, pos: ChunkPos) -> Box<Blocks> {
    let mut blocks = air();
    GENERATOR.with_borrow_mut(|generator| generator.generate_chunk(terrain_seed, pos, &mut blocks));
    blocks
}

struct Edited {
    version: u32,
    hash: u64,
    blocks: Box<Blocks>,
}

pub struct ChunkStore {
    terrain_seed: u64,
    edited: HashMap<ChunkPos, Edited>,
    /// Chunk-sized buffers not yet holding an edited chunk.
    pool: Vec<Box<Blocks>>,
}

impl ChunkStore {
    /// A store with room for `capacity` edited chunks, all allocated now.
    pub fn new(terrain_seed: u64, capacity: usize) -> Self {
        Self { terrain_seed, edited: HashMap::with_capacity(capacity), pool: (0..capacity).map(|_| air()).collect() }
    }

    pub fn terrain_seed(&self) -> u64 {
        self.terrain_seed
    }

    pub fn edited_chunks(&self) -> usize {
        self.edited.len()
    }

    /// The state of `pos` when it has been edited; `None` when it is the terrain seed's own.
    pub fn edited_state(&self, pos: ChunkPos) -> Option<ChunkState> {
        self.edited.get(&pos).map(|chunk| ChunkState { version: chunk.version, hash: chunk.hash })
    }

    /// The state of `pos` whether edited or not: an unedited chunk is version zero and costs a generation.
    pub fn state(&self, pos: ChunkPos) -> ChunkState {
        self.edited_state(pos).unwrap_or_else(|| ChunkState {
            version: 0,
            hash: chunk_hash(generated_chunk(self.terrain_seed, pos).iter().copied()),
        })
    }

    /// Appends the edited chunk `pos` as a message carries it, and says which state that is.
    pub fn encode_edited(&self, pos: ChunkPos, out: &mut Vec<u8>) -> Option<ChunkState> {
        let chunk = self.edited.get(&pos)?;
        codec::encode(&chunk.blocks, out);
        Some(ChunkState { version: chunk.version, hash: chunk.hash })
    }

    /// Sets the voxel. `Ok(None)` when it already holds `block`: nothing changed, so no version
    /// was spent and nobody needs telling.
    pub fn edit(&mut self, at: VoxelPos, block: BlockId) -> Result<Option<EditEvent>, EditError> {
        let pos = at.chunk();
        if !pos.in_world() {
            return Err(EditError::OutOfWorld);
        }
        if u32::from(block) >= KINDS {
            return Err(EditError::UnknownBlock);
        }
        let index = at.index();
        // A chunk joins the edited ones only when an edit changes it, so a no-op takes no buffer.
        if !self.edited.contains_key(&pos) {
            let generated = generated_chunk(self.terrain_seed, pos);
            if generated[index] == block {
                return Ok(None);
            }
            let mut buffer = self.pool.pop().ok_or(EditError::StoreFull)?;
            *buffer = *generated;
            let hash = chunk_hash(buffer.iter().copied());
            self.edited.insert(pos, Edited { version: 0, hash, blocks: buffer });
        }
        let chunk = self.edited.get_mut(&pos).expect("inserted above or before");
        if chunk.blocks[index] == block {
            return Ok(None);
        }
        chunk.blocks[index] = block;
        chunk.version += 1;
        chunk.hash = chunk_hash(chunk.blocks.iter().copied());
        let index = u16::try_from(index).expect("a chunk has fewer than 65536 voxels");
        Ok(Some(EditEvent { pos, version: chunk.version, index, block, hash: chunk.hash }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::block::{AIR, STONE};

    const SEED: u64 = 9;

    #[test]
    fn untouched_chunks_are_not_stored_and_are_version_zero() {
        let store = ChunkStore::new(SEED, 2);
        let pos = ChunkPos::new(1, 0, 1);
        assert_eq!(store.edited_state(pos), None);
        assert_eq!(store.state(pos).version, 0);
        assert_eq!(store.edited_chunks(), 0);
    }

    #[test]
    fn an_edit_versions_the_chunk_and_changes_its_hash() {
        let mut store = ChunkStore::new(SEED, 2);
        let at = VoxelPos::new(3, 4, 5);
        let before = store.state(at.chunk());
        let there = generated_chunk(SEED, at.chunk())[at.index()];
        let event = store.edit(at, if there == STONE { AIR } else { STONE }).expect("in the world").expect("a change");
        assert_eq!((event.pos, event.version), (at.chunk(), 1));
        assert_ne!(event.hash, before.hash);
        assert_eq!(store.edited_state(at.chunk()), Some(ChunkState { version: 1, hash: event.hash }));
    }

    #[test]
    fn setting_what_is_already_there_spends_no_version_and_no_buffer() {
        let mut store = ChunkStore::new(SEED, 1);
        let at = VoxelPos::new(0, 0, 0);
        let there = generated_chunk(SEED, at.chunk())[at.index()];
        assert_eq!(store.edit(at, there), Ok(None));
        assert_eq!(store.edited_state(at.chunk()), None);
        assert_eq!(store.edited_chunks(), 0);
        // The pool's only buffer is still there for an edit that does change something.
        let other = if there == STONE { AIR } else { STONE };
        assert!(store.edit(at, other).expect("room for it").is_some());
        assert_eq!(store.edit(at, other), Ok(None));
    }

    #[test]
    fn an_edited_chunk_encodes_to_the_state_it_reports() {
        let mut store = ChunkStore::new(SEED, 2);
        let at = VoxelPos::new(-1, -1, -1);
        let there = generated_chunk(SEED, at.chunk())[at.index()];
        let block = if there == STONE { AIR } else { STONE };
        let event = store.edit(at, block).expect("in the world").expect("a change");
        let mut bytes = Vec::new();
        let state = store.encode_edited(at.chunk(), &mut bytes).expect("edited");
        assert_eq!(state, ChunkState { version: event.version, hash: event.hash });
        let mut decoded = air();
        codec::decode(&bytes, KINDS, &mut decoded).expect("decodes");
        assert_eq!(chunk_hash(decoded.iter().copied()), state.hash);
        assert_eq!(decoded[at.index()], block);
    }

    #[test]
    fn edits_outside_the_world_or_the_palette_or_the_pool_are_refused() {
        let mut store = ChunkStore::new(SEED, 1);
        assert_eq!(store.edit(VoxelPos::new(0, super::super::coords::MAX_Y, 0), STONE), Err(EditError::OutOfWorld));
        assert_eq!(
            store.edit(VoxelPos::new(0, 0, 0), BlockId::try_from(KINDS).expect("small")),
            Err(EditError::UnknownBlock)
        );
        let at = |x| VoxelPos::new(x * 16, 0, 0);
        let changing = |at: VoxelPos| {
            let there = generated_chunk(SEED, at.chunk())[at.index()];
            if there == STONE { AIR } else { STONE }
        };
        assert!(store.edit(at(0), changing(at(0))).is_ok());
        assert_eq!(store.edit(at(1), changing(at(1))), Err(EditError::StoreFull));
    }
}
