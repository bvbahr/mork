//! The trial's checks of the trees and rocks (task/woods-and-rocks, never merged), over the content of a built set:
//!
//! ```text
//! MORK_LOOK_MAP=1 cargo run --release --example look_plants -- <content>/look-map check
//! MORK_LOOK_MAP=1 cargo run --release --example look_plants -- <content>/look-map woods
//! MORK_LOOK_MAP=1 cargo run --release --example look_plants -- <content>/look-map boughs <plants.bin>
//! MORK_LOOK_MAP=1 cargo run --release --example look_plants -- <content>/look-map at <x> <z>
//! ```
//!
//! `check` holds the rule's promises against distances measured apart from it, and counts plants a hectare.
//! `woods` counts the hills' wood under other numbers. `boughs` counts how often boughs alone hide a person on a
//! slope, with the crowns as the models have them and lifted. `like`, `plan` and `edges` find and dump what the
//! trial's pictures are made of. `at` prints what stands about a spot.
#![allow(clippy::pedantic, clippy::float_arithmetic, reason = "a trial's tool, never merged")]

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering::Relaxed};

use mork_core::content::SharedContent;
use mork_core::look_map;
use mork_core::world::map::plants::{CELL, FIRST_WOODS, PLANT_KINDS, PlantKind, Plant, WOODS, Woods, rise, wood};
use mork_core::world::map::{Builder, List, Map, SQUARE, Square};

/// The seed `play.sh`'s server takes; `dense` asks others too, as the design's counts did.
static SEED_NOW: AtomicU64 = AtomicU64::new(1_618_033_988_749);
/// Half way between open and full, or what `UNDER` says of 256.
static UNDER: AtomicI64 = AtomicI64::new(128);

fn seed() -> u64 {
    SEED_NOW.load(Relaxed)
}

const NAMES: [&str; 5] = ["crags", "farmland", "gullies", "mountains", "hills"];
const CELLS: i64 = SQUARE / CELL;

fn map() -> &'static Map {
    look_map::map().expect("installed")
}

fn country_at(x: i64, z: i64) -> usize {
    map().country(seed(), x, z).nearest
}

fn plants_of(list: &List, numbers: &Woods, square: Square) -> Vec<([i64; 2], Plant)> {
    let mut out = Vec::new();
    let low = square.map(|n| n * CELLS);
    for dz in 0..CELLS {
        for dx in 0..CELLS {
            let cell = [low[0] + dx, low[1] + dz];
            if let Some(plant) = list.plant(map(), seed(), numbers, cell) {
                out.push((cell, plant));
            }
        }
    }
    out
}

fn spot(plant: &Plant) -> [f64; 2] {
    plant.at.map(|c| c as f64 / 256.0)
}

/// `square`'s list, built anew.
fn built(square: Square) -> Box<List> {
    let mut list = Box::new(List::new());
    let mut builder = Box::new(Builder::new());
    builder.build(map(), seed(), square, &mut list);
    list
}

/// Two squares of each country, those nearest to the start whose middle and four quarters are of it.
fn squares() -> Vec<(usize, Square)> {
    let mut found: BTreeMap<usize, Vec<Square>> = BTreeMap::new();
    let mut all: Vec<Square> = (-12..=12).flat_map(|z| (-12..=12).map(move |x| [x, z])).collect();
    all.sort_by_key(|[x, z]| (x * x + z * z, *x, *z));
    for square in all {
        let of = |fx: i64, fz: i64| country_at(square[0] * SQUARE + fx * SQUARE / 4, square[1] * SQUARE + fz * SQUARE / 4);
        let middle = of(2, 2);
        if [(1, 1), (3, 1), (1, 3), (3, 3)].into_iter().all(|(x, z)| of(x, z) == middle) {
            let list = found.entry(middle).or_default();
            if list.len() < 2 {
                list.push(square);
            }
        }
    }
    found.into_iter().flat_map(|(c, s)| s.into_iter().map(move |s| (c, s))).collect()
}

/// How far `p` lies from the segment `a` to `b`, and the share of the way along it the nearest point is.
fn off_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> (f64, f64) {
    let d = [b[0] - a[0], b[1] - a[1]];
    let long = d[0] * d[0] + d[1] * d[1];
    let t = if long == 0.0 { 0.0 } else { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / long).clamp(0.0, 1.0) };
    ((p[0] - a[0] - t * d[0]).hypot(p[1] - a[1] - t * d[1]), t)
}

/// What a square and the eight round it have that a plant keeps off.
#[derive(Default)]
struct Around {
    /// Segments of treads: the two ends, the half width, and how far inside a tunnel each end is.
    treads: Vec<([f64; 2], [f64; 2], f64, [f64; 2])>,
    places: Vec<([f64; 2], f64)>,
    walls: Vec<([f64; 2], [f64; 2])>,
}

