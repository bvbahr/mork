//! Part 2's asleep and awake kinds. Each scene runs once to the end, and every restart from one of its saves runs the
//! same inputs and is held against it tick by tick. That the saved world is the world that goes on is shown by running
//! each scene a second time with no save and comparing the hashes of every step's state.
//!
//! `cargo test --release -p mork-core --lib strikes::restart::kinds -- --ignored --nocapture`, f64 and f32, or the
//! precision `RESTART_PRECISION` names. `RESTART_ONLY=asleep,cars,tumble,sleepy,heap` picks scenes.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use super::super::geom::{self, Quat, V, add, norm, sub};
use super::super::jolt_loads::{CAR_HALF, CRATE_HALF, Loaded};
use super::super::loads::{Kind, Many as _};
use super::super::meet_judge::{Found, Rule, STEP, TICK, WATCHED};
use super::super::meetings::{self, Built, Site, Terrain};
use super::heap_judge::{self, Referee};
use super::{SEEDED, Saved, Spoil, fold_all, fresh, load, put_ground, save, snapshot, times};
use jolt_probe::Ground;

pub(super) const SEED: u64 = 0x7265_7374_2027_0101;
/// A car's middle over the ground it is put on.
const CAR_UP: f64 = 0.92;
/// Still: slower than this for a second.
const STILL: f64 = 0.05;
const SECOND: usize = 30;

type Script<'a> = &'a (dyn Fn(&mut Loaded, u64) + Sync);
type Watch<'a> = &'a mut dyn FnMut(usize, &[Saved], &Loaded);

/// One tick: its inputs, then its steps. `seen` sees the world after every step.
fn tick(world: &mut Loaded, keys: &[u32], t: u64, script: Script<'_>, seen: Watch<'_>) {
    script(world, t);
    for s in 0..TICK {
        world.wheels();
        world.step();
        seen(t as usize * TICK + s + 1, &snapshot(world, keys), world);
    }
}

/// A run: the state after each tick, the first the state it began in, the saves asked for, and a hash of every step.
struct Trace {
    states: Vec<Vec<Saved>>,
    saves: BTreeMap<usize, Vec<u8>>,
    hash: u64,
}

fn run(
    world: &mut Loaded,
    keys: &[u32],
    ticks: usize,
    script: Script<'_>,
    at: &BTreeSet<usize>,
    seen: Watch<'_>,
) -> Trace {
    let mut out = Trace { states: vec![snapshot(world, keys)], saves: BTreeMap::new(), hash: SEEDED };
    for t in 0..=ticks {
        if at.contains(&t) {
            out.saves.insert(t, save(world, keys, t as u64));
        }
        if t == ticks {
            break;
        }
        let mut hash = out.hash;
        tick(world, keys, t as u64, script, &mut |i, state, world| {
            hash = fold_all(hash, state);
            seen(i, state, world);
        });
        out.hash = hash;
        out.states.push(snapshot(world, keys));
    }
    out
}

fn by_key(state: &[Saved]) -> BTreeMap<u32, Saved> {
    state.iter().map(|b| (b.key, *b)).collect()
}

/// The angle between two turns, in degrees.
fn angle(a: Quat, b: Quat) -> f64 {
    let dot: f64 = (0..4).map(|k| a[k] * b[k]).sum();
    let long = |q: Quat| q.iter().map(|v| v * v).sum::<f64>().sqrt();
    (2.0 * (dot.abs() / (long(a) * long(b))).min(1.0).acos()).to_degrees()
}

/// How far the speeds of the restarted world are from the one beside it, over all bodies: m/s and rad/s.
fn jerk(a: &[Saved], b: &[Saved]) -> [f64; 2] {
    let b = by_key(b);
    a.iter().fold([0.0, 0.0], |most, a| {
        let b = &b[&a.key].state;
        [most[0].max(norm(sub(a.state.velocity, b.velocity))), most[1].max(norm(sub(a.state.spin, b.spin)))]
    })
}

/// The first tick from which everything was still for a second.
fn rest(states: &[Vec<Saved>]) -> Option<usize> {
    let still = |s: &Vec<Saved>| s.iter().all(|b| norm(b.state.velocity) < STILL);
    let mut from = None;
    for (t, state) in states.iter().enumerate() {
        if !still(state) {
            from = None;
        } else if t - *from.get_or_insert(t) >= SECOND {
            return from;
        }
    }
    None
}

