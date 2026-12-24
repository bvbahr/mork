//! Smooth slopes about each kind's limit, and the same pull worked out by hand from the car's own numbers.

use std::sync::Arc;

use crate::bake;
use crate::car::{CAR, GRAVITY};
use crate::course::Course;
use crate::ground::Ground;
use crate::single::drive::start;
use crate::single::sim::{Input, TICKS};
use crate::trip::{self, Trip};

/// Name, steepest in percent, the speed it is meant for in m/s.
pub const KINDS: [(&str, u32, f64); 3] = [("asphalt", 9, 20.0), ("gravel", 14, 15.0), ("dirt", 22, 10.0)];

const LONG: f64 = 400.0;

/// A plane climbing `percent` toward +z, 48 m wide, from 40 m behind the start to 40 m past the end.
fn plane(percent: u32) -> Arc<Ground> {
    let rise = f64::from(percent) / 100.0;
    Arc::new(bake::surface(-12..12, -20..220, move |_, z| z * rise))
}

fn line(up: bool) -> Course {
    let ends = if up { [[0.0, 0.0], [0.0, LONG]] } else { [[0.0, LONG], [0.0, 0.0]] };
    Course::new("slope", &ends)
}

fn run(ground: &Arc<Ground>, up: bool, speed: f64, stand: bool) -> Trip {
    trip::drive(ground, &line(up), speed, stand, 200.0)
}

/// What the slope asks of the wheels at a speed: the weight's part along it, the tyres' rolling and the air.
fn needed(percent: u32, speed: f64) -> f64 {
    let angle = (f64::from(percent) / 100.0).atan();
    CAR.mass * GRAVITY * (angle.sin() + CAR.rolling * angle.cos()) + CAR.air * speed * speed
}

fn given(speed: f64) -> f64 {
    CAR.pull.min(CAR.power / speed)
}

/// The mean over the last quarter of a drive of the speed and of the pull the pedal asked of the engine.
fn steady(trip: &Trip) -> (f64, f64, f64) {
    let last = &trip.ticks[trip.ticks.len() * 3 / 4..];
    let n = last.len() as f64;
    let speed = last.iter().map(|t| t.speed).sum::<f64>() / n;
    let pull = last.iter().map(|t| t.throttle * given(t.tread.abs().max(1.0))).sum::<f64>() / n;
    let brake = last.iter().map(|t| t.brake).sum::<f64>() / n;
    (speed, pull, brake)
}

pub fn limits() {
    println!(
        "# rolling entry: speed after 200 m and at 400 m (bound >= 0.9 v at 200 m); stand: metres to 0.9 v (bound: \
         gets there within 400 m)\n# pull: what the pedal asked over the last quarter against what the hand \
         calculation needs at that speed, N"
    );
    for (kind, limit, speed) in KINDS {
        for percent in [limit, limit + 1] {
            let ground = plane(percent);
            for (name, up, stand) in [("up", true, false), ("down", false, false), ("up from a stand", true, true)] {
                let trip = run(&ground, up, speed, stand);
                let (end_speed, pull, brake) = steady(&trip);
                let got = trip.ticks.iter().find(|t| t.speed >= 0.9 * speed).map(|t| t.s);
                let low = trip.ticks.iter().map(|t| t.speed).fold(f64::MAX, f64::min);
                let ok = match stand {
                    true => got.is_some(),
                    false => trip.speed_at(200.0).is_some_and(|v| v >= 0.9 * speed),
                };
                let hand = if up { format!("{:.0}", needed(percent, end_speed)) } else { "-".into() };
                println!(
                    "{kind}\t{percent}%\t{name}\tat200 {:.2}\tlast {end_speed:.2}\tleast {low:.2}\t0.9v at {}\tpull \
                     {pull:.0} hand {hand}\tbrake {brake:.2}\trms {:.3}\t{}\t{}",
                    trip.speed_at(200.0).unwrap_or(f64::NAN),
                    got.map_or("never".into(), |s| format!("{s:.0} m")),
                    trip::rms(&trip.ticks),
                    trip.end,
                    if ok { "ok" } else { "MISS" }
                );
            }
        }
    }
}

