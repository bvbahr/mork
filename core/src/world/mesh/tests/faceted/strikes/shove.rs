//! A car that stands close to a wall, a panel, a post, a slant or a floor's rim, struck in its side by another: what the
//! single bodies of the other cases can't show of a lever that leaves the ground out for a car clear of it.

use super::geom::{self, V};
use super::judge::Judge;
use super::loads::{Kind as Load, Many};
use super::run::{self, Run};
use super::*;

const SPEEDS: [f64; 3] = [5.0, 15.0, 30.0];
/// How far the struck car stands from the obstacle.
const GAPS: [f64; 6] = [0.01, 0.05, 0.09, 0.15, 0.3, 0.6];
/// How far the other begins from the car, and how far off its middle it strikes.
const AWAY: [f64; 2] = [0.3, 3.0];
const OFF: [f64; 2] = [0.0, 1.5];
const PLACES: usize = 16;
const EACH: usize = SPEEDS.len() * GAPS.len() * AWAY.len() * OFF.len() * PLACES;

/// What one shove came to.
struct Shoved {
    /// The deepest the struck car was in the solid, in metres, and the ticks it was deeper than 2 cm on end.
    deepest: f64,
    on_end: f64,
    /// Rule 2, as a player sees it.
    sunk: bool,
    through: bool,
    /// Whether the car reached the obstacle.
    met: bool,
}

fn state(world: &dyn Many, id: usize) -> State {
    let body = world.body(id);
    State { at: body.at, turn: body.turn, velocity: body.velocity, sleeping: body.sleeping, swept: false }
}

fn shove(run: &Run, double: bool, options: Options, i: usize) -> Shoved {
    let (place, i) = (i % PLACES, i / PLACES);
    let (off, i) = (OFF[i % 2], i / 2);
    let (away, i) = (AWAY[i % 2], i / 2);
    let (gap, speed) = (GAPS[i % GAPS.len()], SPEEDS[i / GAPS.len()]);
    let obstacle = run.rules.met.expect("a strike");
    let head = [1.0, 0.0, 0.0];
    let quarter = std::f64::consts::FRAC_PI_2;
    let aim = [obstacle.core(0.0).0[0], run.start[1], run.start[2]];
    let mut at = cases::short_of(run.kind, geom::about([0.0, 1.0, 0.0], quarter), aim, head, &obstacle, gap);
    // On a floor it stands on its wheels until it sleeps; in the open both fall alike.
    let stands = run.gravity;
    if stands {
        at[1] += 0.32;
    }
    let mut world = if double { double::many(options) } else { single::many(options) };
    for mesh in run.scene.chunks.values() {
        world.ground(mesh);
    }
    world.seal();
    let far = |by: f64| -> V { [at[0] - by, at[1], at[2] + off] };
    world.add(Load::Car, at);
    world.add(Load::Car, far(9.0));
    world.put(0, at, quarter, [0.0; 3]);
    let step = |world: &mut Box<dyn Many>| {
        world.wheels();
        world.step();
    };
    if stands {
        for _ in 0..120 * options.substeps {
            step(&mut world);
        }
    }
    let back = away + speed / f64::from(30 * options.substeps) * place as f64 / PLACES as f64;
    let mut from = far(0.9 + 2.2 + back);
    from[1] = world.body(0).at[1];
    world.put(1, from, 0.0, geom::mul(head, speed));
    if stands {
        world.drive(1, Some(speed));
    }

    let mut judge = Judge::new(&run.scene.ground);
    let surface = run.kind.surface(0.02, 0.05);
    let mut last = state(&*world, 0);
    let mut out = Shoved { deepest: 0.0, on_end: 0.0, sunk: false, through: false, met: false };
    let (mut fastest, mut deep_for) = (0.0_f64, 0_u32);
    for _ in 0..45 * options.substeps {
        step(&mut world);
        let now = state(&*world, 0);
        if run::left_the_scene(run, now.at) {
            break;
        }
        fastest = fastest.max(geom::norm(now.velocity));
        out.met |= geom::gap(run.kind, now.at, now.turn, &obstacle) < 0.02;
        if run::sunk(&mut judge, &run.scene, run.kind, 0.02, &surface, &now).is_some() {
            let deep = run::depth(&mut judge, &run.scene, run.kind, &now);
            deep_for += 1;
            out.deepest = out.deepest.max(deep);
            out.on_end = out.on_end.max(f64::from(deep_for) / f64::from(options.substeps));
            out.sunk |= deep > fastest / f64::from(30 * options.substeps) + 0.01 || deep_for > 3 * options.substeps;
        } else {
            deep_for = 0;
        }
        out.through |= run::solid(&mut judge, &run.scene, now.at);
        let past = |at: V| geom::dot(geom::sub(at, obstacle.core(0.0).0), head) > 0.0;
        // Over a floor's rim a car's middle may well go.
        if run.passes && past(now.at) && !past(last.at) {
            out.through |= run::went_through(run, &obstacle, head, &last, &now);
        }
        last = now;
    }
    out
}

#[test]
#[ignore = "a throwaway probe, run by name"]
fn shoves() {
    let options = options();
    let mut runs = every_run();
    runs.retain(|run| {
        let open = run.case == "14" && run.label.contains("middle, toward +x, straight, from 1 m");
        let wall = run.case == "1" && run.label == "head on, from 1 m";
        run.kind == geom::Kind::Hull && run.speed == 20.0 && (open || wall || run.case == "3")
    });
    println!(
        "the struck car by | precision | m/s | setting | shoves | met it | through | sunk | deepest, cm | longest over 2 cm, ticks"
    );
    for run in &mut runs {
        // A wall has a far side of its own; the middle in the solid is told either way.
        run.passes |= run.case == "1" || run.case == "3";
        for double in [false, true] {
            for (clear, untouched) in [(false, false), (true, false), (true, true)] {
                let options = Options { clear, untouched, ..options };
                let found = over_threads(EACH, |i| shove(run, double, options, i));
                for (speed, of) in SPEEDS.iter().zip(found.chunks(EACH / SPEEDS.len())) {
                    let count = |f: fn(&Shoved) -> bool| of.iter().filter(|s| f(s)).count();
                    let most = |f: fn(&Shoved) -> f64| of.iter().map(f).fold(0.0, f64::max);
                    println!(
                        "S | {} {} | {} | {speed} | {} | {} | {} | {} | {} | {:.1} | {:.1}",
                        run.case,
                        run.label,
                        if double { "f64" } else { "f32" },
                        match (clear, untouched) {
                            (false, _) => "always asked",
                            (_, false) => "left out",
                            _ => "left out while touched",
                        },
                        of.len(),
                        count(|s| s.met),
                        count(|s| s.through),
                        count(|s| s.sunk),
                        most(|s| s.deepest) * 100.0,
                        most(|s| s.on_end),
                    );
                }
            }
        }
    }
}
