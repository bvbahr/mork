//! The judge of two cars that meet. It is told places, turns, speeds and spins after every step, and the bend of our
//! own tyres, and it asks the engine nothing: the hulls are `meet_hulls`, its ground is our `ChunkGround`, and what the
//! springs hold it finds by casting its own ray on our facets.
//!
//! The rules are those of the gate's part 1. A step's number is the number of steps run when the state was read.

use std::collections::VecDeque;

use super::geom::{self, Quat, V, add, cross, dot, mul, norm, sub, unit};
use super::jolt_loads::{CAR_HALF, CAR_MASS, MOUNT, RAY, SPRING_HZ, WALL};
use super::judge::{Held, Judge};
use super::meet_hulls::{Hull, ROUND, between, shadows_overlap, surface};
use super::meetings::{Site, WALL_TOP};
use crate::actors::position::MorkPosition;
use crate::movement::facets::ray::{Cast, HitKind, cast};

pub(super) const STEP: f64 = 1.0 / 90.0;
/// A tick's steps.
pub(super) const TICK: usize = 3;
/// How long a meeting is watched after contact: 20 s.
pub(super) const WATCHED: usize = 1800;
/// Cars that stop short of each other by more than this have not met.
pub(super) const MET: f64 = 0.05;
/// The samples of a way between two steps move no corner further than this.
const SAMPLE: f64 = 0.05;
const GRAVITY: f64 = 9.81;

/// What a car may move past its speed, beside the pushing apart, where its hull is near nothing, m.
const OVER: f64 = 0.005;
/// The distance at which the engine takes things for touching, m: Jolt's `mSpeculativeContactDistance`, 0.02 by
/// default, which the shim leaves alone. A hull this near to ground, wall or car, before a step or after it, is near
/// something.
const TOUCHING: f64 = 0.02;
/// What a car may move past its speed, beside the pushing apart, where its hull is near something, m: that same
/// distance. The engine pushes by the contacts it found at a step's start, which a rolling car may have left by its
/// end, and it moves a swept car by a speed that can't be read afterwards. A step past `OVER` and within this is told.
const OVER_NEAR: f64 = TOUCHING;
/// The steps of a second, over which what a car gains past its way is summed.
const SECOND: usize = 90;
/// Jolt's pushing apart, worked out from its source (5.7.0, `ContactConstraintManager::sSolvePositionConstraint`,
/// `AxisConstraintPart::SolvePositionConstraint`, `PhysicsSettings`) and the settings of these runs, before any figure:
///
/// - after the places are moved on by the speeds, the places are mended `mNumPositionSteps` = 2 times;
/// - each time, a contact point's separation is its depth less `mPenetrationSlop` = 0.005 (the meetings' own setting),
///   the depth taken as `mMaxPenetrationDistance` = 0.2 at most, and `mBaumgarte` = 0.2 of it is undone;
/// - a manifold has 4 points at most, and all of them are told their depth from the places as they were when the
///   manifold's turn began, so what they undo adds up: up to 4 × 0.2 of the depth a time;
/// - between two cars of one mass each takes half; off the ground or a wall, which stand still, the car takes all.
///   Turning takes part of what a point undoes, never adds to how far the middle goes.
///
/// So a car's middle moves past its speed by `share × Σ over the 2 times of min(4 × 0.2 × min(left, 0.2), left)`, with
/// `left` the depth less the slop, less what the time before undid: 0.96 × share × (depth − 0.005) where the depth is
/// under 0.2, and 0.32 × share m at most. The car's and the ground's parts add.
fn pushed(depth: f64, share: f64) -> f64 {
    let (slop, part, most, points) = (SLOP, 0.2, 0.2, 4.0);
    let mut left = (depth - slop).max(0.0);
    let mut moved = 0.0;
    for _ in 0..2 {
        let undone = (points * part * left.min(most)).min(left);
        left -= undone;
        moved += undone;
    }
    share * moved
}
/// The meetings' penetration slop, m.
pub(super) const SLOP: f64 = 0.005;

