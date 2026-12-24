//! One tick of a walking body on faceted ground: what bears it, the two legs of its walk in their parts, the ground
//! followed down, the slide down and along a face, a jump and a fall. Every move is a sweep, so the body never
//! overlaps the ground. Walking only: ladders and flight are not here, and nothing steps up onto a cube.

use super::reach::{PART, PROBE, Reach, Tick, units};
use super::slide::{Faces, Normal};
use super::{Aabb, Axis, BodyBox, Cells, Face, Ground, METRE, Sweep, VOXEL};
use crate::actors::position::MorkPosition;
use crate::content::MorkHabitus;
use crate::movement::{ActorState, MorkMovementMode, MoveInput, walking};
use crate::world::ChunkPos;
use crate::world::coords::EDGE;

/// The most parts a leg is walked in: past them it ends where it is.
pub(super) const PARTS: usize = 64;
/// The whole parts a climb takes in one way along.
const AT_ONCE: i32 = 4;
/// A climb that gets less than this of a longer way ends the leg for this tick.
const CRAWL: i32 = METRE / 1024;
/// The most times a fall is turned.
const TURNS: usize = 8;
/// The units a slide's rounding may leave between a body and the face it lies on.
const ROUNDING: i32 = 2;
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "a handful of voxels")]
const CHUNK: i32 = EDGE as i32 * VOXEL;

/// Told of what a step does, for tests and counts. Places are in units from the low corner of the chunk the body
/// began the step in.
pub trait Watch {
    /// A sweep the step made and what it was for, with the box as it was before it.
    fn swept(&mut self, _why: Purpose, _body: &Aabb, _axis: Axis, _by: i32, _found: Sweep) {}
    /// A look of whether a body is borne, which is told of as one sweep too and costs another thing.
    fn looked(&mut self) {}
    /// A turn of a fall or the way of a climb that moved a body with its feet raised, and whether that move met
    /// something.
    fn raised(&mut self, _met: bool) {}
    /// A part of a walk that rose over a slope, by where the feet were and where they came to.
    fn lifted(&mut self, _from: [i32; 3], _to: [i32; 3]) {}
    /// A face that ended a leg short: the one in its way where the body stood; where a climb of that one was refused,
    /// the one that refused the climb's last try; where a climb got on by a crawl, the one that cut it short. Not the
    /// faces of a climb's other tries.
    fn ended(&mut self, _face: Face) {}
}

impl Watch for () {}

/// What a step makes a sweep for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// A leg of the walk, and the rise before it.
    Walk,
    /// Following the ground down after a part.
    Follow,
    Climb,
    /// Asking whether something bears the body where it is.
    Borne,
    Fall,
    /// Feeling whether a jump gets the body past what stops it.
    Jump,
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

/// The quotient away from zero.
fn away(of: i128, by: i128) -> i128 {
    (of.abs() + by - 1) / by * of.signum()
}

fn narrow(value: i128) -> i32 {
    i32::try_from(value).expect("no more than the way it is a share of")
}

/// What a fall of `left` comes to along `way`, which goes down: how far down, and how far along x and z.
fn slid(way: [i64; 3], left: i32) -> (i32, [i32; 2]) {
    let square: i128 = way.iter().map(|&c| i128::from(c) * i128::from(c)).sum();
    let down = i128::from(-way[1]);
    let drop = narrow(i128::from(left) * down * down / square);
    (drop, [0, 2].map(|i| narrow(away(i128::from(left) * down * i128::from(way[i]), square))))
}

/// What the box enters when it moves `by` along `axis`.
fn ahead(body: Aabb, axis: Axis, by: i32) -> Aabb {
    let (a, mut into) = (axis as usize, body);
    if by > 0 {
        (into.low[a], into.high[a]) = (body.high[a], body.high[a] + by);
    } else {
        (into.low[a], into.high[a]) = (body.low[a] + by, body.low[a]);
    }
    into
}

/// The box and whether it is known to rest on what bears it, to go back to.
#[derive(Clone, Copy)]
struct At {
    body: Aabb,
    rests: bool,
}

/// What a climb came to.
struct Climbed {
    along: i32,
    /// Whether the body came off what bears it.
    off: bool,
    /// What stands in the way of the rest.
    stop: Option<Face>,
    /// The leg ends here.
    ended: bool,
}

