//! One run of one body, and the six rules that judge it.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::geom::{Kind, LEVEL, Obstacle, Quat, V, add, dot, gap, mul, norm, sub, unit};
use super::judge::Judge;
use super::scene::{Scene, Triangles};
use super::*;

/// The far side of an obstacle, which a body's middle never gets past.
#[derive(Clone, Copy)]
pub(super) struct Beyond {
    pub(super) axis: usize,
    pub(super) up: bool,
    pub(super) plane: f64,
    /// Where the obstacle reaches across the other axes.
    pub(super) across: [V; 2],
}

impl Beyond {
    fn holds(&self, p: V) -> bool {
        let past = if self.up { p[self.axis] > self.plane } else { p[self.axis] < self.plane };
        past && (0..3).all(|k| k == self.axis || (p[k] > self.across[0][k] && p[k] < self.across[1][k]))
    }
}

pub(super) type Floor = Arc<dyn Fn(f64, f64) -> f64 + Send + Sync>;

/// What is asked of a run, rule by rule.
#[derive(Clone, Default)]
pub(super) struct Rules {
    /// 1. Never through.
    pub(super) through: bool,
    pub(super) beyond: Option<Beyond>,
    /// 2. Never sunk.
    pub(super) sunk: bool,
    /// 3. Met.
    pub(super) met: Option<Obstacle>,
    /// 4. Free, for so far along the way.
    pub(super) free: f64,
    /// 5. Carried, on this floor, for so far along the way.
    pub(super) carried: Option<(Floor, f64)>,
    /// 6. At rest within 5 s.
    pub(super) rest: bool,
    /// Carried on this floor from its rest on.
    pub(super) then_carried: Option<f64>,
    /// At rest under this height, told as rule 6.
    pub(super) rest_under: Option<Floor>,
    /// Against the same meshes as one.
    pub(super) as_one: bool,
    /// Ends once so far along the way, where nothing above ends it.
    pub(super) travel: f64,
}

#[derive(Clone)]
pub(super) struct Run {
    pub(super) case: &'static str,
    /// What tells this run from the others of its case, body, precision and speed.
    pub(super) label: String,
    pub(super) kind: Kind,
    pub(super) speed: f64,
    pub(super) way: V,
    pub(super) start: V,
    pub(super) turn: Quat,
    pub(super) gravity: bool,
    pub(super) friction: f64,
    /// Ticks at rest before it is sent.
    pub(super) settle: u32,
    pub(super) scene: Arc<Scene>,
    /// The meshes with the obstacle, or the floor, taken out.
    pub(super) without: Arc<BTreeMap<ChunkPos, Triangles>>,
    pub(super) rules: Rules,
}

impl Run {
    pub(super) fn new(case: &'static str, label: String, kind: Kind, scene: &Arc<Scene>) -> Self {
        Self {
            case,
            label,
            kind,
            speed: 0.0,
            way: [1.0, 0.0, 0.0],
            start: [0.0; 3],
            turn: LEVEL,
            gravity: false,
            friction: 0.5,
            settle: 0,
            scene: Arc::clone(scene),
            without: Arc::default(),
            rules: Rules::default(),
        }
    }

    pub(super) fn name(&self, double: bool) -> String {
        let precision = if double { "f64" } else { "f32" };
        format!("{}/{}/{precision}/{}/{}", self.case, self.kind.name(), self.speed, self.label)
    }
}

#[derive(Debug)]
pub(super) struct Failure {
    pub(super) step: u32,
    pub(super) rule: u8,
    pub(super) why: String,
}

fn rounded(p: V) -> String {
    format!("({:.3}, {:.3}, {:.3})", p[0], p[1], p[2])
}

/// Whether a place is in the solid: the ground, or a trunk.
fn solid(judge: &mut Judge<'_>, scene: &Scene, p: V) -> bool {
    judge.solid(p) || scene.trunks.iter().any(|t| t.holds(p))
}

