//! The trial that drives the map's roads with the look study's car (task/car-on-roads, U-GFN24ANKBTKOWIWA, never
//! merged). The car, its driver and its physics are `look_drive`'s own files.
//!
//! ```text
//! cargo run --release --example look_roads -- slopes|climbs
//! ```
#![allow(clippy::pedantic, dead_code, reason = "a trial's tool, never merged")]
#![allow(clippy::duplicate_mod, clippy::unnecessary_cast, clippy::disallowed_methods, reason = "a trial's tool")]

#[path = "../look_drive/car.rs"]
mod look_car;

mod bake;
mod car;
#[path = "../look_drive/course.rs"]
mod course;
#[path = "../look_drive/ground.rs"]
mod ground;
mod single;
mod slopes;
mod trip;

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let word = |i: usize| words.get(i).map(String::as_str).unwrap_or_default();
    match word(0) {
        "slopes" => slopes::limits(),
        "climbs" => slopes::climbs(),
        _ => eprintln!("slopes | climbs"),
    }
}
