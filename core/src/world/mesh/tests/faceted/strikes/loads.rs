//! What the settings that hold cost a tick: the real map's chunks as Rapier's meshes, cars on four rays and crates.
//! No code of ours runs inside the engine, and nothing here is judged on the build host: the figures are read on the
//! reference machine.
//!
//! `cargo test --release -p mork-core --lib strikes::loads -- --ignored --nocapture` runs every case with the chosen
//! settings in f32 and f64. `STRIKES_CASE=road,village` picks cases (`rest`, `road`, `village`, `pile-up`,
//! `wake-all`). `STRIKES_WAY` names the settings over hollow edges parted and static contacts at 240 Hz: the chosen are
//! `no-reuse,forced-sweep` (the default), then `no-reuse`, `forced-sweep` and `no-reuse,forced-sweep,2-steps`.
//! `STRIKES_PRECISION=f32` or `f64` runs one.

use mork_test_support::{thread_allocated_bytes, thread_live_bytes};
use std::fmt::Write as _;

use super::geom::{V, add, mul, sub};
use super::judge::{Held, Judge};
use super::*;

const CARS: usize = 8;
const MOVING: usize = 16;
const RESTING: usize = 64;
const BODIES: usize = CARS + MOVING + RESTING;
const FIRST_RESTING: usize = CARS + MOVING;
const WARM: usize = 300;
/// A patch's chunks each way, and its side in metres.
const CHUNKS: i32 = 5;
const SIDE: f64 = 40.0;
/// A car's middle over the ground it stands on.
const CAR_UP: f64 = 0.92;
const CRATE_UP: f64 = 0.27;

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Car,
    Crate,
}

#[derive(Clone, Copy)]
pub(super) struct Body {
    pub(super) at: V,
    /// Where its own x, y and z point.
    pub(super) axes: [V; 3],
    pub(super) turn: Quat,
    pub(super) velocity: V,
    pub(super) sleeping: bool,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Contacts {
    /// Pairs of colliders that touch.
    pub(super) pairs: u32,
    /// Whether two bodies touch of which one is awake.
    pub(super) moving: bool,
    /// The cars that touch something, and those that touch a crate, a bit each.
    pub(super) cars: u8,
    pub(super) cars_on_crates: u8,
}

/// One world of the engine with many bodies: first the cars, then the crates.
pub(super) trait Many {
    fn ground(&mut self, mesh: &Triangles);
    /// Makes the ground known to the rays before the first step.
    fn seal(&mut self);
    /// The highest ground at a place.
    fn height(&self, x: f64, z: f64) -> Option<f64>;
    fn add(&mut self, kind: Kind, at: V);
    fn put(&mut self, id: usize, at: V, yaw: f64, velocity: V);
    /// Drives a car at a speed, or parks it.
    fn drive(&mut self, car: usize, speed: Option<f64>);
    fn wheels(&mut self);
    fn step(&mut self);
    fn body(&self, id: usize) -> Body;
    fn contacts(&mut self) -> Contacts;
    /// Bytes asked of any allocator the engine uses, on this thread, ever.
    fn asked(&self) -> u64 {
        thread_allocated_bytes()
    }
    /// Bytes held now.
    fn live(&self) -> i64 {
        thread_live_bytes()
    }
    /// What the engine's own allocator holds, where it has one.
    fn own_memory(&self) -> Option<String> {
        None
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Case {
    Rest,
    Road,
    Village,
    PileUp,
    WakeAll,
}

impl Case {
    const ALL: [Self; 5] = [Self::Rest, Self::Road, Self::Village, Self::PileUp, Self::WakeAll];

    fn name(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Road => "road",
            Self::Village => "village",
            Self::PileUp => "pile-up",
            Self::WakeAll => "wake-all",
        }
    }

    fn limits(self) -> &'static str {
        match self {
            Self::Rest => "p99 <= 0.05 ms",
            Self::Road | Self::Village => "median <= 0.8, p99 <= 1.5, longest <= 3 ms",
            Self::PileUp => "over touching ticks p99 <= 2.0, longest <= 3 ms",
            Self::WakeAll => "longest <= 3 ms, road's limits 5 s after the hit",
        }
    }

