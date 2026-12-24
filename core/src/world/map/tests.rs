//! The map's own rules. The maps here are the tests' own, so that tuning content moves no pin.

use std::collections::BTreeSet;

mod roads;
mod tunnels;

use super::asked::{ORIGINS, PLACES, REGIONS, WINDOWS, centre_squares, region_of};
use super::links::REACH;
use super::*;
use crate::world::hash::{OFFSET_BASIS, fnv1a_step};

/// The most places whose size one square's map settles.
const SETTLED: usize = 77;

/// Three kinds of place, the last one each region's centre, in five countries, with a start.
fn map() -> Map {
    let country = |home, base, octaves, push, settled, odds: [u16; 3]| Country {
        home,
        base,
        octaves,
        push,
        settled,
        odds: odds.to_vec(),
    };
    let kind = |level_radius, rank| PlaceKind { level_radius, rank, asks: None };
    Map {
        countries: vec![
            country([96, 104], 0, [10, 10, 2, 0], 77, 200, [166, 90, 0]),
            country([154, 104], 24, [26, 30, 7, 1], 115, 120, [145, 35, 0]),
            country([84, 200], -4, [8, 14, 20, 3], 190, 50, [69, 6, 0]),
            country([152, 192], 32, [26, 34, 16, 3], 230, 60, [83, 7, 0]),
            country([212, 128], 190, [150, 96, 24, 3], 230, 20, [30, 0, 0]),
        ],
        blend: 28,
        start: Some(Start { country: 0, calm: 1024, fade: 6144 }),
        places: Some(Places {
            kinds: vec![kind(48, 1), kind(112, 2), kind(256, 3)],
            crossroads: Crossroads { level_radius: 16, asks: None },
            spacing: Spacing { least: 900, more: 1000, stretch: 12 },
            centre: Some(Centre { kind: 2, joined_by: None }),
        }),
        roads: Vec::new(),
        way: None,
    }
}

/// The same map with roads of three kinds, each place asking for one.
pub(super) fn roaded() -> Map {
    let road = |half_width, rise, cut, surface| Road { half_width, rise, cut, tunnel: 500, surface };
    let mut map = map();
    map.roads = vec![road(7, 9, 32, 1), road(5, 14, 32, 1), road(4, 22, 32, 2)];
    let places = map.places.as_mut().expect("places");
    for (kind, asks) in places.kinds.iter_mut().zip([2, 1, 1]) {
        kind.asks = Some(asks);
    }
    places.crossroads.asks = Some(2);
    places.centre = Some(Centre { kind: 2, joined_by: Some(0) });
    map.way = Some(WayCosts { steep: 160, across: 6, turn: 24, lean: 400, wild: 1020, climb: 8 });
    map
}

/// The last square before the world's end, 2^30 voxels out, to the east and to the north.
pub(super) const END: Square = [(1 << 30) / SQUARE - 1, 1 - (1 << 30) / SQUARE];

// --- The bounds on links, by branch and bound over where a link's two ends may lie in their squares. ---

/// Where the two ends may lie: the low corner of each one's box, x and z of the first then of the second.
type Ends = [i64; 4];

/// The boxes this narrow are not divided further: 6 m.
const FINE: i64 = 12;

/// Whether no link from a place of `a`'s box to one of `b`'s can stand, both `wide` voxels a side: some
/// third square has its place, wherever it lies in it, nearer to both ends than they are to each other.
fn ruled_out(squares: [Square; 2], ends: Ends, wide: i64) -> bool {
    let gap = |i: usize| (ends[i] - ends[i + 2]).abs() - wide;
    let shortest = gap(0).max(0).pow(2) + gap(1).max(0).pow(2);
    let [a, b] = squares;
    let third = Rect::spanning(a, b, 1);
    third.squares().filter(|t| !squares.contains(t)).any(|t| {
        [0, 2].into_iter().all(|end| {
            let farthest = |i: usize| {
                let (low, high) = (t[i] * SQUARE + MARGIN, (t[i] + 1) * SQUARE - MARGIN);
                (ends[end + i] - high).abs().max((ends[end + i] + wide - low).abs())
            };
            farthest(0).pow(2) + farthest(1).pow(2) < shortest
        })
    })
}

