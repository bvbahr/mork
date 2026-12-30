//! The rules of road tunnels, each held on the finished ground and against what the search itself reads,
//! reckoned apart where it can be.
// Distances are measured here apart from the arithmetic under test.
#![allow(clippy::float_arithmetic, clippy::cast_precision_loss)]

use std::collections::{BTreeMap, BTreeSet};

use super::super::road::{LinkRoad, Near};
use super::super::tunnel::{
    BEFORE, LEAST, ROOM_NODES, RoomWindow, STRIP_REACH, TRIED, TRY_COLS_BASE_NUM, TRY_COLS_DEN, TRY_KEPT_BASE,
    TRY_KEPT_PER_V, TRY_LOOKED_BASE, TRY_LOOKED_PER_V, Tunnels, Walk, bore_of, covers, covers_mode, has_room_cell,
    strip, strip_mode,
};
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
        bores: [[4096, 9 * 4096], [0; 2]],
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
    // The farmland alone.
    map.countries = vec![map.countries[1].clone()];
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
        bores: [[2 * 4096, 14 * 4096], [0; 2]],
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
        bores: [[0, 16 * 4096], [0; 2]],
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
        bores: [[2 * 4096, 14 * 4096], [0; 2]],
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
        let bore = bore_of([run.low, run.high], needs, long, 500 * Q, &mut 0, |_| true, |_| true)?;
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
                assert!(all && looked <= 3900 && walked.len() <= 2760, "{looked} looked at, {} kept", walked.len());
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
    let bore = |high: i64| bore_of([0, high * step], (step, step), long, 500 * Q, &mut 0, |_| true, |_| true);
    assert_eq!(bore(4), Some([0, 4 * step]));
    assert_eq!(bore(3), None);
    // With tests 8 voxels apart the shortest has five, 40 voxels. The first try reaches over all six and
    // fails, and leaves 45 of what may be tried.
    let long = |from: i64, to: i64| (to - from) / step * 8 * Q;
    let mut tried = (TRIED - 93) * Q;
    let holds = |bore| bore != [0, 6 * step];
    let shorter = bore_of([0, 6 * step], (3 * step, 3 * step), long, 500 * Q, &mut tried, |_| true, holds);
    assert_eq!(shorter, Some([0, 5 * step]));
}

/// Builds a lawful `LinkRoad` from stage-to-stage lane moves `moves` (`|m| <= 2`, `|dm| <= 1`, summing to 0),
/// verifying every invariant `route.rs::way_mode` enforces.
fn lawful_road(axis: [i16; 2], start: [i32; 2], moves: &[i8]) -> LinkRoad {
    let [ax, az] = axis.map(i64::from);
    let len = ((ax * ax + az * az) * Q * Q).isqrt();
    let stages = ((len / Q + STAGE / 2) / STAGE).max(4) as usize;
    assert_eq!(moves.len(), stages, "moves length must match Line::between stages for axis {axis:?}");
    let mut side = [0i8; STATIONS];
    for (i, &m) in moves.iter().enumerate() {
        assert!(m.abs() <= 2, "move {m} exceeds ±2 lanes/stage");
        if i > 0 {
            assert!((m - moves[i - 1]).abs() <= 1, "turn exceeds ±1 lane/stage^2 at stage {i}");
        }
        side[i + 1] = side[i] + m;
        let most = (2 * (i + 1).min(stages - (i + 1)) as i64).min(SIDE_LANES);
        assert!(i64::from(side[i + 1]).abs() <= most, "lane {} past corridor {most} at stage {}", side[i + 1], i + 1);
    }
    assert_eq!(side[stages], 0, "road must return to lane 0");
    let side = side.map(|lane| i16::from(lane) * LANE_UNITS as i16);
    LinkRoad { start, axis, len: len as i32, stages: stages as u8, kind: 0, side, ..LinkRoad::NONE }.with_line()
}

