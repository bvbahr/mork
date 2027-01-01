//! A throwaway probe: does stock Rapier keep bodies out of walls, roofs and trunks on our ground? The ground is the
//! drawn surface as Rapier's own triangle meshes, our own `ChunkGround` judges, and no code of ours runs in the engine.
//!
//! `cargo test --release -p mork-core --lib strikes::table -- --ignored --nocapture` prints the table.
//! `STRIKES_RUN=<part of a run's name>` runs those alone and prints their paths; `STRIKES_EVERY=<n>` thins the path.

#![allow(
    clippy::float_arithmetic,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::cast_lossless,
    clippy::too_many_lines,
    clippy::type_complexity,
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::too_many_arguments,
    clippy::float_cmp,
    clippy::unnecessary_cast,
    clippy::unnecessary_wraps,
    clippy::struct_field_names,
    clippy::struct_excessive_bools,
    reason = "a throwaway probe, all of it in metres"
)]

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

mod cases;
mod costs;
mod edits;
mod figures;
mod geom;
mod jolt_engine;
mod jolt_loads;
mod judge;
mod loads;
mod meet_faults;
mod meet_hulls;
mod meet_judge;
mod meetings;
mod restart;
mod run;
mod scene;
mod shove;

use geom::{Kind, Quat, V};
use scene::Triangles;

/// The engine in single precision.
mod single {
    use rapier3d as rapier;

    mod engine {
        include!("strikes/engine.rs");
    }
    mod many {
        include!("strikes/loads_engine.rs");
    }
    pub(super) use engine::new;
    pub(super) use many::new as many;
}

/// The engine in double precision.
mod double {
    use rapier3d_f64 as rapier;

    mod engine {
        include!("strikes/engine.rs");
    }
    mod many {
        include!("strikes/loads_engine.rs");
    }
    pub(super) use engine::new;
    pub(super) use many::new as many;
}

/// The ways out, as the plan names them.
#[derive(Clone, Copy)]
struct Options {
    two_sided: bool,
    substeps: u32,
    wheel_hull: bool,
    /// Not a way out: CCD at every speed, for the extra rows.
    forced_sweep: bool,
    /// The speck that forces the sweep: its radius in metres (a step longer than half of it is swept), and whether it
    /// touches nothing and is swept by nobody.
    speck: f64,
    /// The speck's radius as a share of its body's thinnest half, in its stead.
    speck_part: Option<f64>,
    mute: bool,
    /// A car's box is asked for no contact with the ground, nor swept through it, in a tick in which it stays clear.
    clear: bool,
    /// With `clear`: also while another body touches the car, the fault the shoves must find.
    untouched: bool,
    /// The speed no wheel keeps into a step, in m/s.
    cap: Option<f64>,
    /// The speed below which the engine takes a body to be at rest, where it isn't its own 0.05 m/s.
    rest: Option<f64>,
    /// The solver's passes within a step, where they aren't the engine's own 4.
    passes: Option<usize>,
    /// Meshes whose corners are parted: at hollow and level edges, or (true) at every edge.
    parted: Option<bool>,
    /// The contacts' natural frequency, where it isn't the engine's own.
    stiff: Option<f64>,
    /// How far ahead a body looks for contacts, at most, in metres (soft CCD).
    soft_sweep: f64,
    /// Contacts are found anew every step, never kept from the last one.
    no_reuse: bool,
    /// Rule 2 by depth and time, as a player sees it, not by steps.
    seen: bool,
    /// How far out the run is, along x and z, in metres.
    far: f64,
    /// The ground's points are from its chunks' own place, which their colliders have; else from the world's corner.
    placed: bool,
    /// Jolt in Rapier's place. Its bodies are swept and their inner edges removed; of the fields above it takes
    /// `substeps`, `rest`, `parted`, `seen`, `far` and `placed`.
    jolt: bool,
    /// Every step of a Jolt body swept, however short: its threshold for sweeping at 0.
    swept_all: bool,
    /// How deep Jolt leaves bodies in one another, where it isn't its own 0.02 m.
    slop: Option<f64>,
    /// Jolt's own damping of 0.05 a second and bound on spin of 47 radians a second, which Rapier has neither of.
    damped: bool,
    /// The ground's meshes as the parts of one static body of Jolt's, in place of a body each.
    one_body: bool,
    /// Jolt's boxes and cylinders with sharp edges, where it rounds them by 0.05 m of its own: a look, not a setting
    /// on the list.
    sharp: bool,
}