fn built_round(square: Square) -> Around {
    let mut out = Around::default();
    for dz in -1..=1 {
        for dx in -1..=1 {
            let near = [square[0] + dx, square[1] + dz];
            let list = built(near);
            if let Some(place) = list.own_place() {
                out.places.push((place.at.map(|c| c as f64), place.level_radius as f64));
            }
            for lone in list.lone_buildings(map()) {
                let low = lone.at.map(|c| c as f64);
                out.walls.push((low, [0, 1].map(|i| low[i] + lone.sides[i] as f64)));
            }
            for route in list.routes() {
                let points: Vec<([f64; 2], bool)> =
                    route.points.iter().map(|&(at, _, t)| (at.map(|c| c as f64 / 256.0), t)).collect();
                // How far into its tunnel each point is, along the road's straight line as the rule measures it,
                // from the first and last points of the run of tunnel points it lies in.
                let ends = [points[0].0, points[points.len() - 1].0];
                let axis = [ends[1][0] - ends[0][0], ends[1][1] - ends[0][1]];
                let long = axis[0].hypot(axis[1]);
                let along = |p: [f64; 2]| ((p[0] - ends[0][0]) * axis[0] + (p[1] - ends[0][1]) * axis[1]) / long;
                let mut inside = vec![0.0f64; points.len()];
                let mut i = 0;
                while i < points.len() {
                    if !points[i].1 {
                        i += 1;
                        continue;
                    }
                    let j = (i..points.len()).take_while(|&k| points[k].1).last().unwrap_or(i);
                    for k in i..=j {
                        inside[k] = (along(points[k].0) - along(points[i].0)).min(along(points[j].0) - along(points[k].0));
                    }
                    i = j + 1;
                }
                let half = map().roads[route.kind].half_width as f64;
                for i in 1..points.len() {
                    out.treads.push((points[i - 1].0, points[i].0, half, [inside[i - 1], inside[i]]));
                }
            }
        }
    }
    out
}

/// The least a plant is off what it keeps off, less what it has to be, in voxels: below nothing is a fault.
fn margins(built: &Around,p: [f64; 2], large: bool) -> [f64; 3] {
    let keep = if large { 11.0 } else { 9.0 };
    let mut least = [f64::INFINITY; 3];
    for &(a, b, half, inside) in &built.treads {
        if (a[0] - p[0]).abs() > 64.0 || (a[1] - p[1]).abs() > 64.0 {
            continue;
        }
        let (off, t) = off_segment(p, a, b);
        // Within 12 m of its mouths a tunnel counts as road; farther in the ground over it is free.
        if inside[0] + t * (inside[1] - inside[0]) > 24.0 + 2.0 {
            continue;
        }
        least[0] = least[0].min(off - half - keep);
    }
    for &(at, radius) in &built.places {
        least[1] = least[1].min((p[0] - at[0]).hypot(p[1] - at[1]) - radius - keep);
    }
    for &(low, high) in &built.walls {
        let [dx, dz] = [0, 1].map(|i| (low[i] - p[i]).max(p[i] - high[i]).max(0.0));
        least[2] = least[2].min(dx.hypot(dz) - keep);
    }
    least
}

fn check() {
    let squares = squares();
    println!("squares: {:?}", squares.iter().map(|(c, s)| (NAMES[*c], *s)).collect::<Vec<_>>());
    let (mut pairs, mut close, mut large_pairs) = (0u64, 0u64, 0u64);
    let mut worst = [f64::INFINITY; 3];
    let mut faults = [0u64; 3];
    let mut checked = 0u64;
    let mut least_pair = [f64::INFINITY; 2];
    for &(_, square) in &squares {
        let list = built(square);
        let plants = plants_of(&list, &WOODS, square);
        // The plants of the eight squares round it, near its border, for the pairs that cross it.
        let mut all: HashMap<[i64; 2], Plant> = plants.iter().cloned().collect();
        let low = square.map(|n| n * CELLS);
        for dz in -1..=1 {
            for dx in -1..=1 {
                if (dx, dz) == (0, 0) {
                    continue;
                }
                let near = [square[0] + dx, square[1] + dz];
                let other = built(near);
                for i in -1..=CELLS {
                    for j in -1..=CELLS {
                        let cell = [low[0] + i, low[1] + j];
                        let inside = |c: i64, n: i64| c.div_euclid(CELLS) == n;
                        if inside(cell[0], near[0])
                            && inside(cell[1], near[1])
                            && let Some(p) = other.plant(map(), seed(), &WOODS, cell)
                        {
                            all.insert(cell, p);
                        }
                    }
                }
            }
        }
        for (cell, plant) in &plants {
            for dz in -2..=2i64 {
                for dx in -2..=2i64 {
                    if (dx, dz) == (0, 0) {
                        continue;
                    }
                    let Some(other) = all.get(&[cell[0] + dx, cell[1] + dz]) else { continue };
                    let (a, b) = (spot(plant), spot(other));
                    let off = (a[0] - b[0]).hypot(a[1] - b[1]);
                    let large = plant.large || other.large;
                    let least = if large { 8.0 } else { 4.0 };
                    pairs += 1;
                    large_pairs += u64::from(large);
                    least_pair[usize::from(large)] = least_pair[usize::from(large)].min(off);
                    close += u64::from(off < least);
                }
            }
        }
        let round = built_round(square);
        for (_, plant) in &plants {
            let m = margins(&round, spot(plant), plant.large);
            for i in 0..3 {
                worst[i] = worst[i].min(m[i]);
                // A quarter of a voxel for a road's points, which lie a metre apart.
                faults[i] += u64::from(m[i] < if i == 0 { -0.25 } else { -0.001 });
            }
            checked += 1;
        }
    }
    println!(
        "distances: {pairs} pairs of near plants ({large_pairs} with a large one), {close} too near; nearest \
         small pair {:.2} m, with a large one {:.2} m",
        least_pair[0] / 2.0,
        least_pair[1] / 2.0
    );
    println!(
        "keeping off: {checked} plants; faults by tread {}, place {}, walls {}; least spare {:.2}, {:.2}, {:.2} m",
        faults[0],
        faults[1],
        faults[2],
        worst[0] / 2.0,
        worst[1] / 2.0,
        worst[2] / 2.0
    );
    corners();
    densities();
}

