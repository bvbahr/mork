//! The rules of road tunnels, each held on the finished ground and against what the search itself reads,
//! reckoned apart where it can be.
// Distances are measured here apart from the arithmetic under test.
#![allow(clippy::float_arithmetic, clippy::cast_precision_loss)]

use std::collections::{BTreeMap, BTreeSet};

use super::super::road::{LinkRoad, Near};
use super::super::tunnel::{BEFORE, TRIED, Tunnels, Walk, bore_of, covers, strip};
use super::roads::{built, roads};
use super::*;

/// Squares of `roaded()` with tunnels, by their seeds. Among them: the narrowest road with two bores,
/// bores of 450 voxels and more, the widest road, tunnels that cross into the next square, one on the
/// bank of a city, one that only the cover keeps out of the hill, and in the last square one held back by
/// a link from its own road's place.
const SET: [(u64, Square); 8] = [
    (5, [1, -8]),
    (5, [31, 30]),
    (5, [34, 29]),
    (7, [-9, 9]),
    (7, [-16, 23]),
    (8, [5, -7]),
    (12, [-6, 3]),
    (6, [38, 29]),
];

/// The lists round a seed's tunnels, each built when first asked for.
struct World {
    map: Map,
    seed: u64,
    builder: Box<Builder>,
    lists: BTreeMap<Square, List>,
}

impl World {
    fn new(seed: u64) -> Self {
        Self { map: roaded(), seed, builder: Box::new(Builder::new()), lists: BTreeMap::new() }
    }

    fn list(&mut self, square: Square) -> &List {
        let Self { map, seed, builder, lists } = self;
        lists.entry(square).or_insert_with(|| built(builder, map, *seed, square))
    }

    /// The column at `at`, in voxels of the world, as its square's list has it.
    fn foot(&mut self, at: [i64; 2]) -> Foot {
        let (map, seed) = (self.map.clone(), self.seed);
        self.list(at.map(|at| at.div_euclid(SQUARE))).foot(&map, seed, at[0], at[1])
    }

    /// The roads of `square`'s list that have tunnels.
    fn tunnelled(&mut self, square: Square) -> Vec<LinkRoad> {
        roads(self.list(square)).iter().filter(|road| road.bored > 0).copied().collect()
    }
}

/// How far along the road's straight line `near` lies inside the bore, in 256ths of a voxel.
fn inside(road: &LinkRoad, bore: [i32; 2], near: &Near) -> i64 {
    let inside = (near.stage - i64::from(bore[0])).min(i64::from(bore[1]) - near.stage);
    (inside * i64::from(road.len)).div_euclid(road.whole())
}

/// Every node within `wide` voxels of the road's middle round a bore and `past` voxels beyond its ends,
/// found by looking at all of a box: in voxels from the list's square's corner.
fn round(road: &LinkRoad, bore: [i32; 2], wide: i64, past: i64) -> Vec<([i64; 2], Near)> {
    let spots = (bore[0]..=bore[1]).step_by(512).map(|t| road.point(t.into())).chain([road.point(bore[1].into())]);
    let (mut low, mut high) = ([i64::MAX; 2], [i64::MIN; 2]);
    for spot in spots {
        for i in 0..2 {
            low[i] = low[i].min(spot[i] / Q);
            high[i] = high[i].max(spot[i] / Q);
        }
    }
    let reach = wide + past + 8;
    let range = |i: usize| ((low[i] - reach).div_euclid(NODE)..=(high[i] + reach).div_euclid(NODE)).map(|n| n * NODE);
    range(1)
        .flat_map(|z| range(0).map(move |x| [x, z]))
        .filter_map(|at| road.near(at.map(|at| at * Q)).filter(|near| near.away <= wide * Q).map(|near| (at, near)))
        .collect()
}

/// The node level at or under a height in 256ths, in voxels.
fn level(height: i64) -> i64 {
    height.div_euclid(NODE * Q) * NODE
}