/// The first place of the shrunk body that is in the solid.
fn sunk(judge: &mut Judge<'_>, scene: &Scene, kind: Kind, by: f64, surface: &[V], state: &State) -> Option<V> {
    let a = geom::axes(state.turn);
    let shrunk = |k: usize| {
        let mut dir = [0.0; 3];
        dir[k] = 1.0;
        kind.reach(state.turn, dir) - by
    };
    let half = [shrunk(0), shrunk(1), shrunk(2)];
    let near_trunk = scene
        .trunks
        .iter()
        .any(|t| (state.at[0] - t.centre[0]).hypot(state.at[2] - t.centre[1]) < norm(half) + t.radius + 0.1);
    if !near_trunk && judge.overlaps(sub(state.at, half), add(state.at, half)) == Some(false) {
        return None;
    }
    let placed = surface.iter().map(|&p| (0..3).fold(state.at, |out, k| add(out, mul(a[k], p[k]))));
    placed.into_iter().find(|&p| solid(judge, scene, p))
}

/// Whether a body's middle is well outside the room of its run, where the judge holds no ground.
fn left_the_scene(run: &Run, at: V) -> bool {
    let [low, high] = run.scene.room;
    (0..3).any(|k| at[k] < low[k] - 4.0 || at[k] > high[k] + 4.0)
}

/// How far the true body is in the solid: by how much a side it has to be made smaller to be clear of it.
fn depth(judge: &mut Judge<'_>, scene: &Scene, kind: Kind, state: &State) -> f64 {
    let (mut inside, mut clear) = (0.0, kind.half().into_iter().fold(f64::MAX, f64::min) - 0.005);
    for _ in 0..10 {
        let middle = f64::midpoint(inside, clear);
        match sunk(judge, scene, kind, middle, &kind.surface(middle, 0.05), state) {
            Some(_) => inside = middle,
            None => clear = middle,
        }
    }
    clear
}

/// A run that has failed rule 2, stepped on until the body of that rule is out: its greatest depth, the ticks from the
/// first step in the solid to the first out of it, and the speed there.
fn how_sunk(sim: &mut dyn Sim, judge: &mut Judge<'_>, run: &Run, per_tick: u32, sunk_for: u32) -> String {
    let surface = run.kind.surface(0.02, 0.05);
    let mut state = sim.state();
    let mut deepest = depth(judge, &run.scene, run.kind, &state);
    let mut steps = sunk_for;
    while steps < 150 * per_tick
        && !left_the_scene(run, state.at)
        && sunk(judge, &run.scene, run.kind, 0.02, &surface, &state).is_some()
    {
        sim.step();
        state = sim.state();
        steps += 1;
        if !left_the_scene(run, state.at) {
            deepest = deepest.max(depth(judge, &run.scene, run.kind, &state));
        }
    }
    let ticks = f64::from(steps) / f64::from(per_tick);
    let out = if left_the_scene(run, state.at) {
        "out of the scene after"
    } else if steps < 150 * per_tick {
        "out after"
    } else {
        "still in after"
    };
    format!("{:.1} cm deep at most, {out} {ticks:.1} ticks at {:.3} m/s", deepest * 100.0, norm(state.velocity))
}

/// On the flat stretch of case 5 before its slope: the largest upward speed, and the largest loss of speed along the way.
pub(super) fn on_the_flat(
    run: &Run,
    double: bool,
    options: Options,
    meshes: &BTreeMap<ChunkPos, Triangles>,
) -> [f64; 2] {
    let mut sim = build(run, double, options, meshes, false);
    sim.launch(mul(run.way, run.speed));
    let mut most = [0.0_f64; 2];
    for _ in 0..60 * options.substeps {
        sim.step();
        let now = sim.state();
        if now.at[0] + run.kind.reach(now.turn, run.way) >= SLOPE_FROM {
            break;
        }
        most = [most[0].max(now.velocity[1]), most[1].max(run.speed - dot(now.velocity, run.way))];
    }
    most
}

/// How far from where it met its obstacle a body has left it, in metres.
const OFF: f64 = 2.0;

/// Where the slope of case 5 begins, along x.
const SLOPE_FROM: f64 = 8.0;

/// The engine of a run in `options`, with the body in it.
fn build(
    run: &Run,
    double: bool,
    options: Options,
    meshes: &BTreeMap<ChunkPos, Triangles>,
    trunks: bool,
) -> Box<dyn Sim> {
    let mut sim = engine(double, options, run.friction, run.gravity);
    for mesh in meshes.values() {
        sim.mesh(mesh);
    }
    if trunks {
        for t in &run.scene.trunks {
            let centre = [t.centre[0], f64::midpoint(t.low, t.high), t.centre[1]];
            sim.trunk(centre, (t.high - t.low) / 2.0, t.radius);
        }
    }
    sim.body(run.kind, run.start, run.turn);
    sim
}

