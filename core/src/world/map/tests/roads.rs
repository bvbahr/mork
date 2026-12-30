//! The rules of a square's roads and of the ground at a node.
// Distances and slopes are measured here apart from the arithmetic under test.
#![allow(clippy::float_arithmetic, clippy::cast_precision_loss)]

use std::collections::BTreeSet;

use crate::actors::arena::OwnedBlock;
use crate::world::light::Store;

use super::super::bend;
use super::super::costliest::{CASES, Content, ROWS};
use super::super::links::touches;
use super::super::list::ListPlace;
use super::super::road::LinkRoad;
use super::super::worst_batch::{Plan, RowKind, Targets, counts_diff, validate_all_maps};
use super::*;

/// Where the road's middle is at `t`, in 256ths from its list's square's corner.
pub(super) fn middle(road: &LinkRoad, t: i64) -> [i64; 2] {
    let [x, z] = road.axis.map(i64::from);
    let (on, len) = (t * i64::from(road.len) / road.whole(), i64::from(road.len));
    let (off, _) = road.offset(t);
    [
        i64::from(road.start[0]) + ((x * on - z * off) * Q).div_euclid(len),
        i64::from(road.start[1]) + ((z * on + x * off) * Q).div_euclid(len),
    ]
}

/// The middle of the road every 2 voxels or so.
fn samples(road: &LinkRoad) -> impl Iterator<Item = [i64; 2]> + '_ {
    (0..=road.whole()).step_by(256).map(|t| middle(road, t))
}

pub(super) fn built(builder: &mut Builder, map: &Map, seed: u64, square: Square) -> List {
    let mut list = List::new();
    builder.build(map, seed, square, &mut list);
    list
}

pub(super) fn roads(list: &List) -> &[LinkRoad] {
    &list.roads[..list.road_count]
}

/// Eight ways out from a spot, 123 voxels each.
const ROUND: [[i64; 2]; 8] = [[123, 0], [87, 87], [0, 123], [-87, 87], [-123, 0], [-87, -87], [0, -123], [87, -87]];

/// The first squares of blocks of squares near the start, somewhere off it and at the world's end.
const BLOCKS: [Square; 3] = [[-1, -1], [-7, 12], [END[0] - 1, END[1]]];

#[test]
fn a_node_is_the_same_from_every_square_that_can_ask() {
    let map = roaded();
    let mut builder = Box::new(Builder::new());
    let mut on_treads = 0;
    for first in BLOCKS {
        let lists = [[0, 0], [1, 0], [0, 1], [1, 1]]
            .map(|off| built(&mut builder, &map, 5, [first[0] + off[0], first[1] + off[1]]));
        // The two lines the four squares meet on, and the corner where they all do.
        let cross = [(first[0] + 1) * SQUARE, (first[1] + 1) * SQUARE];
        for (axis, along) in [0, 1].into_iter().flat_map(|axis| (0..=2 * SQUARE).step_by(4).map(move |n| (axis, n))) {
            let mut node = cross;
            node[1 - axis] = first[1 - axis] * SQUARE + along;
            let [x, z] = node;
            let mut seen = None;
            for list in &lists {
                let low = list.square.map(|n| n * SQUARE);
                if (0..2).any(|i| node[i] < low[i] || node[i] > low[i] + SQUARE) {
                    continue;
                }
                let foot = list.foot(&map, 5, x, z);
                let here = [-1024, 0, 190].map(|y| foot.depth(y));
                assert_eq!(*seen.get_or_insert(here), here, "{node:?} from {:?}", list.square);
                let spot = [0, 1].map(|i| (node[i] - low[i]) * Q);
                let on = |road: &LinkRoad| road.near(spot).is_some_and(|near| near.away <= 6 * Q);
                on_treads += usize::from(roads(list).iter().any(on));
            }
        }
    }
    assert!(on_treads > 20, "only {on_treads} nodes on a road were asked about");
}

