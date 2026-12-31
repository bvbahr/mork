//! Two cars meet: five ways, four closing speeds and four places, 80 groups of starts, in Jolt in 64 bits with 32
//! beside. The car is the loads test's, on our springs and tyres; `meet_judge` judges every step.
//!
//! `cargo test --release -p mork-core --lib strikes::meetings::judge_judges -- --ignored --nocapture` shows the judge
//! on level ground with its three planted faults and without. `... strikes::meetings::groups` runs the groups:
//! `MEET_STARTS=<n>` starts of each (1), `MEET_PRECISION=f32` or `f64` one precision alone,
//! `MEET_ONLY=<way>[,<m/s>[,<place>]]` some groups, `MEET_START=<k>` with one group one start alone, and `MEET_WATCH_CHECK=1` runs
//! each meeting once more unwatched and compares the bits.
//!
//! What the text leaves open, and is chosen here:
//! - head-on, both at half the closing speed; half overlapped the same, the second half a width to the side;
//! - from the side, the first at the closing speed, the second crossing at 5 m/s;
//! - from behind, the second at 5 m/s, the first at that and the closing speed;
//! - into a parked car, nose to nose, the parked one on its treads;
//! - on the slope the cars drive along the contour, but for the one that strikes from the side, which comes up it;
//! - the cars stand on their wheels for 2 s before a start runs;
//! - each start draws where in a tick's way the hulls touch, and up to 10 cm to either side;
//! - the drive is cut a tick before the hulls would touch: the wheel then rolls free along and still grips across.
//!   A parked car stays parked.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use jolt_probe::Ground as Shared;

use super::geom::{self, Quat, V, add, cross, dot, mul, norm, sub, unit};
use super::jolt_loads::{Loaded, loaded};
use super::judge::Held;
use super::loads::Many;
use super::meet_judge::{Car, Referee, Rule, STEP, Verdict, way};
use super::scene::{Triangles, under};
use super::*;

/// The steps a start runs before its hulls touch, without the part of a tick drawn.
const RUN_UP: usize = 45;
/// How long a meeting is watched after contact: 20 s.
const WATCHED: usize = 1800;
/// The steps the cars stand on their wheels before a start runs: a parked car has long been parked.
const SETTLE: usize = 180;
/// A car's middle over flat ground on its springs at rest.
const RIDE: f64 = 0.89;
/// The second car's speed where it crosses or is run into from behind.
const ROLLS: f64 = 5.0;
const SEED: u64 = 0x6d65_6574_2026_1231;
/// How many draws a start may take.
const DRAWS: u32 = 100;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Way {
    HeadOn,
    Half,
    Side,
    Behind,
    Parked,
}

impl Way {
    const ALL: [Self; 5] = [Self::HeadOn, Self::Half, Self::Side, Self::Behind, Self::Parked];

    fn name(self) -> &'static str {
        match self {
            Self::HeadOn => "head-on",
            Self::Half => "half",
            Self::Side => "side",
            Self::Behind => "behind",
            Self::Parked => "parked",
        }
    }
}

const SPEEDS: [u32; 4] = [10, 20, 30, 40];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Place {
    Calm,
    Slope,
    Wall,
    Far,
    /// Not of the groups: where the judge is judged.
    Level,
}

impl Place {
    const GROUPS: [Self; 4] = [Self::Calm, Self::Slope, Self::Wall, Self::Far];

    fn name(self) -> &'static str {
        match self {
            Self::Calm => "calm",
            Self::Slope => "slope",
            Self::Wall => "wall",
            Self::Far => "8 km",
            Self::Level => "level",
        }
    }

    fn far(self) -> f64 {
        if self == Self::Far { 8000.0 } else { 0.0 }
    }
}

/// The grounds the places stand on.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Terrain {
    Calm,
    Slope,
    /// The same slope for a car struck from the side: the striker comes up it, the struck one crosses along the contour.
    SlopeAcross,
    /// A house wall along x, beside the cars.
    WallAlong,
    /// A house wall along z, beyond the car that is struck from the side.
    WallAcross,
    Level,
}

fn land_of(way: Way, place: Place) -> Terrain {
    match place {
        Place::Calm | Place::Far => Terrain::Calm,
        Place::Slope if way == Way::Side => Terrain::SlopeAcross,
        Place::Slope => Terrain::Slope,
        Place::Wall if way == Way::Side => Terrain::WallAcross,
        Place::Wall => Terrain::WallAlong,
        Place::Level => Terrain::Level,
    }
}

