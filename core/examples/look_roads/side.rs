//! What makes a road's sideways g: the same road driven with one suspected cause after another taken away.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::car::CAR;
use crate::course::Course;
use crate::ground::Ground;
use crate::map::{self, Line, Near, Road};
use crate::roads;
use crate::slopes::KINDS;
use crate::trip::{self, TICK_RATE, Trip};

const STEP: f64 = 0.5;

/// A ground of half-metre squares about the road's line, each corner as high as `height` of the line's place
/// nearest it: no facet of the field and no fall across the road.
fn ribbon(road: &Road, height: impl Fn(&Near) -> f64) -> Ground {
    let line = Line::new(&road.line);
    let mut squares = BTreeSet::new();
    let reach = (12.0 / STEP) as i64;
    for p in road.stretch() {
        let at = p.at.map(|c| (c / STEP).round() as i64);
        for i in -reach..reach {
            for j in -reach..reach {
                squares.insert((at[0] + i, at[1] + j));
            }
        }
    }
    let corner = |i: i64, j: i64| {
        let (x, z) = (i as f64 * STEP, j as f64 * STEP);
        [x, line.nearest(x, z, 24.0).map_or(0.0, |n| height(&n)), z]
    };
    Ground::new(squares.into_iter().flat_map(|(i, j)| {
        let q = [corner(i, j), corner(i, j + 1), corner(i + 1, j + 1), corner(i + 1, j)];
        [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]
    }))
}

/// The line with each point the mean of those within `reach` metres of it along the line.
fn smoothed(course: &Course, reach: f64) -> Course {
    let long = course.length();
    let points = (0..=long.floor() as usize)
        .map(|n| {
            let s = n as f64;
            let reach = reach.min(s).min(long - s).max(0.0).floor() as i32;
            let mut sum = [0.0; 2];
            for d in -reach..=reach {
                let p = course.at(s + f64::from(d));
                sum = [sum[0] + p[0], sum[1] + p[1]];
            }
            sum.map(|c| c / f64::from(2 * reach + 1))
        })
        .collect();
    Course { name: course.name.clone(), points }
}

/// The signed bend of the line at `s`, as the g it takes at `speed`, by three points 8 m apart; left positive.
fn bend(course: &Course, s: f64, speed: f64) -> f64 {
    let [a, b, c] = [course.at(s - 8.0), course.at(s), course.at(s + 8.0)];
    let side = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).hypot(p[1] - q[1]);
    let twice = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    -speed * speed * 2.0 * twice / (side(a, b) * side(b, c) * side(a, c)) / 9.81
}

/// How far left of the line a point is.
fn left(course: &Course, s: f64, at: [f64; 3]) -> f64 {
    let (a, b, p) = (course.at(s - 0.5), course.at(s + 0.5), course.at(s));
    let way = [b[0] - a[0], b[1] - a[1]];
    ((at[0] - p[0]) * way[1] - (at[2] - p[1]) * way[0]) / way[0].hypot(way[1]).max(1e-9)
}

/// The sideways g of the half second ending at tick `n`, signed.
fn side(trip: &Trip, n: usize) -> f64 {
    trip.ticks[n - 14..=n].iter().map(|t| t.side).sum::<f64>() / 15.0
}

/// The largest sideways g and where, over the ticks whose place lies in `span`.
fn most(trip: &Trip, span: std::ops::Range<f64>) -> (f64, f64) {
    (14..trip.ticks.len())
        .filter(|&n| span.contains(&trip.ticks[n].s))
        .map(|n| (side(trip, n).abs(), trip.ticks[n].s))
        .fold((0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a })
}