/// Whether some box of ends of the two squares passes `may`, divided until it is `FINE` or `found` says
/// that a placing in it is one.
fn some_placing(squares: [Square; 2], may: &impl Fn(Ends, i64) -> bool, found: &impl Fn(Ends) -> bool) -> bool {
    let [a, b] = squares;
    let low = |n: i64| n * SQUARE + MARGIN;
    let mut boxes = vec![([low(a[0]), low(a[1]), low(b[0]), low(b[1])], SQUARE - 2 * MARGIN)];
    while let Some((ends, wide)) = boxes.pop() {
        if ruled_out(squares, ends, wide) || !may(ends, wide) {
            continue;
        }
        if wide <= FINE || found(ends.map(|end| end + wide / 2)) {
            return true;
        }
        let half = wide / 2;
        for part in 0..16 {
            let ends = std::array::from_fn(|i| ends[i] + if part >> i & 1 == 1 { wide - half } else { 0 });
            boxes.push((ends, wide - half));
        }
    }
    false
}

/// Whether a link between the two squares' places can be longer than `length` voxels.
fn can_pass(squares: [Square; 2], length: i64) -> bool {
    let longer = |ends: Ends, wide: i64| {
        let far = |i: usize| (ends[i] - ends[i + 2]).abs() + wide;
        far(0).pow(2) + far(1).pow(2) > length * length
    };
    some_placing(squares, &longer, &|_| false)
}

/// Whether the octagon of a link between the two squares' places can touch square (0, 0).
fn can_shape(squares: [Square; 2]) -> bool {
    // The generator's own octagon against the square grown by `by` voxels.
    let touches_within = |ends: Ends, by: i64| {
        let corners = octagon([ends[0], ends[1]], [ends[2], ends[3]], [0, 0]);
        meets(&corners, [-by * Q; 2], [(SQUARE + by) * Q; 2])
    };
    // The corners move by no more than 3.5 times what the ends do, the shortest link being 640 voxels, and
    // an end lies within 1.42 half sides of its box's middle; a voxel more for the corners' rounding.
    let near = |ends: Ends, wide: i64| {
        let half = wide - wide / 2;
        touches_within(ends.map(|end| end + wide / 2), 5 * half + 1)
    };
    let witness = |ends: Ends| !ruled_out(squares, ends, 0) && touches_within(ends, 0);
    some_placing(squares, &near, &witness)
}

/// The pairs of squares whose link can shape square (0, 0), the lower one first.
fn shaping_pairs() -> Vec<[Square; 2]> {
    let mut pairs = Vec::new();
    for a in Rect::around([0, 0], 3).squares() {
        for b in Rect::around(a, REACH).squares().filter(|&b| b > a && Rect::around([0, 0], 3).holds(b)) {
            if can_shape([a, b]) {
                pairs.push([a, b]);
            }
        }
    }
    pairs
}

