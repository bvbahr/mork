//! What is driven, and what is told of a drive.
//!
//! Said before the first drive over the hill, so that the figures are read by it and not the other way round.
//!
//! Against the faceted ground:
//! - a course that the car finishes on ramps and not on facets, at 5 or 10 m/s
//! - a ride worse than 0.30 g RMS at the seat at 5 m/s over the gentle or the hill course (what off-road drivers bear
//!   for minutes on end is some 0.25 to 0.3 g), or one a quarter worse than on the ramps
//! - a hull that strikes the ground harder than 1 m/s where the ground is natural and gentler than 20 degrees
//! - two wheels off the ground for longer than on ramps
//!
//! Against Rapier:
//! - single and double precision that end more than half a metre apart on a course that both finish, or end it otherwise
//! - a border between two colliders that moves the seat by more than 0.02 g beside the same line without one
//! - other bits from the same input, or after a save
//! - an allocation in a step once the drive is warm, or a whole tick for 16 cars above 3 ms, a tenth of its 33
//!   (written before the timing as "a step", of which a tick has four: that was a slip, and a step alone would pass)

use serde::Serialize;

use crate::car::CAR;
use crate::ground::{BLOCK, Ground, VOXEL};

/// A line over the ground, by x and z in metres of the world.
#[derive(Clone, Debug)]
pub struct Course {
    pub name: String,
    pub points: Vec<[f64; 2]>,
}

