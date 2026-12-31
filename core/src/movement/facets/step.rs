//! One tick of a walking body on faceted ground: what bears it, the two legs of its walk in their parts, the ground
//! followed down, the step up onto a block or out of a hole, the slide down and along a face, a jump and a fall. Every
//! move is a sweep, so the body never overlaps the ground. [`step`], [`replay`] and [`step_jumping`] stay walking-only
//! for existing tests and benches; [`step_actor`], [`replay_actor`] and [`step_jumping_actor`] dispatch ladders,
//! flight and fly-through over the same sweeps.

use super::climb::{self, RunTops};
use super::flight;
use super::reach::{PART, PROBE, Reach, Tick, units};
use super::slide::{Faces, Normal};
use super::walls::{Line, Walls, across};
use super::{Aabb, Axis, BodyBox, Cells, Face, Ground, Limit, METRE, REPLAY_SWEEPS, Sweep, VOXEL};
use crate::actors::position::MorkPosition;
use crate::content::MorkHabitus;
use crate::movement::{ActorState, Ladders, MorkMovementMode, MoveInput, prone, tick_hz_of, walking};
use crate::world::ChunkPos;
use crate::world::coords::EDGE;
use crate::world::plants::PlantId;

/// Result of one actor tick on faceted ground: the post-step state and, when a horizontal walk leg
/// ended short against a standing plant cylinder, that plant's identity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepResult {
    pub state: ActorState,
    pub blocked_plant: Option<PlantId>,
}

/// The most parts a leg is walked in: past them it ends where it is.
pub(super) const PARTS: usize = 64;
/// The most ways a turned walk takes one after another, each along one thing more that it met.
pub(super) const WAYS: usize = 4;
/// A walk that got on by one part in this many of its way stays on what bears it for what is left. Turned along a steep
/// face it would else slide off the slope it climbs beside it; one that got less may, as many a body gets past only so.
const STAYS: i64 = 4;
/// The whole parts a climb takes in one way along.
const AT_ONCE: i32 = 4;
/// A climb that gets less than this of a longer way ends the leg for this tick; also the fine grain of a fall's piece
/// and the most the feet alone may rise over the head under a roof.
const CRAWL: i32 = METRE / 1024;
/// The most pieces the question of bearing makes, and the most pieces on end a tick's fall may make that get nowhere.
const TURNS: usize = 8;
/// The units a slide's rounding may leave between a body and the face it lies on.
pub(super) const ROUNDING: i32 = 2;
/// A straight fall past this forgets the faces held before it, as they may no longer lie beside the body.
const FELL_CLEAR: i32 = 4;
/// Within this on every axis of where faces were last held anew, a stopped way means the body is wedged there.
const STILL_NEAR: i32 = 16;
/// The rounding of eight pieces added to what an exhausted question sank when judging the slope of the way it got.
const EXHAUSTED_SLACK: i32 = 16;
/// A piece that spends at least one of this many of itself grows the grain; any other got nowhere.
const GAIN_SHARE: i64 = 8;
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "a handful of voxels")]
pub(super) const CHUNK: i32 = EDGE as i32 * VOXEL;

/// Told of what a step does, for tests and counts. Places are in units from the low corner of the chunk the body
/// began the step in.
pub trait Watch {
    /// A sweep the step made and what it was for, with the box as it was before it.
    fn swept(&mut self, _why: Purpose, _body: &Aabb, _axis: Axis, _by: i32, _found: Sweep) {}
    /// A look of whether a body is borne, which is told of as one sweep too and costs another thing.
    fn looked(&mut self) {}
    /// A raised piece of a fall or the raised way of a climb, and whether that move met something.
    fn raised(&mut self, _met: bool) {}
    /// A part of a walk that rose over a slope, by where the feet were and where they came to.
    fn lifted(&mut self, _from: [i32; 3], _to: [i32; 3]) {}
    /// The face that ended a leg short and that it is turned along, once a leg: the one in its way where the body
    /// stood, or, where a climb of that one found another to have cut it short, that other. Not the faces of a climb's
    /// other tries.
    fn ended(&mut self, _face: Face) {}
    /// A voxel's field and mark read while working out a floor's level.
    fn asked(&mut self) {}
    /// A step up that was kept: the body's box before and after, and the levels stepped from and to.
    fn stepped(&mut self, _from: &Aabb, _to: &Aabb, _here: i32, _there: i32) {}
    /// A step up that was tried and refused, and why.
    fn refused(&mut self, _why: Refused) {}
}

impl Watch for () {}

/// Why a tried step up was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Even raised, the feet could not move forward over what blocked the walk.
    High,
    /// The raised feet came down no higher than where the body stood.
    Flat,
    /// A voxel needed to decide a floor's level lay in an unheld chunk or outside the reach.
    Unknown,
    /// The floor levels or rise did not satisfy the count or height rule: `(here, there, rise)`.
    Count(i32, i32, i32),
    /// Not enough room over the head on both sides of the riser and over it.
    Roof,
    /// What lies under the body at its full box after the step does not bear it.
    Steep,
}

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
    /// Stepping up onto a higher floor.
    Step,
}

/// The feet of a body at `position`, in units from its chunk's low corner. A position is put on the grid here.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "a chunk is 2^23 units")]
pub fn feet_of(position: &MorkPosition) -> [i32; 3] {
    position.offset.map(|metres| (metres * METRE as f32).round() as i32)
}

/// Converts grid-unit `feet` relative to `chunk` back into a normalized [`MorkPosition`].
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "within a chunk, so exact in f32")]
pub fn position_of(chunk: [i32; 3], feet: [i32; 3]) -> MorkPosition {
    MorkPosition {
        chunk: std::array::from_fn(|i| chunk[i].wrapping_add(feet[i].div_euclid(CHUNK))),
        offset: feet.map(|c| c.rem_euclid(CHUNK) as f32 / METRE as f32),
    }
}

/// The quotient away from zero.
pub(super) fn away(of: i128, by: i128) -> i128 {
    (of.abs() + by - 1) / by * of.signum()
}

pub(super) fn narrow(value: i128) -> i32 {
    i32::try_from(value).expect("no more than the way it is a share of")
}

/// What a fall of `left` comes to along `way`, which goes down: how far down, and how far along x and z.
fn slid(way: [i64; 3], left: i32) -> (i32, [i32; 2]) {
    let square: i128 = way.iter().map(|&c| i128::from(c) * i128::from(c)).sum();
    let down = i128::from(-way[1]);
    let drop = narrow(i128::from(left) * down * down / square);
    (drop, [0, 2].map(|i| narrow(away(i128::from(left) * down * i128::from(way[i]), square))))
}

/// How high a body must lift to pass along `across` one axis at a time without entering any held face that looks up.
fn lift_of(faces: &Faces, across: [i32; 2]) -> i64 {
    faces.held().iter().filter(|n| n[1] > 0).fold(0, |over, n| {
        let into: i64 =
            [(n[0], across[0]), (n[2], across[1])].map(|(n, by)| (-i64::from(n) * i64::from(by)).max(0)).iter().sum();
        let need = if into == 0 { 0 } else { into / i64::from(n[1]) + 2 };
        over.max(need)
    })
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

/// Where a tick's walk is: all that a try changes, to go back to from one that is not kept.
#[derive(Clone, Copy)]
struct At {
    body: Aabb,
    rests: bool,
    stepped: bool,
    turning: Turning,
}

impl At {
    /// Where a tick begins, with the box at `body`.
    fn start(body: Aabb) -> Self {
        let turning = Turning { shut: false, stays: false, climbs_from: body.low, most: i32::MAX };
        Self { body, rests: false, stepped: false, turning }
    }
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
    aside: [i32; 2],
    ran_out: bool,
    faces: Faces,
}

/// One straight piece of a fall: its length along the line, its drop and sideways shift, and the lift its held faces
/// ask for along `across`.
struct Piece {
    len: i32,
    drop: i32,
    across: [i32; 2],
    raise: i64,
}

impl Piece {
    fn full(faces: &Faces, way: [i64; 3], len: i32) -> Self {
        let (drop, across) = slid(way, len);
        Self { len, drop, across, raise: lift_of(faces, across) }
    }

    /// Cuts this piece so its staircase fits in `room`, or falls back to the least representable step along `way`.
    fn cut(self, faces: &Faces, way: [i64; 3], left: i32, quarter: i32, room: i32, off: i64) -> Self {
        let unit = [0, 2].map(|i| i32::try_from(way[i].signum()).expect("a sign"));
        let play = lift_of(faces, unit) + 1;
        let scaled = narrow(i128::from(self.len) * i128::from((i64::from(room) - play).max(0)) / i128::from(off));
        let (drop, across) = slid(way, scaled);
        if drop > 0 {
            Self { len: scaled, drop, across, raise: lift_of(faces, across) }
        } else {
            let square: i128 = way.iter().map(|&c| i128::from(c) * i128::from(c)).sum();
            let down = i128::from(-way[1]);
            let side = way[0].abs().max(way[2].abs());
            let drop = if side == 0 { 1 } else { i32::try_from((-way[1]) / side).unwrap_or(i32::MAX) }
                .clamp(1, left.min(quarter).max(1));
            let down_sq = down * down;
            let len = narrow(((i128::from(drop) * square + down_sq - 1) / down_sq).min(i128::from(left)));
            Self { len, drop, across: unit, raise: lift_of(faces, unit) }
        }
    }
}

/// What one piece of a turned fall came to.
struct PieceMade {
    /// How much of the fall the piece spent, out of `len`.
    spent: i32,
    len: i32,
    /// Whether a lowered head got past what stopped the raised one, so the piece drops to the fine grain.
    doubt: bool,
    /// What the sweep down at the end of the piece met.
    under: Option<Face>,
}

/// Ladder run tops that bear a body coming down onto them, or nothing (`NoTops`) for solid-only walks.
pub(super) trait Tops: Copy {
    const ACTIVE: bool;

    /// If a ladder run top catches a downward sweep of `body` by `by` (negative) at or above `moved`, returns the
    /// stopped movement `>= moved`.
    fn stop_down(self, cells: &Cells, body: &Aabb, by: i32, moved: i32) -> Option<i32>;
}

#[derive(Clone, Copy)]
pub(super) struct NoTops;

impl Tops for NoTops {
    const ACTIVE: bool = false;

    fn stop_down(self, _cells: &Cells, _body: &Aabb, _by: i32, _moved: i32) -> Option<i32> {
        None
    }
}

pub(super) struct Walker<'a, W, T = NoTops> {
    cells: &'a Cells,
    watch: &'a mut W,
    body: Aabb,
    /// Explicit horizontal actor radius in grid units, kept fixed even when `body` is vertically
    /// clipped or widened for ground sweeps.
    radius: i32,
    tops: T,
    /// The box lies against a face under it that bears it by itself, so no sweep has to ask.
    rests: bool,
    /// Where the body was last let down to see whether it is borne, and the answer: a leg asks at its end, and the
    /// step asks again there.
    asked: Option<([i32; 3], bool)>,
    /// The face a sweep down last came to lie on, and where: what a look there would ask for again.
    on: Option<(Aabb, Face)>,
    /// What the sweeps being made are for, as the watch is told.
    why: Purpose,
    /// The kind's step height in grid units.
    step: i32,
    /// Whether content's `step_height` entitles this kind to the block-counting rule.
    counts: bool,
    /// Whether this tick has already kept a step up.
    stepped: bool,
    turning: Turning,
}

