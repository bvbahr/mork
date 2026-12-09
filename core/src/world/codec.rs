//! A whole chunk as it travels (D-XKHGXTMKAA3T5NQO): a format byte, then either every block as a
//! little-endian `u16`, or runs of equal blocks as (block, count) pairs, whichever is smaller. The
//! store holds the chunk whole, as a save is to; the encoding is a choice of each message.

use super::block::MorkBlockId;
use super::chunk::Blocks;
use super::coords::VOLUME;
use super::hash::{OFFSET_BASIS, fnv1a_step};

const RAW: u8 = 0;
const RUNS: u8 = 1;
const RUN_BYTES: usize = 4;
const RAW_BYTES: usize = 1 + VOLUME * 2;

/// The most bytes an encoded chunk takes: the raw form, which is chosen whenever runs are not smaller.
pub const MAX_ENCODED_BYTES: usize = RAW_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodecError {
    /// The bytes are not a chunk in a format this core knows.
    Malformed,
    /// A block id at or above the kinds the session announced.
    UnknownBlock,
}

/// Appends `blocks` to `out`.
pub fn encode(blocks: &Blocks, out: &mut Vec<u8>) {
    let run_count = runs(blocks).count();
    if 1 + run_count * RUN_BYTES >= RAW_BYTES {
        out.push(RAW);
        out.extend(blocks.iter().flat_map(|block| block.to_le_bytes()));
    } else {
        out.push(RUNS);
        for (block, count) in runs(blocks) {
            out.extend_from_slice(&block.to_le_bytes());
            out.extend_from_slice(&count.to_le_bytes());
        }
    }
}

fn runs(blocks: &Blocks) -> impl Iterator<Item = (MorkBlockId, u16)> + '_ {
    let mut at = 0;
    std::iter::from_fn(move || {
        let block = *blocks.get(at)?;
        let length = blocks[at..].iter().take_while(|&&next| next == block).count();
        at += length;
        // A run is at most a chunk, which a u16 holds.
        Some((block, u16::try_from(length).expect("a chunk holds at most u16::MAX voxels")))
    })
}

/// Reads an encoded chunk into `out`, refusing anything that is not exactly one chunk of known blocks.
pub fn decode(bytes: &[u8], kinds: u32, out: &mut Blocks) -> Result<(), CodecError> {
    let (&format, body) = bytes.split_first().ok_or(CodecError::Malformed)?;
    let known = |block: MorkBlockId| if u32::from(block) < kinds { Ok(block) } else { Err(CodecError::UnknownBlock) };
    match format {
        RAW if body.len() == VOLUME * 2 => {
            for (block, pair) in out.iter_mut().zip(body.as_chunks::<2>().0) {
                *block = known(MorkBlockId::from_le_bytes(*pair))?;
            }
            Ok(())
        }
        RUNS if body.len() % RUN_BYTES == 0 => {
            let mut at = 0usize;
            for run in body.as_chunks::<RUN_BYTES>().0 {
                let block = known(MorkBlockId::from_le_bytes([run[0], run[1]]))?;
                let count = usize::from(u16::from_le_bytes([run[2], run[3]]));
                let end = at.checked_add(count).filter(|&end| end <= VOLUME).ok_or(CodecError::Malformed)?;
                out[at..end].fill(block);
                at = end;
            }
            if at == VOLUME { Ok(()) } else { Err(CodecError::Malformed) }
        }
        _ => Err(CodecError::Malformed),
    }
}

/// FNV-1a over the blocks as little-endian `u16`s, whatever width a store keeps them in.
pub fn chunk_hash(blocks: impl IntoIterator<Item = MorkBlockId>) -> u64 {
    blocks.into_iter().flat_map(MorkBlockId::to_le_bytes).fold(OFFSET_BASIS, fnv1a_step)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::chunk::air;

    fn round_trip(blocks: &Blocks) -> usize {
        let mut bytes = Vec::new();
        encode(blocks, &mut bytes);
        let mut back = air();
        decode(&bytes, 16, &mut back).expect("what encode wrote decodes");
        assert_eq!(*back, *blocks);
        bytes.len()
    }

    #[test]
    fn a_uniform_chunk_is_one_run() {
        assert_eq!(round_trip(&air()), 1 + RUN_BYTES);
    }

    #[test]
    fn a_noisy_chunk_falls_back_to_raw_and_never_exceeds_the_maximum() {
        let mut blocks = air();
        for (i, block) in blocks.iter_mut().enumerate() {
            *block = (i % 7) as MorkBlockId;
        }
        assert_eq!(round_trip(&blocks), MAX_ENCODED_BYTES);
    }

    #[test]
    fn a_layered_chunk_round_trips_small() {
        let mut blocks = air();
        blocks[VOLUME / 2..].fill(3);
        blocks[17] = 5;
        assert!(round_trip(&blocks) < 64);
    }

    #[test]
    fn anything_but_exactly_one_chunk_of_known_blocks_is_refused() {
        let mut out = air();
        assert_eq!(decode(&[], 16, &mut out), Err(CodecError::Malformed));
        assert_eq!(decode(&[9], 16, &mut out), Err(CodecError::Malformed));
        assert_eq!(decode(&[RUNS, 0, 0, 1, 0], 16, &mut out), Err(CodecError::Malformed), "one voxel is short");
        let too_many = [&[RUNS][..], &[0, 0, 0xff, 0xff][..]].concat();
        assert_eq!(decode(&too_many, 16, &mut out), Err(CodecError::Malformed));
        let unknown = [&[RUNS][..], &[16, 0, 0, 0x10][..]].concat();
        assert_eq!(decode(&unknown, 16, &mut out), Err(CodecError::UnknownBlock));
        assert_eq!(decode(&[RAW, 1, 2], 16, &mut out), Err(CodecError::Malformed));
    }

    #[test]
    fn the_chunk_hash_is_fnv_1a_over_little_endian_blocks() {
        // "a" is 0x61 0x00 as one little-endian u16; the vector below is FNV-1a of those two bytes.
        assert_eq!(chunk_hash([]), OFFSET_BASIS);
        assert_eq!(chunk_hash([0x0061]), fnv1a_step(fnv1a_step(OFFSET_BASIS, 0x61), 0));
        assert_eq!(chunk_hash([0x6f66, 0x626f, 0x7261]), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn a_different_block_is_a_different_hash() {
        assert_ne!(chunk_hash([1, 2, 3]), chunk_hash([1, 2, 4]));
        assert_ne!(chunk_hash([1, 2]), chunk_hash([2, 1]));
    }
}