const STOCK: Options = Options {
    two_sided: false,
    substeps: 4,
    wheel_hull: false,
    forced_sweep: false,
    speck: 0.001,
    speck_part: None,
    mute: false,
    clear: false,
    untouched: false,
    cap: None,
    rest: None,
    passes: None,
    parted: None,
    stiff: None,
    soft_sweep: 0.0,
    no_reuse: false,
    seen: false,
    far: 0.0,
    placed: false,
    jolt: false,
    swept_all: false,
    slop: None,
    damped: false,
    sharp: false,
    one_body: false,
};

#[derive(Clone, Copy)]
struct State {
    at: V,
    turn: Quat,
    velocity: V,
    sleeping: bool,
    /// Whether the last step swept the body (CCD).
    swept: bool,
}

/// One world of the engine with one body in it.
trait Sim {
    fn mesh(&mut self, mesh: &Triangles) -> usize;
    fn reshape(&mut self, id: usize, mesh: &Triangles);
    fn remove(&mut self, id: usize);
    fn trunk(&mut self, centre: V, half: f64, radius: f64) -> usize;
    fn body(&mut self, kind: Kind, at: V, turn: Quat);
    fn launch(&mut self, velocity: V, spin: V);
    fn step(&mut self);
    fn state(&self) -> State;
    /// Each contact of the body in the last step: the normal that pushes it, and how deep, negative where apart.
    fn touching(&self) -> Vec<(V, f64)>;
}

fn engine(double: bool, options: Options, friction: f64, gravity: bool) -> Box<dyn Sim> {
    if options.jolt {
        return jolt_engine::new(double, options, friction, gravity);
    }
    if double { double::new(options, friction, gravity) } else { single::new(options, friction, gravity) }
}

/// The judge on poses set by hand, by the wall of case 1, whose near face is 7 m along x, and its floor 4 m up.
fn prove_the_judge() {
    let scene = cases::wall().swap_remove(0).scene;
    let mut judge = judge::Judge::new(&scene.ground);
    let mut inside = |at: V| {
        let surface = Kind::Crate.surface(0.02, 0.05);
        surface.iter().map(|&p| geom::add(at, p)).any(|p| judge.solid(p))
    };
    assert!(inside([7.0, 5.0, 4.0]), "a box half in the wall");
    assert!(!inside([6.749, 5.0, 4.0]), "a box just beside it");
    assert!(!inside([7.751, 5.0, 4.0]), "a box just beyond it");
    assert!(inside([5.0, 4.0, 4.0]), "a box half in the floor");
    assert!(!inside([5.0, 4.251, 4.0]), "a box on the floor");
    assert!(inside([5.0, 1.0, 4.0]), "a box below the floor");
    assert!(judge.solid([7.001, 5.0, 4.0]) && !judge.solid([6.999, 5.0, 4.0]), "the wall's face");
    let wall = geom::Obstacle::Block { low: [7.0, 4.0, 0.0], high: [7.5, 7.0, 8.0] };
    let apart = geom::gap(Kind::Crate, [6.0, 5.0, 4.0], geom::LEVEL, &wall);
    assert!((apart - 0.75).abs() < 1e-6, "the gap: {apart}");
    let turned = geom::about([0.0, 1.0, 0.0], std::f64::consts::FRAC_PI_4);
    let apart = geom::gap(Kind::Crate, [6.0, 5.0, 4.0], turned, &wall);
    assert!((apart - (1.0 - 0.25 * std::f64::consts::SQRT_2)).abs() < 1e-4, "the gap of an edge: {apart}");
}

/// Every case's runs, a scene built a thread.
fn every_run() -> Vec<run::Run> {
    let cases: [fn() -> Vec<run::Run>; 12] = [
        cases::wall,
        cases::wall_end,
        cases::floor_and_wall,
        cases::floors,
        cases::slopes,
        cases::tunnel,
        cases::undercut,
        cases::trunk,
        cases::shapes,
        cases::doorway,
        cases::pit,
        cases::car,
    ];
    std::thread::scope(|scope| {
        let made: Vec<_> = cases.map(|case| scope.spawn(case)).into();
        made.into_iter().flat_map(|made| made.join().expect("a case's scenes")).collect()
    })
}