/// One cell asked alone, of a list built for it alone, against the same cell with its column, of another list, at
/// the corners of squares and of regions.
fn corners() {
    let (mut cells, mut differ, mut plants) = (0, 0, 0);
    let spots = [[0, 0], [1, 0], [0, 1], [-1, -1], [4, 4], [-4, 4], [8, -4], [1, -8]];
    for [sx, sz] in spots {
        // The four columns that meet at the corner of the four squares.
        for [qx, qz] in [[0, 0], [-1, 0], [0, -1], [-1, -1]] {
            let square = [sx + qx, sz + qz];
            let column = [sx * SQUARE / 16 + qx, sz * SQUARE / 16 + qz];
            let with = built(square).column_plants(map(), seed(), &WOODS, column);
            for i in 0..4 {
                let cell = [column[0] * 2 + i as i64 % 2, column[1] * 2 + i as i64 / 2];
                let alone = built(square).plant(map(), seed(), &WOODS, cell);
                cells += 1;
                differ += u32::from(alone != with[i]);
                plants += u32::from(alone.is_some());
            }
        }
    }
    println!("cell alone against its column: {cells} cells at corners of squares and regions, {plants} with a plant, {differ} differ");
}

#[derive(Default, Clone, Copy)]
struct Tally {
    cells: [u64; 2],
    trees: [u64; 2],
    small: [u64; 2],
    large: [u64; 2],
    /// Trees under and over 100 m of height, and their cells, for the mountains.
    high: [u64; 2],
    high_cells: [u64; 2],
}

fn tally(numbers: &Woods, squares: &[Square]) -> [Tally; 5] {
    let mut out = [Tally::default(); 5];
    for &square in squares {
        let list = built(square);
        let low = square.map(|n| n * CELLS);
        for dz in 0..CELLS {
            for dx in 0..CELLS {
                let cell = [low[0] + dx, low[1] + dz];
                let [x, z] = [0, 1].map(|i| cell[i] * CELL + CELL / 2);
                let country = country_at(x, z);
                let (_, g) = map().grows(seed(), &numbers.grow, x, z);
                // Where the rule wants a wood: from half way between open and full.
                let under = usize::from(wood(seed(), x, z) >= g.edge * 256 + UNDER.load(Relaxed) * 8);
                let t = &mut out[country];
                t.cells[under] += 1;
                let above = if country == 3 {
                    let foot = list.foot(map(), seed(), x, z).ground;
                    usize::from(foot >= 200 * 256)
                } else {
                    0
                };
                t.high_cells[above] += 1;
                if let Some(p) = list.plant(map(), seed(), numbers, cell) {
                    if p.kind.is_tree() {
                        t.trees[under] += 1;
                        t.high[above] += 1;
                    } else if p.large {
                        t.large[under] += 1;
                    } else {
                        t.small[under] += 1;
                    }
                }
            }
        }
    }
    out
}

/// Squares spread over 40 km, for the counts.
fn spread(of_country: Option<usize>, each: usize) -> Vec<Square> {
    let mut found = [0; 5];
    let mut out = Vec::new();
    for z in -8..=8i64 {
        for x in -8..=8i64 {
            let square = [x * 3 + z.rem_euclid(3), z * 3];
            let c = country_at(square[0] * SQUARE + SQUARE / 2, square[1] * SQUARE + SQUARE / 2);
            if of_country.is_none_or(|want| want == c) && found[c] < each {
                found[c] += 1;
                out.push(square);
            }
        }
    }
    out
}

/// A hectare is 100 cells of 4 m by 4 m, 625 of them.
const CELLS_A_HECTARE: f64 = 625.0;

fn per_ha(n: u64, cells: u64) -> f64 {
    n as f64 / (cells.max(1) as f64 / CELLS_A_HECTARE)
}

fn densities() {
    let squares = spread(None, 8);
    for (name, woods) in [("first round", &FIRST_WOODS), ("second round", &WOODS)] {
        println!("{name}, densities over {} squares:", squares.len());
        densities_of(woods, &squares);
    }
}

fn densities_of(woods: &Woods, squares: &[Square]) {
    for (c, t) in tally(woods, squares).iter().enumerate() {
        let all = t.cells[0] + t.cells[1];
        println!(
            "  {:9} {:6.0} ha, under wood {:2.0} %; trees/ha inside {:3.0}, outside {:4.1}, over all {:3.0}; rocks/ha \
             small {:4.1} large {:4.1} (inside {:4.1}, outside {:4.1})",
            NAMES[c],
            all as f64 / CELLS_A_HECTARE,
            100.0 * t.cells[1] as f64 / all as f64,
            per_ha(t.trees[1], t.cells[1]),
            per_ha(t.trees[0], t.cells[0]),
            per_ha(t.trees[0] + t.trees[1], all),
            per_ha(t.small[0] + t.small[1], all),
            per_ha(t.large[0] + t.large[1], all),
            per_ha(t.small[1] + t.large[1], t.cells[1]),
            per_ha(t.small[0] + t.large[0], t.cells[0]),
        );
        if c == 3 {
            println!(
                "            below 100 m {:.0} trees/ha over all, above {:.0}",
                per_ha(t.high[0], t.high_cells[0]),
                per_ha(t.high[1], t.high_cells[1])
            );
        }
    }
}

