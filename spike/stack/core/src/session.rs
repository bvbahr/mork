//! A session's state, living in the block the client sizes from the server's announced
//! capacities. Layout: the `Session` header at offset zero, then the chunk slots, then the
//! actor slots, each region aligned.

use std::mem::size_of;
use std::ptr::NonNull;

use crate::protocol::{MAX_ACTOR_SLOTS, MAX_CHUNK_SLOTS};
use crate::state::{BLOCK_ALIGNMENT, MorkFootprint, align_up};
use crate::worldgen::{self, Chunk};

/// Capacities a server announces; validated before anything is sized from them.
#[derive(Clone, Copy)]
pub struct Capacities {
    pub chunk_slots: u32,
    pub actor_slots: u32,
    pub seed: u64,
}

impl Capacities {
    pub fn are_acceptable(&self) -> bool {
        (1..=MAX_CHUNK_SLOTS).contains(&self.chunk_slots) && (1..=MAX_ACTOR_SLOTS).contains(&self.actor_slots)
    }
}

/// A placeholder actor record: plain data in a fixed table (D-JVZKFAZKHJMQBQBJ).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Actor {
    pub id: u32,
    pub position: [i32; 3],
    pub health: u32,
    pub reserved: [u32; 3],
}

#[repr(align(64))]
pub struct Session {
    seed: u64,
    chunks: NonNull<Chunk>,
    chunk_slots: usize,
    // The actor table follows the chunk slots in the block. It is capacity only for now:
    // nothing reads it until the sim exists.
}

const _: () = assert!(std::mem::align_of::<Session>() == BLOCK_ALIGNMENT);

struct Layout {
    chunks_offset: usize,
    total: usize,
}

fn layout(capacities: &Capacities) -> Layout {
    let chunks_offset = align_up(size_of::<Session>(), BLOCK_ALIGNMENT);
    let actors_offset = align_up(chunks_offset + capacities.chunk_slots as usize * size_of::<Chunk>(), BLOCK_ALIGNMENT);
    let total = actors_offset + capacities.actor_slots as usize * size_of::<Actor>();
    Layout { chunks_offset, total }
}

pub fn footprint(capacities: &Capacities) -> MorkFootprint {
    MorkFootprint { bytes: layout(capacities).total, alignment: BLOCK_ALIGNMENT }
}

impl Session {
    /// # Safety
    /// `block` must be valid for writes of `len` bytes and stay untouched by the caller
    /// until the session is dropped from the core.
    pub unsafe fn init(block: *mut u8, len: usize, capacities: &Capacities) -> Option<NonNull<Session>> {
        let layout = layout(capacities);
        if len < layout.total || !(block as usize).is_multiple_of(BLOCK_ALIGNMENT) {
            return None;
        }
        let session = NonNull::new(block)?.cast::<Session>();
        // SAFETY: the block is large enough and aligned, checked above.
        unsafe {
            block.write_bytes(0, layout.total);
            session.write(Session {
                seed: capacities.seed,
                chunks: NonNull::new_unchecked(block.add(layout.chunks_offset)).cast(),
                chunk_slots: capacities.chunk_slots as usize,
            });
        }
        Some(session)
    }

    /// Generates chunk `index` into its slot and compares the digest the server claims.
    pub fn digest_matches(&mut self, index: u32, claimed: u64) -> bool {
        let slot = index as usize % self.chunk_slots;
        // SAFETY: `slot < chunk_slots`, and init reserved that many slots in the block.
        let chunk = unsafe { &mut *self.chunks.as_ptr().add(slot) };
        worldgen::generate_walk_chunk(self.seed, index, chunk);
        worldgen::chunk_digest(chunk) == claimed
    }
}
