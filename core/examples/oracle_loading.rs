//! What the Rust takes to make the chunks that a client loads first, for the port to Blood: `time FILE PASSES` reads a
//! seed and the places of chunks, as `loading_bench make` of `blood/` writes them, all in 64 bits little-endian, and
//! makes them of the content folder `MORK_ORACLE_CONTENT` one after the other. It prints the nanoseconds of each pass
//! and a sum of what came out.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "places are written from narrower numbers, and a chunk's edge is small"
)]

use std::collections::HashMap;
use std::error::Error;
use std::time::Instant;
use std::{env, fs, hint};

use mork_core::content::SharedContent;
use mork_core::world::ChunkPos;
use mork_core::world::chunk::air;
use mork_core::world::coords::EDGE;
use mork_core::world::ground::{SquareView, generate_map_chunk};
use mork_core::world::map::{Builder, List, SQUARE};

mod maps;

const USAGE: &str = "usage: oracle_loading time FILE PASSES";

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [what, file, passes] = args.as_slice() else { return Err(USAGE.into()) };
    if what != "time" {
        return Err(USAGE.into());
    }
    let bytes = fs::read(file)?;
    let (words, []) = bytes.as_chunks::<8>() else { return Err("the file ends within a number".into()) };
    let [seed, places @ ..] = words else { return Err("the file is empty".into()) };
    let (seed, ground) = (u64::from_le_bytes(*seed), maps::of_content()?);
    let content = SharedContent::load(env::var("MORK_ORACLE_CONTENT")?.as_ref())?;
    let (worldgen, table) = (content.worldgen(), content.table());

    let square_of = |at: ChunkPos| [at.x, at.z].map(|n| i64::from(n).div_euclid(SQUARE / EDGE as i64));
    let chunks: Vec<ChunkPos> = places
        .as_chunks::<3>()
        .0
        .iter()
        .map(|at| at.map(|n| i64::from_le_bytes(n) as i32))
        .map(|[x, y, z]| ChunkPos::new(x, y, z))
        .collect();
    let (mut builder, mut squares) = (Box::new(Builder::new()), HashMap::new());
    for &at in &chunks {
        squares.entry(square_of(at)).or_insert_with(|| {
            let mut list = Box::new(List::new());
            let past = builder.build_with_past(&ground.map, seed, square_of(at), &mut list);
            (list, past)
        });
    }
    let (mut blocks, mut sum) = (air(), 0_i64);
    for _ in 0..passes.parse()? {
        let mut took = 0;
        for &at in &chunks {
            let (list, past) = &squares[&square_of(at)];
            let of = SquareView { list, past: past.roads(), buildings: &[], doors: &[] };
            let start = Instant::now();
            let made = generate_map_chunk(&worldgen, &table, &ground.map, of, seed, hint::black_box(at), &mut blocks);
            took += start.elapsed().as_nanos();
            sum = sum.wrapping_add(i64::from(made.nodes()[62]) + i64::from(blocks[1_911].bits()));
        }
        println!("{took}");
    }
    println!("sum {sum}");
    Ok(())
}
