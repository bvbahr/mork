//! A bend of a given radius on flat ground: whether the driver holds it, and that too tight a one is told.

use std::sync::Arc;

use crate::car::CAR;
use crate::course::Course;
use crate::ground::Ground;
use crate::trip;

/// 100 m straight, a quarter turn to the left of `radius`, 100 m straight, and the same turn back with its own straight
/// behind it, a point every metre.
fn line(radius: f64) -> Course {
    let mut points = vec![[0.0, 0.0]];
    let mut heading = 0.0f64;
    let mut walk = |long: f64, turn: f64| {
        let steps = long.ceil() as u32;
        for _ in 0..steps {
            let step = long / f64::from(steps);
            heading += turn * step / 2.0;
            let last = *points.last().expect("it starts somewhere");
            points.push([last[0] + step * heading.sin(), last[1] + step * heading.cos()]);
            heading += turn * step / 2.0;
        }
    };
    let quarter = radius * std::f64::consts::FRAC_PI_2;
    for (long, turn) in [(100.0, 0.0), (quarter, 1.0), (100.0, 0.0), (quarter, -1.0), (100.0, 0.0)] {
        walk(long, turn / radius);
    }
    Course { name: format!("bend {radius}"), points }
}

/// How far a point lies from the line, its first and last segments carried on past the ends.
fn away(course: &Course, x: f64, z: f64) -> f64 {
    let last = course.points.len() - 2;
    course
        .points
        .windows(2)
        .enumerate()
        .map(|(i, p)| {
            let way = [p[1][0] - p[0][0], p[1][1] - p[0][1]];
            let (low, high) = (if i == 0 { f64::MIN } else { 0.0 }, if i == last { f64::MAX } else { 1.0 });
            let t = (((x - p[0][0]) * way[0] + (z - p[0][1]) * way[1]) / (way[0] * way[0] + way[1] * way[1]))
                .clamp(low, high);
            (x - p[0][0] - way[0] * t).hypot(z - p[0][1] - way[1] * t)
        })
        .fold(f64::MAX, f64::min)
}

pub fn run(radius: f64, speed: f64) {
    let ground = Arc::new(Ground::sheet(-10..60, -10..60, |_, _| 0.0));
    let course = line(radius);
    let trip = trip::drive(&ground, &course, speed, false, 120.0);
    let edge = |t: &trip::Tick| {
        t.wheels.iter().map(|w| away(&course, w[0], w[2]) + CAR.width / 2.0).fold(0.0, f64::max)
    };
    let most = trip.ticks.iter().map(edge).fold(0.0, f64::max);
    let middle = trip.ticks.iter().map(|t| away(&course, t.at[0], t.at[2])).fold(0.0, f64::max);
    let side = trip.ticks.windows(15).map(|w| (w.iter().map(|t| t.side).sum::<f64>() / 15.0).abs()).fold(0.0, f64::max);
    let lifted = trip.ticks.iter().filter(|t| t.on.iter().any(|on| !on)).count() as f64 / trip::TICK_RATE;
    let last = &trip.ticks[trip.ticks.len().saturating_sub(60)..];
    let swing = last.iter().map(|t| away(&course, t.at[0], t.at[2])).fold(0.0, f64::max);
    println!(
        "bend of {radius} m at {speed} m/s: {}, wheel's edge at most {most:.2} m from the middle, the car's middle \
         {middle:.2} m, {swing:.3} m on the last straight's end; {side:.2} g sideways, {lifted:.2} s with a wheel up",
        trip.end
    );
}