/// The map with the widest, the most deeply cut and the steepest roads that load, whose ways go as far
/// out of their way as a way may to save a climb.
pub(super) fn steepest() -> Map {
    let mut map = roaded();
    for road in &mut map.roads {
        (road.half_width, road.rise, road.cut, road.tunnel) = (MAX_HALF_WIDTH, 100, MAX_CUT, 0);
    }
    map.way = map.way.map(|way| WayCosts { steep: MAX_WAY_COST, across: 0, turn: 0, ..way });
    map
}

#[test]
fn a_list_holds_all_that_shapes_its_square() {
    let map = steepest();
    let mut builder = Box::new(Builder::new());
    let content = map.places.as_ref().expect("places");
    let (mut others, mut beyond) = (0, 0);
    let mut asked = Asked::new();
    for square in BLOCKS {
        // The squares of a patch hold each other to their roads and places.
        let patch: Vec<List> =
            Rect::neighbours(square).squares().map(|near| built(&mut builder, &map, 5, near)).collect();
        for own in &patch {
            let corner = own.square.map(|n| n * SQUARE);
            // How far a point, in 256ths from the square's corner, is off the square, in voxels.
            let off_square = |at: [i64; 2]| {
                let off = at.map(|at| (-at).max(at - SQUARE * Q).max(0) as f64 / Q as f64);
                off[0].hypot(off[1])
            };
            // Every square that a road comes within 123 voxels of is one that its link is listed for.
            for road in roads(own) {
                let start = [0, 1].map(|i| corner[i] + i64::from(road.start[i]) / Q);
                let end = [0, 1].map(|i| start[i] + i64::from(road.axis[i]));
                let reached: BTreeSet<Square> = samples(road)
                    .flat_map(|at| {
                        ROUND.map(|off| [0, 1].map(|i| (corner[i] * Q + at[i] + off[i] * Q).div_euclid(SQUARE * Q)))
                    })
                    .collect();
                for square in reached {
                    assert!(touches(start, end, square), "{square:?} is reached by the road {:?}", road.ends);
                }
            }
            for list in &patch {
                let shift = [0, 1].map(|i| (list.square[i] - own.square[i]) * SQUARE * Q);
                for road in roads(list) {
                    if roads(own).iter().any(|held| held.ends == road.ends) {
                        continue;
                    }
                    others += 1;
                    let closest = samples(road)
                        .map(|at| off_square([at[0] + shift[0], at[1] + shift[1]]))
                        .fold(f64::MAX, f64::min);
                    // A node lies within 3 voxels of the closest point of the square.
                    assert!(closest >= 124.0, "{:?} lacks the road {:?}, {closest} off it", own.square, road.ends);
                }
                let place = Survey::new(&map, 5, list.square, &mut asked).expect("places").place(list.square);
                let at = [0, 1].map(|i| (place.at[i] - corner[i]) * Q);
                if off_square(at) < (content.level_radius(place.kind) + 512) as f64 {
                    let held = |held: &ListPlace| held.at.map(i64::from) == at;
                    let has = own.places[..own.place_count].iter().any(held);
                    assert!(has, "{:?} lacks the place of {:?}", own.square, list.square);
                }
            }
        }

        // From 127 voxels on a road does nothing: the ground there is the same without it.
        let own = built(&mut builder, &map, 5, square);
        let corner = square.map(|n| n * SQUARE);
        for (i, road) in roads(&own).iter().enumerate() {
            let mut without = own;
            without.roads.copy_within(i + 1..own.road_count, i);
            without.road_count -= 1;
            // Far above and below any land, where the least a bank does shows.
            let lifted = [-4000, 4000].map(|lift| {
                let mut list = own;
                list.roads[i].height = road.height.map(|height| height + lift * Q as i32);
                list
            });
            let middle_line: Vec<_> = samples(road).collect();
            for (at, t) in (0..=road.whole()).step_by(2048).map(|t| (middle(road, t), t)) {
                let ahead = middle(road, (t + 256).min(road.whole()));
                let back = middle(road, (t - 256).max(0));
                let [dx, dz] = [0, 1].map(|i| (ahead[i] - back[i]) as f64);
                let long = dx.hypot(dz);
                for out in [-150.0, -135.0, -128.0, 128.0, 135.0, 150.0] {
                    let spot = [at[0] as f64 - dz / long * out * Q as f64, at[1] as f64 + dx / long * out * Q as f64];
                    let node = spot.map(|at| (at / (Q * NODE) as f64).round() as i64 * NODE);
                    if node.iter().any(|n| !(0..=SQUARE).contains(n)) {
                        continue;
                    }
                    let away = |on: &[i64; 2]| ((on[0] - node[0] * Q) as f64).hypot((on[1] - node[1] * Q) as f64);
                    if middle_line.iter().map(away).fold(f64::MAX, f64::min) < 127.1 * Q as f64 {
                        continue;
                    }
                    beyond += 1;
                    let [x, z] = [corner[0] + node[0], corner[1] + node[1]];
                    for list in &lifted {
                        assert_eq!(
                            list.foot(&map, 5, x, z),
                            without.foot(&map, 5, x, z),
                            "{:?} at {x}, {z}",
                            road.ends
                        );
                    }
                }
            }
        }
    }
    assert!(others > 100 && beyond > 1000, "{others} roads elsewhere and {beyond} nodes beyond");
}

