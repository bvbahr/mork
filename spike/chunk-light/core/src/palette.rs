//! A chunk's blocks: a palette of block ids and one byte per voxel indexing it, with the opacity
//! of each palette entry cached as a bit so the light flood reads one byte and one bit.

use crate::blocks::{AIR, BlockId, emission, is_opaque};
use crate::coords::VOLUME;

const PALETTE_MAX: usize = 256;

pub struct Blocks {
    palette: [BlockId; PALETTE_MAX],
    len: usize,
    opaque: [u64; PALETTE_MAX / 64],
    indices: Box<[u8; VOLUME]>,
}

impl Blocks {
    /// All air.
    pub fn new() -> Self {
        let mut blocks = Self {
            palette: [AIR; PALETTE_MAX],
            len: 0,
            opaque: [0; PALETTE_MAX / 64],
            indices: vec![0; VOLUME].into_boxed_slice().try_into().expect("VOLUME bytes"),
        };
        blocks.fill_uniform(AIR);
        blocks
    }

    /// Bytes this store holds per chunk, whatever its contents: the pool's slot size.
    pub const fn slot_bytes() -> usize {
        size_of::<Self>() + VOLUME
    }

    pub fn fill_uniform(&mut self, id: BlockId) {
        self.len = 0;
        self.opaque = [0; PALETTE_MAX / 64];
        self.push(id);
        self.indices.fill(0);
    }

    pub fn fill_from(&mut self, ids: &[BlockId; VOLUME]) {
        self.len = 0;
        self.opaque = [0; PALETTE_MAX / 64];
        let mut last = (ids[0], self.push(ids[0]));
        for (i, &id) in ids.iter().enumerate() {
            if id != last.0 {
                last = (id, self.find_or_push(id));
            }
            self.indices[i] = last.1;
        }
    }

    fn push(&mut self, id: BlockId) -> u8 {
        assert!(self.len < PALETTE_MAX, "chunk palette full");
        let entry = self.len;
        self.palette[entry] = id;
        if is_opaque(id) {
            self.opaque[entry / 64] |= 1 << (entry % 64);
        }
        self.len += 1;
        entry as u8
    }

    fn find_or_push(&mut self, id: BlockId) -> u8 {
        match self.palette[..self.len].iter().position(|&p| p == id) {
            Some(entry) => entry as u8,
            None => self.push(id),
        }
    }

    #[inline]
    pub fn get(&self, index: usize) -> BlockId {
        self.palette[self.indices[index] as usize]
    }

    #[inline]
    pub fn is_opaque(&self, index: usize) -> bool {
        let entry = self.indices[index] as usize;
        self.opaque[entry / 64] >> (entry % 64) & 1 != 0
    }

    pub fn set(&mut self, index: usize, id: BlockId) {
        self.indices[index] = self.find_or_push(id);
    }

    /// The one block of a chunk whose palette has a single entry. Edits can leave unused entries,
    /// so a uniform chunk is not always reported.
    pub fn uniform(&self) -> Option<BlockId> {
        (self.len == 1).then_some(self.palette[0])
    }

    pub fn palette_len(&self) -> usize {
        self.len
    }

    pub fn has_emitters(&self) -> bool {
        self.palette[..self.len].iter().any(|&id| emission(id) > 0)
    }

    /// Bytes the blocks would take bit-packed, with the palette: a proxy for a compact store.
    pub fn packed_bytes(&self) -> usize {
        let bits = usize::BITS - (self.len.max(1) - 1).leading_zeros();
        self.len * size_of::<BlockId>() + (VOLUME * bits as usize).div_ceil(8)
    }
}

impl Default for Blocks {
    fn default() -> Self {
        Self::new()
    }
}
