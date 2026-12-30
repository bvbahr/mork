//! The scenes and their runs, a function a case. Lengths are in metres, voxels 0.5 of one; the floor, where there is
//! one, is 4 m up, and chunks are 8 m.

use std::f64::consts::FRAC_PI_4;
use std::sync::Arc;

use super::geom::{Kind, LEVEL, Obstacle, V, add, mul, unit, y_onto};
use super::run::{Beyond, Floor, Rules, Run};
use super::scene::{Design, Scene, Trunk};
use super::*;
use crate::world::block::Facing;

const FLOOR: f64 = 4.0;
/// The floor in voxels.
const BASE: f64 = 8.0;
const SPEEDS: [f64; 3] = [5.0, 20.0, 40.0];
const GAPS: [f64; 2] = [1.0, 0.001];

fn block() -> Option<Voxel> {
    Some(Voxel::new(WALL, RampMode::Off).expect("fits"))
}

fn hole() -> Option<Voxel> {
    Some(Voxel::new(AIR, RampMode::Off).expect("fits"))
}

fn flat() -> Design {
    Design::natural(|_, _| BASE, |_, _, _| None)
}

/// The wall of cases 1 to 3: a voxel thick at `x`, 6 high, 16 wide.
fn walled(x: i32) -> Design {
    Design::natural(
        |_, _| BASE,
        move |vx, y, z| if vx == x && (8..14).contains(&y) && (0..16).contains(&z) { block() } else { None },
    )
}

/// That wall as an obstacle, its near face at `face`.
fn wall_box(face: f64) -> Obstacle {
    Obstacle::Block { low: [face, FLOOR, 0.0], high: [face + 0.5, 7.0, 8.0] }
}

fn behind_wall(face: f64) -> Beyond {
    Beyond { axis: 0, up: true, plane: face + 0.5, across: [[0.0, FLOOR, 0.0], [0.0, 7.0, 8.0]] }
}

/// The turn of a body whose way is `way`: a wheel's axle level and across it.
fn turned(kind: Kind, way: V) -> Quat {
    if kind != Kind::Wheel {
        return LEVEL;
    }
    if way[0] == 0.0 && way[2] == 0.0 {
        return y_onto([0.0, 0.0, 1.0]);
    }
    y_onto(unit([-way[2], 0.0, way[0]]))
}

/// Where a body starts to be `gap` short of touching the obstacle, going `way` through `aim`.
pub(super) fn short_of(kind: Kind, turn: Quat, aim: V, way: V, obstacle: &Obstacle, gap: f64) -> V {
    let apart = |t: f64| geom::gap(kind, add(aim, mul(way, t)), turn, obstacle);
    let (mut clear, mut touching) = (-20.0, 0.0);
    assert!(apart(clear) > 1e-5 && apart(touching) <= 1e-5, "{aim:?} {way:?} meets the obstacle: {}", apart(touching));
    for _ in 0..50 {
        let middle = f64::midpoint(clear, touching);
        if apart(middle) > 1e-5 { clear = middle } else { touching = middle }
    }
    add(aim, mul(way, clear - gap))
}

/// A strike of `obstacle`, from `start`.
struct Strike {
    obstacle: Obstacle,
    beyond: Option<Beyond>,
    through: bool,
}

impl Strike {
    fn of(obstacle: Obstacle) -> Self {
        Self { obstacle, beyond: None, through: true }
    }

    fn rules(&self) -> Rules {
        Rules {
            through: self.through,
            beyond: self.beyond,
            sunk: true,
            met: Some(self.obstacle),
            // Past the gap, and well past where the body would have met it.
            travel: 3.0,
            ..Rules::default()
        }
    }

    /// The run of `run` as this strike, sent `way` at `speed` from `gap` short of touching.
    fn run(&self, mut run: Run, turn: Quat, aim: V, way: V, speed: f64, gap: f64) -> Run {
        run.way = way;
        run.speed = speed;
        run.turn = turn;
        run.start = short_of(run.kind, turn, aim, way, &self.obstacle, gap);
        run.rules = self.rules();
        run.rules.travel = gap + 2.0;
        run
    }
}

