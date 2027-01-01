//! Two cars meet: five ways, four closing speeds and four places, 80 groups of starts, and four extra ones with the
//! wall 0.7 m behind a car struck from the side; in Jolt in 64 bits with 32 beside. The car is the loads test's, on our springs and tyres; `meet_judge` judges every step.
//!
//! `cargo test --release -p mork-core --lib strikes::meetings::judge_judges -- --ignored --nocapture` shows the judge
//! on level ground with its three planted faults and without, and `... strikes::meet_faults::every_rule` shows every
//! rule fail by a fault of its own. `... strikes::meetings::full` is the full run: 64 starts of every group, in both
//! precisions unless `MEET_PRECISION` names one; it fails after it has printed everything, where a bound is broken.
//! `... strikes::meetings::groups` runs single starts:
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
//! - the drive is cut two ticks before the cars alone would touch: the wheel then rolls free along and still grips
//!   across. A parked car stays parked;
//! - what a slope draws a car aside is found once for each group, from the start at the middle of the draw, and the
//!   first car of every start of the group is set over by it; a start that still misses its overlap is drawn anew.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use jolt_probe::Ground as Shared;

use super::geom::{self, Quat, V, add, cross, dot, mul, norm, sub, unit};
use super::jolt_loads::{Loaded, loaded};
use super::judge::Held;
use super::loads::Many;
use super::meet_hulls::between;
use super::meet_judge::{Car, Record, Referee, Rule, SLOP, STEP, TICK, Verdict, WATCHED, way};
use super::scene::{Triangles, under};
use super::*;

/// The steps a start runs before its hulls touch, without the part of a tick drawn.
const RUN_UP: usize = 45;
/// The drive is cut before the step this many steps ahead of the one in which the cars alone would touch: two ticks,
/// the step itself counted.
const CUT: usize = 2 * TICK - 1;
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
    /// The extra groups' place: the wall as near behind a car struck from the side as 0.7 m.
    WallNear,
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
            Self::WallNear => "wall 0.7",
            Self::Level => "level",
        }
    }

    fn far(self) -> f64 {
        if self == Self::Far { 8000.0 } else { 0.0 }
    }
}

/// The grounds the places stand on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Terrain {
    Calm,
    Slope,
    /// The same slope for a car struck from the side: the striker comes up it, the struck one crosses along the contour.
    SlopeAcross,
    /// A house wall along x, beside the cars.
    WallAlong,
    /// A house wall along z, beyond the car that is struck from the side: 1.7 m clear of its far side.
    WallAcross,
    /// The same, 0.7 m clear.
    WallNear,
    Level,
}

fn land_of(way: Way, place: Place) -> Terrain {
    match place {
        Place::Calm | Place::Far => Terrain::Calm,
        Place::Slope if way == Way::Side => Terrain::SlopeAcross,
        Place::Slope => Terrain::Slope,
        Place::Wall if way == Way::Side => Terrain::WallAcross,
        Place::Wall => Terrain::WallAlong,
        Place::WallNear => Terrain::WallNear,
        Place::Level => Terrain::Level,
    }
}

