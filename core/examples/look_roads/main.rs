//! The trial that drives the map's roads with the look study's car (task/car-on-roads, U-GFN24ANKBTKOWIWA, never
//! merged). The car, its driver and its physics are `look_drive`'s own files.
//!
//! All of it again, from the repo's root (`<content>` is the built set `look-map`):
//!
//! ```text
//! cargo run --release -p mork-core --example look_roads -- slopes      # the limits; `climbs` beyond them
//! cargo run --release -p mork-core --example look_roads -- bend 116 20 # the driver on flat ground; 40 20 fails
//! export MORK_LOOK_MAP=1
//! R="cargo run --release -p mork-core --example look_roads -- <content>"
//! $R exact                                  # the baked ground against the field
//! $R choose                                 # chosen.tsv
//! $R drive own                              # each chosen road both ways, at its speed
//! LOOK_ROADS_GRIP=0.5 $R drive own          # with less grip
//! $R drive up                               # each kind one step up: asphalt 25, gravel 20, dirt 15 m/s
//! LOOK_ROADS_GRIP=0.5 $R drive asphalt 19   # the asphalt roads at a given speed
//! $R side "2 -3,2/-2,2"                     # what makes its sideways g, one cause taken away at a time
//! $R raised 2                               # one node raised by 0.5 m
//! $R twice 13                               # the same bits
//! $R look "2 1,-3/2,-3" on 1220 20          # a drive's ground about a place
//! ```
//!
//! `results.tsv` holds the `drive` tables and the summary lines of `side`.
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
mod fails;
#[path = "../look_drive/ground.rs"]
mod ground;
mod map;
mod onemass;
mod roads;
mod side;
mod single;
mod slopes;
mod trip;

use std::path::Path;

use mork_core::content::SharedContent;
use mork_core::look_map;

const CHOSEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/look_roads/chosen.tsv");

/// Loads a built set and with it the map, which the generator's code takes from there.
fn load(content: &str) -> SharedContent {
    assert!(look_map::asked() == Some(false), "set MORK_LOOK_MAP=1");
    let shared = SharedContent::load(Path::new(content)).expect("the content loads");
    assert!(look_map::map().is_some(), "the content has a map");
    shared
}

/// The check of the bake on every chosen road.
fn exact_all(roads: &[map::Road]) {
    let mut found = exact::Found::default();
    for road in roads {
        exact::check(road, &map::ground(road, None), 4000, &mut found);
    }
    println!(
        "{} roads: {} points on the baked ground, the field there at most {:.2e} of a 256th of a voxel from nought; {} \
         voxel middles about the roads ({} at a tunnel), {} exactly on the surface, {} placed otherwise than by \
         look_map::solid",
        roads.len(),
        found.points,
        found.farthest,
        found.voxels,
        found.in_tunnel,
        found.on,
        found.differ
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
            let table = || std::fs::read_to_string(CHOSEN).expect("the table of chosen roads");
            // A road by its place in the table, or by its seed and squares as a row names it.
            let one = |name: &str| {
                let roads = choose::chosen(&table());
                match name.parse::<usize>() {
                    Ok(i) => roads[i].clone(),
                    Err(_) => roads.into_iter().find(|r| r.name() == name).expect("a chosen road"),
                }
            };
            match word(1) {
                "exact" => exact_all(&choose::chosen(&table())),
                "choose" => print!("{}", choose::choose()),
                // The chosen roads at their kinds' speeds or one step up, or the asphalt ones at a given speed.
                "drive" => {
                    let roads = choose::chosen(&table());
                    print!(
                        "{}",
                        roads::all(&roads, |kind| match word(2) {
                            "own" => Some(slopes::KINDS[kind].2),
                            "up" => Some(if kind == 0 { 25.0 } else { slopes::KINDS[kind - 1].2 }),
                            "asphalt" => (kind == 0).then(|| word(3).parse().expect("a speed")),
                            _ => panic!("own, up or asphalt <speed>"),
                        })
                    );
                }
                "side" => side::run(&one(word(2))),
                "raised" => fails::raised(&one(word(2))),
                "twice" => fails::twice(&one(word(2))),
                // The ground about a place of one drive: the road's place in the table, its way, the metres along.
                "look" => {
                    let road = one(word(2));
                    let ground = std::sync::Arc::new(map::ground(&road, None));
                    let speed = slopes::KINDS[road.kind].2;
                    let (course, trip, _) = roads::drive_one(&road, &ground, word(3) == "back", speed);
                    let at: f64 = word(4).parse().expect("metres");
                    print!("{}", roads::look(&road, &ground, &course, &trip, at, word(5).parse().unwrap_or(6.0)));
                }
                _ => eprintln!("slopes | climbs | bend | <content> exact|choose|drive|side|raised|twice|look"),
            }
        }
    }
}
