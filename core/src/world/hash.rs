//! The chunk hash, written out so no digest depends on std or the platform (D-276Z5EFVMZJ73CIW):
//! the server and every client must get the same value for the same blocks.

use super::block::MorkBlockId;

pub const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// One byte of FNV-1a folded into `hash`; every digest the two ends compare is built from it.
pub const fn fnv1a_step(hash: u64, byte: u8) -> u64 {
    (hash ^ byte as u64).wrapping_mul(PRIME)
}

/// FNV-1a over the blocks as little-endian `u16`s, whatever width a store keeps them in.
pub fn chunk_hash(blocks: impl IntoIterator<Item = MorkBlockId>) -> u64 {
    blocks.into_iter().flat_map(MorkBlockId::to_le_bytes).fold(OFFSET_BASIS, fnv1a_step)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_reference_vectors_of_fnv_1a() {
        // "a" is 0x61 0x00 as one little-endian u16; the vector below is FNV-1a of those two bytes.
        assert_eq!(chunk_hash([]), OFFSET_BASIS);
        assert_eq!(chunk_hash([0x0061]), (OFFSET_BASIS ^ 0x61).wrapping_mul(PRIME).wrapping_mul(PRIME));
        assert_eq!(chunk_hash([0x6f66, 0x626f, 0x7261]), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn a_different_block_is_a_different_hash() {
        assert_ne!(chunk_hash([1, 2, 3]), chunk_hash([1, 2, 4]));
        assert_ne!(chunk_hash([1, 2]), chunk_hash([2, 1]));
    }
}