/// The road's direction beside `spot`, as a unit vector.
fn heading(road: &LinkRoad, along: i64) -> [f64; 2] {
    let len = i64::from(road.len);
    let (_, slant) = road.offset((along * road.whole() / len).clamp(0, road.whole()));
    let [x, z] = road.axis.map(f64::from);
    let turn = slant as f64 / (len / i64::from(road.stages)) as f64;
    let [u, v] = [x - z * turn, z + x * turn];
    let long = u.hypot(v);
    [u / long, v / long]
}

/// A tread is flat across and climbs along it no more than its road's `rise`, over every facet with its
/// corners within a facet's diagonal of the tread. The bounds are task/map-squares' for what would
/// disprove that: 6 % across, and along 1.06 times the limit and 0.5 %.
#[test]
fn a_tread_is_as_steep_as_its_road_allows() {
    let map = roaded();
    let mut builder = Box::new(Builder::new());
    let (mut facets, mut steepest) = (0, 0.0f64);
    for (seed, square) in [(5, [0, 0]), (6, [-7, 12]), (7, BLOCKS[2])] {
        let list = built(&mut builder, &map, seed, square);
        let corner = square.map(|n| n * SQUARE);
        for road in roads(&list) {
            let kind = &map.roads[usize::from(road.kind)];
            let reach = kind.half_width * Q + NODE * Q * 181 / 128;
            let cells: BTreeSet<[i64; 2]> = samples(road)
                .step_by(2)
                .flat_map(|at| {
                    let cell = at.map(|at| at.div_euclid(NODE * Q));
                    (-3..=3).flat_map(move |i| (-3..=3).map(move |k| [cell[0] + i, cell[1] + k]))
                })
                .filter(|cell| cell.iter().all(|&n| (0..SQUARE / NODE).contains(&n)))
                .collect();
            for [i, k] in cells {
                for half in [[[0, 0], [1, 0], [1, 1]], [[0, 0], [0, 1], [1, 1]]] {
                    let nodes = half.map(|[di, dk]| [(i + di) * NODE, (k + dk) * NODE]);
                    let near = nodes.map(|node| road.near(node.map(|n| n * Q)).filter(|near| near.away <= reach));
                    let [Some(a), Some(_), Some(c)] = near else {
                        continue;
                    };
                    let h = nodes.map(|[x, z]| list.foot(&map, seed, corner[0] + x, corner[1] + z).ground as f64);
                    let rise = |from: usize, to: usize| (h[to] - h[from]) / (NODE * Q) as f64;
                    let gradient = if half[1] == [1, 0] { [rise(0, 1), rise(1, 2)] } else { [rise(1, 2), rise(0, 1)] };
                    let [u, v] = heading(road, (a.along + c.along) / 2);
                    let along = (gradient[0] * u + gradient[1] * v).abs();
                    let across = (gradient[1] * u - gradient[0] * v).abs();
                    let limit = kind.rise as f64 / 100.0;
                    assert!(along <= 1.06 * limit + 0.005, "{along} along {:?} at {nodes:?}", road.ends);
                    assert!(across <= 0.06, "{across} across {:?} at {nodes:?}", road.ends);
                    steepest = steepest.max(along / limit);
                    facets += 1;
                }
            }
        }
    }
    assert!(facets > 10_000 && steepest > 0.9, "{facets} facets, the steepest {steepest} of its limit");
}

