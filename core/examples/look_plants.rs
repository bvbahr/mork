//! The trial's checks of the trees and rocks (task/woods-and-rocks, never merged), over the content of a built set:
//!
//! ```text
//! MORK_LOOK_MAP=1 cargo run --release --example look_plants -- <content>/look-map check
//! MORK_LOOK_MAP=1 cargo run --release --example look_plants -- <content>/look-map woods
//! MORK_LOOK_MAP=1 cargo run --release --example look_plants -- <content>/look-map at <x> <z>
//! ```
//!
//! `check` holds the rule's promises against distances measured apart from it, and counts plants a hectare.
//! `woods` counts the hills' wood under other numbers. `at` prints what stands about a spot.
#![allow(clippy::pedantic, clippy::float_arithmetic, reason = "a trial's tool, never merged")]

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering::Relaxed};

use mork_core::content::SharedContent;
use mork_core::look_map;
use mork_core::world::map::plants::{CELL, GROW, Grow, Plant, wood};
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

fn plants_of(list: &List, numbers: &[Grow; 5], square: Square) -> Vec<([i64; 2], Plant)> {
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
        let plants = plants_of(&list, &GROW, square);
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
                            && let Some(p) = other.plant(map(), seed(), &GROW, cell)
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
            let with = built(square).column_plants(map(), seed(), &GROW, column);
            for i in 0..4 {
                let cell = [column[0] * 2 + i as i64 % 2, column[1] * 2 + i as i64 / 2];
                let alone = built(square).plant(map(), seed(), &GROW, cell);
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

fn tally(numbers: &[Grow; 5], squares: &[Square]) -> [Tally; 5] {
    let mut out = [Tally::default(); 5];
    for &square in squares {
        let list = built(square);
        let low = square.map(|n| n * CELLS);
        for dz in 0..CELLS {
            for dx in 0..CELLS {
                let cell = [low[0] + dx, low[1] + dz];
                let [x, z] = [0, 1].map(|i| cell[i] * CELL + CELL / 2);
                let country = country_at(x, z);
                let (_, g) = map().grows(seed(), numbers, x, z);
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
    println!("densities over {} squares:", squares.len());
    for (c, t) in tally(&GROW, &squares).iter().enumerate() {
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
        let mut numbers = GROW;
        (numbers[4].edge, numbers[4].thick) = (edge, thick);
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
            if let Some(p) = built(square).plant(map(), seed(), &GROW, cell) {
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
        other => panic!("check, woods or at, not {other}"),
    }
}
