//! The chosen roads, each driven both ways along its own middle, and what is read off each drive against the bounds
//! of the unit's record.

use std::fmt::Write as _;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::car::CAR;
use crate::choose::half_tread;
use crate::course::Course;
use crate::ground::Ground;
use crate::map::{self, Line, Road};
use crate::onemass;
use crate::slopes::KINDS;
use crate::trip::{self, TICK_RATE, Tick, Trip};

/// The bounds: the seat's g RMS over a road, and the longest a wheel may be in the air.
pub const SHAKE: f64 = 0.30;
pub const AIR: f64 = 0.3;

#[derive(Clone, Copy, Default)]
pub struct Spot {
    pub most: f64,
    /// Where along the driven way.
    pub at: f64,
}

impl Spot {
    fn take(&mut self, value: f64, at: f64) {
        if value > self.most {
            *self = Self { most: value, at };
        }
    }
}

pub struct Told {
    pub end: &'static str,
    pub length: f64,
    pub mean: f64,
    pub least: Spot,
    pub rms: f64,
    pub worst: Spot,
    pub one_mass: f64,
    pub edge: Spot,
    pub air: Spot,
    pub strikes: u32,
    pub struck: Spot,
    pub rims: u32,
    pub rimmed: Spot,
    pub side: Spot,
    pub steepest: Spot,
    pub bits: u64,
}

/// The line to drive: the road's stretch one way or the other.
pub fn course(road: &Road, back: bool) -> Course {
    let mut points: Vec<[f64; 2]> = road.stretch().iter().map(|p| p.at).collect();
    if back {
        points.reverse();
    }
    Course { name: road.name(), points }
}

/// The slope in percent of the baked ground under a wheel, by the facet there.
pub fn facet(ground: &Ground, wheel: [f64; 3]) -> Option<(f64, f64, [f64; 3])> {
    ground.under(wheel[0], wheel[2], wheel[1] + 0.3).map(|(y, n)| (100.0 * n[0].hypot(n[2]) / n[1], y, n))
}

pub fn read(road: &Road, ground: &Ground, course: &Course, trip: &Trip, speed: f64) -> Told {
    let line = Line::new(&road.line);
    let length = course.length();
    let ticks = &trip.ticks;
    let whole = ticks.len().max(1) as f64 / TICK_RATE;
    let mut told = Told {
        end: trip.end,
        length,
        mean: ticks.last().map_or(0.0, |t| t.s) / whole,
        least: Spot { most: f64::MAX, at: 0.0 },
        rms: trip::rms(ticks),
        worst: Spot::default(),
        one_mass: 0.0,
        edge: Spot::default(),
        air: Spot::default(),
        strikes: 0,
        struck: Spot::default(),
        rims: 0,
        rimmed: Spot::default(),
        side: Spot::default(),
        steepest: Spot::default(),
        bits: trip.bits,
    };
    let (mut quiet, mut quiet_rim) = (99, 99);
    let mut up = [0u32; 4];
    let (mut from, mut sum) = (0, 0.0);
    for (n, tick) in ticks.iter().enumerate() {
        if tick.speed < told.least.most {
            told.least = Spot { most: tick.speed, at: tick.s };
        }
        // The worst 100 m, or the whole where the road is shorter.
        sum += tick.bump * tick.bump;
        while tick.s - ticks[from].s > 100.0 {
            sum -= ticks[from].bump * ticks[from].bump;
            from += 1;
        }
        if tick.s >= 100.0f64.min(length - 2.0) {
            told.worst.take((sum.max(0.0) / (n + 1 - from) as f64).sqrt(), ticks[from].s);
        }
        for (i, wheel) in tick.wheels.iter().enumerate() {
            let away = line.nearest(wheel[0], wheel[2], 24.0).map_or(24.0, |near| near.away);
            told.edge.take(away + CAR.width / 2.0, tick.s);
            up[i] = if tick.on[i] { 0 } else { up[i] + 1 };
            told.air.take(f64::from(up[i]) / TICK_RATE, tick.s);
            if let Some((slope, ..)) = facet(ground, *wheel) {
                told.steepest.take(slope, tick.s);
            }
        }
        if tick.hull {
            told.strikes += u32::from(quiet > 3);
            told.struck.take(tick.struck.max(1e-9), tick.s);
            quiet = 0;
        } else {
            quiet += 1;
        }
        if tick.rim {
            told.rims += u32::from(quiet_rim > 3);
            told.rimmed.take(tick.struck.max(1e-9), tick.s);
            quiet_rim = 0;
        } else {
            quiet_rim += 1;
        }
        if n >= 15 {
            let side = ticks[n - 14..=n].iter().map(|t: &Tick| t.side).sum::<f64>() / 15.0;
            told.side.take(side.abs(), tick.s);
        }
    }
    let at = |s: f64| course.at(s.max(0.0));
    told.one_mass = onemass::ride(at, length - 2.0, speed, |x, z| {
        let near = line.nearest(x, z, 24.0).map_or(0.0, |n| n.height);
        ground.under(x, z, near + 3.0).map_or(near, |h| h.0)
    });
    told
}

