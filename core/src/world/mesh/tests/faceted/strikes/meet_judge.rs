//! The judge of two cars that meet. It is told places, turns, speeds and spins after every step, the bend of our own
//! tyres, and how the engine says it moved each car (`Record`). It asks the engine nothing else: the hulls are
//! `meet_hulls`, its ground is our `ChunkGround`, and what the springs hold it finds by casting its own ray on our
//! facets.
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

/// How far a car's move may be beside the way of the speed it was moved by, and longer than the speeds before and after
/// the step give, m.
const OVER: f64 = 0.005;
/// How much further a car may be pushed apart than its hull is in something, m.
const PUSH_ROOM: f64 = 0.02;
/// A push over this is told, m.
const TOLD: f64 = 0.005;
/// The steps of a second, over which a car's pushes are summed.
const SECOND: usize = 90;
/// The meetings' penetration slop, m.
pub(super) const SLOP: f64 = 0.005;

/// How the engine says one step moved a car.
#[derive(Clone, Copy)]
pub(super) struct Record {
    /// The speed it was moved by.
    pub(super) by: V,
    /// Its pose after the move and the sweeps, before it was pushed out of what it was in.
    pub(super) at: V,
    pub(super) turn: Quat,
}

/// One car as it is after a step.
#[derive(Clone, Copy)]
pub(super) struct Car {
    pub(super) at: V,
    pub(super) turn: Quat,
    pub(super) velocity: V,
    pub(super) spin: V,
    pub(super) tread: [[f64; 2]; 4],
    /// `None` where the step did not move it, as it slept.
    pub(super) record: Option<Record>,
}