/// `work` of each of `count`, over the threads.
fn over_threads<T: Send>(count: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::with_capacity(count));
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, std::num::NonZero::get) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= count {
                        return;
                    }
                    let out = work(i);
                    done.lock().expect("no run panicked").push((i, out));
                }
            });
        }
    });
    let mut done = done.into_inner().expect("no run panicked");
    done.sort_by_key(|&(i, _)| i);
    done.into_iter().map(|(_, out)| out).collect()
}

fn told(failure: &run::Failure) -> String {
    format!("step {} rule {}: {}", failure.step, failure.rule, failure.why)
}

impl Options {
    /// The speck's radius in a body whose thinnest half is `thinnest`.
    fn speck_in(&self, thinnest: f64) -> f64 {
        self.speck_part.map_or(self.speck, |part| part * thinnest)
    }
}

/// The ways out named in `STRIKES_WAY`, joined by commas.
fn options() -> Options {
    let ways = std::env::var("STRIKES_WAY").unwrap_or_default();
    let mut options = STOCK;
    for way in ways.split(',').filter(|w| !w.is_empty()) {
        match way {
            "jolt" => options.jolt = true,
            "swept-all" => options.swept_all = true,
            "damped" => options.damped = true,
            "sharp" => options.sharp = true,
            "one-body" => options.one_body = true,
            // Millimetres.
            slop if slop.starts_with("slop-") => options.slop = Some(slop[5..].parse::<f64>().expect("mm") / 1000.0),
            "two-sided" => options.two_sided = true,
            "8-steps" => options.substeps = 8,
            "2-steps" => options.substeps = 2,
            "3-steps" => options.substeps = 3,
            "mute" => options.mute = true,
            "clear" => options.clear = true,
            "wheel-hull" => options.wheel_hull = true,
            // The extra rows' setting, to see a path of theirs.
            "forced-sweep" => options.forced_sweep = true,
            "hollows-parted" => options.parted = Some(false),
            "all-parted" => options.parted = Some(true),
            "no-reuse" => options.no_reuse = true,
            "seen" => options.seen = true,
            "soft-sweep" => options.soft_sweep = 0.5,
            "120-hertz" => options.stiff = Some(120.0),
            "240-hertz" => options.stiff = Some(240.0),
            // So many metres from the world's corner, both ways: the ground's points there, or its colliders.
            far if far.starts_with("far-") => options.far = far[4..].parse().expect("metres"),
            "placed" => options.placed = true,
            passes if passes.starts_with("passes-") => options.passes = Some(passes[7..].parse().expect("passes")),
            cap if cap.starts_with("cap-") => options.cap = Some(cap[4..].parse().expect("m/s")),
            // Millimetres a second.
            rest if rest.starts_with("rest-") => options.rest = Some(rest[5..].parse::<f64>().expect("mm/s") / 1000.0),
            // Hundredths of the thinnest half.
            part if part.starts_with("part-") => {
                options.speck_part = Some(part[5..].parse::<f64>().expect("hundredths") / 100.0);
            }
            // The speck's radius in millimetres.
            speck if speck.starts_with("speck-") => options.speck = speck[6..].parse::<f64>().expect("mm") / 1000.0,
            other => panic!("no way out named {other}"),
        }
    }
    options
}

/// The checks of the check: every strike once more at 20 m/s with its obstacle taken out, and cases 4 and 5 without a
/// floor.
fn checks(runs: &[run::Run]) -> Vec<run::Run> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for run in runs {
        let floor = ["4", "5"].contains(&run.case);
        if !(floor || run.rules.met.is_some()) || !seen.insert((run.case, run.kind.name(), run.label.clone())) {
            continue;
        }
        let mut run = run.clone();
        // Cases 4 and 5 go at their own speeds.
        if !floor {
            run.speed = 20.0;
        }
        out.push(run);
    }
    out
}

#[test]
#[ignore = "a throwaway probe, run by name"]
fn the_judge_judges() {
    prove_the_judge();
}