impl Told {
    /// The bounds it misses.
    pub fn misses(&self, kind: usize) -> Vec<String> {
        let mut out = Vec::new();
        if self.end != "finished" {
            out.push(format!("ended {}", self.end));
        }
        if self.rms > SHAKE {
            out.push("ride".into());
        }
        if self.edge.most > half_tread(kind) {
            out.push("off tread".into());
        }
        if self.air.most > AIR {
            out.push("air".into());
        }
        if self.strikes > 0 {
            out.push("hull".into());
        }
        out
    }
}

pub const HEADER: &str = "# kind\troad\tway\tend\tlength m\tmean m/s\tleast m/s@m\tg RMS\tworst 100 m g@m\tone-mass g\t\
                          wheel edge m/half tread@m\tair s@m\thull n/m/s@m\trim n/m/s@m\tside g@m\tsteepest facet \
                          %@m\tbits\tmisses";

pub fn row(road: &Road, back: bool, told: &Told) -> String {
    let misses = told.misses(road.kind);
    format!(
        "{}\t{}\t{}\t{}\t{:.0}\t{:.2}\t{:.2}@{:.0}\t{:.3}\t{:.3}@{:.0}\t{:.3}\t{:.2}/{:.2}@{:.0}\t{:.2}@{:.0}\t{}/{:.2}@{:.0}\t\
         {}/{:.2}@{:.0}\t{:.2}@{:.0}\t{:.2}@{:.0}\t{:016x}\t{}",
        KINDS[road.kind].0,
        road.name(),
        if back { "back" } else { "on" },
        told.end,
        told.length,
        told.mean,
        told.least.most,
        told.least.at,
        told.rms,
        told.worst.most,
        told.worst.at,
        told.one_mass,
        told.edge.most,
        half_tread(road.kind),
        told.edge.at,
        told.air.most,
        told.air.at,
        told.strikes,
        told.struck.most,
        told.struck.at,
        told.rims,
        told.rimmed.most,
        told.rimmed.at,
        told.side.most,
        told.side.at,
        told.steepest.most,
        told.steepest.at,
        told.bits,
        if misses.is_empty() { "-".into() } else { misses.join(", ") }
    )
}

/// What the ground is about the place a metres along the way: the car's state there and the facets under its wheels.
pub fn look(road: &Road, ground: &Ground, course: &Course, trip: &Trip, at: f64, span: f64) -> String {
    let line = Line::new(&road.line);
    let mut out = String::new();
    for tick in trip.ticks.iter().filter(|t| (t.s - at).abs() <= span).step_by(3) {
        let near = line.nearest(tick.at[0], tick.at[2], 24.0);
        let _ = write!(
            out,
            "s {:6.1} at {:.1},{:.1},{:.1} v {:5.2} bump {:+.2} road h {:.2}{} |",
            tick.s,
            tick.at[0],
            tick.at[1],
            tick.at[2],
            tick.speed,
            tick.bump,
            near.map_or(f64::NAN, |n| n.height),
            if near.is_some_and(|n| n.tunnel) { " tunnel" } else { "" }
        );
        for (i, wheel) in tick.wheels.iter().enumerate() {
            let away = line.nearest(wheel[0], wheel[2], 24.0).map_or(f64::NAN, |n| n.away);
            match facet(ground, *wheel) {
                Some((slope, y, _)) => {
                    let _ = write!(out, " {away:.1}m {slope:4.1}% y{y:.2}{}", if tick.on[i] { "" } else { " UP" });
                }
                None => out.push_str(" none"),
            }
        }
        let _ = writeln!(out, "{}{}", if tick.hull { " HULL" } else { "" }, if tick.rim { " RIM" } else { "" });
    }
    let _ = writeln!(out, "# course length {:.0}", course.length());
    out
}

/// One road's two drives.
pub struct Driven {
    pub rows: Vec<String>,
}

pub fn drive_one(road: &Road, ground: &Arc<Ground>, back: bool, speed: f64) -> (Course, Trip, Told) {
    let course = course(road, back);
    let trip = trip::drive(ground, &course, speed, false, course.length() / speed * 3.0 + 60.0);
    let told = read(road, ground, &course, &trip, speed);
    (course, trip, told)
}

/// Drives the roads over four threads and gives their rows in order; `speed` says what each kind is driven at.
pub fn all(roads: &[Road], speed: impl Fn(usize) -> Option<f64> + Sync) -> String {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(vec![Vec::new(); roads.len()]);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while let Some((i, road)) =
                    Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, roads.get(i)?)))
                {
                    let Some(speed) = speed(road.kind) else { continue };
                    let ground = Arc::new(map::ground(road, None));
                    let rows: Vec<String> =
                        [false, true].map(|back| row(road, back, &drive_one(road, &ground, back, speed).2)).into();
                    done.lock().expect("no drive panicked")[i] = rows;
                }
            });
        }
    });
    let rows: Vec<String> = done.into_inner().expect("no drive panicked").concat();
    format!("{HEADER}\n{}\n", rows.join("\n"))
}