/// Two roads of one place, 10 voxels apart in height where their level parts still overlap: across both the
/// ground passes from the one's height to the other's with no step at either edge.
#[test]
fn level_parts_that_overlap_blend_their_heights() {
    let map = roaded();
    let mut list = List::new();
    let apart = 10 * Q;
    for (i, (axis, height)) in [([1000i16, 0], 0), ([1000, 250], apart)].into_iter().enumerate() {
        let [x, z] = axis.map(i64::from);
        list.roads[i] = LinkRoad {
            start: [1000 * Q as i32; 2],
            axis,
            len: ((x * x + z * z) * Q * Q).isqrt() as i32,
            stages: 16,
            height: [height as i32; STATIONS],
            ..LinkRoad::NONE
        }
        .with_line();
    }
    list.road_count = 2;
    // Across the two, 64 voxels out: the first alone, then both over 10 voxels or so, then the second alone.
    let across: Vec<i64> = (988..=1028).map(|z| list.foot(&map, 5, 1064, z).ground).collect();
    assert_eq!((across[0], across[across.len() - 1]), (0, apart));
    for step in across.windows(2) {
        assert!((0..=apart / 4).contains(&(step[1] - step[0])), "{across:?}");
    }
}

/// A crossroads at the world's floor beside land at its roof: as far as 352 voxels its bank is as it was, and
/// it has met the land well before it does nothing, so that no step is left at that end.
#[test]
fn a_place_s_bank_meets_any_land() {
    let mut map = roaded();
    let land = i64::from(MAX_Y) - 1;
    // The farmland alone.
    map.countries = vec![map.countries[1].clone()];
    map.countries[0].base = land;
    (map.countries[0].octaves, map.countries[0].push, map.start) = ([0; 4], 0, None);
    let mut list = List::new();
    let height = i64::from(MIN_Y) * Q;
    list.places[0] =
        ListPlace { at: [1000 * Q as i32; 2], height: height as i32, level_radius: 0, crossroads: true, kind: u8::MAX };
    list.place_count = 1;
    let ground = |out: i64| list.foot(&map, 5, 1000 + out, 1000).ground;
    assert_eq!(ground(352), height + (352 / 4) * Q + 352 * 352 * Q / 256);
    // The nodes on both sides of 512 voxels, and the last before it that the old bank held far below.
    for out in [480, 508, 512, 516] {
        assert_eq!(ground(out), land * Q, "{out} out");
    }
}

