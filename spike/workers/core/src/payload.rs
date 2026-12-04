//! Synthetic output of realistic size, a pure function of (kind, key): worldgen and meshing are
//! out of scope, but the memory pattern needs their sizes and their cost.
//!
//! Chunk output models a 16-cubed chunk (D-BRJGP6EVDI7UABQI) as palette-run data: uniform chunks
//! are tiny, surface chunks a few KiB, dense chunks the raw 4096 two-byte voxels. Mesh output
//! models quads of four 8-byte vertices: empty, typical surface, rare caves and a rare overflow.

/// Bytes of a dense 16-cubed chunk at two bytes per voxel.
pub const CHUNK_DENSE_BYTES: usize = 4096 * 2;
const MESH_QUAD_BYTES: usize = 4 * 8;

/// Bytes written between cancellation checks and between units of synthetic work.
pub const BLOCK_BYTES: usize = 512;
const BLOCK_WORDS: usize = BLOCK_BYTES / 8;

#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MorkKind {
    Chunk = 0,
    Mesh = 1,
}

fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn seed(kind: MorkKind, key: u64) -> u64 {
    key ^ (u64::from(kind as u32 + 1)).wrapping_mul(0xD6E8_FEB8_6659_FD93)
}

/// How many bytes the output for (kind, key) takes: a multiple of 8, possibly zero.
pub fn size_of_output(kind: MorkKind, key: u64) -> usize {
    let mut state = seed(kind, key);
    let class = splitmix(&mut state) % 100;
    let spread = splitmix(&mut state);
    let bytes = match kind {
        MorkKind::Chunk => match class {
            0..20 => 16,
            20..70 => 1024 + spread as usize % (5 * 1024),
            _ => CHUNK_DENSE_BYTES,
        },
        MorkKind::Mesh => {
            let quads = match class {
                0..25 => 0,
                25..90 => 100 + spread as usize % 800,
                99 => 3000 + spread as usize % 9000,
                _ => 900 + spread as usize % 600,
            };
            quads * MESH_QUAD_BYTES
        }
    };
    bytes & !7
}

/// Folds one word into a running digest.
pub fn fold(digest: u64, word: u64) -> u64 {
    (digest.rotate_left(5) ^ word).wrapping_mul(0x517C_C1B7_2722_0A95)
}

pub const DIGEST_START: u64 = 0xCBF2_9CE4_8422_2325;

/// Generates the `len` bytes of (kind, key) block by block. `sink` takes each block and
/// returns false to stop; the result is the digest of everything produced and whether the
/// run reached the end.
pub fn generate(kind: MorkKind, key: u64, len: usize, mut sink: impl FnMut(&[u64]) -> bool) -> (u64, bool) {
    let mut state = seed(kind, key) ^ 0xA5A5_A5A5_A5A5_A5A5;
    let mut digest = DIGEST_START;
    let mut block = [0u64; BLOCK_WORDS];
    let mut remaining = len / 8;
    while remaining > 0 {
        let words = remaining.min(BLOCK_WORDS);
        for word in &mut block[..words] {
            *word = splitmix(&mut state);
            digest = fold(digest, *word);
        }
        if !sink(&block[..words]) {
            return (digest, false);
        }
        remaining -= words;
    }
    (digest, true)
}

/// The baseline for `generate`: the same blocks of the same length, but one fixed block over
/// and over, with no generator and no digest. True when the run reached the end.
pub fn constant(len: usize, mut sink: impl FnMut(&[u64]) -> bool) -> bool {
    let block = [0x0123_4567_89AB_CDEF_u64; BLOCK_WORDS];
    let mut remaining = len / 8;
    while remaining > 0 {
        let words = remaining.min(BLOCK_WORDS);
        if !sink(&block[..words]) {
            return false;
        }
        remaining -= words;
    }
    true
}

/// Stands in for the real generator's compute: `rounds` per block, never optimised away.
pub fn spin(rounds: u32) {
    let mut acc = 1u64;
    for round in 0..rounds {
        acc = fold(acc, u64::from(round));
    }
    std::hint::black_box(acc);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_word_multiples_and_cover_the_classes() {
        let sizes: Vec<usize> = (0..2000).map(|key| size_of_output(MorkKind::Mesh, key)).collect();
        assert!(sizes.iter().all(|size| size % 8 == 0));
        assert!(sizes.contains(&0));
        assert!(sizes.iter().any(|&size| size > 64 * 1024));
        assert!((0..2000).any(|key| size_of_output(MorkKind::Chunk, key) == CHUNK_DENSE_BYTES));
    }

    #[test]
    fn generation_is_deterministic_and_stoppable() {
        let len = size_of_output(MorkKind::Chunk, 7).max(2048);
        let (a, done_a) = generate(MorkKind::Chunk, 7, len, |_| true);
        let (b, done_b) = generate(MorkKind::Chunk, 7, len, |_| true);
        assert!(done_a && done_b && a == b);
        let (_, done) = generate(MorkKind::Chunk, 7, len, |_| false);
        assert!(!done);
    }
}