pub(super) fn assert_cover_try_bounds(
    label: &str,
    road: &LinkRoad,
    from_j: usize,
    to_j: usize,
    l_q: i64,
    check_covers: bool,
) {
    let wide = MAX_HALF_WIDTH + STRIP_REACH;
    let kind = Road { half_width: MAX_HALF_WIDTH, rise: MAX_TUNNEL_RISE, cut: MAX_CUT, tunnel: 500, surface: 0 };
    let step = 4096 / TESTS;
    assert!((LEAST * Q..=600 * Q).contains(&l_q), "{label}: l_q={l_q}");
    let bore = [from_j as i64 * step, to_j as i64 * step];
    let mut kept = 0u32;
    let (looked, cols, _, all) = strip_mode::<true>(road, bore, wide, |_, _| {
        kept += 1;
        true
    });
    assert!(all);
    if check_covers {
        let (c_looked, c_grounds, c_cols, _, c_holds) = covers_mode::<true>(road, &kind, bore, |_, _| 1_000_000 * Q);
        assert!(c_holds);
        assert_eq!((c_looked, c_cols), (looked, cols));
        assert!(c_grounds <= kept, "{label}: covers read {c_grounds} > strip kept {kept}");
    }
    let l_v = l_q as f64 / Q as f64;
    assert!(
        i64::from(TRY_COLS_DEN) * Q * i64::from(cols) <= l_q + i64::from(TRY_COLS_BASE_NUM) * Q,
        "cols bound broken: {label} L={l_v:.2}v cols={cols} > {:.2}",
        l_v / 4.0 + 15.25
    );
    assert!(
        Q * i64::from(kept) <= i64::from(TRY_KEPT_PER_V) * l_q + i64::from(TRY_KEPT_BASE) * Q,
        "kept bound broken: {label} L={l_v:.2}v kept={kept} > {:.2}",
        4.0 * l_v + 25.0
    );
    assert!(
        Q * i64::from(looked) <= i64::from(TRY_LOOKED_PER_V) * l_q + i64::from(TRY_LOOKED_BASE) * Q,
        "looked bound broken: {label} L={l_v:.2}v looked={looked} > {:.2}",
        5.0 * l_v + 75.0
    );
}

pub(super) fn first_bore_end(lengths: &[i32], from_j: usize, max_j: usize, target_v: i64) -> Option<(usize, i64)> {
    let mut to_j = from_j + 1;
    while to_j < max_j && i64::from(lengths[to_j] - lengths[from_j]) < target_v * Q {
        to_j += 1;
    }
    if i64::from(lengths[to_j] - lengths[from_j]) > 600 * Q {
        to_j -= 1;
    }
    let l_q = i64::from(lengths[to_j] - lengths[from_j]);
    (to_j < max_j && (LEAST * Q..=600 * Q).contains(&l_q)).then_some((to_j, l_q))
}

