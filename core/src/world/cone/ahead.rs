//! How far a beam's box is open from its middle, by direction: the last words of the box, which let the shader's walk
//! begin past the open part of its way.
//!
//! The directions are the tiles of a cube around the eye, `BEAM_AHEAD_TILES` a side on each of its six faces. A tile
//! holds, in quarter voxels rounded down, a length that no shut voxel is within on any segment that starts anywhere in
//! the box's centre voxel and leaves by the tile. The shut voxels are laid on the tiles they cover, each grown by half
//! a voxel for where in its own the eye is and by `ROUNDING` for the arithmetic, so the tiles never promise too much.
//!
//! Only a voxel that a segment from the centre can enter counts: one with an open voxel on a side toward the centre.
//! The blocks are taken from the middle outward, and one whose tiles are all nearer already is passed over whole, which
//! is most of what a wall hides.

#![allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a box is a few dozen voxels

use super::{
    BEAM_AHEAD_A_VOXEL, BEAM_AHEAD_AT, BEAM_AHEAD_TILES, BEAM_BLOCK, BEAM_BLOCKS_A_SIDE, BEAM_REACH, bit, block_index,
    voxel_bit,
};

/// How much a voxel is grown past the half that the eye may stray from its voxel's middle: far more than `f32` strays
/// by over a box, here or in the shader.
const ROUNDING: f32 = 1.0 / 16.0;
const GROWN: f32 = 0.5 + ROUNDING;
/// What a tile says where nothing is shut: past every walk, which ends short of `MAX_CONE_RANGE_VOXELS`.
pub(super) const OPEN: u8 = (BEAM_REACH * BEAM_AHEAD_A_VOXEL) as u8;
const _: () = assert!(BEAM_REACH * BEAM_AHEAD_A_VOXEL <= u8::MAX as usize);
/// The least depth a voxel around the eye is laid at, in place of none.
const LEAST_DEPTH: f32 = 1e-3;

/// The block the eye is in, on each axis.
const MIDDLE: usize = BEAM_REACH / BEAM_BLOCK;
const _: () = assert!(BEAM_BLOCKS_A_SIDE == 2 * MIDDLE + 1, "as many blocks each way from the eye's");

pub(super) type Tiles = [[u8; BEAM_AHEAD_TILES * BEAM_AHEAD_TILES]; 6];

/// Fills the table at `BEAM_AHEAD_AT` from the box's voxel bits.
pub(super) fn lay(words: &mut [u32]) {
    let mut tiles: Tiles = [[OPEN; _]; 6];
    if bit(words, voxel_bit(BEAM_REACH, BEAM_REACH, BEAM_REACH)) {
        tiles = [[0; _]; 6];
    } else {
        for shell in 0..=MIDDLE {
            for_shell(shell, |block| lay_block(words, block, &mut tiles));
        }
    }
    for (word, four) in words[BEAM_AHEAD_AT..].iter_mut().zip(tiles.as_flattened().as_chunks().0) {
        *word = u32::from_le_bytes(*four);
    }
}

/// The blocks `shell` blocks from the middle one on the axis they are furthest on.
fn for_shell(shell: usize, mut each: impl FnMut([usize; 3])) {
    let (first, last) = (MIDDLE - shell, MIDDLE + shell);
    for y in first..=last {
        for z in first..=last {
            let whole_row = [y, z].iter().any(|&at| at == first || at == last);
            for x in (first..=last).step_by(if whole_row { 1 } else { 2 * shell }) {
                each([x, y, z]);
            }
        }
    }
}

fn block_bits(words: &[u32], at: [usize; 3]) -> u64 {
    let word = 2 * block_index(at[0], at[1], at[2]);
    u64::from(words[word]) | u64::from(words[word + 1]) << 32
}

fn lay_block(words: &[u32], at: [usize; 3], tiles: &mut Tiles) {
    let shut = block_bits(words, at);
    if shut == 0 {
        return;
    }
    let corner = at.map(|at| at * BEAM_BLOCK);
    let block = Grown::new(corner, BEAM_BLOCK);
    let near = block.near();
    let mut hidden = near >= OPEN;
    if !hidden {
        hidden = true;
        block.tiles(|face, tile| hidden &= tiles[face][tile].iter().all(|&held| held <= near));
    }
    if hidden {
        return;
    }
    let mut seen = shut & entered(words, at);
    while seen != 0 {
        let voxel = Grown::new(voxel_of(corner, seen.trailing_zeros() as usize), 1);
        seen &= seen - 1;
        let near = voxel.near();
        voxel.tiles(|face, tile| {
            for held in &mut tiles[face][tile] {
                *held = near.min(*held);
            }
        });
    }
}