/// What a fall did.
struct Fall {
    /// Whether it began against what was under the box.
    touched: bool,
    sank: i32,
    faces: Faces,
}

pub(super) struct Walker<'a, W> {
    cells: &'a Cells,
    watch: &'a mut W,
    body: Aabb,
    /// The box lies against a face under it that bears it by itself, so no sweep has to ask.
    rests: bool,
    /// Where the body was last let down to see whether it is borne, and the answer: a leg asks at its end, and the
    /// step asks again there.
    asked: Option<([i32; 3], bool)>,
    /// The face a sweep down last came to lie on, and where: what a look there would ask for again.
    on: Option<(Aabb, Face)>,
    /// What the sweeps being made are for, as the watch is told.
    why: Purpose,
}

impl<'a, W: Watch> Walker<'a, W> {
    pub(super) fn new(cells: &'a Cells, watch: &'a mut W, body: Aabb) -> Self {
        Self { cells, watch, body, rests: false, asked: None, on: None, why: Purpose::Walk }
    }

    /// The rise and the two legs of a tick. Says whether the body came off what bears it, and along which axes the
    /// walk as it was asked for was stopped.
    fn advance(&mut self, way: [i32; 2], rise: i32, walks: bool, velocity: &mut [f32; 3]) -> (bool, [bool; 2]) {
        self.why = Purpose::Walk;
        // A body that rises does so first, or the slope it jumps from would stop it going along.
        if velocity[1] > 0.0 && self.go(Axis::Y, rise).met.is_some() {
            velocity[1] = 0.0;
        }
        self.legs(way, walks, velocity)
    }

    /// The state the tick that sets out as `aim` ends in, and the axes its walk was stopped along.
    fn tick(&mut self, aim: Aim, state: &ActorState, input: MoveInput) -> (ActorState, [bool; 2]) {
        let (mut velocity, walks) = (aim.velocity, aim.walks(state));
        let (loose, blocked) = self.advance(aim.way, aim.rise, walks, &mut velocity);
        let grounded = velocity[1] <= 0.0 && {
            (walks && !loose && self.borne()) || {
                self.why = Purpose::Fall;
                let fall = self.fall(aim.rise.min(0).saturating_neg());
                let borne = self.borne();
                if !borne {
                    held_off(&mut velocity, &fall.faces);
                }
                borne
            }
        };
        if grounded {
            velocity[1] = 0.0;
        }
        let position = position_of(state.position.chunk, self.feet());
        (ActorState { position, velocity, grounded, yaw: input.yaw, pitch: input.pitch, ..*state }, blocked)
    }

    /// Whether a body at `from` whose walk was stopped along `blocked` gets further along one of those axes from
    /// higher up. It asks as `jump_clears_step` does, from where each layer of voxels above the feet begins, lowest
    /// first, and then from the apex of the jump or the roof under it, as a facet may let a body by only there.
    fn clears(&mut self, from: Aabb, way: [i32; 2], apex: i32, blocked: [bool; 2]) -> bool {
        if blocked == [false; 2] {
            return false;
        }
        self.back(At { body: from, rests: false });
        self.why = Purpose::Jump;
        let top = from.low[1] + apex;
        let mut next = (from.low[1].div_euclid(VOXEL) + 1) * VOXEL;
        loop {
            let want = next.min(top) - self.body.low[1];
            let up = self.go(Axis::Y, want).moved;
            if up == 0 {
                return false;
            }
            let lifted = self.at();
            let through = [(Axis::X, way[0]), (Axis::Z, way[1])].map(|(axis, by)| self.go(axis, by).moved == by);
            if (blocked[0] && through[0]) || (blocked[1] && through[1]) {
                return true;
            }
            if up < want || next >= top {
                return false;
            }
            self.back(lifted);
            next += VOXEL;
        }
    }

