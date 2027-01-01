//! The judge of a struck heap: one car and crates. Part 1's *never*, asked of every body and every pair, with the
//! meetings' own hulls, ground and energy. What part 1 asks of two cars alone (a response, a meeting at all) is not
//! asked; a middle inside another is only told there, and so not judged here.
//!
//! A push is held against the ground's depth plus the deepest overlap with any other body where the move ended.

use std::collections::BTreeMap;

use super::super::geom::{self, Quat, V, dot, mul, norm, sub};
use super::super::jolt_loads::{CAR_HALF, CRATE_HALF, CRATE_MASS};
use super::super::judge::Held;
use super::super::meet_hulls::{Hull, ROUND, between};
use super::super::meet_judge::{self, MET, Rule, STEP, TICK, Under, WATCHED, energy, pressed, solid};
use super::super::meetings::Site;
use super::Saved;
use jolt_probe::Moved;

const OVER: f64 = 0.005;
const PUSH_ROOM: f64 = 0.02;
const STILL: f64 = 0.05;

/// One body after a step.
#[derive(Clone, Copy)]
pub(super) struct Body {
    pub(super) of: Saved,
    pub(super) record: Option<Moved>,
}

impl Body {
    fn half(&self) -> V {
        if self.of.car { CAR_HALF } else { [CRATE_HALF; 3] }
    }

    fn hull_at(&self, at: V, turn: Quat) -> Hull {
        Hull::boxed(at, turn, self.half())
    }

    fn hull(&self) -> Hull {
        self.hull_at(self.of.state.at, self.of.state.turn)
    }

    fn finite(&self) -> bool {
        let s = &self.of.state;
        s.at.iter().chain(&s.turn).chain(&s.velocity).chain(&s.spin).all(|v| v.is_finite())
    }
}

#[derive(Clone, Copy)]
struct Episode {
    entry: V,
    last: V,
    passing: V,
}

#[derive(Clone, Copy, Default)]
struct Total {
    moving: f64,
    all: f64,
}

pub(super) struct Referee<'a> {
    under: Under<'a>,
    was: Option<(Vec<Body>, Total)>,
    /// The step of the car's contact, and what the whole held and moved in the step before.
    contact: Option<(usize, Total)>,
    episodes: BTreeMap<(usize, usize), Episode>,
    still_from: Option<usize>,
    /// The first step from which every body was still for a second.
    pub(super) still: Option<usize>,
    pub(super) found: Vec<meet_judge::Found>,
    /// The furthest a move was beside its speed's way, past its speed, and pushed past the depth, m.
    pub(super) most: [f64; 3],
}

fn energy_of(held: &Held, bodies: &[Body]) -> Total {
    let mut out = Total::default();
    for body in bodies {
        let s = &body.of.state;
        let moving;
        if body.of.car {
            let car = meet_judge::Car {
                at: s.at,
                turn: s.turn,
                velocity: s.velocity,
                spin: s.spin,
                tread: body.of.tread,
                record: None,
            };
            out.all += energy(&car, pressed(held, &car)).all();
            moving = 0.5 * super::super::jolt_loads::CAR_MASS * dot(s.velocity, s.velocity);
        } else {
            let side = 2.0 * CRATE_HALF;
            moving = 0.5 * CRATE_MASS * dot(s.velocity, s.velocity);
            let turning = 0.5 * CRATE_MASS / 6.0 * side * side * dot(s.spin, s.spin);
            out.all += moving + turning + CRATE_MASS * 9.81 * s.at[1];
        }
        out.moving += moving;
    }
    out
}

impl<'a> Referee<'a> {
    pub(super) fn new(site: Site, held: &'a Held) -> Self {
        Self {
            under: Under::new(site, held),
            was: None,
            contact: None,
            episodes: BTreeMap::new(),
            still_from: None,
            still: None,
            found: Vec::new(),
            most: [0.0; 3],
        }
    }

    pub(super) fn fork(&self) -> Self {
        Self {
            under: Under::new(self.under.site, self.under.held),
            was: self.was.clone(),
            contact: self.contact,
            episodes: self.episodes.clone(),
            still_from: self.still_from,
            still: self.still,
            found: self.found.clone(),
            most: self.most,
        }
    }

    pub(super) fn contact(&self) -> Option<usize> {
        self.contact.map(|c| c.0)
    }

    fn find(&mut self, rule: Rule, step: usize, value: f64) {
        match self.found.iter_mut().find(|f| f.rule == rule) {
            Some(found) if value > found.value => (found.worst, found.value) = (step, value),
            Some(_) => {}
            None => self.found.push(meet_judge::Found { rule, step, worst: step, value }),
        }
    }