/// All speeds and both starts of one strike.
#[allow(clippy::too_many_arguments)]
fn strikes(out: &mut Vec<Run>, base: &Run, strike: &Strike, label: &str, turn: Quat, aim: V, way: V) {
    for speed in SPEEDS {
        for gap in GAPS {
            let mut run = base.clone();
            run.label = format!("{label}from {gap} m");
            out.push(strike.run(run, turn, aim, way, speed, gap));
        }
    }
}

fn scene_without(scene: &Arc<Scene>, without: &Design) -> Arc<std::collections::BTreeMap<ChunkPos, Triangles>> {
    Arc::new(Scene::new(without, scene.room).chunks)
}

pub(super) fn wall() -> Vec<Run> {
    let scene = Arc::new(Scene::new(&walled(14), [[-2.0, 3.0, -1.0], [11.0, 8.0, 13.0]]));
    let without = scene_without(&scene, &flat());
    let strike = Strike { beyond: Some(behind_wall(7.0)), ..Strike::of(wall_box(7.0)) };
    let mut out = Vec::new();
    for kind in Kind::ALL {
        let mut base = Run::new("1", String::new(), kind, &scene);
        base.without = Arc::clone(&without);
        let aim = [7.0, FLOOR + 1.0, 4.0];
        let head = [1.0, 0.0, 0.0];
        strikes(&mut out, &base, &strike, "head on, ", turned(kind, head), aim, head);
        let slant = [FRAC_PI_4.cos(), 0.0, FRAC_PI_4.sin()];
        strikes(&mut out, &base, &strike, "45 degrees, ", turned(kind, slant), aim, slant);
        if kind == Kind::Wheel {
            strikes(&mut out, &base, &strike, "axle first, ", y_onto(head), aim, head);
        }
    }
    out
}

pub(super) fn wall_end() -> Vec<Run> {
    let scene = Arc::new(Scene::new(&walled(14), [[-2.0, 3.0, 5.0], [14.0, 8.0, 12.0]]));
    let without = scene_without(&scene, &flat());
    let way = [1.0, 0.0, 0.0];
    let mut out = Vec::new();
    for kind in Kind::ALL {
        let turn = turned(kind, way);
        let half = kind.reach(turn, [0.0, 0.0, 1.0]);
        let mut base = Run::new("2", String::new(), kind, &scene);
        base.passes = true;
        base.without = Arc::clone(&without);
        let over = [7.0, FLOOR + 1.0, 8.0 + half - 0.1];
        let strike = Strike { through: false, ..Strike::of(wall_box(7.0)) };
        strikes(&mut out, &base, &strike, "overlapping, ", turn, over, way);
        for speed in SPEEDS {
            for gap in GAPS {
                let mut run = base.clone();
                run.label = format!("missing, from {gap} m");
                (run.way, run.speed, run.turn) = (way, speed, turn);
                let reach = kind.reach(turn, way);
                run.start = [7.0 - gap - reach, FLOOR + 1.0, 8.0 + half + 0.1];
                // Its rear a metre past the wall's far face.
                run.rules.free = 7.5 + 1.0 + reach - run.start[0];
                run.rules.travel = run.rules.free;
                out.push(run);
            }
        }
    }
    out
}

fn level(height: f64) -> Floor {
    Arc::new(move |_, _| height)
}

pub(super) fn floor_and_wall() -> Vec<Run> {
    let mut out = Vec::new();
    for (x, label) in [(15, "wall in the chunk"), (18, "border before the wall")] {
        let face = f64::from(x) * 0.5;
        let scene = Arc::new(Scene::new(&walled(x), [[-2.0, 3.0, 1.0], [face + 4.0, 6.0, 7.0]]));
        let without = scene_without(&scene, &flat());
        let strike = Strike { beyond: Some(behind_wall(face)), ..Strike::of(wall_box(face)) };
        for kind in Kind::ALL {
            for speed in SPEEDS {
                let mut run = Run::new("3", label.to_owned(), kind, &scene);
                run.without = Arc::clone(&without);
                run.way = [1.0, 0.0, 0.0];
                run.speed = speed;
                run.turn = turned(kind, run.way);
                (run.gravity, run.friction, run.settle) = (true, 0.0, 30);
                let reach = kind.reach(run.turn, run.way);
                let up = kind.reach(run.turn, [0.0, 1.0, 0.0]);
                run.start = [face - 3.0 - reach, FLOOR + up, 4.0];
                run.rules = strike.rules();
                run.rules.travel = 5.0;
                run.rules.free = 3.0 - 0.05;
                run.rules.carried = Some((level(FLOOR), 3.0 - 0.05));
                out.push(run);
            }
        }
    }
    out
}

