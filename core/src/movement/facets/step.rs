//! One tick of a walking body on faceted ground: what bears it, the two legs of its walk in their parts, the ground
//! followed down, the slide down and along a face, a jump and a fall. Every move is a sweep, so the body never
//! overlaps the ground. Walking only: ladders and flight are not here, and nothing steps up onto a cube.

use super::slide::{Faces, Normal};
use super::{Aabb, Axis, BodyBox, Cells, Face, Ground, METRE, Sweep, VOXEL};
use crate::actors::position::MorkPosition;
use crate::content::MorkHabitus;
use crate::movement::{ActorState, MoveInput, walking};
use crate::world::ChunkPos;
use crate::world::coords::EDGE;

/// The most a body rises, or follows the ground down, in one part of a leg.
const PART: i32 = METRE / 16;
/// How far a body is let down to see whether steep ground under it lets it go.
const PROBE: i32 = METRE / 64;
/// The most parts a leg is walked in: past them it ends where it is.
const PARTS: usize = 64;
/// A climb that gets less than this of a longer way ends the leg for this tick.
const CRAWL: i32 = METRE / 1024;
/// The most times a fall is turned.
const TURNS: usize = 8;
/// The units a slide's rounding may leave between a body and the face it lies on.
const ROUNDING: i32 = 2;
/// How far past what a step's speeds reach its cells are gathered.
const MARGIN: i32 = METRE / 8;
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "a handful of voxels")]
const CHUNK: i32 = EDGE as i32 * VOXEL;

/// Told of what a step does, for tests and counts. Places are in units from the low corner of the chunk the body
/// began the step in.
pub trait Watch {
    /// A sweep the step made, with the box as it was before it.
    fn swept(&mut self, _body: &Aabb, _axis: Axis, _by: i32, _found: Sweep) {}
    /// A part of a walk that rose over a slope, by where the feet were and where they came to.
    fn lifted(&mut self, _from: [i32; 3], _to: [i32; 3]) {}
    /// A face that ended a leg short: the one in its way where the body stood; where a climb of that one was refused,
    /// the one that refused the climb's last try; where a climb got on by a crawl, the one that cut it short. Not the
    /// faces of a climb's other tries.
    fn ended(&mut self, _face: Face) {}
}

impl Watch for () {}

/// The least speed, in metres a second, that moves a body at every heading at `tick_hz`: the larger axis of a
/// diagonal gets 0.71 of it, and a tick moves whole units.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "a tick rate and 2^20 are exact in f32")]
pub fn least_speed(tick_hz: u32) -> f32 {
    // A hair over the root of two, for what the heading's sine and the products lose in f32.
    std::f32::consts::SQRT_2 * (1.0 + 4.0 * f32::EPSILON) * tick_hz as f32 / METRE as f32
}

/// The feet of a body at `position`, in units from its chunk's low corner. A position is put on the grid here.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "a chunk is 2^23 units")]
fn feet_of(position: &MorkPosition) -> [i32; 3] {
    position.offset.map(|metres| (metres * METRE as f32).round() as i32)
}

#[allow(clippy::cast_precision_loss, reason = "within a chunk, so exact in f32")]
fn position_of(chunk: [i32; 3], feet: [i32; 3]) -> MorkPosition {
    MorkPosition {
        chunk: std::array::from_fn(|i| chunk[i].wrapping_add(feet[i].div_euclid(CHUNK))),
        offset: feet.map(|c| c.rem_euclid(CHUNK) as f32 / METRE as f32),
    }
}

/// A speed's way in one tick, cut off to whole units.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "a tick's way of a bounded speed")]
fn units(speed: f32, dt: f32) -> i32 {
    (speed * dt * METRE as f32) as i32
}

/// The quotient away from zero.
fn away(of: i128, by: i128) -> i128 {
    (of.abs() + by - 1) / by * of.signum()
}

fn narrow(value: i128) -> i32 {
    i32::try_from(value).expect("no more than the way it is a share of")
}

/// The box and whether it is known to rest on what bears it, to go back to.
#[derive(Clone, Copy)]
struct At {
    body: Aabb,
    rests: bool,
}