/// Per-try bounds on `strip` and `covers` over the worst roads the generator can lay: tightest bends both
/// ways, steepest slant (`±2` lanes/stage), worst axis angles across quadrants, bores of 36 to 600 voxels,
/// and `L` as `measure` gives it. Roads of 11 stages are tried at all 16 phases of the 4 by 4 lattice with
/// their shortest bore, and at two phases with longer ones; roads of 10 and 30 stages at one phase each.
/// `covers` is asked on a part of them only.
#[test]
fn a_cover_try_keeps_its_per_length_bounds() {
    let straight_10 = [0i8; 10];
    let slant_pos_10: [i8; 10] = [2, 2, 2, 1, 0, -1, -2, -2, -1, -1];
    let bend_pos_10: [i8; 10] = [1, 2, 1, 0, -1, -2, -1, 0, 0, 0];

    let straight_11 = [0i8; 11];
    let slant_pos_11: [i8; 11] = [2, 2, 2, 2, 1, 0, -1, -2, -2, -2, -2];
    let slant_neg_11 = slant_pos_11.map(|m| -m);
    let bend_pos_11: [i8; 11] = [1, 2, 1, 0, -1, -2, -2, -1, 0, 1, 1];
    let bend_neg_11 = bend_pos_11.map(|m| -m);

    let straight_30 = [0i8; 30];
    let slant_pos_30: [i8; 30] =
        [-2, -2, -2, -2, -2, -2, -1, 0, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 0, -1, -2, -2, -2, -2, -2, -2];
    let slant_neg_30 = slant_pos_30.map(|m| -m);
    let bend_pos_30: [i8; 30] =
        [2, 1, 0, -1, -2, -1, 0, 1, 2, 1, 0, -1, -2, -1, 0, 1, 2, 1, 0, -1, -2, -1, 0, 1, 1, 0, -1, -1, 0, 1];
    let bend_neg_30 = bend_pos_30.map(|m| -m);

    let axes_10: [[i16; 2]; 3] = [[671, 0], [648, 174], [474, 474]];
    let axes_11: [[i16; 2]; 6] = [[672, 0], [650, 175], [596, 313], [476, 476], [476, -476], [0, -672]];
    let axes_30: [[i16; 2]; 6] = [[1888, 0], [1825, 490], [1672, 879], [1336, 1336], [1336, -1336], [-5, -1888]];

    let mut checked = 0usize;
    let mut tunnels = Box::new(Tunnels::new());
    let mut dummy = Counts::NONE;

    let shapes_11: [(&str, &[i8]); 5] = [
        ("str11", &straight_11),
        ("sl+11", &slant_pos_11),
        ("sl-11", &slant_neg_11),
        ("bd+11", &bend_pos_11),
        ("bd-11", &bend_neg_11),
    ];
    for &(sname, moves) in &shapes_11 {
        for &axis in &axes_11 {
            for px in 0..4i32 {
                for pz in 0..4i32 {
                    let road = lawful_road(axis, [px * Q as i32, pz * Q as i32], moves);
                    tunnels.start_mode::<false>(&mut dummy);
                    tunnels.measure_mode::<false>(&road, &mut dummy);
                    let max_j = usize::from(road.stages) * TESTS as usize - TESTS as usize;
                    if let Some((to_j, l_q)) = first_bore_end(&tunnels.lengths, 16, max_j, LEAST) {
                        let label = format!("{sname} ax={axis:?} ph=({px},{pz}) j=16..{to_j}");
                        assert_cover_try_bounds(&label, &road, 16, to_j, l_q, px == 0 && pz == 0);
                        checked += 1;
                    }
                    if (px == 0 && pz == 0) || (px == 2 && pz == 2) {
                        for &target_v in &[LEAST, 120] {
                            if let Some((to_b, l_b)) = first_bore_end(&tunnels.lengths, 32, max_j, target_v) {
                                let label = format!("{sname} ax={axis:?} ph=({px},{pz}) j=32..{to_b}");
                                assert_cover_try_bounds(&label, &road, 32, to_b, l_b, px == 0);
                                checked += 1;
                            }
                        }
                    }
                }
            }
        }
    }

    let shapes_10: [(&str, &[i8]); 3] = [("str10", &straight_10), ("sl+10", &slant_pos_10), ("bd+10", &bend_pos_10)];
    for &(sname, moves) in &shapes_10 {
        for &axis in &axes_10 {
            let road = lawful_road(axis, [0, 0], moves);
            tunnels.start_mode::<false>(&mut dummy);
            tunnels.measure_mode::<false>(&road, &mut dummy);
            let max_j = usize::from(road.stages) * TESTS as usize - TESTS as usize;
            for from_j in 8..16usize {
                if let Some((to_j, l_q)) = first_bore_end(&tunnels.lengths, from_j, max_j, LEAST) {
                    let label = format!("{sname} ax={axis:?} j={from_j}..{to_j}");
                    assert_cover_try_bounds(&label, &road, from_j, to_j, l_q, from_j == 8);
                    checked += 1;
                }
            }
        }
    }

    let shapes_30: [(&str, &[i8]); 5] = [
        ("str30", &straight_30),
        ("sl+30", &slant_pos_30),
        ("sl-30", &slant_neg_30),
        ("bd+30", &bend_pos_30),
        ("bd-30", &bend_neg_30),
    ];
    for (si, &(sname, moves)) in shapes_30.iter().enumerate() {
        for (ai, &axis) in axes_30.iter().enumerate() {
            let (px, pz) = (((si + ai) % 4) as i32, ((si * 2 + ai) % 4) as i32);
            let road = lawful_road(axis, [px * Q as i32, pz * Q as i32], moves);
            tunnels.start_mode::<false>(&mut dummy);
            tunnels.measure_mode::<false>(&road, &mut dummy);
            let max_j = usize::from(road.stages) * TESTS as usize - TESTS as usize;
            let from_j = 10 * TESTS as usize;
            for &target_v in &[36i64, 120, 300, 592] {
                if let Some((to_j, l_q)) = first_bore_end(&tunnels.lengths, from_j, max_j, target_v) {
                    let label = format!("{sname} ax={axis:?} ph=({px},{pz}) j={from_j}..{to_j}");
                    assert_cover_try_bounds(&label, &road, from_j, to_j, l_q, ai == 0 || ai == 3);
                    checked += 1;
                }
            }
        }
    }

    assert!(checked >= 750);
}