/// The ground's height in metres under all of them.
const FLOOR: f64 = 4.0;
/// The slope's rise a metre along z: 8 degrees.
const RISE: f64 = 0.140_540_834_702_391_5;
/// The house wall's near face, half a metre thick and three high.
const ALONG: f64 = 1.5;
const ACROSS: f64 = 3.5;
const NEAR: f64 = 2.5;
/// The height a wall's top is at.
pub(super) const WALL_TOP: f64 = FLOOR + 3.0;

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

    /// The wall's axis and its near face, where the site has one.
    pub(super) fn wall(self) -> Option<(usize, f64)> {
        match self.land {
            Terrain::WallAlong => Some((2, ALONG)),
            Terrain::WallAcross => Some((0, ACROSS)),
            Terrain::WallNear => Some((0, NEAR)),
            _ => None,
        }
    }

    /// How far over the ground anything solid reaches.
    pub(super) fn above(self) -> f64 {
        if self.wall().is_some() { 3.5 } else { 0.3 }
    }

    /// The way the ground's surface faces under `p`.
    pub(super) fn normal_of_ground(self, p: V) -> V {
        let by = 0.25;
        let dx = (self.height(p[0] + by, p[2]) - self.height(p[0] - by, p[2])) / (2.0 * by);
        let dz = (self.height(p[0], p[2] + by) - self.height(p[0], p[2] - by)) / (2.0 * by);
        unit([-dx, 1.0, -dz])
    }

    pub(super) fn clear_of_wall(self, p: V) -> bool {
        self.wall().is_none_or(|(axis, face)| p[axis] < face - 0.1)
    }

    /// Whether the place is over ground that was built.
    pub(super) fn built_at(self, p: V) -> bool {
        let [xs, zs] = self.reach();
        (xs[0] + 8.0..xs[1] - 8.0).contains(&p[0]) && (zs[0] + 8.0..zs[1] - 8.0).contains(&p[2])
    }

    /// The ground's reach along x and z, in metres: a bound on where a car can be 20 s after contact, not a guess
    /// from where cars went. A car touches within 3 m of the meeting place and no car is faster than 45 m/s, so 20 s
    /// take it no further than 903 m from there. On the slope g·sin 8° for those 20 s adds up to 273 m, in any level
    /// direction but up it: 1176 m. `built_at` keeps 8 m free at an edge, so the ground reaches 952 and 1200 m.
    fn reach(self) -> [[f64; 2]; 2] {
        match self.land {
            Terrain::Slope | Terrain::SlopeAcross => [[-1208.0, 1208.0], [-1208.0, 960.0]],
            _ => [[-960.0, 960.0], [-960.0, 960.0]],
        }
    }
}

/// A site with its drawn surface and its ground.
pub(super) struct Built {
    pub(super) site: Site,
    pub(super) held: Held,
    /// Each chunk's mesh, told from the chunk's own corner, and that corner.
    pub(super) parts: Vec<(Triangles, V)>,
}

pub(super) fn build(land: Terrain) -> Built {
    build_over(land, Site { land }.reach())
}

/// A land's ground over `reach` along x and z, in metres. The judge's `built_at` asks the land's own reach: a smaller
/// ground is watched by who runs on it.
pub(super) fn build_over(land: Terrain, reach: [[f64; 2]; 2]) -> Built {
    build_with(land, reach, &|_, _, _| false)
}