/// How this tick's walk goes on along what it met.
#[derive(Clone, Copy)]
struct Turning {
    /// Whether what it met leaves it no way on.
    shut: bool,
    /// Whether it got on so far that what is left of it may not take the body off what bears it.
    stays: bool,
    /// The feet's low corner that the climbing counts from: where the walk began, or where a step up put it.
    climbs_from: [i32; 3],
    /// The furthest that it may take the body along each axis from there.
    most: i32,
}

impl<'a, W: Watch> Walker<'a, W, NoTops> {
    pub(super) fn new(cells: &'a Cells, watch: &'a mut W, body: Aabb) -> Self {
        Self::with_tops(cells, watch, body, NoTops)
    }

    fn steps(cells: &'a Cells, watch: &'a mut W, body: Aabb, reach: &Reach) -> Self {
        Self::steps_with_tops(cells, watch, body, reach, NoTops)
    }
}

impl<'a, W: Watch, T: Tops> Walker<'a, W, T> {
    pub(super) fn with_tops(cells: &'a Cells, watch: &'a mut W, body: Aabb, tops: T) -> Self {
        let At { body, rests, stepped, turning } = At::start(body);
        Self {
            cells,
            watch,
            body,
            radius: (body.high[0] - body.low[0]) / 2,
            tops,
            rests,
            asked: None,
            on: None,
            why: Purpose::Walk,
            step: 0,
            counts: false,
            stepped,
            turning,
        }
    }

    fn steps_with_tops(cells: &'a Cells, watch: &'a mut W, body: Aabb, reach: &Reach, tops: T) -> Self {
        Self { step: reach.step_height(), counts: reach.counts_blocks(), ..Self::with_tops(cells, watch, body, tops) }
    }

    #[cfg(test)]
    pub(super) fn falls(&mut self, far: i32) -> i32 {
        self.why = Purpose::Fall;
        self.fall(far, false).sank
    }

    #[cfg(test)]
    pub(super) fn is_borne(&mut self) -> bool {
        self.borne()
    }

    #[cfg(test)]
    pub(super) fn low(&self) -> [i32; 3] {
        self.body.low
    }

    /// The rise and the two legs of a tick. Says whether the body came off what bears it, along which axes the walk as
    /// it was asked for was stopped, and any standing plant whose side stopped a horizontal walk leg short.
    fn advance(
        &mut self,
        way: [i32; 2],
        rise: i32,
        walks: bool,
        velocity: &mut [f32; 3],
    ) -> (bool, [bool; 2], Option<PlantId>) {
        self.why = Purpose::Walk;
        // A body that rises does so first, or the slope it jumps from would stop it going along.
        if velocity[1] > 0.0 && self.go(Axis::Y, rise).met.is_some() {
            velocity[1] = 0.0;
        }
        self.legs(way, walks, velocity)
    }

    /// The state the tick that sets out as `aim` ends in, and the axes its walk was stopped along.
    ///
    /// Settling sweeps once the tick is over the cap: `<= 68` (`borne`) if `!loose` and still borne; `+ 277`
    /// (`fall(far, false)` `<= 8` + `borne` `<= 68` + `far >= PROBE` fallback: `borne` `<= 68` + `fall(PROBE, true)`
    /// `<= 65` + `borne` `<= 68`) if unborne at 30 Hz (`far = 27_962 >= PROBE`). A grounded tick on bearing ground
    /// that goes `loose` skips the leading `borne` (`<= 277` settling, `<= 383 + 73 + 277 = 733` total); an airborne
    /// fall that crosses the cap inside `fall` already sank, so the fallback cannot run (`<= 383 + 7 + 68 = 458`).
    /// Only a tick that began `grounded` over unborne ground can take both (`<= 383 + 73 + 345 = 801`).
    fn tick(&mut self, aim: Aim, state: &ActorState, input: MoveInput) -> (StepResult, [bool; 2]) {
        let (mut velocity, walks) = (aim.velocity, aim.walks(state));
        // Nothing of what the walker did before counts: a jump is asked about, and then made, after a walk on foot.
        let stood = At::start(aim.body);
        self.back(stood);
        (self.asked, self.on) = (None, None);
        let (loose, blocked, blocked_plant) = self.advance(aim.way, aim.rise, walks, &mut velocity);
        let walked = velocity;
        let mut grounded = velocity[1] <= 0.0 && {
            (walks && !loose && self.borne()) || {
                let far = aim.rise.min(0).saturating_neg();
                let start = self.at();
                self.why = Purpose::Fall;
                let mut fall = self.fall(far, false);
                let mut borne = self.borne();
                // A fall that reached the question's length, began on ground and got no lower tries the start again
                // and, if not borne there either, takes the question's own way so the tick ends borne or lower.
                if !borne && far >= PROBE && fall.touched && fall.sank == 0 {
                    self.back(start);
                    borne = self.borne();
                    if !borne {
                        self.why = Purpose::Fall;
                        fall = self.fall(PROBE, true);
                        borne = self.borne();
                    }
                }
                debug_assert!(
                    borne || far < PROBE || self.body.low[1] < start.body.low[1],
                    "fall of {far} units ended neither borne nor lower"
                );
                if !borne {
                    held_off(&mut velocity, &fall.faces);
                }
                borne
            }
        };
        // In a corner a leg may still climb a little that the turn or a fall takes back, over and over: a body that is
        // shut in and got no further the way it walks stays where it stood.
        if self.turning.shut && state.grounded && !self.over() && self.got(stood, aim.way) <= 0 {
            let end = self.at();
            self.back(At { rests: false, ..stood });
            if self.borne() {
                (grounded, velocity) = (true, walked);
            } else {
                self.back(end);
            }
        }
        if grounded {
            velocity[1] = 0.0;
        }
        let position = position_of(state.position.chunk, self.feet());
        let state = ActorState { position, velocity, grounded, yaw: input.yaw, pitch: input.pitch, ..*state };
        (StepResult { state, blocked_plant }, blocked)
    }