/// One car as it is after a step.
#[derive(Clone, Copy)]
pub(super) struct Car {
    pub(super) at: V,
    pub(super) turn: Quat,
    pub(super) velocity: V,
    pub(super) spin: V,
    pub(super) tread: [[f64; 2]; 4],
}

impl Car {
    pub(super) fn finite(&self) -> bool {
        self.at
            .iter()
            .chain(&self.turn)
            .chain(&self.velocity)
            .chain(&self.spin)
            .chain(self.tread.iter().flatten())
            .all(|v| v.is_finite())
    }

    pub(super) fn hull(&self) -> Hull {
        Hull::of(self.at, self.turn)
    }

    /// The speed of the car's own place `local`.
    fn speed_at(&self, local: V) -> V {
        add(self.velocity, cross(self.spin, sub(self.hull().world(local), self.at)))
    }
}

fn blend(a: &Car, b: &Car, t: f64) -> Hull {
    let at = add(a.at, mul(sub(b.at, a.at), t));
    let sign = if (0..4).map(|k| a.turn[k] * b.turn[k]).sum::<f64>() < 0.0 { -1.0 } else { 1.0 };
    let q: Quat = std::array::from_fn(|k| a.turn[k] * (1.0 - t) + sign * b.turn[k] * t);
    let long = q.iter().map(|v| v * v).sum::<f64>().sqrt();
    Hull::of(at, q.map(|v| v / long))
}

fn angle(a: Quat, b: Quat) -> f64 {
    2.0 * (0..4).map(|k| a[k] * b[k]).sum::<f64>().abs().min(1.0).acos()
}

/// The two hulls on their way from one step to the next, the start left out and the end kept, no corner of one moving
/// further against the other than `SAMPLE` between two of them.
pub(super) fn way(was: &[Car; 2], now: &[Car; 2]) -> impl Iterator<Item = [Hull; 2]> {
    let moved = norm(sub(sub(now[1].at, was[1].at), sub(now[0].at, was[0].at)));
    let turned: f64 = (0..2).map(|c| angle(was[c].turn, now[c].turn) * norm(CAR_HALF)).sum();
    // Far apart, the way is one piece: nothing can meet on it.
    let far = norm(sub(was[1].at, was[0].at)) > 2.0 * norm(CAR_HALF) + moved + 1.0;
    let n = if far { 1 } else { ((moved + turned) / SAMPLE).ceil().clamp(1.0, 4000.0) as usize };
    let (was, now) = (*was, *now);
    (1..=n).map(move |i| {
        let t = i as f64 / n as f64;
        [blend(&was[0], &now[0], t), blend(&was[1], &now[1], t)]
    })
}

/// The middle of what of one hull's surface lies within `MET` of the other.
fn contact_place(hulls: &[Hull; 2], places: &[V]) -> V {
    let (mut sum, mut count) = ([0.0; 3], 0);
    let mut nearest = (f64::MAX, [0.0; 3]);
    for (one, other) in [(0, 1), (1, 0)] {
        for &p in places {
            let p = hulls[one].world(p);
            // A place of the inner box stands the radius inside its own hull's surface.
            let far = hulls[other].distance(p) - ROUND;
            if far <= MET + 0.01 {
                sum = add(sum, p);
                count += 1;
            }
            if far < nearest.0 {
                nearest = (far, p);
            }
        }
    }
    if count == 0 { nearest.1 } else { mul(sum, 1.0 / f64::from(count)) }
}

/// The speed at which the cars close along `n`, from the first to the second, each taken at its own place.
fn closing(cars: &[Car; 2], places: [V; 2], n: V) -> f64 {
    dot(sub(cars[0].speed_at(places[0]), cars[1].speed_at(places[1])), n)
}

