//! Rapier's own questions: borders between colliders, edits under a car, the same bits twice and after a save, what
//! a step allocates, and what it takes.

use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

use super::drive::{Driver, start};
use super::sim::{Input, Sim, TICKS, collider};
use crate::car::{CAR, GRAVITY};
use crate::course::{Course, Split, Way};
use crate::ground::Ground;

/// A hash of where every car is, to the bit.
pub fn bits(sim: &Sim) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for car in 0..sim.cars.len() {
        let v = sim.velocity(car, [0.0; 3]);
        for c in sim.at(car, [0.0; 3]).iter().chain(&sim.rotation(car)).chain(&v) {
            hash = (hash ^ c.to_bits()).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(23);
        }
    }
    hash
}

/// Goes on with a drive for some ticks and gives how the seat's speed up changed in each, in g.
fn go(sim: &mut Sim, driver: &mut Driver, s: &mut f64, course: &Course, asked: f64, ticks: u32) -> Vec<f64> {
    let mut old = sim.velocity(0, CAR.seat)[1];
    (0..ticks)
        .map(|_| {
            sim.cars[0].input = driver.input(sim, 0, course, *s, asked);
            sim.tick();
            let at = sim.at(0, [0.0; 3]);
            *s = course.nearest(*s, at[0], at[2]).0;
            let now = sim.velocity(0, CAR.seat)[1];
            let g = (now - old) * TICKS / GRAVITY;
            old = now;
            g
        })
        .collect()
}

/// The border between two colliders under the wheels and under the hull, on flat ground. The faceted lines are
/// driven by `rides` with the ground as one collider.
pub fn seams(steps: u32) {
    let flat = Arc::new(Ground::sheet(-4..4, -2..40, |_, _| 0.0));
    let way = |split| Way { steps, split, ..Way::default() };
    let lines = [
        ("across the borders", Course::new("flat", &[[4.0, 0.0], [4.0, 250.0]])),
        ("slantwise", Course::new("flat", &[[-20.0, 0.0], [24.0, 250.0]])),
        ("one side's wheels on a border", Course::new("flat", &[[CAR.half_track, 0.0], [CAR.half_track, 250.0]])),
    ];
    for (name, course) in &lines {
        for asked in [5.0, 15.0, 30.0] {
            let most = [Split::Columns, Split::One].map(|split| {
                let mut sim = start(&flat, course, asked, way(split)).expect("the sheet");
                let (mut driver, mut s) = (Driver::default(), 0.0);
                // The first second is the car's own settling to its speed.
                go(&mut sim, &mut driver, &mut s, course, asked, 60);
                go(&mut sim, &mut driver, &mut s, course, asked, 180).iter().fold(0.0f64, |m, g| m.max(g.abs()))
            });
            println!(
                "wheels {name} at {asked} m/s: the seat moves by {:.5} g at most with borders, {:.5} g without",
                most[0], most[1]
            );
        }
    }
    for (name, lean, lift) in [("its roof", 180.0f64, 0.45), ("its side", 90.0, 0.2)] {
        for asked in [5.0, 15.0] {
            for slant in [0.0, 0.2] {
                let said = [Split::Columns, Split::One].map(|split| {
                    let course = &lines[0].1;
                    let mut sim = start(&flat, course, 0.0, way(split)).expect("the sheet");
                    sim.topple(lean.to_radians(), lift, [asked * slant, 0.0, asked]);
                    let from = sim.at(0, CAR.centre);
                    let (mut up, mut hop) = (0.0f64, 0.0f64);
                    for tick in 0..240 {
                        sim.cars[0].input = Input::default();
                        sim.tick();
                        if tick > 20 {
                            up = up.max(sim.velocity(0, CAR.centre)[1]);
                            hop = hop.max(sim.told[0].struck);
                        }
                    }
                    let to = sim.at(0, CAR.centre);
                    (((to[0] - from[0]).hypot(to[2] - from[2]) * 1000.0).round() / 1000.0, up, hop)
                });
                println!(
                    "the hull on {name} at {asked} m/s, {slant} aside: slid {} m with borders, {} m without; upward {:.4} and {:.4} m/s at most, hardest tick {:.2} and {:.2} m/s",
                    said[0].0, said[1].0, said[0].1, said[1].1, said[0].2, said[1].2
                );
            }
        }
    }
}