    fn go(&mut self, axis: Axis, by: i32) -> Sweep {
        if by == 0 {
            return Sweep { moved: 0, met: None };
        }
        let found = self.cells.sweep(&self.body, axis, by);
        self.watch.swept(self.why, &self.body, axis, by, found);
        self.body = self.body.moved(axis, found.moved);
        self.rests &= found.moved == 0;
        self.rests |= axis == Axis::Y && by < 0 && found.met.is_some_and(|face| self.bears(face));
        if axis == Axis::Y
            && by < 0
            && let Some(face) = found.met
        {
            self.on = Some((self.body, face));
        }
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
        // The fall that is still to be turned, and where the turns have taken the body sideways.
        let mut left = far + first.moved;
        let mut aside = [0; 2];
        let mut on = match first.met {
            Some(face) if !self.bears(face) => {
                faces.add(normal(face, Axis::Y, false));
                true
            }
            _ => false,
        };
        // The most of what is left that the next turn takes on, less than all of it after one the body did not fit.
        let mut most = i32::MAX;
        for _ in 0..TURNS {
            if !on || left <= 0 {
                break;
            }
            let Some(way) = faces.way().filter(|way| way[1] != 0) else { break };
            let part = left.min(most);
            let (drop, across) = slid(way, part);
            if drop == 0 && across == [0; 2] {
                break;
            }
            match self.turned(&mut faces, far, (left, part), drop, across, &mut aside) {
                Some(next) => ((on, left), most) = (next, i32::MAX),
                None => most = part / 2,
            }
        }
        // `borne` reads how far a body sank, and would take a rise for support.
        debug_assert!(self.body.low[1] <= top, "a fall gained {} units", self.body.low[1] - top);
        Fall { touched, sank: top - self.body.low[1], faces }
    }

    /// Takes the body `across` along x and z and `drop` down, as far as it goes, for the `part` of the `left` of its
    /// fall, and adds to `faces` what it comes against. Whether the fall goes on, and what is left of it; none where
    /// the body does not fit the way, and then nothing has changed.
    fn turned(
        &mut self,
        faces: &mut Faces,
        far: i32,
        (left, part): (i32, i32),
        drop: i32,
        across: [i32; 2],
        aside: &mut [i32; 2],
    ) -> Option<(bool, i32)> {
        let begun = self.at();
        let met = *faces;
        // One axis at a time enters a face that the two together run along, so the body goes over it, higher by what
        // either alone would sink into a face, and comes down again. By no more than the fall was: into a face that is
        // all but a wall it would have to go over its top, and the reach ends there.
        let over = faces.held().iter().filter(|n| n[1] > 0).fold(0, |over, n| {
            let into: i64 = [(n[0], across[0]), (n[2], across[1])]
                .map(|(n, by)| (-i64::from(n) * i64::from(by)).max(0))
                .iter()
                .sum();
            let need = if into == 0 { 0 } else { into / i64::from(n[1]) + 2 };
            over.max(i32::try_from(need).unwrap_or(i32::MAX / 2))
        });
        // Only the feet go up, by at most three quarters of the body's height, and the whole body by the rest: what a
        // head would meet up there is not in the way of the body where it ends.
        let rise = over.min(far);
        let tall = self.body.high[1] - self.body.low[1];
        let feet = rise.min(tall * 3 / 4);
        let whole = self.go(Axis::Y, rise - feet).moved;
        self.body.low[1] += feet;
        self.rests &= feet == 0;
        let raised = whole + feet;
        let share = |used: i32, of: i32| {
            i32::try_from(i64::from(part) * i64::from(used) / i64::from(of)).expect("no more than what is left")
        };
        let start = self.at();
        // The way along x and z, as far as something stands in it: how much of the turn was gone by then, and of what.
        let mut moved = [0; 2];
        let mut stopped = None;
        // The turns of one fall take the body no further from where it began than half the fall along each axis, what
        // a face at 45 degrees turns and what the reach counts on. There and back again takes none of it. The short
        // look for what bears a body lies within the reach's margin whatever it turns, and a lower bound would stop it
        // short in a crease and find the body borne.
        let most = (far / 2).max(PROBE) + ROUNDING;
        let held = |i: usize, by: i32| by.clamp(-most - aside[i], most - aside[i]);
        for (i, axis) in [Axis::X, Axis::Z].into_iter().enumerate() {
            let by = held(i, across[i]);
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
            let cut = |i: usize| held(i, part(across[i]));
            moved = [self.go(Axis::X, cut(0)).moved, self.go(Axis::Z, cut(1)).moved];
            stopped = Some(part(drop));
            break;
        }
        if raised > 0 {
            self.watch.raised(stopped.is_some());
        }
        if feet > 0 && self.squeezed(start.body, feet, moved, faces) {
            self.back(begun);
            *faces = met;
            return None;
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
            return Some((faces.held() != met.held(), left));
        }
        // Back at its full height, within what the way down went through.
        self.body.high[1] = self.body.low[1] + tall;
        for i in 0..2 {
            aside[i] += moved[i];
        }
        // What is left is what it has not yet sunk: where the body touched a face already, the turn has cost nothing.
        let left = left - share((-found.moved - raised).clamp(0, drop), drop.max(1));
        Some(match found.met {
            Some(face) if self.bears(face) => (false, left),
            Some(face) => {
                faces.add(normal(face, Axis::Y, false));
                (true, left)
            }
            // It has left what it slid along, unless something stood in its way sideways or the turn was not all of
            // what was left.
            None => (stopped.is_some() || part < left, left),
        })
    }

