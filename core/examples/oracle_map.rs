//! What the map of a square answers, as the Rust has it, for the port to Blood: `write FILE SQUARES` writes the map that
//! the content folder `MORK_ORACLE_CONTENT` asks for, in numbers, and then squares, each with a digest of its land, its
//! places and links, its roads, its ground and its layers. All is little-endian in 64 bits with nothing between.
//!
//! The map has no buildings, whose port is a later piece. They are taken out before a square is made, and change nothing
//! of the rest.

#![allow(clippy::cast_possible_wrap, reason = "counts and indices are small, and digests are written as they lie")]

use std::error::Error;
use std::path::Path;
use std::sync::Arc;
use std::{env, fs};

use mork_core::content::SharedContent;
use mork_core::world::buildings::CompiledLibrary;
use mork_core::world::hash::{OFFSET_BASIS, fnv1a_step};
use mork_core::world::map::{
    Asked, Builder, Foot, Layers, List, Map, OnRoad, Past, REGION, ROAD_REACH, Rect, SQUARE, Square, Survey, touches,
};
use mork_core::world::worldgen::MorkWorldgen;

const SEEDS: [u64; 8] = [1, 5, 42, 77_777, 0x6d6f_726b, 0xdead_beef_cafe, u64::MAX, 1 << 63];

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [what, file, count] = args.as_slice() else { return Err("usage: oracle_map write FILE SQUARES".into()) };
    if what != "write" {
        return Err("usage: oracle_map write FILE SQUARES".into());
    }
    let folder = env::var("MORK_ORACLE_CONTENT").map_err(|_| "MORK_ORACLE_CONTENT names no compiled content")?;
    let content = SharedContent::load(Path::new(&folder))?;
    let mut map = content.map().ok_or("the content has no map")?;
    map.buildings = Arc::new(CompiledLibrary::default());
    map.lone = None;

    let mut out = numbers(&map, &content.worldgen());
    let mut made = Made::default();
    let (mut builder, mut asked) = (Box::new(Builder::new()), Box::new(Asked::new()));
    for (seed, square) in squares(count.parse()?) {
        let mut list = Box::new(List::new());
        let past = builder.build_with_past(&map, seed, square, &mut list);
        out.extend([seed as i64, square[0], square[1]]);
        out.push(land(&map, seed, square));
        out.push(links(&map, seed, square, &mut asked, &mut made));
        out.push(roads(&list, square, &mut made));
        out.push(ground(&map, seed, square, &list, &past, &mut made));
        let edge = edge(&map, seed, square, &mut asked);
        out.push(layers(&map, seed, square, &edge, &list, &past, &mut made));
    }
    eprintln!("{made:?}");
    Ok(fs::write(file, out.into_iter().flat_map(i64::to_le_bytes).collect::<Vec<_>>())?)
}

/// How much of what is rare the squares hold, so that whoever reads a pass knows what it is of.
#[derive(Debug, Default)]
struct Made {
    main_links: usize,
    beside_roads: usize,
    bored_columns: usize,
    past_roads_squares: usize,
    treads: usize,
    grounds: std::collections::BTreeSet<u16>,
}

/// Squares with what few have: four with a tunnel, and four with a road in their list only for the nodes past their
/// border. They come first, so that the recording kept beside the port has them.
const RARE: [(u64, Square); 8] = [
    (SEEDS[4], [1, 3]),
    (SEEDS[4], [4, 1]),
    (SEEDS[2], [-260_540, -524_256]),
    (SEEDS[3], [-1_568, -1_796]),
    (SEEDS[2], [-3, -3]),
    (SEEDS[6], [1, -1]),
    (SEEDS[7], [619, 1_846]),
    (SEEDS[5], [-195, 1_072]),
];

/// The squares to ask: the rare ones, and then by turns some round the start, anywhere, and at the world's ends.
fn squares(count: usize) -> impl Iterator<Item = (u64, Square)> {
    let mut state = 0x6d6f_726b_u64;
    let mut drawn = move |bound: i64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        ((state >> 16) as i64).rem_euclid(2 * bound + 1) - bound
    };
    // The world ends 2^30 voxels out, and a square's map asks others up to 27 squares off.
    let end = (1 << 30) / SQUARE - 32;
    let all = (0..).map(move |i| {
        let square = match i / SEEDS.len() % 3 {
            0 => [drawn(12), drawn(12)],
            1 => [drawn(2_000), drawn(2_000)],
            _ => {
                let along = drawn(end);
                let out = if drawn(1) < 0 { -end } else { end };
                if i % 2 == 0 { [along, out] } else { [out, along] }
            }
        };
        (SEEDS[i % SEEDS.len()], square)
    });
    RARE.into_iter().chain(all).take(count)
}

