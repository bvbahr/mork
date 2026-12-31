//! The judge of two cars that meet. It is told places, turns, speeds and spins after every step, and the bend of our
//! own tyres, and it asks the engine nothing: the hulls are boxes of its own, its ground is our `ChunkGround`, and what
//! the springs hold it finds by walking down its own ground.
//!
//! The rules are those of the gate's part 1. A step's number is the number of steps run when the state was read.

use super::geom::{self, Kind, Quat, V, add, cross, dot, mul, norm, sub, unit};
use super::jolt_loads::{CAR_HALF, CAR_MASS, MOUNT, RAY, SPRING_HZ, WALL};
use super::judge::{Held, Judge};
use super::meetings::Site;

pub(super) const STEP: f64 = 1.0 / 90.0;
/// A tick's steps.
const TICK: usize = 3;
/// Cars that stop short of each other by more than this have not met.
const MET: f64 = 0.05;
/// The samples of a way between two steps move no corner further than this.
const SAMPLE: f64 = 0.05;
/// A centre may go this far past what its speed allows: what the solver moves a body out of another without speed.
const JUMP: f64 = 0.10;
const GRAVITY: f64 = 9.81;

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
        self.at.iter().chain(&self.turn).chain(&self.velocity).chain(&self.spin).all(|v| v.is_finite())
    }
}

/// The hull as a box: its middle and its own axes.
#[derive(Clone, Copy)]
pub(super) struct Hull {
    at: V,
    axes: [V; 3],
}

impl Hull {
    pub(super) fn of(at: V, turn: Quat) -> Self {
        Self { at, axes: geom::axes(turn) }
    }

    fn reach(&self, n: V) -> f64 {
        (0..3).map(|k| CAR_HALF[k] * dot(n, self.axes[k]).abs()).sum()
    }

    pub(super) fn local(&self, p: V) -> V {
        let d = sub(p, self.at);
        [0, 1, 2].map(|k| dot(d, self.axes[k]))
    }

    pub(super) fn world(&self, p: V) -> V {
        (0..3).fold(self.at, |out, k| add(out, mul(self.axes[k], p[k])))
    }

    fn distance(&self, p: V) -> f64 {
        let l = self.local(p);
        norm([0, 1, 2].map(|k| (l[k].abs() - CAR_HALF[k]).max(0.0)))
    }

    fn holds(&self, p: V) -> bool {
        let l = self.local(p);
        (0..3).all(|k| l[k].abs() < CAR_HALF[k])
    }

    pub(super) fn corners(&self) -> [V; 8] {
        std::array::from_fn(|i| self.world([0, 1, 2].map(|k| if i >> k & 1 == 0 { -CAR_HALF[k] } else { CAR_HALF[k] })))
    }
}

