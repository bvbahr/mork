//! The rules of lone buildings, held on the finished list and reckoned apart from the generator's own.
// Distances and heights are measured here apart from the arithmetic under test.
#![allow(clippy::float_arithmetic, clippy::cast_precision_loss)]

use std::sync::Arc;

use super::super::lone::{LoneBuilding, lone_variant_seed};
use super::super::road::LinkRoad;
use super::roads::{built, middle, roads};
use super::*;
use crate::world::buildings::CompiledLibrary;

/// The plain map with five kinds of lone building on as many plots as load: small ones, and one of 48 m.
pub(super) fn lonely() -> Map {
    let mut map = roaded();
    map.buildings = Arc::new(CompiledLibrary::from_box_plans(&[
        ("m:l0", 6, 8),
        ("m:l1", 10, 16),
        ("m:l2", 12, 20),
        ("m:l3", 10, 12),
        // Walls of the longest padded side, which its door's approach passes: more than loads, so a bound.
        ("m:l4", MAX_LONE_SIDE as i32, MAX_LONE_SIDE as i32),
    ]));
    map.lone = Some(LoneKinds { density: MAX_LONE_DENSITY, plans: vec![0, 1, 2, 3, 4] });
    for country in &mut map.countries {
        country.lone = vec![3, 6, 8, 11, 12];
    }
    map
}

/// The ground at `spot`, in voxels, on the facet of the lattice there, in voxels.
fn ground(list: &List, map: &Map, seed: u64, [x, z]: [i64; 2]) -> f64 {
    let corner = list.square.map(|n| n * SQUARE);
    let [low_x, low_z] = [x, z].map(|at| at.div_euclid(NODE) * NODE);
    let [f, g] = [x - low_x, z - low_z].map(|at| at as f64 / NODE as f64);
    let node = |i, k| list.foot(map, seed, corner[0] + low_x + i * NODE, corner[1] + low_z + k * NODE).ground as f64;
    let (a, c) = (node(0, 0), node(1, 1));
    let value = if f >= g {
        let b = node(1, 0);
        a + (b - a) * f + (c - b) * g
    } else {
        let b = node(0, 1);
        a + (b - a) * g + (c - b) * f
    };
    // To the 256th under it, as the rules hold.
    value.floor() / Q as f64
}

/// How far `spot` is off the rectangle from `low` to `high`, in voxels.
fn off(low: [i64; 2], high: [i64; 2], spot: [f64; 2]) -> f64 {
    let [x, z] = [0, 1].map(|i| (low[i] as f64 - spot[i]).max(spot[i] - high[i] as f64).max(0.0));
    x.hypot(z)
}

/// Whether `building` of `list`, which stands from `low` to `high` with front door approach `door`,
/// keeps off all it has to and has even origin, even whole-metre floor, and ground within [-2 m..+1 m].
fn stands(list: &List, map: &Map, seed: u64, building: &LoneBuilding, [low, high]: [[i64; 2]; 2], door: [i64; 2]) {
    let at = format!("seed {seed} {:?} {building:?}", list.square);
    assert!(low[0] % 2 == 0 && low[1] % 2 == 0, "origin not even: {at}");
    assert!(building.floor % 2 == 0, "floor not on whole metre: {at}");
    let voxels = |of: i64| of as f64 / Q as f64;
    for road in roads(list) {
        let half = map.roads[usize::from(road.kind)].half_width as f64;
        for t in (0..=road.whole()).step_by(256) {
            let on = middle(road, t).map(voxels);
            assert!(road.within(t) >= 0 || off(low, high, on) > half, "on a tread of {:?}: {at}", road.ends);
        }
        for &bore in &road.bores[..usize::from(road.bored)] {
            for mouth in bore {
                let mouth = road.point(mouth.into()).map(voxels);
                assert!(off(low, high, mouth) >= 16.0, "by a mouth of {:?}: {at}", road.ends);
            }
        }
    }
    for place in &list.places[..list.place_count] {
        let middle = place.at.map(|at| voxels(at.into()));
        assert!(off(low, high, middle) > f64::from(place.level_radius), "on a place's level ground: {at}");
    }
    let floor = f64::from(building.floor);
    let [w, d] = [0, 1].map(|i| high[i] - low[i]);
    let [x, z] = low;
    for spot in [low, [x + w, z], [x, z + d], high, [x + w / 2, z + d / 2]] {
        let over = ground(list, map, seed, spot) - floor;
        assert!((-4.0..=2.0).contains(&over), "the ground at {spot:?} lies {over} over the floor: {at}");
    }
    let step = ground(list, map, seed, door) - floor;
    assert!(step.abs() <= 1.0, "the ground before the door is {step} off the floor: {at}");
}