/// The restarts this judge is held against, one fault at a time; `car` and `sleeper` are the bodies the faults of one
/// body take.
fn spoils(car: u32, sleeper: u32) -> Vec<(&'static str, Spoil)> {
    let clean = Spoil::default();
    vec![
        ("as saved", clean),
        ("speeds left out", Spoil { speeds: true, ..clean }),
        ("spin left out", Spoil { spin: true, ..clean }),
        ("springs left out", Spoil { springs: true, ..clean }),
        ("tyres' bend left out", Spoil { tread: true, ..clean }),
        ("all put in awake", Spoil { awake: true, ..clean }),
        ("one body 2 mm off", Spoil { off: Some((sleeper, [0.002, 0.0, 0.0])), ..clean }),
        ("one car 11 cm aside", Spoil { off: Some((car, [0.0, 0.0, 0.11])), ..clean }),
        ("one car turned 1.1 degrees", Spoil { turned: Some((car, 1.1)), ..clean }),
        ("bodies in another order", Spoil { order: Some(SEED ^ 7), ..clean }),
    ]
}

/// What one restart, or the worst of a scene's restarts, came to: the rules it broke, and figures of its own.
#[derive(Default)]
struct Came {
    broke: BTreeSet<&'static str>,
    /// The largest of each named figure.
    most: BTreeMap<&'static str, f64>,
}

impl Came {
    fn figure(&mut self, name: &'static str, value: f64) {
        let most = self.most.entry(name).or_insert(value);
        *most = most.max(value);
    }

    fn told(&self) -> String {
        let mut out = if self.broke.is_empty() {
            "holds".to_owned()
        } else {
            format!("FOUND {}", self.broke.iter().copied().collect::<Vec<_>>().join(" + "))
        };
        for (name, value) in &self.most {
            write!(out, "; {name} {value:.6}").expect("a string");
        }
        out
    }
}

/// The ground of a land over a small reach, with more solid where `more` says.
fn land(land: Terrain, reach: [[f64; 2]; 2], more: &dyn Fn(i32, i32, i32) -> bool, double: bool) -> (Built, Ground) {
    let built = meetings::build_with(land, reach, more);
    let shared = meetings::shared(&built, double, 0.0);
    (built, shared)
}

fn no_more(_: i32, _: i32, _: i32) -> bool {
    false
}

/// A world on the ground, its cars first: each at a place on it, heading `yaw`, set down along the ground.
fn scene(ground: &Ground, double: bool, site: Site, cars: &[([f64; 2], f64)], crates: &[V]) -> (Loaded, Vec<u32>) {
    let mut world = fresh(double, ground);
    for &([x, z], yaw) in cars {
        let at = [x, site.height(x, z) + CAR_UP, z];
        let turn = times(geom::y_onto(site.normal_of_ground(at)), geom::about([0.0, 1.0, 0.0], yaw));
        world.car(at, turn, false);
    }
    for &at in crates {
        world.add(Kind::Crate, at);
    }
    let keys = (0..world.count() as u32).collect();
    (world, keys)
}

/// Runs until every body sleeps; the tick, or none within a minute.
fn settle(world: &mut Loaded, keys: &[u32]) -> Option<usize> {
    for t in 0..1800 {
        if snapshot(world, keys).iter().all(|b| b.state.asleep != 0) {
            return Some(t);
        }
        tick(world, keys, t as u64, &|_, _| {}, &mut |_, _, _| {});
    }
    None
}

fn heap(site: Site, middle: [f64; 2]) -> Vec<V> {
    let base = site.height(middle[0], middle[1]);
    (0..64)
        .map(|i| {
            let (x, y, z) = (i % 4, i / 16, i / 4 % 4);
            let off = |k: i32| (f64::from(k) - 1.5) * 0.51;
            [middle[0] + off(x), base + 0.26 + f64::from(y) * 0.505, middle[1] + off(z)]
        })
        .collect()
}

/// The corners and the middle of a body.
fn places(body: &Saved) -> Vec<V> {
    let half = if body.car { CAR_HALF } else { [CRATE_HALF; 3] };
    let axes = geom::axes(body.state.turn);
    let corner = |i: usize| {
        (0..3).fold(body.state.at, |p, k| {
            add(p, super::super::geom::mul(axes[k], if i >> k & 1 == 0 { -half[k] } else { half[k] }))
        })
    };
    (0..8).map(corner).chain([body.state.at]).collect()
}