#[test]
fn a_tunnel_is_closed_round_its_room_and_floored_as_the_tread_is() {
    let (mut rooms, mut across_mouths) = (0, 0);
    for (seed, square) in SET {
        let mut world = World::new(seed);
        let corner = square.map(|n| n * SQUARE);
        let global = |at: [i64; 2]| [corner[0] + at[0], corner[1] + at[1]];
        for road in world.tunnelled(square) {
            let half = world.map.roads[usize::from(road.kind)].half_width;
            for &bore in &road.bores[..usize::from(road.bored)] {
                // The room's columns from 7 m behind both mouths on, each with its lowest and highest node.
                let mut middle: BTreeMap<[i64; 2], (i64, i64)> = BTreeMap::new();
                for (at, near) in round(&road, bore, half + BORE_SIDE, 0) {
                    let within = inside(&road, bore, &near);
                    if within < 0 {
                        continue;
                    }
                    let foot = world.foot(global(at));
                    let (floor, top) = (level(near.height + NODE * Q - 1), level(near.height + BORE_CROWN * Q));
                    for y in (floor..=top).step_by(4) {
                        assert!(foot.depth(y) <= 0, "rock in the room at {at:?} {y}, seed {seed} {square:?}");
                    }
                    // From 7 m behind a mouth, no open node within two nodes of the room.
                    if within < 14 * Q {
                        continue;
                    }
                    middle.insert(at, (floor, top));
                    rooms += 1;
                    for (dx, dz) in (-2..=2).flat_map(|x| (-2..=2).map(move |z| (x * NODE, z * NODE))) {
                        let beside = global([at[0] + dx, at[1] + dz]);
                        let ground = world.foot(beside).ground;
                        assert!(ground > (top + 2 * NODE) * Q, "open by the room at {at:?}, seed {seed} {square:?}");
                    }
                }
                let cell = middle.keys().any(|&[x, z]| {
                    let corners =
                        [[0, 0], [NODE, 0], [0, NODE], [NODE, NODE]].map(|[i, k]| middle.get(&[x + i, z + k]));
                    let Some(levels) = corners.into_iter().collect::<Option<Vec<_>>>() else {
                        return false;
                    };
                    let floor = levels.iter().map(|levels| levels.0).max().unwrap_or(0);
                    levels.iter().all(|levels| floor + NODE <= levels.1)
                });
                assert!(cell, "no cell of room in the bore {bore:?}, seed {seed} {square:?} {:?}", road.ends);
                // Every facet within a diagonal of the tread, in the bore, before it and across its mouths: at
                // each level its surface may pass, the field is the road's height over the node alone.
                let reach = half * Q + NODE * Q * 181 / 128;
                let nodes: BTreeMap<[i64; 2], Near> = round(&road, bore, half + 6, 16)
                    .into_iter()
                    .filter(|(_, near)| near.away <= reach && inside(&road, bore, near) >= -16 * Q)
                    .collect();
                for &[x, z] in nodes.keys() {
                    for half in [[[0, 0], [4, 0], [4, 4]], [[0, 0], [0, 4], [4, 4]]] {
                        let corners = half.map(|[dx, dz]| [x + dx, z + dz]);
                        let near: Vec<Near> = corners.iter().filter_map(|at| nodes.get(at).copied()).collect();
                        if near.len() < 3 {
                            continue;
                        }
                        let low = level(near.iter().map(|near| near.height).min().unwrap_or(0));
                        let high = level(near.iter().map(|near| near.height).max().unwrap_or(0) + NODE * Q - 1);
                        for (at, near) in corners.into_iter().zip(&near) {
                            let foot = world.foot(global(at));
                            for y in (low..=high).step_by(4) {
                                let flat = near.height - y * Q;
                                assert_eq!(foot.depth(y), flat, "{at:?} {y}, seed {seed} {square:?}");
                            }
                        }
                        let into = near.iter().filter(|near| inside(&road, bore, near) >= 0).count();
                        across_mouths += usize::from(into == 1 || into == 2);
                    }
                }
            }
        }
    }
    assert!(rooms > 1000 && across_mouths > 50, "{rooms} rooms, {across_mouths} facets across mouths");
}

