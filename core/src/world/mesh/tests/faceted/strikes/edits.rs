//! Cases 12 and 13: the ground, or a trunk, changes by a resting crate. The meshes of the chunks an edit touches, and of
//! those beside them, go to the colliders they had by `set_shape`.

use std::collections::BTreeMap;
use std::f64::consts::FRAC_PI_3;

use super::geom::{Kind, LEVEL, V, norm, sub};
use super::scene::{Design, Scene};
use super::*;

const AT_REST: f64 = 0.01;
/// A second of ticks.
const SECOND: u32 = 30;
/// The crate's middle when it lies on the floor, 4 m up.
const LYING: V = [7.75, 4.25, 4.25];
const ROOM: [V; 2] = [[5.0, 2.0, 2.0], [11.0, 7.0, 7.0]];

/// A world with a crate, its colliders by the chunk they draw.
struct World {
    sim: Box<dyn Sim>,
    chunks: BTreeMap<ChunkPos, usize>,
    options: Options,
}

impl World {
    fn new(double: bool, options: Options, scene: &Scene, at: V, turn: Quat) -> Self {
        let mut sim = engine(double, options, 0.5, true);
        let chunks = scene.chunks.iter().map(|(&c, mesh)| (c, sim.mesh(mesh))).collect();
        sim.body(Kind::Crate, at, turn);
        Self { sim, chunks, options }
    }

    fn tick(&mut self) -> State {
        for _ in 0..self.options.substeps {
            self.sim.step();
        }
        self.sim.state()
    }

    /// Ticks until the crate has slept for a second.
    fn until_dozing(&mut self) -> Result<State, String> {
        let mut asleep = 0;
        for _ in 0..20 * SECOND {
            let now = self.tick();
            asleep = if now.sleeping { asleep + 1 } else { 0 };
            if asleep == SECOND {
                return Ok(now);
            }
        }
        Err("never asleep".to_owned())
    }

    /// The meshes of `after` for the chunks of `voxels`, and those beside them, to the colliders they had.
    fn edit(&mut self, after: &Scene, voxels: [[i32; 2]; 3]) {
        let chunk = |v: i32| v.div_euclid(16);
        let near = |c: i32, [low, high]: [i32; 2]| (chunk(low) - 1..=chunk(high - 1) + 1).contains(&c);
        let touched = |c: &ChunkPos| near(c.x, voxels[0]) && near(c.y, voxels[1]) && near(c.z, voxels[2]);
        for (c, mesh) in after.chunks.iter().filter(|(c, _)| touched(c)) {
            if let Some(&id) = self.chunks.get(c) {
                self.sim.reshape(id, mesh);
            } else {
                self.chunks.insert(*c, self.sim.mesh(mesh));
            }
        }
        let emptied: Vec<ChunkPos> = self.chunks.keys().filter(|c| !after.chunks.contains_key(c)).copied().collect();
        for c in emptied {
            self.sim.remove(self.chunks.remove(&c).expect("held"));
        }
    }

    /// Ticks until the crate is slower than 1 cm/s for a second, within 5 s.
    fn rest(&mut self) -> Result<State, String> {
        let mut still = 0;
        for _ in 0..5 * SECOND {
            let now = self.tick();
            still = if norm(now.velocity) < AT_REST { still + 1 } else { 0 };
            if still == SECOND {
                return Ok(now);
            }
        }
        Err(format!("not at rest after 5 s, at {:?}", self.sim.state().at))
    }
}

/// How far the crate is tilted from lying on a face, in degrees.
fn tilt(q: Quat) -> f64 {
    let up = geom::axes(q).map(|a| a[1].abs()).into_iter().fold(0.0, f64::max);
    up.min(1.0).acos().to_degrees()
}

fn lies_on(state: &State, floor: f64) -> Result<(), String> {
    let under = state.at[1] - Kind::Crate.reach(state.turn, [0.0, -1.0, 0.0]);
    if (under - floor).abs() > 0.01 {
        return Err(format!("at rest with its underside at {under:.3}, the floor at {floor}"));
    }
    Ok(())
}

fn flat(voxel: impl Fn(i32, i32, i32) -> Option<Voxel> + Sync + Send + 'static) -> Scene {
    Scene::new(&Design::natural(|_, _| 8.0, voxel), ROOM)
}

fn placed(at: [i32; 3]) -> Scene {
    flat(move |x, y, z| ([x, y, z] == at).then(|| Voxel::new(WALL, RampMode::Off).expect("fits")))
}

