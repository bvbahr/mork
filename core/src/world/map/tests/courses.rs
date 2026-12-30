//! The ways that come nearest the guards, on lanes and on parts of lanes: walks of the search's own steps
//! round drawn arches, out to the corridor's edges and along them. The spline, the octagon, the cover's
//! strip and the nearest point are held against them.

use super::super::bend::{Course, arch, most_height, most_lanes};
use super::super::links::octagon;
use super::super::road::LinkRoad;
use super::super::tunnel::{LEAST, Tunnels};
use super::roads::nearest_error;
use super::tunnels::{assert_cover_try_bounds, first_bore_end};
use super::*;

/// The links the ways are laid on, by their axes: among them the longest and the shortest stage a link of 10,
/// 11 and 30 stages may have, or near it, along the axes and askew.
const AXES: [[i16; 2]; 4] = [[671, 0], [476, -476], [1888, 0], [1336, 1336]];

/// One way, and the station where it is hardest: where it slants most, bends most, or the middle of its
/// longest run along the corridor's edge.
struct Fixture {
    road: LinkRoad,
    station: usize,
}

/// How far a road goes: the most its offset changes over a stage, the most that change does, both in offset
/// units, and how many stations in a row lie within half a lane of the corridor's edge, each with where that is.
fn extremes(road: &LinkRoad) -> [(i64, usize); 3] {
    let stages = usize::from(road.stages);
    let side = |i: usize| i64::from(road.side[i]);
    let first = (0..stages).map(|i| ((side(i + 1) - side(i)).abs(), i)).max().expect("stages");
    let second = (1..stages).map(|i| ((side(i + 1) - 2 * side(i) + side(i - 1)).abs(), i)).max().expect("stages");
    let (mut edge, mut run) = ((0, 0), 0);
    for i in 1..stages {
        run = if side(i).abs() >= most_lanes(i, stages) * LANE_UNITS - LANE_UNITS / 2 { run + 1 } else { 0 };
        edge = edge.max((run, i - usize::try_from(run / 2).expect("small")));
    }
    [first, second, edge]
}

/// The way on `course` that makes, every `swing` stations, for the other side as hard as its steps let it,
/// and still ends in the far place.
fn walk(course: &Course<'_>, swing: usize, phase: usize) -> [i16; STATIONS] {
    let stages = course.stages;
    // Whether a way can still end from station `i` on `lane`, come to by `arrived` lanes beside the arch's.
    let at = |i: usize, lane: i64, arrived: i64| (i, (lane + SIDE_LANES) as usize, (arrived + 2) as usize);
    let mut can = vec![[[false; 5]; 2 * SIDE_LANES as usize + 1]; stages + 1];
    can[stages][SIDE_LANES as usize] = [true; 5];
    let next = |can: &[[[bool; 5]; 33]], i: usize, lane: i64, arrived: i64, turn: i64| {
        let by = arrived + turn;
        let step = course.step(i, lane, arrived, by)?;
        let (i, lane, arrived) = at(i + 1, step.next, by);
        can[i][lane][arrived].then_some((step.next, by))
    };
    let turns = |i: usize| if i == 0 { 0..=0 } else { -1..=1 };
    for i in (0..stages).rev() {
        for lane in -SIDE_LANES..=SIDE_LANES {
            for arrived in -2..=2 {
                let (i, l, a) = at(i, lane, arrived);
                can[i][l][a] = turns(i).any(|turn| next(&can, i, lane, arrived, turn).is_some());
            }
        }
    }
    let mut side = [0i16; STATIONS];
    let first = [2, -2, 1, -1, 0].map(|by| by * if phase == 0 { 1 } else { -1 });
    let mut arrived = first.into_iter().find(|&by| next(&can, 0, 0, by, 0).is_some()).expect("a way");
    let mut lane = 0;
    for i in 0..stages {
        let towards = if ((i + swing / 2) / swing + phase).is_multiple_of(2) { 1 } else { -1 };
        let tries = if i == 0 { [0; 3] } else { [towards, 0, -towards] };
        (lane, arrived) = tries.into_iter().find_map(|turn| next(&can, i, lane, arrived, turn)).expect("a way");
        side[i + 1] = course.offset(i + 1, lane) as i16;
    }
    side
}