    /// Ticks of one round, and how many rounds: the others run once.
    fn length(self) -> (usize, usize) {
        match self {
            Self::Rest | Self::Road | Self::Village => (3000, 1),
            Self::PileUp => (300, 20),
            // 8 s for the heap to come to rest, then 12 s with the car.
            Self::WakeAll => (600, 10),
        }
    }
}

/// The tick of a wake-all round at which the car starts.
const START: usize = 240;

/// Real map chunks, 5 by 5 columns of them.
struct Patch {
    meshes: Vec<Triangles>,
    ground: Held,
    /// Where the corner of least x and z lies in the world. The meshes and all that runs on them are told from it:
    /// far from the origin f32 rounds the parted corners together, and the strikes judged these settings near it.
    corner: V,
}

/// Of the bounds of `figures`, the 5 by 5 columns of chunks of calm ground nearest the middle, or, for a village,
/// those with the most quads that are no facet.
fn patch(village: bool) -> Patch {
    let bounds = if village { [[-54, -41], [-1, 2], [30, 43]] } else { [[-62, -47], [-1, 2], [12, 31]] };
    let shared = base_shared();
    let table = base_blocks();
    let mut wg = shared.worldgen();
    wg.faceted = 1;
    let squares = TestSquares::new(shared.map().expect("base shared holds map").clone(), NEW_GROUND_SEED);
    let real = RealPatch::generate(&wg, &table, &squares, bounds);
    let [meshes] = real.meshes([0], |built, v, held| real.told(built, v, held));
    let mut columns: BTreeMap<(i32, i32), (usize, usize)> = BTreeMap::new();
    for (at, quads) in &meshes {
        let column = columns.entry((at.x, at.z)).or_default();
        column.0 += quads.len();
        column.1 += quads.iter().filter(|q| !q.is_facet()).count();
    }
    let [xs, _, zs] = bounds;
    let corners = (xs[0]..=xs[1] - CHUNKS + 1).flat_map(|x| (zs[0]..=zs[1] - CHUNKS + 1).map(move |z| (x, z)));
    let told = corners.filter_map(|(x, z)| {
        let mut built = 0;
        for dx in 0..CHUNKS {
            for dz in 0..CHUNKS {
                let column = columns.get(&(x + dx, z + dz)).filter(|c| c.0 > 0)?;
                built += column.1;
            }
        }
        Some((x, z, built))
    });
    let off = |x: i32, z: i32| (2 * x + CHUNKS - xs[0] - xs[1]).pow(2) + (2 * z + CHUNKS - zs[0] - zs[1]).pow(2);
    let (x, z, built) = if village {
        told.max_by_key(|&(x, z, built)| (built, -off(x, z))).expect("a village")
    } else {
        told.filter(|t| t.2 == 0).min_by_key(|&(x, z, _)| off(x, z)).expect("calm ground")
    };
    let corner = [f64::from(x) * 8.0, 0.0, f64::from(z) * 8.0];
    let inside = |at: &ChunkPos| (x..x + CHUNKS).contains(&at.x) && (z..z + CHUNKS).contains(&at.z);
    let meshes: Vec<Triangles> = meshes
        .iter()
        .filter(|(at, quads)| inside(at) && !quads.is_empty())
        .map(|(at, quads)| Triangles::of(world_triangles(*at, quads).into_iter()))
        .filter(|mesh| !mesh.indices.is_empty())
        .map(|mut mesh| {
            mesh.points.iter_mut().for_each(|p| *p = sub(*p, corner));
            mesh
        })
        .collect();
    let ground = Held(real.chunks.iter().map(|(&at, (_, ground))| (at, ground.clone())).collect());
    let triangles: usize = meshes.iter().map(|m| m.indices.len()).sum();
    println!(
        "{} patch: chunks {x}..{} by {z}..{}, {} meshes, {triangles} triangles, {built} quads of buildings",
        if village { "village" } else { "calm" },
        x + CHUNKS,
        z + CHUNKS,
        meshes.len()
    );
    Patch { meshes, ground, corner }
}

/// The ground's heights every half metre over a patch.
struct Heights {
    low: [f64; 2],
    of: Vec<f64>,
}

const GRID: f64 = 0.5;
const POINTS: usize = 80;

impl Heights {
    fn new(world: &dyn Many, low: [f64; 2]) -> Self {
        let mut missed = 0;
        let of = (0..POINTS * POINTS)
            .map(|i| {
                let x = low[0] + ((i % POINTS) as f64 + 0.5) * GRID;
                let z = low[1] + ((i / POINTS) as f64 + 0.5) * GRID;
                world.height(x, z).unwrap_or_else(|| {
                    // A ray can slip through the hairline between parted corners.
                    missed += 1;
                    world.height(x + 0.001, z + 0.0007).unwrap_or(f64::NAN)
                })
            })
            .collect();
        println!("  rays straight down that found no ground, of {}: {missed}", POINTS * POINTS);
        Self { low, of }
    }

    fn at(&self, x: f64, z: f64) -> Option<f64> {
        let cell = |v: f64, low: f64| {
            let k = ((v - low) / GRID).floor();
            (k >= 0.0 && k < POINTS as f64).then_some(k as usize)
        };
        let (i, k) = (cell(x, self.low[0])?, cell(z, self.low[1])?);
        Some(self.of[k * POINTS + i]).filter(|h| !h.is_nan())
    }

    /// Which way is down over the whole patch, of length one, from the slopes' mean.
    fn downhill(&self) -> V {
        let mut slope = [0.0, 0.0];
        for (i, &h) in self.of.iter().enumerate() {
            let p = [(i % POINTS) as f64, (i / POINTS) as f64].map(|k| k - (POINTS as f64 - 1.0) / 2.0);
            if !h.is_nan() {
                slope = [slope[0] + p[0] * h, slope[1] + p[1] * h];
            }
        }
        let length = slope[0].hypot(slope[1]);
        if length < 1e-9 { [0.0, 0.0, 1.0] } else { [-slope[0] / length, 0.0, -slope[1] / length] }
    }

    /// Whether a place is at the level of streets and yards, not on a roof or a wall: little over the lowest ground
    /// 8 m round it.
    fn street(&self, x: f64, z: f64) -> bool {
        let Some(h) = self.at(x, z) else { return false };
        let mut least = h;
        for i in -8..=8 {
            for k in -8..=8 {
                least = least.min(self.at(x + f64::from(i), z + f64::from(k)).unwrap_or(h));
            }
        }
        h - least < 2.0
    }