    /// Whether a body, `whole` with its feet where they are, that went `moved` with them drawn up by `feet`, is more
    /// than fits there: something is over its head along the way, and its feet went over more than the faces it
    /// slides along. Over those alone the way down leads under what a raised head meets.
    fn squeezed(&mut self, whole: Aabb, feet: i32, moved: [i32; 2], faces: &Faces) -> bool {
        let mut over = whole;
        (over.low[1], over.high[1]) = (whole.high[1], whole.high[1] + feet);
        let mut under = whole;
        (under.low[1], under.high[1]) = (whole.low[1] - feet, whole.low[1]);
        let slid = |grows: [i32; 3]| faces.held().contains(&grows.map(|c| -c));
        self.meets(over, moved, |_| true) && self.meets(under, moved, |grows| !slid(grows))
    }

    /// Whether anything that `counts` lies in `layer` or along its way `moved`, along x and then z.
    fn meets(&mut self, layer: Aabb, [x, z]: [i32; 2], counts: impl Fn([i32; 3]) -> bool) -> bool {
        let first = layer.moved(Axis::X, x);
        let regions = [layer, ahead(layer, Axis::X, x), ahead(first, Axis::Z, z)];
        self.watch.swept(self.why, &layer, Axis::Y, 0, Sweep { moved: 0, met: None });
        self.cells.filled(&regions, counts) != 0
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
        let was = std::mem::replace(&mut self.why, Purpose::Borne);
        let looked = self.look();
        self.back(at);
        let borne = looked.unwrap_or_else(|| self.slides_little());
        self.why = was;
        self.back(at);
        // The look is the turned fall's answer and not one near it, which every run with assertions holds it to.
        debug_assert_eq!(
            borne,
            Walker::new(self.cells, &mut (), at.body).slides_little(),
            "the look and the turned fall differ at {:?}",
            at.body
        );
        self.asked = Some((self.body.low, borne));
        borne
    }

    /// Whether a fall from here, turned along what it meets, sinks no more than a slope at the limit does.
    fn slides_little(&mut self) -> bool {
        let fall = self.fall(PROBE);
        fall.touched && self.little(fall.sank)
    }

    /// A body sinks by the squared sine of the slope it slides down, of the way it falls.
    fn little(&self, sank: i32) -> bool {
        let squared = self.cells.limit.squared_tangent();
        i64::from(sank) * (65536 + squared) <= i64::from(PROBE) * squared
    }