/// The steepest slope on which `holds` is true, in steps of 1 % from `from` up.
fn steepest(from: u32, holds: impl Fn(u32) -> bool) -> u32 {
    let mut percent = from;
    while percent < 130 && holds(percent + 1) {
        percent += 1;
    }
    percent
}

pub fn climbs() {
    for (kind, limit, speed) in KINDS {
        let nine = 0.9 * speed;
        // Held at 200 m after a rolling entry, as the bound says it, and settled at the slope's far end.
        let at200 = steepest(limit, |p| run(&plane(p), true, speed, false).speed_at(200.0).is_some_and(|v| v >= nine));
        let settled = steepest(limit, |p| {
            let trip = run(&plane(p), true, speed, false);
            trip.end == "finished" && steady(&trip).0 >= nine
        });
        let hand = steepest(1, |p| needed(p, nine) <= given(nine));
        let trip = run(&plane(settled), true, speed, false);
        let (v, pull, _) = steady(&trip);
        println!(
            "{kind} ({speed} m/s): holds 0.9 v at 200 m up to {at200}%, settled up to {settled}%; by hand up to \
             {hand}%. At {settled}% it goes {v:.2} m/s and pulls {pull:.0} N against {:.0} N by hand ({:+.1}%)",
            needed(settled, v),
            100.0 * (pull / needed(settled, v) - 1.0)
        );
    }
    let climbs = |p: u32| {
        let trip = trip::drive(&plane(p), &line(true), 10.0, true, 30.0);
        trip.ticks.last().is_some_and(|t| t.s > 5.0 && t.speed > 0.5) && trip.end != "stuck" && trip.end != "rolled"
    };
    let most = steepest(22, climbs);
    let by_pull = steepest(22, |p| needed(p, 0.0) <= CAR.pull);
    let by_grip = steepest(22, |p| f64::from(p) / 100.0 + CAR.rolling <= CAR.grip);
    let sliding = steepest(22, |p| f64::from(p) / 100.0 + CAR.rolling <= CAR.grip_sliding);
    let trip = trip::drive(&plane(most), &line(true), 10.0, true, 30.0);
    let (v, pull, _) = steady(&trip);
    println!(
        "from a stand it still climbs at {most}% ({v:.2} m/s, pulling {pull:.0} N against {:.0} N by hand); by hand \
         the pull of {:.0} N lasts to {by_pull}%, the grip of all four to {by_grip}%, their sliding grip to {sliding}%",
        needed(most, v),
        CAR.pull
    );
    for percent in [most, most + 1, 65, 70, 75, 78] {
        let (speed, load, tread) = flat_out(percent);
        println!(
            "pedal flat, no driver, {percent}%: {speed:.2} m/s after 6 s, loads {load:.0?} N, treads {tread:.1?} m/s"
        );
    }
}

/// The speed after 6 s from a stand with the pedal held flat and no driver to ease it, and what the wheels then bear
/// and how fast their treads run.
fn flat_out(percent: u32) -> (f64, [f64; 4], [f64; 4]) {
    let mut sim = start(&plane(percent), &line(true), 10.0, trip::way()).expect("the plane holds the car");
    sim.launch(0, 0.0);
    sim.cars[0].input = Input { throttle: 1.0, ..Input::default() };
    for _ in 0..(6.0 * TICKS) as u32 {
        sim.tick();
    }
    let v = sim.velocity(0, CAR.centre);
    let wheels = sim.cars[0].wheels;
    let up = if v[2] < 0.0 { -1.0 } else { 1.0 };
    let speed = up * v.iter().map(|c| c * c).sum::<f64>().sqrt();
    (speed, wheels.map(|w| w.load as f64), wheels.map(|w| w.spin as f64 * CAR.radius))
}
