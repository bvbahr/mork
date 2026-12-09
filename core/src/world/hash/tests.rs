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