/// The cover reads each node's ground as the finished list has it, from whichever square it is sought.
#[test]
fn the_cover_reads_the_ground_that_the_list_will_have() {
    let mut nodes = 0;
    let mut asked = Asked::new();
    let mut tunnels = Box::new(Tunnels::new());
    for (seed, square) in SET {
        let mut world = World::new(seed);
        let corner = square.map(|n| n * SQUARE);
        for road in world.tunnelled(square) {
            let ends = road.ends.map(|end| end.map(i64::from));
            let wide = world.map.roads[usize::from(road.kind)].half_width + BORE_SIDE + 14;
            let map = world.map.clone();
            let mut survey = Survey::new(&map, seed, square, &mut asked).expect("places");
            tunnels.load(&mut survey, ends);
            for &bore in &road.bores[..usize::from(road.bored)] {
                strip(&road, bore.map(i64::from), wide, |at, _| {
                    nodes += 1;
                    let read = tunnels.ground(&map, seed, square, &road, at);
                    let have = world.foot([corner[0] + at[0], corner[1] + at[1]]).ground;
                    assert_eq!(read, have, "{at:?}, seed {seed} {square:?}");
                    true
                });
            }
        }
    }
    assert!(nodes > 2000, "{nodes} nodes");

    // No place's bank reaches the ground over a tunnel of these seeds, so a road is laid through one that
    // does, high enough that its own cover leaves the land as the places have it.
    let mut world = World::new(5);
    let map = world.map.clone();
    let mut list = *world.list([0, 0]);
    let mut bare = list;
    bare.place_count = 0;
    let [x, z] = (400..SQUARE - 400)
        .step_by(64)
        .flat_map(|x| (400..SQUARE - 400).step_by(64).map(move |z| [x, z]))
        .find(|&[x, z]| list.foot(&map, 5, x, z).ground != bare.foot(&map, 5, x, z).ground)
        .expect("a bank that bends the ground");
    let height = bare.foot(&map, 5, x, z).ground + 200 * Q;
    let road = LinkRoad {
        start: [(x - 320) * Q, z * Q].map(|at| at as i32),
        axis: [640, 0],
        len: 640 * Q as i32,
        stages: 10,
        kind: 2,
        height: [height as i32; STATIONS],
        bores: [[4096, 9 * 4096], [0; 2], [0; 2], [0; 2]],
        bored: 1,
        ..LinkRoad::NONE
    }
    .with_line();
    (list.roads[0], list.road_count) = (road, 1);
    let mut survey = Survey::new(&map, 5, [0, 0], &mut asked).expect("places");
    tunnels.load(&mut survey, [[0, 0], [1, 0]]);
    let mut bent = 0;
    strip(&road, [4096, 9 * 4096], 30, |at, _| {
        let have = list.foot(&map, 5, at[0], at[1]).ground;
        assert_eq!(tunnels.ground(&map, 5, [0, 0], &road, at), have, "{at:?}");
        bent += usize::from(have != bare.foot(&map, 5, at[0], at[1]).ground);
        true
    });
    assert!(bent > 0, "no node of the strip on a bank");
}

#[test]
fn a_node_beside_a_bore_is_the_same_from_every_square_that_can_ask() {
    let mut nodes = 0;
    for (seed, square) in SET {
        let mut world = World::new(seed);
        let map = world.map.clone();
        let corner = square.map(|n| n * SQUARE);
        for road in world.tunnelled(square) {
            for &bore in &road.bores[..usize::from(road.bored)] {
                for (at, near) in round(&road, bore, 40, 0) {
                    let node = [corner[0] + at[0], corner[1] + at[1]];
                    // The squares that hold this node: more than one on their borders.
                    let holds = |i: usize| {
                        let own = node[i].div_euclid(SQUARE);
                        (own - i64::from(node[i].rem_euclid(SQUARE) == 0))..=own
                    };
                    let squares: Vec<Square> = holds(0).flat_map(|x| holds(1).map(move |z| [x, z])).collect();
                    if squares.len() < 2 {
                        continue;
                    }
                    nodes += 1;
                    let mut seen = None;
                    for other in squares {
                        let foot = world.list(other).foot(&map, seed, node[0], node[1]);
                        let h = level(near.height);
                        let here = [-1024, h - 4, h, h + 8, h + 16].map(|y| foot.depth(y));
                        assert_eq!(*seen.get_or_insert(here), here, "{node:?} from {other:?}, seed {seed}");
                    }
                }
            }
        }
    }
    assert!(nodes > 20, "{nodes} nodes on borders");
}

/// `roaded()` with land that lies `height` voxels high everywhere.
fn flat(height: i64) -> Map {
    let mut map = roaded();
    map.countries.truncate(1);
    map.countries[0].base = height;
    (map.countries[0].octaves, map.countries[0].push, map.start) = ([0; 4], 0, None);
    map
}