impl Car {
    pub(super) fn finite(&self) -> bool {
        self.at
            .iter()
            .chain(&self.turn)
            .chain(&self.velocity)
            .chain(&self.spin)
            .chain(self.tread.iter().flatten())
            .chain(self.record.iter().flat_map(|r| r.by.iter().chain(&r.at).chain(&r.turn)))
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
pub(super) struct Under<'a> {
    pub(super) site: Site,
    pub(super) held: &'a Held,
    middle: [Judge<'a>; 2],
    hulls: [Judge<'a>; 2],
}

/// Whether the place is in the solid. Far from the ground's surface no gathering is asked.
pub(super) fn solid(judge: &mut Judge<'_>, site: Site, p: V) -> bool {
    let h = site.height(p[0], p[2]);
    if p[1] < h - 2.0 {
        return true;
    }
    p[1] < h + site.above() && judge.solid(p)
}

impl<'a> Under<'a> {
    pub(super) fn new(site: Site, held: &'a Held) -> Self {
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

    /// How deep a hull that is in the solid is in it, m: `ROUND` at least.
    fn depth(&self, hull: &Hull) -> f64 {
        let [ground, wall] = self.depths(hull);
        ground.max(wall).max(ROUND)
    }

    /// How deep the hull is in the ground, and in a wall below its top.
    pub(super) fn depths(&self, hull: &Hull) -> [f64; 2] {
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
    pub(super) fn all(&self) -> f64 {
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

pub(super) fn energy(car: &Car, pressed: [f64; 4]) -> Energy {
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
    /// The furthest a car's move was beside the way of the speed it was moved by, and longer than the speeds before and
    /// after the step give, m.
    pub(super) beside: f64,
    pub(super) longer: f64,
    /// The furthest a car was pushed past how deep its hull was in something, m.
    pub(super) past: f64,
    /// The steps in which a car was pushed over `TOLD`, the largest such push, m, and its step.
    pub(super) told_steps: usize,
    pub(super) told_most: f64,
    pub(super) told_at: usize,
    /// The most that one car was pushed within any second, m: the told pushes, and all.
    pub(super) second_told: f64,
    pub(super) second_all: f64,
    /// The step from which both were still for a second, the first time, and whether they are at the end.
    pub(super) still: Option<usize>,
    pub(super) still_at_end: bool,
    /// The first step in which a hull was within 2 cm of the wall.
    pub(super) wall_touched: Option<usize>,
    pub(super) end_speeds: [f64; 2],
}

#[derive(Clone, Copy)]
struct Contact {
    /// From the first to the second, in the world.
    way: V,
    /// The place in each car's own frame.
    places: [V; 2],
    /// What the cars held in the step before.
    before: Energy,
    moving_before: f64,
}

/// One overlap of the two hulls, along each axis of the second car.
#[derive(Clone, Copy)]
struct Episode {
    /// Where the first one's middle was as it began, and in the last sample, in the hulls' joint reaches.
    entry: V,
    last: V,
    /// The deepest they were in a sample in which the middles had passed each other.
    passing: V,
}

/// Where the first hull's middle is along each axis of the second, told from the second's, in the two hulls' joint
/// reach along that axis.
fn aside(hulls: &[Hull; 2]) -> V {
    let l = hulls[1].local(hulls[0].at);
    [0, 1, 2].map(|k| l[k] / (hulls[0].reach(hulls[1].axes[k]) + hulls[1].reach(hulls[1].axes[k])))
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
    /// What each car was pushed in each of the last second's steps: where it was told, and all of it.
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

    /// This referee with all it has seen, to judge a run that goes on from here as another of its own.
    #[allow(dead_code, reason = "unfinished: the crash kind takes it")]
    pub(super) fn fork(&self) -> Self {
        Self {
            // The gatherings hold nothing but what was last looked up.
            under: Under::new(self.under.site, self.under.held),
            places: self.places.clone(),
            cut: self.cut,
            end: self.end,
            was: self.was,
            contact: self.contact,
            last_way: self.last_way,
            episode: self.episode,
            over: self.over,
            lately: self.lately.clone(),
            still_from: self.still_from,
            out: self.out.clone(),
        }
    }

    /// The step of contact, once there was one.
    #[allow(dead_code, reason = "unfinished: the crash kind takes it")]
    pub(super) fn contact(&self) -> Option<usize> {
        self.out.contact
    }

    /// The rules broken so far.
    #[allow(dead_code, reason = "unfinished: the crash kind takes it")]
    pub(super) fn found(&self) -> &[Found] {
        &self.out.found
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

    /// Each car's move in the step: by the way the engine says it went, on the line of the speed it was moved by and no
    /// longer than the speeds before and after give; then by how far it was pushed, no further than its hull was in
    /// something where the way ended.
    fn jumped(&mut self, i: usize, was: &[Car; 2], now: &[Car; 2]) {
        let still = |c: usize| Record { by: [0.0; 3], at: was[c].at, turn: was[c].turn };
        let records = [0, 1].map(|c| now[c].record.unwrap_or_else(|| still(c)));
        let moved = records.map(|r| Hull::of(r.at, r.turn));
        let car = (-between(&moved[0], &moved[1]).0).max(0.0);
        let mut told = None::<f64>;
        for c in 0..2 {
            let went = sub(records[c].at, was[c].at);
            let reach = mul(records[c].by, STEP);
            let long = dot(reach, reach);
            let share = if long > 0.0 { (dot(went, reach) / long).clamp(0.0, 1.0) } else { 0.0 };
            let beside = norm(sub(went, mul(reach, share)));
            let longer = norm(went) - norm(was[c].velocity).max(norm(now[c].velocity)) * STEP;
            let push = norm(sub(now[c].at, records[c].at));
            let [ground, wall] = self.under.depths(&moved[c]);
            let past = push - (car + ground + wall);
            self.out.beside = self.out.beside.max(beside);
            self.out.longer = self.out.longer.max(longer);
            self.out.past = self.out.past.max(past);
            let excess = (beside - OVER).max(longer - OVER).max(past - PUSH_ROOM);
            if excess > 0.0 {
                self.find(Rule::Jumped, i, excess);
            }
            if push > TOLD {
                told = Some(told.map_or(push, |most: f64| most.max(push)));
            }
            self.gain(c, [if push > TOLD { push } else { 0.0 }, push]);
        }
        if let Some(most) = told {
            self.out.told_steps += 1;
            if most > self.out.told_most {
                (self.out.told_most, self.out.told_at) = (most, i);
            }
        }
    }

    fn gain(&mut self, c: usize, step: [f64; 2]) {
        let lately = &mut self.lately[c];
        lately.push_back(step);
        if lately.len() > SECOND {
            lately.pop_front();
        }
        let sum = |k: usize| lately.iter().map(|s| s[k]).sum::<f64>();
        self.out.second_told = self.out.second_told.max(sum(0));
        self.out.second_all = self.out.second_all.max(sum(1));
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
                let at = aside(&hulls);
                let episode = self.episode.get_or_insert(Episode { entry: at, last: at, passing: [0.0; 3] });
                for ((deepest, &now), &was) in episode.passing.iter_mut().zip(&at).zip(&episode.last) {
                    if (now < 0.0) != (was < 0.0) {
                        *deepest = deepest.max(-gap);
                    }
                }
                episode.last = at;
                if hulls[0].holds(hulls[1].at) || hulls[1].holds(hulls[0].at) {
                    self.find(Rule::MiddleInside, i, -gap);
                }
            } else if let Some(episode) = self.episode.take() {
                // Out on the other side than in: over half the joint reach away on one side as the overlap began and on
                // the other as it ended, and deep as the middles passed.
                let exit = aside(&hulls);
                for ((from, to), deep) in episode.entry.into_iter().zip(exit).zip(episode.passing) {
                    if from.abs() > 0.5 && to.abs() > 0.5 && from * to < 0.0 && deep > 0.05 {
                        self.find(Rule::PassedThrough, i, deep);
                    }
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
    /// hull, its radius round it, out of the wall by the far face.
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
                    // The place stands the radius inside the hull's surface.
                    let (from_side, to_side) = (from[axis] + ROUND, to[axis] + ROUND);
                    from_side > face
                        && from_side <= face + 0.5
                        && from[1] < WALL_TOP
                        && to_side > face + 0.5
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