/// The hills' wood with the threshold and the chance inside moved.
fn woods() {
    let squares = spread(Some(4), 8);
    for (edge, thick) in [(112, 235), (139, 235), (142, 235), (112, 115), (112, 106), (112, 100)] {
        let mut numbers = WOODS;
        (numbers.grow[4].edge, numbers.grow[4].thick) = (edge, thick);
        let t = tally(&numbers, &squares)[4];
        println!(
            "edge {edge} thick {thick}: under wood {:.0} %, trees/ha inside {:.0}",
            100.0 * t.cells[1] as f64 / (t.cells[0] + t.cells[1]) as f64,
            per_ha(t.trees[1], t.cells[1])
        );
    }
}

/// What stands within 40 m of a spot, by kind.
fn at(x: i64, z: i64) {
    let mut kinds = BTreeMap::new();
    for dz in -10..=10 {
        for dx in -10..=10 {
            let cell = [x.div_euclid(CELL) + dx, z.div_euclid(CELL) + dz];
            let square = cell.map(|c| c.div_euclid(CELLS));
            if let Some(p) = built(square).plant(map(), seed(), &WOODS, cell) {
                *kinds.entry(format!("{:?}", p.kind)).or_insert(0) += 1;
                let [px, pz] = spot(&p);
                if (px - x as f64).hypot(pz - z as f64) < 40.0 {
                    let road = built(square)
                        .nearest_road(px.round() as i64, pz.round() as i64, 120)
                        .map(|near| near.away as f64 / 512.0);
                    println!(
                        "  {:?} at {:.1} {:.1}, height {:.2} m, {road:.1?} m from a road's middle",
                        p.kind,
                        px,
                        pz,
                        p.height as f64 / 512.0
                    );
                }
            }
        }
    }
    let list = built([x, z].map(|c| c.div_euclid(SQUARE)));
    let height = list.foot(map(), seed(), x, z).ground as f64 / 512.0;
    println!("{x} {z}: {} at {height:.1} m, {kinds:?}", NAMES[country_at(x, z)]);
    for lone in list.lone_buildings(map()) {
        if (lone.at[0] - x).abs() < 120 && (lone.at[1] - z).abs() < 120 {
            println!("  a lone building from {:?}, sides {:?}, door side {}", lone.at, lone.sides, lone.door);
        }
    }
    if let Some(near) = list.nearest_road(x, z, 120) {
        println!("  a road {:.1} m away", near.away as f64 / 512.0);
    }
}

/// The ground's height at a place in voxels, in metres.
fn height(x: f64, z: f64) -> f64 {
    let [x, z] = [x.round() as i64, z.round() as i64];
    built([x, z].map(|c| c.div_euclid(SQUARE))).foot(map(), seed(), x, z).ground as f64 / 512.0
}

/// The lab's `shot` lines for `file`'s lines of `name x z heading [aim] [up]`: from eye height at a place in voxels,
/// along the heading in degrees, at the ground `aim` metres ahead plus eye height (20 where none is given), the eye
/// `up` metres higher (0).
fn shots(file: &str, folder: &str) {
    for line in std::fs::read_to_string(file).expect("the list is read").lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some((name, numbers)) = words.split_first() else { continue };
        let numbers: Vec<f64> = numbers.iter().map(|n| n.parse().expect("a number")).collect();
        let (x, z, heading) = (numbers[0], numbers[1], numbers[2].to_radians());
        let aim = numbers.get(3).copied().unwrap_or(20.0);
        let up = numbers.get(4).copied().unwrap_or(0.0);
        let ahead = [x + 2.0 * aim * heading.sin(), z + 2.0 * aim * heading.cos()];
        println!(
            "shot {folder}/{name}.png {:.2} {:.2} {:.2} {:.2} {:.2} {:.2}",
            x / 2.0,
            height(x, z) + 1.6 + up,
            z / 2.0,
            ahead[0] / 2.0,
            height(ahead[0], ahead[1]) + 1.6,
            ahead[1] / 2.0
        );
    }
}

/// Chances for the checks' places: the same each run.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn under(&mut self, n: i64) -> i64 {
        (self.next() % n as u64) as i64
    }
}

/// The lists, ground and plants asked for so far. Spots here are metres, `[x, z]`.
#[derive(Default)]
struct Land {
    lists: HashMap<Square, Box<List>>,
    nodes: HashMap<[i64; 2], i64>,
    plants: HashMap<[i64; 2], Option<Plant>>,
    /// Whether the plants asked for are the first round's.
    first: bool,
}

impl Land {
    fn list(&mut self, square: Square) -> &List {
        self.lists.entry(square).or_insert_with(|| built(square))
    }