    /// Whether a box `along` by `across` with its long side along `way` lies free there: the ground under it nowhere
    /// steps off its middle's.
    fn free(&self, x: f64, z: f64, way: [f64; 2], along: f64, across: f64) -> bool {
        let Some(h) = self.at(x, z) else { return false };
        let steps = |m: f64| (m / GRID).ceil() as i32;
        (-steps(along / 2.0)..=steps(along / 2.0)).all(|i| {
            (-steps(across / 2.0)..=steps(across / 2.0)).all(|k| {
                let (a, b) = (f64::from(i) * GRID, f64::from(k) * GRID);
                let at = self.at(x + way[0] * a - way[1] * b, z + way[1] * a + way[0] * b);
                at.is_some_and(|at| (at - h).abs() < 0.15 + 0.2 * a.hypot(b))
            })
        })
    }
}

/// Where a body starts: its middle, and for a car the way it heads.
#[derive(Clone, Copy)]
struct Home {
    at: V,
    way: [f64; 2],
}

impl Home {
    fn yaw(self) -> f64 {
        (-self.way[1]).atan2(self.way[0])
    }
}

/// Where a case's bodies start.
struct Places {
    cars: Vec<Home>,
    /// The sixteen that move, and where the case throws them, which way.
    moving: Vec<Home>,
    throw: V,
    resting: Vec<V>,
}

impl Places {
    fn all(&self) -> usize {
        self.cars.len() + self.moving.len() + self.resting.len()
    }
}

fn on(heights: &Heights, x: f64, z: f64, up: f64) -> V {
    [x, heights.at(x, z).expect("ground there") + up, z]
}

/// Calm ground: eight lanes 5 m apart along x, the crates at rest in the strips between them.
fn lanes(heights: &Heights) -> Places {
    let [lx, lz] = heights.low;
    let cars = (0..CARS)
        .map(|i| {
            let (x, z) = (lx + 3.0, lz + 2.5 + 5.0 * i as f64);
            Home { at: on(heights, x, z, CAR_UP + 0.1), way: [1.0, 0.0] }
        })
        .collect();
    let resting = (0..RESTING)
        .map(|i| {
            let (row, along) = (i % 9, i / 9);
            let z = (lz + 5.0 * row as f64).clamp(lz + 0.7, lz + SIDE - 0.7);
            on(heights, lx + 3.0 + 4.5 * along as f64 + 0.3 * row as f64, z, CRATE_UP)
        })
        .collect();
    let throw = heights.downhill();
    let middle = [lx + SIDE / 2.0, lz + SIDE / 2.0];
    let moving = (0..MOVING)
        .map(|i| {
            // In a line across the way down, up the slope from the middle.
            let off = (i as f64 - 7.5) * 1.5;
            let x = middle[0] - throw[0] * 9.0 - throw[2] * off;
            let z = middle[1] - throw[2] * 9.0 + throw[0] * off;
            let (x, z) = (x.clamp(lx + 1.0, lx + SIDE - 1.0), z.clamp(lz + 1.0, lz + SIDE - 1.0));
            Home { at: on(heights, x, z, 2.0), way: [throw[0], throw[2]] }
        })
        .collect();
    Places { cars, moving, throw, resting }
}

/// A village: the eight longest free runs found along x and z for the cars, the crates at street level off them.
fn streets(heights: &Heights) -> Places {
    let [lx, lz] = heights.low;
    let street: Vec<(f64, f64)> = (0..78)
        .flat_map(|i| (0..78).map(move |k| (lx + 0.75 + 0.5 * f64::from(i), lz + 0.75 + 0.5 * f64::from(k))))
        .filter(|&(x, z)| heights.street(x, z))
        .collect();
    let mut runs: Vec<(u32, Home)> = Vec::new();
    for &(x, z) in &street {
        for way in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
            let inside =
                |x: f64, z: f64| (2.5..SIDE - 2.5).contains(&(x - lx)) && (2.5..SIDE - 2.5).contains(&(z - lz));
            let free = |d: f64| {
                let (x, z) = (x + way[0] * d, z + way[1] * d);
                inside(x, z) && heights.free(x, z, way, 4.8, 2.2)
            };
            let run = (0..50).take_while(|&n| free(f64::from(n) * GRID)).count() as u32;
            if run > 0 {
                runs.push((run, Home { at: on(heights, x, z, CAR_UP + 0.1), way }));
            }
        }
    }
    runs.sort_by_key(|r| std::cmp::Reverse(r.0));
    let mut cars: Vec<(u32, Home)> = Vec::new();
    for (run, home) in runs {
        let apart = |other: &(u32, Home)| (home.at[0] - other.1.at[0]).hypot(home.at[2] - other.1.at[2]) > 6.0;
        if cars.len() < CARS && cars.iter().all(apart) {
            cars.push((run, home));
        }
    }
    assert_eq!(cars.len(), CARS, "room for the cars");
    let told: Vec<f64> = cars.iter().map(|c| f64::from(c.0) * GRID).collect();
    println!("village: the cars' free runs, m: {told:?}");
    // The metres from a place to the nearest car's run.
    let off = |x: f64, z: f64| {
        cars.iter()
            .map(|(run, home)| {
                let d = [x - home.at[0], z - home.at[2]];
                let along = (d[0] * home.way[0] + d[1] * home.way[1]).clamp(0.0, f64::from(*run) * GRID);
                (d[0] - home.way[0] * along).hypot(d[1] - home.way[1] * along)
            })
            .fold(f64::MAX, f64::min)
    };
    let mut spots: Vec<[f64; 2]> = Vec::new();
    for clear in [2.6, 1.6] {
        for &(x, z) in &street {
            let apart = spots.iter().all(|s| (x - s[0]).hypot(z - s[1]) > 1.2);
            if spots.len() < RESTING + MOVING && apart && off(x, z) > clear && heights.free(x, z, [1.0, 0.0], 0.8, 0.8)
            {
                spots.push([x, z]);
            }
        }
    }
    assert_eq!(spots.len(), RESTING + MOVING, "room for the crates");
    let throw = heights.downhill();
    // The sixteen furthest up the slope are thrown.
    spots.sort_by(|a, b| (a[0] * throw[0] + a[1] * throw[2]).total_cmp(&(b[0] * throw[0] + b[1] * throw[2])));
    let moving =
        spots[..MOVING].iter().map(|&[x, z]| Home { at: on(heights, x, z, 2.0), way: [throw[0], throw[2]] }).collect();
    let resting = spots[MOVING..].iter().map(|&[x, z]| on(heights, x, z, CRATE_UP)).collect();
    Places { cars: cars.into_iter().map(|c| c.1).collect(), moving, throw, resting }
}