/// The runs of `which` in both precisions, a row for each case, body, precision and speed.
fn print_rows(runs: &[run::Run], which: &[usize], options: Options) {
    let jobs: Vec<(usize, bool)> = which.iter().flat_map(|&i| [(i, false), (i, true)]).collect();
    let verdicts = over_threads(jobs.len(), |i| {
        let (run, double) = jobs[i];
        run::judge(&runs[run], double, options, false, None)
    });
    let mut rows: BTreeMap<(u32, &str, bool, u32), (usize, Vec<String>)> = BTreeMap::new();
    for (&(i, double), verdict) in jobs.iter().zip(&verdicts) {
        let run = &runs[i];
        let key = (run.case.parse().expect("a number"), run.kind.name(), double, run.speed as u32);
        let row = rows.entry(key).or_default();
        row.0 += 1;
        if let Err(failure) = verdict {
            row.1.push(format!("{}: {}", run.label, told(failure)));
        }
    }
    println!("case | body | precision | m/s | verdict");
    for ((case, body, double, speed), (count, wrong)) in &rows {
        let precision = if *double { "f64" } else { "f32" };
        if wrong.is_empty() {
            println!("{case} | {body} | {precision} | {speed} | right ({count})");
        } else {
            println!("{case} | {body} | {precision} | {speed} | WRONG {} of {count}", wrong.len());
            for line in wrong {
                println!("    {line}");
            }
        }
    }
}

/// What case 5's bodies do on the flat before the slope, in the scene, in the one mesh and on a single flat plane.
fn print_flats(runs: &[run::Run], options: Options) {
    let plane: BTreeMap<_, _> = [(ChunkPos::new(0, 0, 0), Triangles::plane(4.0, -16.0, 32.0))].into();
    println!("\ncase 5 on the flat before the slope: largest upward speed and largest loss of speed, m/s");
    println!("(the slopes that lead to level have no flat before them)");
    println!("run | chunks up, loss | one mesh up, loss | plane up, loss");
    for run in runs.iter().filter(|r| r.case == "5" && r.label.starts_with("level to")) {
        let one: BTreeMap<_, _> = [(ChunkPos::new(0, 0, 0), run.scene.joined())].into();
        for double in [false, true] {
            let told = [&run.scene.chunks, &one, &plane].map(|meshes| {
                let [up, loss] = run::on_the_flat(run, double, options, meshes);
                format!("{up:.3}, {loss:.3}")
            });
            println!("{} | {}", run.name(double), told.join(" | "));
        }
    }
}

#[test]
#[ignore = "a throwaway probe, run by name"]
fn table() {
    println!("Jolt {}", jolt_probe::built());
    // wall: measure
    let began = std::time::Instant::now();
    let options = options();
    prove_the_judge();
    let runs = every_run();
    // wall: measure
    eprintln!("{} runs, scenes built in {:.0} s", runs.len(), began.elapsed().as_secs_f64());
    if let Ok(part) = std::env::var("STRIKES_RUN") {
        let every: usize = std::env::var("STRIKES_EVERY").map_or(1, |n| n.parse().expect("a number"));
        let removed = std::env::var("STRIKES_REMOVED").is_ok();
        // Which of the sixteen places `places` strikes from.
        let place: u32 = std::env::var("STRIKES_PLACE").map_or(0, |n| n.parse().expect("a number"));
        for run in &runs {
            for double in [false, true] {
                if !run.name(double).contains(&part) {
                    continue;
                }
                let run = &moved_back(run, options, place);
                let mut path = Vec::new();
                let verdict = run::judge(run, double, options, removed, Some(&mut path));
                println!("== {} from {:?}", run.name(double), run.start);
                for line in path.iter().step_by(every).chain(path.last()) {
                    println!("{line}");
                }
                println!("{}", verdict.map_or_else(|f| told(&f), |()| "right".to_owned()));
                // `STRIKES_ON=<ticks>` goes on past the first wrong step.
                if let Ok(ticks) = std::env::var("STRIKES_ON") {
                    let way = run::all_the_way(run, double, options, ticks.parse().expect("ticks"));
                    println!("{}", way.join("\n"));
                }
            }
        }
        return;
    }

    let all: Vec<usize> = (0..runs.len()).collect();
    print_rows(&runs, &all, options);
    println!("\nextra, not the stock way: cases 1 and 3 at 5 m/s with every step swept (CCD)");
    let slow: Vec<usize> =
        all.iter().copied().filter(|&i| ["1", "3"].contains(&runs[i].case) && runs[i].speed == 5.0).collect();
    print_rows(&runs, &slow, Options { forced_sweep: true, ..options });

    let checks = checks(&runs);
    let found = over_threads(checks.len(), |i| run::judge(&checks[i], false, options, true, None));
    let mut by_case: BTreeMap<u32, (usize, BTreeMap<u8, usize>, Vec<String>)> = BTreeMap::new();
    for (run, verdict) in checks.iter().zip(&found) {
        let row = by_case.entry(run.case.parse().expect("a number")).or_default();
        row.0 += 1;
        match verdict {
            Err(failure) => *row.1.entry(failure.rule).or_default() += 1,
            Ok(()) => row.2.push(run.name(false)),
        }
    }
    println!("\nthe check of the check: case | runs | wrong, by rule | found right, which voids the run");
    for (case, (count, rules, right)) in &by_case {
        println!("{case} | {count} | {rules:?} | {right:?}");
    }
    edits::print(options);
    print_flats(&runs, options);
    // wall: measure
    println!("\n{:.0} s", began.elapsed().as_secs_f64());
}