/// The asleep kind: 60 s on which nothing wakes and nothing moves over 1 mm from where the save had it.
fn still_bodies(double: bool, which: &str) -> Vec<(&'static str, Came)> {
    const HOUSE: ([i32; 2], [i32; 2]) = ([20, 28], [20, 28]);
    let more = |x: i32, y: i32, z: i32| {
        (HOUSE.0[0]..HOUSE.0[1]).contains(&x) && (HOUSE.1[0]..HOUSE.1[1]).contains(&z) && (8..14).contains(&y)
    };
    let slope = which == "asleep on the slope";
    let (built, ground) = if slope {
        land(Terrain::Slope, [[-32.0, 32.0], [-32.0, 32.0]], &no_more, double)
    } else {
        land(Terrain::Calm, [[-32.0, 32.0], [-32.0, 32.0]], &more, double)
    };
    let site = built.site;
    let quarter = std::f64::consts::FRAC_PI_2;
    let (cars, crates): (Vec<([f64; 2], f64)>, Vec<V>) = if slope {
        // Up, down and across the slope, which rises along z.
        (vec![([-9.0, 0.0], quarter), ([-3.0, 0.0], -quarter), ([3.0, 0.0], 0.0), ([9.0, 2.0], 0.6)], Vec::new())
    } else {
        let mut crates = heap(site, [0.0, 0.0]);
        // On the roof of a house 4 m square, 3 m high.
        crates.extend((0..12).map(|i| [10.7 + 0.8 * f64::from(i % 4), 7.27, 10.9 + 0.9 * f64::from(i / 4)]));
        (vec![([-10.0, -6.0], 0.0), ([-10.0, 0.0], 0.4), ([-10.0, 6.0], -1.2), ([0.0, -9.0], quarter)], crates)
    };
    let (mut world, keys) = scene(&ground, double, site, &cars, &crates);
    let slept = settle(&mut world, &keys);
    let saved = snapshot(&world, &keys);
    let awake = saved.iter().filter(|b| b.state.asleep == 0).count();
    println!(
        "  {which}: {} bodies, all asleep after {} ticks (awake now {awake}); tyres' bend at the save up to {:.4} m; \
         springs pressed up to {:.4} m",
        saved.len(),
        slept.map_or("over 1800".to_owned(), |t| t.to_string()),
        saved.iter().flat_map(|b| b.tread.iter().flatten()).fold(0.0_f64, |a, &v| a.max(v.abs())),
        saved.iter().flat_map(|b| b.springs).fold(0.0_f64, f64::max),
    );
    let bytes = save(&world, &keys, 0);
    // Saving changes nothing: a world never saved, run alongside.
    let (mut never, never_keys) = scene(&ground, double, site, &cars, &crates);
    settle(&mut never, &never_keys);
    let idle = |_: &mut Loaded, _: u64| {};
    let a = run(&mut world, &keys, 1800, &idle, &BTreeSet::from([0, 900]), &mut |_, _, _| {});
    let b = run(&mut never, &never_keys, 1800, &idle, &BTreeSet::new(), &mut |_, _, _| {});
    println!(
        "  saving changes nothing: {:016x} saved twice, {:016x} never: {}",
        a.hash,
        b.hash,
        same(a.hash == b.hash)
    );
    let crate_key = cars.len() as u32 + u32::from(!slope) * 3;
    spoils(0, if slope { 1 } else { crate_key })
        .into_iter()
        .map(|(name, spoil)| {
            let (mut world, keys, _) = load(&bytes, double, |w| put_ground(w, &ground), spoil);
            let before = by_key(&saved);
            let mut came = Came::default();
            let trace = run(&mut world, &keys, 1800, &idle, &BTreeSet::new(), &mut |_, state, _| {
                for body in state {
                    let was = &before[&body.key];
                    if body.state.asleep == 0 && was.state.asleep != 0 {
                        came.broke.insert("something wakes");
                    }
                    for (p, q) in places(body).into_iter().zip(places(was)) {
                        let moved = norm(sub(p, q));
                        came.figure("moved, mm", 1000.0 * moved);
                        if moved > 0.001 {
                            came.broke.insert("moved over 1 mm");
                        }
                    }
                }
            });
            let [v, w] = jerk(&trace.states[1], &saved);
            came.figure("first tick: m/s", v);
            came.figure("first tick: rad/s", w);
            (name, came)
        })
        .collect()
}

fn same(is: bool) -> &'static str {
    if is { "same" } else { "DIFFER" }
}