/// The ground's height in metres under all of them.
const FLOOR: f64 = 4.0;
/// The slope's rise a metre along z: 8 degrees.
const RISE: f64 = 0.140_540_834_702_391_5;
/// The house wall's near face, half a metre thick and three high.
const ALONG: f64 = 1.5;
const ACROSS: f64 = 2.5;

/// One ground, as the judge knows it.
#[derive(Clone, Copy)]
pub(super) struct Site {
    land: Terrain,
}

impl Site {
    pub(super) fn height(self, x: f64, z: f64) -> f64 {
        let tau = std::f64::consts::TAU;
        match self.land {
            // Rolling a few centimetres.
            Terrain::Calm => FLOOR + 0.04 * (tau * x / 23.0).sin() + 0.03 * (tau * z / 17.0 + 1.0).sin(),
            Terrain::Slope | Terrain::SlopeAcross => FLOOR + RISE * z,
            _ => FLOOR,
        }
    }

    /// How far over the ground anything solid reaches.
    pub(super) fn above(self) -> f64 {
        match self.land {
            Terrain::WallAlong | Terrain::WallAcross => 3.5,
            _ => 0.3,
        }
    }

    /// The way the surface at `p` faces: the ground's, or a wall's near face.
    pub(super) fn normal(self, p: V) -> V {
        if p[1] > self.height(p[0], p[2]) + 0.1 {
            match self.land {
                Terrain::WallAlong if p[2] > ALONG - 0.1 => return [0.0, 0.0, -1.0],
                Terrain::WallAcross if p[0] > ACROSS - 0.1 => return [-1.0, 0.0, 0.0],
                _ => {}
            }
        }
        let by = 0.25;
        let dx = (self.height(p[0] + by, p[2]) - self.height(p[0] - by, p[2])) / (2.0 * by);
        let dz = (self.height(p[0], p[2] + by) - self.height(p[0], p[2] - by)) / (2.0 * by);
        unit([-dx, 1.0, -dz])
    }

    pub(super) fn clear_of_wall(self, p: V) -> bool {
        match self.land {
            Terrain::WallAlong => p[2] < ALONG - 0.1,
            Terrain::WallAcross => p[0] < ACROSS - 0.1,
            _ => true,
        }
    }

    /// Whether the place is past the wall's far face, below its top.
    pub(super) fn beyond_wall(self, p: V) -> bool {
        p[1] < FLOOR + 3.0
            && match self.land {
                Terrain::WallAlong => p[2] > ALONG + 0.5,
                Terrain::WallAcross => p[0] > ACROSS + 0.5,
                _ => false,
            }
    }

    /// The ground's reach along x and z, in metres: further than a car gets in 20 s.
    /// Whether the place is over ground that was built.
    fn built_at(self, p: V) -> bool {
        let [xs, zs] = self.reach();
        (xs[0] + 8.0..xs[1] - 8.0).contains(&p[0]) && (zs[0] + 8.0..zs[1] - 8.0).contains(&p[2])
    }

    fn reach(self) -> [[f64; 2]; 2] {
        match self.land {
            Terrain::Slope => [[-96.0, 560.0], [-320.0, 96.0]],
            Terrain::SlopeAcross => [[-192.0, 96.0], [-320.0, 224.0]],
            Terrain::WallAcross => [[-96.0, 32.0], [-160.0, 256.0]],
            _ => [[-96.0, 560.0], [-96.0, 128.0]],
        }
    }
}

/// A site with its drawn surface and its ground.
struct Built {
    site: Site,
    held: Held,
    /// Each chunk's mesh, told from the chunk's own corner, and that corner.
    parts: Vec<(Triangles, V)>,
}

