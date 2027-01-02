//! What the map of a square answers, as the Rust has it, for the port to Blood: `write FILE SQUARES` writes squares of
//! the content's map and of random lawful ones (`maps`), each map before its first square, and each square with a digest
//! of its land, its places and links, its roads, its ground and its layers. All is little-endian in 64 bits with nothing
//! between.

#![allow(clippy::cast_possible_wrap, reason = "counts and indices are small, and digests are written as they lie")]

use std::env;
use std::error::Error;

use mork_core::world::coords::MIN_Y;
use mork_core::world::hash::{OFFSET_BASIS, fnv1a_step};
use mork_core::world::map::{
    Asked, Builder, Foot, List, Map, OnRoad, Past, REGION, ROAD_REACH, Rect, SQUARE, Square, Survey, touches,
};

mod maps;

use maps::{Ground, SEEDS, both, maybe};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [what, file, count] = args.as_slice() else { return Err("usage: oracle_map write FILE SQUARES".into()) };
    if what != "write" {
        return Err("usage: oracle_map write FILE SQUARES".into());
    }
    let content = maps::of_content()?;
    let mut out = Vec::new();
    let mut squares = Squares {
        builder: Box::new(Builder::new()),
        asked: Box::new(Asked::new()),
        made: Made::default(),
        left: count.parse()?,
        out: &mut out,
    };
    for (n, at) in RARE.into_iter().enumerate() {
        squares.write(&content, n == 0, at);
    }
    let (mut ours, mut others) = (maps::Draw::new(), maps::Draw::new());
    let mut turn = 0;
    while squares.left > 0 {
        for n in 0..8 {
            // The content's map stands again after the others.
            squares.write(&content, n == 0, ours.square(turn + n));
        }
        for n in (0..8).step_by(4) {
            let ground = others.ground();
            for i in 0..4 {
                squares.write(&ground, i == 0, others.square(turn + n + i));
            }
        }
        turn += 8;
    }
    eprintln!("{:?}", squares.made);
    maps::write(file, out)
}

/// How much of what is rare the squares hold, so that whoever reads a pass knows what it is of.
#[derive(Debug, Default)]
struct Made {
    maps: usize,
    main_links: usize,
    beside_roads: usize,
    bored_columns: usize,
    /// In voxels under the ground.
    deepest_bore: i64,
    past_roads_squares: usize,
    treads: usize,
    grounds: std::collections::BTreeSet<u16>,
}

/// Squares with what few have: four with a tunnel, four with a road in their list only for the nodes past their border,
/// and two whose roads would go elsewhere if they were let cut half as deep again and more before a tunnel's mouth. They
/// come first, so that the recording kept beside the port has them. The last one is the last of the world too.
const RARE: [(u64, Square); 10] = [
    (SEEDS[4], [1, 3]),
    (SEEDS[4], [4, 1]),
    (SEEDS[2], [-260_540, -524_256]),
    (SEEDS[3], [-1_568, -1_796]),
    (SEEDS[2], [-3, -3]),
    (SEEDS[6], [1, -1]),
    (SEEDS[7], [619, 1_846]),
    (SEEDS[5], [-195, 1_072]),
    (SEEDS[5], [8, 5]),
    (SEEDS[4], [-324_014, 524_288]),
];

/// Writes `count` squares after the content's own map: the rare ones, and then by turns eight of the content's and four
/// of each of two other maps, which stand before theirs.
struct Squares<'a> {
    builder: Box<Builder>,
    asked: Box<Asked>,
    made: Made,
    left: usize,
    out: &'a mut Vec<i64>,
}

impl Squares<'_> {
    /// Writes the square where there is still one to write, after `map` where it is the first on that.
    fn write(&mut self, ground: &Ground, first: bool, (seed, square): (u64, Square)) {
        if self.left == 0 {
            return;
        }
        self.left -= 1;
        let map = &ground.map;
        let mut list = Box::new(List::new());
        let past = self.builder.build_with_past(map, seed, square, &mut list);
        self.out.push(first.into());
        if first {
            self.out.extend(ground.numbers());
            self.made.maps += 1;
        }
        self.out.extend([seed as i64, square[0], square[1]]);
        let edge = edge(map, seed, square, &mut self.asked);
        let digests = [
            land(map, seed, square),
            links(map, seed, square, &mut self.asked, &mut self.made),
            roads(&list, square, &mut self.made),
            self::ground(map, seed, square, &list, &past, &mut self.made),
            layers(map, seed, square, &edge, &list, &past, &mut self.made),
        ];
        self.out.extend(digests);
    }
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
    let Some(mut survey) = Survey::new(map, seed, square, asked) else { return digest.told() };
    for near in Rect::neighbours(square).squares() {
        let place = survey.place(near);
        digest.take(place.at);
        digest.take([place.height, place.settled, maybe(place.kind), survey.spacing(near)]);
        digest.take(survey.links(near).of(near).flatten());
    }
    digest.take(survey.centre(square.map(|n| n.div_euclid(REGION))).into_iter().flatten());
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

/// The ground of the square's columns and of the nodes round it, and how deep points from there down to the world's floor
/// lie where it is bored.
fn ground(map: &Map, seed: u64, square: Square, list: &List, past: &Past, made: &mut Made) -> i64 {
    let mut digest = Digest::new();
    made.past_roads_squares += usize::from(*past != Past::default());
    for [x, z] in grid(square).chain(rim(square)) {
        let foot: Foot = past.roads().foot(list, map, seed, x, z);
        digest.take([foot.ground, foot.has_bores().into()]);
        if foot.has_bores() {
            made.bored_columns += 1;
            let top = foot.ground.div_euclid(256);
            digest.take((i64::from(MIN_Y)..=top).rev().step_by(2).map(|y| foot.depth(y)));
            let lowest = (i64::from(MIN_Y)..=top).find(|&y| foot.depth(y) <= 0).unwrap_or(top);
            made.deepest_bore = made.deepest_bore.max(top - lowest);
        }
    }
    digest.told()
}

/// Columns along 32 ways out of the square's own place, over the ragged edge where its ground ends: a grid that says so
/// little of each place would miss an edge a voxel off.
fn edge(map: &Map, seed: u64, square: Square, asked: &mut Asked) -> Vec<[i64; 2]> {
    let Some(mut survey) = Survey::new(map, seed, square, asked) else { return Vec::new() };
    let place = survey.place(square);
    let (Some(kind), Some(places)) = (place.kind, &map.places) else { return Vec::new() };
    let level = places.kinds[kind].level_radius;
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