pub(super) fn floors() -> Vec<Run> {
    let blocks = Design::open(|_, y, _| if y == 7 { block() } else { None });
    let mut out = Vec::new();
    for (design, label) in [(flat(), "natural"), (blocks, "blocks")] {
        let scene = Arc::new(Scene::new(&design, [[0.0, 3.0, 1.0], [32.0, 6.0, 7.0]]));
        for kind in Kind::ALL {
            let mut run = Run::new("4", label.to_owned(), kind, &scene);
            run.way = [1.0, 0.0, 0.0];
            run.speed = 10.0;
            run.turn = turned(kind, run.way);
            (run.gravity, run.friction) = (true, 0.0);
            run.start = [4.0, FLOOR + kind.reach(run.turn, [0.0, 1.0, 0.0]), 4.0];
            run.rules.free = 24.0;
            run.rules.travel = 24.0;
            run.rules.carried = Some((level(FLOOR), 24.0));
            out.push(run);
        }
    }
    out
}

/// The height, in voxels, of the ground of case 5 whose slope changes at the chunk border at voxel 16.
fn profile(which: usize, x: f64) -> f64 {
    let t = 15.0_f64.to_radians().tan();
    let (before, past) = ((16.0 - x).max(0.0), (x - 16.0).max(0.0));
    BASE + match which {
        0 => t * past,
        1 => -t * before,
        2 => t * before,
        _ => -t * past,
    }
}

/// How much higher the ground of case 5's `label` is at `to` than at `from`, in metres along x.
pub(super) fn rise(label: &str, from: f64, to: f64) -> f64 {
    let which = PROFILES.iter().position(|&p| label.split(',').next() == Some(p)).expect("one of them");
    0.5 * (profile(which, 2.0 * to) - profile(which, 2.0 * from))
}

const PROFILES: [&str; 4] = ["level to 15 up", "15 up to level", "15 down to level", "level to 15 down"];

pub(super) fn slopes() -> Vec<Run> {
    let mut out = Vec::new();
    for (which, name) in PROFILES.iter().enumerate() {
        let design = Design::natural(move |x, _| profile(which, f64::from(x)), |_, _, _| None);
        let scene = Arc::new(Scene::new(&design, [[1.0, 1.0, 1.0], [15.0, 8.0, 11.0]]));
        for (z, across) in [(4.0, "across the border"), (8.0, "along the other border too")] {
            for kind in Kind::ALL {
                for speed in [6.0, 10.0] {
                    let mut run = Run::new("5", format!("{name}, {across}"), kind, &scene);
                    run.way = [1.0, 0.0, 0.0];
                    run.speed = speed;
                    run.turn = turned(kind, run.way);
                    (run.gravity, run.friction) = (true, 0.0);
                    // Set down level, as low as no part of it is in the ground.
                    let under = kind.surface(0.0, 0.01).into_iter().map(|p| {
                        let a = geom::axes(run.turn);
                        let p = add(add(mul(a[0], p[0]), mul(a[1], p[1])), mul(a[2], p[2]));
                        profile(which, (4.0 + p[0]) * 2.0) * 0.5 - p[1]
                    });
                    run.start = [4.0, under.fold(f64::MIN, f64::max), z];
                    run.rules.sunk = true;
                    run.rules.as_one = true;
                    run.rules.travel = 8.0;
                    run.to_the_end = true;
                    out.push(run);
                }
            }
        }
    }
    out
}