/// A place as our own ray takes it: a chunk, and metres from its low corner.
fn position(p: V) -> MorkPosition {
    let chunk = p.map(|c| (c / 8.0).floor());
    let offset = [0, 1, 2].map(|k| ((p[k] - chunk[k] * 8.0) as f32).clamp(0.0, 7.999_999));
    MorkPosition { chunk: chunk.map(|c| c as i32), offset }
}

/// How far each of a car's springs is pressed, as its wheels' rays would find our ground.
pub(super) fn pressed(held: &Held, car: &Car) -> [f64; 4] {
    let [ahead, up, side] = geom::axes(car.turn);
    let down = [0, 1, 2].map(|k| (-up[k] * f64::from(i16::MAX)).round() as i16);
    std::array::from_fn(|i| {
        let mount = [if i < 2 { MOUNT[0] } else { -MOUNT[0] }, MOUNT[1], if i % 2 == 0 { MOUNT[2] } else { -MOUNT[2] }];
        let from = add(car.at, add(add(mul(ahead, mount[0]), mul(up, mount[1])), mul(side, mount[2])));
        let Cast::Hit(hit) = cast(&position(from), down, RAY as f32, held) else { return 0.0 };
        let normal = match hit.kind {
            HitKind::Inside => return 0.0,
            HitKind::Face(out) => out.map(f64::from),
            HitKind::Facet(grows) => unit(grows.map(|g| -f64::from(g))),
        };
        // A wall holds no wheel up.
        if dot(normal, up) < WALL { 0.0 } else { (RAY - f64::from(hit.distance)).max(0.0) }
    })
}