/// The most the nearest point found for a spot within 30.83 voxels of the road's middle lies off the true
/// one along the link, in voxels, over the spots of a grid along `range` of its chord, and how many there
/// were. The true one is searched for here, over the curve reckoned apart, in the chord's coordinates.
pub(super) fn nearest_error(road: &LinkRoad, range: std::ops::Range<f64>) -> (f64, usize) {
    let stages = usize::from(road.stages);
    let [ax, az] = road.axis.map(f64::from);
    let chord = ax.hypot(az);
    let (long, stage) = (f64::from(road.len) / Q as f64, f64::from(road.len) / Q as f64 / stages as f64);
    let station = |i: usize| f64::from(road.side[i]) * OFFSET_UNIT as f64 / Q as f64;
    let off = |x: f64| {
        let control = |i: i64| match usize::try_from(i) {
            Err(_) => 2.0 * station(0) - station(1),
            Ok(i) if i > stages => 2.0 * station(stages) - station(stages - 1),
            Ok(i) => station(i),
        };
        let t = x / stage + 0.5;
        let (i, f) = (t.floor() as i64, t - t.floor());
        control(i - 1) * (1.0 - f) * (1.0 - f) / 2.0 + control(i) * (0.5 + f - f * f) + control(i + 1) * f * f / 2.0
    };
    let (mut spots, mut worst) = (0, 0.0f64);
    let mut a = range.start.max(-31.0);
    while a < range.end.min(long + 31.0) {
        let on = off(a.clamp(0.0, long));
        for k in -14..=14 {
            let c = on + f64::from(k) * 2.14;
            // The spot in the world's 256ths, and where it then lies along the chord and across it.
            let spot = [ax * a - az * c, az * a + ax * c].map(|at| (at / chord * Q as f64).round() as i64);
            let [x, z] = spot.map(|at| at as f64 / Q as f64);
            let [a_, c_] = [(x * ax + z * az) / chord, (z * ax - x * az) / chord];
            let away = |x: f64| (x - a_).hypot(off(x) - c_);
            let (low, high) = ((a_ - 40.0).max(0.0), (a_ + 40.0).min(long));
            let samples = (0..).map(|k| low + f64::from(k)).take_while(|&x| x <= high);
            let Some(best) = samples.min_by(|&p, &q| away(p).total_cmp(&away(q))) else {
                continue;
            };
            let (mut from, mut to) = ((best - 1.0).max(0.0), (best + 1.0).min(long));
            for _ in 0..40 {
                let third = (to - from) / 3.0;
                if away(from + third) < away(to - third) {
                    to -= third;
                } else {
                    from += third;
                }
            }
            if away(from) > 30.83 {
                continue;
            }
            let found = road.near(spot).expect("a spot by the road").along as f64 / Q as f64;
            worst = worst.max((found - from).abs());
            spots += 1;
        }
        a += 2.18;
    }
    (worst, spots)
}

/// Within the cover's strip and a node's reach of a road's middle, 30.83 voxels, the nearest point found lies
/// within a tenth of a voxel of the true one along the link: at an end the road leaves aslant, and in the
/// tightest bends it may have.
#[test]
fn the_nearest_point_holds_in_the_cover_s_strip() {
    // The shortest stage a link has, so the sharpest slant and bend.
    let (stage, side) = (61, [0i8, 2, 4, 5, 5, 4, 2, 0, -1, -1, 0]);
    let stages = side.len() - 1;
    let long = stage * stages as i64;
    let mut road =
        LinkRoad { axis: [long as i16, 0], len: (long * Q) as i32, stages: stages as u8, ..LinkRoad::NONE }.with_line();
    road.side[..side.len()].copy_from_slice(&side.map(|lane| i16::from(lane) * LANE_UNITS as i16));
    road.finish_aabb();
    let (worst, spots) = nearest_error(&road, -31.0..420.0);
    assert!(spots > 5000 && worst < 0.1, "{spots} spots, the worst {worst}");
}

/// What each of `Case::rows` may come to: the very caps the worst batch runs at.
const CAPS: Counts = Targets::PROVEN.counts;

const ROW_NAMES: [&str; ROWS] = [
    "places",
    "way lands",
    "cut lands",
    "wall lands",
    "cover lands",
    "lone lands",
    "nodes shaped",
    "nodes looked at",
    "search steps",
    "links looked through",
    "link tests",
    "reserve tests",
    "heights held",
    "third places",
    "main road work",
    "chord lands",
];