/// How deep strikes on the wall of cases 1 and 3 sink, by speed, over 16 places within a step's way.
#[test]
#[ignore = "a throwaway probe, run by name"]
fn sinks() {
    let options = options();
    let mut runs: Vec<run::Run> =
        cases::wall().into_iter().filter(|r| r.speed == 5.0 && r.label.contains("1 m")).collect();
    runs.extend(cases::floor_and_wall().into_iter().filter(|r| r.speed == 5.0));
    println!("case, body, precision | m/s: deepest cm / ticks over 2 cm on end");
    for run in &runs {
        for double in [false, true] {
            let speeds = [1.0, 2.0, 3.0, 5.0, 7.0, 10.0, 12.0, 14.0, 16.0, 20.0, 25.0, 30.0, 35.0, 40.0];
            let found = over_threads(speeds.len() * 16, |i| {
                let mut run = run.clone();
                run.speed = speeds[i / 16];
                let back = run.speed / 120.0 * (i % 16) as f64 / 16.0;
                run.start = geom::add(run.start, geom::mul(run.way, -back));
                run::worst(&run, double, options)
            });
            let told = speeds.iter().zip(found.chunks(16)).map(|(speed, each)| {
                let most = |k: usize| each.iter().map(|e| e[k]).fold(0.0, f64::max);
                format!("{speed}: {:.1}/{:.1}", most(0) * 100.0, most(1))
            });
            println!("{} | {}", run.name(double), told.collect::<Vec<_>>().join(" | "));
        }
    }
}

/// Case 5 in chunks beside the same as one mesh, from sixteen places within a step's way; and, as the measure of what a
/// hair does, the one mesh beside itself from the next place.
#[test]
#[ignore = "a throwaway probe, run by name"]
fn borders() {
    let options = options();
    let runs: Vec<run::Run> = cases::slopes();
    println!(
        "run | height apart, chunks and one: median, worst, m | one and one | most upward, m/s, chunks: median, worst | one | end speed, chunks: least, median | one | shortest way, chunks, one"
    );
    let found = over_threads(runs.len() * 64, |i| {
        let run = moved_back(&runs[i / 64], options, (i % 16) as u32);
        run::way_of(&run, i / 32 % 2 == 1, options, i / 16 % 2 == 1)
    });
    let sorted = |mut of: Vec<f64>| {
        of.sort_by(f64::total_cmp);
        of
    };
    let apart = |a: &[[f64; 4]], b: &[[f64; 4]]| a.iter().zip(b).map(|(a, b)| (a[0] - b[0]).abs()).fold(0.0, f64::max);
    for (i, of) in found.chunks(32).enumerate() {
        let (chunks, one) = of.split_at(16);
        let border = sorted((0..16).map(|k| apart(&chunks[k], &one[k])).collect());
        let hair = sorted((0..15).map(|k| apart(&one[k], &one[k + 1])).collect());
        let up = |of: &[Vec<[f64; 4]>]| {
            let up = sorted(of.iter().map(|p| p.iter().map(|a| a[2]).fold(f64::MIN, f64::max)).collect());
            format!("{:.3} {:.3}", up[8], up[15])
        };
        let end = |of: &[Vec<[f64; 4]>]| {
            let end = sorted(of.iter().map(|p| p.last().expect("a way")[1]).collect());
            format!("{:.3} {:.3}", end[0], end[8])
        };
        let short = |of: &[Vec<[f64; 4]>]| of.iter().map(Vec::len).min().expect("sixteen") as f64 / 50.0;
        println!(
            "{} | {:.4} {:.4} | {:.4} {:.4} | {} | {} | {} | {} | {:.2} {:.2}",
            runs[i / 2].name(i % 2 == 1),
            border[8],
            border[15],
            hair[7],
            hair[14],
            up(chunks),
            up(one),
            end(chunks),
            end(one),
            short(chunks),
            short(one)
        );
    }
}

/// `run` begun further back, by `place` sixteenths of the way of one step.
fn moved_back(run: &run::Run, options: Options, place: u32) -> run::Run {
    moved_by(run, options, f64::from(place) / 16.0)
}

