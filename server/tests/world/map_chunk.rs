//! What a chunk of the map's faceted ground costs to generate (`ground::generate_map_chunk`), well inside one country
//! and at a border of two, those whose ground is alike apart from those where it changes: chunks the ground's surface
//! passes through, which cost the most, without a building, whose work is another. So are the chunks at the edge of a
//! place in a country of other ground than the world's own, and, buildings and all, each chunk of a walk through many
//! countries: what a player meets. The chunks are the same on every run
//! and their squares are built before the clock runs, so that two builds are compared over the same work. A chunk's
//! time is the least of its passes, on the thread's CPU, so that a percentile is one over chunks and not over what else
//! the machine did. One run a process, by name through `scripts/world.sh`: `--ignored --exact map_chunk::bench`.

use std::sync::Arc;
use std::time::Duration;

use mork_core::content::SharedContent;
use mork_core::movement::facets::ChunkGround;
use mork_core::thread_cpu;
use mork_core::world::ChunkPos;
use mork_core::world::block::MorkBlockId;
use mork_core::world::chunk::air;
use mork_core::world::coords::{EDGE, SHIFT};
use mork_core::world::ground::{TestSquares, chunk_nodes, generate_map_chunk};
use mork_core::world::map::{Map, SQUARE, Square, square_of};
use mork_test_support::wall::percentile;

const SEED: u64 = 7;
/// The squares looked through, this many each way from the origin's, and the most chunks of a kind taken of one.
const REACH: i64 = 12;
const A_SQUARE: usize = 3;
/// The chunk columns looked at are so many apart.
const STRIDE: usize = 5;
/// The walk goes along this row of chunks, from west to east through the squares looked through.
const WALK: i32 = 40;
/// How far past a place's level ground its edge is looked for, in voxels.
const PLACE_EDGE: i64 = 12;
/// The first pass is not timed.
const PASSES: usize = 41;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lies {
    /// No other country has a share anywhere near.
    Inside,
    /// Its corners lie in countries whose ground is of the same blocks.
    BorderOfAlike,
    /// Its corners lie in countries whose ground is of other blocks.
    BorderOfUnlike,
}

/// What each of [`Lies`] is called, in its order.
const KINDS: [&str; 5] = [
    "well inside a country",
    "at a border of alike ground",
    "at a border where the ground changes",
    "at the edge of a place on other ground",
    "on a walk through many countries",
];
/// The first of [`KINDS`] that are none of [`Lies`].
const EDGE_OF_PLACE: usize = 3;
const ON_WALK: usize = 4;

/// How the chunk column at `[x, z]` lies among the countries, if in one of the ways timed.
fn lies(map: &Map, [x, z]: [i32; 2]) -> Option<Lies> {
    let edge = i64::try_from(EDGE).expect("a chunk's edge");
    let low = [x, z].map(|c| i64::from(c) << SHIFT);
    let corners = [[0, 0], [edge - 1, 0], [0, edge - 1], [edge - 1, edge - 1]];
    let shares = corners.map(|[dx, dz]| map.shares(SEED, low[0] + dx, low[1] + dz));
    let nearest = shares[0].2;
    if shares.iter().any(|share| share.2 != nearest) {
        let ground = |share: usize| &map.countries[share].layers;
        let alike = shares.iter().all(|share| ground(share.2) == ground(nearest));
        Some(if alike { Lies::BorderOfAlike } else { Lies::BorderOfUnlike })
    } else {
        shares.iter().all(|(share, whole, _)| share[nearest] == *whole).then_some(Lies::Inside)
    }
}

/// The chunk of the column `[x, z]` that the surface passes through, if no building stands in it or it is `built_on`.
fn surfaced(squares: &TestSquares, square: Square, [x, z]: [i32; 2], built_on: bool) -> Option<ChunkPos> {
    squares.read(square, |built| {
        (-32..64).rev().map(|y| ChunkPos::new(x, y, z)).find(|&pos| {
            let ground = ChunkGround::new(chunk_nodes(squares.map(), built, SEED, pos));
            ground.open_cells() != u64::MAX
                && ground.solid_cells() != u64::MAX
                && (built_on || !built.has_building_in_chunk(pos))
        })
    })
}