/// Runs and judges; `removed` runs on the meshes with the obstacle taken out. Each step's time, pose and speed goes to
/// `path`.
pub(super) fn judge(
    run: &Run,
    double: bool,
    options: Options,
    removed: bool,
    mut path: Option<&mut Vec<String>>,
) -> Result<(), Failure> {
    let rules = &run.rules;
    let meshes = if removed { &*run.without } else { &run.scene.chunks };
    let mut sim = build(run, double, options, meshes, !removed);
    let mut whole = rules.as_one.then(|| {
        let one: BTreeMap<_, _> = [(ChunkPos::new(0, 0, 0), run.scene.joined())].into();
        build(run, double, options, &one, true)
    });
    let per_tick = options.substeps;
    for _ in 0..run.settle * per_tick {
        sim.step();
        if let Some(one) = &mut whole {
            one.step();
        }
    }
    sim.launch(mul(run.way, run.speed));
    if let Some(one) = &mut whole {
        one.launch(mul(run.way, run.speed));
    }

    let mut judge = Judge::new(&run.scene.ground);
    let surface = run.kind.surface(0.02, 0.05);
    let way = if run.speed > 0.0 { unit(run.way) } else { [0.0; 3] };
    let second = 30 * per_tick;
    let from = sim.state();
    let mut last = from;
    let mut sunk_for = 0;
    let mut came_at = 0.0;
    let mut met_at = None;
    let mut met_where = [0.0; 3];
    // Rules 4 and 5 hold up to the first time the body is past their place, or has met the obstacle: it may come back.
    let (mut free_over, mut carried_over) = (false, false);
    let mut still_for = 0;
    let mut rested = false;
    for step in 1..=5 * second {
        sim.step();
        let now = sim.state();
        let fail = |rule: u8, why: String| Err(Failure { step, rule, why });
        let gone = sub(now.at, from.at);
        let along = dot(gone, way);
        let speed = dot(now.velocity, way);
        if let Some(path) = path.as_deref_mut() {
            path.push(format!(
                "step {step} t {:.4} at {} v {} turn ({:.3}, {:.3}, {:.3}, {:.3}){}",
                f64::from(step) / f64::from(second),
                rounded(now.at),
                rounded(now.velocity),
                now.turn[0],
                now.turn[1],
                now.turn[2],
                now.turn[3],
                if now.swept { " swept" } else { "" },
            ));
        }
        if left_the_scene(run, now.at) {
            return fail(0, format!("left the scene at {}, speed {}", rounded(now.at), rounded(now.velocity)));
        }
        if rules.through {
            let way_gone = sub(now.at, last.at);
            let parts = (norm(way_gone) / 0.01).ceil().max(1.0) as u32;
            for i in 1..=parts {
                let p = add(last.at, mul(way_gone, f64::from(i) / f64::from(parts)));
                if solid(&mut judge, &run.scene, p) {
                    return fail(1, format!("the middle is in the solid at {}", rounded(p)));
                }
                if rules.beyond.is_some_and(|b| b.holds(p)) {
                    return fail(1, format!("the middle is beyond the obstacle at {}", rounded(p)));
                }
            }
        }
        if rules.sunk {
            match sunk(&mut judge, &run.scene, run.kind, 0.02, &surface, &now) {
                Some(p) => {
                    if sunk_for == 0 {
                        came_at = norm(last.velocity);
                    }
                    sunk_for += 1;
                    if sunk_for > 3 {
                        let why = format!(
                            "sunk for {sunk_for} steps, {} in the solid, middle {}",
                            rounded(p),
                            rounded(now.at)
                        );
                        let how_far = how_sunk(sim.as_mut(), &mut judge, run, per_tick, sunk_for);
                        return fail(2, format!("{why}; came at {came_at:.3} m/s, {how_far}"));
                    }
                }
                None => sunk_for = 0,
            }
        }
        if let Some(obstacle) = &rules.met
            && met_at.is_none()
        {
            let before = dot(last.velocity, way);
            if before > 0.0 && speed <= 0.95 * before {
                (met_at, met_where) = (Some(step), now.at);
                let apart = gap(run.kind, now.at, now.turn, obstacle);
                if apart > 0.05 {
                    let why = format!(
                        "slowed {before:.3} to {speed:.3} m/s {apart:.3} m from the obstacle, at {}",
                        rounded(now.at)
                    );
                    return fail(3, why);
                }
            } else if along > rules.travel || step >= 2 * second {
                let apart = gap(run.kind, now.at, now.turn, obstacle);
                let why = format!(
                    "never slowed: {speed:.3} m/s at {} after {along:.3} m, {apart:.3} m apart",
                    rounded(now.at)
                );
                return fail(3, why);
            }
        }
        free_over |= along >= rules.free || met_at.is_some();
        if !free_over {
            let off = norm(sub(gone, mul(way, along)));
            if (speed - run.speed).abs() > 0.01 * run.speed || off >= 0.005 {
                let why = format!("after {along:.3} m speed {speed:.3} of {} and {off:.4} m off its line", run.speed);
                return fail(4, why);
            }
        }
        carried_over |= rules.carried.as_ref().is_some_and(|c| along >= c.1) || met_at.is_some();
        if let Some((floor, _)) = &rules.carried
            && !carried_over
        {
            let under = now.at[1] - run.kind.reach(now.turn, [0.0, -1.0, 0.0]);
            let over = under - floor(now.at[0], now.at[2]);
            if over.abs() > 0.01 {
                return fail(
                    5,
                    format!("underside {over:.4} m over the floor after {along:.3} m, at {}", rounded(now.at)),
                );
            }
        }
        if rules.rest {
            still_for = if norm(now.velocity) < 0.01 { still_for + 1 } else { 0 };
            if !rested && still_for >= second {
                rested = true;
                if let Some(line) = &rules.rest_under {
                    let top = line(now.at[0], now.at[2]);
                    if now.at[1] >= top {
                        return fail(6, format!("at rest with its middle at {}, not under {top:.3}", rounded(now.at)));
                    }
                }
            }
            if !rested && step == 5 * second {
                return fail(6, format!("not at rest after 5 s: {:.3} m/s at {}", norm(now.velocity), rounded(now.at)));
            }
        }
        if let Some(top) = rules.then_carried
            && rested
        {
            let over = now.at[1] - run.kind.reach(now.turn, [0.0, -1.0, 0.0]) - top;
            if over.abs() > 0.01 {
                return fail(5, format!("underside {over:.4} m over the floor at rest, at {}", rounded(now.at)));
            }
        }
        if let Some(one) = &mut whole {
            one.step();
            let other = one.state();
            if let Some(path) = path.as_deref_mut() {
                path.push(format!("   one {} v {}", rounded(other.at), rounded(other.velocity)));
            }
            let apart = norm(sub(now.at, other.at));
            let (a, b) = (norm(now.velocity), norm(other.velocity));
            if apart > 0.01 || (a - b).abs() > 0.02 * b {
                let why =
                    format!("{apart:.4} m from the one mesh's, {a:.3} m/s for its {b:.3}, at {}", rounded(now.at));
                return fail(7, why);
            }
        }
        last = now;
        let ended = if rules.met.is_some() {
            // A strike is over a second after it, or once the body is well off from where it was.
            met_at.is_some_and(|met| {
                if rules.rest { rested } else { step >= met + second || norm(sub(now.at, met_where)) >= OFF }
            })
        } else if rules.rest {
            rested && still_for >= 2 * second
        } else {
            along >= rules.travel || (rules.free == 0.0 && step >= 3 * second)
        };
        if ended {
            return Ok(());
        }
    }
    if rules.met.is_none() && !rules.rest && last.at[0] - from.at[0] < rules.travel {
        let why = format!("never got {} m along: at {}", rules.travel, rounded(last.at));
        return Err(Failure { step: 5 * second, rule: 4, why });
    }
    if rules.rest && !rested {
        return Err(Failure { step: 5 * second, rule: 6, why: "never at rest".to_owned() });
    }
    Ok(())
}
