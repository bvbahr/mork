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
mod geom;
mod judge;
mod run;
mod scene;

use geom::{Kind, Quat, V};
use scene::Triangles;

/// The engine in single precision.
mod single {
    use rapier3d as rapier;

    mod engine {
        include!("strikes/engine.rs");
    }
    pub(super) use engine::new;
}

/// The engine in double precision.
mod double {
    use rapier3d_f64 as rapier;

    mod engine {
        include!("strikes/engine.rs");
    }
    pub(super) use engine::new;
}

/// The ways out, as the plan names them.
#[derive(Clone, Copy)]
struct Options {
    two_sided: bool,
    substeps: u32,
    wheel_hull: bool,
}

const STOCK: Options = Options { two_sided: false, substeps: 4, wheel_hull: false };

#[derive(Clone, Copy)]
#[allow(dead_code, reason = "case 12 asks whether the body sleeps")]
struct State {
    at: V,
    turn: Quat,
    velocity: V,
    sleeping: bool,
}

/// One world of the engine with one body in it.
#[allow(dead_code, reason = "case 12 edits the ground and asks whether the body sleeps")]
trait Sim {
    fn mesh(&mut self, mesh: &Triangles) -> usize;
    fn reshape(&mut self, id: usize, mesh: &Triangles);
    fn remove(&mut self, id: usize);
    fn trunk(&mut self, centre: V, half: f64, radius: f64) -> usize;
    fn body(&mut self, kind: Kind, at: V, turn: Quat);
    fn launch(&mut self, velocity: V);
    fn step(&mut self);
    fn state(&self) -> State;
}

fn engine(double: bool, options: Options, friction: f64, gravity: bool) -> Box<dyn Sim> {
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
    let cases: [fn() -> Vec<run::Run>; 11] = [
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

/// The ways out named in `STRIKES_WAY`, joined by commas.
fn options() -> Options {
    let ways = std::env::var("STRIKES_WAY").unwrap_or_default();
    let mut options = STOCK;
    for way in ways.split(',').filter(|w| !w.is_empty()) {
        match way {
            "two-sided" => options.two_sided = true,
            "8-steps" => options.substeps = 8,
            "wheel-hull" => options.wheel_hull = true,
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

#[test]
#[ignore = "a throwaway probe, run by name"]
fn table() {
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
        for run in &runs {
            for double in [false, true] {
                if !run.name(double).contains(&part) {
                    continue;
                }
                let mut path = Vec::new();
                let verdict = run::judge(run, double, options, removed, Some(&mut path));
                println!("== {} from {:?}", run.name(double), run.start);
                for line in path.iter().step_by(every).chain(path.last()) {
                    println!("{line}");
                }
                println!("{}", verdict.map_or_else(|f| told(&f), |()| "right".to_owned()));
            }
        }
        return;
    }

    let jobs: Vec<(usize, bool)> = (0..runs.len()).flat_map(|i| [(i, false), (i, true)]).collect();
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
    // wall: measure
    println!("\n{:.0} s", began.elapsed().as_secs_f64());
}