/// The chunk columns of `square` that the edge of its place goes through, if that lies in a country whose ground is not
/// `own`.
fn edge_of_place(squares: &TestSquares, square: Square, own: MorkBlockId) -> Vec<[i32; 2]> {
    squares.make(square);
    let place = squares.read(square, |built| built.list.own_place());
    let Some(place) = place.filter(|place| !place.crossroads) else { return Vec::new() };
    let country = squares.map().nearest_country(SEED, place.at[0], place.at[1]);
    if squares.map().countries[country].layers.surface == own {
        return Vec::new();
    }
    let (edge, half) = (i64::try_from(EDGE).expect("a chunk's edge"), i64::try_from(EDGE / 2).expect("half of it"));
    let (reach, line) = ((place.level_radius + PLACE_EDGE) / edge + 1, place.level_radius + PLACE_EDGE);
    let middle = place.at.map(|n| n >> SHIFT);
    (-reach..=reach)
        .flat_map(|z| (-reach..=reach).map(move |x| [middle[0] + x, middle[1] + z]))
        .filter(|column| {
            let off = [0, 1].map(|axis| ((column[axis] << SHIFT) + half - place.at[axis]).abs());
            let away = |by: i64| off.map(|off| (off + by).max(0).pow(2)).iter().sum::<i64>();
            away(-half) < line * line && away(half) > line * line
        })
        .map(|column| column.map(|n| i32::try_from(n).expect("near the origin")))
        .collect()
}

fn chunks(squares: &TestSquares, own: MorkBlockId) -> [Vec<ChunkPos>; KINDS.len()] {
    let mut found = KINDS.map(|_| Vec::new());
    let a_side = i32::try_from(SQUARE >> SHIFT).expect("a square's chunks");
    for square in (-REACH..=REACH).flat_map(|z| (-REACH..=REACH).map(move |x| [x, z])) {
        let low = square.map(|n| i32::try_from(n).expect("near the origin") * a_side);
        let columns = (0..a_side).step_by(STRIDE).flat_map(|z| (0..a_side).step_by(STRIDE).map(move |x| [x, z]));
        let mut taken = [0; KINDS.len()];
        for column in columns.map(|[x, z]| [low[0] + x, low[1] + z]) {
            let Some(kind) = lies(squares.map(), column).map(|lies| lies as usize) else {
                continue;
            };
            if taken[kind] == A_SQUARE {
                continue;
            }
            squares.make(square);
            if let Some(pos) = surfaced(squares, square, column, false) {
                taken[kind] += 1;
                found[kind].push(pos);
            }
        }
        for column in edge_of_place(squares, square, own) {
            found[EDGE_OF_PLACE].extend(surfaced(squares, square, column, false));
        }
        if square[1] == i64::from(WALK / a_side) {
            let row = (0..a_side).filter_map(|x| surfaced(squares, square, [low[0] + x, WALK], true));
            found[ON_WALK].extend(row);
        }
    }
    let country =
        |pos: &ChunkPos| squares.map().nearest_country(SEED, i64::from(pos.x) << SHIFT, i64::from(pos.z) << SHIFT);
    let mut met = found[ON_WALK].iter().map(country).collect::<Vec<_>>();
    met.sort_unstable();
    met.dedup();
    assert!(met.len() > 3, "the walk goes through {} countries", met.len());
    found
}

#[test]
#[ignore = "a measurement, run by name through scripts/world.sh"]
fn bench() {
    let content = SharedContent::load(&mork_test_support::content::compiled("new-ground")).expect("the set");
    let (table, worldgen) = (content.table(), content.worldgen());
    let squares = TestSquares::new(Arc::new(content.map().expect("the set has a map")), SEED);
    let chunks = chunks(&squares, worldgen.surface);
    let mut least = chunks.each_ref().map(|chunks| vec![Duration::MAX; chunks.len()]);
    let mut blocks = air();
    for pass in 0..PASSES {
        for (chunks, least) in chunks.iter().zip(&mut least) {
            for (&pos, least) in chunks.iter().zip(least) {
                let took = squares.read(square_of(pos), |built| {
                    let started = thread_cpu::used();
                    let ground = generate_map_chunk(&worldgen, &table, squares.map(), built, SEED, pos, &mut blocks);
                    let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
                    std::hint::black_box((&blocks, ground));
                    took
                });
                if pass > 0 {
                    *least = took.min(*least);
                }
            }
        }
    }
    for (name, mut least) in KINDS.into_iter().zip(least) {
        assert!(least.len() > 200, "{name}: {} chunks", least.len());
        least.sort_unstable();
        let mean = least.iter().sum::<Duration>() / u32::try_from(least.len()).expect("a count of chunks");
        let us = |of: Duration| of.as_secs_f64() * 1e6;
        println!(
            "map-chunk bench [{}]: {name}: {} chunks, the least of {} passes each; p50 {:.2} p99 {:.2} max {:.2} mean \
             {:.2} us",
            thread_cpu::CLOCK,
            least.len(),
            PASSES - 1,
            us(percentile(&least, 0.5)),
            us(percentile(&least, 0.99)),
            us(percentile(&least, 1.0)),
            us(mean),
        );
    }
}