pub(super) fn tunnel() -> Vec<Run> {
    // Ground 12 m up, dug from 4 m to 7 m and from 2.5 m to 5.5 m across, all along x.
    let design = Design::natural(
        |_, _| 24.0,
        |_, y, z| if (8..14).contains(&y) && (5..11).contains(&z) { hole() } else { None },
    );
    let scene = Arc::new(Scene::new(&design, [[4.0, 3.0, 2.0], [10.0, 8.0, 6.0]]));
    let without = Arc::new(scene.meshes_without([-100.0, 6.999, 2.49], [100.0, 100.0, 5.51]));
    let roof = Obstacle::Block { low: [-100.0, 7.0, 2.5], high: [100.0, 12.0, 5.5] };
    let mut out = Vec::new();
    for kind in [Kind::Crate, Kind::Wheel] {
        for speed in SPEEDS {
            let mut run = Run::new("6", "up".to_owned(), kind, &scene);
            run.without = Arc::clone(&without);
            run.way = [0.0, 1.0, 0.0];
            run.speed = speed;
            run.turn = turned(kind, run.way);
            run.gravity = true;
            let up = kind.reach(run.turn, run.way);
            let height = if speed == 5.0 { 7.0 - 0.5 - up } else { 5.5 };
            run.start = [7.0, height, 4.0];
            run.rules = Strike::of(roof).rules();
            run.rules.travel = 7.0 - height - up + 2.0;
            run.rules.rest = true;
            run.rules.then_carried = Some(FLOOR);
            out.push(run);
        }
    }
    out
}

/// Natural ground 4.5 m up, cut away in front of x = 10 m down to 2 m, and under the lip on to x = 12 m up to 3.5 m.
pub(super) fn undercut() -> Vec<Run> {
    let design =
        Design::natural(|_, _| 9.0, |x, y, _| if y >= 4 && (x < 20 || (x < 24 && y < 7)) { hole() } else { None });
    let scene = Arc::new(Scene::new(&design, [[6.0, 1.0, 2.0], [14.0, 8.0, 6.0]]));
    let kind = Kind::Crate;
    let mut out = Vec::new();

    let mut run = Run::new("7", "a, dropped on the lip".to_owned(), kind, &scene);
    run.gravity = true;
    run.start = [11.0, 4.5 + 1.0 + 0.25, 4.0];
    run.rules = Rules { through: true, sunk: true, rest: true, then_carried: Some(4.5), ..Rules::default() };
    out.push(run);

    let lip = Obstacle::Block { low: [10.0, 3.5, -100.0], high: [12.0, 4.5, 100.0] };
    let without = Arc::new(scene.meshes_without([9.999, 3.499, -100.0], [12.001, 100.0, 100.0]));
    for speed in SPEEDS {
        for gap in [if speed == 5.0 { 0.5 } else { 1.0 }, 0.001] {
            let mut run = Run::new("7", format!("b, up from {gap} m"), kind, &scene);
            run.without = Arc::clone(&without);
            run.way = [0.0, 1.0, 0.0];
            run.speed = speed;
            run.gravity = true;
            run.start = [11.0, 3.5 - 0.25 - gap, 4.0];
            run.rules = Strike::of(lip).rules();
            run.rules.travel = gap + 2.0;
            out.push(run);
        }
    }

    let back = Obstacle::Block { low: [12.0, 2.0, -100.0], high: [14.0, 3.5, 100.0] };
    let mut run = Run::new("7", "c, in under the lip".to_owned(), kind, &scene);
    run.without = Arc::new(scene.meshes_without([11.999, 2.0, -100.0], [100.0, 3.5, 100.0]));
    run.way = [1.0, 0.0, 0.0];
    run.speed = 5.0;
    run.start = [9.0 - 0.25, 2.75, 4.0];
    run.rules = Strike::of(back).rules();
    run.rules.free = 12.0 - 0.05 - 9.0;
    run.rules.travel = run.rules.free + 2.0;
    out.push(run);
    out
}