impl Course {
    pub fn new(name: &str, points: &[[f64; 2]]) -> Self {
        Self { name: name.into(), points: points.to_vec() }
    }
    pub fn length(&self) -> f64 {
        self.points.windows(2).map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1])).sum()
    }
    /// The place at a length along the line, and past its end straight on.
    pub fn at(&self, mut s: f64) -> [f64; 2] {
        let last = self.points.len() - 2;
        for (i, p) in self.points.windows(2).enumerate() {
            let long = (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]);
            if s <= long || i == last {
                return [0, 1].map(|k| p[0][k] + (p[1][k] - p[0][k]) * s / long);
            }
            s -= long;
        }
        self.points[0]
    }
    /// The nearest place on the line to a point, sought a little round a known one: its length and how far off it is.
    pub fn nearest(&self, near: f64, x: f64, z: f64) -> (f64, f64) {
        let mut best = (near, f64::MAX);
        for i in -8..=48 {
            let s = (near + f64::from(i) * 0.125).max(0.0);
            let p = self.at(s);
            let off = (x - p[0]).hypot(z - p[1]);
            if off < best.1 {
                best = (s, off);
            }
        }
        best
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Split {
    /// A collider for each chunk column round the cars.
    Columns,
    /// The whole ground as one collider.
    One,
}

/// How a drive is run beside its course and speed.
#[derive(Clone, Copy)]
pub struct Way {
    pub steps: u32,
    pub split: Split,
    pub moving: bool,
    /// How far from the car the local frame's origin lies, along x and z, in metres: 0 for near it.
    pub far: i32,
    pub frames: bool,
}

impl Default for Way {
    fn default() -> Self {
        Self { steps: 4, split: Split::Columns, moving: false, far: 0, frames: false }
    }
}

/// The courses by name. The stage is steep: these are its gentlest 60 m, its easiest way over 8 m of height, its most
/// even 40 m along a slope of some 20 degrees and its straightest way down one of 33.
pub fn courses() -> Vec<Course> {
    vec![
        Course::new("gentle", &[[36.0, 158.0], [51.5, 216.0]]),
        Course::new("hill", &[[40.0, 242.0], [5.0, 181.4]]),
        Course::new("along", &[[40.0, 98.0], [74.6, 78.0]]),
        Course::new("down", &[[-12.0, 78.0], [-12.0, 114.0]]),
        Course::new("trench", &[[64.0, 146.0], [64.0, 174.0]]),
        // The left wheels go some 0.3 m within the edge of the stage's own pit, 2 m deep.
        Course::new("pit", &[[47.0, 170.0], [47.0, 200.0]]),
        // From nearer than the others, as a bounce on today's ground takes the car past or over it.
        Course { name: "block".into(), ..to_block(5.0, 0.0) },
    ]
}

/// A course whose left wheels meet the lone block: so far before it, from the front wheels' tread to its face, and so
/// far aside of its middle.
pub fn to_block(run: f64, aside: f64) -> Course {
    let [x, z] = BLOCK.map(|c| f64::from(c) * VOXEL);
    let z = z + VOXEL / 2.0 - CAR.half_track + aside;
    let from = x + VOXEL + run + CAR.half_base + CAR.radius;
    Course::new(&format!("block {run} {aside}"), &[[from, z], [from - 20.0, z]])
}

/// The mean slope of the ground round a place: its fall to +x and to +z, by a plane fitted over some metres.
fn leaning(ground: &Ground, x: f64, z: f64, half: i32) -> Option<[f64; 2]> {
    let (mut fall, mut whole) = ([0.0; 2], 0.0);
    let from = ground.under(x, z, 500.0)?.0;
    for (i, j) in (-half..=half).flat_map(|i| (-half..=half).map(move |j| (f64::from(i), f64::from(j)))) {
        let y = ground.under(x + i, z + j, 500.0)?.0;
        // A building's side is no slope.
        if (y - from).abs() > 1.6 * f64::from(half) {
            return None;
        }
        fall[0] += i * y;
        fall[1] += j * y;
        whole += i * i;
    }
    Some(fall.map(|f| f / whole))
}

/// Pseudo-random numbers from 0 to 1, the same in each run.
pub fn dice(seed: u64) -> impl FnMut() -> f64 {
    let mut state = seed;
    move || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Whether a line keeps clear of the generator's buildings, the scenes' digs and the stage's rim.
fn natural(course: &Course) -> bool {
    let (mut s, end) = (-3.0, course.length() + 3.0);
    while s < end {
        let [x, z] = course.at(s);
        let out = !(-68.0..172.0).contains(&x) || !(70.0..310.0).contains(&z);
        let scenes = (30.0..106.0).contains(&x) && (160.0..232.0).contains(&z);
        let built = [
            [-48.0, 106.0, -34.0, 124.0],
            [6.0, 102.0, 16.0, 125.0],
            [-37.0, 165.0, -21.0, 187.0],
            [142.0, 206.0, 156.0, 219.0],
            [103.0, 220.0, 117.0, 238.0],
            // The drive's own block and trench.
            [37.0, 125.0, 43.5, 131.5],
            [57.0, 157.0, 71.0, 163.0],
        ];
        if out || scenes || built.iter().any(|b| (b[0]..b[2]).contains(&x) && (b[1]..b[3]).contains(&z)) {
            return false;
        }
        s += 1.0;
    }
    true
}

/// Lines of 40 m whose ground, as it leans over 5 m round each place, is nowhere steeper than so many degrees.
pub fn rides(ground: &Ground, count: usize, most: f64) -> Vec<Course> {
    let mut dice = dice(7);
    let mut out = Vec::new();
    for _ in 0..200_000 {
        if out.len() == count {
            break;
        }
        let (x, z) = (-68.0 + 240.0 * dice(), 70.0 + 240.0 * dice());
        let turn = std::f64::consts::TAU * dice();
        let course =
            Course::new(&format!("ride {}", out.len()), &[[x, z], [x + 40.0 * turn.sin(), z + 40.0 * turn.cos()]]);
        let gentle = |s: f64| {
            let p = course.at(s);
            leaning(ground, p[0], p[1], 2).is_some_and(|f| f[0].hypot(f[1]).atan().to_degrees() < most)
        };
        if natural(&course) && (0..=20).all(|k| gentle(f64::from(k) * 2.0)) {
            out.push(course);
        }
    }
    out
}

/// Lines of 20 m straight up slopes, each with its steepest 6 m in degrees.
pub fn climbs(ground: &Ground, count: usize) -> Vec<(f64, Course)> {
    let mut dice = dice(11);
    let mut out = Vec::new();
    for _ in 0..200_000 {
        if out.len() == count {
            break;
        }
        let (x, z) = (-68.0 + 240.0 * dice(), 70.0 + 240.0 * dice());
        let Some(fall) = leaning(ground, x, z, 4) else { continue };
        let long = fall[0].hypot(fall[1]);
        if !(12.0..48.0).contains(&long.atan().to_degrees()) {
            continue;
        }
        let way = fall.map(|f| f / long);
        let course = Course::new(
            &format!("climb {}", out.len()),
            &[[x - 9.0 * way[0], z - 9.0 * way[1]], [x + 11.0 * way[0], z + 11.0 * way[1]]],
        );
        let height = |s: f64| {
            let p = course.at(s);
            ground.under(p[0], p[1], 500.0).map(|h| h.0)
        };
        let steepest = (0..=26)
            .filter_map(|k| Some((height(6.0 + f64::from(k) * 0.5)? - height(f64::from(k) * 0.5)?) / 6.0))
            .fold(f64::MIN, f64::max);
        if natural(&course) && steepest > 0.0 && steepest < 1.6 {
            out.push((steepest.atan().to_degrees(), course));
        }
    }
    out
}

/// The body and the wheels at the end of a tick, for a picture of them.
#[derive(Clone, Copy, Serialize)]
pub struct Frame {
    pub at: [f64; 3],
    pub rotation: [f64; 4],
    pub strut: [f64; 4],
    pub steer: [f64; 4],
    pub turned: [f64; 4],
    pub on: [bool; 4],
    pub speed: f64,
    pub bump: f64,
    pub hull: bool,
    pub throttle: f64,
    /// The speed of the tread and what the wheel bears.
    pub spin: [f64; 4],
    pub load: [f64; 4],
}

#[derive(Clone, Default, Serialize)]
pub struct Report {
    pub ground: String,
    pub course: String,
    pub asked: f64,
    pub steps: u32,
    pub end: String,
    /// How far along the line it came, of what length, and where it stood then.
    pub came: f64,
    pub length: f64,
    pub last: [f64; 3],
    pub seconds: f64,
    pub speed: f64,
    /// The share of the time with exactly one wheel, and with two or more, off the ground.
    pub one_off: f64,
    pub two_off: f64,
    pub four_off: f64,
    /// The seat's acceleration up and down in g: the mean over each tick, of which the RMS and the 99th percentile.
    pub rms: f64,
    pub p99: f64,
    /// The largest pitch and roll in degrees.
    pub pitch: f64,
    pub roll: f64,
    /// How often the body met the ground, and the most speed it lost to it in one tick, in m/s; the same of the rims.
    pub strikes: u32,
    pub struck: f64,
    pub rims: u32,
    pub rimmed: f64,
    /// How far from the line it went at most.
    pub off: f64,
    /// Sweeps of a wheel that found less than the ray under its hub, by how much at most, those that began inside
    /// the ground and those that failed.
    pub capped: u32,
    pub capped_by: f64,
    pub inside: u32,
    pub failed: u32,
    pub sweeps: u32,
    /// Whether a tyre met the lone block: it was over or beside it, and hung lower than its top.
    pub met: bool,
    /// A hash of the bits of every tick's body.
    pub bits: u64,
    #[serde(skip)]
    pub frames: Vec<Frame>,
}
