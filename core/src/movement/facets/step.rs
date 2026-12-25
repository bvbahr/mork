//! One tick of a walking body on faceted ground: what bears it, the two legs of its walk in their parts, the ground
//! followed down, the step up onto a block or out of a hole, the slide down and along a face, a jump and a fall. Every
//! move is a sweep, so the body never overlaps the ground. Walking only: ladders and flight are not here.

use super::reach::{PART, PROBE, Reach, Tick, units};
use super::slide::{Faces, Normal};
use super::{Aabb, Axis, BodyBox, Cells, Face, Ground, METRE, REPLAY_SWEEPS, Sweep, VOXEL};
use crate::actors::position::MorkPosition;
use crate::content::MorkHabitus;
use crate::movement::{ActorState, MorkMovementMode, MoveInput, walking};
use crate::world::ChunkPos;
use crate::world::coords::EDGE;

/// The most parts a leg is walked in: past them it ends where it is.
pub(super) const PARTS: usize = 64;
/// The whole parts a climb takes in one way along.
const AT_ONCE: i32 = 4;
/// A climb that gets less than this of a longer way ends the leg for this tick; also the fine grain of a fall's piece
/// and the most the feet alone may rise over the head under a roof.
const CRAWL: i32 = METRE / 1024;
/// How many positions per tick the bearing cache holds.
const ASKED: usize = 16;
/// The most pieces the question of bearing makes, and the most pieces on end a tick's fall may make that get nowhere.
const TURNS: usize = 8;
/// The units a slide's rounding may leave between a body and the face it lies on.
const ROUNDING: i32 = 2;
/// A straight fall past this forgets the faces held before it, as they may no longer lie beside the body.
const FELL_CLEAR: i32 = 4;
/// Within this on every axis of where faces were last held anew, a stopped way means the body is wedged there.
const STILL_NEAR: i32 = 16;
/// The rounding of eight pieces added to what an exhausted question sank when judging the slope of the way it got.
const EXHAUSTED_SLACK: i32 = 16;
/// A piece that spends at least one of this many of itself grows the grain; any other got nowhere.
const GAIN_SHARE: i64 = 8;
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "a handful of voxels")]
const CHUNK: i32 = EDGE as i32 * VOXEL;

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

/// Shortens a steep bearing-question step so its drop is just past `rem_sink`: going further cannot bear the body
/// and only risks overshooting a bearing floor past the limit.
fn cap_ask_len(way: [i64; 3], left: i32, rem_sink: i32) -> i32 {
    let cap_drop = rem_sink.saturating_add(ROUNDING + 1);
    if cap_drop >= left || way[1] >= 0 {
        return left;
    }
    let square: i128 = way.iter().map(|&c| i128::from(c) * i128::from(c)).sum();
    let down = i128::from(-way[1]);
    let down_sq = down * down;
    let need = (i128::from(cap_drop) * square + down_sq - 1) / down_sq;
    narrow(need.min(i128::from(left)))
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
    aside: [i32; 2],
    ran_out: bool,
    faces: Faces,
}

/// Living state of one `fall` loop across its helpers.
#[derive(Default)]
struct FallLoop {
    faces: Faces,
    just_met: Faces,
    anew: [i32; 3],
    on: Option<Face>,
    left: i32,
    grain: i32,
    aside: [i32; 2],
    pieces: usize,
    nowhere: usize,
    ran_out: bool,
    extra_sink: i32,
    gentle_step: Option<i32>,
    bisect: bool,
    verified: Option<([i32; 3], Faces, Verified)>,
}

/// First-piece work already done by `look_seed` and handed to `fall` so it is not swept twice.
#[derive(Clone, Copy)]
struct LookSeed {
    sunk: i32,
    face: Face,
    filled: u32,
    drop_res: Option<(i32, Option<Face>)>,
}

/// Outcome of [`Walker::look_seed`].
enum Looked {
    Done(bool),
    Fall(LookSeed),
    Plain,
}

/// Which `fall` path is asking `piece` for one straight step.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PieceMode {
    /// A tick's fall (`!asks`), down a steep way.
    Tick,
    /// The bearing question (`asks`), down a steep way.
    Ask,
    /// The bearing question (`asks`), along a gentle joint way.
    Gentle,
}

impl FallLoop {
    fn account(&mut self, made: &PieceMade) {
        self.pieces += 1;
        self.left -= made.spent;
        if i64::from(made.spent) * GAIN_SHARE >= i64::from(made.len) {
            self.grain = if self.bisect { (self.grain / 2).max(CRAWL) } else { (self.grain * 4).min(PART) };
            self.nowhere = 0;
        } else {
            self.nowhere += 1;
        }
        if let Some(step) = made.halve {
            self.bisect = true;
            self.grain = (step / 2).max(CRAWL);
        } else if made.doubt {
            self.bisect = false;
            self.grain = CRAWL;
        }
    }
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
    /// When set, binary-search this drop down to `CRAWL` instead of slamming straight to `CRAWL`.
    halve: Option<i32>,
    /// What the sweep down at the end of the piece met.
    under: Option<Face>,
}

pub(super) struct Walker<'a, W> {
    cells: &'a Cells,
    watch: &'a mut W,
    body: Aabb,
    /// The box lies against a face under it that bears it by itself, so no sweep has to ask.
    rests: bool,
    /// Where the body was last let down to see whether it is borne, and the answers for this tick.
    asked: [([i32; 3], bool); ASKED],
    asked_n: usize,
    /// The face a sweep down last came to lie on, and where: what a look there would ask for again.
    on: Option<(Aabb, Face)>,
    /// The two faces a settled bearing question last rested between, to re-check in `look` without restarting.
    pair: Option<[Normal; 2]>,
    /// The sloping roof a bearing step last ducked under, to re-check in `look` without a full-height miss first.
    roof: Option<Normal>,
    /// What the sweeps being made are for, as the watch is told.
    why: Purpose,
    /// The kind's step height in grid units.
    step: i32,
    /// Whether content's `step_height` entitles this kind to the block-counting rule.
    counts: bool,
    /// Whether this tick has already kept a step up.
    stepped: bool,
}

impl<'a, W: Watch> Walker<'a, W> {
    pub(super) fn new(cells: &'a Cells, watch: &'a mut W, body: Aabb) -> Self {
        Self {
            cells,
            watch,
            body,
            rests: false,
            asked: [([0; 3], false); ASKED],
            asked_n: 0,
            on: None,
            pair: None,
            roof: None,
            why: Purpose::Walk,
            step: 0,
            counts: false,
            stepped: false,
        }
    }