    /// What [`Walker::slides_little`] would answer, where its first turn settles it, in that turn's own whole numbers
    /// and with less asked of the ground. None where it takes more turns or something stands beside the first. It
    /// leaves the body wherever it came to.
    pub(super) fn look(&mut self) -> Option<bool> {
        let (sunk, face) = match self.on {
            Some((body, face)) if body == self.body => (0, face),
            // A sweep tells of what it meets short of its length.
            _ => {
                let found = self.go(Axis::Y, -ROUNDING - 1);
                let Some(face) = found.met else { return Some(false) };
                (-found.moved, face)
            }
        };
        // Where the fall ends here, what it has sunk says whether it is borne.
        if self.bears(face) {
            return Some(self.little(sunk));
        }
        let out = normal(face, Axis::Y, false);
        if out[1] <= 0 {
            return None;
        }
        let mut faces = Faces::default();
        faces.add(out);
        let Some(way) = faces.way().filter(|way| way[1] != 0) else { return Some(self.little(sunk)) };
        let (drop, across) = slid(way, PROBE - sunk);
        if drop == 0 && across == [0; 2] {
            return Some(self.little(sunk));
        }
        // What the turn's two ways along and its way down go into. Over a single face it needs no lift.
        let [x, z] = across;
        let first = self.body.moved(Axis::X, x);
        let end = first.moved(Axis::Z, z);
        let into = [ahead(self.body, Axis::X, x), ahead(first, Axis::Z, z), ahead(end, Axis::Y, -drop)];
        let filled = self.cells.filled(&into, |_| true);
        self.watch.looked();
        self.watch.swept(self.why, &self.body, Axis::Y, -drop, Sweep { moved: -drop, met: None });
        if filled & 0b011 != 0 {
            return None;
        }
        self.body = end;
        self.rests = false;
        let (down, met) = if filled == 0 {
            (drop, None)
        } else {
            let found = self.go(Axis::Y, -drop);
            (-found.moved, found.met)
        };
        // Further turns only sink it further.
        if !self.little(sunk + down) {
            return Some(false);
        }
        match met {
            Some(face) if !self.bears(face) => None,
            _ => Some(true),
        }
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

    /// Climbs in parts the facet that faces up in the way of a leg. The body goes along once with its feet drawn up
    /// into its own box, its head where it was, and lets them down at the end of each part. A part is kept if the body
    /// fits at its full height all along it, is borne where it ends and has risen no faster than the limit. `under` is
    /// the facet that stopped the leg, and `parts` how many may still rise.
    fn climb(&mut self, axis: Axis, left: i32, under: Face, parts: &mut usize) -> Climbed {
        let tangent = self.cells.limit.tangent().max(1);
        let (a, sign) = (axis as usize, left.signum());
        let start = self.at();
        let from = start.body;
        let tall = from.high[1] - from.low[1];
        // The highest ground under a box rises no faster than its steepest facet, so where all of it bears, this much
        // is lift enough for a way.
        let lift_of = |way: i32| narrow((i128::from(way) * i128::from(tangent)) >> 16) + 2;
        // Near a limit of 0 a lift allows a way longer than any there is.
        let way_of = |lift: i32| narrow(((i128::from(lift.max(0)) << 16) / i128::from(tangent)).min(i32::MAX.into()));
        let mut longest = way_of(PART);
        let most = left.abs().min(AT_ONCE.saturating_mul(longest)).min(from.high[a] - from.low[a]);
        let raise = lift_of(most).min(tall * 3 / 4);
        // Within the box.
        let mut raised = from;
        raised.low[1] += raise;
        (self.body, self.rests) = (raised, false);
        let along = self.go(axis, most.min(way_of(raise)) * sign);
        self.watch.raised(along.met.is_some());
        let far = along.moved.abs();
        // Room over the head along the whole way, asked once a part rose.
        let mut room = None;
        let (mut got, mut floor, mut under) = (0, from.low[1], under);
        let (mut off, mut ended, mut stop) = (false, far == 0, along.met);
        'parts: while got < far && *parts > 0 {
            let (mut part, mut tries) = (longest.min(far - got), 0);
            loop {
                let x = got + part;
                (self.body, self.rests) = (raised.moved(axis, x * sign), false);
                let down = self.go(Axis::Y, -(raised.low[1] - floor + PART));
                // Over a crest the body goes on level, past what a walker follows.
                let here = if down.met.is_some() { self.body.low[1] } else { floor };
                let rose = here - floor;
                // One unit of play, as both ends are rounded to the grid.
                let fast = i64::from(rose - 1) << 16 > i64::from(part) * tangent;
                if !fast {
                    let landed = self.at();
                    let need = here - from.low[1];
                    if need > 0 {
                        let all = *room.get_or_insert_with(|| self.headroom(from, axis, (0, far * sign), raise).moved);
                        if need > all {
                            let up = self.headroom(from, axis, (got * sign, x * sign), need);
                            if up.moved < need {
                                // Under a roof a part is as long as the room of its own way allows, and where that
                                // tells no length, half as long.
                                let spare = up.moved - (floor - from.low[1]) - 2;
                                part = if spare > 0 { way_of(spare).min(part - 1) } else { part / 2 };
                                longest = part;
                                // Even a crawl's part is kept, as it may be what gets a body out from under.
                                if part == 0 {
                                    // The leg ends, turned along the roof where it comes down along the way, and else
                                    // along the ground, which leads out from under it.
                                    let comes_down = matches!(up.met, Some(Face::Facet(grows)) if grows[a] * sign > 0);
                                    stop = if comes_down { up.met } else { Some(under) };
                                    ended = true;
                                    break 'parts;
                                }
                                continue;
                            }
                        }
                    }
                    (self.body, self.rests) = (landed.body, landed.rests);
                    (self.body.low[1], self.body.high[1]) = (here, here + tall);
                    let Some(on) = down.met else {
                        (got, floor, off) = (x, here, true);
                        break 'parts;
                    };
                    if self.bears(on) || self.borne() {
                        let half = (from.high[0] - from.low[0]) / 2;
                        let mut was = [from.low[0] + half, floor, from.low[2] + half];
                        was[a] += got * sign;
                        self.watch.lifted(was, self.feet());
                        if rose > 0 {
                            *parts -= 1;
                        }
                        (got, floor, under) = (x, here, on);
                        // A crawl ends the leg: under a roof that closes in, or in a corner, each would be shorter
                        // than the last.
                        if part < CRAWL && got < far {
                            ended = true;
                            break 'parts;
                        }
                        continue 'parts;
                    }
                }
                // Too much at once, or onto what does not bear it: something further along than a shorter part reaches.
                // What stopped the way itself short stands before what rose too fast there.
                stop = if fast && x == far { along.met.or(down.met) } else { down.met };
                tries += 1;
                if (tries == 4 || rose > lift_of(part)) && lift_of(part) < raised.low[1] - floor {
                    // A way at the part's own lift may be stopped where the higher one passed: by what then ends the
                    // leg, or, where the ground stands higher there than that lift, short of where the next part
                    // would be half as long.
                    let mut low = from.moved(axis, got * sign);
                    low.low[1] = floor + lift_of(part);
                    self.body = low;
                    let reached = self.go(axis, part * sign);
                    part = reached.moved.abs();
                    stop = reached.met.or(stop);
                }
                part /= 2;
                if tries == 4 || part == 0 {
                    // A way down that is refused is the walk's to go: it may come off there.
                    ended = rose > 0 || got == 0;
                    break 'parts;
                }
            }
        }
        (self.body, self.rests) = if got == 0 { (from, start.rests) } else { (from.moved(axis, got * sign), false) };
        (self.body.low[1], self.body.high[1]) = (floor, floor + tall);
        if got == far {
            stop = along.met.or(stop);
        }
        Climbed { along: got * sign, off, stop, ended }
    }

