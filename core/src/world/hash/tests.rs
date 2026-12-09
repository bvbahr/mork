use super::*;

#[test]
fn matches_the_reference_vectors_of_fnv_1a() {
    let fnv1a = |bytes: &[u8]| bytes.iter().fold(OFFSET_BASIS, |hash, byte| fnv1a_step(hash, *byte));
    assert_eq!(fnv1a(b""), OFFSET_BASIS);
    assert_eq!(fnv1a(b"a\0"), (OFFSET_BASIS ^ 0x61).wrapping_mul(PRIME).wrapping_mul(PRIME));
    assert_eq!(fnv1a(b"foobar"), 0x8594_4171_f739_67e8);
}