/// The pile-up: the cars on a circle of 15 m heading for its middle, the sixteen round the middle, the rest along the
/// patch's edges.
fn circle(heights: &Heights) -> Places {
    let [lx, lz] = heights.low;
    let middle = [lx + SIDE / 2.0, lz + SIDE / 2.0];
    let round = |k: f64| {
        let (sin, cos) = (std::f64::consts::TAU * k).sin_cos();
        [cos, sin]
    };
    let cars = (0..CARS)
        .map(|i| {
            let out = round(i as f64 / CARS as f64);
            let at = on(heights, middle[0] + out[0] * 15.0, middle[1] + out[1] * 15.0, CAR_UP + 0.1);
            Home { at, way: [-out[0], -out[1]] }
        })
        .collect();
    let moving = (0..MOVING)
        .map(|i| {
            let out = round((i as f64 + 0.5) / MOVING as f64);
            let far = if i % 2 == 0 { 1.5 } else { 3.0 };
            Home { at: on(heights, middle[0] + out[0] * far, middle[1] + out[1] * far, CRATE_UP), way: out }
        })
        .collect();
    let resting = (0..RESTING)
        .map(|i| {
            let (side, k) = (i / 16, 2.0 + 2.3 * (i % 16) as f64);
            let [x, z] = [[k, 0.7], [SIDE - 0.7, k], [SIDE - k, SIDE - 0.7], [0.7, SIDE - k]][side];
            on(heights, lx + x, lz + z, CRATE_UP)
        })
        .collect();
    Places { cars, moving, throw: [0.0; 3], resting }
}

/// Wake-all: a heap of the 64, four a side, in the middle; one car 14 m off it, the others and the sixteen at the
/// sides.
fn heap(heights: &Heights) -> Places {
    let [lx, lz] = heights.low;
    let middle = [lx + SIDE / 2.0, lz + SIDE / 2.0];
    let base = (0..16)
        .map(|i| {
            let (x, z) = ((i % 4) as f64 - 1.5, (i / 4) as f64 - 1.5);
            heights.at(middle[0] + x * 0.51, middle[1] + z * 0.51).expect("ground there")
        })
        .fold(f64::MIN, f64::max);
    let resting = (0..RESTING)
        .map(|i| {
            let (x, z, y) = ((i % 4) as f64 - 1.5, (i / 4 % 4) as f64 - 1.5, (i / 16) as f64);
            [middle[0] + x * 0.51, base + 0.26 + y * 0.505, middle[1] + z * 0.51]
        })
        .collect();
    let cars = (0..CARS)
        .map(|i| {
            let (x, z) = if i == 0 {
                (middle[0] - 14.0, middle[1])
            } else {
                let k = (i - 1) as f64;
                (lx + 5.0 + 7.5 * (k % 4.0), if i <= 4 { lz + 4.0 } else { lz + SIDE - 4.0 })
            };
            Home { at: on(heights, x, z, CAR_UP), way: [1.0, 0.0] }
        })
        .collect();
    let moving = (0..MOVING)
        .map(|i| {
            let x = lx + 3.0 + 4.5 * (i % 8) as f64;
            let z = if i < 8 { lz + 9.0 } else { lz + SIDE - 9.0 };
            Home { at: on(heights, x, z, CRATE_UP), way: [1.0, 0.0] }
        })
        .collect();
    Places { cars, moving, throw: [0.0; 3], resting }
}

#[derive(Clone, Copy, Default)]
struct Tick {
    ms: f64,
    wheels: u64,
    step: u64,
    pairs: u32,
    awake: u32,
    moving: bool,
    /// Whether a body was put somewhere by hand before it.
    put: bool,
    cost: costs::Cost,
}

/// What happened, beside what a tick cost.
#[derive(Default)]
struct Lived {
    distance: [f64; CARS],
    touched: [u32; CARS],
    hit_crates: [u32; CARS],
    cars_put_back: u32,
    crates_put_back: u32,
    /// Body ticks with the middle of a body in the solid or under all ground: fallen through.
    fallen: u32,
    first_fallen: Option<(usize, usize, V)>,
    /// Body ticks with a corner more than 5 cm in the solid.
    sunk: u32,
    first_sunk: Option<(usize, usize, V)>,
    /// Those with a corner more than 15 cm in it.
    deep: u32,
    first_deep: Option<(usize, usize, V)>,
    /// The most ticks on end that one body had a corner 5 cm in, when it ended and which.
    longest_sunk: (u32, usize, usize, V),
    fastest: (f64, usize, usize, V),
    highest: (f64, usize, usize, V),
    peak_bytes: i64,
    /// Every bit of every body's way, folded together: two runs alike have the same.
    bits: u64,
}

struct Run<'a> {
    world: Box<dyn Many>,
    case: Case,
    places: Places,
    patch: &'a Patch,
    heights: Heights,
    judge: Judge<'a>,
    steps: u32,
    lived: Lived,
    /// For how many ticks each car has stood.
    stood: [u32; CARS],
    /// For how many ticks on end each body has had a corner in the solid, and for how many it was awake.
    sunk_for: [u32; BODIES],
    awake_for: [u32; BODIES],
    /// Where each body was when the measured ticks began.
    began_at: [V; BODIES],
    /// Whether the car of wake-all has gone through the heap and brakes.
    braked: bool,
    base_bytes: i64,
    kernel: costs::Kernel,
}