fn build(land: Terrain) -> Built {
    let site = Site { land };
    let voxels = |m: f64| m * 2.0;
    let height = |x: i32, z: i32| voxels(site.height(f64::from(x) * 0.5, f64::from(z) * 0.5));
    let depth = |x, y, z| under(height(x, z), y);
    let wall = move |x: i32, y: i32, z: i32| {
        let base = (FLOOR * 2.0) as i32;
        let there = match land {
            Terrain::WallAlong => z == (ALONG * 2.0) as i32,
            Terrain::WallAcross => x == (ACROSS * 2.0) as i32,
            _ => false,
        };
        (there && (base..base + 6).contains(&y)).then(|| Voxel::new(WALL, RampMode::Off).expect("fits"))
    };
    let block = |_, _, _| GRASS;
    let chunks = Land::new(&depth, &block, &wall);
    let [xs, zs] = site.reach().map(|r| r.map(|m| (m / 8.0).floor() as i32));
    let mut wanted = Vec::new();
    for x in xs[0]..xs[1] {
        for z in zs[0]..zs[1] {
            let corners: Vec<f64> = (0..=4)
                .flat_map(|i| (0..=4).map(move |k| (i, k)))
                .map(|(i, k)| {
                    site.height((f64::from(x) + f64::from(i) / 4.0) * 8.0, (f64::from(z) + f64::from(k) / 4.0) * 8.0)
                })
                .collect();
            let low = corners.iter().copied().fold(f64::MAX, f64::min) - 0.6;
            let high = corners.iter().copied().fold(f64::MIN, f64::max) + site.above() + 0.3;
            for y in (low / 8.0).floor() as i32..=(high / 8.0).floor() as i32 {
                wanted.push(ChunkPos::new(x, y, z));
            }
        }
    }
    let beside: BTreeSet<(i32, i32, i32)> = wanted
        .iter()
        .flat_map(|c| (0..27).map(move |n| (c.x + n % 3 - 1, c.y + n / 3 % 3 - 1, c.z + n / 9 - 1)))
        .collect();
    let held = Held(
        beside
            .iter()
            .map(|&(x, y, z)| (ChunkPos::new(x, y, z), chunks.chunk(ChunkPos::new(x, y, z)).ground.clone()))
            .collect(),
    );
    let drawn = chunks.mesh(&wanted, 0);
    let parts = drawn
        .per_chunk
        .iter()
        .filter_map(|(at, quads)| {
            let mut mesh = Triangles::of(world_triangles(*at, quads).into_iter());
            let corner = [f64::from(at.x) * 8.0, f64::from(at.y) * 8.0, f64::from(at.z) * 8.0];
            mesh.points.iter_mut().for_each(|p| *p = sub(*p, corner));
            (!mesh.indices.is_empty()).then_some((mesh, corner))
        })
        .collect::<Vec<_>>();
    Built { site, held, parts }
}

fn settings() -> Options {
    Options {
        jolt: true,
        seen: true,
        one_body: true,
        swept_all: true,
        slop: Some(0.005),
        parted: Some(false),
        substeps: 3,
        ..STOCK
    }
}

/// A ground as Jolt holds it for one precision, `far` from the origin along x and z.
fn shared(built: &Built, double: bool, far: f64) -> Shared {
    let parts = built.parts.iter().map(|(mesh, at)| (mesh, add(*at, [far, 0.0, far])));
    Loaded::ground_of(double, settings(), parts)
}

/// Everything a meeting stands on.
struct Ground {
    built: BTreeMap<Terrain, Built>,
    shared: BTreeMap<(Terrain, bool, bool), Shared>,
}

impl Ground {
    fn new(wanted: &[(Way, Place, bool)]) -> Self {
        let lands: BTreeSet<Terrain> = wanted.iter().map(|&(way, place, _)| land_of(way, place)).collect();
        let lands: Vec<Terrain> = lands.into_iter().collect();
        let built: BTreeMap<Terrain, Built> =
            over_threads(lands.len(), |i| (lands[i], build(lands[i]))).into_iter().collect();
        let mut shared_ = BTreeMap::new();
        for &(way, place, double) in wanted {
            let land = land_of(way, place);
            let key = (land, double, place == Place::Far);
            shared_.entry(key).or_insert_with(|| shared(&built[&land], double, place.far()));
        }
        Self { built, shared: shared_ }
    }
}

#[derive(Clone, Copy)]
struct Group {
    way: Way,
    speed: u32,
    place: Place,
}

impl Group {
    fn all() -> Vec<Self> {
        let mut out = Vec::new();
        for way in Way::ALL {
            for speed in SPEEDS {
                for place in Place::GROUPS {
                    out.push(Self { way, speed, place });
                }
            }
        }
        out
    }

    fn name(self) -> String {
        format!("{} {} m/s {}", self.way.name(), self.speed, self.place.name())
    }

    /// The seed of one draw of one start.
    fn seed(self, start: u32, draw: u32) -> u64 {
        let key = (self.way as u64) << 48
            | u64::from(self.speed) << 40
            | (self.place as u64) << 32
            | u64::from(start) << 16
            | u64::from(draw);
        mix(SEED ^ key)
    }
}