/// The awake cars: eight on a stretch with no putting back, driven straight at their own speeds.
fn cars(double: bool) -> Vec<(&'static str, Came)> {
    const TICKS: usize = 390;
    let (built, ground) = land(Terrain::Calm, [[-16.0, 288.0], [-16.0, 56.0]], &no_more, double);
    let site = built.site;
    let starts: Vec<([f64; 2], f64)> = (0..8).map(|i| ([4.0, 2.0 + 5.0 * f64::from(i)], 0.0)).collect();
    let speed = |i: usize| 12.0 + i as f64;
    let begin = || {
        let (mut world, keys) = scene(&ground, double, site, &starts, &[]);
        for t in 0..60 {
            tick(&mut world, &keys, t, &|_, _| {}, &mut |_, _, _| {});
        }
        for i in 0..8 {
            let ahead = geom::axes(world.body_state(i).turn)[0];
            world.go(i, super::super::geom::mul(ahead, speed(i)), speed(i));
        }
        (world, keys)
    };
    // 32 ticks from a second after the cars set off to three seconds before the end.
    let mut drawn = BTreeSet::new();
    let mut k = 0;
    while drawn.len() < 32 {
        drawn.insert(SECOND + (meetings::share(SEED, k) * (TICKS - 90 - SECOND) as f64) as usize);
        k += 1;
    }
    println!("  seed {SEED:016x}, ticks drawn: {drawn:?}");
    let idle = |_: &mut Loaded, _: u64| {};
    let (mut world, keys) = begin();
    let (mut never, _) = begin();
    let a = run(&mut world, &keys, TICKS, &idle, &drawn, &mut |_, _, _| {});
    let b = run(&mut never, &keys, TICKS, &idle, &BTreeSet::new(), &mut |_, _, _| {});
    println!(
        "  saving changes nothing: {:016x} saved 32 times, {:016x} never: {}",
        a.hash,
        b.hash,
        same(a.hash == b.hash)
    );
    let travelled = |i: usize| a.states[TICKS][i].state.at[0] - a.states[0][i].state.at[0];
    println!(
        "  travelled {:.0} to {:.0} m with no putting back",
        (0..8).map(travelled).fold(f64::MAX, f64::min),
        (0..8).map(travelled).fold(f64::MIN, f64::max)
    );
    spoils(3, 3)
        .into_iter()
        .map(|(name, spoil)| {
            let each = super::super::over_threads(drawn.len(), |n| {
                let t = *drawn.iter().nth(n).expect("drawn");
                let (mut world, keys, _) = load(&a.saves[&t], double, |w| put_ground(w, &ground), spoil);
                let trace = run(&mut world, &keys, 90, &idle, &BTreeSet::new(), &mut |_, _, _| {});
                let mut most = [0.0_f64; 2];
                for (k, state) in trace.states.iter().enumerate().skip(1) {
                    let beside = by_key(&a.states[t + k]);
                    for body in state {
                        let other = &beside[&body.key].state;
                        most[0] = most[0].max(norm(sub(body.state.at, other.at)));
                        most[1] = most[1].max(angle(body.state.turn, other.turn));
                    }
                }
                (most, jerk(&trace.states[1], &a.states[t + 1]))
            });
            let mut came = Came::default();
            for ([apart, turned], [v, w]) in each {
                came.figure("apart, cm", 100.0 * apart);
                came.figure("apart, degrees", turned);
                came.figure("first tick: m/s", v);
                came.figure("first tick: rad/s", w);
                if apart > 0.10 {
                    came.broke.insert("over 10 cm");
                }
                if turned > 1.0 {
                    came.broke.insert("over 1 degree");
                }
            }
            (name, came)
        })
        .collect()
}