    /// Takes the state after step `i`.
    pub(super) fn step(&mut self, i: usize, now: Vec<Body>) {
        if !now.iter().all(Body::finite) {
            self.find(Rule::NotANumber, i, 1.0);
            return;
        }
        let held = energy_of(self.under.held, &now);
        let hulls: Vec<Hull> = now.iter().map(Body::hull).collect();
        let Some((was, energy_was)) = self.was.replace((now, held)) else { return };
        let now = self.was.as_ref().expect("just put").0.clone();
        self.jumped(i, &was, &now);
        let late = self.contact.is_some_and(|(at, _)| i == at + 150 * TICK || i + 30 * TICK > at + WATCHED);
        for (a, hull) in hulls.iter().enumerate() {
            let site = self.under.site;
            let mut middle = super::super::judge::Judge::new(self.under.held);
            if solid(&mut middle, site, hull.at) {
                let [ground, wall] = self.under.depths(hull);
                self.find(Rule::ThroughGround, i, ground.max(wall));
            }
            if late {
                let [ground, wall] = self.under.depths(hull);
                if ground.max(wall) > ROUND {
                    self.find(Rule::InGroundLate, i, ground.max(wall));
                }
            }
            for (b, other) in hulls.iter().enumerate().skip(a + 1) {
                let reach = norm(now[a].half()) + norm(now[b].half());
                if norm(sub(other.at, hull.at)) > reach + 0.5 {
                    self.episodes.remove(&(a, b));
                    continue;
                }
                let (gap, _) = between(hull, other);
                if self.contact.is_none() && now[a].of.car != now[b].of.car && gap <= MET {
                    self.contact = Some((i, energy_was));
                }
                if late && -gap > 0.05 {
                    self.find(Rule::InCarLate, i, -gap);
                }
                self.passing(i, (a, b), [hull, other], gap);
            }
        }
        if let Some((_, before)) = self.contact {
            let k0 = before.moving;
            if held.all - energy_was.all > 0.01 * k0 {
                self.find(Rule::EnergyStep, i, held.all - energy_was.all);
            }
            if held.all - before.all > (0.02 * k0).max(500.0) {
                self.find(Rule::EnergyStands, i, held.all - before.all);
            }
        }
        if self.contact.is_some() && now.iter().all(|b| norm(b.of.state.velocity) < STILL) {
            let from = *self.still_from.get_or_insert(i);
            if i - from >= 30 * TICK {
                self.still.get_or_insert(from);
            }
        } else {
            self.still_from = None;
        }
    }

    /// Out on the other side than in, deep as the middles passed.
    fn passing(&mut self, i: usize, pair: (usize, usize), hulls: [&Hull; 2], gap: f64) {
        let l = hulls[1].local(hulls[0].at);
        let at: V =
            std::array::from_fn(|k| l[k] / (hulls[0].reach(hulls[1].axes[k]) + hulls[1].reach(hulls[1].axes[k])));
        if gap < 0.0 {
            let episode = self.episodes.entry(pair).or_insert(Episode { entry: at, last: at, passing: [0.0; 3] });
            for ((deep, now), was) in episode.passing.iter_mut().zip(at).zip(episode.last) {
                if (now < 0.0) != (was < 0.0) {
                    *deep = deep.max(-gap);
                }
            }
            episode.last = at;
        } else if let Some(episode) = self.episodes.remove(&pair) {
            for (k, &to) in at.iter().enumerate() {
                let (from, deep) = (episode.entry[k], episode.passing[k]);
                if from.abs() > 0.5 && to.abs() > 0.5 && from * to < 0.0 && deep > 0.05 {
                    self.find(Rule::PassedThrough, i, deep);
                }
            }
        }
    }

    fn jumped(&mut self, i: usize, was: &[Body], now: &[Body]) {
        let records: Vec<([f64; 3], V, Quat)> = was
            .iter()
            .zip(now)
            .map(|(was, now)| {
                now.record.map_or(([0.0; 3], was.of.state.at, was.of.state.turn), |r| (r.by, r.at, r.turn))
            })
            .collect();
        let moved: Vec<Hull> = now.iter().zip(&records).map(|(b, r)| b.hull_at(r.1, r.2)).collect();
        for c in 0..now.len() {
            let went = sub(records[c].1, was[c].of.state.at);
            let reach = mul(records[c].0, STEP);
            let long = dot(reach, reach);
            let share = if long > 0.0 { (dot(went, reach) / long).clamp(0.0, 1.0) } else { 0.0 };
            let beside = norm(sub(went, mul(reach, share)));
            let speed = norm(was[c].of.state.velocity).max(norm(now[c].of.state.velocity));
            let longer = norm(went) - speed * STEP;
            let push = norm(sub(now[c].of.state.at, records[c].1));
            let past = if push > PUSH_ROOM {
                let mut deepest = 0.0_f64;
                for other in 0..now.len() {
                    if other != c && norm(sub(moved[other].at, moved[c].at)) < 4.0 {
                        deepest = deepest.max(-between(&moved[c], &moved[other]).0);
                    }
                }
                let [ground, wall] = self.under.depths(&moved[c]);
                push - (deepest + ground + wall)
            } else {
                0.0
            };
            for (most, v) in self.most.iter_mut().zip([beside, longer, past]) {
                *most = most.max(v);
            }
            let excess = (beside - OVER).max(longer - OVER).max(past - PUSH_ROOM);
            if excess > 0.0 {
                self.find(Rule::Jumped, i, excess);
            }
        }
        // The turns as the engine tells them are of length one.
        debug_assert!(now.iter().all(|b| (norm(geom::axes(b.of.state.turn)[0]) - 1.0).abs() < 1e-3));
    }
}
