//! The trial that drives the map's roads with the look study's car (task/car-on-roads, U-GFN24ANKBTKOWIWA, never
//! merged). The car, its driver and its physics are `look_drive`'s own files.
//!
//! ```text
//! cargo run --release --example look_roads -- slopes|climbs
//! MORK_LOOK_MAP=1 cargo run --release --example look_roads -- <content>/look-map exact
//! ```
#![allow(clippy::pedantic, dead_code, reason = "a trial's tool, never merged")]
#![allow(clippy::duplicate_mod, clippy::unnecessary_cast, clippy::disallowed_methods, reason = "a trial's tool")]

#[path = "../look_drive/car.rs"]
mod look_car;

mod bake;
mod bend;
mod car;
mod choose;
#[path = "../look_drive/course.rs"]
mod course;
mod exact;
#[path = "../look_drive/ground.rs"]
mod ground;
mod map;
mod single;
mod slopes;
mod trip;

use std::path::Path;

use mork_core::content::SharedContent;
use mork_core::look_map;

/// Loads a built set and with it the map, which the generator's code takes from there.
fn load(content: &str) -> SharedContent {
    assert!(look_map::asked() == Some(false), "set MORK_LOOK_MAP=1");
    let shared = SharedContent::load(Path::new(content)).expect("the content loads");
    assert!(look_map::map().is_some(), "the content has a map");
    shared
}

/// The check of the bake on a few roads of each seed: those with a tunnel first, then by the dice.
fn exact_all() {
    let mut found = exact::Found::default();
    let mut checked = 0;
    for seed in map::SEEDS {
        let all = map::roads(seed);
        let mut dice = course::dice(seed);
        let mut chosen: Vec<&map::Road> = all.iter().filter(|r| r.tunnel()).take(3).collect();
        for _ in 0..3 {
            chosen.push(&all[(dice() * all.len() as f64) as usize]);
        }
        for road in chosen {
            let ground = map::ground(road, None);
            exact::check(road, &ground, 4000, &mut found);
            checked += 1;
        }
    }
    println!(
        "{checked} roads: {} points on the baked ground, the field there at most {:.2e} of a 256th of a voxel from \
         nought; {} voxel middles about the roads ({} at a tunnel), {} exactly on the surface, {} placed otherwise \
         than by look_map::solid",
        found.points, found.farthest, found.voxels, found.in_tunnel, found.on, found.differ
    );
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let word = |i: usize| words.get(i).map(String::as_str).unwrap_or_default();
    match word(0) {
        "slopes" => slopes::limits(),
        "climbs" => slopes::climbs(),
        "bend" => bend::run(word(1).parse().expect("a radius"), word(2).parse().expect("a speed")),
        content => {
            let _shared = load(content);
            match word(1) {
                "exact" => exact_all(),
                "choose" => print!("{}", choose::choose()),
                _ => eprintln!("slopes | climbs | <content> exact|choose"),
            }
        }
    }
}
