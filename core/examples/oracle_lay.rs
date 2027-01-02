//! Laying the chunks of neighbourhoods alone, as the Rust does it, to be timed against the port to Blood: `time CHUNKS
//! PASSES` prints the nanoseconds that the chunks of each neighbourhood (`around`) took in each pass, and a sum of what
//! came out. `write FILE CHUNKS` writes no more than where they lie, for the same in Blood: what is laid is held to the
//! Rust's with the light (`oracle_light`).

#![allow(clippy::cast_possible_wrap, reason = "a seed is written as it lies")]

use std::error::Error;
use std::time::Instant;
use std::{env, hint};

use mork_core::world::light::{LightVolume, SIDE};

mod around;

use around::chosen::maps;
use around::{laid_at, neighbourhoods, table, table_numbers};

const USAGE: &str = "usage: oracle_lay write FILE CHUNKS | time CHUNKS PASSES";
const VOXELS: usize = SIDE * SIDE * SIDE;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [what, first, second] = args.as_slice() else { return Err(USAGE.into()) };
    match what.as_str() {
        "write" => write(first, second.parse()?),
        "time" => time(first.parse()?, second.parse()?),
        _ => Err(USAGE.into()),
    }
}

fn write(file: &str, count: usize) -> Result<(), Box<dyn Error>> {
    let table = table()?;
    let mut out = table_numbers(&table);
    neighbourhoods(count, &table, |built, new_map, new_square, around| {
        out.extend([new_map, new_square].map(i64::from));
        if new_map {
            out.extend(built.ground.numbers());
        }
        if new_square {
            out.extend([built.seed as i64, built.square[0], built.square[1]]);
        }
        out.extend(around.numbers());
        // Where `oracle_light` has its digests.
        out.extend([0; 4]);
    })?;
    maps::write(file, out)
}

fn time(count: usize, passes: usize) -> Result<(), Box<dyn Error>> {
    let table = table()?;
    let mut all = Vec::with_capacity(count);
    neighbourhoods(count, &table, |_, _, _, around| all.push(around))?;
    let (mut volume, mut sum) = (LightVolume::new(), 0_u64);
    let mut samples = Vec::with_capacity(count * passes);
    for _ in 0..passes {
        for around in &all {
            around.begin(&mut volume);
            let start = Instant::now();
            hint::black_box(around).lay(&mut volume, &table);
            samples.push(start.elapsed().as_nanos());
            for v in [VOXELS / 2, VOXELS / 3, usize::try_from(sum % VOXELS as u64).unwrap_or(0)] {
                sum += laid_at(&volume, v);
            }
        }
    }
    for sample in samples {
        println!("{sample}");
    }
    println!("sum {sum}");
    Ok(())
}
