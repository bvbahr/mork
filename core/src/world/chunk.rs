//! A chunk's blocks, and how a client's slot keeps them. The server and the workers handle a chunk
//! as one block id per voxel; a slot stores one byte per voxel when the announced block kinds fit
//! a byte and two otherwise, so the session block is as small as the content allows.

use super::block::MorkBlockId;
use super::coords::VOLUME;

pub type Blocks = [MorkBlockId; VOLUME];

/// A chunk of air, on the heap: a chunk is too large to pass around by value.
pub fn air() -> Box<Blocks> {
    vec![0; VOLUME].into_boxed_slice().try_into().expect("a Vec of VOLUME ids")
}

/// How many bytes a voxel takes in a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum VoxelWidth {
    One = 1,
    Two = 2,
}

impl VoxelWidth {
    /// The narrowest width that holds ids `0..kinds`, or `None` when `kinds` is zero or beyond
    /// what a `MorkBlockId` can name.
    pub fn for_kinds(kinds: u32) -> Option<Self> {
        match kinds {
            1..=0x100 => Some(Self::One),
            0x101..=0x1_0000 => Some(Self::Two),
            _ => None,
        }
    }

    pub const fn bytes(self) -> usize {
        self as usize
    }

    /// What one chunk takes in a slot.
    pub const fn chunk_bytes(self) -> usize {
        VOLUME * self.bytes()
    }

    /// Writes `blocks` into `out`, which holds `chunk_bytes()`. Ids must be below the kinds the
    /// width was chosen for, which the callers check where ids enter the core.
    pub fn store(self, blocks: &Blocks, out: &mut [u8]) {
        match self {
            Self::One => {
                for (byte, &id) in out.iter_mut().zip(blocks) {
                    *byte = u8::try_from(id).expect("an id below the announced kinds fits a byte");
                }
            }
            Self::Two => {
                for (pair, &id) in out.as_chunks_mut::<2>().0.iter_mut().zip(blocks) {
                    *pair = id.to_le_bytes();
                }
            }
        }
    }

    /// The block a slot's voxel holds.
    fn read(self, voxel: &[u8]) -> MorkBlockId {
        match self {
            Self::One => MorkBlockId::from(voxel[0]),
            Self::Two => MorkBlockId::from_le_bytes([voxel[0], voxel[1]]),
        }
    }

    /// The blocks a slot holds, in voxel order. `bytes` holds `chunk_bytes()`.
    pub fn blocks(self, bytes: &[u8]) -> impl Iterator<Item = MorkBlockId> + '_ {
        bytes.chunks_exact(self.bytes()).map(move |voxel| self.read(voxel))
    }

    /// The block of the voxel at `index` of a slot. `bytes` holds `chunk_bytes()`.
    pub fn block(self, bytes: &[u8], index: usize) -> MorkBlockId {
        self.read(&bytes[index * self.bytes()..])
    }

    /// Reads a slot's chunk into `out`.
    pub fn load(self, bytes: &[u8], out: &mut Blocks) {
        for (block, id) in out.iter_mut().zip(self.blocks(bytes)) {
            *block = id;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_width_follows_the_kinds() {
        assert_eq!(VoxelWidth::for_kinds(0), None);
        assert_eq!(VoxelWidth::for_kinds(256), Some(VoxelWidth::One));
        assert_eq!(VoxelWidth::for_kinds(257), Some(VoxelWidth::Two));
        assert_eq!(VoxelWidth::for_kinds(0x1_0000), Some(VoxelWidth::Two));
        assert_eq!(VoxelWidth::for_kinds(0x1_0001), None);
    }

    #[test]
    fn a_stored_chunk_reads_back_at_both_widths() {
        let mut blocks = air();
        for (i, block) in blocks.iter_mut().enumerate() {
            *block = (i % 200) as MorkBlockId;
        }
        for width in [VoxelWidth::One, VoxelWidth::Two] {
            let mut bytes = vec![0; width.chunk_bytes()];
            width.store(&blocks, &mut bytes);
            let mut back = air();
            width.load(&bytes, &mut back);
            assert_eq!(*back, *blocks);
            assert_eq!([0, 199, VOLUME - 1].map(|at| width.block(&bytes, at)), [0, 199, blocks[VOLUME - 1]]);
        }
    }
}