/// Builds the list and holds its work to every cap. Nothing is allocated for it.
fn under_caps(builder: &mut Builder, map: &Map, seed: u64, square: Square, list: &mut List) -> Counts {
    let allocations = mork_test_support::thread_allocations();
    let counts = builder.build(map, seed, square, list);
    assert_eq!(mork_test_support::thread_allocations(), allocations, "{square:?}: allocated");
    assert_eq!(counts.plots + counts.lone_node_lands, counts.lone_lands, "{square:?}: lone lands split");
    for ((what, cap), count) in ROW_NAMES.into_iter().zip(CAPS.rows()).zip(counts.rows()) {
        assert!(count <= cap, "{square:?}: {what} {count} of {cap}");
    }
    let bores: u32 = list.roads[..list.road_count].iter().map(|road| u32::from(road.bored)).sum();
    let others = [
        ("lands", counts.lands(), CAPS.lands()),
        ("origins", counts.origins, CAPS.origins),
        ("settled", counts.settled, CAPS.settled),
        ("windows", counts.windows, CAPS.windows),
        ("centres", counts.centres, CAPS.centres),
        ("plots", counts.plots, CAPS.plots),
        ("lone node lands", counts.lone_node_lands, CAPS.lone_node_lands),
        ("bores", bores, CAPS.near_links * MAX_BORES as u32),
        ("resets", counts.resets, CAPS.resets),
        ("near touches", counts.near_touches, CAPS.near_touches),
        ("near links", counts.near_links, CAPS.near_links),
        ("centre scans", counts.centre_scans, CAPS.centre_scans),
        ("window scans", counts.window_scans, CAPS.window_scans),
        ("settle checks", counts.settle_checks, CAPS.settle_checks),
        ("is_main calls", counts.is_main_calls, CAPS.is_main_calls),
        ("predecessors marked", counts.predecessors_marked, CAPS.predecessors_marked),
        ("lean calls", counts.lean_calls, CAPS.lean_calls),
        ("lean pairs", counts.lean_pairs, CAPS.lean_pairs),
        ("way links", counts.way_links, CAPS.way_links),
        ("way stages", counts.way_stages, CAPS.way_stages),
        ("profile calls", counts.profile_calls, CAPS.profile_calls),
        ("profile stations", counts.profile_stations, CAPS.profile_stations),
        ("profile rejected", counts.profile_rejected, CAPS.profile_rejected),
        ("cut rejected", counts.cut_rejected, CAPS.cut_rejected),
        ("tunnel places loaded", counts.tunnel_places_loaded, CAPS.tunnel_places_loaded),
        ("tunnel links loaded", counts.tunnel_links_loaded, CAPS.tunnel_links_loaded),
        ("measure speeds", counts.measure_speeds, CAPS.measure_speeds),
        ("free calls", counts.free_calls, CAPS.free_calls),
        ("walk tests", counts.walk_tests, CAPS.walk_tests),
        ("mouth checks", counts.mouth_checks, CAPS.mouth_checks),
        ("bore runs", counts.bore_runs, CAPS.bore_runs),
        ("bore grow steps", counts.bore_grow_steps, CAPS.bore_grow_steps),
        ("room checks", counts.room_checks, CAPS.room_checks),
        ("bore tries", counts.bore_tries, CAPS.bore_tries),
        ("cover rejected", counts.cover_rejected, CAPS.cover_rejected),
        ("bores rejected", counts.bores_rejected, CAPS.bores_rejected),
        ("strip cols", counts.strip_cols, CAPS.strip_cols),
        ("strip advances", counts.strip_advances, CAPS.strip_advances),
        ("lone clear calls", counts.lone_clear_calls, CAPS.lone_clear_calls),
        ("lone clear places", counts.lone_clear_places, CAPS.lone_clear_places),
        ("lone clear roads", counts.lone_clear_roads, CAPS.lone_clear_roads),
        ("lone floor calls", counts.lone_floor_calls, CAPS.lone_floor_calls),
        ("lone floor points", counts.lone_floor_points, CAPS.lone_floor_points),
        ("lone spots rejected", counts.lone_spots_rejected, CAPS.lone_spots_rejected),
    ];
    for (what, count, cap) in others {
        assert!(count <= cap, "{square:?}: {what} {count} of {cap}");
    }
    counts
}

