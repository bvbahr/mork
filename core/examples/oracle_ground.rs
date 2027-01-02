//! Generated chunks as the Rust has them, for the port to Blood: `write FILE CHUNKS` writes where chunks lie that are
//! chosen for what they hold (`chosen`), each map before its first square and each seed and square before its first
//! chunk, with digests of a chunk's voxels, its nodes and its marks. To some of them marks are then set by hand, as no
//! building is generated yet: these are written too, with the digest of all marks after. All is little-endian in 64
//! bits with nothing between. `time CHUNKS PASSES` prints the nanoseconds each chunk took in each pass, and a sum of
//! what came out.

#![allow(clippy::cast_possible_wrap, reason = "indices are small, and digests are written as they lie")]

use std::error::Error;
use std::rc::Rc;
use std::time::Instant;
use std::{env, hint};

use mork_core::movement::facets::ChunkGround;
use mork_core::world::chunk::air;
use mork_core::world::coords::VOLUME;
use mork_core::world::hash::{OFFSET_BASIS, fnv1a_step};
use mork_core::world::shape::SolidShape;

mod chosen;

use chosen::maps::{self, Draw};
use chosen::{Chunk, mark_of, marks, place};

const USAGE: &str = "usage: oracle_ground write FILE CHUNKS | time CHUNKS PASSES";

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [what, first, second] = args.as_slice() else { return Err(USAGE.into()) };
    match what.as_str() {
        "write" => write(first, second.parse()?),
        "time" => time(first.parse()?, second.parse()?),
        _ => Err(USAGE.into()),
    }
}

fn digest(words: impl IntoIterator<Item = u16>) -> i64 {
    words.into_iter().flat_map(u16::to_le_bytes).fold(OFFSET_BASIS, fnv1a_step) as i64
}

fn marks_digest(ground: &ChunkGround) -> i64 {
    let code = |index| (0..=2 + 9).find(|&code| mark_of(code) == ground.mark(place(index))).expect("a mark has a code");
    digest((0..VOLUME).map(|index| u16::from(code(index))))
}

fn write(file: &str, count: usize) -> Result<(), Box<dyn Error>> {
    assert_eq!(SolidShape::all().count(), 9, "every shape's mark is among the codes");
    let (mut out, mut draw, mut n) = (Vec::new(), Draw::new(), 0);
    let tally = chosen::chunks(count, &chosen::RARE, |built, new_map, new_square, chunk| {
        out.extend([new_map, new_square].map(i64::from));
        if new_map {
            out.extend(built.ground.numbers());
        }
        if new_square {
            out.extend([built.seed as i64, built.square[0], built.square[1]]);
        }
        let Chunk { at, blocks, mut ground, kinds } = chunk;
        out.extend([at.x, at.y, at.z].map(i64::from));
        out.push(kinds.into());
        out.push(digest(blocks.iter().map(|voxel| voxel.bits())));
        out.push(digest(ground.nodes().iter().map(|depth| depth.cast_unsigned())));
        out.push(marks_digest(&ground));
        // To one in four, and of those to all kinds of chunk by turns.
        let marks = if n % 4 == 1 { marks(&mut draw, n / 4) } else { Vec::new() };
        out.push(marks.len() as i64);
        for (index, code) in marks {
            ground.set_mark(place(index), mark_of(code));
            out.extend([index as i64, code.into()]);
        }
        out.push(marks_digest(&ground));
        n += 1;
    })?;
    tally.hold()?;
    maps::write(file, out)
}

/// Makes all chunks one after the other in each pass, where their squares stand already.
fn time(count: usize, passes: usize) -> Result<(), Box<dyn Error>> {
    let mut asked = Vec::with_capacity(count);
    chosen::chunks(count, &chosen::RARE, |built, _, _, chunk| asked.push((Rc::clone(built), chunk.at)))?;
    let (mut blocks, mut sum) = (air(), 0_i64);
    let mut samples = Vec::with_capacity(count * passes);
    for _ in 0..passes {
        for (built, at) in &asked {
            let start = Instant::now();
            let ground = built.generate(hint::black_box(*at), &mut blocks);
            samples.push(start.elapsed().as_nanos());
            sum = sum.wrapping_add(i64::from(ground.nodes()[62]) + i64::from(blocks[1_911].bits()));
        }
    }
    for sample in samples {
        println!("{sample}");
    }
    println!("sum {sum}");
    Ok(())
}