pub(super) fn trunk() -> Vec<Run> {
    let mut scene = Scene::new(&flat(), [[-1.0, 3.0, 1.0], [14.0, 8.0, 7.0]]);
    let (centre, radius) = ([7.25, 4.0], 0.15);
    scene.trunks.push(Trunk { centre, radius, low: FLOOR, high: FLOOR + 3.0 });
    let scene = Arc::new(scene);
    let without = Arc::new(scene.chunks.clone());
    let obstacle = Obstacle::Trunk { centre, radius, low: FLOOR, high: FLOOR + 3.0 };
    let way = [1.0, 0.0, 0.0];
    let mut out = Vec::new();
    for kind in Kind::ALL {
        let turn = turned(kind, way);
        let mut base = Run::new("8", String::new(), kind, &scene);
        base.passes = true;
        base.without = Arc::clone(&without);
        let aim = [centre[0], FLOOR + 1.5, centre[1]];
        strikes(&mut out, &base, &Strike::of(obstacle), "at its middle, ", turn, aim, way);
        for speed in SPEEDS {
            for gap in GAPS {
                let mut run = base.clone();
                run.label = format!("missing, from {gap} m");
                (run.way, run.speed, run.turn) = (way, speed, turn);
                let reach = kind.reach(turn, way);
                let aside = radius + kind.reach(turn, [0.0, 0.0, 1.0]) + 0.1;
                run.start = [centre[0] - radius - gap - reach, FLOOR + 1.5, centre[1] + aside];
                run.rules.free = centre[0] + radius + 1.0 + reach - run.start[0];
                run.rules.travel = run.rules.free;
                out.push(run);
            }
        }
    }
    out
}

/// What stands round a shape of case 9.
#[derive(Clone, Copy, PartialEq)]
enum Setup {
    Alone,
    /// A wall a voxel thick on its +x side.
    Wall,
    /// A floor under it that ends where its voxel does, toward +x.
    Edge,
}

/// How far a strike of case 9 passes the wall or the floor beside its shape.
const CLEAR: f64 = 0.01;

/// The voxel of the shapes of case 9, and its low corner.
const AT: [i32; 3] = [14, 10, 8];
const CORNER: V = [7.0, 5.0, 4.0];

/// A car's body, going straight, turning or nodding, against a panel, a post, a slant and a rim: its middle's height at
/// theirs, with the obstacle before its middle, at 0.6 m of its 0.9 to a side, and 5 cm within its side.
pub(super) fn car() -> Vec<Run> {
    let east = Facing::of_turns(1).expect("a quarter");
    let part = |low: [f64; 3], high: [f64; 3]| Obstacle::Block {
        low: [0, 1, 2].map(|k| CORNER[k] + 0.5 * low[k] / 16.0),
        high: [0, 1, 2].map(|k| CORNER[k] + 0.5 * high[k] / 16.0),
    };
    let rim = |x: i32, y: i32, z: i32| if x >= AT[0] && y == AT[1] && (0..16).contains(&z) { block() } else { None };
    let single = |v: Voxel| Design::open(move |x, y, z| ([x, y, z] == AT).then_some(v));
    let kinds = [
        ("post", single(Voxel::square(POST).expect("fits")), part([5.0, 0.0, 5.0], [11.0, 16.0, 11.0])),
        (
            "panel",
            single(Voxel::new(PANEL, RampMode::Faced(east)).expect("fits")),
            part([14.0, 0.0, 0.0], [16.0, 16.0, 16.0]),
        ),
        (
            "slant",
            single(Voxel::new(SLANT, RampMode::Faced(east)).expect("fits")),
            Obstacle::Wedge { low: CORNER, edge: 0.5, axis: 0, up: true },
        ),
        ("rim", Design::open(rim), Obstacle::Block { low: [7.0, 5.0, 0.0], high: [16.0, 5.5, 8.0] }),
    ];
    let quarter = geom::about([0.0, 1.0, 0.0], std::f64::consts::FRAC_PI_2);
    let mut out = Vec::new();
    for (name, design, obstacle) in kinds {
        let scene = Arc::new(Scene::new(&design, [[1.0, 2.0, -2.0], [14.0, 9.0, 10.0]]));
        let without = scene_without(&scene, &Design::open(|_, _, _| None));
        let middle = obstacle.core(0.0).0;
        // Along z a panel is met end on: by its 6 cm.
        for (from, way, turn) in [("toward +x", [1.0, 0.0, 0.0], LEVEL), ("toward +z", [0.0, 0.0, 1.0], quarter)] {
            if name == "rim" && way[0] == 0.0 {
                continue;
            }
            let half = if way[0] == 0.0 {
                (if let Obstacle::Block { low, high } = obstacle { high[0] - low[0] } else { 0.5 }) / 2.0
            } else if name == "post" {
                0.09375
            } else {
                0.25
            };
            for (side, off) in [("middle", 0.0), ("side", 0.6), ("clipped", 0.9 + half - 0.05)] {
                for (moves, spin) in [
                    ("straight", [0.0; 3]),
                    ("turning", [0.0, 1.5, 0.0]),
                    ("turning back", [0.0, -1.5, 0.0]),
                    ("nodding", if way[0] == 0.0 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, -1.0] }),
                ] {
                    if name == "rim" && side != "middle" {
                        continue;
                    }
                    let mut base = Run::new("14", String::new(), Kind::Hull, &scene);
                    base.without = Arc::clone(&without);
                    // The rim is a floor's end: over it the car's middle may well go.
                    base.passes = name != "rim";
                    base.spin = spin;
                    let mut aim = [7.25, middle[1], 4.25];
                    if name == "panel" && way[0] == 0.0 {
                        aim[0] = middle[0];
                    }
                    if name == "rim" {
                        // Its underside 10 cm under the rim.
                        aim = [7.25, 5.5 - 0.1 + 0.6, 4.0];
                    }
                    let across = if way[0] == 0.0 { 0 } else { 2 };
                    aim[across] += off;
                    let strike = Strike { through: false, ..Strike::of(obstacle) };
                    strikes(&mut out, &base, &strike, &format!("{name}, {side}, {from}, {moves}, "), turn, aim, way);
                }
            }
        }
    }
    out
}