impl Run<'_> {
    fn speed(&self) -> f64 {
        // `STRIKES_SPEED`, in m/s, drives `road` faster than the plan has it: it judges nothing, it tells what speed costs.
        let faster = || std::env::var("STRIKES_SPEED").ok().map(|s| s.parse().expect("m/s"));
        match self.case {
            Case::Village => 8.0,
            Case::Road => faster().unwrap_or(15.0),
            _ => 15.0,
        }
    }

    /// Puts a car at its start, going if it drives.
    fn car(&mut self, i: usize, drives: bool, lift: f64) {
        let home = self.places.cars[i];
        let speed = drives.then(|| self.speed());
        let velocity = mul([home.way[0], 0.0, home.way[1]], speed.unwrap_or(0.0));
        self.world.put(i, add(home.at, [0.0, lift, 0.0]), home.yaw(), velocity);
        self.world.drive(i, speed);
        self.stood[i] = 0;
    }

    fn throw(&mut self, i: usize) {
        let home = self.places.moving[i];
        let velocity = add(mul(self.places.throw, 8.0), [0.0, 3.0, 0.0]);
        self.world.put(CARS + i, home.at, 0.0, velocity);
    }

    /// Every body to its start.
    fn reset(&mut self, drives: bool) {
        self.braked = false;
        for i in 0..CARS {
            self.car(i, drives, 0.0);
        }
        for i in 0..MOVING {
            self.world.put(CARS + i, self.places.moving[i].at, 0.0, [0.0; 3]);
        }
        for i in 0..RESTING {
            // One that still lies asleep where it was laid is left so: woken by hand it would cost what no crash does.
            let (id, home) = (FIRST_RESTING + i, self.places.resting[i]);
            let body = self.world.body(id);
            let off = sub(body.at, home);
            if self.case == Case::PileUp && body.sleeping && super::geom::dot(off, off) < 0.01 {
                continue;
            }
            self.world.put(id, home, 0.0, [0.0; 3]);
        }
    }

    /// What the case does before the step of tick `t`; whether it moved a body by hand.
    fn script(&mut self, t: usize) -> bool {
        match self.case {
            Case::Rest => false,
            Case::Road | Case::Village => {
                if !t.is_multiple_of(90) {
                    return false;
                }
                for i in 0..MOVING {
                    self.throw(i);
                }
                true
            }
            Case::PileUp => {
                if !t.is_multiple_of(self.case.length().0) {
                    return false;
                }
                self.reset(true);
                true
            }
            Case::WakeAll => match t % self.case.length().0 {
                0 => {
                    self.reset(false);
                    true
                }
                START => {
                    self.car(0, true, 0.0);
                    true
                }
                _ => false,
            },
        }
    }

    fn drives(&self, i: usize, t: usize) -> bool {
        match self.case {
            Case::Rest => false,
            Case::Road | Case::Village | Case::PileUp => true,
            Case::WakeAll => i == 0 && !self.braked && t % self.case.length().0 >= START,
        }
    }

    /// Puts back what has left its course or the patch; whether any.
    fn put_back(&mut self, t: usize) -> bool {
        let mut any = false;
        let low = self.heights.low;
        // The car of wake-all brakes past the heap: put back, it would strike again within the 5 s it is judged by.
        if self.case == Case::WakeAll && self.drives(0, t) && self.world.body(0).at[0] > low[0] + SIDE / 2.0 + 2.0 {
            self.world.drive(0, None);
            self.braked = true;
        }
        let out = |at: V, margin: f64| {
            [(at[0], low[0]), (at[2], low[1])].iter().any(|&(v, low)| v < low + margin || v > low + SIDE - margin)
        };
        for i in 0..CARS {
            let body = self.world.body(i);
            let drives = self.drives(i, t);
            let speed = body.velocity[0].hypot(body.velocity[2]);
            self.stood[i] = if drives && speed < 1.0 { self.stood[i] + 1 } else { 0 };
            // In a pile-up and in the heap a car that stands is where it was sent.
            let stuck = matches!(self.case, Case::Road | Case::Village) && self.stood[i] >= 30;
            let over = drives && body.axes[1][1] < 0.3;
            // The car's middle keeps its half length from the edge, or its rays and its nose leave the ground.
            if stuck || over || out(body.at, 2.3) {
                let home = self.places.cars[i].at;
                let taken = (0..CARS).any(|k| {
                    k != i && {
                        let d = sub(self.world.body(k).at, home);
                        d[0].hypot(d[2]) < 5.0
                    }
                });
                self.car(i, drives, if taken { 2.0 } else { 0.0 });
                self.lived.cars_put_back += 1;
                any = true;
            }
        }
        for id in CARS..BODIES {
            if out(self.world.body(id).at, 0.3) {
                if id < FIRST_RESTING {
                    let home = self.places.moving[id - CARS].at;
                    self.world.put(id, home, 0.0, [0.0; 3]);
                } else {
                    self.world.put(id, self.places.resting[id - FIRST_RESTING], 0.0, [0.0; 3]);
                }
                self.lived.crates_put_back += 1;
                any = true;
            }
        }
        any
    }

    /// A tick: only the wheels and the engine's steps are timed and counted.
    fn tick(&mut self) -> Tick {
        let mut told = Tick::default();
        told.cost = self.kernel.time(|| {
            for _ in 0..self.steps {
                let before = self.world.asked();
                self.world.wheels();
                let between = self.world.asked();
                self.world.step();
                told.wheels += between - before;
                told.step += self.world.asked() - between;
                self.lived.peak_bytes = self.lived.peak_bytes.max(self.world.live() - self.base_bytes);
            }
        });
        told.ms = told.cost.ms;
        told
    }

    /// What the bodies did in tick `t`.
    fn watch(&mut self, t: usize, told: &mut Tick, before: &[V; CARS]) {
        let contacts = self.world.contacts();
        told.pairs = contacts.pairs;
        told.moving = contacts.moving;
        for (i, was) in before.iter().enumerate() {
            let body = self.world.body(i);
            let d = sub(body.at, *was);
            self.lived.distance[i] += d[0].hypot(d[2]);
            self.lived.touched[i] += u32::from(contacts.cars >> i & 1);
            self.lived.hit_crates[i] += u32::from(contacts.cars_on_crates >> i & 1);
        }
        for id in 0..BODIES {
            let body = self.world.body(id);
            for value in body.at.into_iter().chain(body.turn).chain(body.velocity) {
                // FNV-1a over the bits.
                self.lived.bits = (self.lived.bits ^ value.to_bits()).wrapping_mul(0x0100_0000_01b3);
            }
            told.awake += u32::from(!body.sleeping);
            if body.sleeping {
                continue;
            }
            self.awake_for[id] += 1;
            let at = body.at;
            let speed = super::geom::dot(body.velocity, body.velocity).sqrt();
            if speed > self.lived.fastest.0 {
                self.lived.fastest = (speed, t, id, at);
            }
            let above = self.heights.at(at[0], at[2]).map_or(0.0, |h| at[1] - h);
            if above > self.lived.highest.0 {
                self.lived.highest = (above, t, id, at);
            }
            // The judge holds chunks from -16 to 32 m up.
            if at[1] < -14.0 || (at[1] < 30.0 && self.judge.solid(add(at, self.patch.corner))) {
                self.lived.fallen += 1;
                self.lived.first_fallen.get_or_insert((t, id, at));
            }
            if at[1] < -14.0 || at[1] > 28.0 {
                continue;
            }
            let half = if id < CARS { [2.2, 0.6, 0.9] } else { [0.25; 3] };
            // `STRIKES_TRACE` names a body and `STRIKES_TICKS` ticks as `from..to`: what it lies in, told tick by tick.
            // With either set, every body tick over 15 cm is told too. Neither touches the run.
            let traced = std::env::var("STRIKES_TRACE").ok().map(|s| s.parse::<usize>().expect("a body"));
            if traced.is_some() {
                let (judge, corner_at) = (&mut self.judge, self.patch.corner);
                let corner = |n: usize, by: f64| {
                    (0..3).fold(at, |p, k| {
                        let sign = if n >> k & 1 == 1 { 1.0 } else { -1.0 };
                        add(p, mul(body.axes[k], sign * (half[k] - by)))
                    })
                };
                let mut corner_in = |by: f64| (0..8).any(|n| judge.solid(add(corner(n, by), corner_at)));
                // How far the body must be drawn in for its corners to be clear.
                let (mut low, mut high) = (0.0, if corner_in(0.0) { half[1] } else { 0.0 });
                if high > 0.0 {
                    for _ in 0..12 {
                        let mid = f64::midpoint(low, high);
                        if corner_in(mid) { low = mid } else { high = mid }
                    }
                }
                if corner_in(0.15) {
                    println!("deep | tick {t} | body {id} | {:.1} cm", high * 100.0);
                }
                let span = std::env::var("STRIKES_TICKS").expect("ticks");
                let (from, to) = span.split_once("..").expect("from..to");
                let span = from.parse::<usize>().expect("a tick")..to.parse::<usize>().expect("a tick");
                if traced == Some(id) && span.contains(&t) {
                    let mut inside = String::new();
                    for n in 0..8 {
                        let p = corner(n, 0.0);
                        if self.judge.solid(add(p, self.patch.corner)) {
                            let _ = write!(inside, " c{n} ({:.2}, {:.2}, {:.2})", p[0], p[1], p[2]);
                        }
                    }
                    println!(
                        "at | tick {t} | ({:.3}, {:.3}, {:.3}) v {speed:.3} | deep {:.1} cm | up of its axes ({:.2}, {:.2}, {:.2}) | corners in:{inside}",
                        at[0],
                        at[1],
                        at[2],
                        high * 100.0,
                        body.axes[0][1],
                        body.axes[1][1],
                        body.axes[2][1]
                    );
                    // The bodies about it, by the distance of their middles.
                    let near: Vec<String> = (0..BODIES)
                        .filter(|&other| other != id)
                        .filter_map(|other| {
                            let o = self.world.body(other);
                            let d = sub(o.at, at);
                            let far = super::geom::dot(d, d).sqrt();
                            let reach = if other < CARS { 2.6 } else { 0.9 };
                            let v = super::geom::dot(o.velocity, o.velocity).sqrt();
                            let nose = o.axes[0];
                            let ahead = if other < CARS {
                                format!(", nose toward ({:.2}, {:.2}, {:.2})", nose[0], nose[1], nose[2])
                            } else {
                                String::new()
                            };
                            (far < reach).then(|| {
                                format!("{other} at ({:.2}, {:.2}, {:.2}) from it, v {v:.2}{ahead}", d[0], d[1], d[2])
                            })
                        })
                        .collect();
                    println!("near | tick {t} | {}", near.join("; "));
                }
            }
            // Whether a corner, drawn in by `by` along each side, is in the solid.
            let (judge, corner_at) = (&mut self.judge, self.patch.corner);
            let mut corner_in = |by: f64| {
                (0..8).any(|corner| {
                    let p = (0..3).fold(at, |p, k| {
                        let sign = if corner >> k & 1 == 1 { 1.0 } else { -1.0 };
                        add(p, mul(body.axes[k], sign * (half[k] - by)))
                    });
                    judge.solid(add(p, corner_at))
                })
            };
            if !corner_in(0.05) {
                self.sunk_for[id] = 0;
                continue;
            }
            self.lived.sunk += 1;
            self.lived.first_sunk.get_or_insert((t, id, at));
            self.sunk_for[id] += 1;
            if self.sunk_for[id] > self.lived.longest_sunk.0 {
                self.lived.longest_sunk = (self.sunk_for[id], t, id, at);
            }
            if corner_in(0.15) {
                self.lived.deep += 1;
                self.lived.first_deep.get_or_insert((t, id, at));
            }
        }
    }

    fn go(&mut self, ticks: &mut Vec<Tick>) {
        let (round, rounds) = self.case.length();
        let drives = matches!(self.case, Case::Road | Case::Village);
        for i in 0..CARS {
            self.world.drive(i, drives.then(|| self.speed()));
        }
        if drives {
            for i in 0..CARS {
                self.car(i, true, 0.0);
            }
        }
        // Warm up: the scene lives, but in the cases of rounds the first begins after it.
        for t in 0..WARM {
            if drives {
                self.script(t);
                self.put_back(t);
            }
            self.tick();
        }
        self.lived = Lived::default();
        self.began_at = std::array::from_fn(|id| self.world.body(id).at);
        for t in 0..round * rounds {
            let mut put = self.script(t);
            put |= self.put_back(t);
            let before = std::array::from_fn(|i| self.world.body(i).at);
            let mut told = self.tick();
            told.put = put;
            self.watch(t, &mut told, &before);
            ticks.push(told);
        }
    }
}