/// The voxel of bit `bit` in the block whose lowest voxel is `corner` (`voxel_bit`).
fn voxel_of(corner: [usize; 3], bit: usize) -> [usize; 3] {
    let along = |axis: usize| (bit >> BIT_OF[axis] & 1) | (bit >> (BIT_OF[axis] + 3) & 1) << 1;
    std::array::from_fn(|axis| corner[axis] + along(axis))
}

/// The lower of the two bits of a voxel's number in its block that count along x, y and z; the higher is 3 past it.
const BIT_OF: [usize; 3] = [0, 2, 1];

/// The voxels, by bit, whose number has bit `n` set.
const fn with_bit(n: usize) -> u64 {
    let (mut voxels, mut at) = (0, 0);
    while at < 64 {
        voxels |= ((at >> n & 1) as u64) << at;
        at += 1;
    }
    voxels
}

/// The voxels of block `at` with an open voxel on a side toward the middle; in a block level with the middle on an
/// axis, on either side along it.
fn entered(words: &[u32], at: [usize; 3]) -> u64 {
    const LOW: [u64; 3] = [with_bit(0), with_bit(2), with_bit(1)];
    const HIGH: [u64; 3] = [with_bit(3), with_bit(5), with_bit(4)];
    let open = !block_bits(words, at);
    let mut entered = 0;
    for axis in 0..3 {
        let (low, high) = (LOW[axis], HIGH[axis]);
        // A step of one voxel in a pair, and of one pair.
        let (one, pair) = (1 << BIT_OF[axis], 8 << BIT_OF[axis]);
        let beside = |up: bool| {
            let mut beside = at;
            beside[axis] = if up { at[axis] + 1 } else { at[axis] - 1 };
            !block_bits(words, beside)
        };
        if at[axis] >= MIDDLE {
            entered |=
                open << one & low | open << (pair - one) & !low & high | beside(false) >> (pair + one) & !low & !high;
        }
        if at[axis] <= MIDDLE {
            entered |=
                open >> one & !low | open >> (pair - one) & low & !high | beside(true) << (pair + one) & low & high;
        }
    }
    entered
}

/// A cube of voxels, grown, from the middle of the eye's voxel.
pub(super) struct Grown {
    low: [f32; 3],
    high: [f32; 3],
}

impl Grown {
    pub(super) fn new(corner: [usize; 3], side: usize) -> Self {
        let eye = BEAM_REACH as f32 + 0.5;
        Self { low: corner.map(|at| at as f32 - GROWN - eye), high: corner.map(|at| (at + side) as f32 + GROWN - eye) }
    }

    /// How far it is from the eye, as a tile holds it.
    pub(super) fn near(&self) -> u8 {
        let apart = (0..3).map(|axis| self.low[axis].max(-self.high[axis]).max(0.0).powi(2)).sum::<f32>().sqrt();
        (apart * BEAM_AHEAD_A_VOXEL as f32) as u8
    }

    /// Calls `each` with every row of tiles it covers, by its face and place there.
    pub(super) fn tiles(&self, mut each: impl FnMut(usize, std::ops::RangeInclusive<usize>)) {
        const HALF: f32 = BEAM_AHEAD_TILES as f32 / 2.0;
        for face in 0..6 {
            let along = face / 2;
            let (nearest, deepest) =
                if face % 2 == 0 { (self.low[along], self.high[along]) } else { (-self.high[along], -self.low[along]) };
            if deepest <= 0.0 {
                continue;
            }
            let nearest = nearest.max(LEAST_DEPTH);
            let spans = [(along + 1) % 3, (along + 2) % 3].map(|axis| {
                let least = (self.low[axis] / nearest).min(self.low[axis] / deepest);
                let most = (self.high[axis] / nearest).max(self.high[axis] / deepest);
                let tile = |at: f32| (((at + 1.0) * HALF).max(0.0) as usize).min(BEAM_AHEAD_TILES - 1);
                (least <= 1.0 && most >= -1.0).then(|| (tile(least), tile(most)))
            });
            let [Some(across), Some(up)] = spans else { continue };
            for row in up.0..=up.1 {
                each(face, row * BEAM_AHEAD_TILES + across.0..=row * BEAM_AHEAD_TILES + across.1);
            }
        }
    }
}