/// 12 a: three voxels each way dug from under the middle of the crate.
fn dug_under(double: bool, options: Options) -> Result<String, String> {
    let dug = [[14, 17], [5, 8], [7, 10]];
    let after = flat(move |x, y, z| {
        let inside = [x, y, z].iter().zip(dug).all(|(v, [low, high])| (low..high).contains(v));
        inside.then(|| Voxel::new(AIR, RampMode::Off).expect("fits"))
    });
    let mut world = World::new(double, options, &flat(|_, _, _| None), LYING, LEVEL);
    let before = world.until_dozing()?;
    world.edit(&after, dug);
    world.tick();
    let fallen = before.at[1] - world.tick().at[1];
    if fallen <= 0.001 {
        return Err(format!("down only {fallen:.4} m in 2 ticks"));
    }
    lies_on(&world.rest()?, 2.5)?;
    Ok(format!("down {fallen:.4} m in 2 ticks"))
}

/// 12 b: a voxel placed 1 m beside the crate.
fn placed_beside(double: bool, options: Options) -> Result<String, String> {
    let mut world = World::new(double, options, &flat(|_, _, _| None), LYING, LEVEL);
    let before = world.until_dozing()?;
    world.edit(&placed([18, 8, 8]), [[18, 19], [8, 9], [8, 9]]);
    let mut most = 0.0_f64;
    for _ in 0..2 * SECOND {
        most = most.max(norm(sub(world.tick().at, before.at)));
    }
    if most >= 0.001 {
        return Err(format!("moved {most:.6} m"));
    }
    Ok(format!("moved {most:.5} m"))
}

/// 12 c: the trunk goes that the crate leans on. It stands on an edge, turned 60° over it toward the trunk, so that its
/// faces are 30° and 60° from level: less than 45° over, a cube falls back of itself.
fn trunk_gone(double: bool, options: Options) -> Result<String, String> {
    let (edge, z) = (7.0, LYING[2]);
    let turn = geom::about([0.0, 0.0, 1.0], -FRAC_PI_3);
    let (sin, cos) = FRAC_PI_3.sin_cos();
    let at = [edge + 0.25 * (sin - cos), 4.0 + 0.25 * (sin + cos), z];
    let reach = Kind::Crate.reach(turn, [1.0, 0.0, 0.0]);
    let scene = flat(|_, _, _| None);
    let mut world = World::new(double, options, &scene, at, turn);
    let trunk = world.sim.trunk([at[0] + reach + 0.15 + 0.001, 5.5, z], 1.5, 0.15);
    let before = world.until_dozing()?;
    let leans = tilt(before.turn);
    if leans < 25.0 {
        return Err(format!("does not lean: {leans:.1}° from a face"));
    }
    world.sim.remove(trunk);
    let mut moved = 0.0_f64;
    for _ in 0..5 {
        moved = moved.max(norm(sub(world.tick().at, before.at)));
    }
    if moved <= 0.001 {
        return Err(format!("moved only {moved:.4} m in 5 ticks"));
    }
    let after = world.rest()?;
    if tilt(after.turn) > 1.0 {
        return Err(format!("at rest {:.1}° from a face", tilt(after.turn)));
    }
    lies_on(&after, 4.0)?;
    Ok(format!("leaned {leans:.1}°, moved {moved:.4} m in 5 ticks"))
}

/// 13: a voxel placed into the crate, off its middle. Told only.
fn placed_into(double: bool, options: Options) -> Result<String, String> {
    let at = [7.9, LYING[1], 4.35];
    let mut world = World::new(double, options, &flat(|_, _, _| None), at, LEVEL);
    let before = world.until_dozing()?;
    world.edit(&placed([15, 8, 8]), [[15, 16], [8, 9], [8, 9]]);
    let (mut fastest, mut woke, mut now) = (0.0_f64, false, before);
    for _ in 0..2 * SECOND {
        now = world.tick();
        fastest = fastest.max(norm(now.velocity));
        woke |= !now.sleeping;
    }
    let gone = sub(now.at, before.at);
    Ok(format!(
        "{}, gone ({:.5}, {:.5}, {:.5}) m after 2 s, at most {fastest:.5} m/s, {:.5} m/s at the end",
        if woke { "woke" } else { "slept on" },
        gone[0],
        gone[1],
        gone[2],
        norm(now.velocity)
    ))
}

pub(super) fn print(options: Options) {
    type Case = fn(bool, Options) -> Result<String, String>;
    let cases: [(u32, &str, Case); 4] = [
        (12, "dug under", dug_under),
        (12, "a voxel beside", placed_beside),
        (12, "the trunk goes", trunk_gone),
        (13, "a voxel into it, told only", placed_into),
    ];
    let told = over_threads(cases.len() * 2, |i| cases[i / 2].2(i % 2 == 1, options));
    println!("\ncases 12 and 13, a crate at rest: case | what | precision | verdict");
    for (i, verdict) in told.iter().enumerate() {
        let (case, what, _) = cases[i / 2];
        let precision = if i % 2 == 1 { "f64" } else { "f32" };
        let verdict = match verdict {
            Ok(told) => format!("right: {told}"),
            Err(why) => format!("WRONG: {why}"),
        };
        println!("{case} | {what} | {precision} | {verdict}");
    }
}