/// A number, or -1 for none.
fn maybe(n: Option<usize>) -> i64 {
    n.map_or(-1, |n| n as i64)
}

fn both(layers: Layers) -> [i64; 2] {
    [layers.surface, layers.subsoil].map(i64::from)
}

/// The map and what the ground takes of worldgen, as `core.world.map.recorded_map` reads them.
fn numbers(map: &Map, worldgen: &MorkWorldgen) -> Vec<i64> {
    let mut out = vec![worldgen.rock.into(), worldgen.shape.subsoil_depth.into()];
    out.extend([map.blend, map.fray, map.countries.len() as i64]);
    for country in &map.countries {
        out.extend(country.home);
        out.push(country.base);
        out.extend(country.octaves);
        out.extend([country.push, country.settled, country.odds.len() as i64]);
        out.extend(country.odds.iter().map(|&odds| i64::from(odds)));
        out.extend(both(country.layers));
        out.extend(both(country.place_layers));
    }
    let start = map.start.expect("the content's map has a start");
    out.extend([start.country as i64, start.calm, start.fade]);
    let places = map.places.as_ref().expect("the content's map has places");
    out.push(places.kinds.len() as i64);
    for kind in &places.kinds {
        out.extend([kind.level_radius, kind.rank.into(), maybe(kind.asks)]);
    }
    out.extend([places.crossroads.level_radius, maybe(places.crossroads.asks)]);
    out.extend([places.spacing.least, places.spacing.more, places.spacing.stretch]);
    let centre = places.centre.expect("the content's map has centres");
    out.extend([centre.kind as i64, maybe(centre.joined_by), map.roads.len() as i64]);
    for road in &map.roads {
        out.extend([road.half_width, road.rise, road.cut, road.tunnel, road.surface.into()]);
    }
    let way = map.way.expect("the content's map has roads");
    out.extend([way.steep, way.across, way.turn, way.lean, way.wild, way.climb]);
    out.extend([way.bend_reach, way.bend_length, way.bend]);
    out
}

/// A digest of numbers.
struct Digest(u64);

impl Digest {
    const fn new() -> Self {
        Self(OFFSET_BASIS)
    }

    fn take(&mut self, numbers: impl IntoIterator<Item = i64>) {
        self.0 = numbers.into_iter().flat_map(i64::to_le_bytes).fold(self.0, fnv1a_step);
    }

    const fn told(self) -> i64 {
        self.0 as i64
    }
}

/// The climate, the country and the land on a grid that no cell of the noise lies on.
fn land(map: &Map, seed: u64, square: Square) -> i64 {
    let mut digest = Digest::new();
    for (i, j) in (0..12).flat_map(|i| (0..12).map(move |j| (i, j))) {
        let [x, z] = [square[0] * SQUARE + 173 * i + j, square[1] * SQUARE + 173 * j + i];
        let mix = map.country(seed, x, z);
        digest.take(map.climate(seed, x, z));
        digest.take([mix.base, mix.push, mix.settled, mix.nearest as i64, map.land(seed, x, z)]);
        digest.take(mix.octaves);
    }
    digest.told()
}

/// The places of the squares from one before this to one after it, with their links, and which of the links whose roads
/// may shape the square are main roads.
fn links(map: &Map, seed: u64, square: Square, asked: &mut Asked, made: &mut Made) -> i64 {
    let mut digest = Digest::new();
    let mut survey = Survey::new(map, seed, square, asked).expect("the content's map has places");
    for near in Rect::neighbours(square).squares() {
        let place = survey.place(near);
        digest.take(place.at);
        digest.take([place.height, place.settled, maybe(place.kind), survey.spacing(near)]);
        digest.take(survey.links(near).of(near).flatten());
    }
    digest.take(survey.centre(square.map(|n| n.div_euclid(REGION))).expect("the content's map has centres"));
    for from in Rect::link_origins(square).squares() {
        for to in survey.links(from).of(from).filter(|&to| to > from) {
            let [a, b] = [from, to].map(|end| survey.place(end).at);
            if touches(a, b, square) {
                let main = survey.is_main(from, to);
                made.main_links += usize::from(main);
                digest.take(from.into_iter().chain(to).chain([main.into()]));
            }
        }
    }
    digest.told()
}