/// The room of a level road ends 12 voxels up. Ground 20 over the road is 4 m of rock over that, but the
/// node at 20 is then open two above the room, so a cell of the layer round it is not all rock.
#[test]
fn the_cover_asks_for_a_whole_layer_of_rock_round_the_room() {
    let road = LinkRoad {
        start: [200 * Q as i32, 1000 * Q as i32],
        axis: [1024, 0],
        len: 1024 * Q as i32,
        stages: 16,
        kind: 2,
        bores: [[2 * 4096, 14 * 4096], [0; 2], [0; 2], [0; 2]],
        bored: 1,
        ..LinkRoad::NONE
    }
    .with_line();
    let mut asked = Asked::new();
    let mut tunnels = Box::new(Tunnels::new());
    let holds = [19, 20, 21].map(|height| {
        let map = flat(height);
        let mut survey = Survey::new(&map, 5, [0, 0], &mut asked).expect("places");
        tunnels.load(&mut survey, [[0, 0], [1, 0]]);
        tunnels.covered(&mut survey, &road, [2 * 4096, 14 * 4096])
    });
    assert_eq!(holds, [false, false, true]);
}

/// Beyond `ROAD_REACH` a bore is not there, so no square has to hold a road for what its bore would take
/// from the depth far under the ground beside it.
#[test]
fn a_bore_does_nothing_from_where_its_road_does_nothing() {
    let map = flat(25);
    let mut list = List::new();
    list.roads[0] = LinkRoad {
        start: [1000 * Q as i32; 2],
        axis: [1024, 0],
        len: 1024 * Q as i32,
        stages: 16,
        bores: [[0, 16 * 4096], [0; 2], [0; 2], [0; 2]],
        bored: 1,
        ..LinkRoad::NONE
    }
    .with_line();
    list.road_count = 1;
    let depth = |out: i64| list.foot(&map, 5, 1512, 1000 + out).depth(-600) / Q;
    assert_eq!((depth(126), depth(130)), (600, 625));
}

/// The floor in the first voxel behind a mouth is the bore's, so the ground there may not lie under the
/// road, though it need not yet cover anything.
#[test]
fn a_mouth_s_floor_is_not_under_the_road() {
    let road = LinkRoad {
        start: [200 * Q as i32, 1000 * Q as i32],
        axis: [1024, 0],
        len: 1024 * Q as i32,
        stages: 16,
        kind: 2,
        bores: [[2 * 4096, 14 * 4096], [0; 2], [0; 2], [0; 2]],
        bored: 1,
        ..LinkRoad::NONE
    }
    .with_line();
    let map = roaded();
    // The mouth is at x 328, and so are its nodes.
    let holds = |node: i64| {
        let ground = |at: [i64; 2]| if at == [328, 1004] { node } else { 100 * Q };
        covers(&road, &map.roads[2], [2 * 4096, 14 * 4096], ground).2
    };
    assert_eq!((holds(-Q), holds(0)), (false, true));
}

/// Tests 9 voxels apart, gone over with a bore for each run that has to have one. Each of `deep` is a
/// stretch that may be bored, with the test in it that has to be, and `cuts` are tests deeper than a cut.
fn bores_of(deep: &[([i64; 2], Option<i64>)], cuts: &[i64]) -> Option<Vec<[i64; 2]>> {
    let step = 4096 / TESTS;
    let long = |from: i64, to: i64| (to - from) / step * 9 * Q;
    let mut walk = Walk::default();
    let mut bores: Vec<[i64; 2]> = Vec::new();
    let close = |run: Option<super::super::tunnel::Run>, bores: &mut Vec<[i64; 2]>| {
        let Some((run, needs)) = run.and_then(|run| run.must.map(|needs| (run, needs))) else {
            return Some(());
        };
        let bore = bore_of([run.low, run.high], needs, long, 500 * Q, &mut 0, |_| true)?;
        bores.push(bore.map(|t| t / step));
        Some(())
    };
    for j in 0..100 {
        let here = deep.iter().find(|([low, high], _)| (*low..=*high).contains(&j));
        let needs = cuts.contains(&j) || here.is_some_and(|&(_, needs)| needs == Some(j));
        let served = || bores.iter().flatten().any(|&mouth| long(mouth * step, j * step).abs() <= BEFORE * Q);
        let ended = walk.test(j * step, needs, here.is_some(), long, served).ok()?;
        close(ended, &mut bores)?;
    }
    close(walk.end(), &mut bores)?;
    Some(bores)
}