    /// The ground's height, metres, on the facet the spot lies on.
    fn ground(&mut self, [x, z]: [f64; 2]) -> f64 {
        let (vx, vz) = (x * 2.0, z * 2.0);
        let [nx, nz] = [vx, vz].map(|v| (v / 4.0).floor() as i64 * 4);
        let (f, g) = (vx - nx as f64, vz - nz as f64);
        let mut node = |dx: i64, dz: i64| {
            let at = [nx + dx * 4, nz + dz * 4];
            if let Some(&height) = self.nodes.get(&at) {
                return height as f64 / 512.0;
            }
            let height = self.list(at.map(|c| c.div_euclid(SQUARE))).foot(map(), seed(), at[0], at[1]).ground;
            self.nodes.insert(at, height);
            height as f64 / 512.0
        };
        let (a, c) = (node(0, 0), node(1, 1));
        let (b, first, second) = if f >= g { (node(1, 0), f, g) } else { (node(0, 1), g, f) };
        a + ((b - a) * first + (c - b) * second) / 4.0
    }

    fn plant(&mut self, cell: [i64; 2]) -> Option<Plant> {
        if let Some(&plant) = self.plants.get(&cell) {
            return plant;
        }
        let square = cell.map(|c| c.div_euclid(CELLS));
        let woods = if self.first { &FIRST_WOODS } else { &WOODS };
        let plant = self.list(square).plant(map(), seed(), woods, cell);
        self.plants.insert(cell, plant);
        plant
    }
}

/// A kind's full model as plants.bin holds it, and what the client reads from it.
struct Model {
    /// Its triangles in metres about its foot, and whether each is of a bough.
    triangles: Vec<([[f64; 3]; 3], bool)>,
    /// The lowest height of its boughs, and how far they and all of it go from its axis.
    crown: f64,
    boughs: f64,
    reach: f64,
}

fn models(path: &str) -> Vec<Model> {
    let bytes = std::fs::read(path).expect("plants.bin is read");
    let floats: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    let [vertices, bones, poses, placed] = [0, 1, 2, 3].map(|i| floats[i] as usize);
    let figures = &floats[4 + vertices * 14 + bones * poses * 12..];
    let mut out: Vec<Model> =
        (0..PLANT_KINDS).map(|_| Model { triangles: Vec::new(), crown: f64::INFINITY, boughs: 0.0, reach: 0.0 }).collect();
    for figure in figures.chunks_exact(9).take(placed) {
        let [first, count, kind, form] = [figure[0], figure[1], figure[3], figure[4]].map(|n| n as usize);
        if form != 0 {
            continue;
        }
        let model = &mut out[kind];
        for t in 0..count / 3 {
            let mut points = [[0.0; 3]; 3];
            let mut bough = false;
            for (i, point) in points.iter_mut().enumerate() {
                let v = &floats[4 + (first + t * 3 + i) * 14..][..14];
                *point = [f64::from(v[0]), f64::from(v[1]), f64::from(v[2])];
                let away = point[0].hypot(point[2]);
                model.reach = model.reach.max(away);
                if v[1] > 1.0 && (v[7] > v[6] || away > 0.5) {
                    bough = true;
                    model.crown = model.crown.min(point[1]);
                    model.boughs = model.boughs.max(away);
                }
            }
            model.triangles.push((points, bough));
        }
    }
    out
}

const TREES: [PlantKind; 8] = [
    PlantKind::PineLow,
    PlantKind::PineMid,
    PlantKind::PineTall,
    PlantKind::Leaf,
    PlantKind::Dead,
    PlantKind::Crook,
    PlantKind::Spire,
    PlantKind::Snag,
];

/// The triangles of `plant` as the client draws it, in the world's metres; `lifted` raises its crown.
fn drawn_triangles(land: &mut Land, model: &Model, plant: &Plant, lifted: bool) -> Vec<([[f64; 3]; 3], bool)> {
    let foot = [plant.at[0] as f64 / 512.0, plant.height as f64 / 512.0, plant.at[1] as f64 / 512.0];
    let turn = f64::from(plant.look >> 6) / 1024.0 * std::f64::consts::TAU;
    let size = 1.0 - 0.12 * f64::from(plant.look & 63) / 63.0;
    let (s, c) = turn.sin_cos();
    let mut lift = 0.0;
    if lifted && TREES.contains(&plant.kind) {
        let square = plant.at.map(|at| at.div_euclid(256).div_euclid(SQUARE));
        let far = (2.0 * model.boughs * 256.0) as i64;
        let risen = rise(land.list(square), map(), seed(), plant.at, far) as f64 / 512.0;
        lift = (risen + 2.2 - model.crown * size).max(0.0);
    }
    model
        .triangles
        .iter()
        .map(|&(points, bough)| {
            let points = points.map(|[x, y, z]| {
                let raised = lift * ((y - 0.4) / (model.crown - 0.4)).clamp(0.0, 1.0);
                [
                    foot[0] + size * (c * x + s * z),
                    foot[1] + size * y + if lift > 0.0 { raised } else { 0.0 },
                    foot[2] + size * (c * z - s * x),
                ]
            });
            (points, bough)
        })
        .collect()
}