/// A lone crate on calm ground, thrown 16 ways from a seed; saved in mid-tumble, or 0.2 s before it would sleep.
fn lone(double: bool, sleepy: bool) -> Vec<(&'static str, Came)> {
    const THROWS: usize = 16;
    const TICKS: usize = 600;
    let (built, ground) = land(Terrain::Calm, [[-32.0, 32.0], [-32.0, 32.0]], &no_more, double);
    let site = built.site;
    let idle = |_: &mut Loaded, _: u64| {};
    let thrown = |n: usize| {
        let share = |k: u64| meetings::share(SEED ^ (n as u64 + 1), k) * 2.0 - 1.0;
        let at = [0.0, site.height(0.0, 0.0) + 2.0, 0.0];
        let (mut world, keys) = scene(&ground, double, site, &[], &[at]);
        world.set_velocity(
            0,
            [3.0 * share(0), 2.0 * share(1), 3.0 * share(2)],
            [8.0 * share(3), 8.0 * share(4), 8.0 * share(5)],
        );
        (world, keys)
    };
    let all: Vec<(Trace, usize, bool)> = (0..THROWS)
        .map(|n| {
            let (mut world, keys) = thrown(n);
            let first = run(&mut world, &keys, TICKS, &idle, &BTreeSet::new(), &mut |_, _, _| {});
            let dozes = first.states.iter().position(|s| s[0].state.asleep != 0).expect("a crate comes to sleep");
            let t = if sleepy { dozes - 6 } else { 30 };
            let (mut world, keys) = thrown(n);
            let saved = run(&mut world, &keys, TICKS, &idle, &BTreeSet::from([t]), &mut |_, _, _| {});
            let same = first.hash == saved.hash;
            (saved, t, same)
        })
        .collect();
    let s = &all[0].0.states[all[0].1][0].state;
    println!(
        "  {THROWS} throws, seed {SEED:016x}; saving changes nothing in {} of {THROWS}; the first save at tick {}: {:.2} m/s, {:.2} rad/s",
        all.iter().filter(|a| a.2).count(),
        all[0].1,
        norm(s.velocity),
        norm(s.spin)
    );
    for (trace, _, _) in &all {
        assert!(rest(&trace.states).is_some(), "a thrown crate that never rests");
    }
    spoils(0, 0)
        .into_iter()
        .map(|(name, spoil)| {
            let mut came = Came::default();
            for (trace, t, _) in &all {
                let (mut world, keys, _) = load(&trace.saves[t], double, |w| put_ground(w, &ground), spoil);
                let after = run(&mut world, &keys, TICKS - t, &idle, &BTreeSet::new(), &mut |_, _, _| {});
                let beside = rest(&trace.states[*t..]).expect("rests");
                match rest(&after.states) {
                    None => {
                        came.broke.insert("never at rest");
                    }
                    Some(at) => {
                        let off = at.abs_diff(beside) as f64 * TICK as f64 * STEP;
                        came.figure("rest apart, s", off);
                        if off > 1.0 {
                            came.broke.insert("rest over 1 s apart");
                        }
                    }
                }
                let end = |s: &[Vec<Saved>]| s.last().expect("states")[0].state.at;
                came.figure("ends apart, m", norm(sub(end(&after.states), end(&trace.states))));
                let [v, w] = jerk(&after.states[1], &trace.states[t + 1]);
                came.figure("first tick: m/s", v);
                came.figure("first tick: rad/s", w);
            }
            (name, came)
        })
        .collect()
}

fn judged(bodies: &[Saved], world: &Loaded) -> Vec<heap_judge::Body> {
    let mut out: Vec<heap_judge::Body> =
        bodies.iter().enumerate().map(|(i, &of)| heap_judge::Body { of, record: world.record_of(i) }).collect();
    out.sort_by_key(|b| b.of.key);
    out
}

fn found_told(found: &[Found]) -> String {
    let told: Vec<String> = found.iter().map(|f| format!("{} ({:.3})", f.rule.name(), f.value)).collect();
    if told.is_empty() { "none".to_owned() } else { told.join(", ") }
}