/// What a fall did.
struct Fall {
    /// Whether it began against what was under the box.
    touched: bool,
    sank: i32,
    faces: Faces,
}

struct Walker<'a, W> {
    cells: &'a Cells,
    watch: &'a mut W,
    body: Aabb,
    /// The box lies against a face under it that bears it by itself, so no sweep has to ask.
    rests: bool,
    /// Where the body was last let down to see whether it is borne, and the answer: a leg asks at its end, and the
    /// step asks again there.
    asked: Option<([i32; 3], bool)>,
}

impl<W: Watch> Walker<'_, W> {
    fn go(&mut self, axis: Axis, by: i32) -> Sweep {
        if by == 0 {
            return Sweep { moved: 0, met: None };
        }
        let found = self.cells.sweep(&self.body, axis, by);
        self.watch.swept(&self.body, axis, by, found);
        self.body = self.body.moved(axis, found.moved);
        self.rests &= found.moved == 0;
        self.rests |= axis == Axis::Y && by < 0 && found.met.is_some_and(|face| self.bears(face));
        found
    }

    fn at(&self) -> At {
        At { body: self.body, rests: self.rests }
    }

    fn back(&mut self, at: At) {
        (self.body, self.rests) = (at.body, at.rests);
    }

    fn feet(&self) -> [i32; 3] {
        let [x, z] = [0, 2].map(|i| i32::midpoint(self.body.low[i], self.body.high[i]));
        [x, self.body.low[1], z]
    }

    /// Whether a face under a body bears it, whatever else is about.
    fn bears(&self, face: Face) -> bool {
        match face {
            Face::Cube(_) | Face::Cut | Face::Unread => true,
            Face::Facet(grows) => self.cells.limit.holds(grows),
        }
    }

    /// Lets the body down by `far`, turning the fall along every face that does not bear it.
    fn fall(&mut self, far: i32) -> Fall {
        let top = self.body.low[1];
        let first = self.go(Axis::Y, -far);
        // A slide rounds what it goes down to whole units, which may leave a body a unit or two over its face.
        let touched = first.moved >= -ROUNDING && first.met.is_some();
        let mut faces = Faces::default();
        // The fall that is still to be turned, and how much of it may go sideways.
        let mut left = far + first.moved;
        let mut aside = [far; 2];
        let mut on = match first.met {
            Some(face) if !self.bears(face) => {
                faces.add(normal(face, Axis::Y, false));
                true
            }
            _ => false,
        };
        for _ in 0..TURNS {
            if !on || left <= 0 {
                break;
            }
            let Some(way) = faces.way().filter(|way| way[1] != 0) else { break };
            let square: i128 = way.iter().map(|&c| i128::from(c) * i128::from(c)).sum();
            let down = i128::from(-way[1]);
            let drop = narrow(i128::from(left) * down * down / square);
            let across = [0, 2].map(|i| narrow(away(i128::from(left) * down * i128::from(way[i]), square)));
            if drop == 0 && across == [0; 2] {
                break;
            }
            (on, left) = self.turned(&mut faces, left, drop, across, &mut aside);
        }
        // `borne` reads how far a body sank, and would take a rise for support.
        debug_assert!(self.body.low[1] <= top, "a fall gained {} units", self.body.low[1] - top);
        Fall { touched, sank: top - self.body.low[1], faces }
    }

    /// Takes the body `across` along x and z and `drop` down, as far as it goes, and adds to `faces` what it comes
    /// against. Whether the fall goes on, and what is left of it.
    fn turned(
        &mut self,
        faces: &mut Faces,
        left: i32,
        drop: i32,
        across: [i32; 2],
        aside: &mut [i32; 2],
    ) -> (bool, i32) {
        let begun = self.at();
        let met = *faces;
        // One axis at a time enters a face that the two together run along, so the body goes over it, higher by what
        // either alone would sink into a face, and comes down again.
        let over = faces.held().iter().filter(|n| n[1] > 0).fold(0, |over, n| {
            let into: i64 = [(n[0], across[0]), (n[2], across[1])]
                .map(|(n, by)| (-i64::from(n) * i64::from(by)).max(0))
                .iter()
                .sum();
            let need = if into == 0 { 0 } else { into / i64::from(n[1]) + 2 };
            over.max(i32::try_from(need).unwrap_or(i32::MAX / 2))
        });
        let raised = self.go(Axis::Y, over).moved;
        let share = |used: i32, of: i32| {
            i32::try_from(i64::from(left) * i64::from(used) / i64::from(of)).expect("no more than what is left")
        };
        let start = self.at();
        // The way along x and z, as far as something stands in it: how much of the turn was gone by then, and of what.
        let mut moved = [0; 2];
        let mut stopped = None;
        for (i, axis) in [Axis::X, Axis::Z].into_iter().enumerate() {
            let by = across[i].clamp(-aside[i], aside[i]);
            let found = self.go(axis, by);
            moved[i] = found.moved;
            let Some(face) = found.met else { continue };
            let against = normal(face, axis, by > 0);
            faces.add(against);
            // Both axes keep the same share of the turn, or the one that was free would take the body off its way.
            let (mut gone, mut of) = (i128::from(found.moved.abs()), i128::from(across[i].abs().max(1)));
            // Another slope comes nearer as the body goes down, so the turn meets it lower and sooner than the sweep,
            // which went level, found it: where the way down reaches the face's plane.
            if against[1] > 0 {
                let [x, y, z] = against.map(i128::from);
                let level = x * i128::from(moved[0]) + z * i128::from(moved[1]);
                let down = x * i128::from(across[0]) - y * i128::from(drop) + z * i128::from(across[1]);
                if level < 0 && down < level {
                    (gone, of) = (-level, -down);
                }
            }
            let part = |whole: i32| narrow(i128::from(whole) * gone / of);
            self.back(start);
            let cut = |i: usize| part(across[i]).clamp(-aside[i], aside[i]);
            moved = [self.go(Axis::X, cut(0)).moved, self.go(Axis::Z, cut(1)).moved];
            stopped = Some(part(drop));
            break;
        }
        // As far down as the face it went along falls in the way it got.
        let due = stopped.unwrap_or(drop);
        let found = self.go(Axis::Y, -(due + raised));
        // A fall gains no height. Cut short, the turn may still have met something that keeps the body up: it is not
        // taken, costs neither fall nor way sideways, and what it met turns the next one.
        if self.body.low[1] > begun.body.low[1] {
            self.back(begun);
            if let Some(face) = found.met {
                faces.add(normal(face, Axis::Y, false));
            }
            return (faces.held() != met.held(), left);
        }
        for i in 0..2 {
            aside[i] -= moved[i].abs();
        }
        // What is left is what it has not yet sunk: where the body touched a face already, the turn has cost nothing.
        let left = left - share((-found.moved - raised).clamp(0, drop), drop.max(1));
        match found.met {
            Some(face) if self.bears(face) => (false, left),
            Some(face) => {
                faces.add(normal(face, Axis::Y, false));
                (true, left)
            }
            // It has left what it slid along, unless something stood in its way sideways.
            None => (stopped.is_some(), left),
        }
    }

    /// Whether something bears the body where it is: what is right under it, or, where that alone is too steep, that it
    /// cannot slide down from rest. The one answer for standing, jumping and promotion, and it asks no speed and no
    /// tick.
    fn borne(&mut self) -> bool {
        if self.rests {
            return true;
        }
        if let Some((low, borne)) = self.asked
            && low == self.body.low
        {
            return borne;
        }
        let at = self.at();
        let fall = self.fall(PROBE);
        self.back(at);
        let squared = self.cells.limit.squared_tangent();
        // A body sinks by the squared sine of the slope it slides down, of the way it falls.
        let borne = fall.touched && i64::from(fall.sank) * (65536 + squared) <= i64::from(PROBE) * squared;
        self.asked = Some((self.body.low, borne));
        borne
    }

    /// Keeps a walker on the ground after it went `moved` along `axis` from `before`: down by at most a part. Says how
    /// far the leg got and whether nothing bears the body now.
    fn follow(&mut self, axis: Axis, before: At, mut moved: i32) -> (i32, bool) {
        let mut found = self.go(Axis::Y, -PART);
        // A part's way down the steepest slope that bears: further on, the ground may be out of reach for no slope's sake.
        let short = i32::try_from((i64::from(PART) << 16) / self.cells.limit.tangent().max(1)).unwrap_or(i32::MAX);
        if found.met.is_none() && moved.abs() > short {
            moved = short * moved.signum();
            self.back(before);
            // Within what the sweep just went through.
            self.body = self.body.moved(axis, moved);
            self.rests = false;
            found = self.go(Axis::Y, -PART);
        }
        match found.met {
            None => {
                self.body = self.body.moved(Axis::Y, PART);
                (moved, true)
            }
            Some(face) => (moved, !self.bears(face) && !self.borne()),
        }
    }

    /// Climbs the facet that faces up in the way of a leg, one part. The part is kept only if the body is borne where
    /// it ends and has risen no faster than the limit. Says how far it got, whether it came off the ground and what
    /// cut a longer part short, or what stops it.
    fn climb(&mut self, axis: Axis, left: i32) -> Result<(i32, bool, Option<Face>), Option<Face>> {
        let tangent = self.cells.limit.tangent().max(1);
        let start = self.at();
        // The highest ground under a box rises no faster than its steepest facet, so where all of it bears this much
        // is lift enough for a part.
        let lift_of = |part: i64| i32::try_from(((part * tangent) >> 16) + 2).expect("about a part");
        let mut part = i64::from(left.abs()).min((i64::from(PART) << 16) / tangent);
        let up = self.go(Axis::Y, lift_of(part));
        let (mut stop, mut cut) = (None, None);
        for _ in 0..4 {
            let mut raise = lift_of(part);
            if raise > up.moved {
                // Under a roof the climb goes on by as much as the lift it got allows.
                (part, raise, stop) = (((i64::from(up.moved) - 2).max(0) << 16) / tangent, up.moved, up.met);
            }
            if part == 0 {
                break;
            }
            self.back(start);
            // Within what the sweep up went through.
            self.body = self.body.moved(Axis::Y, raise);
            self.rests = false;
            let along = self.go(axis, i32::try_from(part).expect("at most a part") * left.signum());
            if along.moved == 0 {
                stop = along.met;
                break;
            }
            let down = self.go(Axis::Y, -(raise + PART));
            let Some(on) = down.met else {
                // Over a crest, and past what a walker follows.
                self.body = self.body.moved(Axis::Y, start.body.low[1] - self.body.low[1]);
                return Ok((along.moved, true, cut));
            };
            let rose = i64::from(self.body.low[1] - start.body.low[1]);
            // One unit of play, as both ends are rounded to the grid.
            let fast = (rose - 1) << 16 > i64::from(along.moved.abs()) * tangent;
            if !fast && (self.bears(on) || self.borne()) {
                let from = [start.body.low[0], start.body.low[2]];
                let to = self.feet();
                let half = (start.body.high[0] - start.body.low[0]) / 2;
                self.watch.lifted([from[0] + half, start.body.low[1], from[1] + half], to);
                // A face that stopped the part itself short stands before one that cut a longer part.
                return Ok((along.moved, false, along.met.or(cut)));
            }
            // Too much at once, or onto what does not bear it: something further along than a shorter part reaches.
            cut = if fast { along.met.or(Some(on)) } else { Some(on) };
            stop = cut;
            part = i64::from(along.moved.abs() / 2);
        }
        self.back(start);
        Err(stop)
    }

    /// Walks along one axis on the ground. What is left of the way, and what stops it. `loose` is set where the body
    /// comes off what bears it, from where on it goes straight.
    fn walk(&mut self, axis: Axis, by: i32, loose: &mut bool) -> (i32, Option<Face>) {
        let width = self.body.high[0] - self.body.low[0];
        let mut left = by;
        for _ in 0..PARTS {
            if left == 0 {
                return (0, None);
            }
            let before = self.at();
            let found = self.go(axis, left.clamp(-width, width));
            if found.moved != 0 {
                let mut moved = found.moved;
                let mut again = true;
                if !*loose {
                    let height = self.body.low[1];
                    (moved, *loose) = self.follow(axis, before, moved);
                    again = moved != found.moved || self.body.low[1] != height;
                }
                left -= moved;
                // Where the body is as the sweep left it, what stopped it is still in the way and is not asked again.
                if again || found.met.is_none() {
                    continue;
                }
            }
            let mut stop = found.met;
            if let Some(Face::Facet(grows)) = stop
                && grows[1] < 0
                && !*loose
            {
                match self.climb(axis, left) {
                    Ok((along, off, cut)) => {
                        left -= along;
                        *loose = off;
                        // A body squeezed into a corner gets on by less each time, at some thirty sweeps a go.
                        if along.abs() >= CRAWL || left == 0 || off {
                            continue;
                        }
                        // What cut its parts short is what stands in its way, and what it is turned along.
                        if let Some(face) = cut {
                            self.watch.ended(face);
                        }
                        stop = cut.or(stop);
                    }
                    Err(what) => {
                        if let Some(face) = what {
                            self.watch.ended(face);
                        }
                        stop = what.or(stop);
                    }
                }
            }
            if let Some(face) = found.met {
                self.watch.ended(face);
            }
            return (left, stop);
        }
        (left, None)
    }

    /// The two legs of a walk, and where a facet that stands across both stops them, what is left of them along its
    /// level line. `velocity` loses what was stopped, but not what was turned: each axis gains speed by itself, so a
    /// speed cut to the line would never gain the walk's share of it. Says whether the body came off what bears it.
    fn legs(&mut self, mut way: [i32; 2], mut walks: bool, velocity: &mut [f32; 3]) -> bool {
        let mut loose = false;
        let mut order = [0, 1];
        for round in 0..2 {
            let mut left = [0; 2];
            let mut wall = None;
            for i in order {
                let axis = [Axis::X, Axis::Z][i];
                let (rest, met) = if walks && !loose {
                    self.walk(axis, way[i], &mut loose)
                } else {
                    let found = self.go(axis, way[i]);
                    if let Some(face) = found.met {
                        self.watch.ended(face);
                    }
                    (way[i] - found.moved, found.met)
                };
                left[i] = rest;
                if rest != 0 {
                    match met {
                        Some(Face::Facet(grows)) if grows[0] != 0 && grows[2] != 0 && walks => wall = Some(grows),
                        _ => velocity[2 * i] = 0.0,
                    }
                }
            }
            let Some(grows) = wall else { break };
            let (x, z) = (i64::from(grows[0]), i64::from(grows[2]));
            if round == 1 {
                break;
            }
            let along = i64::from(left[1]) * x - i64::from(left[0]) * z;
            let square = x * x + z * z;
            way = [-z * along / square, x * along / square]
                .map(|c| i32::try_from(c).expect("no more than the two that were left"));
            // The axis that leads away from the facet goes first: the other is blocked until it has.
            order = if i64::from(way[0]) * x < 0 { [0, 1] } else { [1, 0] };
            walks = !loose;
        }
        loose
    }
}

