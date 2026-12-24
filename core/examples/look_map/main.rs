//! The map walk's tool (task/map-walk, never merged), over the content of a built set:
//!
//! ```text
//! MORK_LOOK_MAP=1    cargo run --release --example look_map -- <content>/look-map spots client/look/map-spots.txt [shots]
//! MORK_LOOK_MAP=wide cargo run --release --example look_map -- <content>/look-map spots client/look/map-spots-wide.txt
//! MORK_LOOK_MAP=1    cargo run --release --example look_map -- <content>/look-map ground
//! MORK_LOOK_MAP=1    cargo run --release --example look_map -- <content>/look-map walk
//! ```
//!
//! `spots` searches the squares round the start for what `play.sh map <where>` goes to. `ground` holds the generated
//! chunks against the field worked out from `List::foot`, apart from the generator. `walk` walks the roads with the
//! core's own step.
#![allow(clippy::pedantic, reason = "a trial's tool, never merged")]

mod checks;
mod spots;

use std::path::Path;

use mork_core::content::SharedContent;
use mork_core::look_map;
use mork_core::world::map::Square;
use mork_core::world::map::trial::Route;

/// The terrain seed of `content/local/server.ts`, which `play.sh`'s server takes.
pub const SEED: u64 = 1_618_033_988_749;
/// The countries and the places as the map orders them: by name.
pub const COUNTRIES: [&str; 5] = ["crags", "farmland", "gullies", "mountains", "hills"];
pub const ROADS: [&str; 3] = ["asphalt", "gravel", "dirt"];

/// A place of a square.
#[derive(Clone, Copy)]
pub struct Place {
    pub square: Square,
    /// Voxels.
    pub at: [f64; 2],
    pub radius: i64,
}

impl Place {
    pub fn name(&self) -> &'static str {
        match self.radius {
            256 => "town",
            112 => "village",
            48 => "farm",
            _ => "crossroads",
        }
    }
}

/// A point of a road's middle.
#[derive(Clone, Copy)]
pub struct Point {
    /// x and z in voxels, the road's height in voxels.
    pub at: [f64; 2],
    pub height: f64,
    pub tunnel: bool,
    /// How far along the road from its first end, in voxels.
    pub along: f64,
}

#[derive(Clone)]
pub struct Road {
    pub kind: usize,
    pub ends: [Square; 2],
    pub points: Vec<Point>,
}

impl Road {
    fn of(route: &Route) -> Self {
        let mut along = 0.0;
        let mut last: Option<[f64; 2]> = None;
        let points = route
            .points
            .iter()
            .map(|&(at, height, tunnel)| {
                let at = at.map(|c| c as f64 / 256.0);
                along += last.map_or(0.0, |l| (at[0] - l[0]).hypot(at[1] - l[1]));
                last = Some(at);
                Point { at, height: height as f64 / 256.0, tunnel, along }
            })
            .collect();
        Self { kind: route.kind, ends: route.ends, points }
    }

    pub fn length(&self) -> f64 {
        self.points.last().map_or(0.0, |p| p.along)
    }

    /// The index of the first point at least `along` voxels down the road.
    pub fn at(&self, along: f64) -> usize {
        self.points.partition_point(|p| p.along < along).min(self.points.len() - 1)
    }
}

/// What the squares within `reach` of the start's hold.
pub struct Land {
    pub places: Vec<Place>,
    pub roads: Vec<Road>,
}

impl Land {
    pub fn read(reach: i64) -> Self {
        let mut places = Vec::new();
        let mut roads: Vec<Road> = Vec::new();
        for z in -reach..=reach {
            for x in -reach..=reach {
                let built = look_map::square(SEED, [x, z]);
                if let Some(place) = built.list.own_place() {
                    places.push(Place {
                        square: [x, z],
                        at: place.at.map(|c| c as f64),
                        radius: place.level_radius,
                    });
                }
                for route in built.list.routes() {
                    if !roads.iter().any(|r| r.ends == route.ends) {
                        roads.push(Road::of(&route));
                    }
                }
            }
        }
        // A road is told by the ends of the link it follows: keep those whose two places were read.
        let has = |s: Square| places.iter().any(|p| p.square == s);
        roads.retain(|r| has(r.ends[0]) && has(r.ends[1]));
        Self { places, roads }
    }

    pub fn place(&self, square: Square) -> Place {
        *self.places.iter().find(|p| p.square == square).expect("a kept road's places were read")
    }

    /// The place at a road's first point and the one at its last.
    pub fn ends(&self, road: &Road) -> [Place; 2] {
        let [a, b] = road.ends.map(|s| self.place(s));
        let first = road.points[0].at;
        let off = |p: Place| (p.at[0] - first[0]).hypot(p.at[1] - first[1]);
        if off(a) <= off(b) { [a, b] } else { [b, a] }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [content, what, rest @ ..] = args.as_slice() else { panic!("look_map <content> spots|ground|walk ..") };
    assert!(look_map::asked().is_some(), "set MORK_LOOK_MAP");
    let shared = SharedContent::load(Path::new(content)).expect("the content loads");
    assert!(look_map::map().is_some(), "the content has a map");
    match what.as_str() {
        "spots" => spots::write(&rest[0], rest.get(1).map(String::as_str)),
        "ground" => checks::ground(&shared),
        "walk" => checks::walk(&shared),
        // The top block of each column about a spot, a letter a block's id.
        "probe" => {
            let [x, z]: [i32; 2] = [0, 1].map(|i| rest[i].parse().expect("a voxel"));
            let worldgen = shared.worldgen();
            println!("{:?}", shared.names());
            for dz in -10..=10 {
                let row: String = (-24..=24)
                    .map(|dx| {
                        let (px, pz) = (x + dx, z + dz);
                        let v = mork_core::world::coords::VoxelPos::new(px, look_map::surface(SEED, px, pz), pz);
                        let id = u16::from(mork_core::world::worldgen::block_at(&worldgen, SEED, v));
                        char::from_digit(u32::from(id), 36).unwrap_or('?')
                    })
                    .collect();
                println!("{row}");
            }
        }
        other => panic!("spots, ground or walk, not {other}"),
    }
}