#[test]
fn a_deep_cut_asks_for_one_mouth_near_it_and_only_that() {
    let first = ([5, 20], Some(10));
    let second = ([40, 50], None);
    // The run just before the cut reaches its end for it, and a stretch far on is left alone.
    assert_eq!(bores_of(&[first, ([50, 50], None)], &[21]), Some(vec![[5, 20]]));
    // Near the first bore's mouth and far from the second run: nothing is asked of that one.
    assert_eq!(bores_of(&[first, second], &[22]), Some(vec![[5, 20]]));
    // 17 tests past the mouth is farther than it serves, and the second run is near.
    assert_eq!(bores_of(&[first, second], &[37]), Some(vec![[5, 20], [40, 50]]));
    // Far from both.
    assert_eq!(bores_of(&[first, ([60, 70], None)], &[37]), None);
}

#[test]
fn the_strip_s_nodes_are_those_of_the_box_each_once() {
    for (seed, square) in SET {
        let mut world = World::new(seed);
        for road in world.tunnelled(square) {
            let wide = world.map.roads[usize::from(road.kind)].half_width + BORE_SIDE + 14;
            for &bore in &road.bores[..usize::from(road.bored)] {
                let mut walked = Vec::new();
                let (looked, all) = strip(&road, bore.map(i64::from), wide, |at, _| {
                    walked.push(at);
                    true
                });
                let held: BTreeSet<[i64; 2]> = walked.iter().copied().collect();
                assert_eq!(held.len(), walked.len(), "a node twice, seed {seed} {square:?}");
                let boxed: BTreeSet<[i64; 2]> = round(&road, bore, wide, 0)
                    .into_iter()
                    .filter(|(_, near)| inside(&road, bore, near) >= 0)
                    .map(|(at, _)| at)
                    .collect();
                assert_eq!(held, boxed, "seed {seed} {square:?} {:?}", road.ends);
                assert!(all && looked <= 6500 && walked.len() <= 4600, "{looked} looked at, {} kept", walked.len());
            }
        }
    }
}

/// A mouth anywhere on a road that runs askew of the lattice: the point there is rounded, and no node
/// that the road counts as behind it may be left out for that.
#[test]
fn no_node_at_a_mouth_is_lost_to_a_rounding() {
    let road = LinkRoad {
        start: [200 * Q as i32; 2],
        axis: [931, 427],
        len: ((931 * 931 + 427 * 427) * Q * Q).isqrt() as i32,
        stages: 16,
        kind: 2,
        ..LinkRoad::NONE
    }
    .with_line();
    for from in (4096..20000).step_by(97) {
        let bore = [from, from + 4096];
        let mut walked = BTreeSet::new();
        strip(&road, bore.map(i64::from), 20, |at, _| {
            walked.insert(at);
            true
        });
        let boxed = round(&road, bore, 20, 0).into_iter().filter(|(_, near)| inside(&road, bore, near) >= 0);
        assert_eq!(walked, boxed.map(|(at, _)| at).collect(), "from {from}");
    }
}

/// How far `point` lies from what the road of the link from `a` to `b` may have for its middle, in voxels:
/// within 256 of the straight line, opening by 32 a stage from both ends.
fn off_corridor(point: [f64; 2], a: [i64; 2], b: [i64; 2]) -> f64 {
    let d = [(b[0] - a[0]) as f64, (b[1] - a[1]) as f64];
    let len = d[0].hypot(d[1]);
    let stages = ((len + 32.0) / 64.0).floor().max(4.0);
    let slope = 32.0 * stages / len;
    let from = [point[0] - a[0] as f64, point[1] - a[1] as f64];
    let along = (from[0] * d[0] + from[1] * d[1]) / len;
    let across = (from[1] * d[0] - from[0] * d[1]) / len;
    let peak = (256.0 / slope).min(len / 2.0);
    let wide = peak * slope;
    let corners = [[0.0, 0.0], [peak, wide], [len - peak, wide], [len, 0.0], [len - peak, -wide], [peak, -wide]];
    if (0.0..=len).contains(&along) && across.abs() <= (along.min(len - along) * slope).min(256.0) {
        return 0.0;
    }
    (0..corners.len())
        .map(|i| {
            let (p, q) = (corners[i], corners[(i + 1) % corners.len()]);
            let e = [q[0] - p[0], q[1] - p[1]];
            let square = e[0] * e[0] + e[1] * e[1];
            let t = if square > 0.0 { ((along - p[0]) * e[0] + (across - p[1]) * e[1]) / square } else { 0.0 };
            let t = t.clamp(0.0, 1.0);
            (along - p[0] - t * e[0]).hypot(across - p[1] - t * e[1])
        })
        .fold(f64::MAX, f64::min)
}