/// A list that holds `road` and nothing else.
fn alone(road: &LinkRoad) -> List {
    let mut list = List::new();
    (list.roads[0], list.road_count) = (*road, 1);
    list
}

#[test]
fn a_building_stands_over_a_tunnel_only_as_far_in_as_it_would_stand_off_the_road() {
    let map = roaded();
    let half = map.roads[0].half_width;

    // Straight along a diagonal, its first mouth at about (1286, 1286).
    let len = (2 * 1448_i64 * 1448 * Q * Q).isqrt();
    let mut road =
        LinkRoad { start: [(924 * Q) as i32; 2], axis: [1448; 2], len: len as i32, stages: 32, ..LinkRoad::NONE }
            .with_line();
    (road.bores[0], road.bored) = ([8 << 12, 14 << 12], 1);
    let list = alone(&road);
    // 82 voxels inside at its middle, which is 14 from the mouth at its corner.
    assert!(!list.clear(&map, [1344; 2], MAX_LONE_SIDE), "a large building over the mouth");
    assert!(list.clear(&map, [1396; 2], MAX_LONE_SIDE), "a large building well inside");

    // Two lanes a stage aslant: the point of the road nearest a spot beside it lies farther in than the spot.
    let mut road = LinkRoad { axis: [1024, 0], len: (1024 * Q) as i32, stages: 16, ..LinkRoad::NONE }.with_line();
    let lanes = [0, 0, 0, 0, 1, 3, 5, 7, 8, 8, 7, 5, 3, 1, 0, 0, 0];
    road.side[..17].copy_from_slice(&lanes.map(|lane| lane * LANE_UNITS as i16));
    road.finish_aabb();
    (road.bores[0], road.bored) = ([4 << 12, 9 << 12], 1);
    let (long, middle) = (6, [314, 73]);
    let near = road.near(middle.map(|at| at * Q)).expect("by the road");
    let keep = half + long + 8 + 16;
    assert!(road.within(near.stage) > 64 * Q && near.away <= keep * Q, "no such spot: {near:?}");
    assert!(!alone(&road).clear(&map, middle, long), "a building 58 voxels in");
}

#[test]
fn a_lone_building_keeps_off_what_others_have_and_stands_on_its_ground() {
    let map = lonely();
    let plans = &map.lone.as_ref().expect("lone").plans;
    let mut builder = Box::new(Builder::new());
    let (mut buildings, mut kinds, mut turns) = (0, BTreeSet::new(), BTreeSet::new());
    // Squares with tunnels among them. In [11, -3] a building would stand by a mouth, were any over a tunnel let.
    let set = [(5, [1, -8]), (5, [31, 30]), (5, [34, 29]), (7, [-9, 9]), (8, [5, -7]), (5, [11, -3]), (5, [0, 0])];
    for (seed, square) in set {
        let list = built(&mut builder, &map, seed, square);
        let corner = square.map(|n| n * SQUARE);
        let mut before = None;
        for building in &list.lone[..list.lone_count] {
            let plan_idx = plans[usize::from(building.kind)];
            let low = building.at.map(i64::from);
            let [px, pz] = low.map(|at| at / 128);
            let world_plot = [(corner[0] + low[0]).div_euclid(128), (corner[1] + low[1]).div_euclid(128)];
            let vseed = lone_variant_seed(seed, world_plot, u64::from(building.spot()));
            let fp = map.buildings.pick_variant_footprint(plan_idx, vseed);
            assert_eq!(fp.turn, building.turn());
            assert_eq!(fp.mirror_x, building.mirror_x());
            assert_eq!(fp.front_outward, building.door);
            let high = [low[0] + i64::from(fp.out_w), low[1] + i64::from(fp.out_d)];
            let pad_lo = [i64::from(fp.envelope_pad[0]), i64::from(fp.envelope_pad[2])];
            let pad_hi = [i64::from(fp.envelope_pad[1]), i64::from(fp.envelope_pad[3])];
            assert!(
                (0..2).all(|i| {
                    let plot_lo = [px, pz][i] * 128;
                    low[i] - pad_lo[i] >= plot_lo + 12
                        && high[i] + pad_hi[i] <= plot_lo + 116
                        && high[i] + pad_hi[i] <= SQUARE
                }),
                "out of its plot: seed {seed} {square:?} {building:?}"
            );
            assert!(before.replace((pz, px)) < Some((pz, px)), "out of the plots' order in {square:?}");
            let door = [low[0] + i64::from(fp.front_before[0]), low[1] + i64::from(fp.front_before[1])];
            stands(&list, &map, seed, building, [low, high], door);
            buildings += 1;
            kinds.insert(building.kind);
            turns.insert((building.door, building.turn()));
        }
    }
    assert!(buildings > 400 && kinds.len() == 5 && turns.len() == 4, "{buildings} buildings, {kinds:?}, {turns:?}");
}