/// `build_over` with more of the ground solid: the voxels `more` names, on the ground and under 8 m.
pub(super) fn build_with(land: Terrain, reach: [[f64; 2]; 2], more: &dyn Fn(i32, i32, i32) -> bool) -> Built {
    let site = Site { land };
    let voxels = |m: f64| m * 2.0;
    let height = |x: i32, z: i32| voxels(site.height(f64::from(x) * 0.5, f64::from(z) * 0.5));
    let depth = |x, y, z| under(height(x, z), y);
    let wall = move |x: i32, y: i32, z: i32| {
        let base = (FLOOR * 2.0) as i32;
        let there = site.wall().is_some_and(|(axis, face)| [x, y, z][axis] == (face * 2.0) as i32);
        (there && (base..base + 6).contains(&y) || more(x, y, z))
            .then(|| Voxel::new(WALL, RampMode::Off).expect("fits"))
    };
    let block = |_, _, _| GRASS;
    let chunks = Land::new(&depth, &block, &wall);
    let [xs, zs] = reach.map(|r| r.map(|m| (m / 8.0).floor() as i32));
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

pub(super) fn settings() -> Options {
    Options {
        jolt: true,
        seen: true,
        one_body: true,
        swept_all: true,
        slop: Some(SLOP),
        parted: Some(false),
        substeps: 3,
        ..STOCK
    }
}

/// A ground as Jolt holds it for one precision, `far` from the origin along x and z.
pub(super) fn shared(built: &Built, double: bool, far: f64) -> Shared {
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

    /// The four beyond the 80.
    fn extra() -> Vec<Self> {
        SPEEDS.iter().map(|&speed| Self { way: Way::Side, speed, place: Place::WallNear }).collect()
    }

    /// What `MEET_ONLY` and `MEET_START` name it by.
    fn key(self) -> String {
        format!("{},{},{}", self.way.name(), self.speed, self.place.name())
    }

    /// Whether the rule allows none in this meeting: in the extra groups the response is only told where the wall was
    /// touched by the step judged.
    fn never(self, rule: Rule, verdict: &Verdict) -> bool {
        let two_impacts = self.place == Place::WallNear && rule == Rule::NoResponse && wall_by_then(verdict);
        rule.never() && !two_impacts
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
pub(super) fn mix(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// A share of one, of the seed's `k`th number.
pub(super) fn share(seed: u64, k: u64) -> f64 {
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

/// What a group's cars are drawn aside, as the start at the middle of the draw shows it: how far, m, and the way they
/// close.
#[derive(Clone, Copy)]
struct Drift {
    off: f64,
    closing: V,
}

/// Sets the first car over by the group's drift.
fn set_over(site: Site, start: &mut Start, drift: Drift) {
    let across = [-drift.closing[2], 0.0, drift.closing[0]];
    let car = &mut start.cars[0];
    let to = add(car.at, mul(across, drift.off));
    car.at = [to[0], to[1] + site.height(to[0], to[2]) - site.height(car.at[0], car.at[2]), to[2]];
}

fn drift(ground: &Ground, double: bool, group: Group) -> Result<Drift, String> {
    let land = land_of(group.way, group.place);
    let site = ground.built[&land].site;
    let shared = &ground.shared[&(land, double, group.place == Place::Far)];
    let middle = start(group, site, 0.5, 0.0);
    let alone = alone(shared, double, group.place.far(), &middle)
        .map_err(|why| format!("{}: no drift: {why}", group.name()))?;
    Ok(Drift { off: alone.lateral - middle.lateral, closing: alone.closing })
}

fn start(group: Group, site: Site, phase: f64, aside: f64) -> Start {
    let v = f64::from(group.speed);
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
        let normal = site.normal_of_ground(at);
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
    let record = world.record(c).map(|r| Record { by: r.by, at: sub(r.at, [far, 0.0, far]), turn: r.turn });
    Car { at, turn: now.turn, velocity: now.velocity, spin: now.spin, tread: world.tread(c), record }
}

/// A start judged alone: the step in which the hulls would touch, by the judge's own geometry, and what each car has
/// a tick before it.
struct Alone {
    touch: usize,
    speeds: [f64; 2],
    lateral: f64,
    /// The way they close, level and of length one.
    closing: V,
}

fn alone(shared: &Shared, double: bool, far: f64, start: &Start) -> Result<Alone, String> {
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
    if let Some(i) = paths.iter().find_map(|path| path.iter().position(|c| !c.finite())) {
        return Err(format!("not a number in step {i} of a car alone"));
    }
    let pair = |i: usize| [paths[0][i], paths[1][i]];
    let touch = (1..paths[0].len())
        .find(|&i| way(&pair(i - 1), &pair(i)).any(|hulls| between(&hulls[0], &hulls[1]).0 <= 0.0))
        .ok_or("the hulls would never touch")?;
    if touch < CUT + 3 {
        return Err(format!("the hulls touch in step {touch}, too soon to cut the drive"));
    }
    let [a, b] = pair(touch - TICK);
    Ok(Alone {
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

/// Runs a meeting: the drive is cut two ticks before the step `touch`, and the run goes to `end`, or where there is a
/// judge, to the end it names. It sees every step. Returns the last step run and a hash of the run: of both cars'
/// state after every step.
fn meet(
    shared: &Shared,
    double: bool,
    far: f64,
    start: &Start,
    touch: usize,
    mut end: usize,
    fault: Fault,
    mut referee: Option<&mut Referee<'_>>,
) -> (usize, u64) {
    let mut world = world(shared, double, far, start, &[0, 1], fault == Fault::NoHull);
    let see = |world: &Loaded| [read(world, 0, far), read(world, 1, far)];
    let mut over = referee.as_deref_mut().is_some_and(|r| r.step(0, &see(&world)));
    let mut hash = fold(0xcbf2_9ce4_8422_2325, &world);
    let mut i = 0;
    while !over && i < end {
        i += 1;
        if i == touch - CUT {
            world.cut(0);
            world.cut(1);
        }
        world.wheels();
        world.step();
        if fault == Fault::Moved && i == touch + 90 {
            world.moved(0, [0.0, 0.0, -1.0]);
        }
        if fault == Fault::Sped && i == touch + 450 {
            world.sped(0, 1.05);
        }
        hash = fold(hash, &world);
        if let Some(referee) = referee.as_deref_mut() {
            over = referee.step(i, &see(&world));
            end = referee.end();
        }
    }
    (i, hash)
}

/// Both cars' state folded into `hash`, each number by all its bits: place, turn, both speeds and the tyres' bend.
fn fold(hash: u64, world: &Loaded) -> u64 {
    let mut hash = hash;
    for c in 0..2 {
        let now = world.state(c);
        let body = now.at.into_iter().chain(now.turn).chain(now.velocity).chain(now.spin);
        for value in body.chain(world.tread(c).into_iter().flatten()) {
            hash = (hash ^ value.to_bits()).wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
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
    /// How far the group's drift set the first car over.
    drift: f64,
    /// The overlap drawn, as the second's middle to the side of the way they close, m.
    drawn: f64,
    touch: usize,
    verdict: Verdict,
    /// Whether an unwatched run had the same hash, where asked.
    same: Option<bool>,
    /// The run's hash, as `meet` gives it.
    hash: u64,
}

fn run_start(
    ground: &Ground,
    double: bool,
    group: Group,
    aimed: Drift,
    k: u32,
    fault: Fault,
    check: bool,
) -> Result<Met, String> {
    let land = land_of(group.way, group.place);
    let built = &ground.built[&land];
    let far = group.place.far();
    let shared = &ground.shared[&(land, double, group.place == Place::Far)];
    let mut refused = String::new();
    for draw in 0..DRAWS {
        let seed = group.seed(k, draw);
        let mut start = start(group, built.site, share(seed, 0), 0.2 * share(seed, 1) - 0.1);
        set_over(built.site, &mut start, aimed);
        let by_itself = match alone(shared, double, far, &start) {
            Ok(by_itself) => by_itself,
            Err(why) => {
                refused = why;
                continue;
            }
        };
        if !valid(&start, &by_itself) {
            refused = format!(
                "speeds {:.3} and {:.3}, side {:.3} for {:.3}",
                by_itself.speeds[0], by_itself.speeds[1], by_itself.lateral, start.lateral
            );
            continue;
        }
        let touch = by_itself.touch;
        let mut referee = Referee::new(built.site, &built.held, touch, touch - CUT);
        let (ran, hash) = meet(shared, double, far, &start, touch, touch + WATCHED, fault, Some(&mut referee));
        let same = check.then(|| meet(shared, double, far, &start, touch, ran, fault, None).1 == hash);
        return Ok(Met {
            group,
            start: k,
            draw,
            seed,
            phase: start.phase,
            aside: start.aside,
            speeds: by_itself.speeds,
            drift: aimed.off,
            drawn: start.lateral,
            off: by_itself.lateral - start.lateral,
            touch,
            verdict: referee.verdict(),
            same,
            hash,
        });
    }
    Err(format!("{} start {k}: no start in {DRAWS} draws, the last: {refused}", group.name()))
}

/// Whether a hull was at the wall by the step in which the response is judged.
fn wall_by_then(verdict: &Verdict) -> bool {
    verdict.wall_touched.zip(verdict.contact).is_some_and(|(wall, contact)| wall <= contact + TICK)
}

fn told_found(verdict: &Verdict) -> String {
    let mut out = String::new();
    for f in &verdict.found {
        write!(out, "{} (first step {}, worst step {}, {:.3}); ", f.rule.name(), f.step, f.worst, f.value)
            .expect("a string");
    }
    if let Some(why) = &verdict.invalid {
        write!(out, "INVALID: {why}; ").expect("a string");
    }
    if out.is_empty() { "clean".to_owned() } else { out }
}

const HEAD: &str = "group | start | draw | seed | m/s a tick before | side drawn, m | off by, mm | drift, mm | touch step | \
contact step | closest, cm | deepest, cm | over 5 cm, steps | closing before, after | rise, J | above, J | \
beside the speed moved by, past the speeds, mm | pushed past the depth, mm | steps pushed over 5 mm, the largest, mm | \
pushed in a second, mm: over 5 mm, all | wall touched, step | still first, s | still at end | end m/s | watched | run hash | found";

fn row(met: &Met) -> String {
    let v = &met.verdict;
    let still = v.still.zip(v.contact).map_or("never".to_owned(), |(s, c)| format!("{:.1}", (s - c) as f64 * STEP));
    format!(
        "{} | {} | {} | {:016x} | {:.2} {:.2} | {:.2} | {:.1} | {:.1} | {} | {} | {:.1} | {:.1} | {} | {:.2}, {:.2} | \
         {:.0} | {:.0} | {:.2} {:.2} | {:.1} | {}, {:.1} | {:.1}, {:.1} | {} | {still} | {} | {:.2} {:.2} | {} | {:016x} | {}",
        met.group.name(),
        met.start,
        met.draw,
        met.seed,
        met.speeds[0],
        met.speeds[1],
        met.drawn,
        1000.0 * met.off,
        1000.0 * met.drift,
        met.touch,
        v.contact.map_or("none".to_owned(), |c| c.to_string()),
        100.0 * v.closest,
        100.0 * v.deepest,
        v.long,
        v.closing[0],
        v.closing[1],
        v.rise,
        v.above,
        1000.0 * v.beside,
        1000.0 * v.longer,
        1000.0 * v.past,
        v.told_steps,
        1000.0 * v.told_most,
        1000.0 * v.second_told,
        1000.0 * v.second_all,
        v.wall_touched.map_or("-".to_owned(), |s| s.to_string()),
        if v.still_at_end { "yes" } else { "no" },
        v.end_speeds[0],
        v.end_speeds[1],
        met.same.map_or("-", |same| if same { "same" } else { "DIFFER" }),
        met.hash,
        told_found(v),
    )
}

/// The line that runs a start again.
fn again(met: &Met, double: bool) -> String {
    format!(
        "MEET_ONLY='{}' MEET_START={} MEET_PRECISION={} (seed {:016x}, draw {})",
        met.group.key(),
        met.start,
        name_of(double),
        met.seed,
        met.draw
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
    let mut wrong = Vec::new();
    for double in precisions() {
        let ground = Ground::new(&[(group.way, group.place, double)]);
        let aimed = drift(&ground, double, group).expect("the middle start");
        for fault in [Fault::None, Fault::NoHull, Fault::Moved, Fault::Sped] {
            let met =
                over_threads(starts as usize, |k| run_start(&ground, double, group, aimed, k as u32, fault, false));
            println!("\n== {} {}: {}, {starts} starts", name_of(double), group.name(), fault.name());
            let mut rules: BTreeMap<Rule, u32> = BTreeMap::new();
            let mut broke = 0;
            for met in met.iter().flatten() {
                broke += u32::from(!met.verdict.found.is_empty());
                for f in &met.verdict.found {
                    *rules.entry(f.rule).or_default() += 1;
                }
            }
            let ran = met.iter().flatten().filter(|m| m.verdict.invalid.is_none()).count();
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
                "over all: closest at most {:.1} cm, deepest {:.1} cm, largest rise {:.0} J, above {:.0} J, beside the speed moved by {:.2} mm, past the speeds {:.2} mm, pushed past the depth {:.2} mm",
                100.0 * most(|v| v.closest),
                100.0 * most(|v| v.deepest),
                most(|v| v.rise),
                most(|v| v.above),
                1000.0 * most(|v| v.beside),
                1000.0 * most(|v| v.longer),
                1000.0 * most(|v| v.past)
            );
            let rule = match fault {
                Fault::None => None,
                Fault::NoHull => Some(Rule::PassedThrough),
                Fault::Moved => Some(Rule::Jumped),
                Fault::Sped => Some(Rule::EnergyStep),
            };
            let right = met.iter().flatten().filter(|m| match rule {
                None => m.verdict.found.is_empty() && m.verdict.invalid.is_none(),
                Some(rule) => m.verdict.found.iter().any(|f| f.rule == rule),
            });
            if right.count() != starts as usize {
                wrong.push(format!("{} {}", name_of(double), fault.name()));
            }
        }
    }
    assert!(wrong.is_empty(), "the judge did not answer as it must: {wrong:?}");
}

/// Runs `starts` starts of each group, or the one start `one`, in one precision.
fn run(
    ground: &Ground,
    double: bool,
    groups: &[Group],
    starts: u32,
    one: Option<u32>,
    check: bool,
) -> Vec<Result<Met, String>> {
    let drifts = over_threads(groups.len(), |i| drift(ground, double, groups[i]));
    let starting: Vec<(usize, u32)> =
        (0..groups.len()).flat_map(|g| one.map_or(0..starts, |k| k..k + 1).map(move |k| (g, k))).collect();
    over_threads(starting.len(), |i| {
        let (g, k) = starting[i];
        let aimed = drifts[g].clone()?;
        run_start(ground, double, groups[g], aimed, k, Fault::None, check)
    })
}

/// As `run`, one land after another, so that only one ground of this size is held at a time. The meetings come back
/// group by group, in the order of `groups`.
fn run_by_land(double: bool, groups: &[Group], starts: u32, one: Option<u32>, check: bool) -> Vec<Result<Met, String>> {
    let lands: BTreeSet<Terrain> = groups.iter().map(|g| land_of(g.way, g.place)).collect();
    let mut by_group: Vec<Vec<Result<Met, String>>> = groups.iter().map(|_| Vec::new()).collect();
    for land in lands {
        let (at, here): (Vec<usize>, Vec<Group>) =
            groups.iter().copied().enumerate().filter(|(_, g)| land_of(g.way, g.place) == land).unzip();
        let wanted: Vec<(Way, Place, bool)> = here.iter().map(|g| (g.way, g.place, double)).collect();
        // wall: measure
        let began = std::time::Instant::now();
        let ground = Ground::new(&wanted);
        // wall: measure
        eprintln!("{} {land:?}: ground built in {:.0} s", name_of(double), began.elapsed().as_secs_f64());
        let mut met = run(&ground, double, &here, starts, one, check).into_iter();
        let each = met.len() / here.len();
        for i in at {
            by_group[i] = met.by_ref().take(each).collect();
        }
        // wall: measure
        eprintln!("{} {land:?}: done after {:.0} s", name_of(double), began.elapsed().as_secs_f64());
    }
    by_group.into_iter().flatten().collect()
}

/// Prints every meeting and the groups' table, and returns what broke a bound.
fn told(met: &[Result<Met, String>], double: bool) -> Vec<String> {
    println!("\n== {}", name_of(double));
    println!("{HEAD}");
    for met in met {
        match met {
            Ok(met) => println!("{}", row(met)),
            Err(miss) => println!("{miss}"),
        }
    }
    let mut broken: Vec<String> =
        met.iter().filter_map(|m| m.as_ref().err()).map(|m| format!("{}: {m}", name_of(double))).collect();
    println!("\nfindings:");
    for met in met.iter().flatten() {
        let v = &met.verdict;
        if v.found.is_empty() && v.invalid.is_none() {
            continue;
        }
        println!("{}: {} | again: {}", met.group.name(), told_found(v), again(met, double));
        if met.group.place == Place::WallNear && v.found.iter().any(|f| f.rule == Rule::NoResponse) {
            println!("  the wall touched by the judged step: {}", if wall_by_then(v) { "yes" } else { "no" });
        }
        let never = v.found.iter().any(|f| met.group.never(f.rule, v));
        if never || v.invalid.is_some() {
            broken.push(format!(
                "{} {}: {} | {}",
                name_of(double),
                met.group.name(),
                told_found(v),
                again(met, double)
            ));
        }
    }
    let (by_group, deep) = summary(met);
    for (name, counted) in by_group {
        if counted > 2 {
            broken.push(format!("{} {name}: {counted} of the passing depths, over 2", name_of(double)));
        }
    }
    if deep > 51 {
        broken.push(format!("{}: {deep} of the passing depths in all, over 51", name_of(double)));
    }
    broken
}

/// What is told and breaks nothing: the steps in which a car was pushed over 5 mm, and what one car was pushed within a
/// second.
fn told_pushes(by_group: &BTreeMap<String, Vec<&Met>>) {
    println!("\ngroup | steps pushed over 5 mm | largest, mm, and where | most in a second, mm: over 5 mm, all");
    let (mut steps, mut most, mut second_told, mut second_all) = (0, 0.0_f64, 0.0_f64, 0.0_f64);
    for (name, met) in by_group {
        let count: usize = met.iter().map(|m| m.verdict.told_steps).sum();
        let largest = met.iter().max_by(|a, b| a.verdict.told_most.total_cmp(&b.verdict.told_most)).expect("a meeting");
        let of = |f: fn(&Verdict) -> f64| met.iter().map(|m| f(&m.verdict)).fold(0.0, f64::max);
        let (told, all) = (of(|v| v.second_told), of(|v| v.second_all));
        let at = if count == 0 {
            "-".to_owned()
        } else {
            format!(
                "{:.1}: MEET_ONLY='{}' MEET_START={} seed {:016x}, step {}",
                1000.0 * largest.verdict.told_most,
                largest.group.key(),
                largest.start,
                largest.seed,
                largest.verdict.told_at
            )
        };
        println!("{name} | {count} | {at} | {:.1}, {:.1}", 1000.0 * told, 1000.0 * all);
        steps += count;
        most = most.max(largest.verdict.told_most);
        (second_told, second_all) = (second_told.max(told), second_all.max(all));
    }
    println!(
        "over all: {steps} steps pushed over 5 mm, the largest {:.1} mm; the most one car was pushed in a second \
         {:.1} mm in pushes over 5 mm, {:.1} mm in all",
        1000.0 * most,
        1000.0 * second_told,
        1000.0 * second_all
    );
}

/// The groups' table. Returns each group's count of the passing depths, and the count of the 80 together.
fn summary(met: &[Result<Met, String>]) -> (BTreeMap<String, usize>, usize) {
    let mut by_group: BTreeMap<String, Vec<&Met>> = BTreeMap::new();
    for met in met.iter().flatten() {
        by_group.entry(met.group.name()).or_default().push(met);
    }
    println!(
        "\ngroup | meetings | draws, mean and most | broke a rule that allows none | middle inside | over 25 cm or long | \
         first still, median s | not still at the end, on flat"
    );
    let mut counts = BTreeMap::new();
    let (mut all, mut deep, mut moving_all, mut flat_all) = (0, 0, 0, 0);
    for (name, met) in &by_group {
        let group = met[0].group;
        let draws: Vec<u32> = met.iter().map(|m| m.draw + 1).collect();
        let mut broke: BTreeMap<Rule, u32> = BTreeMap::new();
        for m in met {
            for f in m.verdict.found.iter().filter(|f| group.never(f.rule, &m.verdict)) {
                *broke.entry(f.rule).or_default() += 1;
            }
        }
        let broke: Vec<String> =
            Rule::ALL.iter().filter_map(|r| broke.get(r).map(|n| format!("{} {n}", r.name()))).collect();
        let with = |of: fn(Rule) -> bool| met.iter().filter(|m| m.verdict.found.iter().any(|f| of(f.rule))).count();
        let counted = with(Rule::counted);
        let mut still: Vec<f64> = met
            .iter()
            .filter_map(|m| m.verdict.still.zip(m.verdict.contact).map(|(s, c)| (s - c) as f64 * STEP))
            .collect();
        still.sort_by(f64::total_cmp);
        let flat = group.place != Place::Slope;
        let moving = if flat { met.iter().filter(|m| !m.verdict.still_at_end).count() } else { 0 };
        println!(
            "{name} | {} | {:.2}, {} | {} | {} | {counted} | {} | {moving}",
            met.len(),
            f64::from(draws.iter().sum::<u32>()) / met.len() as f64,
            draws.iter().max().copied().unwrap_or(0),
            if broke.is_empty() { "-".to_owned() } else { broke.join(", ") },
            with(|r| r == Rule::MiddleInside),
            still.get(still.len() / 2).map_or("-".to_owned(), |s| format!("{s:.1} ({} still)", still.len())),
        );
        counts.insert(name.clone(), counted);
        all += met.len();
        moving_all += moving;
        flat_all += if flat { met.len() } else { 0 };
        if group.place != Place::WallNear {
            deep += counted;
        }
    }
    told_pushes(&by_group);
    let draws: u32 = met.iter().flatten().map(|m| m.draw + 1).sum();
    let without = met.iter().filter(|m| m.is_err()).count();
    let invalid = met.iter().flatten().filter(|m| m.verdict.invalid.is_some()).count();
    println!(
        "meetings {all}, draws {draws}, starts not found {without}, invalid {invalid}; over 25 cm or long, of the 80 \
         groups: {deep}; not still at the end on flat: {moving_all} of {flat_all}"
    );
    (counts, deep)
}

/// Single starts, or as many as `MEET_STARTS`: the 80 groups and the extra four.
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
        .chain(Group::extra())
        .filter(|g| {
            let name = format!("{},", g.key());
            only.as_ref().is_none_or(|o| name.starts_with(&format!("{o},")))
        })
        .collect();
    // wall: measure
    let began = std::time::Instant::now();
    for double in precisions() {
        let met = run_by_land(double, &groups, starts, one, check);
        told(&met, double);
        if one.is_some() {
            for met in met.iter().flatten() {
                println!("phase {:.3} of a tick, aside {:.3} m", met.phase, met.aside);
            }
        }
    }
    // wall: measure
    eprintln!("{:.0} s", began.elapsed().as_secs_f64());
}

/// The full run: 64 starts of each of the 80 groups and of the extra four. It fails, after it has printed everything,
/// where a start is missing or invalid, a rule that allows none is broken, or the passing depths are too many.
/// `MEET_LANDS` names the lands of one part of it, so that a run can be split: the passing depths in all are then to be
/// summed over the parts.
#[test]
#[ignore = "a throwaway probe, run by name"]
fn full() {
    println!("Jolt {}", jolt_probe::built());
    let lands = std::env::var("MEET_LANDS").ok();
    let groups: Vec<Group> = Group::all()
        .into_iter()
        .chain(Group::extra())
        .filter(|g| {
            let land = format!("{:?}", land_of(g.way, g.place));
            lands.as_ref().is_none_or(|l| l.split(',').any(|one| one == land))
        })
        .collect();
    if lands.is_none() {
        assert_eq!(groups.len(), 84, "every group");
    }
    // wall: measure
    let began = std::time::Instant::now();
    let mut broken = Vec::new();
    for double in precisions() {
        let met = run_by_land(double, &groups, 64, None, false);
        assert_eq!(met.len(), groups.len() * 64, "every start of every group");
        broken.extend(told(&met, double));
        // wall: measure
        eprintln!("{} done after {:.0} s", name_of(double), began.elapsed().as_secs_f64());
    }
    println!("\nbroken: {}", broken.len());
    for line in &broken {
        println!("{line}");
    }
    assert!(broken.is_empty(), "{} bounds broken, listed above", broken.len());
}

/// The judge's own geometry, on boxes placed by hand.
#[test]
#[ignore = "a throwaway probe, run by name"]
fn geometry() {
    use super::meet_hulls::{Hull, shadows_overlap};
    let at = |x: f64, z: f64, yaw: f64| Hull::of([x, 0.0, z], geom::about([0.0, 1.0, 0.0], yaw));
    let base = at(0.0, 0.0, 0.0);
    let far = |other: &Hull| between(&base, other).0;
    assert!((far(&at(4.5, 0.0, 0.0)) - 0.1).abs() < 1e-9, "nose to nose, 10 cm apart");
    assert!((far(&at(4.3, 0.0, 0.0)) + 0.1).abs() < 1e-9, "10 cm in");
    assert!((far(&at(0.0, 1.9, 0.0)) - 0.1).abs() < 1e-9, "side by side");
    let quarter = std::f64::consts::FRAC_PI_2;
    assert!((far(&at(3.2, 0.0, quarter)) - 0.1).abs() < 1e-9, "a nose before a side");
    // 4 cm clear on both level axes: the rounded edges stand 0.14 m from one another's inner box each way.
    let corner = 0.14_f64.hypot(0.14) - 0.1;
    assert!((far(&at(4.44, 1.84, 0.0)) - corner).abs() < 1e-9, "corner to corner: {}", far(&at(4.44, 1.84, 0.0)));
    let n = between(&base, &at(-4.5, 0.0, 0.0)).1;
    assert!(dot(n, [-1.0, 0.0, 0.0]) > 0.999, "from the first to the second: {n:?}");
    let along = [1.0, 0.0, 0.0];
    assert!(shadows_overlap(&[base, at(9.0, 1.79, 0.0)], along), "1 cm of one another's width");
    assert!(!shadows_overlap(&[base, at(9.0, 1.81, 0.0)], along), "1 cm clear");

    // A spring over a wall's top is held up by the top.
    let built = build(Terrain::WallAlong);
    let car = Car {
        at: [0.0, WALL_TOP + 0.7, 1.0],
        turn: geom::LEVEL,
        velocity: [0.0; 3],
        spin: [0.0; 3],
        tread: [[0.0; 2]; 4],
        record: None,
    };
    let pressed = super::meet_judge::pressed(&built.held, &car);
    for (i, c) in pressed.into_iter().enumerate() {
        let over_wall = i % 2 == 0;
        assert!((c - if over_wall { 0.3 } else { 0.0 }).abs() < 1e-3, "wheel {i}: {pressed:?}");
    }
}
