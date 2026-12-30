//! A whole chunk as it travels (D-XKHGXTMKAA3T5NQO): a format byte, then either every voxel's word
//! as a little-endian `u16`, or runs of equal words as (word, count) pairs, whichever is smaller. The
//! store holds the chunk whole, as a save is to; the encoding is a choice of each message.

use super::chunk::Blocks;
use super::coords::VOLUME;
use super::hash::{OFFSET_BASIS, fnv1a_step};
use super::voxel::Voxel;

const RAW: u8 = 0;
const RUNS: u8 = 1;
const RUN_BYTES: usize = 4;
const RAW_BYTES: usize = 1 + VOLUME * 2;

/// The most bytes an encoded chunk takes: the raw form, which is chosen whenever runs are not smaller.
pub const MAX_ENCODED_BYTES: usize = RAW_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodecError {
    /// The bytes are not a chunk in a format this core knows, a word that is none among them.
    Malformed,
    /// A block id at or above the kinds the session announced.
    UnknownBlock,
}

/// Appends `blocks` to `out`.
pub fn encode(blocks: &Blocks, out: &mut Vec<u8>) {
    let run_count = runs(blocks).count();
    if 1 + run_count * RUN_BYTES >= RAW_BYTES {
        out.push(RAW);
        out.extend(blocks.iter().flat_map(|voxel| voxel.bits().to_le_bytes()));
    } else {
        out.push(RUNS);
        for (voxel, count) in runs(blocks) {
            out.extend_from_slice(&voxel.bits().to_le_bytes());
            out.extend_from_slice(&count.to_le_bytes());
        }
    }
}

fn runs(blocks: &Blocks) -> impl Iterator<Item = (Voxel, u16)> + '_ {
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
    let known = |pair| {
        let voxel = Voxel::from_bits(u16::from_le_bytes(pair)).ok_or(CodecError::Malformed)?;
        if u32::from(voxel.block()) < kinds { Ok(voxel) } else { Err(CodecError::UnknownBlock) }
    };
    match format {
        RAW if body.len() == VOLUME * 2 => {
            for (voxel, pair) in out.iter_mut().zip(body.as_chunks::<2>().0) {
                *voxel = known(*pair)?;
            }
            Ok(())
        }
        RUNS if body.len() % RUN_BYTES == 0 => {
            let mut at = 0usize;
            for run in body.as_chunks::<RUN_BYTES>().0 {
                let voxel = known([run[0], run[1]])?;
                let count = usize::from(u16::from_le_bytes([run[2], run[3]]));
                let end = at.checked_add(count).filter(|&end| end <= VOLUME).ok_or(CodecError::Malformed)?;
                out[at..end].fill(voxel);
                at = end;
            }
            if at == VOLUME { Ok(()) } else { Err(CodecError::Malformed) }
        }
        _ => Err(CodecError::Malformed),
    }
}

/// FNV-1a over the voxels' words as little-endian `u16`s.
pub fn chunk_hash(voxels: impl IntoIterator<Item = Voxel>) -> u64 {
    voxels.into_iter().flat_map(|voxel| voxel.bits().to_le_bytes()).fold(OFFSET_BASIS, fnv1a_step)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::block::Facing;
    use crate::world::chunk::air;
    use crate::world::voxel::RampMode;

    fn word(bits: u16) -> Voxel {
        Voxel::from_bits(bits).expect("a word")
    }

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
            *block = word((i % 7) as u16);
        }
        assert_eq!(round_trip(&blocks), MAX_ENCODED_BYTES);
    }

    #[test]
    fn a_layered_chunk_round_trips_small() {
        let mut blocks = air();
        blocks[VOLUME / 2..].fill(word(3));
        blocks[17] = word(5);
        assert!(round_trip(&blocks) < 64);
    }

    fn facing(turns: u8) -> Facing {
        Facing::of_turns(turns).expect("one of the four")
    }

    fn marked(mode: RampMode) -> Voxel {
        Voxel::new(3, mode).expect("it fits")
    }

    #[test]
    fn marks_round_trip_in_runs_and_raw() {
        // One block throughout, so that only the marks part its voxels.
        let mut blocks = air();
        blocks.fill(marked(RampMode::Default));
        blocks[VOLUME / 4..VOLUME / 2].fill(marked(RampMode::Off));
        blocks[VOLUME / 2..].fill(marked(RampMode::On(15)));
        blocks[17] = marked(RampMode::On(1));
        assert!(round_trip(&blocks) < 64);
        let modes = [RampMode::Default, RampMode::Off, RampMode::On(5), RampMode::Faced(facing(0))];
        for (i, voxel) in blocks.iter_mut().enumerate() {
            *voxel = marked(modes[i % modes.len()]);
        }
        assert_eq!(round_trip(&blocks), MAX_ENCODED_BYTES);
    }

    #[test]
    fn a_word_with_no_such_mode_is_refused() {
        // Mode 20, off and facing -X, is the last there is; 21 is none. Block 1 in both.
        let (last, past) = (0xa001_u16, 0xa801_u16);
        let one_run = |word: u16| {
            let count = u16::try_from(VOLUME).expect("a chunk's voxels").to_le_bytes();
            [&[RUNS][..], &word.to_le_bytes(), &count].concat()
        };
        let mut out = air();
        assert_eq!(decode(&one_run(last), 16, &mut out), Ok(()));
        assert_eq!(out[0], Voxel::new(1, RampMode::Faced(facing(3))).expect("it fits"));
        assert_eq!(decode(&one_run(past), 16, &mut out), Err(CodecError::Malformed));
        let raw: Vec<u8> =
            std::iter::once(RAW).chain(past.to_le_bytes().into_iter().cycle().take(VOLUME * 2)).collect();
        assert_eq!(decode(&raw, 16, &mut out), Err(CodecError::Malformed));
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
        assert_eq!(chunk_hash([word(0x0061)]), fnv1a_step(fnv1a_step(OFFSET_BASIS, 0x61), 0));
        assert_eq!(chunk_hash([0x6f66, 0x626f, 0x7261].map(word)), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn a_different_block_is_a_different_hash() {
        assert_ne!(chunk_hash([1, 2, 3].map(word)), chunk_hash([1, 2, 4].map(word)));
        assert_ne!(chunk_hash([1, 2].map(word)), chunk_hash([2, 1].map(word)));
    }
}
