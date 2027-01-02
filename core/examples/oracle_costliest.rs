//! The costliest squares of the map (`core/src/world/map/costliest.rs`) without their lone buildings, for the port to
//! Blood: `write FILE SQUARES` writes the first of them, each its map, its seed and where it lies, and `time SQUARES
//! PASSES` prints the nanoseconds the list of each took in each pass, and a sum of what the ground comes to in them.
//!
//! The library has them only with `test-hooks`, where it counts its work, and they are timed as it ships. So their file
//! is compiled here once more.

#![allow(clippy::cast_possible_wrap, reason = "seeds are written as they lie")]
#![allow(
    unused_imports,
    dead_code,
    clippy::cast_possible_truncation,
    reason = "the squares' own file names what it does from inside the library"
)]

use std::env;
use std::error::Error;
use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

use mork_core::world;
use mork_core::world::buildings::CompiledLibrary;
use mork_core::world::map::{
    Builder, Centre, Country, Crossroads, Layers, List, LoneKinds, MAX_LONE_DENSITY, MAX_LONE_SIDE, Map, Past,
    PlaceKind, Places, Q, Road, SQUARE, Spacing, Square, Start, WayCosts,
};

#[path = "../src/world/map/costliest.rs"]
mod costliest;
mod maps;

mod movement {
    pub mod facets {
        /// The library has the walk limit that the squares' file names for its tests only. No list goes by it but where
        /// lone buildings stand.
        pub struct Limit;

        impl Limit {
            pub const FIFTY_DEGREES: mork_core::movement::facets::Limit = mork_core::movement::facets::Limit::LEVEL;
        }
    }
}

/// What the squares' file orders by the kinds of work that the library counts. Nothing is counted here.
struct Counts {
    places: u32,
    way_lands: u32,
    cut_lands: u32,
    wall_lands: u32,
    cover_lands: u32,
    lone_lands: u32,
    nodes_shaped: u32,
    nodes_looked: u32,
    search_steps: u32,
    links_looked: u32,
    link_tests: u32,
    reserve_tests: u32,
    heights_held: u32,
    third_places: u32,
    main_road_work: u32,
    chord_lands: u32,
}

const USAGE: &str = "usage: oracle_costliest write FILE SQUARES | time SQUARES PASSES";

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [what, first, second] = args.as_slice() else { return Err(USAGE.into()) };
    match what.as_str() {
        "write" => write(first, second.parse()?),
        "time" => time(first.parse()?, second.parse()?),
        _ => Err(USAGE.into()),
    }
}

type Squares = Vec<(Map, u64, Square)>;

/// The maps, without the lone buildings, whose port is a later piece.
fn squares(count: usize) -> Result<Squares, Box<dyn Error>> {
    let cases = costliest::CASES.get(..count).ok_or("there are not so many squares")?;
    Ok(cases
        .iter()
        .map(|case| {
            let mut map = case.content.map();
            map.buildings = Arc::new(CompiledLibrary::default());
            map.lone = None;
            (map, case.seed, case.square)
        })
        .collect())
}

fn write(file: &str, count: usize) -> Result<(), Box<dyn Error>> {
    let numbers = squares(count)?.into_iter().flat_map(|(map, seed, square)| {
        let mut out = maps::Ground { map, rock: 1, subsoil_depth: 0 }.numbers();
        out.extend([seed as i64, square[0], square[1]]);
        out
    });
    maps::write(file, numbers)
}

fn time(count: usize, passes: usize) -> Result<(), Box<dyn Error>> {
    let (mut builder, mut list) = (Builder::new(), List::new());
    let squares = squares(count)?;
    let mut samples = Vec::with_capacity(count * passes);
    let mut sum = 0_i64;
    for pass in 0..passes {
        for (map, seed, square) in &squares {
            let start = Instant::now();
            let past = builder.build_with_past(black_box(map), *seed, *square, &mut list);
            samples.push(start.elapsed().as_nanos());
            if pass == 0 {
                sum = sum.wrapping_add(ground(map, (*seed, *square), &list, &past));
            }
        }
    }
    for sample in samples {
        println!("{sample}");
    }
    println!("sum {sum}");
    Ok(())
}

/// The heights and the depths down to 64 voxels under them, each 32 voxels of the square and a node past two sides.
fn ground(map: &Map, (seed, square): (u64, Square), list: &List, past: &Past) -> i64 {
    let corner = square.map(|n| n * SQUARE);
    (0..=SQUARE / 32)
        .flat_map(|z| (-1..=SQUARE / 32 + 1).map(move |x| ((x * 32).clamp(-4, SQUARE + 4), z * 32)))
        .map(|(x, z)| {
            let foot = past.roads().foot(list, map, seed, corner[0] + x, corner[1] + z);
            let top = foot.ground.div_euclid(Q);
            foot.ground + (top - 64..top).step_by(4).map(|y| foot.depth(y)).sum::<i64>()
        })
        .fold(0, |sum: i64, foot| sum.wrapping_mul(31).wrapping_add(foot))
}