/// Independent whole-room-cell check over the bore's full bounding box (matching
/// `a_tunnel_is_closed_round_its_room_and_floored_as_the_tread_is` without scanning only a window).
fn room_cell_by_box(road: &LinkRoad, half: i64, bore: [i32; 2]) -> bool {
    let reach = half + BORE_SIDE + 8;
    let (mut low, mut high) = ([i64::MAX; 2], [i64::MIN; 2]);
    for t in (bore[0]..=bore[1]).step_by(512).chain([bore[1]]) {
        let spot = road.point(t.into());
        for i in 0..2 {
            low[i] = low[i].min(spot[i] / Q);
            high[i] = high[i].max(spot[i] / Q);
        }
    }
    let lo_n = [0, 1].map(|i| (low[i] - reach).div_euclid(NODE));
    let hi_n = [0, 1].map(|i| (high[i] + reach).div_euclid(NODE));
    let nx = (hi_n[0] - lo_n[0] + 1) as usize;
    let nz = (hi_n[1] - lo_n[1] + 1) as usize;
    let mut grid = vec![[i64::MAX, i64::MIN]; nx * nz];
    for iz in 0..nz {
        let z = (lo_n[1] + iz as i64) * NODE;
        for ix in 0..nx {
            let x = (lo_n[0] + ix as i64) * NODE;
            if let Some(near) = road.near([x * Q, z * Q])
                && near.away <= (half + BORE_SIDE) * Q
                && inside(road, bore, &near) >= 14 * Q
            {
                grid[iz * nx + ix] = [level(near.height + NODE * Q - 1), level(near.height + BORE_CROWN * Q)];
            }
        }
    }
    for iz in 0..nz.saturating_sub(1) {
        for ix in 0..nx.saturating_sub(1) {
            let c =
                [grid[iz * nx + ix], grid[iz * nx + ix + 1], grid[(iz + 1) * nx + ix], grid[(iz + 1) * nx + ix + 1]];
            if c.iter().all(|&[fl, _]| fl != i64::MAX) {
                let floor = c.iter().map(|&[fl, _]| fl).max().unwrap_or(0);
                if c.iter().all(|&[_, tp]| floor + NODE <= tp) {
                    return true;
                }
            }
        }
    }
    false
}

/// `has_room_cell`, held to the box scan whichever way it says.
fn room_cell_as_by_box(room: &mut RoomWindow, road: &LinkRoad, half: i64, bore: [i64; 2]) -> bool {
    let has = has_room_cell(room, road, half, bore);
    let by_box = room_cell_by_box(road, half, bore.map(|t| t as i32));
    assert_eq!(has, by_box, "bore {bore:?} of half-width {half}, axis {:?}, start {:?}", road.axis, road.start);
    has
}

/// Continuous arc length in voxels of `road` between `from_t` and `to_t` (quadratic spline in `f64`).
fn true_bore_length(road: &LinkRoad, [from_t, to_t]: [i64; 2]) -> f64 {
    let stages = usize::from(road.stages);
    let len_v = f64::from(road.len) / Q as f64;
    let whole = road.whole() as f64;
    let ctrl = |i: i64| -> f64 {
        let last = stages as i64;
        let lane = if i < 0 {
            2 * i64::from(road.side[0]) - i64::from(road.side[1])
        } else if i > last {
            2 * i64::from(road.side[stages]) - i64::from(road.side[stages - 1])
        } else {
            i64::from(road.side[i as usize])
        };
        (lane * OFFSET_UNIT) as f64 / Q as f64
    };
    let pos = |t: f64| -> [f64; 2] {
        let along = t * len_v / whole;
        let s = t / 4096.0 + 0.5;
        let i = s.floor() as i64;
        let f = s - i as f64;
        let g = 1.0 - f;
        let across = 0.5 * (ctrl(i - 1) * g * g + ctrl(i) * (1.0 + 2.0 * f * g) + ctrl(i + 1) * f * f);
        [along, across]
    };
    let sub = 32usize;
    let mut prev = pos(from_t as f64);
    let mut total = 0.0;
    for k in 1..=sub {
        let t = from_t as f64 + (to_t - from_t) as f64 * (k as f64 / sub as f64);
        let cur = pos(t);
        total += (cur[0] - prev[0]).hypot(cur[1] - prev[1]);
        prev = cur;
    }
    total
}

