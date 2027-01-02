//! Neighbourhoods of chunks as the Rust lights them, for the port to Blood: `write FILE CHUNKS` writes the blocks there
//! are, and then where neighbourhoods lie that are chosen for what they hold (`around`), each map before its first square
//! and each seed and square before its first neighbourhood, with digests of the opaque tops of the nine columns, the solid
//! tops of the sampled columns, what is laid in the volume and its light. All is little-endian in 64 bits with nothing
//! between. `time CHUNKS PASSES` prints the nanoseconds that beginning, laying and lighting each volume took in each pass,
//! and a sum of what came out.

#![allow(clippy::cast_possible_wrap, reason = "indices are small, and digests are written as they lie")]

use std::error::Error;
use std::time::Instant;
use std::{env, hint};

use mork_core::world::block::MorkBlockTable;
use mork_core::world::hash::{OFFSET_BASIS, fnv1a_step};
use mork_core::world::light::{LightVolume, SIDE, block, sky};
use mork_core::world::shape::SolidShape;

mod around;

use around::chosen::maps;
use around::{Around, Kind, laid_at, neighbourhoods, table, table_numbers};

const USAGE: &str = "usage: oracle_light write FILE CHUNKS | time CHUNKS PASSES";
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

fn digest(bytes: impl IntoIterator<Item = u8>) -> i64 {
    bytes.into_iter().fold(OFFSET_BASIS, fnv1a_step) as i64
}

/// Of a voxel its block, whether it is opaque, and the ladder or the solid it is.
fn laid(volume: &LightVolume, v: usize) -> [u8; 4] {
    let [low, high] = volume.id(v).to_le_bytes();
    let shape = volume.ladder(v).map_or(0, |facing| 16 + facing.turns()) + volume.shape(v).map_or(0, SolidShape::code);
    [low, high, volume.opaque(v).into(), shape]
}

/// How many volumes have some of each in the centre chunk.
#[derive(Default, Debug)]
struct Met {
    /// Sky light that fell on its way, and block light.
    fallen_sky: usize,
    block: usize,
    /// That of a lamp in a chunk that touches the centre along an edge only.
    edge_lamp: usize,
    /// Open voxels that no light reaches.
    dark: usize,
}

impl Met {
    fn add(&mut self, around: &Around, volume: &LightVolume) {
        let centre = || {
            let along = || SIDE / 3..SIDE / 3 * 2;
            along().flat_map(move |y| along().flat_map(move |z| along().map(move |x| x + SIDE * (z + SIDE * y))))
        };
        let has = |is: &dyn Fn(usize) -> bool| usize::from(centre().any(is));
        let has_block = has(&|v| block(volume.light(v)) > 0);
        self.fallen_sky += has(&|v| (1..15).contains(&sky(volume.light(v))));
        self.block += has_block;
        self.edge_lamp += if around.is(Kind::EdgeLamp) { has_block } else { 0 };
        self.dark += has(&|v| !volume.opaque(v) && volume.light(v) == 0);
    }

    fn hold(&self, count: usize) -> Result<(), Box<dyn Error>> {
        eprintln!("in the centre chunk: {self:?}");
        if count < 1_000 {
            eprintln!("too few volumes ({count} < 1000) to judge the counts");
            return Ok(());
        }
        let least = count * 50 / 1_000;
        if [self.fallen_sky, self.block, self.edge_lamp, self.dark].into_iter().any(|is| is < least) {
            return Err(format!("fewer than {least} volumes have one of these in the centre chunk").into());
        }
        Ok(())
    }
}

fn write(file: &str, count: usize) -> Result<(), Box<dyn Error>> {
    let table = table()?;
    let (mut out, mut volume, mut met) = (table_numbers(&table), LightVolume::new(), Met::default());
    neighbourhoods(count, &table, |built, new_map, new_square, around| {
        out.extend([new_map, new_square].map(i64::from));
        if new_map {
            out.extend(built.ground.numbers());
        }
        if new_square {
            out.extend([built.seed as i64, built.square[0], built.square[1]]);
        }
        out.extend(around.numbers());
        out.push(digest(around.tops.iter().flat_map(|tops| tops.iter().flat_map(|top| top.to_le_bytes()))));
        out.push(digest(around.solid_tops.iter().flat_map(|top| top.to_le_bytes())));
        light(&around, &mut volume, &table);
        out.push(digest((0..VOXELS).flat_map(|v| laid(&volume, v))));
        out.push(digest((0..VOXELS).map(|v| volume.light(v))));
        met.add(&around, &volume);
    })?;
    met.hold(count)?;
    maps::write(file, out)
}

fn light(around: &Around, volume: &mut LightVolume, table: &MorkBlockTable) {
    around.begin(volume);
    around.lay(volume, table);
    volume.flood(table);
}

fn time(count: usize, passes: usize) -> Result<(), Box<dyn Error>> {
    let table = table()?;
    let mut all = Vec::with_capacity(count);
    neighbourhoods(count, &table, |_, _, _, around| all.push(around))?;
    let (mut volume, mut sum) = (LightVolume::new(), 0_u64);
    let mut samples = Vec::with_capacity(count * passes);
    for _ in 0..passes {
        for around in &all {
            let start = Instant::now();
            light(hint::black_box(around), &mut volume, &table);
            samples.push(start.elapsed().as_nanos());
            for v in [VOXELS / 2, VOXELS / 3, usize::try_from(sum % VOXELS as u64).unwrap_or(0)] {
                sum += laid_at(&volume, v) + (u64::from(volume.light(v)) << 24);
            }
        }
    }
    for sample in samples {
        println!("{sample}");
    }
    println!("sum {sum}");
    Ok(())
}