fn shaped(setup: Setup, shape: Option<Voxel>) -> Design {
    Design::open(move |x, y, z| {
        if [x, y, z] == AT {
            return shape;
        }
        match setup {
            Setup::Wall if x == AT[0] + 1 && (8..14).contains(&y) && (0..16).contains(&z) => block(),
            Setup::Edge if y == AT[1] - 1 && x <= AT[0] => block(),
            _ => None,
        }
    })
}

pub(super) fn shapes() -> Vec<Run> {
    // Facing +x: the panel against that side, the slant rising toward it.
    let east = Facing::of_turns(1).expect("a quarter");
    let thin = |low: [f64; 3], high: [f64; 3]| Obstacle::Block {
        low: [0, 1, 2].map(|k| CORNER[k] + 0.5 * low[k] / 16.0),
        high: [0, 1, 2].map(|k| CORNER[k] + 0.5 * high[k] / 16.0),
    };
    let kinds = [
        ("post", Voxel::square(POST).expect("fits"), thin([5.0, 0.0, 5.0], [11.0, 16.0, 11.0])),
        ("panel", Voxel::new(PANEL, RampMode::Faced(east)).expect("fits"), thin([14.0, 0.0, 0.0], [16.0, 16.0, 16.0])),
        (
            "slant",
            Voxel::new(SLANT, RampMode::Faced(east)).expect("fits"),
            Obstacle::Wedge { low: CORNER, edge: 0.5, axis: 0, up: true },
        ),
    ];
    let ways: [(&str, V); 5] = [
        ("toward +x", [1.0, 0.0, 0.0]),
        ("toward -x", [-1.0, 0.0, 0.0]),
        ("toward +z", [0.0, 0.0, 1.0]),
        ("toward -z", [0.0, 0.0, -1.0]),
        ("from above", [0.0, -1.0, 0.0]),
    ];
    let mut out = Vec::new();
    for (name, voxel, obstacle) in kinds {
        for (setup, stands) in [(Setup::Alone, "alone"), (Setup::Wall, "on a wall"), (Setup::Edge, "on an edge")] {
            let room = [[3.0, 4.0, 0.0], [11.0, 9.0, 9.0]];
            let scene = Arc::new(Scene::new(&shaped(setup, Some(voxel)), room));
            let without = scene_without(&scene, &shaped(setup, None));
            let strike = Strike::of(obstacle);
            for kind in [Kind::Crate, Kind::Wheel] {
                let mut base = Run::new("9", String::new(), kind, &scene);
                base.passes = true;
                base.without = Arc::clone(&without);
                for (from, way) in ways {
                    if setup == Setup::Wall && way[0] < 0.0 {
                        continue;
                    }
                    let mut turn = turned(kind, way);
                    // Down a wall the wheel's axle points at it, so that the wheel stays over the shape.
                    if setup == Setup::Wall && way[1] < 0.0 && kind == Kind::Wheel {
                        turn = y_onto([1.0, 0.0, 0.0]);
                    }
                    let mut aim = [CORNER[0] + 0.25, CORNER[1] + 0.25, CORNER[2] + 0.25];
                    let across = kind.reach(turn, [1.0, 0.0, 0.0]);
                    // A body going by the middle may pass beside the panel: flush with its side of the voxel.
                    if name == "panel" && way[0] == 0.0 {
                        aim[0] = CORNER[0] + 0.5 - across;
                    }
                    // A strike is of the shape alone: clear of the wall and of the floor. Touching them is the sliding
                    // runs' and case 3's to try.
                    if setup == Setup::Wall && way[0] == 0.0 {
                        aim[0] = aim[0].min(CORNER[0] + 0.5 - across - CLEAR);
                    }
                    if setup == Setup::Edge && way[1] == 0.0 {
                        aim[1] = CORNER[1] + kind.reach(turn, [0.0, 1.0, 0.0]) + CLEAR;
                    }
                    strikes(&mut out, &base, &strike, &format!("{name} {stands}, {from}, "), turn, aim, way);
                }
            }
            if setup == Setup::Wall && name != "slant" {
                for (from, way) in &ways[2..4] {
                    let mut base = Run::new("9", format!("{name} {stands}, sliding {from}"), Kind::Crate, &scene);
                    base.without = Arc::clone(&without);
                    let aim = [CORNER[0] + 0.25, CORNER[1] + 0.25, CORNER[2] + 0.25];
                    let mut run = strike.run(base, LEVEL, aim, *way, 5.0, 2.0);
                    run.rules.free = 2.0 - 0.05;
                    out.push(run);
                }
            }
        }
    }
    out
}