/// `SplitMix64`.
fn mix(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// A share of one, of the seed's `k`th number.
fn share(seed: u64, k: u64) -> f64 {
    (mix(seed.wrapping_add(k.wrapping_mul(0x2545_f491_4f6c_dd1d))) >> 11) as f64 / (1u64 << 53) as f64
}

/// One car of a start: where it begins, how it is turned, how it moves, and whether it is parked.
#[derive(Clone, Copy)]
struct Begin {
    at: V,
    turn: Quat,
    velocity: V,
    /// The speed it is asked for; `None` parked.
    speed: Option<f64>,
}

#[derive(Clone, Copy)]
struct Start {
    cars: [Begin; 2],
    /// Where in a tick's way the hulls touch, and how far to the side, m.
    phase: f64,
    aside: f64,
    /// How far the second's middle is to the side of the first's way of closing, m, as drawn.
    lateral: f64,
}

fn times(a: Quat, b: Quat) -> Quat {
    let ([ax, ay, az, aw], [bx, by, bz, bw]) = (a, b);
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// How far to the side of the way they close the second's middle is from the first's.
fn lateral(a: V, b: V, va: V, vb: V) -> f64 {
    cross(sub(b, a), flat(sub(va, vb)))[1]
}

fn flat(v: V) -> V {
    unit([v[0], 0.0, v[2]])
}

/// Where a start misses its overlap alone, the first car is set over by what it missed, once, and the start judged
/// again: a slope draws every car downhill as far as its springs and tyres give. How far, m.
fn aim(site: Site, start: &mut Start, alone: &Alone) -> f64 {
    let off = alone.lateral - start.lateral;
    let across = [-alone.closing[2], 0.0, alone.closing[0]];
    let car = &mut start.cars[0];
    let to = add(car.at, mul(across, off));
    car.at = [to[0], to[1] + site.height(to[0], to[2]) - site.height(car.at[0], car.at[2]), to[2]];
    off
}

fn start(group: Group, site: Site, seed: u64) -> Start {
    let v = f64::from(group.speed);
    let phase = share(seed, 0);
    let aside = 0.2 * share(seed, 1) - 0.1;
    let (long, wide) = (2.2, 0.9);
    // Where each is as the hulls touch, its way and its speed.
    let east = [1.0, 0.0];
    let west = [-1.0, 0.0];
    let ((pa, wa, sa), (pb, wb, sb), parked) = match group.way {
        Way::HeadOn => (([-long, 0.0], east, v / 2.0), ([long, aside], west, v / 2.0), false),
        // Away from the wall, which stands towards +z.
        Way::Half => (([-long, 0.0], east, v / 2.0), ([long, -wide + aside], west, v / 2.0), false),
        Way::Side => (([-long, 0.0], east, v), ([wide, aside], [0.0, 1.0], ROLLS), false),
        Way::Behind => (([-long, 0.0], east, v + ROLLS), ([long, aside], east, ROLLS), false),
        Way::Parked => (([-long, 0.0], east, v), ([long, aside], west, 0.0), true),
    };
    // On the slope a car struck from the side crosses along the contour, so that no drive climbs at the 5 m/s it has to
    // hold within 5 %: the striker comes up the slope instead.
    let turned = |p: [f64; 2]| if site.land == Terrain::SlopeAcross { [-p[1], p[0]] } else { p };
    let (pa, wa, pb, wb) = (turned(pa), turned(wa), turned(pb), turned(wb));
    let lead = (RUN_UP as f64 + 3.0 * phase) * STEP;
    let begin = |p: [f64; 2], way: [f64; 2], speed: f64, parked: bool| {
        let at = [p[0] - way[0] * speed * lead, 0.0, p[1] - way[1] * speed * lead];
        let normal = site.normal([at[0], site.height(at[0], at[2]), at[2]]);
        let yaw = (-way[1]).atan2(way[0]);
        let turn = times(geom::y_onto(normal), geom::about([0.0, 1.0, 0.0], yaw));
        let ahead = geom::axes(turn)[0];
        let at = add([at[0], site.height(at[0], at[2]), at[2]], mul(normal, RIDE));
        Begin { at, turn, velocity: mul(ahead, speed), speed: (!parked).then_some(speed) }
    };
    let cars = [begin(pa, wa, sa, false), begin(pb, wb, sb, parked)];
    let velocity = |way: [f64; 2], speed: f64| [way[0] * speed, 0.0, way[1] * speed];
    let touch = |p: [f64; 2]| [p[0], 0.0, p[1]];
    let lateral = lateral(touch(pa), touch(pb), velocity(wa, sa), velocity(wb, sb));
    Start { cars, phase, aside, lateral }
}

#[derive(Clone, Copy, PartialEq)]
enum Fault {
    None,
    /// The hull of the second car left out of it.
    NoHull,
    /// The first car moved by a metre between two steps.
    Moved,
    /// 5 % of speed added to the first car long after contact.
    Sped,
}

impl Fault {
    fn name(self) -> &'static str {
        match self {
            Self::None => "no fault",
            Self::NoHull => "second car's hull left out",
            Self::Moved => "first car moved 1 m",
            Self::Sped => "first car 5 % faster",
        }
    }
}

/// A world with the site's ground and the cars `which` of the start.
fn world(shared: &Shared, double: bool, far: f64, start: &Start, which: &[usize], left_out: bool) -> Loaded {
    let mut world = loaded(double, settings());
    world.share(shared);
    world.seal();
    for &c in which {
        let car = start.cars[c];
        world.car(add(car.at, [far, 0.0, far]), car.turn, left_out && c == 1);
    }
    for _ in 0..SETTLE {
        world.wheels();
        world.step();
    }
    for (i, &c) in which.iter().enumerate() {
        let car = start.cars[c];
        if let Some(speed) = car.speed {
            world.go(i, car.velocity, speed);
        }
    }
    world
}

/// Car `c` of the world, told from where the run is.
fn read(world: &Loaded, c: usize, far: f64) -> Car {
    let now = world.state(c);
    let at = sub(now.at, [far, 0.0, far]);
    Car { at, turn: now.turn, velocity: now.velocity, spin: now.spin, tread: world.tread(c) }
}

/// A start judged alone: the step in which the hulls would touch, by the judge's own geometry, and what each car has
/// a tick before it. `None` if they never would.
struct Alone {
    touch: usize,
    speeds: [f64; 2],
    lateral: f64,
    /// The way they close, level and of length one.
    closing: V,
}

fn alone(shared: &Shared, double: bool, far: f64, start: &Start) -> Option<Alone> {
    let paths = [0, 1].map(|c| {
        let mut world = world(shared, double, far, start, &[c], false);
        let mut path = vec![read(&world, 0, far)];
        for _ in 0..RUN_UP + 30 {
            world.wheels();
            world.step();
            path.push(read(&world, 0, far));
        }
        path
    });
    let pair = |i: usize| [paths[0][i], paths[1][i]];
    let touch = (1..paths[0].len())
        .find(|&i| way(&pair(i - 1), &pair(i)).any(|hulls| super::meet_judge::parted(&hulls[0], &hulls[1]).0 <= 0.0))?;
    let [a, b] = pair(touch.checked_sub(3)?);
    Some(Alone {
        touch,
        speeds: [norm(a.velocity), norm(b.velocity)],
        lateral: lateral(a.at, b.at, a.velocity, b.velocity),
        closing: flat(sub(a.velocity, b.velocity)),
    })
}

/// Whether the start has the speeds asked within 5 % and the overlap drawn within 5 cm.
fn valid(start: &Start, alone: &Alone) -> bool {
    let speeds = (0..2).all(|c| match start.cars[c].speed {
        Some(asked) => (alone.speeds[c] - asked).abs() <= 0.05 * asked,
        None => alone.speeds[c] < 0.05,
    });
    speeds && (alone.lateral - start.lateral).abs() <= 0.05
}

/// Runs a meeting; the drive is cut a tick before the step `touch`. The judge sees every step, where there is one.
/// Returns the bits of the cars' last states.
fn meet(
    site: Site,
    shared: &Shared,
    double: bool,
    far: f64,
    start: &Start,
    touch: usize,
    fault: Fault,
    mut referee: Option<&mut Referee<'_>>,
) -> u64 {
    let mut world = world(shared, double, far, start, &[0, 1], fault == Fault::NoHull);
    let see = |world: &Loaded| [read(world, 0, far), read(world, 1, far)];
    if let Some(referee) = referee.as_deref_mut() {
        referee.step(0, &see(&world));
    }
    for i in 1..=touch + WATCHED {
        // Step `touch - 2` is the first of the tick before the one that touches.
        if i == touch - 2 {
            world.cut(0);
            world.cut(1);
        }
        world.wheels();
        world.step();
        let off = [0, 1].iter().any(|&c| {
            let at = sub(world.state(c).at, [far, 0.0, far]);
            referee.is_some() && !site.built_at(at)
        });
        assert!(!off, "void: a car has left the ground built for it, step {i}");
        if fault == Fault::Moved && i == touch + 90 {
            world.moved(0, [0.0, 0.0, -1.0]);
        }
        if fault == Fault::Sped && i == touch + 450 {
            world.sped(0, 1.05);
        }
        if let Some(referee) = referee.as_deref_mut()
            && referee.step(i, &see(&world))
        {
            break;
        }
    }
    let mut bits = 0xcbf2_9ce4_8422_2325_u64;
    for c in 0..2 {
        let now = world.state(c);
        for value in now.at.into_iter().chain(now.turn).chain(now.velocity).chain(now.spin) {
            bits = (bits ^ value.to_bits()).wrapping_mul(0x0100_0000_01b3);
        }
    }
    bits
}

/// What one start of one group came to.
struct Met {
    group: Group,
    start: u32,
    /// The draw that held, and its seed.
    draw: u32,
    seed: u64,
    phase: f64,
    aside: f64,
    /// A tick before touch, each alone: the speeds, and how far the measured side offset is from the drawn one.
    speeds: [f64; 2],
    off: f64,
    /// How far the first car's start was set over to have its overlap.
    aimed: f64,
    /// The overlap drawn, as the second's middle to the side of the way they close, m.
    drawn: f64,
    touch: usize,
    verdict: Verdict,
    /// Whether an unwatched run had the same bits, where asked.
    same: Option<bool>,
}

fn run_start(ground: &Ground, double: bool, group: Group, k: u32, fault: Fault, check: bool) -> Result<Met, String> {
    let land = land_of(group.way, group.place);
    let built = &ground.built[&land];
    let far = group.place.far();
    let shared = &ground.shared[&(land, double, group.place == Place::Far)];
    let mut refused = String::new();
    for draw in 0..DRAWS {
        let seed = group.seed(k, draw);
        let mut start = start(group, built.site, seed);
        let Some(mut by_itself) = alone(shared, double, far, &start) else {
            refused = "the hulls would never touch".to_owned();
            continue;
        };
        let mut aimed = 0.0;
        if (by_itself.lateral - start.lateral).abs() > 0.05 {
            aimed = aim(built.site, &mut start, &by_itself);
            let Some(again) = alone(shared, double, far, &start) else {
                refused = "the hulls would never touch, aimed".to_owned();
                continue;
            };
            by_itself = again;
        }
        if !valid(&start, &by_itself) {
            refused = format!(
                "speeds {:.3} and {:.3}, side {:.3} for {:.3}",
                by_itself.speeds[0], by_itself.speeds[1], by_itself.lateral, start.lateral
            );
            continue;
        }
        let mut referee = Referee::new(&built.site, &built.held, by_itself.touch + WATCHED);
        let bits = meet(built.site, shared, double, far, &start, by_itself.touch, fault, Some(&mut referee));
        let same = check.then(|| meet(built.site, shared, double, far, &start, by_itself.touch, fault, None) == bits);
        return Ok(Met {
            group,
            start: k,
            draw,
            seed,
            phase: start.phase,
            aside: start.aside,
            speeds: by_itself.speeds,
            aimed,
            drawn: start.lateral,
            off: by_itself.lateral - start.lateral,
            touch: by_itself.touch,
            verdict: referee.verdict(),
            same,
        });
    }
    Err(format!("{} start {k}: no start in {DRAWS} draws, the last: {refused}", group.name()))
}

fn told_found(verdict: &Verdict) -> String {
    let mut out = String::new();
    for f in &verdict.found {
        write!(out, "{} (step {}, {:.3}); ", f.rule.name(), f.step, f.value).expect("a string");
    }
    if out.is_empty() { "clean".to_owned() } else { out }
}

const HEAD: &str = "group | start | draw | seed | m/s a tick before | side drawn, m | off by, mm | set over, mm | touch step | contact step | \
closest, cm | deepest, cm | over 5 cm, steps | closing before, after | rise, J | above, J | past speed, cm | still, s | \
end m/s | bits | found";

fn row(met: &Met) -> String {
    let v = &met.verdict;
    let still = v.still.zip(v.contact).map_or("no".to_owned(), |(s, c)| format!("{:.1}", (s - c) as f64 * STEP));
    format!(
        "{} | {} | {} | {:016x} | {:.2} {:.2} | {:.2} | {:.1} | {:.0} | {} | {} | {:.1} | {:.1} | {} | {:.2}, {:.2} | {:.0} | {:.0} | {:.1} | \
         {still} | {:.2} {:.2} | {} | {}",
        met.group.name(),
        met.start,
        met.draw,
        met.seed,
        met.speeds[0],
        met.speeds[1],
        met.drawn,
        1000.0 * met.off,
        1000.0 * met.aimed,
        met.touch,
        v.contact.map_or("none".to_owned(), |c| c.to_string()),
        100.0 * v.closest,
        100.0 * v.deepest,
        v.long,
        v.closing[0],
        v.closing[1],
        v.rise,
        v.above,
        100.0 * v.past,
        v.end_speeds[0],
        v.end_speeds[1],
        met.same.map_or("-", |same| if same { "same" } else { "DIFFER" }),
        told_found(v),
    )
}

fn precisions() -> Vec<bool> {
    match std::env::var("MEET_PRECISION").as_deref() {
        Ok("f32") => vec![false],
        Ok("f64") => vec![true],
        _ => vec![true, false],
    }
}

fn name_of(double: bool) -> &'static str {
    if double { "f64" } else { "f32" }
}