/// The median, the 99th of a hundred and the most.
fn three(mut of: Vec<f64>) -> [f64; 3] {
    of.sort_by(f64::total_cmp);
    if of.is_empty() {
        return [0.0; 3];
    }
    [of[of.len() / 2], of[(of.len() * 99) / 100], of[of.len() - 1]]
}

/// Prints what a run cost and did; what voids it.
fn print(case: Case, ticks: &[Tick], lived: &Lived) -> Vec<String> {
    let ms = three(ticks.iter().map(|t| t.ms).collect());
    let (at, longest) = ticks.iter().enumerate().max_by(|a, b| a.1.ms.total_cmp(&b.1.ms)).expect("ticks");
    println!("  limits: {}", case.limits());
    println!("  ticks {} | ms median {:.4}, p99 {:.4}, longest {:.4}", ticks.len(), ms[0], ms[1], ms[2]);
    let still = three(ticks.iter().filter(|t| !t.put).map(|t| t.ms).collect());
    println!("  longest of the ticks before which nothing was put by hand: {:.4}", still[2]);
    println!(
        "  longest at tick {at}: {} contact pairs, {} awake, a body put by hand before it: {}",
        longest.pairs, longest.awake, longest.put
    );
    let each = |of: fn(&Tick) -> f64| three(ticks.iter().map(of).collect());
    let pairs = each(|t| f64::from(t.pairs));
    let awake = each(|t| f64::from(t.awake));
    let wheels = each(|t| t.wheels as f64);
    let step = each(|t| t.step as f64);
    println!(
        "  contact pairs median {}, most {} | awake of {BODIES} median {}, most {}",
        pairs[0], pairs[2], awake[0], awake[2]
    );
    println!(
        "  bytes asked for a tick, median and most: wheels {}, {} | step {}, {} | engine's memory at its highest, between steps, {:.0} KiB",
        wheels[0],
        wheels[2],
        step[0],
        step[2],
        lived.peak_bytes as f64 / 1024.0
    );
    let touching: Vec<f64> = ticks.iter().filter(|t| t.moving).map(|t| t.ms).collect();
    let touched = touching.len();
    let touching = three(touching);
    println!(
        "  ticks in which moving things touch: {touched} | ms over them p99 {:.4}, longest {:.4}",
        touching[1], touching[2]
    );
    if case == Case::PileUp {
        // The cars need 1 s to the middle; the first ticks of a round pay for the bodies put back by hand.
        let round = case.length().0;
        let later = ticks.iter().enumerate().filter(|(t, tick)| t % round >= 15 && tick.moving);
        let later = three(later.map(|(_, tick)| tick.ms).collect());
        println!("  the same without a round's first 15 ticks: p99 {:.4}, longest {:.4}", later[1], later[2]);
    }
    let told: Vec<String> = lived.distance.iter().map(|d| format!("{d:.0}")).collect();
    println!("  cars went, m: {}", told.join(" "));
    println!("  ticks each car touched something: {:?} | a crate: {:?}", lived.touched, lived.hit_crates);
    println!("  put back by hand: cars {}, crates {}", lived.cars_put_back, lived.crates_put_back);
    println!("  fallen through (body ticks): {} {:?}", lived.fallen, lived.first_fallen);
    println!("  a corner over 5 cm in the solid (body ticks): {} {:.1?}", lived.sunk, lived.first_sunk);
    println!(
        "  over 15 cm (body ticks): {} {:.1?} | over 5 cm on end, at most (ticks, last, body, at): {:.1?}",
        lived.deep, lived.first_deep, lived.longest_sunk
    );
    let (speed, t, id, p) = lived.fastest;
    let (above, t2, id2, p2) = lived.highest;
    println!(
        "  fastest {speed:.1} m/s (tick {t}, body {id}, {p:.1?}) | highest {above:.1} m over the ground (tick {t2}, body {id2}, {p2:.1?})"
    );
    let mut void = Vec::new();
    match case {
        Case::Road => {
            let went = lived.distance.iter().filter(|&&d| d >= 20.0).count();
            if went < CARS {
                void.push(format!("only {went} cars went 20 m"));
            }
        }
        Case::PileUp => {
            if touched < 300 {
                void.push(format!("only {touched} ticks of touching"));
            }
        }
        Case::WakeAll => {
            let (round, rounds) = case.length();
            let mut after = Vec::new();
            let mut hits = Vec::new();
            for k in 0..rounds {
                let of = &ticks[k * round..(k + 1) * round];
                // The first tick from the car's start in which moving things touch.
                if let Some(hit) = (START..round).find(|&t| of[t].moving) {
                    hits.push(hit - START);
                    after.extend(of[(hit + 150).min(round)..].iter().map(|t| t.ms));
                }
            }
            let count = after.len();
            let after = three(after);
            println!("  ticks from the start to the hit: {hits:?}");
            // The heap set up by hand and coming to rest is told apart from the car's strike.
            let part = |from: usize, to: usize| {
                three((0..rounds).flat_map(|k| &ticks[k * round + from..k * round + to]).map(|t| t.ms).collect())
            };
            let (laid, struck) = (part(0, START), part(START, round));
            println!("  while the heap is laid and settles: ms p99 {:.4}, longest {:.4}", laid[1], laid[2]);
            println!("  from the car's start on: ms p99 {:.4}, longest {:.4}", struck[1], struck[2]);
            println!(
                "  from 5 s after the hit, {count} ticks: ms median {:.4}, p99 {:.4}, longest {:.4}",
                after[0], after[1], after[2]
            );
        }
        Case::Rest | Case::Village => {}
    }
    if lived.fallen > 0 {
        void.push("something fell through the ground".to_owned());
    }
    void
}