pub(super) fn doorway() -> Vec<Run> {
    let design = Design::natural(
        |_, _| BASE,
        |x, y, z| {
            let wall = (14..16).contains(&x) && (8..14).contains(&y) && (0..16).contains(&z);
            let door = (8..12).contains(&y) && (6..10).contains(&z);
            if wall && !door { block() } else { None }
        },
    );
    let scene = Arc::new(Scene::new(&design, [[-3.0, 3.0, 1.0], [13.0, 8.0, 7.0]]));
    let kind = Kind::Hull;
    [5.0, 20.0]
        .map(|speed| {
            let mut run = Run::new("10", "lengthwise".to_owned(), kind, &scene);
            run.way = [1.0, 0.0, 0.0];
            run.speed = speed;
            run.start = [7.0 - 5.0 - 2.2, FLOOR + 1.0, 4.0];
            run.rules.free = 8.0 + 2.2 - run.start[0];
            run.rules.travel = run.rules.free;
            run
        })
        .into()
}

pub(super) fn pit() -> Vec<Run> {
    let rise = 20.0_f64.to_radians().tan();
    // In voxels, 16 at the pit's middle.
    let slope = move |x: f64| 16.0 + rise * (x - 16.0);
    let design = Design::natural(
        move |x, _| slope(f64::from(x)),
        |x, y, z| if (13..19).contains(&x) && (5..11).contains(&z) && y >= 14 { hole() } else { None },
    );
    let scene = Arc::new(Scene::new(&design, [[5.0, 5.0, 2.0], [11.0, 11.0, 6.0]]));
    let mut run = Run::new("11", "let go".to_owned(), Kind::Crate, &scene);
    (run.gravity, run.friction) = (true, 0.0);
    run.start = [8.0, 0.5 * slope(19.0) + 2.0 + 0.25, 4.0];
    let line: Floor = Arc::new(move |x, _| 0.5 * slope(2.0 * x));
    run.rules = Rules { through: true, rest: true, rest_under: Some(line), ..Rules::default() };
    vec![run]
}
