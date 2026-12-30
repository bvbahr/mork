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
fn sunk(judge: &mut Judge<'_>, scene: &Scene, kind: Kind, surface: &[V], state: &State) -> Option<V> {
    let a = geom::axes(state.turn);
    let shrunk = |k: usize| {
        let mut dir = [0.0; 3];
        dir[k] = 1.0;
        kind.reach(state.turn, dir) - 0.02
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
    let mut met_at = None;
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
                "step {step} t {:.4} at {} v {} turn ({:.3}, {:.3}, {:.3}, {:.3})",
                f64::from(step) / f64::from(second),
                rounded(now.at),
                rounded(now.velocity),
                now.turn[0],
                now.turn[1],
                now.turn[2],
                now.turn[3],
            ));
        }
        let [low, high] = run.scene.room;
        if (0..3).any(|k| now.at[k] < low[k] - 4.0 || now.at[k] > high[k] + 4.0) {
            // Thrown off what it struck, it has nothing left to be judged by.
            if met_at.is_some() && !rules.rest {
                return Ok(());
            }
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
            match sunk(&mut judge, &run.scene, run.kind, &surface, &now) {
                Some(p) => {
                    sunk_for += 1;
                    if sunk_for > 3 {
                        let why = format!(
                            "sunk for {sunk_for} steps, {} in the solid, middle {}",
                            rounded(p),
                            rounded(now.at)
                        );
                        return fail(2, why);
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
                met_at = Some(step);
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
            met_at.is_some_and(|met| if rules.rest { rested } else { step >= met + second })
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