/// Every sixteenth column of the square along x and z, each row two columns on from the one before.
fn grid(square: Square) -> impl Iterator<Item = [i64; 2]> {
    (0..=128).flat_map(move |j| {
        (0..=128).map(move |i| [square[0] * SQUARE + (16 * i + 2 * j % 16).min(SQUARE), square[1] * SQUARE + 16 * j])
    })
}

/// The nodes next to the square, past each of its sides.
fn rim(square: Square) -> impl Iterator<Item = [i64; 2]> {
    (0..=SQUARE / 8).flat_map(move |i| {
        [[-4, 8 * i], [SQUARE + 4, 8 * i], [8 * i, -4], [8 * i, SQUARE + 4]]
            .map(|at| [square[0] * SQUARE + at[0], square[1] * SQUARE + at[1]])
    })
}

/// The best road within its reach of each column, and where the road's middle lies from there: so its line, its heights
/// and its kind.
fn roads(list: &List, square: Square, made: &mut Made) -> i64 {
    let mut digest = Digest::new();
    for (n, [x, z]) in grid(square).enumerate() {
        let Some((road, way)) = list.nearest_road_point(x, z, ROAD_REACH) else { continue };
        made.beside_roads += 1;
        digest.take([n as i64, road.kind as i64, road.away, road.height, road.main.into(), way[0], way[1]]);
    }
    digest.told()
}

/// The ground of the square's columns and of the nodes round it, and how deep points down to 128 voxels under it lie
/// where it is bored.
fn ground(map: &Map, seed: u64, square: Square, list: &List, past: &Past, made: &mut Made) -> i64 {
    let mut digest = Digest::new();
    made.past_roads_squares += usize::from(*past != Past::default());
    for [x, z] in grid(square).chain(rim(square)) {
        let foot: Foot = past.roads().foot(list, map, seed, x, z);
        digest.take([foot.ground, foot.has_bores().into()]);
        if foot.has_bores() {
            made.bored_columns += 1;
            digest.take((0..64).map(|down| foot.depth(foot.ground.div_euclid(256) - 2 * down)));
        }
    }
    digest.told()
}

/// Columns along 32 ways out of the square's own place, over the ragged edge where its ground ends: a grid that says so
/// little of each place would miss an edge a voxel off.
fn edge(map: &Map, seed: u64, square: Square, asked: &mut Asked) -> Vec<[i64; 2]> {
    let place = Survey::new(map, seed, square, asked).expect("the content's map has places").place(square);
    let Some(kind) = place.kind else { return Vec::new() };
    let level = map.places.as_ref().expect("the content's map has places").kinds[kind].level_radius;
    let corner = square.map(|n| n * SQUARE);
    (0..32)
        .flat_map(|ray| (level * 5 / 8..level + 24).map(move |out| (ray, out)))
        .map(|(ray, out)| {
            let (side, along) = (if ray % 2 == 0 { 32 } else { -32 }, ray * 6 % 64 - 32);
            let way = if ray % 4 < 2 { [along, side] } else { [side, along] };
            [0, 1].map(|i| (place.at[i] + way[i] * out / 32).clamp(corner[i], corner[i] + SQUARE))
        })
        .collect()
}

/// What the ground is made of, and the roads' treads on it.
fn layers(map: &Map, seed: u64, square: Square, edge: &[[i64; 2]], list: &List, past: &Past, made: &mut Made) -> i64 {
    let mut digest = Digest::new();
    for [x, z] in grid(square).chain(edge.iter().copied()) {
        let layers = list.layers(map, seed, x, z);
        made.grounds.insert(layers.surface);
        digest.take(both(layers));
    }
    for [x, z] in grid(square).chain(rim(square)) {
        let Some(OnRoad { kind, away, height, main }) = past.roads().tread(list, map, x, z) else {
            digest.take([-1]);
            continue;
        };
        made.treads += 1;
        digest.take([kind as i64, away, height, main.into()]);
    }
    digest.told()
}