/// The same by a part of a step's way.
fn moved_by(run: &run::Run, options: Options, part: f64) -> run::Run {
    let mut run = run.clone();
    let back = run.speed / f64::from(30 * options.substeps) * part;
    let x = run.start[0];
    run.start = geom::add(run.start, geom::mul(run.way, -back));
    if run.case == "5" {
        run.start[1] += cases::rise(&run.label, x, run.start[0]);
    }
    if let Some((_, along)) = &mut run.rules.carried {
        *along += back;
    }
    run.rules.travel += back;
    if run.rules.free > 0.0 {
        run.rules.free += back;
    }
    run
}

/// How often the strikes whose name holds `STRIKES_RUN` go through, from `STRIKES_PLACES` places within a step's way.
#[test]
#[ignore = "a throwaway probe, run by name"]
fn dense() {
    println!("Jolt {}", jolt_probe::built());
    let options = options();
    let part = std::env::var("STRIKES_RUN").expect("a part of a name");
    let places: usize = std::env::var("STRIKES_PLACES").expect("a number").parse().expect("a number");
    let mut runs = every_run();
    runs.retain(|run| run.name(false).contains(&part) || run.name(true).contains(&part));
    otherwise(&mut runs);
    let found = over_threads(runs.len() * places * 2, |i| {
        let run = moved_by(&runs[i / places / 2], options, (i / 2 % places) as f64 / places as f64);
        if run::begins_sunk(&run) {
            return "sunk".to_owned();
        }
        run::goes_through(&run, i % 2 == 1, options)
    });
    println!("strike | asked | through | the first");
    for (i, each) in found.chunks(places * 2).enumerate() {
        for double in [false, true] {
            let ends: Vec<_> = each.iter().skip(usize::from(double)).step_by(2).collect();
            let asked = ends.iter().filter(|e| e.contains("stopped") || e.contains("THROUGH")).count();
            let through: Vec<_> = (0..places).filter(|k| ends[*k].contains("THROUGH")).collect();
            let first = through.first().map(|k| format!("place {k}: {}", ends[*k]));
            println!("D | {} | {asked} | {} | {}", runs[i].name(double), through.len(), first.unwrap_or_default());
        }
    }
}

/// Another speed for each strike in place of its own, and a wheel's turning about its axle: `STRIKES_AT` in m/s,
/// `STRIKES_SPIN` in radians a second.
fn otherwise(runs: &mut Vec<run::Run>) {
    if let Ok(speed) = std::env::var("STRIKES_AT") {
        // The three speeds of a strike are now one.
        let mut seen = BTreeSet::new();
        runs.retain(|run| {
            run.rules.met.is_some() && run.speed > 0.0 && seen.insert((run.case, run.kind.name(), run.label.clone()))
        });
        for run in runs.iter_mut() {
            run.speed = speed.parse().expect("m/s");
        }
    }
    if let Ok(spin) = std::env::var("STRIKES_SPIN") {
        runs.retain(|run| run.kind == geom::Kind::Wheel);
        for run in runs {
            run.spin = geom::mul(geom::axes(run.turn)[1], spin.parse().expect("radians a second"));
        }
    }
}