/// Whether the segment from `from` to `to` passes through the triangle.
fn pierces(from: [f64; 3], to: [f64; 3], [a, b, c]: [[f64; 3]; 3]) -> bool {
    let sub = |p: [f64; 3], q: [f64; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let dot = |p: [f64; 3], q: [f64; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let cross = |p: [f64; 3], q: [f64; 3]| {
        [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]]
    };
    let (way, e1, e2) = (sub(to, from), sub(b, a), sub(c, a));
    let p = cross(way, e2);
    let whole = dot(e1, p);
    if whole.abs() < 1e-12 {
        return false;
    }
    let s = sub(from, a);
    let u = dot(s, p) / whole;
    let q = cross(s, e1);
    let v = dot(way, q) / whole;
    let t = dot(e2, q) / whole;
    u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0 && t < 1.0
}

/// Whether boughs alone hide a person of 1.8 m standing at `person` from an eye 1.6 m over `eye`, wholly and
/// mostly, of 27 lines to them: what the ground, trunks and rocks stop is not the boughs'. `None` where a trunk or
/// rock stands on either of them.
fn hidden(land: &mut Land, models: &[Model], eye: [f64; 2], person: [f64; 2], lifted: bool) -> Option<[bool; 2]> {
    let along = [person[0] - eye[0], person[1] - eye[1]];
    let long = along[0].hypot(along[1]);
    let side = [-along[1] / long, along[0] / long];
    let from = [eye[0], land.ground(eye) + 1.6, eye[1]];
    let low = [0, 1].map(|i| ((eye[i].min(person[i]) - 5.0) / 4.0).floor() as i64);
    let high = [0, 1].map(|i| ((eye[i].max(person[i]) + 5.0) / 4.0).floor() as i64);
    let mut near = Vec::new();
    for cz in low[1]..=high[1] {
        for cx in low[0]..=high[0] {
            let Some(plant) = land.plant([cx, cz]) else { continue };
            let model = &models[plant.kind as usize];
            let at = [plant.at[0] as f64 / 512.0, plant.at[1] as f64 / 512.0];
            // A tree's trunk is what stands in the way of a person, however large its cell's body.
            let body = if plant.large && !plant.kind.is_tree() { 1.5 } else { 0.5 };
            for end in [eye, person] {
                if (at[0] - end[0]).hypot(at[1] - end[1]) < body + 0.3 {
                    return None;
                }
            }
            let (off, _) = off_segment(at, eye, person);
            if off < model.reach + 0.3 {
                near.extend(drawn_triangles(land, model, &plant, lifted));
            }
        }
    }
    let feet = land.ground(person);
    // The lines the ground, trunks and rocks leave open, and those of them a bough stops.
    let (mut open, mut only_boughs) = (0, 0);
    for across in [-0.2, 0.0, 0.2] {
        for step in 0..9 {
            let height = 0.1 + 1.65 * f64::from(step) / 8.0;
            let to = [person[0] + side[0] * across, feet + height, person[1] + side[1] * across];
            let steps = (long / 0.25).ceil() as i64;
            let ground = (2..steps - 1).any(|i| {
                let t = i as f64 / steps as f64;
                let spot = [from[0] + (to[0] - from[0]) * t, from[2] + (to[2] - from[2]) * t];
                land.ground(spot) > from[1] + (to[1] - from[1]) * t
            });
            if ground || near.iter().any(|&(triangle, bough)| !bough && pierces(from, to, triangle)) {
                continue;
            }
            open += 1;
            only_boughs += u32::from(near.iter().any(|&(triangle, bough)| bough && pierces(from, to, triangle)));
        }
    }
    // Wholly, or three quarters and more of a person at least half in the open without the boughs.
    Some([open > 0 && only_boughs == open, open >= 14 && only_boughs * 4 >= open * 3])
}

/// How often boughs alone hide a person on the wooded hills' slopes, with the crowns as they are and lifted.
fn boughs(path: &str) {
    let models = models(path);
    for kind in TREES {
        let model = &models[kind as usize];
        println!("{kind:?}: boughs from {:.2} m, to {:.2} m from the trunk", model.crown, model.boughs);
    }
    let squares = spread(Some(4), 40);
    let each = 1500;
    let mut land = Land::default();
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    for slope in [10.0f64, 18.0, 25.0] {
        for far in [12.0f64, 25.0, 40.0] {
            let mut places: Vec<([f64; 2], [f64; 2])> = Vec::new();
            let mut tries = 0;
            while places.len() < each && tries < 4_000_000 {
                tries += 1;
                let square = squares[dice.under(squares.len() as i64) as usize];
                let voxel = [0, 1].map(|i| square[i] * SQUARE + 200 + dice.under(SQUARE - 400));
                let low = voxel.map(|v| v as f64 / 2.0);
                let in_wood = |v: [i64; 2]| {
                    let (_, g) = map().grows(seed(), &WOODS.grow, v[0], v[1]);
                    wood(seed(), v[0], v[1]) >= g.edge * 256 + 128 * 8 && country_at(v[0], v[1]) == 4
                };
                if !in_wood(voxel) {
                    continue;
                }
                // Up the slope from the low end, as the ground round it falls.
                let gradient = [
                    land.ground([low[0] + 4.0, low[1]]) - land.ground([low[0] - 4.0, low[1]]),
                    land.ground([low[0], low[1] + 4.0]) - land.ground([low[0], low[1] - 4.0]),
                ];
                let steep = gradient[0].hypot(gradient[1]);
                if (steep / 8.0).atan().to_degrees() < slope - 4.0 {
                    continue;
                }
                let high = [0, 1].map(|i| low[i] + gradient[i] / steep * far);
                let rises = ((land.ground(high) - land.ground(low)) / far).atan().to_degrees();
                if (rises - slope).abs() > 2.5 || !in_wood(high.map(|m| (m * 2.0) as i64)) {
                    continue;
                }
                places.push((low, high));
            }
            for (name, up) in [("up", true), ("down", false)] {
                let (mut n, mut before, mut after) = (0u32, [0u32; 2], [0u32; 2]);
                for &(low, high) in &places {
                    let (eye, person) = if up { (low, high) } else { (high, low) };
                    let Some(was) = hidden(&mut land, &models, eye, person, false) else { continue };
                    let is = hidden(&mut land, &models, eye, person, true).expect("the same ends");
                    n += 1;
                    for i in 0..2 {
                        before[i] += u32::from(was[i]);
                        after[i] += u32::from(is[i]);
                    }
                }
                let share = |k: u32| 100.0 * f64::from(k) / f64::from(n.max(1));
                println!(
                    "slope {slope:2.0} deg, {far:2.0} m, looking {name:4}: {n:4} places, boughs alone hide wholly {} \
                     ({:.1} %) then {} ({:.1} %), three quarters {} ({:.1} %) then {} ({:.1} %)",
                    before[0],
                    share(before[0]),
                    after[0],
                    share(after[0]),
                    before[1],
                    share(before[1]),
                    after[1],
                    share(after[1])
                );
            }
        }
    }
}

/// Spots of `country` where the ground's mean slope over 64 m is 11 to 13 degrees, one to a square.
fn like(country: usize, most: usize) {
    let mut land = Land::default();
    let mut dice = Dice(0x2545_f491_4f6c_dd1d ^ country as u64);
    let mut taken: Vec<Square> = Vec::new();
    // Every square about the start, nearest first, but those of the first round's spots.
    let mut squares: Vec<Square> = (-16..=16).flat_map(|z| (-16..=16).map(move |x| [x, z])).collect();
    squares.sort_by_key(|[x, z]| (x * x + z * z, *x, *z));
    squares.retain(|square| {
        ![[-2816, 2944], [-3584, -8704], [-5888, -5888]]
            .iter()
            .any(|spot: &[i64; 2]| spot.map(|c| c.div_euclid(SQUARE)) == *square)
    });
    for square in squares {
        if country_at(square[0] * SQUARE + SQUARE / 2, square[1] * SQUARE + SQUARE / 2) != country {
            continue;
        }
        // Up to three spots of a square, 300 m apart, where the country has few squares.
        let mut here: Vec<[i64; 2]> = Vec::new();
        for _ in 0..90 {
            let voxel = [0, 1].map(|i| square[i] * SQUARE + 200 + dice.under(SQUARE - 400));
            if here.iter().any(|h| (h[0] - voxel[0]).abs() + (h[1] - voxel[1]).abs() < 600) {
                continue;
            }
            let at = voxel.map(|v| v as f64 / 2.0);
            let mut sum = 0.0;
            for i in -4..=4 {
                for j in -4..=4 {
                    let p = [at[0] + f64::from(i) * 8.0, at[1] + f64::from(j) * 8.0];
                    let dx = (land.ground([p[0] + 2.0, p[1]]) - land.ground([p[0] - 2.0, p[1]])) / 4.0;
                    let dz = (land.ground([p[0], p[1] + 2.0]) - land.ground([p[0], p[1] - 2.0])) / 4.0;
                    sum += dx.hypot(dz).atan().to_degrees();
                }
            }
            let mean = sum / 81.0;
            let same = [[-64, -64], [64, -64], [-64, 64], [64, 64]]
                .into_iter()
                .all(|[x, z]| country_at(voxel[0] + x, voxel[1] + z) == country);
            if (11.0..=13.0).contains(&mean) && same {
                println!("{} {} {} {}", NAMES[country], voxel[0], voxel[1], dice.under(360));
                taken.push(square);
                here.push(voxel);
                if here.len() == 3 || taken.len() == most {
                    break;
                }
            }
        }
        if taken.len() >= most {
            break;
        }
    }
}

/// The plan of a square kilometre of hills from above, for the drawing of it: the trees under each of three
/// numbers, the roads' treads and the places.
fn plan(x: i64, z: i64) {
    const WIDE: i64 = 2000;
    let square = [x, z].map(|c| c.div_euclid(SQUARE));
    let list = built(square);
    let inside = |p: [f64; 2]| p[0] >= x as f64 && p[0] < (x + WIDE) as f64 && p[1] >= z as f64 && p[1] < (z + WIDE) as f64;
    let mut third = WOODS;
    third.grow[4].edge = 139;
    let mut sparse = WOODS;
    sparse.grow[4].thick = 110;
    for (i, numbers) in [WOODS, third, sparse].iter().enumerate() {
        for dz in 0..WIDE / CELL {
            for dx in 0..WIDE / CELL {
                let cell = [x.div_euclid(CELL) + dx, z.div_euclid(CELL) + dz];
                let of = cell.map(|c| c.div_euclid(CELLS));
                let held;
                let list = if of == square {
                    &list
                } else {
                    held = built(of);
                    &held
                };
                if let Some(p) = list.plant(map(), seed(), numbers, cell)
                    && p.kind.is_tree()
                    && inside(spot(&p))
                {
                    let [px, pz] = spot(&p);
                    println!("t {i} {:.1} {:.1}", px - x as f64, pz - z as f64);
                }
            }
        }
    }
    for dz in -1..=1 {
        for dx in -1..=1 {
            let near = built([square[0] + dx, square[1] + dz]);
            for route in near.routes() {
                let half = map().roads[route.kind].half_width;
                for pair in route.points.windows(2) {
                    let [a, b] = [pair[0].0, pair[1].0].map(|p| [p[0] as f64 / 256.0 - x as f64, p[1] as f64 / 256.0 - z as f64]);
                    println!("r {:.1} {:.1} {:.1} {:.1} {half} {}", a[0], a[1], b[0], b[1], u8::from(pair[0].2));
                }
            }
            if let Some(place) = near.own_place() {
                println!("p {} {} {}", place.at[0] - x, place.at[1] - z, place.level_radius);
            }
        }
    }
}

/// Spots in the square of `x`, `z` in the open, from which the wood between 30 and 130 m ahead differs most
/// between half and a third under wood.
fn edges(x: i64, z: i64) {
    let square = [x, z].map(|c| c.div_euclid(SQUARE));
    let list = built(square);
    let mut third = WOODS;
    third.grow[4].edge = 139;
    let trees = |numbers: &Woods| -> Vec<[f64; 2]> {
        plants_of(&list, numbers, square).iter().filter(|(_, p)| p.kind.is_tree()).map(|(_, p)| spot(p)).collect()
    };
    let (half, less) = (trees(&WOODS), trees(&third));
    let mut found = Vec::new();
    for sz in (square[1] * SQUARE + 300..(square[1] + 1) * SQUARE - 300).step_by(48) {
        for sx in (square[0] * SQUARE + 300..(square[0] + 1) * SQUARE - 300).step_by(48) {
            if country_at(sx, sz) != 4 {
                continue;
            }
            for heading in (0..360).step_by(30) {
                let (s, c) = f64::from(heading).to_radians().sin_cos();
                let count = |of: &[[f64; 2]], from: f64, to: f64| {
                    of.iter()
                        .filter(|p| {
                            let d = [p[0] - sx as f64, p[1] - sz as f64];
                            let ahead = d[0] * s + d[1] * c;
                            let aside = (d[0] * c - d[1] * s).abs();
                            ahead > from * 2.0 && ahead < to * 2.0 && aside < ahead * 0.7
                        })
                        .count() as i64
                };
                if count(&half, 0.0, 30.0) <= 2 {
                    let (a, b) = (count(&half, 30.0, 110.0), count(&less, 30.0, 110.0));
                    // An edge that moves: the smaller wood is still there.
                    if b * 3 >= a && b * 3 <= a * 2 {
                        found.push((a - b, a, b, sx, sz, heading));
                    }
                }
            }
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    for f in found.iter().take(12) {
        println!("half {} third {} from {} {} heading {}", f.1, f.2, f.3, f.4, f.5);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [content, what, rest @ ..] = args.as_slice() else { panic!("look_plants <content> check|woods|at ..") };
    let _shared = SharedContent::load(Path::new(content)).expect("the content loads");
    assert!(look_map::map().is_some(), "set MORK_LOOK_MAP, and give content with a map");
    match what.as_str() {
        "check" => check(),
        "woods" => woods(),
        "shots" => shots(&rest[0], &rest[1]),
        // The counts over more ground: the design's seeds, and each definition of "under wood" by `UNDER`.
        "dense" => {
            for under in [0, 128, 256] {
                UNDER.store(under, Relaxed);
                println!("under wood from {under} of 256:");
                for s in [1_618_033_988_749, 5, 6, 7, 8] {
                    SEED_NOW.store(s, Relaxed);
                    println!("seed {s}");
                    densities();
                }
            }
        }
        "at" => {
            for spot in rest.chunks(2) {
                let [x, z]: [i64; 2] = [0, 1].map(|i| spot[i].parse().expect("a voxel"));
                at(x, z);
            }
        }
        "boughs" => boughs(&rest[0]),
        // One pair of ends in metres, to hold the count against a picture of them.
        "see" => {
            let models = models(&rest[0]);
            let n: Vec<f64> = rest[1..].iter().map(|n| n.parse().expect("metres")).collect();
            for first in [true, false] {
                let mut land = Land { first, ..Land::default() };
                for lifted in [false, true] {
                    let hidden = hidden(&mut land, &models, [n[0], n[1]], [n[2], n[3]], lifted);
                    println!("first round's plants {first}, lifted {lifted}: boughs alone hide {hidden:?}");
                }
            }
        }
        "like" => {
            for country in [0, 3, 4] {
                like(country, rest.first().map_or(8, |n| n.parse().expect("a number")));
            }
        }
        "plan" => plan(rest[0].parse().expect("a voxel"), rest[1].parse().expect("a voxel")),
        "edges" => edges(rest[0].parse().expect("a voxel"), rest[1].parse().expect("a voxel")),
        other => panic!("check, woods, boughs, like, plan, edges or at, not {other}"),
    }
}