/// The caps of task/map-squares on the work of one square.
#[test]
fn a_square_s_work_stays_under_its_caps() {
    let mut crowded = roaded();
    let places = crowded.places.as_mut().expect("places");
    places.spacing = Spacing { least: 0, more: 0, stretch: 0 };
    for country in &mut crowded.countries {
        country.odds = vec![100, 0, 100];
    }
    // The builder and the list lie in one block, as a client's workers have them.
    let mut block = OwnedBlock::new(size_of::<Builder>() + size_of::<List>() + 8);
    let arena = block.arena();
    let builder = &mut arena.buf(1, Builder::new()).expect("room")[0];
    let list = &mut arena.buf(1, List::new()).expect("room")[0];
    let mut done = [0; ROWS];
    // The last with a lone building of the largest size wanted on every plot.
    let sample =
        [(roaded(), 5, [3, 3]), (crowded, 9, [3, 3]), (roaded(), 5, [34, 29]), (Content::PLAIN.map(), 5, [3, 3])];
    for (map, seed, middle) in sample {
        for square in Rect::neighbours(middle).squares() {
            let c = under_caps(builder, &map, seed, square, list);
            for (total, count) in done.iter_mut().zip(c.rows()) {
                *total += count;
            }
            // Work that every square has, with a hill or without one.
            assert!([c.places, c.way_lands, c.cut_lands, c.search_steps].iter().all(|&n| n > 0), "{square:?}: {c:?}");
        }
    }
    assert!(done.iter().all(|&count| count > 0), "{done:?}");
    // Links are looked through that no test of a point is made against.
    assert!(done[9] > done[10], "{} looked through, {} tests", done[9], done[10]);
    // The costliest squares that a search found, the dearest first, each still what it was found to be,
    // and building the dearest without counting yields the same list. All of them: the reference machine
    // times them by their rows, and a row that the ways have moved off is seen here first.
    for (idx, case) in CASES.iter().enumerate() {
        let map = case.content.map();
        let c = under_caps(builder, &map, case.seed, case.square, list);
        assert_eq!(c.rows(), case.rows, "{:?} {} {:?}", case.content, case.seed, case.square);
        if idx == 0 {
            let mut uncounted = Box::new(List::new());
            builder.build_uncounted(&map, case.seed, case.square, &mut uncounted);
            assert_eq!(uncounted.square, list.square, "counting changed {:?}", case.square);
            assert_eq!(
                uncounted.places[..uncounted.place_count],
                list.places[..list.place_count],
                "counting changed places of {:?}",
                case.square
            );
            assert_eq!(
                uncounted.roads[..uncounted.road_count],
                list.roads[..list.road_count],
                "counting changed roads of {:?}",
                case.square
            );
            assert_eq!(
                uncounted.lone[..uncounted.lone_count],
                list.lone[..list.lone_count],
                "counting changed lone of {:?}",
                case.square
            );
        }
    }
    // A window without a way, its first centre cut off: the search looks its 60 squares over for that centre,
    // and once more to find nothing left, and both looks are work.
    let (map, mut asked) = (roaded(), Asked::new());
    let mut survey = Survey::new(&map, 5, [0, 0], &mut asked).expect("places");
    let centre = survey.centre_of([0, 0]);
    survey.links(centre);
    survey.asked.cut_off(centre);
    survey.seek([0, 0], Axis::East);
    assert_eq!(survey.asked.counts.main_road_work, 2 * 60);
}