/// The most of each thing one square asks: places drawn, places whose links are asked, places settled,
/// main roads' windows and regions whose centre is chosen. Each square it counts as drawn has its slot in
/// the tables, and each pair's lower end is among the squares whose links are looked at.
fn most_asked(pairs: &[[Square; 2]]) -> [usize; 5] {
    let mut most = [0; 5];
    let mut asked = Asked::new();
    for square in Rect::around([1, 1], 2).squares().filter(|s| region_of(*s) == [0, 0]) {
        let pairs: Vec<_> = pairs.iter().map(|pair| pair.map(|s| [s[0] + square[0], s[1] + square[1]])).collect();
        let origin_rect = Rect::link_origins(square);
        assert!(pairs.iter().all(|pair| origin_rect.holds(pair[0])), "a link of {square:?} is not looked for");
        let ends: BTreeSet<Square> = pairs.iter().flatten().copied().collect();
        let mut origins: BTreeSet<Square> = Rect::link_origins(square).squares().chain(ends.clone()).collect();
        let mut settled: BTreeSet<Square> = Rect::neighbours(square).squares().chain(ends.clone()).collect();
        for &[a, b] in &pairs {
            origins.extend(Rect::bore_origins(a, b).squares());
            settled.extend(Rect::bore_places(a, b).squares());
        }
        // A road leaves a place by the main roads through it, so every link at an end is asked about.
        let windows: BTreeSet<_> = ends
            .iter()
            .flat_map(|&end| PARTNERS.iter().map(move |off| [end, [end[0] + off[0], end[1] + off[1]]]))
            .flat_map(|[a, b]| windows_holding(a, b).map(|(region, axis)| (region, axis == Axis::East)))
            .collect();
        let inside: BTreeSet<Square> = windows
            .iter()
            .flat_map(|&(region, east)| window(region, if east { Axis::East } else { Axis::South }).squares())
            .collect();
        origins.extend(&inside);
        let near: BTreeSet<Square> = settled.iter().flat_map(|&s| Rect::neighbours(s).squares()).collect();
        let regions: BTreeSet<Square> = near.iter().chain(&inside).map(|&s| region_of(s)).collect();
        let mut drawn: BTreeSet<Square> =
            origins.iter().flat_map(|&s| Rect::around(s, REACH).squares()).chain(near).collect();
        drawn.extend(regions.iter().flat_map(|&region| centre_squares(region).squares()));
        asked.start(square);
        for &s in &drawn {
            // Panics for a square outside the tables.
            asked.cell(s);
        }
        let here = [drawn.len(), origins.len(), settled.len(), windows.len(), regions.len()];
        most = std::array::from_fn(|i| most[i].max(here[i]));
    }
    most
}

#[test]
fn links_and_what_a_square_asks_for_keep_their_bounds() {
    // 1882 m is the longest link, and only squares one off, one and one, and two and one have partners.
    // One offset of each shape answers for the eight turns and mirrorings of it.
    let mut joinable = BTreeSet::new();
    for x in 1..=3 {
        for z in 0..=x {
            let squares = [[0, 0], [x, z]];
            if can_pass(squares, 0) {
                joinable.insert([x, z]);
            }
            assert!(!can_pass(squares, 3764), "a link {:?} over 1882 m", [x, z]);
        }
    }
    let partners: Vec<Square> = Rect::around([0, 0], 3)
        .squares()
        .filter(|&[x, z]| joinable.contains(&[x.abs().max(z.abs()), x.abs().min(z.abs())]))
        .collect();
    assert_eq!(partners.iter().copied().collect::<BTreeSet<_>>(), BTreeSet::from(PARTNERS));
    // What rules a link out is no farther from either end than the link is long, so it lies within reach.
    const { assert!(3764 < REACH * SQUARE + 2 * MARGIN) };

    let pairs = shaping_pairs();
    let ring = |s: Square| s != [0, 0] && Rect::around([0, 0], 1).holds(s);
    let at_home = pairs.iter().filter(|pair| pair.contains(&[0, 0])).count();
    let among_neighbours = pairs.iter().filter(|pair| pair.iter().all(|&s| ring(s))).count();
    assert_eq!((pairs.len(), at_home, among_neighbours), (44, 16, 20));
    // At most 5 leave the square's own place, 12 lie between its neighbours, and each of the others counts.
    assert_eq!(5 + 12 + (pairs.len() - at_home - among_neighbours), MAX_NEAR_LINKS);

    assert_eq!(most_asked(&pairs), [PLACES, ORIGINS, SETTLED, WINDOWS, REGIONS]);
}

// --- The octagon. ---

#[test]
fn the_octagon_holds_all_of_its_link_s_corridor() {
    // A link so short that its two peaks, rounded one by one, are a few 256ths apart and in the wrong
    // order. It reaches square (0, 1), past which every other side of it lies.
    assert!(touches([1679, 1710], [2574, 1717], [0, 1]), "a side of the peak keeps a square out");
    // A long level link, so near the edge of square (0, 0) that its half width of 384 just reaches the
    // next square, and one voxel farther off.
    let (a, b) = ([1000, 1664], [3000, 1664]);
    let corners =
        [[872, 1744], [1448, 2048], [2552, 2048], [3128, 1744], [3128, 1584], [2552, 1280], [1448, 1280], [872, 1584]];
    assert_eq!(octagon(a, b, [0, 0]), corners.map(|corner| corner.map(|n| n * Q)));
    assert!(touches(a, b, [0, 1]), "384 voxels beside the link");
    assert!(!touches([1000, 1663], [3000, 1663], [0, 1]), "385 voxels beside the link");
}

