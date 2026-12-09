//! FNV-1a, written out so no digest depends on std or the platform (D-276Z5EFVMZJ73CIW): the
//! server and every client must get the same value for the same blocks, and every build the same
//! digest for the same source.

use super::block::MorkBlockId;

pub const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// One byte of FNV-1a folded into `hash`; every digest the two ends compare is built from it.
pub const fn fnv1a_step(hash: u64, byte: u8) -> u64 {
    (hash ^ byte as u64).wrapping_mul(PRIME)
}

/// The digest of the source that defines what an identity names, folded by the compiler, so that
/// nobody assigns it and no two branches can pick the same one (L-QX5IJODVWULNBLJC): FNV-1a over
/// `texts`, each followed by a NUL, without their carriage returns, so a checkout that ends its
/// lines with CR LF builds the digest of one that ends them with LF.
pub const fn source_digest(texts: &[&[u8]]) -> u64 {
    let mut hash = OFFSET_BASIS;
    let mut text = 0;
    while text < texts.len() {
        let bytes = texts[text];
        let mut at = 0;
        while at < bytes.len() {
            if bytes[at] != b'\r' {
                hash = fnv1a_step(hash, bytes[at]);
            }
            at += 1;
        }
        hash = fnv1a_step(hash, 0);
        text += 1;
    }
    hash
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
