//! A chunk's voxels, and how a client's slot keeps them: one word per voxel everywhere, two bytes of
//! it in a slot, low byte first, so that the client's C reads a slot alike on any machine.

use super::block::MorkBlockId;
use super::coords::VOLUME;
use super::voxel::Voxel;

pub type Blocks = [Voxel; VOLUME];

/// What one chunk takes in a slot.
pub const SLOT_BYTES: usize = VOLUME * size_of::<Voxel>();

/// A chunk of air, on the heap: a chunk is too large to pass around by value.
pub fn air() -> Box<Blocks> {
    vec![Voxel::default(); VOLUME].into_boxed_slice().try_into().expect("a Vec of VOLUME words")
}

/// Writes `blocks` into `out`, which holds `SLOT_BYTES`.
pub fn store(blocks: &Blocks, out: &mut [u8]) {
    for (pair, &voxel) in out.as_chunks_mut::<2>().0.iter_mut().zip(blocks) {
        *pair = voxel.bits().to_le_bytes();
    }
}

fn read(pair: [u8; 2]) -> Voxel {
    Voxel::from_bits(u16::from_le_bytes(pair)).expect("a slot holds the words stored in it")
}

/// The voxels a slot holds, in voxel order. `bytes` holds `SLOT_BYTES`.
pub fn voxels(bytes: &[u8]) -> impl Iterator<Item = Voxel> + '_ {
    bytes.as_chunks::<2>().0.iter().map(|&pair| read(pair))
}

/// The blocks alone of a slot's voxels, in voxel order, which is all a mesh job reads. It reads
/// every voxel of up to `NEIGHBOURS` chunks, and judging each mode, which `store` wrote from a
/// checked word, costs it several percent of the job.
pub fn blocks(bytes: &[u8]) -> impl Iterator<Item = MorkBlockId> + '_ {
    bytes.as_chunks::<2>().0.iter().map(|&pair| Voxel::block_of(u16::from_le_bytes(pair)))
}

/// The voxel at `index` of a slot. `bytes` holds `SLOT_BYTES`.
pub fn voxel(bytes: &[u8], index: usize) -> Voxel {
    read(bytes.as_chunks::<2>().0[index])
}

/// Reads a slot's chunk into `out`.
pub fn load(bytes: &[u8], out: &mut Blocks) {
    for (block, voxel) in out.iter_mut().zip(voxels(bytes)) {
        *block = voxel;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_chunk_reads_back_low_byte_first() {
        let word = |block| Voxel::bare(block).expect("it fits");
        let mut held = air();
        for (i, voxel) in held.iter_mut().enumerate() {
            *voxel = word((i % 200) as u16);
        }
        held[1] = word(0x0102);
        let mut bytes = vec![0; SLOT_BYTES];
        store(&held, &mut bytes);
        assert_eq!(bytes[2..4], [0x02, 0x01]);
        let mut back = air();
        load(&bytes, &mut back);
        assert_eq!(*back, *held);
        assert_eq!([0, 1, VOLUME - 1].map(|at| voxel(&bytes, at)), [word(0), word(0x0102), held[VOLUME - 1]]);
    }
}