    fn steps(cells: &'a Cells, watch: &'a mut W, body: Aabb, reach: &Reach) -> Self {
        Self { step: reach.step_height(), counts: reach.counts_blocks(), ..Self::new(cells, watch, body) }
    }

    #[cfg(test)]
    pub(super) fn falls(&mut self, far: i32) -> i32 {
        self.why = Purpose::Fall;
        self.fall(far, false, None).sank
    }

    #[cfg(test)]
    pub(super) fn is_borne(&mut self) -> bool {
        self.borne()
    }

    #[cfg(test)]
    pub(super) fn low(&self) -> [i32; 3] {
        self.body.low
    }

    #[cfg(test)]
    pub(super) fn probe_end(&mut self) -> Option<([i32; 2], i32)> {
        self.why = Purpose::Borne;
        let f = self.fall(PROBE, true, None);
        f.touched.then_some((f.aside, f.sank))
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
    ///
    /// Settling sweeps once the tick is over the cap: `<= 68` (`borne`) if `!loose` and still borne; `+ 277`
    /// (`fall(far, false)` `<= 8` + `borne` `<= 68` + `far >= PROBE` fallback: `borne` `<= 68` + `fall(PROBE, true)`
    /// `<= 65` + `borne` `<= 68`) if unborne at 30 Hz (`far = 27_962 >= PROBE`). A grounded tick on bearing ground
    /// that goes `loose` skips the leading `borne` (`<= 277` settling, `<= 383 + 70 + 277 = 730` total); an airborne
    /// fall that crosses the cap inside `fall` already sank, so the fallback cannot run (`<= 383 + 7 + 68 = 458`).
    /// Only a tick that began `grounded` over unborne ground can take both (`<= 383 + 71 + 345 = 799`).
    fn tick(&mut self, aim: Aim, state: &ActorState, input: MoveInput) -> (ActorState, [bool; 2]) {
        let (mut velocity, walks) = (aim.velocity, aim.walks(state));
        let (loose, blocked) = self.advance(aim.way, aim.rise, walks, &mut velocity);
        let grounded = velocity[1] <= 0.0 && {
            (walks && !loose && self.borne()) || {
                let far = aim.rise.min(0).saturating_neg();
                let start = self.at();
                self.why = Purpose::Fall;
                let mut fall = self.fall(far, false, None);
                let mut borne = self.borne();
                // A fall that reached the question's length, began on ground and got no lower tries the start again
                // and, if not borne there either, takes the question's own way so the tick ends borne or lower.
                if !borne && far >= PROBE && fall.touched && fall.sank == 0 {
                    self.back(start);
                    borne = self.borne();
                    if !borne {
                        self.why = Purpose::Fall;
                        fall = self.fall(PROBE, true, None);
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
        if grounded {
            velocity[1] = 0.0;
        }
        let position = position_of(state.position.chunk, self.feet());
        (ActorState { position, velocity, grounded, yaw: input.yaw, pitch: input.pitch, ..*state }, blocked)
    }

    /// Whether a body at `from` whose walk was stopped along `blocked` gets further along one of those axes from
    /// higher up. It asks as `jump_clears_step` does, from where each layer of voxels above the feet begins, lowest
    /// first, and then from the apex of the jump or the roof under it, as a facet may let a body by only there.
    /// Sweeps: `<= 3 * ((apex + VOXEL - 1) / VOXEL + 1)` (counted in the jump allowance, apart from `step`).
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
        if !self.cells.spend() {
            self.rests = true;
            return Sweep { moved: 0, met: Some(Face::Unread) };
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

    /// Whether this tick has reached its sweep cap.
    fn over(&self) -> bool {
        self.cells.sweeps.get() >= self.cells.cap
    }

    /// Whether a face under a body bears it, whatever else is about.
    fn bears(&self, face: Face) -> bool {
        match face {
            Face::Cube(_) | Face::Cut | Face::Unread => true,
            Face::Facet(grows) => self.cells.limit.holds(grows),
        }
    }

    /// Whether a way down `way` is no steeper than the limit.
    fn gentle(&self, way: [i64; 3]) -> bool {
        let [x, y, z] = way.map(i128::from);
        (y * y) << 16 <= i128::from(self.cells.limit.squared_tangent()) * (x * x + z * z)
    }

    /// Whether `way` leaves the body no steep way down (closed, level, or gentle).
    fn gentle_or_closed(&self, way: Option<[i64; 3]>) -> bool {
        way.is_none_or(|w| w[1] == 0 || self.gentle(w))
    }

    /// The most units a bearing question may sink and still count as borne.
    fn sink_limit(&self) -> i32 {
        let sq = i128::from(self.cells.limit.squared_tangent());
        narrow(i128::from(PROBE) * sq / (65536 + sq))
    }

    /// Near, as today: within `STILL_NEAR` on every axis of where faces were last held anew.
    fn near(&self, anew: [i32; 3]) -> bool {
        (0..3).all(|i| (self.body.low[i] - anew[i]).abs() <= STILL_NEAR)
    }

    /// Lets the body down by `far`, turning the fall in straight pieces along every face that does not bear it.
    /// `asks` is true when called for the question of bearing.
    fn fall(&mut self, far: i32, asks: bool, mut seed: Option<LookSeed>) -> Fall {
        let top = self.body.low[1];
        let (touched, first_moved, on) = match seed {
            Some(sd) => {
                self.body = self.body.moved(Axis::Y, -sd.sunk);
                self.rests &= sd.sunk == 0;
                (sd.sunk <= ROUNDING, -sd.sunk, Some(sd.face))
            }
            None => match self.on {
                Some((body, face)) if asks && body == self.body => (true, 0, Some(face)),
                _ => {
                    let first = self.go(Axis::Y, -far);
                    // A slide rounds what it goes down to whole units, which may leave a body a unit or two over its face.
                    (first.moved >= -ROUNDING && first.met.is_some(), first.moved, first.met)
                }
            },
        };
        let mut s = FallLoop { anew: self.body.low, on, left: far + first_moved, grain: PROBE, ..FallLoop::default() };
        while s.left > 0 && (!asks || self.little(top - self.body.low[1])) {
            if self.cells.replay_exhausted() {
                break;
            }
            if s.on.is_some_and(|face| self.bears(face)) {
                break;
            }
            if if asks { s.pieces == TURNS } else { s.nowhere == TURNS || (s.pieces > 0 && self.over()) } {
                s.ran_out = true;
                break;
            }
            let Some(face) = s.on else {
                let found = self.go(Axis::Y, -s.left);
                s.left += found.moved;
                if found.moved != 0 {
                    s.just_met = Faces::default();
                }
                if -found.moved > FELL_CLEAR {
                    (s.faces, s.anew, s.gentle_step) = (Faces::default(), self.body.low, None);
                }
                s.on = found.met;
                if s.on.is_none() {
                    break;
                }
                continue;
            };
            let on_n = normal(face, Axis::Y, false);
            s.faces.add(on_n);
            let mut way = s.faces.way();
            if self.gentle_or_closed(way) {
                if self.near(s.anew) {
                    break;
                }
                let sank_now = top - self.body.low[1];
                let verified = match s.verified.take() {
                    Some((at, v_faces, mut v)) if at == self.body.low && v_faces.held() == s.faces.held() => {
                        v.gap_len = v.gap_len.min(s.left);
                        v
                    }
                    _ => self.asked_again(&s.faces, &s.just_met, on_n, sank_now, s.left, asks),
                };
                if self.cells.replay_exhausted() {
                    break;
                }
                s.faces = verified.faces;
                if s.faces.held().len() == 1 {
                    s.anew = self.body.low;
                }
                if verified.dropped {
                    s.gentle_step = None;
                }
                way = s.faces.way();
                if self.gentle_or_closed(way) {
                    if self.at_rest(way, &verified, &mut s, asks) {
                        break;
                    }
                    if s.bisect {
                        (s.bisect, s.grain) = (false, PART);
                    }
                    if self.along_gentle(way.expect("downward gentle way"), on_n, &verified, &mut s, far, top) {
                        break;
                    }
                    continue;
                }
            }
            let Some(way) = way else { break };
            if self.down_steep(way, &mut s, far, top, asks, seed.take()) {
                break;
            }
        }
        // Exhausted work is no footing by itself: a piece with no sweep down may leave a free unit under the body.
        if asks
            && s.ran_out
            && self.body.low[1] == top
            && s.on.is_none()
            && let Some(face) = self.go(Axis::Y, -1).met
        {
            s.faces.add(normal(face, Axis::Y, false));
        }
        // `borne` reads how far a body sank, and would take a rise for support.
        debug_assert!(self.body.low[1] <= top, "a fall gained {} units", self.body.low[1] - top);
        Fall {
            touched,
            sank: top - self.body.low[1] + s.extra_sink,
            aside: s.aside,
            ran_out: s.ran_out,
            faces: s.faces,
        }
    }

    /// Farther than `STILL_NEAR`: sweeps once for every held face besides `on_n`, dropping any that is missing, met
    /// with another normal, or whose gap-closing sink along `on_n` exceeds the remaining budget. Faces just met from
    /// this exact box are kept at zero gap without re-sweeping through obstructing walls.
    fn asked_again(
        &mut self,
        faces: &Faces,
        just_met: &Faces,
        on_n: Normal,
        sank: i32,
        left: i32,
        asks: bool,
    ) -> Verified {
        let mut kept = Faces::default();
        kept.add(on_n);
        let (mut gap_sink, mut gap_len, mut max_gap, mut dropped) = (0, 0, 0, false);
        let budget = if asks { (self.sink_limit() - sank).max(0) } else { CRAWL };
        let [ox, oy, oz] = on_n.map(i64::from);
        let along = if oy > 0 { [oy * ox, -(ox * ox + oz * oz), oy * oz] } else { [0, -1, 0] };
        for &other_n in faces.held().iter().filter(|&&n| n != on_n) {
            if just_met.held().contains(&other_n) {
                kept.add(other_n);
                continue;
            }
            let (p_axis, p_dir) = probe_into(other_n, on_n);
            let comp = i128::from(other_n[p_axis as usize].abs());
            let (slide_way, rate) = gap_slide(faces.held(), on_n, other_n, along);
            let down = i128::from(-slide_way[1]);
            let g_max = if rate > 0 && budget > 0 {
                narrow((i128::from(budget) * rate / (comp * down)).min(i128::from(PART - 1)))
            } else {
                0
            };
            let at = self.at();
            let probe = self.go(p_axis, p_dir * (g_max + 1));
            self.back(at);
            if self.cells.replay_exhausted() {
                return Verified { faces: kept, gap_sink, gap_len, max_gap, dropped: true };
            }
            let g = probe.moved.abs();
            let sink = match (probe.met.filter(|&f| normal(f, p_axis, p_dir > 0) == other_n), g) {
                (Some(_), 0) => 0,
                (Some(_), g) if rate > 0 => narrow((comp * i128::from(g) * down + rate - 1) / rate),
                _ => i32::MAX,
            };
            if sink > budget {
                dropped = true;
                continue;
            }
            kept.add(other_n);
            max_gap = max_gap.max(g);
            if sink > gap_sink {
                let sq: i128 = slide_way.iter().map(|&c| i128::from(c) * i128::from(c)).sum();
                gap_sink = sink;
                gap_len = narrow((i128::from(sink) * sq / (down * down)).min(i128::from(left)));
            }
        }
        Verified { faces: kept, gap_sink, gap_len, max_gap, dropped }
    }

    /// All held faces are still there and no downward gentle way remains (or `!asks`, or closing the gap used `left`).
    fn at_rest(&self, way: Option<[i64; 3]>, verified: &Verified, s: &mut FallLoop, asks: bool) -> bool {
        if way.is_none_or(|w| w[1] == 0) || !asks || s.left <= verified.gap_len {
            if asks {
                s.extra_sink = verified.gap_sink;
            }
            return true;
        }
        false
    }

    /// All held faces are still there and leave a gentle way: walks along it for what is left of the fall and asks the
    /// faces once more at the end, halving the step if one ended on the way. Returns true when the fall ends.
    fn along_gentle(
        &mut self,
        way: [i64; 3],
        on_n: Normal,
        verified: &Verified,
        s: &mut FallLoop,
        far: i32,
        top: i32,
    ) -> bool {
        let want = s.left - verified.gap_len;
        let step_len = s.gentle_step.map_or(want, |g| want.min(g));
        let (before, before_aside, had) = (self.at(), s.aside, s.faces);
        let Some(made) = self.piece(&mut s.faces, way, far, step_len, s.grain, &mut s.aside, top, PieceMode::Gentle, None)
        else {
            s.ran_out = true;
            return true;
        };
        if s.faces.held() != had.held() || made.doubt || self.body == before.body {
            s.account(&made);
            if self.body != before.body {
                s.on = made.under;
                s.just_met = Faces::default();
            } else {
                for &n in s.faces.held() {
                    if !had.held().contains(&n) {
                        s.just_met.add(n);
                    }
                }
            }
            s.gentle_step = None;
            if self.body == before.body && s.faces.held() == had.held() && !made.doubt {
                s.extra_sink = verified.gap_sink;
                return true;
            }
            return false;
        }
        if self.cells.replay_exhausted() || !self.little(top - self.body.low[1]) {
            return true;
        }
        let under = made.under;
        if under.is_some_and(|f| self.bears(f)) {
            return true;
        }
        let end_on = under.map(|f| normal(f, Axis::Y, false));
        if end_on.is_some_and(|en| !s.faces.held().contains(&en)) {
            s.account(&made);
            s.just_met = Faces::default();
            (s.on, s.gentle_step) = (under, None);
            return false;
        }
        let can_halve = step_len.min(made.len) > CRAWL && s.pieces + 1 < TURNS;
        if under.is_none() {
            // A tetrahedron ridge of `on_n` can drop steeper than `on_n`'s infinite plane along `way` while staying
            // within the sink budget and `s.left`; test dropping straight onto `on_n` before assuming it ended.
            let rem_budget = (self.sink_limit() - (top - self.body.low[1])).max(0);
            if rem_budget > 0 {
                let ridge_at = self.at();
                let drop_try = self.go(Axis::Y, -rem_budget);
                if self.cells.replay_exhausted() {
                    return true;
                }
                if let Some(land_n) = drop_try
                    .met
                    .map(|f| normal(f, Axis::Y, false))
                    .filter(|n| s.faces.held().contains(n))
                {
                    let dx = i128::from(self.body.low[0] - before.body.low[0]);
                    let dz = i128::from(self.body.low[2] - before.body.low[2]);
                    let sunk_tot = before.body.low[1] - self.body.low[1];
                    if sunk_tot > 0 && self.little(top - self.body.low[1]) {
                        let dp2 = dx * dx + i128::from(sunk_tot) * i128::from(sunk_tot) + dz * dz;
                        let spent_ridge = narrow((dp2 + i128::from(sunk_tot) - 1) / i128::from(sunk_tot));
                        if spent_ridge <= s.left {
                            let end_left = s.left - spent_ridge;
                            let mut active = Faces::default();
                            for &n in s.faces.held() {
                                if dot(n, way) == 0 || n == land_n {
                                    active.add(n);
                                }
                            }
                            let end_v = self.asked_again(
                                &active,
                                &Faces::default(),
                                land_n,
                                top - self.body.low[1],
                                end_left,
                                true,
                            );
                            if self.cells.replay_exhausted() {
                                return true;
                            }
                            let moved_h = (self.body.low[0] - before.body.low[0])
                                .abs()
                                .max((self.body.low[2] - before.body.low[2]).abs());
                            let gap_grew = end_v.max_gap > verified.max_gap + (moved_h / 2).max(128);
                            if !end_v.dropped && !gap_grew {
                                let ridge_made = PieceMade {
                                    spent: spent_ridge,
                                    len: made.len,
                                    doubt: false,
                                    halve: None,
                                    under: drop_try.met,
                                };
                                s.account(&ridge_made);
                                s.just_met = Faces::default();
                                if s.left <= end_v.gap_len {
                                    s.extra_sink = end_v.gap_sink;
                                    return true;
                                }
                                s.faces = end_v.faces;
                                s.verified = Some((self.body.low, s.faces, end_v));
                                s.on = drop_try.met;
                                return false;
                            }
                        }
                    }
                }
                self.back(ridge_at);
            }
            if can_halve {
                s.pieces += 1;
                let half = made.len / 2;
                let next = if half < 2 * CRAWL { CRAWL } else { half };
                self.back(before);
                (s.aside, s.gentle_step) = (before_aside, Some(next));
                s.verified = Some((before.body.low, s.faces, verified.clone()));
                return false;
            }
        }
        let end_left = (s.left - made.spent).max(0);
        // Only check faces that constrain `way` (`dot == 0`) or lie under the landing box; faces `way` left behind go.
        let mut active = Faces::default();
        for &n in s.faces.held() {
            if dot(n, way) == 0 || end_on == Some(n) {
                active.add(n);
            }
        }
        let end_v =
            self.asked_again(&active, &Faces::default(), end_on.unwrap_or(on_n), top - self.body.low[1], end_left, true);
        if self.cells.replay_exhausted() {
            return true;
        }
        let moved_h =
            (self.body.low[0] - before.body.low[0]).abs().max((self.body.low[2] - before.body.low[2]).abs());
        let gap_grew = end_v.max_gap > verified.max_gap + (moved_h / 2).max(128);
        if !end_v.dropped && !gap_grew && under.is_some() {
            s.account(&made);
            s.just_met = Faces::default();
            if step_len == want && made.len == step_len {
                s.extra_sink = end_v.gap_sink;
                return true;
            }
            s.faces = end_v.faces;
            s.verified = Some((self.body.low, s.faces, end_v));
            (s.on, s.gentle_step) = (under, s.gentle_step.map(|g| (g / 2).max(CRAWL)));
            return false;
        }
        s.pieces += 1;
        if s.pieces >= TURNS {
            self.back(before);
            s.aside = before_aside;
            s.ran_out = true;
            return true;
        }
        if step_len.min(made.len) > CRAWL {
            let half = made.len / 2;
            let next = if half < 2 * CRAWL { CRAWL } else { half };
            self.back(before);
            (s.aside, s.gentle_step) = (before_aside, Some(next));
            s.verified = Some((before.body.low, s.faces, verified.clone()));
            return false;
        }
        s.just_met = Faces::default();
        if let Some(en) = end_on {
            let next_faces = if end_v.dropped {
                end_v.faces
            } else {
                let mut only_on = Faces::default();
                only_on.add(en);
                only_on
            };
            (s.left, s.faces, s.on, s.gentle_step) = (end_left, next_faces, under, None);
            if s.faces.held().len() <= 1 {
                s.anew = self.body.low;
            }
        } else {
            let mut kept = Faces::default();
            for &n in end_v.faces.held() {
                if n != on_n {
                    kept.add(n);
                }
            }
            (s.left, s.faces, s.on, s.gentle_step) = (end_left, kept, None, None);
            if s.faces.held().len() <= 1 {
                s.anew = self.body.low;
            }
        }
        false
    }

    /// Else down the steep way: one straight piece, updating the loop state; returns true when wedged or out of room.
    fn down_steep(
        &mut self,
        way: [i64; 3],
        s: &mut FallLoop,
        far: i32,
        top: i32,
        asks: bool,
        seed: Option<LookSeed>,
    ) -> bool {
        let (was, had) = (self.body, s.faces);
        let mode = if asks { PieceMode::Ask } else { PieceMode::Tick };
        let step_len = if asks && s.pieces == 0 && s.faces.held().len() == 1 {
            cap_ask_len(way, s.left, (self.sink_limit() - (top - self.body.low[1])).max(0))
        } else {
            s.left
        };
        let Some(made) = self.piece(&mut s.faces, way, far, step_len, s.grain, &mut s.aside, top, mode, seed) else {
            s.ran_out = true;
            return true;
        };
        s.account(&made);
        if self.body == was && s.faces.held() == had.held() && !made.doubt {
            return true;
        }
        if self.body != was {
            s.on = made.under;
            s.just_met = Faces::default();
        } else {
            for &n in s.faces.held() {
                if !had.held().contains(&n) {
                    s.just_met.add(n);
                }
            }
        }
        false
    }

    /// Takes the whole body down `way` in one piece whose staircase stays within `grain` of the line, and adds to
    /// `faces` what stops it. None where even the least piece has no room.
    #[allow(clippy::too_many_arguments, reason = "fall loop state passed directly to one straight piece")]
    fn piece(
        &mut self,
        faces: &mut Faces,
        way: [i64; 3],
        far: i32,
        left: i32,
        grain: i32,
        aside: &mut [i32; 2],
        top: i32,
        mode: PieceMode,
        seed: Option<LookSeed>,
    ) -> Option<PieceMade> {
        let (asks, gentle) = (mode != PieceMode::Tick, mode == PieceMode::Gentle);
        let (begun, held_before) = (self.at(), *faces);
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
        let whole = self.go(Axis::Y, if fine { (raise - CRAWL).max(0) } else { raise }).moved;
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
        // All pieces of one fall stay within half the fall (or the probe) plus rounding on each axis, for the reach.
        let most = (far / 2).max(PROBE) + ROUNDING;
        let held = |i: usize, by: i32| by.clamp(-most - aside[i], most - aside[i]);
        let clear_x = seed.is_some_and(|sd| raise == 0 && (sd.filled & 0b001) == 0);
        let clear_z = seed.is_some_and(|sd| raise == 0 && (sd.filled & 0b010) == 0);
        let mut duck = 0;
        let (mut moved, stopped, doubt, pre_found) = if let Some(LookSeed { drop_res: Some((down, met)), .. }) = seed {
            debug_assert_eq!(raise, 0);
            debug_assert_eq!([held(0, piece.across[0]), held(1, piece.across[1])], piece.across);
            self.body = start.body.moved(Axis::X, piece.across[0]).moved(Axis::Z, piece.across[1]).moved(Axis::Y, -down);
            self.rests = met.is_some_and(|f| self.bears(f));
            (piece.across, None, false, Some(Sweep { moved: -down, met }))
        } else {
            let (m, st, d) = 'horiz: loop {
                let (mut moved, mut stopped, mut doubt) = ([0; 2], None, false);
                for (i, axis) in [Axis::X, Axis::Z].into_iter().enumerate() {
                    let by = held(i, piece.across[i]);
                    if (i == 0 && clear_x) || (i == 1 && clear_z && moved[0] == piece.across[0] && by == piece.across[1])
                    {
                        self.body = self.body.moved(axis, by);
                        self.rests &= by == 0;
                        moved[i] = by;
                        continue;
                    }
                    let found = self.go(axis, by);
                    moved[i] = found.moved;
                    let Some(face) = found.met else { continue };
                    let against = normal(face, axis, by > 0);
                    // Under a sloping roof that `way` leaves behind, lower the head for the sideways sweeps and check full
                    // height at landing instead of creeping at the roof's clearance.
                    if raise == 0
                        && duck == 0
                        && against[1] < 0
                        && dot(against, way) >= 0
                        && !faces.held().contains(&against)
                    {
                        let need = duck_for(against, [held(0, piece.across[0]), held(1, piece.across[1])]);
                        if need > 0 && need <= piece.drop.saturating_add(CRAWL) && need <= quarter {
                            duck = need;
                            if asks {
                                self.roof = Some(against);
                            }
                            self.back(start);
                            self.body.high[1] = begun.body.high[1] - duck;
                            continue 'horiz;
                        }
                    }
                    // Both axes keep the same share of the piece, or the free axis would take the body off its line.
                    let (mut gone, mut of) = (i128::from(found.moved.abs()), i128::from(piece.across[i].abs().max(1)));
                    // A face looking up comes nearer as the body sinks, so the way down meets its plane sooner.
                    if against[1] > 0 {
                        let [x, y, z] = against.map(i128::from);
                        let level = x * i128::from(moved[0]) + z * i128::from(moved[1]);
                        let down = x * i128::from(piece.across[0]) - y * i128::from(piece.drop)
                            + z * i128::from(piece.across[1]);
                        if level < 0 && down < level {
                            (gone, of) = (-level, -down);
                        } else if level >= 0 && down < 0 && gone > 0 {
                            // Moving along X away from a touching face can leave `level >= 0`; verify `against` at `start`.
                            let hit_at = self.at();
                            self.back(start);
                            self.body.high[1] = begun.body.high[1] - duck;
                            let near = self.go(axis, by.signum() * (ROUNDING + 1));
                            self.back(hit_at);
                            if near.met.is_some_and(|f| normal(f, axis, by > 0) == against) {
                                let d0 = i128::from(against[axis as usize].abs()) * i128::from(near.moved.abs());
                                if d0 < -down {
                                    (gone, of) = (d0, -down);
                                }
                            }
                        }
                    }
                    let part = |whole: i32| narrow(i128::from(whole) * gone / of);
                    let share_drop = part(piece.drop);
                    if !fine && duck == 0 && raise.max(piece.drop) > CRAWL {
                        let mut probe = self.body;
                        probe.high[1] = begun.body.high[1] - share_drop;
                        if probe.high[1] > probe.low[1] {
                            self.body = probe;
                            doubt = self.go(axis, by.signum()).moved != 0;
                        }
                    }
                    if !doubt {
                        faces.add(against);
                    }
                    self.back(start);
                    self.body.high[1] = begun.body.high[1] - duck;
                    let cut = |i: usize| held(i, part(piece.across[i]));
                    let mx = if clear_x {
                        let by = cut(0);
                        self.body = self.body.moved(Axis::X, by);
                        self.rests &= by == 0;
                        by
                    } else {
                        self.go(Axis::X, cut(0)).moved
                    };
                    moved = [mx, self.go(Axis::Z, cut(1)).moved];
                    stopped = Some((share_drop, gone, of));
                    break;
                }
                break (moved, stopped, doubt);
            };
            (m, st, d, None)
        };
        if raise > 0 {
            self.watch.raised(stopped.is_some());
        }
        let due = stopped.map_or(piece.drop, |(sd, _, _)| sd);
        let y_extra = if gentle {
            ROUNDING + 1
        } else if asks && stopped.is_some() {
            ROUNDING
        } else {
            0
        };
        let mut found = pre_found.unwrap_or_else(|| self.go(Axis::Y, -(due + raise + y_extra)));
        // An early landing on a new slanted upward face means the diagonal met its plane sooner (or vaulted onto a
        // higher step): pull back to that intersection, or drop to fine grain if the diagonal does not approach it.
        // Skip pullback onto a bearing face when the body is already within the sink limit.
        let dy = self.body.low[1] - begun.body.low[1];
        if asks
            && due > 0
            && moved != [0, 0]
            && -dy < due - ROUNDING
            && let Some(hit) = found
                .met
                .filter(|&f| !self.bears(f) || !self.little(top - self.body.low[1]))
                .map(|f| normal(f, Axis::Y, false))
            && hit[1] > 0
            && (hit[0] != 0 || hit[2] != 0)
            && !faces.held().contains(&hit)
        {
            let h0 = -dot(hit, [i64::from(moved[0]), i64::from(dy), i64::from(moved[1])]);
            let rate = -dot(hit, [i64::from(moved[0]), -i64::from(due), i64::from(moved[1])]);
            if rate > 0 && h0 < rate {
                if h0 <= 0 {
                    if !fine && raise.max(piece.drop) > CRAWL {
                        self.back(begun);
                        return Some(PieceMade {
                            spent: 0,
                            len: piece.len,
                            doubt: true,
                            halve: Some(raise.max(due)),
                            under: None,
                        });
                    }
                    faces.add(hit);
                } else {
                    faces.add(hit);
                    let sc = |v: i32| narrow(i128::from(v) * h0 / rate);
                    self.back(start);
                    self.body.high[1] = begun.body.high[1] - duck;
                    let mx = sc(moved[0]);
                    self.body = self.body.moved(Axis::X, mx);
                    self.rests &= mx == 0;
                    moved = [mx, self.go(Axis::Z, sc(moved[1])).moved];
                    found = self.go(Axis::Y, -((sc(due) + ROUNDING).min(due) + raise));
                    if self.cells.replay_exhausted() {
                        self.back(begun);
                        return None;
                    }
                }
            } else if rate <= 0 && !fine && raise.max(piece.drop) > CRAWL {
                self.back(begun);
                return Some(PieceMade {
                    spent: 0,
                    len: piece.len,
                    doubt: true,
                    halve: Some(raise.max(due)),
                    under: None,
                });
            }
        }
        // A fall gains no height: footing is read from how far a body sank.
        if self.body.low[1] > begun.body.low[1] {
            self.back(begun);
            if let Some(face) = found.met {
                faces.add(normal(face, Axis::Y, false));
            }
            return Some(PieceMade { spent: 0, len: piece.len, doubt, halve: None, under: None });
        }
        let sunk = (-found.moved - raise).clamp(0, piece.drop);
        if duck > 0 && sunk < duck && moved != [0, 0] {
            let (gap, saved) = (duck - sunk, self.at());
            let top_box = Aabb { high: [self.body.high[0], begun.body.high[1] - duck, self.body.high[2]], ..self.body };
            let up = self.headroom(top_box, Axis::X, (0, 0), gap);
            self.back(saved);
            if up.moved < gap || self.cells.replay_exhausted() {
                self.back(begun);
                if let Some(face) = if fine { up.met } else { found.met } {
                    faces.add(normal(face, Axis::Y, fine));
                }
                return Some(PieceMade { spent: 0, len: piece.len, doubt: !fine, halve: None, under: None });
            }
        }
        // Back at full height, within the volume the way down just cleared.
        self.body.high[1] = self.body.low[1] + tall;
        if let Some(face) = found.met {
            self.on = Some((self.body, face));
        }
        for i in 0..2 {
            aside[i] += moved[i];
        }
        let spent = if piece.drop == 0 {
            if gentle { stopped.map_or(piece.len, |(_, g, o)| narrow(i128::from(piece.len) * g / o)) } else { 0 }
        } else if sunk == 0 {
            0
        } else {
            let share = narrow(i128::from(piece.len) * i128::from(sunk) / i128::from(piece.drop));
            if found.met.is_some_and(|f| held_before.held().contains(&normal(f, Axis::Y, false))) {
                let dp2: i128 = [moved[0], sunk, moved[1]].map(|v| i128::from(v) * i128::from(v)).into_iter().sum();
                share.max(narrow(((dp2 + i128::from(sunk) - 1) / i128::from(sunk)).min(i128::from(piece.len))))
            } else {
                share
            }
        };
        Some(PieceMade { spent, len: piece.len, doubt, halve: None, under: found.met })
    }

    /// Whether something bears the body where it is: what is right under it, or, where that alone is too steep, that it
    /// cannot slide down from rest. The one answer for standing, jumping and promotion, and it asks no speed and no
    /// tick. Sweeps: `<= 68` (`3` look + `65` `slides_little`), or `<= 67` when `self.on` matches `self.body`.
    fn borne(&mut self) -> bool {
        if self.rests || self.cells.replay_exhausted() {
            return true;
        }
        if let Some(&(_, borne)) = self.asked[..self.asked_n.min(ASKED)].iter().find(|&&(low, _)| low == self.body.low)
        {
            return borne;
        }
        let at = self.at();
        let was = std::mem::replace(&mut self.why, Purpose::Borne);
        let looked = self.look_seed();
        self.back(at);
        let borne = match looked {
            Looked::Done(b) => b,
            Looked::Fall(seed) => self.slides_little(Some(seed)),
            Looked::Plain => self.slides_little(None),
        };
        self.why = was;
        self.back(at);
        // The look is the turned fall's answer and not one near it, which every run with assertions holds it to.
        // Skip once a replay has run out of sweeps, and do not spend a replay's budget on the diagnostic check.
        #[cfg(debug_assertions)]
        if !self.cells.replay_exhausted() {
            let (counted, left) = (self.cells.sweeps.get(), self.cells.replay_left.replace(u32::MAX));
            let fall = Walker::new(self.cells, &mut (), at.body).slides_little(None);
            self.cells.replay_left.set(left);
            self.cells.sweeps.set(counted);
            assert_eq!(borne, fall, "the look and the turned fall differ at {:?}", at.body);
        }
        if !self.cells.replay_exhausted() {
            self.asked[self.asked_n % ASKED] = (self.body.low, borne);
            self.asked_n += 1;
        }
        borne
    }

    /// Whether a fall from here, turned along what it meets, leaves the body at rest or sinks no more than a slope at
    /// the limit does.
    fn slides_little(&mut self, seed: Option<LookSeed>) -> bool {
        let fall = self.fall(PROBE, true, seed);
        let ans = fall.touched
            && (fall.sank == 0
                || (!fall.ran_out && self.little(fall.sank))
                || (fall.ran_out
                    && self.little(fall.sank)
                    && fall.aside != [0; 2]
                    && self.gentle([fall.aside[0], fall.sank + EXHAUSTED_SLACK, fall.aside[1]].map(i64::from))));
        if ans
            && !fall.ran_out
            && fall.aside == [0, 0]
            && let [a, b] = fall.faces.held()
            && a[1] >= 0
            && b[1] >= 0
            && self.gentle_or_closed(fall.faces.way())
        {
            self.pair = Some([*a, *b]);
        }
        ans
    }

    /// A body sinks by the squared sine of the slope it slides down, of the way it falls.
    fn little(&self, sank: i32) -> bool {
        let squared = self.cells.limit.squared_tangent();
        i64::from(sank) * (65536 + squared) <= i64::from(PROBE) * squared
    }

    #[cfg(test)]
    pub(super) fn look(&mut self) -> Option<bool> {
        match self.look_seed() {
            Looked::Done(b) => Some(b),
            Looked::Fall(_) | Looked::Plain => None,
        }
    }

    /// What [`Walker::slides_little`] would answer, where its first turn settles it, in that turn's own whole numbers
    /// and with less asked of the ground. Where it takes more turns, returns [`Looked::Fall`] with the first piece's
    /// already-checked volumes so [`Walker::fall`] does not sweep them again. Leaves the body wherever it came to.
    /// Sweeps: `<= 3` (`1` down + `1` filled + `1` down), `<= 2` on `self.on` hit.
    fn look_seed(&mut self) -> Looked {
        let (sunk, face) = match self.on {
            Some((body, face)) if body == self.body => (0, face),
            // A sweep tells of what it meets short of its length.
            _ => {
                let found = self.go(Axis::Y, -ROUNDING - 1);
                let Some(face) = found.met else { return Looked::Done(false) };
                (-found.moved, face)
            }
        };
        // Where the fall ends here, what it has sunk says whether it is borne.
        if !self.little(sunk) {
            return Looked::Done(false);
        }
        if self.bears(face) {
            return Looked::Done(true);
        }
        let out = normal(face, Axis::Y, false);
        if out[1] <= 0 {
            return Looked::Plain;
        }
        let mut faces = Faces::default();
        faces.add(out);
        let Some(way) = faces.way().filter(|&way| way[1] != 0) else {
            return Looked::Done(true);
        };
        let step_len = cap_ask_len(way, PROBE - sunk, (self.sink_limit() - sunk).max(0));
        let (drop, across) = slid(way, step_len);
        if drop == 0 {
            return Looked::Plain;
        }
        let can_seed = drop <= (self.body.high[1] - self.body.low[1]) / 4;
        // Where this tick already ducked under a sloping roof, check if the first horizontal sweep still hits it so
        // `filled` can test the ducked staircase directly instead of missing at full height.
        let (mut duck, mut base_body) = (0, self.body);
        if can_seed
            && let Some(r) = self.roof
            && r[1] < 0
            && dot(r, way) >= 0
        {
            let need = duck_for(r, across);
            let (ax, i) = if across[0] != 0 { (Axis::X, 0) } else { (Axis::Z, 1) };
            if need > 0
                && need <= drop.saturating_add(CRAWL)
                && need <= (self.body.high[1] - self.body.low[1]) / 4
                && across[i] != 0
                && i64::from(r[2 * i]) * i64::from(across[i]) < 0
            {
                let at_sunk = self.at();
                let hit = self.go(ax, across[i]);
                self.back(at_sunk);
                if hit.met.is_some_and(|f| normal(f, ax, across[i] > 0) == r) {
                    duck = need;
                    base_body.high[1] -= duck;
                } else {
                    self.roof = None;
                }
            }
        }
        // What the turn's two ways along and its way down go into. Over a single face it needs no lift.
        let [x, z] = across;
        let first = base_body.moved(Axis::X, x);
        let end = first.moved(Axis::Z, z);
        let into = [ahead(base_body, Axis::X, x), ahead(first, Axis::Z, z), ahead(end, Axis::Y, -drop)];
        if !self.cells.spend() {
            return Looked::Done(true);
        }
        let filled = self.cells.filled(&into);
        self.watch.looked();
        self.watch.swept(self.why, &base_body, Axis::Y, -drop, Sweep { moved: -drop, met: None });
        if filled & 0b011 != 0 {
            if duck == 0
                && let Some([a, b]) = self.pair
                && let Some(other) = (out == a).then_some(b).or_else(|| (out == b).then_some(a))
                && let Some((axis, i)) = [(Axis::X, 0), (Axis::Z, 1)]
                    .into_iter()
                    .find(|&(_, i)| across[i] != 0 && i64::from(other[2 * i]) * i64::from(across[i]) < 0)
                && (filled & (1 << i)) != 0
            {
                let dir = across[i].signum();
                let hit = self.go(axis, dir);
                if hit.moved == 0 && hit.met.is_some_and(|f| normal(f, axis, dir > 0) == other) {
                    faces.add(other);
                    let way = faces.way();
                    let rest = way.filter(|&w| w[1] != 0).map_or(0, |w| slid(w, PROBE - sunk).0);
                    if self.gentle_or_closed(way) && self.little(sunk + rest) {
                        return Looked::Done(true);
                    }
                } else {
                    self.pair = None;
                }
            }
            return if can_seed && duck == 0 {
                Looked::Fall(LookSeed { sunk, face, filled, drop_res: None })
            } else {
                Looked::Plain
            };
        }
        self.body = end;
        self.rests = false;
        let (down, met) = if filled == 0 {
            (drop, None)
        } else {
            let found = self.go(Axis::Y, -drop);
            (-found.moved, found.met)
        };
        if duck > 0 && down < duck && across != [0, 0] {
            return Looked::Plain;
        }
        // An early landing on a different slanted upward face lets `piece` pull back or refine grain, so defer
        // (unless it already bears the body within the sink limit, where `piece` keeps the landing).
        if down < drop - ROUNDING
            && met.is_some_and(|f| {
                let n = normal(f, Axis::Y, false);
                (!self.bears(f) || !self.little(sunk + down)) && n != out && n[1] > 0 && (n[0] != 0 || n[2] != 0)
            })
        {
            return if can_seed && duck == 0 {
                Looked::Fall(LookSeed { sunk, face, filled, drop_res: Some((down, met)) })
            } else {
                Looked::Plain
            };
        }
        // Further turns only sink it further.
        if !self.little(sunk + down) {
            return Looked::Done(false);
        }
        match met {
            Some(face) if !self.bears(face) => {
                if can_seed && duck == 0 {
                    Looked::Fall(LookSeed { sunk, face, filled, drop_res: Some((down, met)) })
                } else {
                    Looked::Plain
                }
            }
            _ => Looked::Done(true),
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
                    self.on = Some((self.body, on));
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
        let a = axis as usize;
        // The head's own layer: what is under it the way along has passed.
        let mut head = body;
        head.low[1] = head.high[1] - 1;
        head.low[a] += over.0.min(over.1);
        head.high[a] += over.0.max(over.1);
        self.body = head;
        self.go(Axis::Y, need)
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
        // Natural ground has no step: where no nearby cell is marked, make neither sweeps nor level reads.
        if !self.cells.marked(&near) {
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
        let down = self.go(Axis::Y, -feet_up);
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
        let by_count = self.counts && there - here == 1 && (-1..=1).contains(&here) && rise < 2 * VOXEL;
        let by_height = if by_count {
            false
        } else {
            let flat = |face: Face| matches!(face, Face::Cube(_) | Face::Cut);
            rise <= step
                && !(here <= 0 && there == 2)
                && (flat(on)
                    || wall.is_some_and(flat)
                    || match stood {
                        Some((body, face)) if body == from => flat(face),
                        _ => {
                            self.back(start);
                            let met = self.go(Axis::Y, -1).met;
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
        (self.body, self.rests) = (over, self.bears(on));
        self.on = Some((over, on));
        if !self.borne() || self.cells.replay_exhausted() {
            return no(self, Refused::Steep);
        }
        self.watch.stepped(&from, &over, here, there);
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

    /// The two legs of a walk, and where a facet that stands across both stops them, what is left of them along its
    /// level line. `velocity` loses what was stopped, but not what was turned: each axis gains speed by itself, so a
    /// speed cut to the line would never gain the walk's share of it. Says whether the body came off what bears it,
    /// and along which axes the first walk was stopped.
    fn legs(&mut self, mut way: [i32; 2], mut walks: bool, velocity: &mut [f32; 3]) -> (bool, [bool; 2]) {
        let walking = walks;
        let mut loose = false;
        let mut blocked = [false; 2];
        let mut order = [0, 1];
        for round in 0..2 {
            let mut left = [0; 2];
            let mut wall = None;
            for i in order {
                if walking && self.over() {
                    break;
                }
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
                        None if self.over() => {}
                        _ => velocity[2 * i] = 0.0,
                    }
                }
            }
            let Some(grows) = wall else { break };
            let (x, z) = (i64::from(grows[0]), i64::from(grows[2]));
            if round == 1 || self.over() {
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

/// What verifying the held faces besides `on_n` found.
#[derive(Clone)]
struct Verified {
    faces: Faces,
    gap_sink: i32,
    gap_len: i32,
    max_gap: i32,
    dropped: bool,
}

fn dot(n: Normal, v: [i64; 3]) -> i128 {
    (0..3).map(|i| i128::from(n[i]) * i128::from(v[i])).sum()
}

/// Direction along which the body closes a gap to `other_n` while staying on `on_n` (or on its crease with a third
/// held face if `on_n`'s steepest line does not approach `other_n`), and its closing rate `-dot(other_n, way)`.
fn gap_slide(held: &[Normal], on_n: Normal, other_n: Normal, along: [i64; 3]) -> ([i64; 3], i128) {
    let rate = -dot(other_n, along);
    if rate > 0 {
        return (along, rate);
    }
    for &third in held.iter().filter(|&&n| n != on_n && n != other_n) {
        let mut pair = Faces::default();
        pair.add(on_n);
        pair.add(third);
        if let Some(w) = pair.way().filter(|&w| w[1] < 0 && dot(other_n, w) < 0) {
            return (w, -dot(other_n, w));
        }
    }
    (along, rate)
}

/// Head drop needed to pass horizontally by `to` under a sloping roof `n` (`n[1] < 0`).
fn duck_for(n: Normal, to: [i32; 2]) -> i32 {
    let into: i64 = [(n[0], to[0]), (n[2], to[1])].map(|(a, b)| (-i64::from(a) * i64::from(b)).max(0)).iter().sum();
    i32::try_from((into + i64::from(-n[1]) - 1) / i64::from(-n[1])).unwrap_or(i32::MAX)
}

/// The axis and direction into `n` that moves away from (or along) `on_n`, preferring the largest component of `n`.
fn probe_into(n: Normal, on_n: Normal) -> (Axis, i32) {
    let key = |ax: usize| (n[ax] != 0, i64::from(on_n[ax]) * i64::from(-n[ax].signum()) >= 0, n[ax].abs());
    let ax = [1, 2, 0].into_iter().max_by_key(|&a| key(a)).expect("non-empty");
    ([Axis::X, Axis::Y, Axis::Z][ax], -n[ax].signum())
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
    cells.sweeps.set(0);
    let aim = Aim::of(reach, state, input);
    if !gather(cells, ground, state.position.chunk, reach.bounds(&aim.body, aim.tick(state.grounded, 0))) {
        return stays(state, input);
    }
    Walker::steps(cells, watch, aim.body, reach).tick(aim, state, input).0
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
        return afoot;
    }
    let jumps = MoveInput { jump: true, ..input };
    walker.back(At { body: aim.body, rests: false });
    walker.asked_n = 0;
    walker.on = None;
    walker.pair = None;
    walker.roof = None;
    walker.stepped = false;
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
    cells.sweeps.set(0);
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