    /// How far up to `need` the head of `body` gets along the way from `over.0` to `over.1` on `axis`.
    fn headroom(&mut self, body: Aabb, axis: Axis, over: (i32, i32), need: i32) -> Sweep {
        let a = axis as usize;
        // The head's own layer: what is under it the way along has passed.
        let mut head = body;
        head.low[1] = head.high[1] - 1;
        head.low[a] += over.0.min(over.1);
        head.high[a] += over.0.max(over.1);
        self.body = head;
        self.go(Axis::Y, need)
    }

    /// Walks along one axis on the ground. What is left of the way, and what stops it. `loose` is set where the body
    /// comes off what bears it, from where on it goes straight.
    fn walk(&mut self, axis: Axis, by: i32, loose: &mut bool) -> (i32, Option<Face>) {
        let width = self.body.high[0] - self.body.low[0];
        let mut left = by;
        // The parts that may still rise, as the rounding of each adds to what a walk gains.
        let mut parts = PARTS;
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
                    self.why = Purpose::Follow;
                    (moved, *loose) = self.follow(axis, before, moved);
                    self.why = Purpose::Walk;
                    again = moved != found.moved || self.body.low[1] != height;
                }
                left -= moved;
                // Where the body is as the sweep left it, what stopped it is still in the way and is not asked again.
                if again || found.met.is_none() {
                    continue;
                }
            }
            let mut stop = found.met;
            if let Some(face @ Face::Facet(grows)) = stop
                && grows[1] < 0
                && !*loose
            {
                self.why = Purpose::Climb;
                let climbed = self.climb(axis, left, face, &mut parts);
                self.why = Purpose::Walk;
                left -= climbed.along;
                *loose = climbed.off;
                if parts == 0 {
                    return (left, None);
                }
                // A body squeezed into a corner gets on by less each time, at some thirty sweeps a go.
                if !climbed.ended && (climbed.along.abs() >= CRAWL || left == 0 || climbed.off) {
                    continue;
                }
                // What cut its parts short is what stands in its way, and what it is turned along.
                if let Some(face) = climbed.stop {
                    self.watch.ended(face);
                }
                stop = climbed.stop.or(stop);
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
    /// speed cut to the line would never gain the walk's share of it. Says whether the body came off what bears it,
    /// and along which axes the first walk was stopped.
    fn legs(&mut self, mut way: [i32; 2], mut walks: bool, velocity: &mut [f32; 3]) -> (bool, [bool; 2]) {
        let mut loose = false;
        let mut blocked = [false; 2];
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
                // A leg that ran out of parts has way left that nothing stopped.
                blocked[i] |= round == 0 && rest != 0 && met.is_some();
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
        (loose, blocked)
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

/// Gathers the cells of `bounds`, and lets nothing past them be read.
fn gather(cells: &mut Cells, ground: &impl Ground, chunk: [i32; 3], bounds: Aabb) -> bool {
    let origin = ChunkPos::new(chunk[0], chunk[1], chunk[2]);
    let held = cells.gather(ground, origin, &bounds).is_ok();
    if held {
        cells.confine(bounds);
    }
    held
}

/// One tick of a walking actor on `ground`: `movement::step` for faceted ground. `reach` is its kind's, and `cells` is
/// scratch whose limit, the reach's, says what is too steep. An actor of a kind whose tick reaches further than cells
/// may be gathered stays; no kind that `walks_on_facets` lets through does.
#[must_use]
pub fn step(
    cells: &mut Cells,
    reach: &Reach,
    state: &ActorState,
    input: MoveInput,
    ground: &impl Ground,
    watch: &mut impl Watch,
) -> ActorState {
    debug_assert_eq!(cells.limit, reach.limit);
    let aim = Aim::of(reach, state, input);
    if !gather(cells, ground, state.position.chunk, reach.bounds(&aim.body, aim.tick(state.grounded, 0))) {
        return stays(state, input);
    }
    Walker::new(cells, watch, aim.body).tick(aim, state, input).0
}

/// Whether a walker of `reach`'s kind at `state`, going as `input` asks, is stopped by something that a jump gets it
/// past: what a hunter asks before it jumps. `step_jumping` answers it out of the step's own walk.
#[must_use]
pub fn jump_clears(
    cells: &mut Cells,
    reach: &Reach,
    state: &ActorState,
    input: MoveInput,
    ground: &impl Ground,
    watch: &mut impl Watch,
) -> bool {
    debug_assert_eq!(cells.limit, reach.limit);
    if !may_jump(reach, state, input) {
        return false;
    }
    let aim = Aim::of(reach, state, MoveInput { jump: false, ..input });
    let bounds = reach.bounds(&aim.body, aim.tick(true, reach.apex));
    if aim.way == [0; 2] || !gather(cells, ground, state.position.chunk, bounds) {
        return false;
    }
    let mut walker = Walker::new(cells, watch, aim.body);
    let (_, blocked) = walker.advance(aim.way, aim.rise, aim.walks(state), &mut { aim.velocity });
    walker.clears(aim.body, aim.way, reach.apex, blocked)
}

/// `step` for a walker that jumps where a jump gets it past what stops it: `jump_clears`, then `step` with what it
/// answered asked, but walking once where the answer is no.
#[must_use]
pub fn step_jumping(
    cells: &mut Cells,
    reach: &Reach,
    state: &ActorState,
    input: MoveInput,
    ground: &impl Ground,
    watch: &mut impl Watch,
) -> ActorState {
    debug_assert_eq!(cells.limit, reach.limit);
    if input.jump || !may_jump(reach, state, input) {
        return step(cells, reach, state, input, ground, watch);
    }
    let aim = Aim::of(reach, state, input);
    if aim.way == [0; 2] {
        return step(cells, reach, state, input, ground, watch);
    }
    // Room for the jump that may follow: its first tick reads within what the question does.
    if !gather(cells, ground, state.position.chunk, reach.bounds(&aim.body, aim.tick(true, reach.apex))) {
        return stays(state, input);
    }
    let mut walker = Walker::new(cells, watch, aim.body);
    let (afoot, blocked) = walker.tick(aim, state, input);
    if !walker.clears(aim.body, aim.way, reach.apex, blocked) {
        return afoot;
    }
    let jumps = MoveInput { jump: true, ..input };
    walker.back(At { body: aim.body, rests: false });
    walker.asked = None;
    walker.tick(Aim::of(reach, state, jumps), state, jumps).0
}

/// Whether a jump is a thing to ask about: on the ground, of a kind that has one and can steer it, on the way
/// somewhere.
fn may_jump(reach: &Reach, state: &ActorState, input: MoveInput) -> bool {
    state.grounded
        && state.mode == MorkMovementMode::Walk
        && reach.habitus.jump_speed > 0.0
        && reach.habitus.air_acceleration > 0.0
        && (input.forward != 0 || input.strafe != 0)
}

/// What a tick sets out to do: the body where it is, the velocity it takes on and the way that is in whole units.
#[derive(Clone, Copy)]
struct Aim {
    body: Aabb,
    velocity: [f32; 3],
    way: [i32; 2],
    rise: i32,
}

impl Aim {
    fn of(reach: &Reach, state: &ActorState, input: MoveInput) -> Self {
        let (habitus, dt) = (&reach.habitus, reach.dt);
        let mut velocity = walking(habitus, dt, state, input);
        reach.hold(&mut velocity, state.grounded, input.jump);
        let body = BodyBox::new(habitus.radius, habitus.height).at(feet_of(&state.position));
        let way = [units(velocity[0], dt), units(velocity[2], dt)];
        Self { body, velocity, way, rise: units(velocity[1], dt) }
    }

    fn tick(self, grounded: bool, apex: i32) -> Tick {
        Tick { way: self.way, rise: self.rise, grounded, apex }
    }

    fn walks(self, state: &ActorState) -> bool {
        state.grounded && self.velocity[1] <= 0.0
    }
}

/// The state of an actor whose tick cannot be made.
fn stays(state: &ActorState, input: MoveInput) -> ActorState {
    ActorState { velocity: [0.0; 3], yaw: input.yaw, pitch: input.pitch, ..*state }
}

/// Whether something bears an actor of `reach`'s kind at `position`, as the step would find it, so that one placed
/// there stands: the question a mob's promotion asks.
pub fn rests_on(cells: &mut Cells, reach: &Reach, position: &MorkPosition, ground: &impl Ground) -> bool {
    let habitus = &reach.habitus;
    let body = BodyBox::new(habitus.radius, habitus.height).at(feet_of(position));
    gather(cells, ground, position.chunk, Reach::looked(&body)) && Walker::new(cells, &mut (), body).borne()
}

/// Whether the box of an actor of `habitus` at `position` overlaps the ground, or ground that is not held.
pub fn overlaps(cells: &mut Cells, habitus: &MorkHabitus, position: &MorkPosition, ground: &impl Ground) -> bool {
    let body = BodyBox::new(habitus.radius, habitus.height).at(feet_of(position));
    !gather(cells, ground, position.chunk, body) || cells.overlaps(&body)
}

#[cfg(test)]
mod tests {
    use super::super::Limit;
    use super::*;

    /// A climb that gets nowhere leaves the body as it was, resting on what bears it, so that no sweep asks again.
    #[test]
    fn a_refused_climb_gives_back_that_the_body_rests() {
        let cells = Cells::new(Limit::new(93_080).expect("50 degrees"));
        let mut watch = ();
        let body = Aabb { low: [METRE; 3], high: [3 * METRE / 2, 3 * METRE, 3 * METRE / 2] };
        let mut walker = Walker::new(&cells, &mut watch, body);
        walker.rests = true;
        // Nothing was gathered, so the first sweep meets the end of what is read and the climb gets nowhere.
        let climbed = walker.climb(Axis::X, PART, Face::Facet([1024, -256, 0]), &mut 1);
        assert_eq!(climbed.along, 0);
        assert!(walker.rests && walker.body == body);
    }
}