/// Our ground as the judge asks it, with a gathering of its own for each place that moves.
struct Under<'a> {
    site: Site,
    held: &'a Held,
    middle: [Judge<'a>; 2],
    hulls: [Judge<'a>; 2],
}

/// Whether the place is in the solid. Far from the ground's surface no gathering is asked.
fn solid(judge: &mut Judge<'_>, site: Site, p: V) -> bool {
    let h = site.height(p[0], p[2]);
    if p[1] < h - 2.0 {
        return true;
    }
    p[1] < h + site.above() && judge.solid(p)
}

impl<'a> Under<'a> {
    fn new(site: Site, held: &'a Held) -> Self {
        let judge = |_| Judge::new(held);
        Self { site, held, middle: std::array::from_fn(judge), hulls: std::array::from_fn(judge) }
    }

    /// Whether any place of car `c`'s inner box is in the ground or a wall: its hull is then over `ROUND` in it.
    fn hull_in(&mut self, c: usize, hull: &Hull, places: &[V]) -> bool {
        // A hull whose corners are all well clear of the ground and on this side of any wall has nothing in them.
        let clear =
            hull.corners().iter().all(|&p| p[1] > self.site.height(p[0], p[2]) + 0.2 && self.site.clear_of_wall(p));
        !clear && places.iter().any(|&p| solid(&mut self.hulls[c], self.site, hull.world(p)))
    }

    /// Whether the hull, its radius round it, is within `TOUCHING` of the ground or of a wall.
    fn near(&self, hull: &Hull, places: &[V]) -> bool {
        let wall = self.site.wall();
        hull.corners().into_iter().chain(places.iter().map(|&p| hull.world(p))).any(|p| {
            let over = (p[1] - self.site.height(p[0], p[2])) * self.site.normal_of_ground(p)[1];
            over - ROUND <= TOUCHING
                || wall.is_some_and(|(axis, face)| {
                    let beside = (face - p[axis]).max(p[axis] - face - 0.5).max(0.0);
                    beside.hypot((p[1] - WALL_TOP).max(0.0)) - ROUND <= TOUCHING
                })
        })
    }

    /// How deep a hull that is in the solid is in it, m: `ROUND` at least.
    fn depth(&self, hull: &Hull) -> f64 {
        let [ground, wall] = self.depths(hull);
        ground.max(wall).max(ROUND)
    }

    /// How deep the hull is in the ground, and in a wall below its top: what the pushing apart is told by.
    fn depths(&self, hull: &Hull) -> [f64; 2] {
        let corners = hull.corners();
        let low = corners
            .iter()
            .map(|&p| (p[1] - self.site.height(p[0], p[2])) * self.site.normal_of_ground(p)[1])
            .fold(f64::MAX, f64::min);
        let ground = (ROUND - low).max(0.0);
        let wall = self.site.wall().map_or(0.0, |(axis, face)| {
            corners
                .iter()
                .filter(|p| p[1] < WALL_TOP)
                .map(|p| (p[axis] + ROUND - face).min(face + 0.5 + ROUND - p[axis]))
                .fold(0.0, f64::max)
        });
        [ground, wall]
    }
}

/// What a car holds, in joules, by kind: moving, turning, its springs, its tyres' bend and its height.
#[derive(Clone, Copy, Default)]
pub(super) struct Energy {
    moving: f64,
    turning: f64,
    springs: f64,
    tyres: f64,
    height: f64,
}

impl Energy {
    fn all(&self) -> f64 {
        self.moving + self.turning + self.springs + self.tyres + self.height
    }

    fn add(&mut self, other: Self) {
        self.moving += other.moving;
        self.turning += other.turning;
        self.springs += other.springs;
        self.tyres += other.tyres;
        self.height += other.height;
    }
}

fn energy(car: &Car, pressed: [f64; 4]) -> Energy {
    let axes = geom::axes(car.turn);
    let dims = CAR_HALF.map(|h| 2.0 * h);
    let turning = (0..3)
        .map(|k| {
            let inertia = CAR_MASS / 12.0 * (dims[(k + 1) % 3].powi(2) + dims[(k + 2) % 3].powi(2));
            0.5 * inertia * dot(car.spin, axes[k]).powi(2)
        })
        .sum();
    let omega = std::f64::consts::TAU * SPRING_HZ;
    let rate = CAR_MASS / 4.0 * omega * omega;
    let hold = std::f64::consts::TAU * 1.5;
    let bend = CAR_MASS / 4.0 * hold * hold;
    Energy {
        moving: 0.5 * CAR_MASS * dot(car.velocity, car.velocity),
        turning,
        springs: pressed.iter().map(|c| 0.5 * rate * c * c).sum(),
        tyres: car.tread.iter().map(|t| 0.5 * bend * (t[0] * t[0] + t[1] * t[1])).sum(),
        height: CAR_MASS * GRAVITY * car.at[1],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Rule {
    NotANumber,
    Jumped,
    PassedThrough,
    ThroughGround,
    Missed,
    NoResponse,
    EnergyStep,
    EnergyStands,
    InCarLate,
    InGroundLate,
    Deep,
    Long,
    MiddleInside,
}

impl Rule {
    pub(super) const ALL: [Self; 13] = [
        Self::NotANumber,
        Self::Jumped,
        Self::PassedThrough,
        Self::ThroughGround,
        Self::Missed,
        Self::NoResponse,
        Self::EnergyStep,
        Self::EnergyStands,
        Self::InCarLate,
        Self::InGroundLate,
        Self::Deep,
        Self::Long,
        Self::MiddleInside,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::NotANumber => "not a number",
            Self::Jumped => "farther than its speed",
            Self::PassedThrough => "cars through each other",
            Self::ThroughGround => "through ground or wall",
            Self::Missed => "missed or stopped short",
            Self::NoResponse => "no response",
            Self::EnergyStep => "energy rose in a step",
            Self::EnergyStands => "energy above before",
            Self::InCarLate => "left in the other",
            Self::InGroundLate => "left in ground or wall",
            Self::Deep => "over 25 cm in one another",
            Self::Long => "over 5 cm for over 15 ticks",
            Self::MiddleInside => "a middle inside the other",
        }
    }

    /// Whether a few of a group may break it: the two depths that pass.
    pub(super) fn counted(self) -> bool {
        matches!(self, Self::Deep | Self::Long)
    }

    /// Whether the rule allows none. A middle inside the other is only told.
    pub(super) fn never(self) -> bool {
        !self.counted() && self != Self::MiddleInside
    }
}

/// A broken rule: the first step, the worst step, and by how much there, in the rule's own unit.
#[derive(Clone, Copy)]
pub(super) struct Found {
    pub(super) rule: Rule,
    pub(super) step: usize,
    pub(super) worst: usize,
    pub(super) value: f64,
}

/// What a run showed besides the rules.
#[derive(Clone, Default)]
pub(super) struct Verdict {
    pub(super) found: Vec<Found>,
    /// Why the run doesn't count, where it doesn't.
    pub(super) invalid: Option<String>,
    pub(super) contact: Option<usize>,
    pub(super) closest: f64,
    pub(super) deepest: f64,
    /// The longest run of steps over 5 cm in one another.
    pub(super) long: usize,
    /// The speed of closing at the place of contact before it and a tick after.
    pub(super) closing: [f64; 2],
    /// The largest rise from one step to the next, J, and the most the energy stood above where it was before, J.
    pub(super) rise: f64,
    pub(super) above: f64,
    /// The furthest a middle went past its speed and the pushing apart, m, what is allowed beside them not taken off.
    pub(super) past: f64,
    /// The steps in which a car near something went past them by more than `OVER` and no more than `OVER_NEAR`, the
    /// largest such in m, and its step.
    pub(super) told_steps: usize,
    pub(super) told_most: f64,
    pub(super) told_at: usize,
    /// The most that one car went past them within any second, m: all steps, and the told ones alone.
    pub(super) gained: f64,
    pub(super) gained_told: f64,
    /// The step from which both were still for a second, the first time, and whether they are at the end.
    pub(super) still: Option<usize>,
    pub(super) still_at_end: bool,
    /// The first step in which a hull was within 2 cm of the wall.
    pub(super) wall_touched: Option<usize>,
    pub(super) end_speeds: [f64; 2],
}

struct Contact {
    /// From the first to the second, in the world.
    way: V,
    /// The place in each car's own frame.
    places: [V; 2],
    /// What the cars held in the step before.
    before: Energy,
    moving_before: f64,
}

struct Episode {
    /// The way from the first to the second as they came into one another, in the second's frame.
    entry: V,
    depth: f64,
}

pub(super) struct Referee<'a> {
    under: Under<'a>,
    places: Vec<V>,
    /// The step before which the drive is cut.
    cut: usize,
    /// The last step of the run.
    end: usize,
    was: Option<([Car; 2], Energy)>,
    contact: Option<Contact>,
    /// The way from the first to the second in the last sample.
    last_way: V,
    episode: Option<Episode>,
    over: usize,
    /// What each car went past its way in each of the last second's steps: all of it, and where it was told.
    lately: [VecDeque<[f64; 2]>; 2],
    still_from: Option<usize>,
    out: Verdict,
}

impl<'a> Referee<'a> {
    /// `touch` is the step in which the hulls of the cars driven alone would touch; the drive is cut before `cut`.
    pub(super) fn new(site: Site, held: &'a Held, touch: usize, cut: usize) -> Self {
        Self {
            under: Under::new(site, held),
            places: surface(0.1),
            cut,
            end: touch + WATCHED,
            was: None,
            contact: None,
            last_way: [1.0, 0.0, 0.0],
            episode: None,
            over: 0,
            lately: Default::default(),
            still_from: None,
            out: Verdict { closest: f64::MAX, ..Verdict::default() },
        }
    }

    /// The last step to run: 20 s after contact, or without one after the step the cars alone would have touched.
    pub(super) fn end(&self) -> usize {
        self.end
    }

    fn find(&mut self, rule: Rule, step: usize, value: f64) {
        match self.out.found.iter_mut().find(|f| f.rule == rule) {
            Some(found) if value > found.value => (found.worst, found.value) = (step, value),
            Some(_) => {}
            None => self.out.found.push(Found { rule, step, worst: step, value }),
        }
    }

    /// Takes the state after step `i`. True where the run is over before its end: a state that is no number, or a car
    /// off the ground built for it, can't be judged further.
    pub(super) fn step(&mut self, i: usize, now: &[Car; 2]) -> bool {
        let now = *now;
        if !now.iter().all(Car::finite) {
            self.out.found.clear();
            self.find(Rule::NotANumber, i, 1.0);
            return true;
        }
        if !now.iter().all(|c| self.under.site.built_at(c.at)) {
            self.out.invalid = Some(format!("a car has left the ground built for it in step {i}"));
            return true;
        }
        let mut held = Energy::default();
        for car in &now {
            held.add(energy(car, pressed(self.under.held, car)));
        }
        let hulls = now.map(|c| c.hull());
        let Some((was, energy_was)) = self.was.replace((now, held)) else {
            self.last_way = between(&hulls[0], &hulls[1]).1;
            return false;
        };
        self.jumped(i, &was, &now);
        self.way_between(i, &was, &now, energy_was);
        self.ground(i, &was, &now);
        self.overlap(i, &hulls);
        self.energy(i, held, energy_was);
        self.response(i, &now, &hulls);
        self.wall(i, &hulls);
        let speeds = now.map(|c| norm(c.velocity));
        self.out.end_speeds = speeds;
        self.out.still_at_end = false;
        if self.out.contact.is_some() && speeds.iter().all(|&s| s < 0.05) {
            let from = *self.still_from.get_or_insert(i);
            if i - from >= 30 * TICK {
                self.out.still.get_or_insert(from);
                self.out.still_at_end = true;
            }
        } else {
            self.still_from = None;
        }
        false
    }

    /// How far each middle ended from the way its speed would take it, a way the engine's sweep may shorten, past what
    /// the pushing apart can add; with the speed after the step or before it, whichever fits better.
    fn jumped(&mut self, i: usize, was: &[Car; 2], now: &[Car; 2]) {
        let mut told = None::<f64>;
        for c in 0..2 {
            let other = 1 - c;
            let went = sub(now[c].at, was[c].at);
            let past = [was[c].velocity, now[c].velocity].map(|v| {
                let reach = mul(v, STEP);
                let long = dot(reach, reach);
                let share = if long > 0.0 { (dot(went, reach) / long).clamp(0.0, 1.0) } else { 0.0 };
                let off = norm(sub(went, mul(reach, share)));
                // What the step's mending sees: the hulls where the speeds alone have taken them. Those are the speeds
                // after the step, or where the sweep has changed them since, nearer those before it, so the other
                // car is asked at both, where it ended, which is short of both where the sweep held it back, and the
                // hulls as they were besides.
                let mine = Hull::of(add(was[c].at, reach), now[c].turn);
                let car = [was[other].velocity, now[other].velocity]
                    .map(|v| -between(&mine, &Hull::of(add(was[other].at, mul(v, STEP)), now[other].turn)).0)
                    .into_iter()
                    .chain([-between(&mine, &now[other].hull()).0])
                    .fold(-between(&was[c].hull(), &was[other].hull()).0, f64::max);
                let [ground, wall] = self.under.depths(&mine);
                let [ground_was, wall_was] = self.under.depths(&was[c].hull());
                off - pushed(car, 0.5) - pushed(ground.max(ground_was), 1.0) - pushed(wall.max(wall_was), 1.0)
            });
            let past = past[0].min(past[1]);
            self.out.past = self.out.past.max(past);
            let mut within = 0.0;
            if past > OVER {
                if past <= OVER_NEAR && self.near_something(c, was, now) {
                    within = past;
                    told = Some(told.map_or(past, |most: f64| most.max(past)));
                } else {
                    self.find(Rule::Jumped, i, past);
                }
            }
            self.gain(c, [past.max(0.0), within]);
        }
        if let Some(most) = told {
            self.out.told_steps += 1;
            if most > self.out.told_most {
                (self.out.told_most, self.out.told_at) = (most, i);
            }
        }
    }

    /// Whether car `c`'s hull is within `TOUCHING` of the other, of the ground or of a wall, before the step or after.
    fn near_something(&self, c: usize, was: &[Car; 2], now: &[Car; 2]) -> bool {
        [was, now].into_iter().any(|cars| {
            between(&cars[0].hull(), &cars[1].hull()).0 <= TOUCHING || self.under.near(&cars[c].hull(), &self.places)
        })
    }

    fn gain(&mut self, c: usize, step: [f64; 2]) {
        let lately = &mut self.lately[c];
        lately.push_back(step);
        if lately.len() > SECOND {
            lately.pop_front();
        }
        let sum = |k: usize| lately.iter().map(|s| s[k]).sum::<f64>();
        self.out.gained = self.out.gained.max(sum(0));
        self.out.gained_told = self.out.gained_told.max(sum(1));
    }

    /// The rules of the way from one step to the next.
    fn way_between(&mut self, i: usize, was: &[Car; 2], now: &[Car; 2], energy_was: Energy) {
        for hulls in way(was, now) {
            let (gap, n) = between(&hulls[0], &hulls[1]);
            self.out.closest = self.out.closest.min(gap);
            if gap <= MET && self.contact.is_none() {
                self.meet(i, was, &hulls, if gap > 0.0 { n } else { self.last_way }, energy_was);
            }
            if gap < 0.0 {
                let entry = hulls[1].turned_in(self.last_way);
                let episode = self.episode.get_or_insert(Episode { entry, depth: 0.0 });
                episode.depth = episode.depth.max(-gap);
                if hulls[0].holds(hulls[1].at) || hulls[1].holds(hulls[0].at) {
                    self.find(Rule::MiddleInside, i, -gap);
                }
            } else if let Some(episode) = self.episode.take() {
                // Out on the other side: the way that parts them is now nearer to the opposite of the way they came in
                // than to square across it.
                let exit = hulls[1].turned_in(n);
                if episode.depth > 0.05 && dot(episode.entry, exit) < -std::f64::consts::FRAC_1_SQRT_2 {
                    self.find(Rule::PassedThrough, i, episode.depth);
                }
            }
            self.last_way = n;
        }
    }

    fn meet(&mut self, i: usize, was: &[Car; 2], hulls: &[Hull; 2], n: V, before: Energy) {
        let p = contact_place(hulls, &self.places);
        let places = [hulls[0].local(p), hulls[1].local(p)];
        self.out.contact = Some(i);
        self.out.closing[0] = closing(was, places, n);
        let moving_before = 0.5 * CAR_MASS * was.iter().map(|c| dot(c.velocity, c.velocity)).sum::<f64>();
        self.contact = Some(Contact { way: n, places, before, moving_before });
        self.end = i + WATCHED;
        if i < self.cut + TICK {
            self.out.invalid = Some(format!(
                "{} whole steps between the cut and contact in step {i}, not {TICK}",
                i.saturating_sub(self.cut)
            ));
        }
    }

    fn ground(&mut self, i: usize, was: &[Car; 2], now: &[Car; 2]) {
        for c in 0..2 {
            self.through(i, c, &was[c], &now[c]);
            let hull = now[c].hull();
            if self.late(i) && self.under.hull_in(c, &hull, &self.places) {
                let deep = self.under.depth(&hull);
                self.find(Rule::InGroundLate, i, deep);
            }
        }
    }

    /// Whether the car's way crosses the solid itself: its middle under the ground or in the wall, or a place of its
    /// hull out of the wall by the far face.
    fn through(&mut self, i: usize, c: usize, was: &Car, now: &Car) {
        let site = self.under.site;
        let moved = norm(sub(now.at, was.at)) + angle(was.turn, now.turn) * norm(CAR_HALF);
        let n = (moved / SAMPLE).ceil().clamp(1.0, 200.0) as usize;
        let mut last = was.hull();
        for k in 1..=n {
            let hull = blend(was, now, k as f64 / n as f64);
            if solid(&mut self.under.middle[c], site, hull.at) {
                let deep = self.under.depth(&hull);
                self.find(Rule::ThroughGround, i, deep);
            }
            if let Some((axis, face)) = site.wall()
                && hull.at[axis] + norm(CAR_HALF) > face
            {
                let out = self.places.iter().any(|&p| {
                    let (from, to) = (last.world(p), hull.world(p));
                    from[axis] > face
                        && from[axis] < face + 0.5
                        && from[1] < WALL_TOP
                        && to[axis] >= face + 0.5
                        && to[1] < WALL_TOP
                });
                if out {
                    let deep = self.under.depth(&hull);
                    self.find(Rule::ThroughGround, i, deep);
                }
            }
            last = hull;
        }
    }

    /// Whether the step is 5 s after contact, or of the last second watched.
    fn late(&self, i: usize) -> bool {
        self.out.contact.is_some_and(|at| i == at + 150 * TICK) || i + 30 * TICK > self.end
    }

    fn overlap(&mut self, i: usize, hulls: &[Hull; 2]) {
        let depth = -between(&hulls[0], &hulls[1]).0;
        self.out.deepest = self.out.deepest.max(depth);
        if depth > 0.25 {
            self.find(Rule::Deep, i, depth);
        }
        self.over = if depth > 0.05 { self.over + 1 } else { 0 };
        self.out.long = self.out.long.max(self.over);
        if self.over > 15 * TICK {
            self.find(Rule::Long, i, self.over as f64);
        }
        if self.late(i) && depth > 0.05 {
            self.find(Rule::InCarLate, i, depth);
        }
    }

    fn energy(&mut self, i: usize, held: Energy, was: Energy) {
        let Some(contact) = &self.contact else { return };
        let k0 = contact.moving_before;
        let rise = held.all() - was.all();
        let above = held.all() - contact.before.all();
        self.out.rise = self.out.rise.max(rise);
        self.out.above = self.out.above.max(above);
        if rise > 0.01 * k0 {
            self.find(Rule::EnergyStep, i, rise);
        }
        if above > (0.02 * k0).max(500.0) {
            self.find(Rule::EnergyStands, i, above);
        }
    }

    fn response(&mut self, i: usize, now: &[Car; 2], hulls: &[Hull; 2]) {
        let (Some(at), Some(contact)) = (self.out.contact, &self.contact) else { return };
        if i != at + TICK {
            return;
        }
        let (way, places) = (contact.way, contact.places);
        self.out.closing[1] = closing(now, places, way);
        let [before, after] = self.out.closing;
        if before > 0.0 && after >= 0.1 * before && shadows_overlap(hulls, way) {
            self.find(Rule::NoResponse, i, after / before);
        }
    }

    fn wall(&mut self, i: usize, hulls: &[Hull; 2]) {
        let Some((axis, face)) = self.under.site.wall() else { return };
        let mut along = [0.0; 3];
        along[axis] = 1.0;
        if hulls
            .iter()
            .any(|h| face - (h.at[axis] + h.reach(along)) <= 0.02 && h.at[1] - h.reach([0.0, 1.0, 0.0]) < WALL_TOP)
        {
            self.out.wall_touched.get_or_insert(i);
        }
    }

    pub(super) fn verdict(mut self) -> Verdict {
        let cut_short = self.out.invalid.is_some() || self.out.found.iter().any(|f| f.rule == Rule::NotANumber);
        if !cut_short && self.out.closest > MET {
            let closest = self.out.closest;
            self.find(Rule::Missed, self.end, closest);
        }
        self.out.found.sort_by_key(|f| f.rule);
        self.out
    }
}
