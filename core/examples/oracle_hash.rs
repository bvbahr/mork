//! A chunk's hash, as the Rust has it, for the port to Blood: `write FILE CHUNKS` writes chunks with their hashes, and
//! `time CHUNKS PASSES` prints the nanoseconds each of them took in each pass, and a sum of what came out.

use std::error::Error;
use std::hint::black_box;
use std::time::Instant;

use mork_core::world::codec::chunk_hash;

mod recorded;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.split_first() {
        Some((what, rest)) if what == "write" => {
            recorded::write(rest, |chunk| chunk_hash(chunk.voxels.iter().copied()))
        }
        Some((what, rest)) if what == "time" => time(rest),
        _ => Err("usage: oracle_hash write FILE CHUNKS | time CHUNKS PASSES".into()),
    }
}

fn time(args: &[String]) -> Result<(), Box<dyn Error>> {
    let [chunks, passes] = args else { return Err("name how many chunks and how many passes".into()) };
    let chunks: Vec<_> = recorded::made(chunks.parse()?).collect();
    let passes: usize = passes.parse()?;
    let mut samples = Vec::with_capacity(chunks.len() * passes);
    let mut sum = 0_u64;
    for _ in 0..passes {
        for chunk in &chunks {
            let start = Instant::now();
            let hash = chunk_hash(black_box(&chunk.voxels).iter().copied());
            samples.push(start.elapsed().as_nanos());
            sum = sum.wrapping_add(hash);
        }
    }
    for sample in samples {
        println!("{sample}");
    }
    println!("sum {sum}");
    Ok(())
}