#[test]
#[ignore = "a throwaway probe, run by name"]
fn judge_judges() {
    println!("Jolt {}", jolt_probe::built());
    let starts: u32 = std::env::var("MEET_STARTS").map_or(64, |n| n.parse().expect("a number"));
    let group = Group { way: Way::Behind, speed: 20, place: Place::Level };
    for double in precisions() {
        let ground = Ground::new(&[(group.way, group.place, double)]);
        for fault in [Fault::None, Fault::NoHull, Fault::Moved, Fault::Sped] {
            let met = over_threads(starts as usize, |k| run_start(&ground, double, group, k as u32, fault, false));
            println!("\n== {} {}: {}, {starts} starts", name_of(double), group.name(), fault.name());
            let mut rules: BTreeMap<Rule, u32> = BTreeMap::new();
            let mut broke = 0;
            for met in met.iter().flatten() {
                broke += u32::from(!met.verdict.found.is_empty());
                for f in &met.verdict.found {
                    *rules.entry(f.rule).or_default() += 1;
                }
            }
            let ran = met.iter().flatten().count();
            let told: Vec<String> = rules.iter().map(|(rule, n)| format!("{} {n}", rule.name())).collect();
            println!("found in {broke} of {ran}: {}", told.join(", "));
            println!("{HEAD}");
            if let Some(Ok(first)) = met.first() {
                println!("{}", row(first));
            }
            for miss in met.iter().filter_map(|m| m.as_ref().err()) {
                println!("{miss}");
            }
            let most = |of: fn(&Verdict) -> f64| met.iter().flatten().map(|m| of(&m.verdict)).fold(f64::MIN, f64::max);
            println!(
                "over all: closest at most {:.1} cm, deepest {:.1} cm, largest rise {:.0} J, above {:.0} J, past speed {:.1} cm",
                100.0 * most(|v| v.closest),
                100.0 * most(|v| v.deepest),
                most(|v| v.rise),
                most(|v| v.above),
                100.0 * most(|v| v.past)
            );
        }
    }
}