// --- Ties. ---

/// Places put by hand, many of them equally far apart, by where each lies in its square.
type Grid = fn(Square) -> Spot;

const GRIDS: [(&str, Grid); 5] = [
    ("staggered by columns", |s| [1024, if s[0] & 1 == 1 { 512 } else { 1536 }]),
    ("staggered by rows", |s| [if s[1] & 1 == 1 { 512 } else { 1536 }, 1024]),
    ("all in the middle", |_| [1024, 1024]),
    ("drawn on 3 by 3 points", |s| {
        let h = noise::draw(7, 1, s);
        [320 + (h % 3) as i64 * 703, 320 + ((h >> 32) % 3) as i64 * 703]
    }),
    ("drawn on 2 by 2 points", |s| {
        let h = noise::draw(9, 1, s);
        [320 + (h % 2) as i64 * 1407, 320 + ((h >> 32) % 2) as i64 * 1407]
    }),
];

fn joined(grid: Grid, square: Square) -> Links {
    let spot = |s: Square| {
        let at = grid(s);
        [s[0] * SQUARE + at[0], s[1] * SQUARE + at[1]]
    };
    partners(square, spot, &mut 0)
}

#[test]
fn equal_links_are_told_apart_alike_from_both_ends() {
    const SIDE: i64 = 20;
    // A and B are as far apart as A and C, B and C nearer. A search that looks only at the places before
    // a link's far end by distance and square misses one of equal length, and then one end keeps a link
    // that the other drops. By the link's own order both drop it: A-B for C, and A-C for the place of
    // square (0, 0).
    let (a, b, c) = ([0, -1], [1, -1], [1, 0]);
    let columns = GRIDS[0].1;
    for (one, two, stands) in [(a, b, false), (a, c, false), (b, c, true)] {
        let both = (joined(columns, one).joins(one, two), joined(columns, two).joins(two, one));
        assert_eq!(both, (stands, stands), "{one:?} and {two:?}");
    }
    for (name, grid) in GRIDS {
        for middle in [[0, 0], [100_000, -70_000]] {
            let patch = Rect::around(middle, SIDE);
            for square in patch.squares() {
                let links = joined(grid, square);
                assert!(links.of(square).count() <= 5, "{name} {square:?}: two links at 60 degrees or less");
                for other in links.of(square) {
                    let back = joined(grid, other);
                    assert!(back.joins(other, square), "{name}: {square:?} names {other:?} and not back");
                    let third = links.of(square).find(|&third| back.joins(other, third));
                    assert_eq!(third, None, "{name}: {square:?}, {other:?} and it make a triangle");
                }
            }
            // Far from the start the way between two places may leave any patch.
            if middle != [0, 0] {
                continue;
            }
            let mut seen = BTreeSet::from([middle]);
            let mut todo = vec![middle];
            while let Some(square) = todo.pop() {
                for other in joined(grid, square).of(square) {
                    if patch.holds(other) && seen.insert(other) {
                        todo.push(other);
                    }
                }
            }
            let apart = Rect::around(middle, SIDE / 2).squares().filter(|s| !seen.contains(s)).count();
            assert_eq!(apart, 0, "{name}: places the start does not reach");
        }
    }
}

// --- The same everywhere. ---

/// Everything a square's map holds so far.
type Held = (NearLinks, Vec<Place>, Option<Square>);

fn held(survey: &mut Survey, square: Square) -> Held {
    let mut near = NearLinks::NONE;
    survey.near_links(&mut near);
    let places = Rect::neighbours(square).squares().map(|s| survey.place(s)).collect();
    (near, places, survey.centre(region_of(square)))
}