pub fn run(road: &Road) {
    let speed = KINDS[road.kind].2;
    let grade = KINDS[road.kind].1 as f64 / 100.0;
    let line = Line::new(&road.line);
    // The road's heights with each the mean of those within 80 m along the line: its grades kept, its crests and dips
    // drawn out.
    let height_at = |s: f64| {
        let i = line.along.partition_point(|&a| a < s).clamp(1, road.line.len() - 1);
        let t = ((s - line.along[i - 1]) / (line.along[i] - line.along[i - 1]).max(1e-9)).clamp(0.0, 1.0);
        road.line[i - 1].height + (road.line[i].height - road.line[i - 1].height) * t
    };
    let drawn: Vec<f64> = (0..=line.along[line.along.len() - 1] as usize)
        .map(|n| (-80..=80).map(|d| height_at(n as f64 + f64::from(d))).sum::<f64>() / 161.0)
        .collect();
    let grounds = [
        ("baked from the field", Arc::new(map::ground(road, None))),
        ("the road's heights, no cross fall, no facets", Arc::new(ribbon(road, |n| n.height))),
        ("flat", Arc::new(ribbon(road, |_| 0.0))),
        ("the road's heights upside down, crests for dips", Arc::new(ribbon(road, |n| -n.height))),
        (
            "the road's heights drawn out over 80 m each way",
            Arc::new(ribbon(road, |n| {
                let i = (n.along as usize).min(drawn.len() - 2);
                drawn[i] + (drawn[i + 1] - drawn[i]) * (n.along - i as f64).clamp(0.0, 1.0)
            })),
        ),
        ("an even slope at the limit, rising along the line", Arc::new(ribbon(road, move |n| grade * n.along))),
        ("an even slope at the limit, falling along the line", Arc::new(ribbon(road, move |n| -grade * n.along))),
    ];
    for back in [false, true] {
        let way = if back { "back" } else { "on" };
        let own = roads::course(road, back);
        let smooth = smoothed(&own, 10.0);
        let mut worst = 0.0;
        for (name, ground, course) in grounds.iter().map(|(n, g)| (*n, g, &own)).chain([(
            "flat, the line smoothed over 10 m each way",
            &grounds[2].1,
            &smooth,
        )]) {
            let trip = trip::drive(ground, course, speed, false, course.length() / speed * 3.0 + 60.0);
            let all = most(&trip, 0.0..f64::MAX);
            if worst == 0.0 {
                worst = all.1;
            }
            let there = most(&trip, worst - 40.0..worst + 40.0);
            let edge = trip
                .ticks
                .iter()
                .flat_map(|t| t.wheels.map(|w| (line.nearest(w[0], w[2], 24.0).map_or(24.0, |n| n.away), t.s)))
                .fold((0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a });
            println!(
                "{} {way}, {name}: {}, {:.3} g at {:.0} m; within 40 m of {worst:.0} m {:.3} g; wheel edge {:.2} m at \
                 {:.0} m",
                road.name(),
                trip.end,
                all.0,
                all.1,
                there.0,
                edge.0 + CAR.width / 2.0,
                edge.1
            );
            if name.starts_with("baked") || name == "flat" {
                println!(
                    "  s m\tside g\tline's bend g\tcar left of line m\tspeed m/s\troad's grade %\tthrottle\tbrake"
                );
                for n in (14..trip.ticks.len()).step_by((TICK_RATE / 2.0) as usize) {
                    let t = &trip.ticks[n];
                    if t.s < worst - 60.0 || t.s > worst + 30.0 {
                        continue;
                    }
                    let height = |s: f64| {
                        let p = course.at(s);
                        line.nearest(p[0], p[1], 4.0).map_or(f64::NAN, |n| n.height)
                    };
                    // Over the same half second the g is a mean of.
                    println!(
                        "  {:.0}\t{:+.2}\t{:+.2}\t{:+.2}\t{:.2}\t{:+.1}\t{:.2}\t{:.2}",
                        t.s,
                        side(&trip, n),
                        bend(course, t.s - speed / 4.0, t.speed),
                        left(course, t.s, t.at),
                        t.speed,
                        (height(t.s + 2.0) - height(t.s - 2.0)) * 25.0,
                        t.throttle,
                        t.brake
                    );
                }
            }
        }
    }
}