/// The place where the car stands for the edits: on the trench's course, short of it.
pub const PARKED: [f64; 2] = [64.0, 150.0];

/// An edit under a standing car, by the ground it makes, and a rebuild of the same ground under a driven one.
pub fn edits(before: &Arc<Ground>, after: &[(&str, Arc<Ground>)], steps: u32) {
    let course = Course::new("parked", &[PARKED, [PARKED[0], PARKED[1] + 24.0]]);
    let way = Way { steps, ..Way::default() };
    let still = Input { brake: 1.0, handbrake: true, ..Input::default() };
    let mut all = vec![("the same ground built anew", Arc::clone(before))];
    all.extend(after.iter().map(|(n, g)| (*n, Arc::clone(g))));
    for (name, ground) in all {
        let mut sim = start(before, &course, 0.0, way).expect("the ground");
        sim.cars[0].input = still;
        for _ in 0..90 {
            sim.tick();
        }
        let from = sim.at(0, CAR.centre);
        let built = sim.built;
        if Arc::ptr_eq(&ground, before) {
            sim.rebuild()
        } else {
            sim.edit(ground)
        }
        let built = sim.built - built;
        let (mut fast, mut high, mut spin) = (0.0f64, f64::MIN, 0.0f64);
        for _ in 0..150 {
            sim.tick();
            fast = fast.max(sim.velocity(0, CAR.centre).iter().map(|c| c * c).sum::<f64>().sqrt());
            high = high.max(sim.at(0, CAR.centre)[1] - from[1]);
            spin = spin.max(1.0 - sim.axes(0)[1][1]);
        }
        let to = sim.at(0, CAR.centre);
        println!(
            "{name}: {built} columns built; the car moved at {fast:.4} m/s at most, rose by {high:.3} m at most, and stands {:.3} m aside and {:+.3} m up after 5 s, up {:.3}",
            (to[0] - from[0]).hypot(to[2] - from[2]),
            to[1] - from[1],
            sim.axes(0)[1][1],
        );
    }
    // Built anew at every tick of a drive.
    let run = |anew: bool| {
        let mut sim = start(before, &course, 10.0, way).expect("the ground");
        let (mut driver, mut s) = (Driver::default(), 0.0);
        let mut g = Vec::new();
        for _ in 0..60 {
            if anew {
                sim.rebuild();
            }
            g.extend(go(&mut sim, &mut driver, &mut s, &course, 10.0, 1));
        }
        (g, sim.at(0, [0.0; 3]), bits(&sim))
    };
    let (a, b) = (run(false), run(true));
    let most = a.0.iter().zip(&b.0).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    println!(
        "driven at 10 m/s with every column built anew each tick: the seat differs by {most:.6} g at most, the end by {:.2e} m, the same bits: {}",
        (0..3).map(|i| (a.1[i] - b.1[i]).powi(2)).sum::<f64>().sqrt(),
        a.2 == b.2
    );
}