/// Every strike from sixteen places, or `STRIKES_PLACES`, within the way of one step; `STRIKES_RUN` names those wanted.
/// Case 5's comparison is `borders`.
#[test]
#[ignore = "a throwaway probe, run by name"]
fn places() {
    println!("Jolt {}", jolt_probe::built());
    let options = options();
    prove_the_judge();
    let mut runs = every_run();
    for run in &mut runs {
        run.rules.as_one = false;
    }
    if let Ok(part) = std::env::var("STRIKES_RUN") {
        runs.retain(|run| run.name(false).contains(&part) || run.name(true).contains(&part));
    }
    otherwise(&mut runs);
    let places: usize = std::env::var("STRIKES_PLACES").map_or(16, |n| n.parse().expect("a number"));
    let found = over_threads(runs.len() * 2 * places, |i| {
        let run = moved_by(&runs[i / 2 / places], options, (i / 2 % places) as f64 / places as f64);
        if run::begins_sunk(&run) {
            return Err((9, "begins in the solid".to_owned()));
        }
        run::judge(&run, i % 2 == 1, options, false, None).map_err(|f| {
            // The first wrong step ends a run, so a strike that breaks another rule first is followed to its end.
            let end = run::goes_through(&run, i % 2 == 1, options);
            println!("followed | {} | place {} | {} | {end}", run.name(i % 2 == 1), i / 2 % places, told(&f));
            (f.rule, told(&f))
        })
    });
    let mut rows: BTreeMap<(u8, u32, &str, bool, u32, &str), (usize, String)> = BTreeMap::new();
    let mut count = [0_usize; 2];
    let mut sunk = 0;
    for (i, verdict) in found.iter().enumerate() {
        let run = &runs[i / 2 / places];
        if let Err((rule, why)) = verdict {
            if *rule == 9 {
                sunk += 1;
                continue;
            }
            let case = run.case.parse().expect("a number");
            let key = (*rule, case, run.kind.name(), i % 2 == 1, run.speed as u32, run.label.as_str());
            let row = rows.entry(key).or_insert_with(|| (0, format!("place {}: {why}", i / 2 % places)));
            row.0 += 1;
            count[i % 2] += 1;
        }
    }
    let all = runs.len() * places - sunk / 2;
    println!("{all} runs in each precision; wrong: f32 {}, f64 {}", count[0], count[1]);
    println!("rule | case | body | precision | m/s | strike | places wrong of {places} | the first");
    for ((rule, case, body, double, speed, label), (n, why)) in &rows {
        let precision = if *double { "f64" } else { "f32" };
        println!("R{rule} | {case} | {body} | {precision} | {speed} | {label} | {n} | {why}");
    }
}

/// The strikes whose name holds `STRIKES_RUN`, from `STRIKES_PLACES` places within a step's way, with the obstacle and
/// with it taken out: how deep the body gets into the obstacle's place, for how many steps on end, and the verdict.
#[test]
#[ignore = "a throwaway probe, run by name"]
fn obstacle_place() {
    let options = options();
    let part = std::env::var("STRIKES_RUN").expect("a part of a name");
    let places: usize = std::env::var("STRIKES_PLACES").expect("a number").parse().expect("a number");
    let mut runs = every_run();
    runs.retain(|run| run.name(false).contains(&part));
    println!("strike | place | obstacle | deepest cm | steps in it on end | steps over 2 cm on end | verdict");
    for run in &runs {
        let found = over_threads(places * 2, |i| {
            let run = moved_by(run, options, (i / 2) as f64 / places as f64);
            let removed = i % 2 == 1;
            let verdict = run::judge(&run, false, options, removed, None);
            let [deepest, any, over] = run::in_obstacle(&run, false, options, removed);
            (deepest, any, over, verdict.map_or_else(|f| format!("rule {}", f.rule), |()| "right".to_owned()))
        });
        for (i, (deepest, any, over, verdict)) in found.iter().enumerate() {
            let there = if i % 2 == 1 { "removed" } else { "there" };
            println!(
                "P | {} | {} | {there} | {:.2} | {any} | {over} | {verdict}",
                run.name(false),
                i / 2,
                deepest * 100.0
            );
        }
    }
}