fn run(case: Case, double: bool, options: Options, patch: &Patch) -> Vec<String> {
    let mut world = if options.jolt {
        jolt_loads::new(double, options)
    } else if double {
        double::many(options)
    } else {
        single::many(options)
    };
    for mesh in &patch.meshes {
        world.ground(mesh);
    }
    world.seal();
    let heights = Heights::new(world.as_ref(), [0.0; 2]);
    let places = match case {
        Case::Road => lanes(&heights),
        Case::Village => streets(&heights),
        Case::PileUp => circle(&heights),
        Case::WakeAll => heap(&heights),
        // Everything where the road has it, the sixteen laid down.
        Case::Rest => {
            let mut places = lanes(&heights);
            for home in &mut places.moving {
                home.at = on(&heights, home.at[0], home.at[2], CRATE_UP);
            }
            places
        }
    };
    assert_eq!(places.all(), BODIES);
    let (round, rounds) = case.length();
    let mut ticks = Vec::with_capacity(round * rounds);
    let judge = Judge::new(&patch.ground);
    let base_bytes = world.live();
    for home in &places.cars {
        world.add(Kind::Car, home.at);
    }
    for at in places.moving.iter().map(|h| h.at).chain(places.resting.iter().copied()) {
        world.add(Kind::Crate, at);
    }
    let mut run = Run {
        world,
        case,
        places,
        patch,
        heights,
        judge,
        steps: options.substeps,
        lived: Lived::default(),
        stood: [0; CARS],
        braked: false,
        sunk_for: [0; BODIES],
        awake_for: [0; BODIES],
        began_at: [[0.0; 3]; BODIES],
        base_bytes,
        kernel: costs::Kernel::new(),
    };
    run.reset(false);
    run.go(&mut ticks);
    if case == Case::Rest {
        let awake: Vec<String> = (0..BODIES)
            .filter(|&id| run.awake_for[id] > 0)
            .map(|id| {
                let moved = sub(run.world.body(id).at, run.began_at[id]);
                format!("{id}: {} ticks, {:.3} m", run.awake_for[id], super::geom::dot(moved, moved).sqrt())
            })
            .collect();
        println!("  bodies that were awake, for how long, and how far they got: {awake:?}");
    }
    if let Some(own) = run.world.own_memory() {
        println!("  {own}");
    }
    println!("  the bits of every body's way, folded: {:016x}", run.lived.bits);
    costs::write(case.name(), ticks.iter().map(|t| t.cost));
    print(case, &ticks, &run.lived)
}