/// A tunnel keeps its footprint clear of every other link's corridor with its banks, 158 voxels in all,
/// and of every place's reserve, and is 18 m long at the least.
#[test]
fn a_tunnel_has_its_ground_to_itself() {
    // 300 voxels off the middle of a long link is 44 clear of its corridor.
    let off = off_corridor([1000.0, 300.0], [0, 0], [2000, 0]);
    assert!((off - 44.0).abs() < 1e-9, "{off}");
    let (mut tunnels, mut sharing) = (0, 0);
    let mut asked = Asked::new();
    for (seed, square) in SET {
        let mut world = World::new(seed);
        let corner = square.map(|n| n * SQUARE);
        for road in world.tunnelled(square) {
            let ends = road.ends.map(|end| end.map(i64::from));
            let map = world.map.clone();
            let mut survey = Survey::new(&map, seed, square, &mut asked).expect("places");
            let around = Rect::spanning(ends[0], ends[1], 4);
            let links: Vec<[Square; 2]> = around
                .squares()
                .flat_map(|from| survey.links(from).of(from).map(move |to| [from, to]))
                .filter(|&[from, to]| from < to && [from, to] != ends)
                .collect();
            let spots: Vec<_> = links.iter().map(|link| link.map(|end| survey.spot(end))).collect();
            let places: Vec<Place> = Rect::spanning(ends[0], ends[1], 2).squares().map(|s| survey.place(s)).collect();
            for &bore in &road.bores[..usize::from(road.bored)] {
                tunnels += 1;
                let at = |t: i32| {
                    let at = road.point(t.into());
                    [0, 1].map(|i| corner[i] as f64 + at[i] as f64 / Q as f64)
                };
                let line: Vec<[f64; 2]> = (bore[0]..=bore[1]).step_by(512).map(at).collect();
                let long: f64 = line.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
                assert!(long >= 35.9, "a tunnel of {long} voxels, seed {seed} {square:?}");
                for &point in &line {
                    for (&[a, b], link) in spots.iter().zip(&links) {
                        let off = off_corridor(point, a, b);
                        assert!(off >= 158.0, "{off} off the link {link:?}, seed {seed} {square:?}");
                        sharing += usize::from(off < 300.0 && link.iter().any(|end| ends.contains(end)));
                    }
                    for place in places.iter().filter(|place| place.kind.is_some()) {
                        let radius = map.places.as_ref().expect("places").level_radius(place.kind);
                        let off = (point[0] - place.at[0] as f64).hypot(point[1] - place.at[1] as f64);
                        let reserve = (radius + 128).min(MARGIN) as f64;
                        assert!(off >= reserve + 30.0, "{off} from the place {:?}, seed {seed}", place.square);
                    }
                }
            }
        }
    }
    assert!(tunnels >= 8 && sharing > 0, "{tunnels} tunnels, {sharing} points near a link of the same place");
}

/// A run of four tests 9 voxels apart is 18 m of road: it is a tunnel where nothing else is against it, and
/// one of three tests is none.
#[test]
fn a_tunnel_of_just_18_m_stands() {
    let step = 4096 / TESTS;
    let long = |from: i64, to: i64| (to - from) / step * 9 * Q;
    let bore = |high: i64| bore_of([0, high * step], (step, step), long, 500 * Q, &mut 0, |_| true);
    assert_eq!(bore(4), Some([0, 4 * step]));
    assert_eq!(bore(3), None);
    // With tests 8 voxels apart the shortest has five, 40 voxels. The first try reaches over all six and
    // fails, and leaves 45 of what may be tried.
    let long = |from: i64, to: i64| (to - from) / step * 8 * Q;
    let mut tried = (TRIED - 93) * Q;
    let holds = |bore| bore != [0, 6 * step];
    let shorter = bore_of([0, 6 * step], (3 * step, 3 * step), long, 500 * Q, &mut tried, holds);
    assert_eq!(shorter, Some([0, 5 * step]));
}
