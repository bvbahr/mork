//! Chunks as the oracles write them for the port to Blood to read (`blood/core/recorded.blood`), each followed by what
//! the Rust answers of it. All is little-endian with nothing between: the chunk's place (3 × i32), its voxels' words
//! (4096 × u16), the depths its ground keeps (125 × i16) and a byte for each voxel's mark: 0 for none, 1 for nothing, 2
//! for whole, and 2 more than its code for a shape.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "what is drawn is under the bound it is drawn with"
)]
#![allow(dead_code, reason = "no oracle uses all of it")]

use std::error::Error;
use std::fs;

use mork_core::movement::facets::{CELLS, ChunkGround, Mark, NODES, NODES_A_SIDE};
use mork_core::world::ChunkPos;
use mork_core::world::coords::{VOLUME, local_xyz};
use mork_core::world::hash::{OFFSET_BASIS, fnv1a_step};
use mork_core::world::shape::SolidShape;
use mork_core::world::voxel::Voxel;

pub struct Chunk {
    pub at: ChunkPos,
    pub voxels: Vec<Voxel>,
    pub ground: ChunkGround,
}

/// The voxel's place within its chunk.
pub fn place(index: usize) -> [usize; 3] {
    let (x, y, z) = local_xyz(index);
    [x, y, z]
}

impl Chunk {
    fn write(&self, out: &mut Vec<u8>) {
        for c in [self.at.x, self.at.y, self.at.z] {
            out.extend(c.to_le_bytes());
        }
        for voxel in &self.voxels {
            out.extend(voxel.bits().to_le_bytes());
        }
        for depth in self.ground.nodes() {
            out.extend(depth.to_le_bytes());
        }
        out.extend((0..VOLUME).map(|index| match self.ground.mark(place(index)) {
            None => 0,
            Some(Mark::Nothing) => 1,
            Some(Mark::Whole) => 2,
            Some(Mark::Shaped(shape)) => 2 + shape.code(),
        }));
    }
}

/// Writes the file that the first argument names: as many chunks as the second says, each with its `answer`.
pub fn write(args: &[String], answer: fn(&Chunk) -> u64) -> Result<(), Box<dyn Error>> {
    let [file, count] = args else { return Err("name a file and how many chunks".into()) };
    write_all(file, made(count.parse()?), answer)
}

/// Writes these chunks, each with its `answer`.
pub fn write_all(
    file: &str,
    chunks: impl IntoIterator<Item = Chunk>,
    answer: fn(&Chunk) -> u64,
) -> Result<(), Box<dyn Error>> {
    let mut out = Vec::new();
    for chunk in chunks {
        chunk.write(&mut out);
        out.extend(answer(&chunk).to_le_bytes());
    }
    Ok(fs::write(file, out)?)
}

/// A digest of every question asked of every voxel of the ground, and of its cells' bits.
pub fn answers(ground: &ChunkGround) -> u64 {
    let masks = (0..CELLS).flat_map(|cell| [ground.dug_mask(cell), ground.whole_mask(cell)]);
    let mut digest = [ground.solid_cells(), ground.open_cells()]
        .into_iter()
        .chain(masks)
        .flat_map(u64::to_le_bytes)
        .fold(OFFSET_BASIS, fnv1a_step);
    for voxel in (0..VOLUME).map(place) {
        let told = u8::from(ground.filled(voxel))
            | u8::from(ground.holds_ground(voxel)) << 1
            | u8::from(ground.wholly_ground(voxel)) << 2
            | u8::from(ground.sliver(voxel)) << 3;
        digest = fnv1a_step(digest, told);
        for toward in [[-1, 0, 0], [1, 0, 0], [0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1]] {
            digest = ground.reach_into(voxel, toward).to_bits().to_le_bytes().into_iter().fold(digest, fnv1a_step);
        }
    }
    digest
}

struct Rng(u64);

impl Rng {
    /// A number from 0 to under `n`.
    fn to(&mut self, n: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16) % n as u64) as i32
    }
}

/// Made-up chunks, always the same, in turns of four: one with nothing in it, one of a single thing throughout, one of
/// a slope and runs of blocks as a world has them, and one of noise over all that a word, a depth and a mark can be.
/// The files in `blood/core/fixtures` are four of them.
pub fn made(count: u32) -> impl Iterator<Item = Chunk> {
    let mut r = Rng(0x6d6f_726b);
    (0..count).map(move |n| {
        let at = ChunkPos::new(r.to(256) - 128, r.to(64) - 32, r.to(256) - 128);
        let (high, falls) = (r.to(8000), [r.to(1600), 1000 + r.to(1600), r.to(1600)]);
        let mut nodes = [0; NODES];
        for (node, depth) in nodes.iter_mut().enumerate() {
            let side = NODES_A_SIDE;
            let [x, y, z] = [node % side, node / side / side, node / side % side].map(|c| c as i32);
            *depth = match n % 4 {
                0 => i16::MIN,
                1 => i16::MAX,
                2 => (high - falls[0] * x - falls[1] * y - falls[2] * z) as i16,
                // Near zero below, so that many a voxel's corners are at zero and no higher, which is open.
                _ if y < 2 => (r.to(3) - 1) as i16,
                _ => r.to(1 << 16) as i16,
            };
        }
        let mut ground = ChunkGround::new(nodes);
        let mut word = Voxel::default();
        let mut voxels = Vec::with_capacity(VOLUME);
        for index in 0..VOLUME {
            let (new_word, marked) = match n % 4 {
                0 => (false, false),
                1 => (index == 0, false),
                2 => (r.to(20) == 0, r.to(8) == 0),
                _ => (true, true),
            };
            if new_word {
                word = any_word(&mut r);
            }
            voxels.push(word);
            if marked {
                ground.set_mark(place(index), any_mark(&mut r));
            }
        }
        Chunk { at, voxels, ground }
    })
}

fn any_word(r: &mut Rng) -> Voxel {
    loop {
        if let Some(voxel) = Voxel::from_bits(r.to(1 << 16) as u16) {
            return voxel;
        }
    }
}

fn any_mark(r: &mut Rng) -> Option<Mark> {
    match r.to(12) {
        0 => None,
        1 => Some(Mark::Nothing),
        2 => Some(Mark::Whole),
        more => SolidShape::of_code(more as u8 - 2).map(Mark::Shaped),
    }
}