/// One chunk's part replaced in the village's ground, 200 times: what the edit costs beside the building of its shape.
#[test]
#[ignore = "a throwaway probe, run by name"]
fn edit_cost() {
    let options = options();
    let village = patch(true);
    let meshes = &village.meshes;
    println!("{} parts, edited in turn", meshes.len());
    for double in [false, true] {
        let precision = if double { "f64" } else { "f32" };
        let costs = jolt_loads::edit_costs(double, options, meshes, 200);
        for (what, ms) in ["shape built", "part replaced"].into_iter().zip(&costs) {
            let median = f64::midpoint(ms[99], ms[100]);
            println!("E | {precision} | {what} | ms median {median:.4}, longest {:.4}", ms[199]);
        }
    }
}

#[test]
#[ignore = "a throwaway probe, run by name"]
fn loads() {
    let ways = std::env::var("STRIKES_WAY").unwrap_or_default();
    let mut options = options();
    if !options.jolt {
        (options.parted, options.stiff) = (Some(false), Some(240.0));
    }
    if ways.is_empty() {
        (options.no_reuse, options.forced_sweep) = (true, true);
    }
    let named = std::env::var("STRIKES_CASE").unwrap_or_default();
    let cases: Vec<Case> = if named.is_empty() {
        Case::ALL.to_vec()
    } else {
        let one = |name: &str| Case::ALL.into_iter().find(|c| c.name() == name);
        named.split(',').map(|name| one(name).unwrap_or_else(|| panic!("no case named {name}"))).collect()
    };
    let precisions: &[bool] = match std::env::var("STRIKES_PRECISION").as_deref() {
        Ok("f32") => &[false],
        Ok("f64") => &[true],
        Err(_) => &[false, true],
        Ok(other) => panic!("no precision named {other}"),
    };
    let calm = cases.iter().any(|&c| c != Case::Village).then(|| patch(false));
    let village = cases.contains(&Case::Village).then(|| patch(true));
    println!("Jolt {}", jolt_probe::built());
    println!("ways: {ways}");
    let mut void = Vec::new();
    for case in cases {
        let ground = if case == Case::Village { &village } else { &calm };
        for &double in precisions {
            let precision = if double { "f64" } else { "f32" };
            println!(
                "{} | {precision} | jolt {}, no-reuse {}, forced-sweep {}, {} steps",
                case.name(),
                options.jolt,
                options.no_reuse,
                options.forced_sweep,
                options.substeps
            );
            let voided = run(case, double, options, ground.as_ref().expect("made"));
            void.extend(voided.into_iter().map(|why| format!("{} {precision}: {why}", case.name())));
        }
    }
    assert!(void.is_empty(), "void: {void:#?}");
}