/// Lawful steep-slanted (`+2` lanes/stage, up to 27.7°) road for `len_vox` at `angle` with `rise_pct` climb.
fn steep_ramp_road(len_vox: i64, angle: f64, phase: [i32; 2], rise_pct: i64) -> LinkRoad {
    let ax = (len_vox as f64 * angle.cos()).round() as i16;
    let az = (len_vox as f64 * angle.sin()).round() as i16;
    let len = ((i64::from(ax) * i64::from(ax) + i64::from(az) * i64::from(az)) * Q * Q).isqrt();
    let stages = ((len / Q + STAGE / 2) / STAGE).max(4) as usize;
    let moves: Vec<i8> = match stages {
        10 => vec![2, 2, 2, 1, 0, -1, -2, -2, -1, -1],
        11 => vec![2, 2, 2, 2, 1, 0, -1, -2, -2, -2, -2],
        12 => vec![2, 2, 2, 2, 1, 0, -1, -1, -2, -2, -2, -1],
        28 => vec![2, 2, 2, 2, 2, 2, 1, 0, -1, -2, -2, -2, -2, -2, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        _ => panic!("unexpected stages {stages} for len_vox {len_vox}"),
    };
    let mut road = lawful_road([ax, az], [phase[0] * Q as i32, phase[1] * Q as i32], &moves);
    let stage_rise = (len / stages as i64 * rise_pct / 100) as i32;
    for i in 1..=stages {
        road.height[i] = road.height[i - 1] + stage_rise;
    }
    road.finish_aabb();
    road
}

/// The most `measure_mode` makes a test's part of a road longer than it is, in 256ths: under 1 for rounding
/// the part up; under 1/3 for its two speeds, each of which takes a stage's long rounded up, the slant
/// rounded down and their root rounded down and raised by 1; and under 1/4 for taking their mean over the
/// eighth of a stage, over which the speed is convex (at most `c² / (6144 long)`, `c` the most the slant
/// changes in a stage).
const MEASURE_SLACK: i64 = 2;

/// What a bore's length is held to. `LEAST` is held by the generator's own measure, which rounds up, so the
/// road itself may be a little short of `LEAST`: by no more than the measure's rounding.
fn assert_bore_length(tunnels: &Tunnels, road: &LinkRoad, bore: [i64; 2]) {
    let [from, to] = bore.map(|t| (t * TESTS / 4096) as usize);
    let measured = i64::from(tunnels.lengths[to] - tunnels.lengths[from]);
    let long = true_bore_length(road, bore) * Q as f64;
    let slack = MEASURE_SLACK * (to - from) as i64;
    assert!(measured >= LEAST * Q, "{bore:?} measures {measured}");
    assert!((measured - slack) as f64 <= long, "{bore:?} is {long} long, measures {measured}, slack {slack}");
}

/// Every accepted bore has a whole lattice cell of room: tested on 27.7°-slanted, 22%-climbing 36-voxel
/// bores (where `measure >= 36` alone lets bores without a cell through), and on `bore_of`'s bounded
/// +2-test growth, no-duplicate-ask, and no-debit-on-missing-room rules. Every candidate asked, refused
/// ones too, is compared with the box scan, both ways. Every bore let through is held to `assert_bore_length`.
#[test]
fn every_bore_has_a_whole_cell_of_room() {
    let step = 4096 / TESTS;
    let mut tunnels = Box::new(Tunnels::new());
    let mut room = [[[0i32; 2]; ROOM_NODES]; ROOM_NODES];
    let mut dummy = Counts::NONE;
    let (mut cases, mut missing_without_check, mut repaired) = (0usize, 0usize, 0usize);

    // A short bore on a slanted road, whose only cells lie at the side of the room, far from its middle.
    let moves = [-2, -2, -2, -1, 0, 1, 2, 2, 1, 1];
    let road = lawful_road([661, 0], [2 * Q as i32, 0], &moves);
    assert!(room_cell_as_by_box(&mut room, &road, MAX_HALF_WIDTH, [8192, 10240]));

    for &len_vox in &[671i64, 672, 1800] {
        for &hw in &[4i64, 7] {
            for ang_i in 0..16 {
                let ang = f64::from(ang_i) * std::f64::consts::FRAC_PI_2 / 16.0;
                for px in 0..4i32 {
                    for pz in 0..4i32 {
                        let road = steep_ramp_road(len_vox, ang, [px, pz], MAX_TUNNEL_RISE);
                        tunnels.start_mode::<false>(&mut dummy);
                        tunnels.measure_mode::<false>(&road, &mut dummy);
                        let long = |a: i64, b: i64| {
                            i64::from(tunnels.lengths[(b * TESTS / 4096) as usize])
                                - i64::from(tunnels.lengths[(a * TESTS / 4096) as usize])
                        };
                        let start_j = usize::from(road.stages / 5).max(1) * TESTS as usize;
                        let low = start_j as i64 * step;
                        let high = (start_j + 12) as i64 * step;
                        let must = (low, low);
                        let grown_bore = [low, high];
                        let unchecked =
                            bore_of([low, high], must, long, 500 * Q, &mut 0, |_| true, |b| b != grown_bore)
                                .expect("unchecked short bore");
                        cases += 1;
                        if !room_cell_as_by_box(&mut room, &road, hw, unchecked) {
                            missing_without_check += 1;
                        }
                        let mut asked = Vec::new();
                        let checked = bore_of(
                            [low, high],
                            must,
                            long,
                            500 * Q,
                            &mut 0,
                            |b| {
                                assert!(!asked.contains(&b), "asked {b:?} twice");
                                asked.push(b);
                                room_cell_as_by_box(&mut room, &road, hw, b)
                            },
                            |b| b != grown_bore,
                        )
                        .expect("repaired short bore within <= 2 tests");
                        assert!(asked.len() <= 4, "asked {} times (> 4)", asked.len());
                        assert!(has_room_cell(&mut room, &road, hw, checked));
                        if checked != unchecked {
                            repaired += 1;
                            let extra = ((checked[1] - checked[0]) - (unchecked[1] - unchecked[0])) / step;
                            assert!((1..=2).contains(&extra), "unexpected extra steps {extra}");
                        }
                        assert_bore_length(&tunnels, &road, checked);
                    }
                }
            }
        }
    }

    assert_eq!(cases, 1_536);
    assert!(missing_without_check > 0 && repaired == missing_without_check);
    check_borderline_bore_lengths(&mut tunnels, &mut room);
    check_bore_of_room_rules();
}

/// Borderline length scan (640..=736 v across all lattice phases on level axis-aligned wide roads and
/// climbing askew narrow roads), and one road that goes under: a bore let through by `has_room_cell` that
/// measures `LEAST` and is itself 35.989 voxels long, on the straight part of a weaving road.
fn check_borderline_bore_lengths(tunnels: &mut Tunnels, room: &mut RoomWindow) {
    let step = 4096 / TESTS;
    let mut dummy = Counts::NONE;
    let road = lawful_road([693, -344], [0, 0], &[2, 2, 2, 1, 0, -1, -2, -2, -2, -1, 0, 1]);
    let bore = [16 * step, 20 * step];
    tunnels.start_mode::<false>(&mut dummy);
    tunnels.measure_mode::<false>(&road, &mut dummy);
    assert!(room_cell_as_by_box(room, &road, MAX_HALF_WIDTH, bore));
    assert!(true_bore_length(&road, bore) < LEAST as f64);
    assert_bore_length(tunnels, &road, bore);
    for px in 0..4i32 {
        for &(ang, rise_pct, hw) in &[(0.0, 0, MAX_HALF_WIDTH), (0.37, MAX_TUNNEL_RISE, 4)] {
            for len_vox in 640..=736i64 {
                if px > 0 && len_vox > 675 {
                    continue;
                }
                let road = steep_ramp_road(len_vox, ang, [px, 2], rise_pct);
                tunnels.start_mode::<false>(&mut dummy);
                tunnels.measure_mode::<false>(&road, &mut dummy);
                let start_j = usize::from(road.stages / 5).max(1) * TESTS as usize;
                for d in 1..=6usize {
                    let bore = [start_j as i64 * step, (start_j + d) as i64 * step];
                    let up = i64::from(tunnels.lengths[start_j + d] - tunnels.lengths[start_j]);
                    if up >= LEAST * Q && room_cell_as_by_box(room, &road, hw, bore) {
                        assert_bore_length(tunnels, &road, bore);
                    }
                }
            }
        }
    }
}

/// Unit rules of `bore_of` with `has_room`: no debit or cover try without a room cell, bounded +2-test
/// growth of `short`, and no duplicate asks or re-tries when `short` grows into `grown`.
fn check_bore_of_room_rules() {
    let step = 4096 / TESTS;
    // 1. A bore without a room cell is not tried and does not debit `tried`.
    let long9 = |from: i64, to: i64| (to - from) / step * 9 * Q;
    let (mut tried, mut holds_calls) = (0i64, 0usize);
    let mut asked_never = Vec::new();
    let none = bore_of(
        [0, 10 * step],
        (5 * step, 5 * step),
        long9,
        500 * Q,
        &mut tried,
        |b| {
            assert!(!asked_never.contains(&b), "asked {b:?} twice");
            asked_never.push(b);
            false
        },
        |_| {
            holds_calls += 1;
            true
        },
    );
    assert_eq!((none, tried, holds_calls, asked_never.len()), (None, 0, 0, 4));
    // `short` grew by at most two tests, one at a time, after reaching 4 tests (36 v).
    assert_eq!(asked_never[0], [0, 10 * step]);
    assert_eq!(asked_never[1], [3 * step, 7 * step]);
    assert_eq!(asked_never[2], [2 * step, 7 * step]);
    assert_eq!(asked_never[3], [2 * step, 8 * step]);

    // 2. When `short` grows into `grown` (already asked), `grown` is not asked a second time,
    //    nor re-tried if it already failed cover.
    let (mut tried, mut holds_calls) = (0i64, 0usize);
    let mut asked_dup = Vec::new();
    let res = bore_of(
        [2 * step, 7 * step],
        (5 * step, 5 * step),
        long9,
        500 * Q,
        &mut tried,
        |b| {
            assert!(!asked_dup.contains(&b), "asked {b:?} twice");
            asked_dup.push(b);
            b == [2 * step, 7 * step]
        },
        |_| {
            holds_calls += 1;
            false
        },
    );
    // `grown` = [2, 7] asked & tried once (45 v debited); `short` starts [3, 7] (asked, false),
    // grows 1 step to [2, 7] == `grown` (cached, not asked or tried again).
    assert_eq!(
        (res, tried, holds_calls, asked_dup),
        (None, 45 * Q, 1, vec![[2 * step, 7 * step], [3 * step, 7 * step]])
    );
}

/// Fails if, for the widest a lone building may be, a road's box leaves out a spot that the road's rule
/// refuses: the two ways to ask whether a building keeps clear would part.
#[test]
fn a_road_s_box_reaches_as_far_as_the_widest_lone_building_keeps_off_it() {
    let mut map = roaded();
    map.roads[0].half_width = MAX_HALF_WIDTH;
    let mut road = LinkRoad { axis: [1024, 0], len: (1024 * Q) as i32, stages: 16, ..LinkRoad::NONE }.with_line();
    road.start = [600 * Q as i32; 2];
    road.finish_aabb();
    (road.bores[0], road.bored) = ([4 << 12, 9 << 12], 1);
    let mut list = List::new();
    (list.roads[0], list.road_count) = (road, 1);
    let [x0, x1, z0, z1] = road.aabb.map(i64::from);
    let across = |edge: i64| (edge - 4)..=(edge + 4);
    // Past either mouth of the line, and beside it, where the box ends.
    let ends = across(x0).chain(across(x1)).flat_map(|x| (590..=610).map(move |z| [x, z]));
    let sides = across(z0).chain(across(z1)).flat_map(|z| (590..=1634).step_by(8).map(move |x| [x, z]));
    let mut kept_off = 0;
    for middle in ends.chain(sides) {
        let plain = list.clear_plain(&map, middle, MAX_LONE_SIDE);
        let mut counts = Counts::NONE;
        assert_eq!(list.clear_mode::<false>(&map, middle, MAX_LONE_SIDE, &mut counts), plain, "at {middle:?}");
        kept_off += usize::from(!plain);
    }
    assert!(kept_off > 0, "no spot near the box's edge is refused");
}