/// Both engines on flat triangles, where the right answer is known by hand.
#[test]
#[ignore = "a throwaway probe, run by name"]
fn flat() {
    let dt = |o: Options| 1.0 / f64::from(30 * o.substeps);
    let ground = scene::Triangles::plane(0.0, -50.0, 50.0);
    let mut under = ground.clone();
    under.indices.iter_mut().for_each(|t| t.swap(1, 2));
    // A wall at x = 5 that faces -x.
    let wall = scene::Triangles {
        points: vec![[5.0, 0.0, -5.0], [5.0, 0.0, 5.0], [5.0, 5.0, 5.0], [5.0, 5.0, -5.0]],
        indices: vec![[0, 1, 2], [0, 2, 3]],
    };
    let ways: [(&str, Options); 4] = [
        ("rapier", STOCK),
        ("jolt", Options { jolt: true, ..STOCK }),
        ("jolt, sharp", Options { jolt: true, sharp: true, ..STOCK }),
        ("jolt, damped", Options { jolt: true, damped: true, ..STOCK }),
    ];
    let half = std::f64::consts::FRAC_PI_8;
    for (name, o) in ways {
        for double in [false, true] {
            let precision = if double { "f64" } else { "f32" };
            let made = |mesh: &scene::Triangles, gravity: bool, at: V, turn: Quat, velocity: V| {
                let mut sim = engine(double, o, 0.5, gravity);
                sim.mesh(mesh);
                sim.body(geom::Kind::Crate, at, turn);
                sim.launch(velocity, [0.0; 3]);
                sim
            };
            let ran = |sim: &mut Box<dyn Sim>, seconds: f64| {
                for _ in 0..(seconds / dt(o)).round() as u32 {
                    sim.step();
                }
                sim.state()
            };
            let said = |what: &str| println!("{name} | {precision} | {what}");

            let end = ran(&mut made(&ground, true, [0.0, 0.75, 0.0], geom::LEVEL, [0.0; 3]), 3.0);
            said(&format!("dropped 0.5 m, rests with its middle at {:.4} (by hand 0.2500)", end.at[1]));

            // Friction 0.5: it slows by 4.905 m/s each second, so from 5 m/s it goes 2.548 m in 1.019 s.
            let mut sim = made(&ground, true, [-3.0, 0.25, 0.3], geom::LEVEL, [5.0, 0.0, 0.0]);
            let (mut stopped, mut up) = (0.0, 0.0_f64);
            for step in 1..=(3.0 / dt(o)) as u32 {
                sim.step();
                let now = sim.state();
                up = up.max(now.velocity[1].abs());
                if now.velocity[0] > 0.01 {
                    stopped = f64::from(step) * dt(o);
                }
            }
            let end = sim.state();
            said(&format!(
                "slid from 5 m/s: {:.3} m in {stopped:.3} s (by hand 2.548 m in 1.019 s), across the diagonal, at most {up:.3} m/s up",
                end.at[0] + 3.0
            ));

            // On an edge, turned 45 degrees about z, going down at 0.3 m/s with no gravity: a sharp edge stops at
            // 0.3536 m, one rounded by 0.05 m at 0.3328.
            let turn = [0.0, 0.0, half.sin(), half.cos()];
            let end = ran(&mut made(&ground, false, [0.0, 0.5, 0.0], turn, [0.0, -0.3, 0.0]), 2.0);
            said(&format!("edge down, stops with its middle at {:.4} (sharp 0.3536)", end.at[1]));

            for speed in [5.0, 20.0, 40.0] {
                let mut sim = made(&wall, false, [0.0, 2.0, 0.3], geom::LEVEL, [speed, 0.0, 0.0]);
                let mut far = 0.0_f64;
                for _ in 0..(2.0 / dt(o)) as u32 {
                    sim.step();
                    far = far.max(sim.state().at[0]);
                }
                let end = sim.state();
                said(&format!(
                    "wall at {speed} m/s: middle at most {far:.4}, ends at {:.4} with {:.3} m/s (by hand stops at 4.7500)",
                    end.at[0], end.velocity[0]
                ));
            }

            let end = ran(&mut made(&under, true, [0.0, 0.75, 0.0], geom::LEVEL, [0.0; 3]), 1.0);
            said(&format!(
                "on the ground wound the other way: middle at {:.2} after 1 s (one-sided: falls through)",
                end.at[1]
            ));
        }
    }
}

/// The loose wheel of case 4 at 10 m/s over flat ground, from 16 places within a step's way: how far off its line it is
/// after 5, 10 and 20 m, the median and the worst. Figures only.
#[test]
#[ignore = "a throwaway probe, run by name"]
fn drift() {
    println!("Jolt {}", jolt_probe::built());
    let options = options();
    let marks = [5.0, 10.0, 20.0];
    for run in every_run() {
        if !(run.case == "4" && run.kind.name() == "wheel" && run.speed > 9.5 && run.speed < 10.5) {
            continue;
        }
        for double in [false, true] {
            let found = over_threads(16, |place| {
                let run = moved_by(&run, options, place as f64 / 16.0);
                run::off_line(&run, double, options, marks)
            });
            for (k, mark) in marks.iter().enumerate() {
                let mut off: Vec<f64> = found.iter().filter_map(|f| f[k].map(|f| f[0])).collect();
                let most = found.iter().filter_map(|f| f[k].map(|f| f[1])).fold(0.0, f64::max);
                off.sort_by(f64::total_cmp);
                if off.is_empty() {
                    println!("O | {} | after {mark} m | no place got there", run.name(double));
                    continue;
                }
                let median = f64::midpoint(off[(off.len() - 1) / 2], off[off.len() / 2]);
                println!(
                    "O | {} | after {mark} m | {} places | median {median:.4} m, worst {:.4} m | on the way there at most {most:.4} m",
                    run.name(double),
                    off.len(),
                    off[off.len() - 1]
                );
            }
        }
    }
}