#[test]
#[ignore = "a throwaway probe, run by name"]
fn groups() {
    println!("Jolt {}", jolt_probe::built());
    let starts: u32 = std::env::var("MEET_STARTS").map_or(1, |n| n.parse().expect("a number"));
    let check = std::env::var_os("MEET_WATCH_CHECK").is_some();
    let only = std::env::var("MEET_ONLY").ok();
    let one: Option<u32> = std::env::var("MEET_START").ok().map(|k| k.parse().expect("a number"));
    let groups: Vec<Group> = Group::all()
        .into_iter()
        .filter(|g| {
            let name = format!("{},{},{},", g.way.name(), g.speed, g.place.name());
            only.as_ref().is_none_or(|o| name.starts_with(&format!("{o},")))
        })
        .collect();
    let precisions = precisions();
    let wanted: Vec<(Way, Place, bool)> =
        groups.iter().flat_map(|g| precisions.iter().map(|&d| (g.way, g.place, d))).collect();
    // wall: measure
    let began = std::time::Instant::now();
    let ground = Ground::new(&wanted);
    // wall: measure
    eprintln!("grounds built in {:.0} s", began.elapsed().as_secs_f64());
    for &double in &precisions {
        let starting: Vec<(Group, u32)> =
            groups.iter().flat_map(|&g| one.map_or(0..starts, |k| k..k + 1).map(move |k| (g, k))).collect();
        let met = over_threads(starting.len(), |i| {
            let (group, k) = starting[i];
            run_start(&ground, double, group, k, Fault::None, check)
        });
        println!("\n== {}", name_of(double));
        println!("{HEAD}");
        for met in &met {
            match met {
                Ok(met) if starts == 1 || one.is_some() || !met.verdict.found.is_empty() => println!("{}", row(met)),
                Ok(_) => {}
                Err(miss) => println!("{miss}"),
            }
        }
        summary(&met);
        if one.is_some() {
            for met in met.iter().flatten() {
                println!("phase {:.3} of a tick, aside {:.3} m", met.phase, met.aside);
            }
        }
    }
    // wall: measure
    eprintln!("{:.0} s", began.elapsed().as_secs_f64());
}