/// A heap just struck by a car at 15 m/s, saved 1, 3 and 10 ticks after contact.
fn struck(double: bool) -> Vec<(&'static str, Came)> {
    const SPEED: f64 = 15.0;
    const AFTER: [usize; 3] = [1, 3, 10];
    // The nose 14 m short of the heap's near face as the car sets off.
    const NOSE: f64 = 14.0;
    let (built, ground) = land(Terrain::Calm, [[-48.0, 96.0], [-48.0, 48.0]], &no_more, double);
    let site = built.site;
    let start = [([-1.015 - CAR_HALF[0] - NOSE, 0.0], 0.0)];
    let begin = || {
        let (mut world, keys) = scene(&ground, double, site, &start, &heap(site, [0.0, 0.0]));
        settle(&mut world, &keys).expect("the heap and the car sleep");
        let ahead = geom::axes(world.body_state(0).turn)[0];
        world.go(0, super::super::geom::mul(ahead, SPEED), SPEED);
        (world, keys)
    };
    // The drive is cut two ticks before the nose would reach the heap.
    let cut = (NOSE / SPEED * 30.0) as u64 - 2;
    let script = move |world: &mut Loaded, t: u64| {
        if t == cut {
            world.cut(0);
        }
    };
    let end = cut as usize + 2 + WATCHED / TICK;
    // Once to know the tick of contact.
    let (mut world, keys) = begin();
    let mut referee = Referee::new(site, &built.held);
    run(&mut world, &keys, end, &script, &BTreeSet::new(), &mut |i, state, world| {
        referee.step(i, judged(state, world));
    });
    let contact = referee.contact().expect("the car strikes the heap").div_ceil(TICK);
    let saves: BTreeSet<usize> = AFTER.iter().map(|k| contact + k).collect();
    let end = contact + WATCHED / TICK;
    let (mut world, keys) = begin();
    let mut referee = Referee::new(site, &built.held);
    let mut kept: BTreeMap<usize, Referee<'_>> = BTreeMap::new();
    let beside = run(&mut world, &keys, end, &script, &saves, &mut |i, state, world| {
        referee.step(i, judged(state, world));
        if i % TICK == 0 && saves.contains(&(i / TICK)) {
            kept.insert(i / TICK, referee.fork());
        }
    });
    let (mut never, _) = begin();
    let unsaved = run(&mut never, &keys, end, &script, &BTreeSet::new(), &mut |_, _, _| {});
    println!(
        "  contact in tick {contact}; saving changes nothing: {:016x} saved, {:016x} never: {}",
        beside.hash,
        unsaved.hash,
        same(beside.hash == unsaved.hash),
    );
    println!(
        "  the run never restarted: found {}; at rest {} s after contact; most beside, past speed, past depth: {:.2}, {:.2}, {:.2} mm",
        found_told(&referee.found),
        referee.still.map_or("never".to_owned(), |s| format!("{:.1}", (s - contact * TICK) as f64 * STEP)),
        1000.0 * referee.most[0],
        1000.0 * referee.most[1],
        1000.0 * referee.most[2],
    );
    spoils(0, 40)
        .into_iter()
        .map(|(name, spoil)| {
            let mut came = Came::default();
            for (&t, history) in &kept {
                let (mut world, keys, _) = load(&beside.saves[&t], double, |w| put_ground(w, &ground), spoil);
                let mut referee = history.fork();
                let script = |world: &mut Loaded, k: u64| script(world, k + t as u64);
                let after = run(&mut world, &keys, end - t, &script, &BTreeSet::new(), &mut |i, state, world| {
                    referee.step(t * TICK + i, judged(state, world));
                });
                for f in &referee.found {
                    if f.rule.never() {
                        came.broke.insert(f.rule.name());
                    }
                    if f.rule == Rule::Jumped {
                        came.figure("jumped by, mm", 1000.0 * f.value);
                    }
                }
                match referee.still {
                    Some(s) => came.figure("at rest after contact, s", (s - contact * TICK) as f64 * STEP),
                    None => {
                        came.broke.insert("not at rest within 20 s");
                    }
                }
                let [v, w] = jerk(&after.states[1], &beside.states[t + 1]);
                came.figure("first tick: m/s", v);
                came.figure("first tick: rad/s", w);
            }
            (name, came)
        })
        .collect()
}

#[test]
#[ignore = "a throwaway probe, run by name"]
fn asleep_and_awake() {
    println!("Jolt {}", jolt_probe::built());
    let only = std::env::var("RESTART_ONLY").unwrap_or_else(|_| "asleep,cars,tumble,sleepy,heap".to_owned());
    let precisions: Vec<bool> = match std::env::var("RESTART_PRECISION").as_deref() {
        Ok("f32") => vec![false],
        Ok("f64") => vec![true],
        _ => vec![true, false],
    };
    for double in precisions {
        for which in only.split(',') {
            let scenes: Vec<(&str, Vec<(&str, Came)>)> = match which {
                "asleep" => ["asleep on calm ground", "asleep on the slope"]
                    .into_iter()
                    .map(|name| (name, still_bodies(double, name)))
                    .collect(),
                "cars" => vec![("awake cars", cars(double))],
                "tumble" => vec![("a crate in mid-tumble", lone(double, false))],
                "sleepy" => vec![("a crate 0.2 s from sleep", lone(double, true))],
                "heap" => vec![("a heap just struck", struck(double))],
                _ => panic!("no scene {which}"),
            };
            for (scene, came) in scenes {
                println!("== {} {scene}", if double { "f64" } else { "f32" });
                for (spoil, came) in came {
                    println!("  {spoil:28} {}", came.told());
                }
            }
        }
    }
}