/// The way out of a face that stopped a move along `axis`.
fn normal(face: Face, axis: Axis, up: bool) -> Normal {
    if let Face::Facet(grows) = face
        && grows != [0; 3]
    {
        return grows.map(|c| -c);
    }
    let mut out = [0; 3];
    out[axis as usize] = if up { -1 } else { 1 };
    out
}

/// Takes from the velocity what goes into the faces. It gives no speed upward: a face that leans back would turn a
/// walk's speed into a throw up it, past the limit of a climb.
#[allow(clippy::cast_precision_loss, reason = "rounded once, in a fixed order")]
fn held_off(velocity: &mut [f32; 3], faces: &Faces) {
    let rising = velocity[1].max(0.0);
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let held = || faces.held().iter().map(|&n| n.map(|c| c as f32));
    for n in held() {
        let into = dot(*velocity, n);
        if into < 0.0 {
            let share = into / dot(n, n);
            *velocity = std::array::from_fn(|i| velocity[i] - n[i] * share);
        }
    }
    // Held off one, it may go into another again: then only what runs along both is left.
    if held().any(|n| dot(*velocity, n) < -1e-3 * dot(n, n).sqrt()) {
        let way = faces.way().map_or([0.0; 3], |way| way.map(|c| c as f32));
        let square = dot(way, way);
        let share = if square > 0.0 { (dot(*velocity, way) / square).max(0.0) } else { 0.0 };
        *velocity = way.map(|c| c * share);
    }
    velocity[1] = velocity[1].min(rising);
}