/// How far the hulls are apart along the axis that parts them most, of the fifteen of two boxes, and that axis, from
/// `a` to `b`. Negative: they overlap, by the least way that would part them. Where apart, never more than the distance.
pub(super) fn parted(a: &Hull, b: &Hull) -> (f64, V) {
    let between = sub(b.at, a.at);
    let mut best = (f64::MIN, [1.0, 0.0, 0.0]);
    let mut ask = |n: V| {
        let long = norm(n);
        if long < 1e-6 {
            return;
        }
        let n = mul(n, 1.0 / long);
        let along = dot(between, n);
        let gap = along.abs() - a.reach(n) - b.reach(n);
        if gap > best.0 {
            best = (gap, if along < 0.0 { mul(n, -1.0) } else { n });
        }
    };
    for k in 0..3 {
        ask(a.axes[k]);
        ask(b.axes[k]);
        for l in 0..3 {
            ask(cross(a.axes[k], b.axes[l]));
        }
    }
    best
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
fn contact_point(hulls: &[Hull; 2]) -> V {
    let surface = Kind::Hull.surface(0.0, 0.15);
    let (mut sum, mut count) = ([0.0; 3], 0);
    for (one, other) in [(0, 1), (1, 0)] {
        for &p in &surface {
            let p = hulls[one].world(p);
            if hulls[other].distance(p) <= MET + 0.01 {
                sum = add(sum, p);
                count += 1;
            }
        }
    }
    if count == 0 { mul(add(hulls[0].at, hulls[1].at), 0.5) } else { mul(sum, 1.0 / f64::from(count)) }
}

/// The speed at which the hulls close at `p` along `n`, from the first to the second, turning counted.
fn closing(cars: &[Car; 2], p: V, n: V) -> f64 {
    let at = |c: &Car| add(c.velocity, cross(c.spin, sub(p, c.at)));
    dot(sub(at(&cars[0]), at(&cars[1])), n)
}

/// Whether the hulls' shadows overlap both ways across `n`.
fn across(hulls: &[Hull; 2], n: V) -> bool {
    let other = if n[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let u = unit(cross(n, other));
    let v = cross(n, u);
    let between = sub(hulls[1].at, hulls[0].at);
    [u, v].iter().all(|&m| dot(between, m).abs() < hulls[0].reach(m) + hulls[1].reach(m))
}

/// Our ground as the judge asks it, with a gathering of its own for each place that moves.
struct Under<'a> {
    site: &'a Site,
    middle: [Judge<'a>; 2],
    wheels: [[Judge<'a>; 4]; 2],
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
    fn new(site: &'a Site, held: &'a Held) -> Self {
        let judge = |_| Judge::new(held);
        Self {
            site,
            middle: std::array::from_fn(judge),
            wheels: std::array::from_fn(|_| std::array::from_fn(judge)),
            hulls: std::array::from_fn(judge),
        }
    }

    /// How far each of car `c`'s springs is pressed, as its wheels' rays would find our ground.
    fn pressed(&mut self, c: usize, car: &Car) -> [f64; 4] {
        let [ahead, up, side] = geom::axes(car.turn);
        std::array::from_fn(|i| {
            let mount =
                [if i < 2 { MOUNT[0] } else { -MOUNT[0] }, MOUNT[1], if i % 2 == 0 { MOUNT[2] } else { -MOUNT[2] }];
            let from = add(car.at, add(add(mul(ahead, mount[0]), mul(up, mount[1])), mul(side, mount[2])));
            let at = |far: f64| sub(from, mul(up, far));
            let judge = &mut self.wheels[c][i];
            if solid(judge, *self.site, from) {
                return 0.0;
            }
            let steps = 14;
            let Some(hit) =
                (1..=steps).map(|k| RAY * f64::from(k) / f64::from(steps)).find(|&d| solid(judge, *self.site, at(d)))
            else {
                return 0.0;
            };
            let (mut low, mut high) = (hit - RAY / f64::from(steps), hit);
            for _ in 0..12 {
                let mid = f64::midpoint(low, high);
                if solid(judge, *self.site, at(mid)) {
                    high = mid;
                } else {
                    low = mid;
                }
            }
            // A wall holds no wheel up.
            if dot(self.site.normal(at(high)), up) < WALL { 0.0 } else { RAY - high }
        })
    }

    /// Whether any place of car `c`'s hull, made `by` smaller on every side, is in the ground or a wall.
    fn hull_in(&mut self, c: usize, hull: &Hull, by: f64, surface: &[V]) -> bool {
        // A hull whose corners are all clear of the ground and on this side of any wall has nothing in them.
        let clear =
            hull.corners().iter().all(|&p| p[1] > self.site.height(p[0], p[2]) + 0.2 && self.site.clear_of_wall(p));
        debug_assert!(by > 0.0);
        !clear && surface.iter().any(|&p| solid(&mut self.hulls[c], *self.site, hull.world(p)))
    }
}

/// What a car holds, in joules, by kind: moving, turning, its springs, its tyres' bend and its height.
#[derive(Clone, Copy, Default)]
pub(super) struct Energy {
    pub(super) moving: f64,
    pub(super) turning: f64,
    pub(super) springs: f64,
    pub(super) tyres: f64,
    pub(super) height: f64,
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
}

impl Rule {
    pub(super) const ALL: [Self; 12] = [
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
        }
    }

    /// Whether the rule allows none, or a few of a group.
    pub(super) fn never(self) -> bool {
        !matches!(self, Self::Deep | Self::Long)
    }
}

/// The first time a rule was broken: the step, and by how much, in the rule's own unit.
#[derive(Clone, Copy)]
pub(super) struct Found {
    pub(super) rule: Rule,
    pub(super) step: usize,
    pub(super) value: f64,
}

/// What a run showed besides the rules.
#[derive(Clone, Default)]
pub(super) struct Verdict {
    pub(super) found: Vec<Found>,
    pub(super) contact: Option<usize>,
    pub(super) closest: f64,
    pub(super) deepest: f64,
    /// The longest run of steps over 5 cm in one another.
    pub(super) long: usize,
    /// The speed of closing at the point of contact before it and a tick after.
    pub(super) closing: [f64; 2],
    /// The moving energy of both in the step before contact, J.
    pub(super) moving_before: f64,
    /// The largest rise from one step to the next, J, and the most the energy stood above where it was before, J.
    pub(super) rise: f64,
    pub(super) above: f64,
    /// The furthest a centre went past what its speed allows, m.
    pub(super) past: f64,
    /// The step from which both were still for a second.
    pub(super) still: Option<usize>,
    pub(super) end_speeds: [f64; 2],
}

pub(super) struct Referee<'a> {
    under: Under<'a>,
    surface: Vec<V>,
    /// The last step of the run.
    end: usize,
    was: Option<([Car; 2], Energy)>,
    /// What the cars held in the step before contact.
    before: Option<Energy>,
    /// The point and the normal of contact.
    touch: Option<(V, V)>,
    /// While the hulls overlap: the side of the second's frame the first came from.
    episode: Option<(V, f64)>,
    over: usize,
    still_from: Option<usize>,
    out: Verdict,
}

impl<'a> Referee<'a> {
    pub(super) fn new(site: &'a Site, held: &'a Held, end: usize) -> Self {
        Self {
            under: Under::new(site, held),
            surface: Kind::Hull.surface(0.05, 0.1),
            end,
            was: None,
            before: None,
            touch: None,
            episode: None,
            over: 0,
            still_from: None,
            out: Verdict { closest: f64::MAX, ..Verdict::default() },
        }
    }

    fn find(&mut self, rule: Rule, step: usize, value: f64) {
        match self.out.found.iter_mut().find(|f| f.rule == rule) {
            Some(found) => found.value = found.value.max(value),
            None => self.out.found.push(Found { rule, step, value }),
        }
    }

    /// Whether the run is over before its end: a state that is no number can't be judged further.
    pub(super) fn step(&mut self, i: usize, now: &[Car; 2]) -> bool {
        let now = *now;
        if !now.iter().all(Car::finite) {
            self.find(Rule::NotANumber, i, 1.0);
            return true;
        }
        let mut held = Energy::default();
        for (c, car) in now.iter().enumerate() {
            let pressed = self.under.pressed(c, car);
            held.add(energy(car, pressed));
        }
        let hulls = [0, 1].map(|c| Hull::of(now[c].at, now[c].turn));
        let Some((was, energy_was)) = self.was.replace((now, held)) else {
            return false;
        };
        self.way_between(i, &was, &now, energy_was);
        self.ground(i, &was, &now);
        self.overlap(i, &hulls);
        self.energy(i, held, energy_was);
        self.response(i, &now, &hulls);
        let speeds = now.map(|c| norm(c.velocity));
        self.out.end_speeds = speeds;
        if self.out.contact.is_some() && speeds.iter().all(|&s| s < 0.05) {
            let from = *self.still_from.get_or_insert(i);
            if self.out.still.is_none() && i - from >= 30 * TICK {
                self.out.still = Some(from);
            }
        } else {
            self.still_from = None;
        }
        false
    }

    /// The rules of the way from one step to the next.
    fn way_between(&mut self, i: usize, was: &[Car; 2], now: &[Car; 2], energy_was: Energy) {
        for c in 0..2 {
            let allowed = STEP * norm(was[c].velocity).max(norm(now[c].velocity));
            let past = norm(sub(now[c].at, was[c].at)) - allowed;
            self.out.past = self.out.past.max(past);
            if past > JUMP {
                self.find(Rule::Jumped, i, past);
            }
        }
        let mut last = [0, 1].map(|c| Hull::of(was[c].at, was[c].turn));
        for hulls in way(was, now) {
            let (gap, _) = parted(&hulls[0], &hulls[1]);
            self.out.closest = self.out.closest.min(gap);
            if gap <= MET && self.out.contact.is_none() {
                self.out.contact = Some(i);
                let p = contact_point(&hulls);
                // The axis that parted them before they were this near.
                let (_, n) = parted(&last[0], &last[1]);
                self.touch = Some((p, n));
                self.out.closing[0] = closing(was, p, n);
                self.out.moving_before = 0.5 * CAR_MASS * was.iter().map(|c| dot(c.velocity, c.velocity)).sum::<f64>();
                self.before = Some(energy_was);
            }
            if gap <= 0.0 {
                let frame = hulls[1];
                let seen = sub(frame.local(hulls[0].at), [0.0; 3]);
                match self.episode {
                    None => {
                        let (_, n) = parted(&last[0], &last[1]);
                        // In the second's frame, the way from the first to the second.
                        let n = [0, 1, 2].map(|k| dot(n, last[1].axes[k]));
                        self.episode = Some((n, dot(seen, n).signum()));
                    }
                    Some((n, side)) => {
                        if dot(seen, n) * side < 0.0 {
                            self.find(Rule::PassedThrough, i, dot(seen, n).abs());
                        }
                    }
                }
                // A middle inside the other hull is more than half way through.
                if hulls[0].holds(hulls[1].at) || hulls[1].holds(hulls[0].at) {
                    self.find(Rule::PassedThrough, i, -gap);
                }
            } else {
                self.episode = None;
            }
            last = hulls;
        }
    }

    fn ground(&mut self, i: usize, was: &[Car; 2], now: &[Car; 2]) {
        for c in 0..2 {
            let way = sub(now[c].at, was[c].at);
            let n = (norm(way) / SAMPLE).ceil().clamp(1.0, 200.0) as usize;
            let site = self.under.site;
            let inside =
                (1..=n).any(|k| solid(&mut self.under.middle[c], *site, add(was[c].at, mul(way, k as f64 / n as f64))));
            if inside {
                self.find(Rule::ThroughGround, i, 1.0);
            }
            let hull = Hull::of(now[c].at, now[c].turn);
            if hull.corners().iter().any(|&p| site.beyond_wall(p)) {
                self.find(Rule::ThroughGround, i, 2.0);
            }
            let late = self.out.contact.is_some_and(|at| i == at + 150 * TICK) || i + 30 * TICK >= self.end;
            if late && self.under.hull_in(c, &hull, 0.05, &self.surface) {
                self.find(Rule::InGroundLate, i, 0.05);
            }
        }
    }

    fn overlap(&mut self, i: usize, hulls: &[Hull; 2]) {
        let depth = -parted(&hulls[0], &hulls[1]).0;
        self.out.deepest = self.out.deepest.max(depth);
        if depth > 0.25 {
            self.find(Rule::Deep, i, depth);
        }
        self.over = if depth > 0.05 { self.over + 1 } else { 0 };
        self.out.long = self.out.long.max(self.over);
        if self.over > 15 * TICK {
            self.find(Rule::Long, i, self.over as f64);
        }
        let late = self.out.contact.is_some_and(|at| i == at + 150 * TICK) || i + 30 * TICK >= self.end;
        if late && depth > 0.05 {
            self.find(Rule::InCarLate, i, depth);
        }
    }

    fn energy(&mut self, i: usize, held: Energy, was: Energy) {
        let Some(before) = self.before else { return };
        let k0 = self.out.moving_before;
        let rise = held.all() - was.all();
        let above = held.all() - before.all();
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
        let (Some(at), Some((p, n))) = (self.out.contact, self.touch) else { return };
        if i != at + TICK {
            return;
        }
        let (gap, _) = parted(&hulls[0], &hulls[1]);
        let p = if gap <= MET { contact_point(hulls) } else { add(p, mul(now[1].velocity, STEP * TICK as f64)) };
        self.out.closing[1] = closing(now, p, n);
        if self.out.closing[1] > 0.1 * self.out.closing[0] && across(hulls, n) {
            self.find(Rule::NoResponse, i, self.out.closing[1] / self.out.closing[0]);
        }
    }

    pub(super) fn verdict(mut self) -> Verdict {
        if self.out.closest > MET {
            let closest = self.out.closest;
            self.find(Rule::Missed, self.end, closest);
        }
        self.out.found.sort_by_key(|f| f.rule);
        self.out
    }
}