    /// Whether a body at `from` whose walk was stopped along `blocked` gets further along one of those axes from
    /// higher up. It asks as `jump_clears_step` does, from where each layer of voxels above the feet begins, lowest
    /// first, and then from the apex of the jump or the roof under it, as a facet may let a body by only there.
    /// Sweeps: `<= 3 * ((apex + VOXEL - 1) / VOXEL + 1)` (counted in the jump allowance, apart from `step`).
    fn clears(&mut self, from: Aabb, way: [i32; 2], apex: i32, blocked: [bool; 2]) -> bool {
        if blocked == [false; 2] {
            return false;
        }
        self.back(At::start(from));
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

    pub(super) fn go(&mut self, axis: Axis, by: i32) -> Sweep {
        self.go_inner(axis, by, true)
    }

    /// Like [`Walker::go`], but ignores ladder run tops: used by `step_up` and climbing sweeps.
    pub(super) fn go_solid(&mut self, axis: Axis, by: i32) -> Sweep {
        self.go_inner(axis, by, false)
    }

    fn go_inner(&mut self, axis: Axis, by: i32, with_tops: bool) -> Sweep {
        if by == 0 {
            return Sweep { moved: 0, met: None };
        }
        if !self.cells.spend() {
            self.rests = true;
            return Sweep { moved: 0, met: Some(Face::Unread) };
        }
        let raised = self.why == Purpose::Climb && axis != Axis::Y;
        let mut found = if raised {
            self.cells.sweep_raised(&self.body, self.radius, axis, by)
        } else {
            self.cells.sweep_actor(&self.body, self.radius, axis, by)
        };
        if with_tops
            && T::ACTIVE
            && axis == Axis::Y
            && by < 0
            && let Some(stop) = self.tops.stop_down(self.cells, &self.body, by, found.moved)
            && (stop > found.moved || found.met.is_none_or(|face| !self.bears(face)))
        {
            found = Sweep { moved: stop, met: Some(Face::Cut) };
        }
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
        At { body: self.body, rests: self.rests, stepped: self.stepped, turning: self.turning }
    }

    fn back(&mut self, at: At) {
        At { body: self.body, rests: self.rests, stepped: self.stepped, turning: self.turning } = at;
    }

    pub(super) fn feet(&self) -> [i32; 3] {
        let [x, z] = [0, 2].map(|i| i32::midpoint(self.body.low[i], self.body.high[i]));
        [x, self.body.low[1], z]
    }

    /// Climbs a bearing upward-facing facet encountered during a ladder pull, by at most one `PART`'s horizontal run
    /// (keeping all sweeps within `MARGIN` of the box) and never above `ceiling_y`. Returns `(moved, stopped)`.
    pub(super) fn climb_pull(&mut self, axis: Axis, left: i32, under: Face, ceiling_y: i32) -> (i32, bool) {
        let tangent = self.cells.limit.tangent().max(1);
        let max_way = narrow(((i128::from(PART) << 16) / i128::from(tangent)).min(i32::MAX.into()));
        let want = left.clamp(-max_way, max_way);
        if want == 0 {
            return (0, true);
        }
        let before = self.at();
        let mut parts = 1;
        let climbed = self.climb(axis, want, under, &mut parts);
        if self.body.low[1] > ceiling_y {
            self.back(before);
            return (0, true);
        }
        let stopped = climbed.along != want && climbed.stop.is_some();
        (climbed.along, stopped)
    }

    /// Whether this tick has reached its sweep cap.
    fn over(&self) -> bool {
        self.cells.reached_cap()
    }

    /// Whether a face under a body bears it, whatever else is about.
    fn bears(&self, face: Face) -> bool {
        match face {
            Face::Cube(_) | Face::Cut | Face::PlantTop | Face::Unread => true,
            Face::Facet(grows) => self.cells.limit.holds(grows),
            Face::PlantSide(_, _) => false,
        }
    }

    /// Whether a way down `way` is no steeper than the limit.
    fn gentle(&self, way: [i64; 3]) -> bool {
        let [x, y, z] = way.map(i128::from);
        (y * y) << 16 <= i128::from(self.cells.limit.squared_tangent()) * (x * x + z * z)
    }

    /// Lets the body down by `far`, turning the fall in straight pieces along every face that does not bear it.
    /// `asks` is true when called for the question of bearing.
    ///
    /// Sweeps: `asks == true` takes `<= 65` (`1` first + `8 * 7` pieces + `7` straight drops + `1` exhaustion check);
    /// `asks == false` entered already `over()` takes `<= 8` (`1` first + `7` one piece); crossing the cap inside
    /// `fall` takes `<= (CAP - 1) + 7` and has `sank > 0` (`nowhere == TURNS` stops a zero-sink fall at `<= 64`).
    fn fall(&mut self, far: i32, asks: bool) -> Fall {
        let top = self.body.low[1];
        let first = self.go(Axis::Y, -far);
        // A slide rounds what it goes down to whole units, which may leave a body a unit or two over its face.
        let touched = first.moved >= -ROUNDING && first.met.is_some();
        let mut faces = Faces::default();
        let mut anew = self.body.low;
        let mut left = far + first.moved;
        let mut on = first.met;
        let mut grain = PROBE;
        let mut aside = [0; 2];
        let mut pieces = 0;
        let mut nowhere = 0;
        let mut ran_out = false;
        while left > 0 && (!asks || self.little(top - self.body.low[1])) {
            if self.cells.replay_exhausted() {
                break;
            }
            let work_out = if asks { pieces == TURNS } else { nowhere == TURNS || (pieces > 0 && self.over()) };
            if work_out {
                ran_out = true;
                break;
            }
            let Some(face) = on else {
                let found = self.go(Axis::Y, -left);
                left += found.moved;
                if -found.moved > FELL_CLEAR {
                    faces = Faces::default();
                    anew = self.body.low;
                }
                on = found.met;
                if on.is_none() {
                    break;
                }
                continue;
            };
            if self.bears(face) {
                break;
            }
            faces.add(normal(face, Axis::Y, false));
            let Some(way) = faces.way().filter(|&way| way[1] != 0 && !self.gentle(way)) else {
                if (0..3).all(|i| (self.body.low[i] - anew[i]).abs() <= STILL_NEAR) {
                    break;
                }
                faces = Faces::default();
                anew = self.body.low;
                continue;
            };
            let was = self.body;
            let had = faces;
            let Some(made) = self.piece(&mut faces, way, far, left, grain, &mut aside) else {
                ran_out = true;
                break;
            };
            pieces += 1;
            left -= made.spent;
            if i64::from(made.spent) * GAIN_SHARE >= i64::from(made.len) {
                grain = (grain * 4).min(PART);
                nowhere = 0;
            } else {
                nowhere += 1;
            }
            if made.doubt {
                grain = CRAWL;
            }
            if self.body == was && faces.held() == had.held() && !made.doubt {
                break;
            }
            if self.body != was {
                on = made.under;
            }
        }
        // Exhausted work is no footing by itself: a piece with no sweep down may leave a free unit under the body.
        if asks && ran_out && self.body.low[1] == top && on.is_none() {
            let found = self.go(Axis::Y, -1);
            if let Some(face) = found.met {
                faces.add(normal(face, Axis::Y, false));
            }
        }
        // `borne` reads how far a body sank, and would take a rise for support.
        debug_assert!(self.body.low[1] <= top, "a fall gained {} units", self.body.low[1] - top);
        Fall { touched, sank: top - self.body.low[1], aside, ran_out, faces }
    }

    /// Takes the whole body down `way` in one piece whose staircase stays within `grain` of the line, and adds to
    /// `faces` what stops it. None where even the least piece has no room.
    /// Sweeps: `<= 7` (`1` head lift + `5` X/Z with doubt probe and retry + `1` drop).
    fn piece(
        &mut self,
        faces: &mut Faces,
        way: [i64; 3],
        far: i32,
        left: i32,
        grain: i32,
        aside: &mut [i32; 2],
    ) -> Option<PieceMade> {
        let begun = self.at();
        if self.cells.replay_exhausted() {
            return None;
        }
        let tall = begun.body.high[1] - begun.body.low[1];
        let quarter = tall / 4;
        let mut piece = Piece::full(faces, way, left);
        let bound = grain.min(quarter);
        let off = piece.raise.max(i64::from(piece.drop));
        if off > i64::from(bound) {
            piece = piece.cut(faces, way, left, quarter, bound, off);
        }
        if piece.raise > i64::from(quarter) {
            return None;
        }
        let mut raise = i32::try_from(piece.raise).expect("within a quarter of the body's height");
        let fine = grain == CRAWL;
        let head_want = if fine { (raise - CRAWL).max(0) } else { raise };
        let whole = self.go(Axis::Y, head_want).moved;
        if self.cells.replay_exhausted() {
            self.back(begun);
            return None;
        }
        let room = whole + CRAWL;
        if raise > room {
            piece = piece.cut(faces, way, left, quarter, room, i64::from(raise));
            if piece.raise > i64::from(room) || piece.raise > i64::from(quarter) {
                self.back(begun);
                return None;
            }
            raise = i32::try_from(piece.raise).expect("within room and a quarter of the body's height");
        }
        // Within the volume already swept up; under a roof the feet alone take at most `CRAWL` over the head.
        let head_up = if fine { (raise - CRAWL).max(0) } else { raise.min(whole) };
        debug_assert!(head_up >= 0 && head_up <= whole, "head_up {head_up} outside 0..={whole}");
        self.body = begun.body.moved(Axis::Y, head_up);
        self.body.low[1] = begun.body.low[1] + raise;
        self.rests &= raise == 0;
        let start = self.at();
        let mut moved = [0; 2];
        let mut stopped = None;
        let mut doubt = false;
        // All pieces of one fall stay within half the fall (or the probe) plus rounding on each axis, for the reach.
        let most = (far / 2).max(PROBE) + ROUNDING;
        let held = |i: usize, by: i32| by.clamp(-most - aside[i], most - aside[i]);
        for (i, axis) in [Axis::X, Axis::Z].into_iter().enumerate() {
            let by = held(i, piece.across[i]);
            let found = self.go(axis, by);
            moved[i] = found.moved;
            let Some(face) = found.met else { continue };
            let against = normal(face, axis, by > 0);
            // Both axes keep the same share of the piece, or the free axis would take the body off its line.
            let (mut gone, mut of) = (i128::from(found.moved.abs()), i128::from(piece.across[i].abs().max(1)));
            // A face looking up comes nearer as the body sinks, so the way down meets its plane sooner.
            if against[1] > 0 {
                let [x, y, z] = against.map(i128::from);
                let level = x * i128::from(moved[0]) + z * i128::from(moved[1]);
                let down =
                    x * i128::from(piece.across[0]) - y * i128::from(piece.drop) + z * i128::from(piece.across[1]);
                if level < 0 && down < level {
                    (gone, of) = (-level, -down);
                }
            }
            let part = |whole: i32| narrow(i128::from(whole) * gone / of);
            let share_drop = part(piece.drop);
            if !fine && raise.max(piece.drop) > CRAWL {
                let mut probe = self.body;
                probe.high[1] = begun.body.high[1] - share_drop;
                debug_assert!(probe.high[1] > probe.low[1], "inverted doubt box: {probe:?}");
                self.body = probe;
                doubt = self.go(axis, by.signum()).moved != 0;
            }
            if !doubt {
                faces.add(against);
            }
            self.back(start);
            let cut = |i: usize| held(i, part(piece.across[i]));
            moved = [self.go(Axis::X, cut(0)).moved, self.go(Axis::Z, cut(1)).moved];
            stopped = Some(share_drop);
            break;
        }
        if raise > 0 {
            self.watch.raised(stopped.is_some());
        }
        let due = stopped.unwrap_or(piece.drop);
        let found = self.go(Axis::Y, -(due + raise));
        // A fall gains no height: footing is read from how far a body sank.
        if self.body.low[1] > begun.body.low[1] {
            self.back(begun);
            if let Some(face) = found.met {
                faces.add(normal(face, Axis::Y, false));
            }
            return Some(PieceMade { spent: 0, len: piece.len, doubt, under: None });
        }
        // Back at full height, within the volume the way down just cleared.
        self.body.high[1] = self.body.low[1] + tall;
        if let Some(face) = found.met {
            self.on = Some((self.body, face));
        }
        for i in 0..2 {
            aside[i] += moved[i];
        }
        let sunk = (-found.moved - raise).clamp(0, piece.drop);
        let spent =
            if sunk == 0 { 0 } else { narrow(i128::from(piece.len) * i128::from(sunk) / i128::from(piece.drop)) };
        Some(PieceMade { spent, len: piece.len, doubt, under: found.met })
    }

    /// Whether something bears the body where it is: what is right under it, or, where that alone is too steep, that it
    /// cannot slide down from rest. The one answer for standing, jumping and promotion, and it asks no speed and no
    /// tick. Sweeps: `<= 68` (`3` look + `65` `slides_little`), or `<= 67` when `self.on` matches `self.body`.
    pub(super) fn borne(&mut self) -> bool {
        if self.rests || self.cells.replay_exhausted() {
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
        // Skip once a replay has run out of sweeps, and do not spend a replay's budget on the diagnostic check.
        #[cfg(debug_assertions)]
        if !self.cells.replay_exhausted() {
            let (counted, left) = (self.cells.sweeps.get(), self.cells.replay_left.replace(u32::MAX));
            let fall = Walker::with_tops(self.cells, &mut (), at.body, self.tops).slides_little();
            self.cells.replay_left.set(left);
            self.cells.sweeps.set(counted);
            assert_eq!(borne, fall, "the look and the turned fall differ at {:?}", at.body);
        }
        self.asked = Some((self.body.low, borne));
        borne
    }

    /// Whether a fall from here, turned along what it meets, leaves the body at rest or sinks no more than a slope at
    /// the limit does.
    fn slides_little(&mut self) -> bool {
        let fall = self.fall(PROBE, true);
        fall.touched
            && (fall.sank == 0
                || (!fall.ran_out && self.little(fall.sank))
                || (fall.ran_out
                    && self.little(fall.sank)
                    && fall.aside != [0; 2]
                    && self.gentle([fall.aside[0], fall.sank + EXHAUSTED_SLACK, fall.aside[1]].map(i64::from))))
    }

    /// A body sinks by the squared sine of the slope it slides down, of the way it falls.
    fn little(&self, sank: i32) -> bool {
        let squared = self.cells.limit.squared_tangent();
        i64::from(sank) * (65536 + squared) <= i64::from(PROBE) * squared
    }

    /// What [`Walker::slides_little`] would answer, where its first turn settles it, in that turn's own whole numbers
    /// and with less asked of the ground. None where it takes more turns or something stands beside the first. It
    /// leaves the body wherever it came to. Sweeps: `<= 3` (`1` down + `1` filled + `1` down), `<= 2` on `self.on` hit.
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
        if !self.little(sunk) {
            return Some(false);
        }
        if self.bears(face) {
            return Some(true);
        }
        let out = normal(face, Axis::Y, false);
        if out[1] <= 0 {
            return None;
        }
        let mut faces = Faces::default();
        faces.add(out);
        let Some(way) = faces.way().filter(|&way| way[1] != 0) else {
            return Some(true);
        };
        let (drop, across) = slid(way, PROBE - sunk);
        if drop == 0 {
            return None;
        }
        // What the turn's two ways along and its way down go into. Over a single face it needs no lift.
        let [x, z] = across;
        let first = self.body.moved(Axis::X, x);
        let end = first.moved(Axis::Z, z);
        let into = [ahead(self.body, Axis::X, x), ahead(first, Axis::Z, z), ahead(end, Axis::Y, -drop)];
        if self.cells.has_plant_in_footprint(&self.body, self.radius, across, [end.low[1] - drop, self.body.high[1]]) {
            return None;
        }
        if !self.cells.spend() {
            return Some(true);
        }
        let filled = self.cells.filled(&into);
        self.watch.looked();
        self.watch.swept(self.why, &self.body, Axis::Y, -drop, Sweep { moved: -drop, met: None });
        if filled & 0b011 != 0 {
            return None;
        }
        if T::ACTIVE && self.tops.stop_down(self.cells, &end, -drop, -drop).is_some() {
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
    /// Sweeps: `<= 69` (`2` down + `67` `borne` with `self.on` set by down); `<= 70` with `walk`'s leading `go`.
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
    /// Sweeps per inner try: `<= 71` (`1` down + `2` headrooms + `68` `borne`); setting `off` takes `<= 2` (no `borne`).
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
        'parts: while got < far && *parts > 0 && !self.over() {
            let (mut part, mut tries) = (longest.min(far - got), 0);
            loop {
                let x = got + part;
                (self.body, self.rests) = (raised.moved(axis, x * sign), false);
                let down = self.go(Axis::Y, -(raised.low[1] - floor + PART));
                if self.cells.replay_exhausted() {
                    ended = true;
                    break 'parts;
                }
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
                                if part == 0 || self.over() {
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
                    if self.bears(on) || (self.borne() && !self.cells.replay_exhausted()) {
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
                if (tries == 4 || rose > lift_of(part)) && lift_of(part) < raised.low[1] - floor && !self.over() {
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
                if tries == 4 || part == 0 || self.over() {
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
        if need == 0 {
            return Sweep { moved: 0, met: None };
        }
        if !self.cells.spend() {
            self.rests = true;
            return Sweep { moved: 0, met: Some(Face::Unread) };
        }
        let a = axis as usize;
        // The head's own layer: what is under it the way along has passed.
        let mut head = body;
        head.low[1] = head.high[1] - 1;
        head.low[a] += over.0.min(over.1);
        head.high[a] += over.0.max(over.1);
        let cx = i32::midpoint(body.low[0], body.high[0]);
        let cz = i32::midpoint(body.low[2], body.high[2]);
        let mut c0 = [cx, cz];
        let mut c1 = [cx, cz];
        let horiz = usize::from(axis == Axis::Z);
        c0[horiz] += over.0;
        c1[horiz] += over.1;
        let found = self.cells.headroom_sweep(&head, self.radius, c0, c1, need);
        self.watch.swept(self.why, &head, Axis::Y, need, found);
        self.body = head.moved(Axis::Y, found.moved);
        self.rests &= found.moved == 0;
        found
    }

    /// Tries to step up over what blocked the walk along `axis`, at most once a tick. Returns how far along `axis` the
    /// body moved when the step is kept.
    /// Sweeps: `<= 71` (`1` along + `1` down + `1` stood fallback + `1` headroom + `67` `borne` with `self.on` set).
    fn step_up(&mut self, axis: Axis, left: i32, wall: Option<Face>) -> Option<i32> {
        let step = self.step;
        if step <= 0 {
            return None;
        }
        let most = if self.counts { 2 * VOXEL - 1 } else { step };
        let (start, stood) = (self.at(), self.on);
        let from = start.body;
        let a = axis as usize;
        let width = from.high[a] - from.low[a];
        let stride = left.clamp(-PART.min(width), PART.min(width));
        let mut near = from;
        near.low[a] += stride.min(0);
        near.high[a] += stride.max(0);
        near.low[1] = from.low[1] - VOXEL;
        near.high[1] = from.low[1] + most.max(VOXEL) + 1;
        // Natural ground has no step: where no nearby cell is marked and no flat-top rock lies
        // within `step`, make neither sweeps nor level reads.
        if !self.cells.marked(&near)
            && !self.cells.has_plant_top(&from, self.radius, axis, stride, from.low[1], from.low[1] + step)
        {
            return None;
        }
        let no = |walker: &mut Self, why: Refused| {
            walker.back(start);
            walker.on = stood;
            walker.watch.refused(why);
            None
        };
        // Content holds `step_height <= height / 2`, so every kind that counts blocks is at least 1 m tall and one
        // that does not lifts at most half its height: raising the feet alone up to one unit under the head always
        // leaves a clear upper slice inside `from`, so no preliminary whole-body lift is needed.
        let tall = from.high[1] - from.low[1];
        let feet_up = most.min(tall - 1);
        if feet_up <= 0 {
            return None;
        }
        self.body.low[1] += feet_up;
        self.rests = false;
        let along = self.go(axis, stride).moved;
        if along == 0 {
            return no(self, Refused::High);
        }
        let down = self.go_solid(Axis::Y, -feet_up);
        if self.cells.replay_exhausted() {
            return no(self, Refused::High);
        }
        let rise = self.body.low[1] - from.low[1];
        let Some(on) = down.met.filter(|_| rise > 0) else {
            return no(self, Refused::Flat);
        };
        let over = from.moved(axis, along).moved(Axis::Y, rise);
        let Some((here, _)) = self.cells.levels(&from, || self.watch.asked()) else {
            return no(self, Refused::Unknown);
        };
        let Some((_, there)) = self.cells.levels(&over, || self.watch.asked()) else {
            return no(self, Refused::Unknown);
        };
        let by_count = !matches!(on, Face::PlantTop)
            && self.counts
            && there - here == 1
            && (-1..=1).contains(&here)
            && rise < 2 * VOXEL;
        let by_height = if by_count {
            false
        } else {
            let flat = |face: Face| matches!(face, Face::Cube(_) | Face::Cut | Face::PlantTop);
            rise <= step
                && !(here <= 0 && there == 2)
                && (flat(on)
                    || wall.is_some_and(flat)
                    || match stood {
                        Some((body, face)) if body == from => flat(face),
                        _ => {
                            self.back(start);
                            let met = self.go_solid(Axis::Y, -1).met;
                            self.back(start);
                            met.is_some_and(flat)
                        }
                    })
        };
        if !by_count && !by_height {
            return no(self, Refused::Count(here, there, rise));
        }
        // Check room over the head on both sides of the riser and across it for the actual rise; the volume below
        // `from.high[1]` was already swept clear at `from` and across the riser by `along` and `down`.
        if self.headroom(from, axis, (0, along), rise).moved < rise {
            return no(self, Refused::Roof);
        }
        // What bears the body after a step is asked at its full box, not read off the single face the feet met.
        let bears_on = self.bears(on);
        (self.body, self.rests) = (over, bears_on);
        self.on = (!T::ACTIVE || bears_on).then_some((over, on));
        if !self.borne() || self.cells.replay_exhausted() {
            return no(self, Refused::Steep);
        }
        self.watch.stepped(&from, &over, here, there);
        self.turning.climbs_from = over.low;
        Some(along)
    }

    /// Walks along one axis on the ground. What is left of the way, and what stops it. `loose` is set where the body
    /// comes off what bears it, from where on it goes straight.
    fn walk(&mut self, axis: Axis, by: i32, loose: &mut bool) -> (i32, Option<Face>) {
        let width = self.body.high[0] - self.body.low[0];
        let mut left = by;
        // The parts that may still rise, as the rounding of each adds to what a walk gains.
        let mut parts = PARTS;
        for _ in 0..PARTS {
            if left == 0 || self.over() {
                return (left, None);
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
            if self.over() {
                return (left, None);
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
                if parts == 0 || self.over() {
                    return (left, None);
                }
                // A body squeezed into a corner gets on by less each time, at some thirty sweeps a go.
                if !climbed.ended && (climbed.along.abs() >= CRAWL || left == 0 || climbed.off) {
                    continue;
                }
                // What cut its parts short is what stands in its way, and what it is turned along.
                stop = climbed.stop.or(stop);
            }
            if !self.stepped && !*loose && left != 0 && stop.is_some() && !self.cells.replay_exhausted() {
                let was = std::mem::replace(&mut self.why, Purpose::Step);
                let stepped = self.step_up(axis, left, stop);
                self.why = was;
                if let Some(along) = stepped {
                    left -= along;
                    self.stepped = true;
                    continue;
                }
            }
            if let Some(face) = stop {
                self.watch.ended(face);
            }
            return (left, stop);
        }
        (left, None)
    }

    /// How far the body got from `stood` the way it was to walk, of no particular scale.
    fn got(&self, stood: At, way: [i32; 2]) -> i64 {
        let far = |axis: usize| i64::from(self.body.low[axis]) - i64::from(stood.body.low[axis]);
        far(0) * i64::from(way[0]) + far(2) * i64::from(way[1])
    }

    /// Whether the feet at `low` are higher over where the tick's climbing began than the limit carries over the way made
    /// good. Each part of a walk keeps to the limit for its own way; between two steep faces it could go forth on one
    /// line and back on the other, and rise with both or keep on the way back what it rose on the way forth. Each part
    /// may add a unit by rounding. Not asked of the way of a body that came off.
    fn too_high(&self, low: [i32; 3]) -> bool {
        let [x, y, z] = std::array::from_fn(|axis| i64::from(low[axis]) - i64::from(self.turning.climbs_from[axis]));
        (y - i64::try_from(PARTS).unwrap_or(i64::MAX)) << 16 > (x.abs() + z.abs()) * self.cells.limit.tangent()
    }

    /// The two legs of a walk, and where something that stands across them stopped one, what is left of both along it.
    /// On the ground `velocity` loses what was stopped, but not what was turned: each axis gains speed by itself, so a
    /// speed cut to the line would never gain the walk's share of it. Says whether the body came off what bears it, along
    /// which axes the two legs were stopped, and the last plant that stopped the walk.
    fn legs(&mut self, way: [i32; 2], walks: bool, velocity: &mut [f32; 3]) -> (bool, [bool; 2], Option<PlantId>) {
        self.turning.climbs_from = self.body.low;
        let stood = self.at();
        let (mut loose, mut blocked, mut blocked_plant) = (false, [false; 2], None);
        let (mut left, mut turns) = ([0; 2], false);
        // The speed of a walk begun anew, which loses only what the things it goes along take.
        let mut fresh = *velocity;
        let (mut held, mut steep) = (Walls::default(), Walls::default());
        for (i, axis) in [Axis::X, Axis::Z].into_iter().enumerate() {
            if walks && self.over() {
                break;
            }
            let met;
            (left[i], met) = if walks && !loose {
                self.walk(axis, way[i], &mut loose)
            } else {
                let found = self.go(axis, way[i]);
                if let Some(face) = found.met {
                    self.watch.ended(face);
                }
                (way[i] - found.moved, found.met)
            };
            // A leg that ran out of parts has way left that nothing stopped.
            let Some(face) = met.filter(|_| left[i] != 0) else {
                if left[i] != 0 && !self.over() {
                    velocity[2 * i] = 0.0;
                }
                continue;
            };
            blocked[i] = true;
            if let Face::PlantSide(id, _) = face
                && walks
            {
                blocked_plant = Some(id);
            }
            let wall = across(face, i, way[i]);
            held.add(wall);
            if !matches!(face, Face::Facet(_)) || !self.bears(face) {
                steep.add(wall);
                if wall[0] == 0 || wall[1] == 0 {
                    fresh[2 * i] = 0.0;
                }
            }
            if wall[0] != 0 && wall[1] != 0 {
                turns = true;
            } else {
                velocity[2 * i] = 0.0;
            }
        }
        if turns && !walks {
            // Off the ground there is nothing to stay on, and a body keeps the speed it has: that is turned too. It goes
            // no further along either axis than the longer leg would, which is what the tick has read.
            self.turning.most = way[0].abs().max(way[1].abs());
            self.turn(left, &mut held, &mut true, velocity);
            (self.turning.shut, self.turning.most) = (false, i32::MAX);
            [velocity[0], velocity[2]] = held.line(way).map_or([0.0; 2], |line| line.held([velocity[0], velocity[2]]));
        } else if turns && !self.over() {
            let square: i64 = way.map(|c| i64::from(c) * i64::from(c)).iter().sum();
            let far = |walker: &Self| walker.got(stood, way) * STAYS >= square;
            self.turning.stays = far(self);
            let turned = self.at();
            blocked_plant = self.turn(left, &mut held, &mut loose, velocity).or(blocked_plant);
            if !self.turning.stays && !loose && self.body == turned.body && !self.over() {
                self.one_by_one(left, &held);
            }
            self.turning.stays = false;
            if loose && !far(self) && !steep.held().is_empty() && !self.over() {
                let (kept, plant) = self.anew(stood, way, steep, &mut loose, &mut fresh);
                if kept {
                    (*velocity, blocked_plant) = (fresh, plant.or(blocked_plant));
                }
            }
        }
        (loose, blocked, blocked_plant)
    }

    /// Walks the whole `way` again from where the tick `stood`, along the `steep` things that stopped it. One axis after
    /// the other took the body off what bears it and got it little further: in the crease of a slope and a steep face,
    /// the leg that leads away from the slope ends over the face alone, where both axes at once follow the crease. Kept
    /// if it gets further than that did. Says whether it was, and which plant stopped it last.
    fn anew(
        &mut self,
        stood: At,
        way: [i32; 2],
        mut steep: Walls,
        loose: &mut bool,
        velocity: &mut [f32; 3],
    ) -> (bool, Option<PlantId>) {
        let was = self.at();
        let got = self.got(stood, way);
        self.back(stood);
        let mut again = false;
        let plant = self.turn(way, &mut steep, &mut again, velocity);
        if self.got(stood, way) > got.max(0) {
            *loose = again;
            return (true, plant);
        }
        self.back(was);
        (false, None)
    }

    /// Goes on with what is `left` of a walk along the `walls` it met, and along each thing more that this meets, until
    /// nothing is left or they shut it in. Each way is the walk's own, turned: turned from the way before it, it could
    /// lead back. The ways are shares of the one that was left, so that together they are no longer than it. Says
    /// which plant stopped it last.
    fn turn(
        &mut self,
        mut left: [i32; 2],
        walls: &mut Walls,
        loose: &mut bool,
        velocity: &mut [f32; 3],
    ) -> Option<PlantId> {
        let mut plant = None;
        let mut parts = 2 * PARTS;
        for _ in 0..WAYS {
            if left == [0; 2] || self.over() {
                break;
            }
            let Some(line) = walls.line(left) else {
                self.turning.shut = true;
                break;
            };
            let gone = [0, 2].map(|axis| self.body.low[axis] - self.turning.climbs_from[axis]);
            let line = line.within(gone, self.turning.most);
            let (rest, met) = self.along(&line, &mut parts, loose);
            let mut turned = false;
            for i in [line.first, 1 - line.first] {
                let Some(face) = met[i] else { continue };
                self.watch.ended(face);
                if let Face::PlantSide(id, _) = face {
                    plant = Some(id);
                }
                let wall = across(face, i, line.way[i]);
                if (wall[0] == 0 || wall[1] == 0) && (velocity[2 * i] > 0.0) == (line.way[i] > 0) {
                    velocity[2 * i] = 0.0;
                }
                turned |= walls.add(wall);
            }
            if !turned {
                break;
            }
            let longer = usize::from(line.way[1].abs() > line.way[0].abs());
            let whole = line.way[longer].abs();
            let share = i128::from(rest[longer].abs().min(whole));
            left = left.map(|c| narrow(i128::from(c) * share / i128::from(whole)));
        }
        plant
    }

    /// Tries the line of each of `walls` by itself, one axis after the other, for a walk that all of them together shut
    /// in. A wall is held as if it had no end, and a facet has one: a body gets by behind its edge, or out from under a
    /// roof that comes down, where the leg that leads away goes first. The first line is kept that takes the body on the
    /// way it walks, and leaves it on what bears it.
    fn one_by_one(&mut self, left: [i32; 2], walls: &Walls) {
        let start = self.at();
        for &wall in walls.held() {
            let Some(line) = Line::along(left, wall) else { continue };
            if self.over() {
                return;
            }
            let mut loose = false;
            for i in [line.first, 1 - line.first] {
                if !loose {
                    self.walk([Axis::X, Axis::Z][i], line.way[i], &mut loose);
                }
            }
            let moved = [0, 2].map(|axis| (self.body.low[axis] - start.body.low[axis]).abs());
            if !loose && !self.too_high(self.body.low) && self.got(start, left) > 0 && moved[0].max(moved[1]) >= CRAWL {
                self.turning.shut = false;
                return;
            }
            self.back(start);
        }
    }

    /// Walks a level way of both axes at once, in at most `parts`. What is left of it, and what stops it along each
    /// axis. One axis after the other would not do: the leg that leads away from a steep face is followed down it, and
    /// the other then runs into the same face. Off the ground there is nothing to follow, and it does.
    fn along(&mut self, line: &Line, parts: &mut usize, loose: &mut bool) -> ([i32; 2], [Option<Face>; 2]) {
        let mut stops = [None; 2];
        let mut left = line.way;
        while left != [0; 2] && *parts > 0 && !self.over() {
            if *loose {
                for i in [line.first, 1 - line.first] {
                    if !self.over() {
                        let found = self.go([Axis::X, Axis::Z][i], left[i]);
                        left[i] -= found.moved;
                        stops[i] = found.met;
                    }
                }
                break;
            }
            *parts -= 1;
            let (made, met) = self.part_along(line, left, loose);
            left = [left[0] - made[0], left[1] - made[1]];
            let Some((i, face)) = met else {
                if made == [0; 2] {
                    break;
                }
                continue;
            };
            if !self.stepped && !*loose && left[i] != 0 && !self.over() {
                let was = std::mem::replace(&mut self.why, Purpose::Step);
                let stepped = self.step_up([Axis::X, Axis::Z][i], left[i], Some(face));
                self.why = was;
                if let Some(along) = stepped {
                    left[i] -= along;
                    self.stepped = true;
                    continue;
                }
            }
            stops[i] = Some(face);
            break;
        }
        (left, stops)
    }

    /// Goes the longest part of `left` that a whole part and three shorter tries find. How far it got, and what stopped
    /// the first try of the last length refused.
    fn part_along(&mut self, line: &Line, left: [i32; 2], loose: &mut bool) -> ([i32; 2], Option<(usize, Face)>) {
        // As far as a part's rise takes a body on the steepest slope that bears.
        let short = i32::try_from((i64::from(PART) << 16) / self.cells.limit.tangent().max(1)).unwrap_or(i32::MAX);
        let long = left[0].abs() + left[1].abs();
        let mut part = if long > short { line.share(left, short, long) } else { left };
        let order = [line.first, 1 - line.first];
        let mut stop = None;
        for _ in 0..4 {
            if part == [0; 2] || self.over() {
                break;
            }
            let start = self.at();
            let Err((i, moved, face)) = self.both(part, order, loose) else { return (part, stop) };
            self.back(start);
            if self.cells.replay_exhausted() {
                return ([0; 2], None);
            }
            stop = Some((i, face));
            let of = if moved == part[i] { moved.abs() / 2 } else { moved.abs() };
            if of == 0 {
                break;
            }
            part = line.share(part, of, part[i].abs());
        }
        ([0; 2], stop)
    }

    /// Goes `by` along both axes with the feet drawn up into the box, as [`Self::climb`] does, and lets them down where
    /// it ends. Kept as a climb's part is: if the body fits at its full height all along, is borne where it ends and
    /// has risen no faster than the limit. A body that is not borne there has come off if it is no more than a hair
    /// higher, as a steep face lies over the slope beside it where they meet; one that `stays` may not come off over a
    /// face. Where it is not kept, the body is anywhere, and told is the axis that was stopped, how far that one got,
    /// and by what.
    /// Sweeps: `<= 73` (`2` along + `1` down + `2` headrooms + `68` `borne`).
    fn both(&mut self, by: [i32; 2], order: [usize; 2], loose: &mut bool) -> Result<(), (usize, i32, Face)> {
        let was = std::mem::replace(&mut self.why, Purpose::Climb);
        let made = self.raised_both(by, order, loose);
        self.why = was;
        made
    }

    fn raised_both(&mut self, by: [i32; 2], order: [usize; 2], loose: &mut bool) -> Result<(), (usize, i32, Face)> {
        let axes = order.map(|i| [Axis::X, Axis::Z][i]);
        let tangent = self.cells.limit.tangent().max(1);
        let from = self.body;
        let tall = from.high[1] - from.low[1];
        let run = by[0].abs() + by[1].abs();
        let lift = narrow((i128::from(run) * i128::from(tangent)) >> 16) + 2;
        let raise = lift.min(tall * 3 / 4);
        self.body.low[1] += raise;
        self.rests = false;
        for (i, axis) in order.into_iter().zip(axes) {
            let found = self.go(axis, by[i]);
            if let Some(face) = found.met {
                return Err((i, found.moved, face));
            }
        }
        // No lower than what the way along could have climbed: past that the body has come off.
        let down = self.go(Axis::Y, -(raise + lift));
        let here = if down.met.is_some() { self.body.low[1] } else { from.low[1] };
        let rose = here - from.low[1];
        let longer = usize::from(by[1].abs() > by[0].abs());
        let refused = |face: Option<Face>| Err((longer, by[longer], face.unwrap_or(Face::Unread)));
        // One unit of play, as both ends are rounded to the grid.
        if i64::from(rose - 1) << 16 > i64::from(run) * tangent {
            return refused(down.met);
        }
        if self.too_high([from.low[0] + by[0], here, from.low[2] + by[1]]) {
            return refused(down.met);
        }
        let rests = self.rests;
        if rose > 0 {
            let turned = from.moved(axes[0], by[order[0]]);
            for (body, i) in [(from, 0), (turned, 1)] {
                let up = self.headroom(body, axes[i], (0, by[order[i]]), rose);
                if up.moved < rose {
                    return refused(up.met);
                }
            }
        }
        self.body = from.moved(Axis::X, by[0]).moved(Axis::Z, by[1]).moved(Axis::Y, rose);
        self.rests = rests;
        match down.met {
            Some(on) if self.bears(on) || self.borne() => {
                let half = (from.high[0] - from.low[0]) / 2;
                self.watch.lifted([from.low[0] + half, from.low[1], from.low[2] + half], self.feet());
            }
            Some(on) if rose > CRAWL || self.turning.stays => return refused(Some(on)),
            _ => *loose = true,
        }
        Ok(())
    }
}

/// The way out of a face that stopped a move along `axis`.
fn normal(face: Face, axis: Axis, up: bool) -> Normal {
    if let Face::Facet(grows) = face
        && grows != [0; 3]
    {
        return grows.map(|c| -c);
    }
    if let Face::PlantSide(_, [nx, nz]) = face
        && (nx != 0 || nz != 0)
        && axis != Axis::Y
    {
        return [-nx, 0, -nz];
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

/// Where a step's cells come from.
pub(super) trait Gathering {
    /// Makes `cells` hold `bounds` of chunk `chunk`, and lets nothing past them be read, as [`gather`] does; says
    /// whether they do.
    fn gather(&mut self, cells: &mut Cells, ground: &impl Ground, chunk: [i32; 3], bounds: Aabb) -> bool;
}

/// Each step gathers for itself.
pub(super) struct EachStep;

impl Gathering for EachStep {
    #[inline]
    fn gather(&mut self, cells: &mut Cells, ground: &impl Ground, chunk: [i32; 3], bounds: Aabb) -> bool {
        gather(cells, ground, chunk, bounds)
    }
}

/// Gathers the cells of `bounds`, and lets nothing past them be read.
pub(super) fn gather(cells: &mut Cells, ground: &impl Ground, chunk: [i32; 3], bounds: Aabb) -> bool {
    let origin = ChunkPos::new(chunk[0], chunk[1], chunk[2]);
    let held = cells.gather(ground, origin, &bounds).is_ok();
    if held {
        cells.confine(bounds);
    }
    held
}

/// What a walking or falling tick gathers, and nothing of its sweeps, so that the two can be priced apart. Returns
/// whether it was gathered.
#[cfg(feature = "test-hooks")]
pub fn gather_step(
    cells: &mut Cells,
    reach: &Reach,
    state: &ActorState,
    input: MoveInput,
    ground: &impl Ground,
) -> bool {
    let aim = Aim::of(reach, state, input);
    gather(cells, ground, state.position.chunk, reach.bounds(&aim.body, aim.tick(state.grounded, 0)))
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
    cells.sweeps.set(0);
    let aim = Aim::of(reach, state, input);
    if !gather(cells, ground, state.position.chunk, reach.bounds(&aim.body, aim.tick(state.grounded, 0))) {
        return stays(state, input);
    }
    Walker::steps(cells, watch, aim.body, reach).tick(aim, state, input).0.state
}

/// Replays `inputs` from `state` under `REPLAY_SWEEPS` total sweeps, a look counted as one. Returns `None` and throws
/// the replay away whole when `inputs` ask for more than `REPLAY_SWEEPS` sweeps; `cells.sweeps()` holds the total
/// sweeps made across the replay.
#[must_use]
pub fn replay(
    cells: &mut Cells,
    reach: &Reach,
    state: &ActorState,
    inputs: impl IntoIterator<Item = MoveInput>,
    ground: &impl Ground,
    watch: &mut impl Watch,
) -> Option<ActorState> {
    struct Guard<'a>(&'a mut Cells);
    impl Drop for Guard<'_> {
        fn drop(&mut self) {
            self.0.replay_left.set(u32::MAX);
            self.0.replay_exhausted.set(false);
        }
    }
    cells.replay_left.set(REPLAY_SWEEPS);
    cells.replay_exhausted.set(false);
    let mut current = *state;
    let mut total = 0_u32;
    let exhausted = {
        let guard = Guard(cells);
        for input in inputs {
            let next = step(guard.0, reach, &current, input, ground, watch);
            total = total.saturating_add(guard.0.sweeps.get());
            if guard.0.replay_exhausted() {
                break;
            }
            current = next;
        }
        guard.0.replay_exhausted()
    };
    cells.sweeps.set(total);
    (!exhausted).then_some(current)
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
    cells.sweeps.set(0);
    if !may_jump(reach, state, input) {
        return false;
    }
    let aim = Aim::of(reach, state, MoveInput { jump: false, ..input });
    let bounds = reach.bounds(&aim.body, aim.tick(true, reach.apex));
    if aim.way == [0; 2] || !gather(cells, ground, state.position.chunk, bounds) {
        return false;
    }
    let mut walker = Walker::steps(cells, watch, aim.body, reach);
    let (_, blocked, _) = walker.advance(aim.way, aim.rise, aim.walks(state), &mut { aim.velocity });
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
    cells.sweeps.set(0);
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
    let mut walker = Walker::steps(cells, watch, aim.body, reach);
    let (afoot, blocked) = walker.tick(aim, state, input);
    if !walker.clears(aim.body, aim.way, reach.apex, blocked) {
        return afoot.state;
    }
    let jumps = MoveInput { jump: true, ..input };
    walker.tick(Aim::of(reach, state, jumps), state, jumps).0.state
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
pub(super) struct Aim {
    pub(super) body: Aabb,
    pub(super) velocity: [f32; 3],
    pub(super) way: [i32; 2],
    pub(super) rise: i32,
}

impl Aim {
    pub(super) fn of(reach: &Reach, state: &ActorState, input: MoveInput) -> Self {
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
pub(super) fn stays(state: &ActorState, input: MoveInput) -> ActorState {
    ActorState { velocity: [0.0; 3], yaw: input.yaw, pitch: input.pitch, ..*state }
}

/// Whether something bears an actor of `reach`'s kind at `position`, as the step would find it, so that one placed
/// there stands: the question a mob's promotion asks.
pub fn rests_on(cells: &mut Cells, reach: &Reach, position: &MorkPosition, ground: &impl Ground) -> bool {
    cells.sweeps.set(0);
    let habitus = &reach.habitus;
    let body = BodyBox::new(habitus.radius, habitus.height).at(feet_of(position));
    gather(cells, ground, position.chunk, Reach::looked(&body)) && Walker::new(cells, &mut (), body).borne()
}

/// Whether an actor of `reach`'s kind at `position` rests on solid bearing ground or a ladder run's top.
pub(super) fn rests_with_ladders(
    cells: &mut Cells,
    reach: &Reach,
    position: &MorkPosition,
    ground: &(impl Ground + Ladders),
) -> bool {
    cells.sweeps.set(0);
    let habitus = &reach.habitus;
    let body = BodyBox::new(habitus.radius, habitus.height).at(feet_of(position));
    gather(cells, ground, position.chunk, Reach::looked(&body))
        && Walker::with_tops(cells, &mut (), body, RunTops::new(position.chunk, ground)).borne()
}

/// Whether the box of an actor of `habitus` at `position` overlaps solid ground, a standing plant,
/// or ground or a plant column that is not held.
pub fn overlaps(cells: &mut Cells, habitus: &MorkHabitus, position: &MorkPosition, ground: &impl Ground) -> bool {
    let body_box = BodyBox::new(habitus.radius, habitus.height);
    let body = body_box.at(feet_of(position));
    !gather(cells, ground, position.chunk, body) || cells.overlaps_actor(&body, body_box.radius)
}

/// Steps one non-climbing tick (fly-through, flight, or walk with ladder tops). Does not reset `cells.sweeps`.
fn step_motion_actor(
    cells: &mut Cells,
    how: &mut impl Gathering,
    reach: &Reach,
    state: &ActorState,
    input: MoveInput,
    ground: &(impl Ground + Ladders),
) -> StepResult {
    if let Some(part) = reach.habitus.fly_through().filter(|_| state.mode == MorkMovementMode::FlyThrough) {
        return StepResult { state: flight::fly_through(reach, part, state, input), blocked_plant: None };
    }
    if let Some(part) = reach.habitus.flight().filter(|_| state.mode == MorkMovementMode::Fly) {
        return StepResult { state: flight::fly(cells, how, reach, part, state, input, ground), blocked_plant: None };
    }
    let aim = Aim::of(reach, state, input);
    if !how.gather(cells, ground, state.position.chunk, reach.bounds(&aim.body, aim.tick(state.grounded, 0))) {
        return StepResult { state: stays(state, input), blocked_plant: None };
    }
    let tops = RunTops::new(state.position.chunk, ground);
    Walker::steps_with_tops(cells, &mut (), aim.body, reach, tops).tick(aim, state, input).0
}

/// One tick of an actor of `reach`'s kind on faceted ground in whichever movement mode `state` and `input` ask for
/// (walking, climbing ladders, flying, or flying through blocks): `movement::step` for faceted ground.
#[must_use]
pub fn step_actor(
    cells: &mut Cells,
    reach: &Reach,
    state: &ActorState,
    input: MoveInput,
    ground: &(impl Ground + Ladders),
) -> StepResult {
    step_actor_gathering(cells, &mut EachStep, reach, state, input, ground)
}

/// [`step_actor`], with its cells got as `how` gets them.
fn step_actor_gathering(
    cells: &mut Cells,
    how: &mut impl Gathering,
    reach: &Reach,
    state: &ActorState,
    input: MoveInput,
    ground: &(impl Ground + Ladders),
) -> StepResult {
    debug_assert_eq!(cells.limit, reach.limit);
    cells.sweeps.set(0);
    let (state, input) = prone::stance(&reach.habitus, tick_hz_of(reach.dt), state, input);
    let entered = climb::enter(cells, how, reach, &state, input, ground);
    let mut current = entered.state;
    if current.mode == MorkMovementMode::Climb {
        match climb::hold(cells, how, reach, &entered, input, ground) {
            climb::Outcome::Climbing(next) => return StepResult { state: next, blocked_plant: None },
            climb::Outcome::Released(next) => current = next,
        }
    }
    step_motion_actor(cells, how, reach, &current, input, ground)
}

/// Budgets a whole replay across individual [`step_actor`] calls under [`REPLAY_SWEEPS`] total
/// sweeps while the caller handles build judgements and missing chunks between ticks. Dropping it
/// clears the replay cap on the underlying [`Cells`] and stores the accumulated sweep total in
/// [`Cells::sweeps`].
pub struct Replay<'a> {
    cells: &'a mut Cells,
    total: u32,
}

impl<'a> Replay<'a> {
    /// Starts a replay budgeted to [`REPLAY_SWEEPS`] sweeps total across all ticks stepped through
    /// this guard.
    #[must_use]
    pub fn new(cells: &'a mut Cells) -> Self {
        cells.replay_left.set(REPLAY_SWEEPS);
        cells.replay_exhausted.set(false);
        Self { cells, total: 0 }
    }

    /// The walk limit of the cells it steps through.
    #[must_use]
    pub const fn limit(&self) -> Limit {
        self.cells.limit()
    }

    /// [`Self::new`] with a budget of `sweeps` in place of [`REPLAY_SWEEPS`], for a caller that
    /// counts its own work: the step that asks for one more is thrown away.
    #[must_use]
    pub fn with_budget(cells: &'a mut Cells, sweeps: u32) -> Self {
        let replay = Self::new(cells);
        // The largest count is what marks cells with no replay under way.
        replay.cells.replay_left.set(sweeps.min(u32::MAX - 1));
        replay
    }

    /// Steps one tick through [`step_actor`] against the shared replay sweep budget. Returns
    /// `None` once the replay asks for a sweep past [`REPLAY_SWEEPS`].
    #[must_use]
    pub fn step_actor(
        &mut self,
        reach: &Reach,
        state: &ActorState,
        input: MoveInput,
        ground: &(impl Ground + Ladders),
    ) -> Option<ActorState> {
        self.step_gathering(&mut EachStep, reach, state, input, ground)
    }

    /// [`Self::step_actor`], with the step's cells got as `how` gets them.
    pub(super) fn step_gathering(
        &mut self,
        how: &mut impl Gathering,
        reach: &Reach,
        state: &ActorState,
        input: MoveInput,
        ground: &(impl Ground + Ladders),
    ) -> Option<ActorState> {
        if self.cells.replay_exhausted() {
            return None;
        }
        let next = step_actor_gathering(self.cells, how, reach, state, input, ground).state;
        self.total = self.total.saturating_add(self.cells.sweeps.get());
        (!self.cells.replay_exhausted()).then_some(next)
    }

    /// Whether the standing actor at `state` is borne by `ground`, charged against the shared
    /// replay sweep budget. Returns `None` once the replay asks for a sweep past [`REPLAY_SWEEPS`].
    #[must_use]
    pub fn bears(&mut self, reach: &Reach, state: &ActorState, ground: &(impl Ground + Ladders)) -> Option<bool> {
        if self.cells.replay_exhausted() {
            return None;
        }
        let borne = super::bears(self.cells, reach, state, ground);
        self.total = self.total.saturating_add(self.cells.sweeps.get());
        (!self.cells.replay_exhausted()).then_some(borne)
    }

    /// Whether the replay budget has been exhausted.
    #[must_use]
    pub fn exhausted(&self) -> bool {
        self.cells.replay_exhausted()
    }

    /// Total sweeps consumed across all ticks stepped through this guard so far.
    #[must_use]
    pub const fn sweeps(&self) -> u32 {
        self.total
    }
}

impl Drop for Replay<'_> {
    fn drop(&mut self) {
        self.cells.replay_left.set(u32::MAX);
        self.cells.replay_exhausted.set(false);
        self.cells.sweeps.set(self.total);
    }
}

/// Replays `inputs` from `state` through [`step_actor`] under `REPLAY_SWEEPS` total sweeps, a look counted as one.
/// Returns `None` and throws the replay away whole when `inputs` ask for more than `REPLAY_SWEEPS` sweeps;
/// `cells.sweeps()` holds the total sweeps made across the replay.
#[must_use]
pub fn replay_actor(
    cells: &mut Cells,
    reach: &Reach,
    state: &ActorState,
    inputs: impl IntoIterator<Item = MoveInput>,
    ground: &(impl Ground + Ladders),
) -> Option<ActorState> {
    let mut replay = Replay::new(cells);
    let mut current = *state;
    for input in inputs {
        current = replay.step_actor(reach, &current, input, ground)?;
    }
    Some(current)
}

/// [`step_actor`] for a walker that jumps where a jump gets it past what stops its walk, answering the jump out of the
/// step's own walk when walking grounded. Only the step that is kept reports a plant contact; jump probes and thrown-away
/// walks report none.
#[must_use]
pub fn step_jumping_actor(
    cells: &mut Cells,
    reach: &Reach,
    state: &ActorState,
    input: MoveInput,
    ground: &(impl Ground + Ladders),
) -> StepResult {
    debug_assert_eq!(cells.limit, reach.limit);
    cells.sweeps.set(0);
    let (state, input) = prone::stance(&reach.habitus, tick_hz_of(reach.dt), state, input);
    let entered = climb::enter(cells, &mut EachStep, reach, &state, input, ground);
    let mut current = entered.state;
    if current.mode == MorkMovementMode::Climb {
        match climb::hold(cells, &mut EachStep, reach, &entered, input, ground) {
            climb::Outcome::Climbing(next) => return StepResult { state: next, blocked_plant: None },
            climb::Outcome::Released(next) => current = next,
        }
    }
    if input.jump || !may_jump(reach, &current, input) {
        return step_motion_actor(cells, &mut EachStep, reach, &current, input, ground);
    }
    let aim = Aim::of(reach, &current, input);
    if aim.way == [0; 2] {
        return step_motion_actor(cells, &mut EachStep, reach, &current, input, ground);
    }
    if !gather(cells, ground, current.position.chunk, reach.bounds(&aim.body, aim.tick(true, reach.apex))) {
        return StepResult { state: stays(&current, input), blocked_plant: None };
    }
    let tops = RunTops::new(current.position.chunk, ground);
    let mut watch = ();
    let mut walker = Walker::steps_with_tops(cells, &mut watch, aim.body, reach, tops);
    let (afoot, blocked) = walker.tick(aim, &current, input);
    if !walker.clears(aim.body, aim.way, reach.apex, blocked) {
        return afoot;
    }
    let jumps = MoveInput { jump: true, ..input };
    walker.tick(Aim::of(reach, &current, jumps), &current, jumps).0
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

    /// A player's box standing at `feet`, in metres, with what a tick of its reads of `ground` gathered.
    fn standing(ground: &impl Ground, feet: [f32; 3]) -> (Cells, Aabb, Reach) {
        use super::super::walk_tests::{LIMIT, player, position};
        let habitus = player();
        let reach = Reach::of(&habitus, 30, LIMIT);
        let state = ActorState { position: position(feet), grounded: true, ..ActorState::default() };
        let aim = Aim::of(&reach, &state, MoveInput::neutral());
        let mut cells = Cells::new(LIMIT);
        let tick = Tick { way: [PART; 2], rise: aim.rise, grounded: true, apex: 0 };
        assert!(gather(&mut cells, ground, state.position.chunk, reach.bounds(&aim.body, tick)));
        (cells, aim.body, reach)
    }

    /// A player's box on a level floor, a centimetre from a block along x and two centimetres into its side along z: a
    /// step up, and a walk along z off it.
    fn beside_a_block() -> (Cells, Aabb, Reach) {
        use super::super::{Mark, step_tests::fill_marks, walk_tests::player, walk_tests::under};
        let mut ground = under(|_, _| 4.0);
        fill_marks(&mut ground, [4, 4, 2], [5, 5, 3], Some(Mark::Whole));
        let radius = player().radius;
        standing(&ground, [1.99 - radius, 2.0, 1.48 + radius])
    }

    #[test]
    fn a_line_tried_and_not_kept_leaves_nothing_of_it() {
        let (cells, body, reach) = beside_a_block();
        let mut watch = ();
        let mut walker = Walker::steps(&cells, &mut watch, body, &reach);
        let mut walls = Walls::default();
        walls.add([-1, 1]);
        walker.one_by_one([METRE / 50, METRE / 10], &walls);
        assert!(cells.sweeps() > 0 && walker.body == body && !walker.stepped, "it was tried and put back");
        assert_eq!(walker.turning.climbs_from, body.low, "the climb counts from the step that was not kept");
    }

    #[test]
    fn a_way_walked_anew_may_step_up_where_the_one_before_it_did() {
        let (cells, body, reach) = beside_a_block();
        let mut watch = ();
        let mut walker = Walker::steps(&cells, &mut watch, body, &reach);
        let stood = walker.at();
        walker.stepped = true;
        let mut steep = Walls::default();
        steep.add([0, -1]);
        walker.anew(stood, [PART, -PART], steep, &mut true, &mut [0.0; 3]);
        assert_eq!(walker.body.low[1], body.low[1] + VOXEL);
    }

    #[test]
    fn a_part_that_goes_back_keeps_what_was_climbed_within_the_limit() {
        // Five centimetres up over five, and then four back on the level.
        let ground = super::super::walk_tests::under(|_, _| 4.0);
        let (cells, body, reach) = standing(&ground, [1.0, 2.0, 1.0]);
        let mut watch = ();
        let mut walker = Walker::steps(&cells, &mut watch, body, &reach);
        let cm = METRE / 100;
        walker.turning.climbs_from = [body.low[0] - 5 * cm, body.low[1] - 5 * cm, body.low[2]];
        walker.turn([-4 * cm, 0], &mut Walls::default(), &mut false, &mut [0.0; 3]);
        assert!(!walker.too_high(walker.body.low), "it went {} back", body.low[0] - walker.body.low[0]);
    }

    /// What a way off the ground along [2, 1] holds after it and how many sweeps it made, begun with `made`. Nothing is
    /// gathered for it, so a sweep along either axis meets the end of what is read.
    fn turned_in_the_air(made: u32) -> (Walls, u32) {
        let body = Aabb { low: [METRE; 3], high: [2 * METRE; 3] };
        let cells = Cells::new(Limit::new(93_080).expect("50 degrees"));
        cells.sweeps.set(made);
        let (mut watch, mut walls) = ((), Walls::default());
        walls.add([2, 1]);
        Walker::new(&cells, &mut watch, body).turn([PART, 0], &mut walls, &mut true, &mut [0.0; 3]);
        (walls, cells.sweeps())
    }

    #[test]
    fn a_way_off_the_ground_holds_each_face_it_met() {
        assert_eq!(turned_in_the_air(0).0.held(), [[2, 1], [0, -1], [1, 0]]);
    }

    #[test]
    fn a_way_off_the_ground_asks_the_cap_before_each_sweep() {
        let cap = super::super::cells::CAP;
        assert_eq!(turned_in_the_air(cap - 1).1, cap);
    }

    /// `Replay` enforces `REPLAY_SWEEPS` across tick-by-tick `step_actor` calls and resets the
    /// replay cap on drop so subsequent `step_actor` calls proceed normally.
    #[test]
    fn replay_guard_budgets_tick_by_tick_steps_and_clears_on_drop() {
        use super::super::patches::Store;
        use super::super::tests::ground_of;
        use super::super::walk_tests::{LIMIT, kind, position};
        use crate::movement::Ladders;
        use crate::world::block::Facing;

        struct Bare<'a>(&'a Store);
        impl Ground for Bare<'_> {
            fn chunk(&self, at: ChunkPos) -> Option<&super::super::ChunkGround> {
                self.0.chunk(at)
            }
        }
        impl Ladders for Bare<'_> {
            fn ladder(&self, _: [i32; 3]) -> Option<Facing> {
                None
            }
        }

        let ground = ground_of([0, -1, -1], [1, 2, 1], |[x, y, z]| (x + (z - 4.0).abs() - y).max(y - (x + 8.0)));
        let base = kind("zombie_1");
        #[allow(clippy::cast_precision_loss)]
        let habitus = crate::content::MorkHabitus {
            radius: 0.25,
            height: 3.25 - 1573.0 / METRE as f32,
            terminal_speed: 30.0,
            ..base
        };
        let reach = Reach::of(&habitus, 30, LIMIT);
        let mut cells = Cells::new(LIMIT);
        let start = ActorState { position: position([1.0, 1.500_01, 2.0]), grounded: true, ..ActorState::default() };
        let input = MoveInput { forward: 127, yaw: 12_000, ..MoveInput::neutral() };
        let world = Bare(&ground);

        let total = {
            let mut replay = Replay::new(&mut cells);
            let mut cur = start;
            let mut exhausted_at = None;
            for tick in 0..30 {
                if let Some(next) = replay.step_actor(&reach, &cur, input, &world) {
                    cur = next;
                } else {
                    exhausted_at = Some(tick);
                    break;
                }
            }
            assert!(exhausted_at.is_some(), "expected Replay to exhaust REPLAY_SWEEPS within 30 ticks");
            assert!(replay.exhausted());
            assert_eq!(replay.sweeps(), REPLAY_SWEEPS);
            // Calling step_actor again while already exhausted keeps returning None.
            assert!(replay.step_actor(&reach, &cur, input, &world).is_none());
            replay.sweeps()
        };
        assert_eq!(cells.sweeps(), total, "Drop records accumulated replay sweeps on Cells");
        assert!(!cells.replay_exhausted(), "Drop resets replay_exhausted");
        let after = step_actor(&mut cells, &reach, &start, input, &world).state;
        assert!(cells.sweeps() > 0 && !cells.replay_exhausted(), "standalone step_actor works after Drop");
        assert_ne!(after.position, start.position);
    }
}