#[test]
fn the_same_places_whichever_is_asked_for_first() {
    let map = map();
    let mut asked = Asked::new();
    for square in [[0, 0], [-7, 12], END] {
        let squares: Vec<Square> = Rect::around(square, 2).squares().collect();
        let mut forward = Survey::new(&map, 5, square, &mut asked).expect("places");
        let first: Vec<_> = squares.iter().map(|&s| forward.place(s)).collect();
        let whole = held(&mut forward, square);
        // The tables are another square's now.
        let mut backward = Survey::new(&map, 5, square, &mut asked).expect("places");
        assert_eq!(held(&mut backward, square), whole, "links first, round {square:?}");
        let mut second: Vec<_> = squares.iter().rev().map(|&s| backward.place(s)).collect();
        second.reverse();
        assert_eq!(second, first, "places last to first, round {square:?}");
        for (&s, &place) in squares.iter().zip(&first) {
            let mut alone = Survey::new(&map, 5, s, &mut asked).expect("places");
            assert_eq!(alone.place(s), place, "{s:?} asked for alone");
        }
    }
}

/// A digest of the maps of the squares round `middle`: their near links, places, centres and countries,
/// their lists, and the ground along their roads and on a grid, with the depth at and over each.
fn digest(middle: Square) -> u64 {
    let map = roaded();
    let mut asked = Asked::new();
    let (mut builder, mut list) = (Box::new(Builder::new()), List::new());
    let mut numbers = Vec::new();
    for square in Rect::around(middle, 1).squares() {
        let mut survey = Survey::new(&map, 5, square, &mut asked).expect("places");
        let (near, places, centre) = held(&mut survey, square);
        numbers.extend(near.as_slice().iter().flatten().flatten().copied());
        for place in places {
            numbers.extend(place.at);
            numbers.extend([place.height, place.settled, place.kind.map_or(-1, |kind| kind as i64)]);
            numbers.push(survey.spacing(place.square));
            let [x, z] = place.at;
            numbers.extend(map.climate(5, x, z));
            numbers.push(map.land(5, x + 100, z - 100));
        }
        numbers.extend(centre.expect("the map has centres"));

        builder.build(&map, 5, square, &mut list);
        let corner = square.map(|n| n * SQUARE);
        let mut nodes: Vec<[i64; 2]> =
            (0..=4).flat_map(|i| (0..=4).map(move |k| [i * SQUARE / 4, k * SQUARE / 4])).collect();
        for road in &list.roads[..list.road_count] {
            numbers.extend(road.ends.into_iter().chain([road.start, road.axis]).flatten().map(i64::from));
            numbers.extend([road.len, road.stages.into(), road.kind.into(), road.main.into()].map(i64::from));
            numbers.extend(road.side.map(i64::from));
            numbers.extend(road.height.map(i64::from));
            numbers.extend(road.bores.into_iter().flatten().chain([road.bored.into()]).map(i64::from));
            let on_it = (0..=road.whole()).step_by(2048).map(|t| roads::middle(road, t).map(|at| at / Q));
            nodes.extend(on_it.filter(|at| at.iter().all(|at| (0..=SQUARE).contains(at))));
        }
        for place in &list.places[..list.place_count] {
            numbers.extend(place.at.into_iter().chain([place.height]).map(i64::from));
            numbers.extend([i64::from(place.level_radius), place.crossroads.into()]);
        }
        for [x, z] in nodes {
            let foot = list.foot(&map, 5, corner[0] + x, corner[1] + z);
            numbers.push(foot.ground);
            // Where a tunnel is, its room lies in the levels just under the ground over it.
            let top = foot.ground.div_euclid(NODE * Q) * NODE;
            numbers.extend((1..=24).map(|down| foot.depth(top - down * NODE)));
        }
    }
    numbers.iter().flat_map(|n| n.to_le_bytes()).fold(OFFSET_BASIS, fnv1a_step)
}

/// On every platform and build (D-276Z5EFVMZJ73CIW): near the start, at the world's end, where a
/// position squared would not fit, and where roads run through hills.
#[test]
fn the_map_is_pinned_across_builds() {
    let pins = (digest([0, 0]), digest([END[0] - 1, END[1] + 1]), digest([34, 29]));
    assert_eq!(pins, (0x7ef7_a74e_15ff_0fe0, 0xd43d_12ec_72f7_5077, 0x9e3b_6d1b_c11a_93c9));
}