/// Drives that are saved halfway and go on from the save, beside the ones that were never stopped.
pub fn saves(ground: &Arc<Ground>, lines: &[Course], asked: f64, steps: u32) {
    let way = Way { steps, ..Way::default() };
    let (mut same, mut whole, mut small, mut count) = (0, 0, 0, 0);
    let mut built = Vec::new();
    let (mut apart, mut sizes) = (Vec::new(), (Vec::new(), Vec::new()));
    for course in lines {
        let Some(mut sim) = start(ground, course, asked, way) else { continue };
        let Some(mut twin) = start(ground, course, asked, way) else { continue };
        let (mut driver, mut s) = (Driver::default(), 0.0);
        let (mut other, mut t) = (Driver::default(), 0.0);
        go(&mut sim, &mut driver, &mut s, course, asked, 45);
        go(&mut twin, &mut other, &mut t, course, asked, 45);
        let (bytes, few) = (sim.save(), sim.save_cars());
        let mut from_whole = Sim::load(&bytes, Arc::clone(ground), steps);
        let mut from_small = Sim::load_cars(&few, Arc::clone(ground), steps);
        let mut anew = Sim::load(&bytes, Arc::clone(ground), steps);
        anew.rebuild();
        let (mut a, mut b, mut c) = ((driver, s), (driver, s), (driver, s));
        go(&mut sim, &mut driver, &mut s, course, asked, 60);
        go(&mut twin, &mut other, &mut t, course, asked, 60);
        go(&mut from_whole, &mut a.0, &mut a.1, course, asked, 60);
        go(&mut from_small, &mut b.0, &mut b.1, course, asked, 60);
        go(&mut anew, &mut c.0, &mut c.1, course, asked, 60);
        count += 1;
        same += u32::from(bits(&sim) == bits(&twin));
        whole += u32::from(bits(&sim) == bits(&from_whole));
        small += u32::from(bits(&sim) == bits(&from_small));
        let p = sim.at(0, [0.0; 3]);
        let off = |q: [f64; 3]| (0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f64>().sqrt();
        apart.push(off(from_small.at(0, [0.0; 3])));
        built.push(off(anew.at(0, [0.0; 3])));
        sizes.0.push(bytes.len());
        sizes.1.push(few.len());
    }
    apart.sort_by(f64::total_cmp);
    built.sort_by(f64::total_cmp);
    println!(
        "  with the whole save's columns built anew at 1.5 s: apart by {:.1e} m in the middle, {:.1e} m at most",
        built[built.len() / 2],
        built[built.len() - 1]
    );
    sizes.0.sort_unstable();
    println!(
        "at {asked} m/s, of {count} drives of 3.5 s: the same bits from the same input {same}, from the whole save at 1.5 s {whole}, from the cars alone {small} (else apart by {:.1e} m in the middle, {:.1e} m at most); the whole {} bytes in the middle, {} at most, the cars alone {}",
        apart[apart.len() / 2],
        apart[apart.len() - 1],
        sizes.0[sizes.0.len() / 2],
        sizes.0[sizes.0.len() - 1],
        sizes.1[0],
    );
}

/// Cars that drive a gentle line each at 5 m/s, over and over: one at its end, or that is stuck, begins anew.
struct Fleet {
    sim: Sim,
    ground: Arc<Ground>,
    drives: Vec<Drive>,
    /// How many cars were at more than 1 m/s, added up over the ticks, and the ticks.
    moving: (usize, usize),
}
struct Drive {
    course: Course,
    driver: Driver,
    s: f64,
    still: u32,
}

const PACE: f64 = 5.0;

impl Fleet {
    fn new(ground: &Arc<Ground>, lines: &[Course], count: usize, steps: u32) -> Self {
        let sim = Sim::new(Arc::clone(ground), Split::Columns, steps);
        let mut out = Self { sim, ground: Arc::clone(ground), drives: Vec::new(), moving: (0, 0) };
        let along = |c: &Course| (0..=20).map(|k| c.at(f64::from(k) * 2.0)).collect::<Vec<_>>();
        let (mut kept, mut alone): (Vec<[f64; 2]>, Vec<Course>) = (Vec::new(), Vec::new());
        for line in lines {
            // No two so near that their cars could touch.
            let own = along(line);
            if own.iter().any(|p| kept.iter().any(|q| (p[0] - q[0]).hypot(p[1] - q[1]) < 5.0)) {
                continue;
            }
            kept.extend(own);
            alone.push(line.clone());
        }
        // Where the stage has too few such lines, a second car drives 20 m ahead of the first.
        for (line, s) in alone.iter().map(|l| (l, 0.0)).chain(alone.iter().map(|l| (l, 20.0))).take(count) {
            let (at, yaw) = out.begin(line, s);
            if out.drives.is_empty() {
                out.sim.origin = Sim::snapped(at);
            }
            out.sim.add(at, yaw, [0.0, 1.0, 0.0]);
            out.sim.launch(out.drives.len(), PACE);
            out.drives.push(Drive { course: line.clone(), driver: Driver::default(), s, still: 0 });
        }
        out
    }

    fn begin(&self, line: &Course, s: f64) -> ([f64; 3], f64) {
        let (a, b) = (line.at(s), line.at(s + 1.0));
        let top = [-1.0, 0.0, 1.0]
            .iter()
            .flat_map(|x| {
                [-1.0, 0.0, 1.0].map(|z| self.ground.under(a[0] + x, a[1] + z, 500.0).map_or(-500.0, |h| h.0))
            })
            .fold(-500.0, f64::max);
        ([a[0], top + 0.1, a[1]], (b[0] - a[0]).atan2(b[1] - a[1]))
    }

    fn steer(&mut self) {
        for car in 0..self.drives.len() {
            let v = self.sim.velocity(car, [0.0; 3]);
            let slow = v[0].hypot(v[2]) < 1.0;
            self.moving.0 += usize::from(!slow);
            let at = self.sim.at(car, [0.0; 3]);
            let drive = &mut self.drives[car];
            drive.still = if slow { drive.still + 1 } else { 0 };
            let (s, off) = drive.course.nearest(drive.s, at[0], at[2]);
            drive.s = s;
            let over = s > drive.course.length() - 1.0 || off > 6.0 || drive.still > 30;
            if over || self.sim.axes(car)[1][1] < 0.3 {
                let line = drive.course.clone();
                (drive.driver, drive.s, drive.still) = (Driver::default(), 0.0, 0);
                let (at, yaw) = self.begin(&line, 0.0);
                self.sim.put(car, at, yaw, PACE);
            }
            let drive = &mut self.drives[car];
            self.sim.cars[car].input = drive.driver.input(&self.sim, car, &drive.course, drive.s, PACE);
        }
        self.moving.1 += 1;
    }

    fn moving(&self) -> String {
        format!("{:.1} of them moving on average", self.moving.0 as f64 / self.moving.1.max(1) as f64)
    }
}

/// What a step allocates once the drive is warm, by `count`, which gives the allocations so far.
pub fn allocations(name: &str, ground: &Arc<Ground>, lines: &[Course], steps: u32, count: fn() -> (u64, u64)) {
    for cars in [1, 4, 16] {
        let mut fleet = Fleet::new(ground, lines, cars, steps);
        for _ in 0..90 {
            fleet.steer();
            fleet.sim.tick();
        }
        // By part: our pushes with their sweeps, Rapier's step where nothing was swapped, and a tick that swaps columns.
        let mut parts: [Vec<(u64, u64)>; 3] = Default::default();
        for _ in 0..300 {
            fleet.steer();
            let built = fleet.sim.built;
            let told = |from: (u64, u64)| (count().0 - from.0, count().1 - from.1);
            let from = count();
            fleet.sim.follow();
            if fleet.sim.built > built {
                parts[2].push(told(from));
            }
            for _ in 0..steps {
                let from = count();
                fleet.sim.push();
                parts[0].push(told(from));
                let from = count();
                fleet.sim.world.step();
                parts[1].push(told(from));
                fleet.sim.tell();
            }
        }
        let said = parts.map(|mut part| {
            part.sort_unstable();
            let at = |p: f64| {
                part.get(((part.len() as f64 * p) as usize).min(part.len().saturating_sub(1)))
                    .copied()
                    .unwrap_or_default()
            };
            format!("median {:?}, most {:?} of {}", at(0.5), at(1.0), part.len())
        });
        println!(
            "{name}, {cars} cars ({}), (allocations, bytes): the pushes and sweeps of a step {}; Rapier's step {}; a tick's change of columns {}",
            fleet.moving(),
            said[0],
            said[1],
            said[2]
        );
    }
}

fn say(name: &str, mut taken: Vec<f64>) {
    taken.sort_by(f64::total_cmp);
    let at = |p: f64| {
        taken.get(((taken.len() as f64 * p) as usize).min(taken.len().saturating_sub(1))).copied().unwrap_or(f64::NAN)
    };
    println!("  {name}: median {:.1} us, p99 {:.1} us, most {:.1} us, of {}", at(0.5), at(0.99), at(1.0), taken.len());
}

/// What a step, a column's collider and a save take. A few seconds for each ground.
pub fn times(name: &str, ground: &Arc<Ground>, lines: &[Course], steps: u32) {
    let micros = |from: Instant| from.elapsed().as_secs_f64() * 1e6;
    println!("{name}, {steps} steps a tick:");
    let mut built = Vec::new();
    let mut triangles = Vec::new();
    for column in ground.columns.values().step_by(3) {
        let from = Instant::now();
        black_box(collider(column));
        built.push(micros(from));
        triangles.push(column.triangles.len());
    }
    triangles.sort_unstable();
    say(&format!("one column's collider, {} triangles in the middle", triangles[triangles.len() / 2]), built);
    for cars in [1, 4, 16] {
        let mut fleet = Fleet::new(ground, lines, cars, steps);
        for _ in 0..60 {
            fleet.steer();
            fleet.sim.tick();
        }
        let (mut pushes, mut rapier, mut ticks, mut swaps) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for _ in 0..300 {
            fleet.steer();
            let whole = Instant::now();
            let built = fleet.sim.built;
            fleet.sim.follow();
            if fleet.sim.built > built {
                swaps.push(micros(whole));
            }
            for _ in 0..steps {
                let from = Instant::now();
                fleet.sim.push();
                pushes.push(micros(from));
                let from = Instant::now();
                fleet.sim.world.step();
                rapier.push(micros(from));
                fleet.sim.tell();
            }
            ticks.push(micros(whole));
        }
        println!(" {} cars, {}, {} columns placed:", fleet.drives.len(), fleet.moving(), fleet.sim.placed.len());
        say("our sweeps and pushes, a step", pushes);
        say("Rapier's step", rapier);
        say("a whole tick, with its columns", ticks);
        say("a tick's change of columns alone", swaps);
        let (mut writes, mut reads, mut few_writes, mut few_reads) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (mut bytes, mut few) = (Vec::new(), Vec::new());
        for _ in 0..20 {
            let from = Instant::now();
            bytes = fleet.sim.save();
            writes.push(micros(from));
            let from = Instant::now();
            black_box(Sim::load(&bytes, Arc::clone(ground), steps));
            reads.push(micros(from));
            let from = Instant::now();
            few = fleet.sim.save_cars();
            few_writes.push(micros(from));
            let from = Instant::now();
            let mut sim = Sim::load_cars(&few, Arc::clone(ground), steps);
            sim.follow();
            few_reads.push(micros(from));
        }
        say(&format!("the whole written, {} bytes", bytes.len()), writes);
        say("the whole read", reads);
        say(&format!("the cars alone written, {} bytes", few.len()), few_writes);
        say("the cars alone read and their columns built", few_reads);
    }
}

/// Where the time goes, by counting and by shares alone: for a loaded host, whose times say nothing.
pub fn costs(name: &str, ground: &Arc<Ground>, lines: &[Course], steps: u32) {
    let mut columns: Vec<_> = ground
        .columns
        .iter()
        .map(|(at, column)| {
            let took = (0..3)
                .map(|_| {
                    let from = Instant::now();
                    black_box(collider(column));
                    from.elapsed().as_secs_f64()
                })
                .fold(f64::MAX, f64::min);
            // A wall stands upright to the bit; the natural ground's facets and steps are counted apart by their height.
            let upright = |t: &&[u32; 3]| {
                let [a, b, c] = t.map(|i| column.points[i as usize]);
                let (u, v) = ([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| c[k] - a[k]));
                let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
                n[1].abs() < 0.02 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt()
            };
            let heights = column.points.iter().map(|p| p[1]);
            let tall = heights.clone().fold(f64::MIN, f64::max) - heights.fold(f64::MAX, f64::min);
            let walls = column.triangles.iter().filter(upright).count();
            (took, *at, column.triangles.len(), walls, tall)
        })
        .collect();
    columns.sort_by(|a, b| b.0.total_cmp(&a.0));
    let middle = columns[columns.len() / 2].0;
    println!("{name}: {} columns; the slowest hundredth, by how many times the middle one's time:", columns.len());
    for (took, at, triangles, walls, tall) in &columns[..columns.len() / 100] {
        let (x, z) = (at.0 * 8, at.1 * 8);
        println!(
            "  {:.0} times at {x} {z}: {triangles} triangles, {walls} of them upright, {tall:.0} m high",
            took / middle
        );
    }
    let bare: Vec<_> = columns.iter().filter(|c| c.4 < 25.0 && c.3 * 5 < c.2).collect();
    println!(
        "  of the {} columns with few walls, under 25 m high, the slowest: {:.0} times with {} triangles",
        bare.len(),
        bare[0].0 / middle,
        bare[0].2
    );

    // The same cars with their rims, without them, and without their hulls, step about, for the shares of a step.
    let mut fleets = [0, 1, 2].map(|_| Fleet::new(ground, lines, 16, steps));
    for (i, fleet) in fleets.iter_mut().enumerate() {
        for car in 0..fleet.sim.cars.len() {
            let (hull, hubs) = (fleet.sim.cars[car].hull, fleet.sim.cars[car].hubs);
            let off = [&[][..], &hubs, &hull][i];
            for &part in off {
                fleet.sim.world.colliders[part].set_enabled(false);
            }
        }
    }
    let mut took: [Vec<f64>; 3] = Default::default();
    // By rim and hull: pairs looked at, triangles in them, those that touch, and pairs whose wheel bears meanwhile.
    let mut counts = [[0usize; 4]; 2];
    let mut seen = 0;
    for tick in 0..360 {
        for (i, fleet) in fleets.iter_mut().enumerate() {
            fleet.steer();
            fleet.sim.follow();
            for _ in 0..steps {
                fleet.sim.push();
                let from = Instant::now();
                fleet.sim.world.step();
                if tick >= 60 {
                    took[i].push(from.elapsed().as_secs_f64());
                }
                fleet.sim.tell();
                if i > 0 || tick < 60 {
                    continue;
                }
                seen += 1;
                for car in &fleet.sim.cars {
                    for (rim, part) in
                        car.hull.iter().map(|h| (None, h)).chain(car.hubs.iter().enumerate().map(|(k, h)| (Some(k), h)))
                    {
                        let of = &mut counts[usize::from(rim.is_none())];
                        for pair in fleet.sim.world.contact_pairs_with(*part) {
                            of[0] += 1;
                            of[1] += pair.manifolds().len();
                            of[2] += pair.manifolds().iter().filter(|m| !m.data.solver_contacts.is_empty()).count();
                            of[3] += usize::from(rim.is_some_and(|k| car.wheels[k].on));
                        }
                    }
                }
            }
        }
    }
    let each = |n: usize| n as f64 / seen as f64 / fleets[0].sim.cars.len() as f64;
    for (what, [pairs, manifolds, touching, bears]) in ["rims", "hull"].iter().zip(counts) {
        println!(
            "  {what}, a car and step: {:.2} pairs, {:.1} triangles in them, {:.2} of these give the solver a contact; \
             in {:.2} pairs the wheel bears",
            each(pairs),
            each(manifolds),
            each(touching),
            each(bears)
        );
    }
    let median = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let [whole, rimless, hullless] = took.each_mut().map(median);
    println!(
        "  Rapier's step without the rims: {:.0} % of the whole; without the hull: {:.0} %",
        100.0 * rimless / whole,
        100.0 * hullless / whole
    );
}