/// Gathers what a body at `feet` can meet that goes `way` along x and z and `rise` up.
fn gather(cells: &mut Cells, ground: &impl Ground, chunk: [i32; 3], body: &Aabb, way: [i32; 2], rise: i32) -> bool {
    let run = way[0].saturating_abs().saturating_add(way[1].saturating_abs());
    let (up, fall) = (rise.max(0), rise.min(0).saturating_neg());
    let climb = i32::try_from((i64::from(run) * cells.limit.tangent()) >> 16).unwrap_or(i32::MAX / 4) + PART;
    let side = run + fall + MARGIN;
    let bounds = Aabb {
        low: [body.low[0] - side, body.low[1] - fall - climb - MARGIN, body.low[2] - side],
        high: [body.high[0] + side, body.high[1] + up + fall + climb + MARGIN, body.high[2] + side],
    };
    let origin = ChunkPos::new(chunk[0], chunk[1], chunk[2]);
    cells.gather(ground, origin, &bounds).is_ok()
}

/// One tick of a walking actor of `habitus` on `ground`: `movement::step` for faceted ground. `cells` is scratch, and
/// its limit says what is too steep. An actor whose tick reaches further than cells may be gathered stays.
#[must_use]
#[allow(clippy::too_many_arguments, reason = "the step's own, its scratch and who watches it")]
pub fn step(
    cells: &mut Cells,
    habitus: &MorkHabitus,
    dt: f32,
    state: &ActorState,
    input: MoveInput,
    ground: &impl Ground,
    watch: &mut impl Watch,
) -> ActorState {
    let mut velocity = walking(habitus, dt, state, input);
    let chunk = state.position.chunk;
    let body = BodyBox::new(habitus.radius, habitus.height).at(feet_of(&state.position));
    let way = [units(velocity[0], dt), units(velocity[2], dt)];
    let rise = units(velocity[1], dt);
    let stays = ActorState { velocity: [0.0; 3], yaw: input.yaw, pitch: input.pitch, ..*state };
    if !gather(cells, ground, chunk, &body, way, rise) {
        return stays;
    }
    let mut walker = Walker { cells, watch, body, rests: false, asked: None };
    let walks = state.grounded && velocity[1] <= 0.0;
    // A body that rises does so first, or the slope it jumps from would stop it going along.
    if velocity[1] > 0.0 && walker.go(Axis::Y, rise).met.is_some() {
        velocity[1] = 0.0;
    }
    let loose = walker.legs(way, walks, &mut velocity);
    let grounded = velocity[1] <= 0.0 && {
        (walks && !loose && walker.borne()) || {
            let fall = walker.fall(rise.min(0).saturating_neg());
            let borne = walker.borne();
            if !borne {
                held_off(&mut velocity, &fall.faces);
            }
            borne
        }
    };
    if grounded {
        velocity[1] = 0.0;
    }
    let position = position_of(chunk, walker.feet());
    ActorState { position, velocity, grounded, yaw: input.yaw, pitch: input.pitch, ..*state }
}

/// Whether something bears an actor of `habitus` at `position`, as the step would find it, so that one placed there
/// stands: the question a mob's promotion asks.
pub fn rests_on(cells: &mut Cells, habitus: &MorkHabitus, position: &MorkPosition, ground: &impl Ground) -> bool {
    let body = BodyBox::new(habitus.radius, habitus.height).at(feet_of(position));
    gather(cells, ground, position.chunk, &body, [0; 2], -PROBE)
        && Walker { cells, watch: &mut (), body, rests: false, asked: None }.borne()
}

/// Whether the box of an actor of `habitus` at `position` overlaps the ground, or ground that is not held.
pub fn overlaps(cells: &mut Cells, habitus: &MorkHabitus, position: &MorkPosition, ground: &impl Ground) -> bool {
    let body = BodyBox::new(habitus.radius, habitus.height).at(feet_of(position));
    !gather(cells, ground, position.chunk, &body, [0; 2], 0) || cells.overlaps(&body)
}