/// The worst batch validates every lawful map, reaches every land and made-up target on the proven caps
/// within +10 % of total target lands, isolates every make-up to a single counter row,
/// allocates nothing when uncounted, and returns identical digests with or without counting.
#[test]
fn worst_batch_reaches_targets_and_matches_uncounted() {
    validate_all_maps().expect("all worst-batch maps must validate as lawful content");
    assert_eq!(CAPS.lands(), 116_101);

    let mut plan = Plan::new();
    let prep = plan.prepare(&Targets::PROVEN);

    // Rows that MUST reach >= target (all land rows, made-up rows, and core phase counters).
    let must_reach = [
        "total_lands",
        "places",
        "origins",
        "settled",
        "windows",
        "way_lands",
        "cut_lands",
        "chord_lands",
        "wall_lands",
        "cover_lands",
        "plots",
        "lone_node_lands",
        "lone_lands",
        "nodes_shaped",
        "third_places",
        "main_road_work",
        "heights_held",
        "links_looked",
        "link_tests",
        "reserve_tests",
        "resets",
        "near_touches",
        "near_links",
        "centre_scans",
        "window_scans",
        "settle_checks",
        "is_main_calls",
        "way_links",
        "way_stages",
        "profile_calls",
        "profile_stations",
        "cut_rejected",
        "tunnel_places_loaded",
        "tunnel_links_loaded",
        "measure_speeds",
        "free_calls",
        "walk_tests",
        "mouth_checks",
        "bore_runs",
        "room_checks",
        "strip_advances",
        "lone_clear_calls",
        "lone_clear_places",
        "lone_clear_roads",
        "lone_floor_calls",
        "lone_spots_rejected",
        "lone_near",
    ];
    assert_eq!(prep.report.lone_near_target, 233_472, "the cap on lone_near");
    assert!(prep.report.witnesses.all_held(), "the batch missed witnesses: {:?}", prep.report.witnesses.failures());
    for row in prep.report.rows() {
        if row.kind == RowKind::Witness {
            assert!(row.total() >= 1, "the batch's witness {} was not taken", row.name);
        } else if must_reach.contains(&row.name) {
            assert!(
                row.total() >= row.target,
                "the batch's required row {} fell short ({} < {})",
                row.name,
                row.total(),
                row.target
            );
        }
    }
    assert_eq!(counts_diff(&prep.report.total_counts, &prep.report.whole_counts), prep.report.makeup_counts);

    let before = mork_test_support::thread_allocations();
    let digest = plan.run_uncounted(&prep);
    assert_eq!(mork_test_support::thread_allocations(), before, "the uncounted batch allocated");
    assert_eq!(digest, prep.report.digest, "counting changed the batch's digest");
}

/// The squares' roads where content lays them in bends: each inside the corridor and the guards, the same
/// from every square that lists it, and most of them bent.
#[test]
fn roads_in_bends_keep_the_guards_and_are_the_same_from_every_square() {
    let map = roaded();
    let mut builder = Box::new(Builder::new());
    let mut seen = std::collections::BTreeMap::new();
    let (mut bent, mut told_twice) = (0, 0);
    for square in Rect::neighbours([3, 3]).squares().chain(Rect::neighbours([-9, 4]).squares()) {
        let list = built(&mut builder, &map, 5, square);
        for road in roads(&list) {
            let stages = usize::from(road.stages);
            let long = i64::from(road.len) / stages as i64;
            let side: Vec<i64> = road.side[..=stages].iter().map(|&at| i64::from(at)).collect();
            assert_eq!((side[0], side[stages]), (0, 0));
            for (i, &at) in side.iter().enumerate() {
                assert!(at.abs() <= bend::most_lanes(i, stages) * LANE_UNITS, "{at} at {i} of {stages}");
            }
            assert!(side.windows(2).all(|w| (w[1] - w[0]).abs() <= most_slant(long)), "{side:?}");
            assert!(side.windows(3).all(|w| (w[2] - 2 * w[1] + w[0]).abs() <= most_bend(long)), "{side:?}");
            let told = (road.side, road.height, road.kind, road.stages);
            if let Some(before) = seen.insert(road.ends, told) {
                assert_eq!(before, told, "{:?} from {square:?}", road.ends);
                told_twice += 1;
            } else {
                bent += usize::from(side.iter().any(|at| at % LANE_UNITS != 0));
            }
        }
    }
    assert!(told_twice > 10 && bent * 2 > seen.len(), "{bent} bent of {}, {told_twice} told twice", seen.len());
}