/// Of each link in `AXES`, the way that slants hardest, the one that bends hardest and the one longest along
/// the corridor's edge, of the walks round arches of many heights, tops and sides.
fn fixtures() -> Vec<Fixture> {
    let mut fixtures = Vec::new();
    for axis in AXES {
        let [x, z] = axis.map(i64::from);
        let len = ((x * x + z * z) * Q * Q).isqrt();
        let stages = ((len / Q + STAGE / 2) / STAGE) as usize;
        let long = len / stages as i64;
        let empty = LinkRoad { axis, len: len as i32, stages: stages as u8, ..LinkRoad::NONE };
        let mut hardest: [(i64, Option<Fixture>); 3] = [(0, None), (0, None), (0, None)];
        let mut bow = [0; STATIONS];
        for percent in [100, 90, 75, 60, 45, 30, 15] {
            for (apex, to) in [40, 50, 60].into_iter().flat_map(|apex| [(apex, 1), (apex, -1)]) {
                arch(&mut bow, stages, most_height(stages, long) * percent / 100, apex, to);
                let course = Course::new(&bow, stages, long);
                for swing in [3, 4, 6, 12, stages] {
                    for phase in 0..2 {
                        let road = LinkRoad { side: walk(&course, swing, phase), ..empty }.with_line();
                        for (kept, (much, station)) in hardest.iter_mut().zip(extremes(&road)) {
                            if much > kept.0 {
                                *kept = (much, Some(Fixture { road, station }));
                            }
                        }
                    }
                }
            }
        }
        fixtures.extend(hardest.into_iter().map(|(_, fixture)| fixture.expect("a way of the kind")));
    }
    fixtures
}

fn float(n: i64) -> f64 {
    f64::from(i32::try_from(n).expect("a place by a link"))
}

/// The fixtures go past what whole lanes reach, 512 and 256 offset units, to near the guards, and the road's
/// own spline through them keeps the slant and the radius; so does its corridor the octagon.
#[test]
fn the_hardest_ways_keep_their_bounds() {
    let mut most = [0i64; 3];
    let mut tunnels = Box::new(Tunnels::new());
    let mut dummy = Counts::NONE;
    let mut spots = 0;
    let mut nearest = 0.0f64;
    for Fixture { road, station } in fixtures() {
        for (most, (much, _)) in most.iter_mut().zip(extremes(&road)) {
            *most = (*most).max(much);
        }
        let stages = usize::from(road.stages);
        let long = i64::from(road.len) / stages as i64;

        // The spline, a 64th of a stage apart, as `bend::tests` holds it.
        let mut before = road.offset(0).1;
        for t in (64..=road.whole()).step_by(64) {
            let slope = road.offset(t).1;
            assert!(slope.abs() * 40 <= long * 21 + 40, "slant {slope} of {long}");
            let curve = (slope - before).abs() * 64;
            assert!(curve * MIN_RADIUS * Q <= long * long + 128 * MIN_RADIUS * Q, "curve {curve} of {long}");
            before = slope;
        }

        // The octagon holds all a road may shape, `ROAD_REACH` from its middle.
        let corners = octagon([0, 0], road.axis.map(i64::from), [0, 0]).map(|corner| corner.map(float));
        for t in (0..=road.whole()).step_by(256) {
            let [x, z] = road.point(t).map(float);
            for j in 0..corners.len() {
                let ([ax, az], [bx, bz]) = (corners[j], corners[(j + 1) % corners.len()]);
                // The two corners of a short link's peak are one.
                if (bx - ax).hypot(bz - az) < float(Q) {
                    continue;
                }
                let inside = -((bx - ax) * (z - az) - (bz - az) * (x - ax)) / (bx - ax).hypot(bz - az);
                let reach = float(ROAD_REACH * Q);
                assert!(inside >= reach, "{:?}: {inside} inside side {j} at {t}", road.axis);
            }
        }

        // The nearest point round where the way is hardest, and at its start.
        let stage = f64::from(road.len) / float(Q) / float(stages as i64);
        for at in [float(station as i64) * stage, 0.0] {
            let (error, found) = nearest_error(&road, at - 16.0..at + 16.0);
            nearest = nearest.max(error);
            spots += found;
        }

        // The cover's strip, over bores from a little before the hardest station.
        tunnels.start_mode::<false>(&mut dummy);
        tunnels.measure_mode::<false>(&road, &mut dummy);
        let max_j = (stages - 1) * TESTS as usize;
        let from = (station * TESTS as usize).saturating_sub(16).clamp(8, max_j - 40);
        for target in [LEAST, 120, 592] {
            if let Some((to, length)) = first_bore_end(&tunnels.lengths, from, max_j, target) {
                let label = format!("{:?} j={from}..{to}", road.axis);
                assert_cover_try_bounds(&label, &road, from, to, length, target == LEAST);
            }
        }
    }
    // Offset units: the guards let a way change by 564 over a stage at most, and that change by 311.
    // Whole lanes reach 512 and 256.
    assert!(most[0] >= 555, "{most:?}");
    assert!(most[1] >= 300, "{most:?}");
    assert!(most[2] >= 8, "{most:?}");
    assert!(spots > 4_000 && nearest < 0.1, "{spots} spots, the worst {nearest}");
}