fn summary(met: &[Result<Met, String>]) {
    let mut by_group: BTreeMap<String, Vec<&Met>> = BTreeMap::new();
    for met in met.iter().flatten() {
        by_group.entry(met.group.name()).or_default().push(met);
    }
    println!(
        "\ngroup | meetings | draws, mean and most | broke a never, by rule | over 25 cm or long | still, median s | \
              not still at 20 s on flat"
    );
    let mut all = 0;
    let mut deep = 0;
    for (name, met) in &by_group {
        let draws: Vec<u32> = met.iter().map(|m| m.draw + 1).collect();
        let mut never: BTreeMap<Rule, u32> = BTreeMap::new();
        for m in met {
            for f in m.verdict.found.iter().filter(|f| f.rule.never()) {
                *never.entry(f.rule).or_default() += 1;
            }
        }
        let never: Vec<String> =
            Rule::ALL.iter().filter_map(|r| never.get(r).map(|n| format!("{} {n}", r.name()))).collect();
        let counted = met.iter().filter(|m| m.verdict.found.iter().any(|f| !f.rule.never())).count();
        let mut still: Vec<f64> = met
            .iter()
            .filter_map(|m| m.verdict.still.zip(m.verdict.contact).map(|(s, c)| (s - c) as f64 * STEP))
            .collect();
        still.sort_by(f64::total_cmp);
        let flat = met[0].group.place != Place::Slope;
        let moving = if flat { met.iter().filter(|m| m.verdict.still.is_none()).count() } else { 0 };
        println!(
            "{name} | {} | {:.2}, {} | {} | {counted} | {} | {moving}",
            met.len(),
            f64::from(draws.iter().sum::<u32>()) / met.len() as f64,
            draws.iter().max().copied().unwrap_or(0),
            if never.is_empty() { "-".to_owned() } else { never.join(", ") },
            still.get(still.len() / 2).map_or("-".to_owned(), |s| format!("{s:.1} ({} still)", still.len())),
        );
        all += met.len();
        deep += counted;
    }
    let draws: u32 = met.iter().flatten().map(|m| m.draw + 1).sum();
    let without = met.iter().filter(|m| m.is_err()).count();
    let aimed = met.iter().flatten().filter(|m| m.aimed != 0.0).count();
    println!("starts set over: {aimed}");
    println!("meetings {all}, draws {draws}, starts not found {without}; over 25 cm or long: {deep} of {all}");
}

/// The judge's own geometry, on boxes placed by hand.
#[test]
#[ignore = "a throwaway probe, run by name"]
fn geometry() {
    use super::meet_judge::{Hull, parted};
    let at = |x: f64, z: f64, yaw: f64| Hull::of([x, 0.0, z], geom::about([0.0, 1.0, 0.0], yaw));
    let base = at(0.0, 0.0, 0.0);
    assert!((parted(&base, &at(4.5, 0.0, 0.0)).0 - 0.1).abs() < 1e-9, "nose to nose, 10 cm apart");
    assert!((parted(&base, &at(4.3, 0.0, 0.0)).0 + 0.1).abs() < 1e-9, "10 cm in");
    assert!((parted(&base, &at(0.0, 1.9, 0.0)).0 - 0.1).abs() < 1e-9, "side by side");
    let quarter = std::f64::consts::FRAC_PI_2;
    assert!((parted(&base, &at(3.2, 0.0, quarter)).0 - 0.1).abs() < 1e-9, "a nose before a side");
    let n = parted(&base, &at(-4.5, 0.0, 0.0)).1;
    assert!(dot(n, [-1.0, 0.0, 0.0]) > 0.999, "from the first to the second: {n:?}");
}
