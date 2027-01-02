//! The players as the client draws them, its own among them: the server's last word on each, and
//! the actor in the table that shows it. The server sends of actors every tick (not of every actor
//! every tick); between its words an actor carries on at the velocity it was last told until the
//! next turn of the floor is due, and
//! through the frame that begins before then, as that word comes no sooner than a frame does; there it stops.
//! What a word corrects is closed on the way, over that time for an actor told in turn, so that a step of the
//! server is never seen as a jump. Its last build is anchored alike: each word says how many ticks ago it took
//! effect, and the table plays it on from there by frame time until the next word. A mob's swing is anchored to
//! the tick it began, which the age gives, and started once: the words that tell it again would only make it jump.
//!
//! The way an actor walks on is asked of the ground the client holds, a part at a time as the carry comes to it
//! (`Carry`): a wall stops it, a step is walked up and past an edge it falls. Ground is built right before a
//! walker, so what was walked ahead of its body is looked at again when a block is put down. One told in the air
//! on foot is drawn where the server's ticks take its word through that ground (`Fall`), across as much as down, or a
//! word told just above the ground would draw it under it until the next, and one flying at a wall through that. One
//! whose first word this is is put there at once, as far on as the word is old. The body itself is where the easing
//! has it: on its way to the fall it may lead through a corner or a wall between the two, which keeps a walker on its
//! way down from going into it (`come_down`).
//!
//! The player's own actor is told alike, but for two things. Its build plays from its first
//! judgement (`start_own_action`), so the server's word on it is not heard, which would play it
//! again; once the server's `Builds` outcome shows the build did not take effect, the strike is cut
//! short, as the others, who never see it, would have it (`cut_own_action`). Seen from its eyes, it
//! stands each frame where the server last said, as the camera over it does, neither eased nor
//! carried on, but for a step up: the sim lifts a walker up a step at once (D-4DJW22T654YXHX4K),
//! which would jolt the view, so the own actor and the eye with it are drawn lagging below it and
//! rise to it over the content's time (`StepLag`). The others' easing smooths their steps already.
//!
//! Another is not eased where easing would show a move nobody made: one that was put somewhere (`teleported`), and
//! one whose words lie two floor intervals or more apart and is drawn far from where the new word puts it, which
//! would slide it across what it did unheard (`MorkRemoteEasing::snap_m`). Only that word is judged: a move it does
//! not yet show is eased, as after a late word followed at once by the punctual one.
//!
//! A climber's body faces its ladder whichever way it looks. The wire tells that an actor climbs and not which way
//! its ladder faces, so the others' is read from the world held around them (`movement::ladder_seen`), and where it
//! cannot be read their bodies face the look; the player's own is the one the core shows it holding, from its replay
//! of its own steps, so that it turns on a predicted grab before the server's word on it.
//!
//! The others are told by the told set (`told::Told`), not by the frame of a tick: a tick's parts, and the floor's
//! turns between its words, come in any order and a tick apart, so what a frame names is no measure of who is gone.
//! The remote table follows the set (`Remotes::follow`): an actor it holds a word of is drawn, by that word's tick;
//! one the set has let go, departed or expired, is not. Only the player's own actor is the frame's.
//!
//! The entries lie in the session's block (D-VJ4AJBXXRDPTBKNA), one for each slot the server's announcement says its
//! table holds and indexed by it, so that no tick allocates and the footprint counts them.

use mork_core::actors::arena::{Arena, Full};
use mork_core::actors::compose::Action;
use mork_core::actors::motion::Motion;
use mork_core::actors::position::MorkPosition;
use mork_core::actors::rigs::Rigs;
use mork_core::actors::table::{MorkActorHandle, MorkActorLight, Table};
use mork_core::build::BuildKind;
use mork_core::content::{HuntTable, MS_PER_SECOND, MorkHabitus, MorkHabitusTable, MorkRemoteEasing};
use mork_core::movement::facets;
use mork_core::movement::{self, ActorState, Collider, Ladders, MoveInput, Solids, heading_radians, ladder_seen};
use mork_core::predict::{Crowd, ReplicaTerrain, Terrain};
use mork_core::protocol::{ActorWire, ActorsHeader, Deed, LastDeed};
use mork_core::told::floor_interval;
use mork_core::world::ChunkPos;
use mork_core::world::block::Facing;
use mork_core::world::coords::VOXEL_METRES;
use mork_core::world::light::ActorLight;

use crate::crowd::SLOWEST_WALK_MPS;
use crate::told::ToldActor;

mod footing;
#[cfg(test)]
mod tests;

use footing::{Foot, Footing, Rate, Room};

/// World terrain read by [`Remotes`] for climbing ladders, falling remote actors, and grounded
/// faceted walker placement.
pub trait RemoteTerrain: Solids + Ladders + facets::Ground {
    /// The steepest ground that is walked up where this world uses faceted ground, `None` where it has none
    /// (`Terrain::walk_limit`).
    fn walk_limit(&self) -> Option<facets::Limit> {
        None
    }

    /// Drawn faceted ground read exclusively by the height grounded walkers are drawn at; their carry,
    /// airborne falls and ladders read [`facets::Ground::chunk`] directly (`ReplicaTerrain`).
    fn drawn_chunk(&self, at: ChunkPos) -> Option<&facets::ChunkGround> {
        facets::Ground::chunk(self, at)
    }
}

/// Exposes only [`RemoteTerrain::drawn_chunk`] as [`facets::Ground`] so the height grounded walkers are
/// drawn at reads drawn ground while carries, falls and ladders stay on `ReplicaTerrain`.
struct DrawnOnly<'a, S: ?Sized>(&'a S);

impl<S: RemoteTerrain + ?Sized> facets::Ground for DrawnOnly<'_, S> {
    fn chunk(&self, at: ChunkPos) -> Option<&facets::ChunkGround> {
        self.0.drawn_chunk(at)
    }
}

impl<C: Crowd> RemoteTerrain for ReplicaTerrain<'_, C> {
    fn walk_limit(&self) -> Option<facets::Limit> {
        Terrain::walk_limit(self)
    }
}

/// How the drawn actors follow the server's words, from the client's content.
#[derive(Clone, Copy)]
pub struct Easing {
    /// How quickly actors told often (and walkers in the air) close on where the server has them, in a second's
    /// fraction.
    blend_per_second: f32,
    /// What share of its gap another actor told in turn still has left when its next word is due.
    turn_left: f32,
    /// How long the own actor seen from its eyes takes to rise up a step.
    step_seconds: f32,
    /// How far from its next word a silent actor may be drawn and still be eased there.
    snap_metres: f32,
}

impl Easing {
    pub fn new(easing: MorkRemoteEasing) -> Self {
        let MorkRemoteEasing { blend_per_s, turn_left_percent, step_ms, snap_m } = easing;
        // Small whole numbers of content, exact in an f32.
        #[allow(clippy::cast_precision_loss)]
        Self {
            blend_per_second: blend_per_s as f32,
            turn_left: turn_left_percent as f32 / 100.0,
            step_seconds: step_ms as f32 / MS_PER_SECOND as f32,
            snap_metres: snap_m as f32,
        }
    }
}

/// How far below where the server has it the player's own actor is drawn, seen from its eyes, while it rises up a
/// step the sim lifted it up at once, and the seconds the rise has left. The lag shrinks as the square of the time
/// left, quick at first and settling at the end, so it falls steadily and is gone when the time is; a step taken
/// before the last is risen adds its own lag and starts the time again.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct StepLag {
    metres: f32,
    seconds_left: f32,
}

impl StepLag {
    /// The lag `dt` seconds on.
    fn advance(&mut self, dt: f32) {
        if dt >= self.seconds_left {
            *self = Self::default();
            return;
        }
        let kept = (self.seconds_left - dt) / self.seconds_left;
        self.metres *= kept * kept;
        self.seconds_left -= dt;
    }
}

/// How much farther than its kind's fastest speed carries it an actor may be told to have moved and still be judged
/// to have moved there rather than teleported, in metres: room for the wire's rounding of the positions told, a
/// fraction of a millimetre (`protocol::OFFSET_STEPS_PER_METRE`), not a distance of the game's.
const MOVE_ROUNDING_METRES: f32 = 1e-3;

/// How far over its carry a body may be and count as on its way: less than is seen.
const ON_ITS_WAY_METRES: f32 = 0.02;

/// The part of a tick a carry may be short of one and have passed it all the same: what the frames' times are out by in
/// adding up, and the carry's end in `f32`.
const TICK_ROUNDING: f32 = 1e-4;

/// Whether an actor told as `state` is in the air on foot, whose height alone the ground has a say in.
fn airborne(state: &ActorState) -> bool {
    state.mode.on_foot() && !state.grounded
}

/// Where the word of one told in the air on foot has it: stepped on through the ground in whole ticks of the server, as
/// the core steps the actor that was told, and drawn between the last tick and the next by the time passed, so that
/// where it comes down does not hang on how the frames cut its time.
#[derive(Clone, Copy)]
struct Fall {
    /// The actor as the last whole tick since the word left it. The tick after is worked out from it at each frame, so
    /// that a block put down or broken takes hold at once.
    state: ActorState,
    /// The ticks from the word to `state`.
    ticks: u32,
    /// Seconds of the word that `at` has been carried.
    seconds: f32,
    /// Where those seconds have it.
    at: MorkPosition,
    /// Whether the way across is the fall's. Not for one told buried in the ground (`buried`), as one in a chunk that
    /// is not held is: the ground has no say in its way across, as in a walker's told in it (`Carry::through`).
    across: bool,
}

impl Fall {
    /// Not yet carried from where the actor was told, as `told`.
    const fn from(told: &ActorState) -> Self {
        Self { state: *told, ticks: 0, seconds: 0.0, at: told.position, across: false }
    }

    /// Where the actor is drawn to, for one the straight carry of its word has at `straight`.
    fn goal(&self, straight: MorkPosition) -> MorkPosition {
        if self.across { self.at } else { at_height(straight, self.at, 0.0) }
    }

    /// Carries it on by `dt` seconds, for no longer than `limit` seconds from the word, where `step` takes an actor on
    /// by a tick of `tick` seconds. Returns where the ground as it is now has it at the time before them: `at` as it
    /// was, unless the ground has changed within the tick. A carry that has run out is over, whatever the ground does.
    fn carry(
        &mut self,
        dt: f32,
        [limit, tick]: [f32; 2],
        mut step: impl FnMut(&ActorState) -> ActorState,
    ) -> MorkPosition {
        let was = self.seconds;
        self.seconds = (was + dt).min(limit);
        let slack = tick * TICK_ROUNDING;
        #[allow(clippy::cast_precision_loss)] // the ticks of a floor interval, a few dozen
        let start_of = |ticks: u32| ticks as f32 * tick;
        if start_of(self.ticks) >= limit - slack {
            self.at = self.state.position;
            return self.at;
        }
        // Where the word has it `into` seconds past the tick of `from`, on the way to the tick after, `to`.
        let between = |from: &ActorState, to: &ActorState, into: f32| {
            let part = (into / tick).max(0.0);
            let from = from.position;
            from.moved(from.to(&to.position).map(|metres| metres * part)).unwrap_or(from)
        };
        let mut next = step(&self.state);
        let before = between(&self.state, &next, was - start_of(self.ticks));
        while self.seconds - start_of(self.ticks) >= tick - slack {
            (self.state, self.ticks) = (next, self.ticks + 1);
            if start_of(self.ticks) >= limit - slack {
                break;
            }
            next = step(&self.state);
        }
        self.at = between(&self.state, &next, self.seconds - start_of(self.ticks));
        before
    }
}

/// `habitus` for a body the core's step carries on with no input known: it keeps the speed it has across, so that nothing
/// speeds it up or brakes it. The rest is the server's: `jump_speed` also caps the rise a body has already
/// (`facets::Reach`).
fn kept(habitus: &MorkHabitus) -> MorkHabitus {
    MorkHabitus { ground_acceleration: 0.0, air_acceleration: 0.0, ..*habitus }
}

/// What a session on faceted ground asks it with.
struct OnFacets {
    /// The scratch of the sweeps, which holds the world's walk limit.
    cells: facets::Cells,
    /// How the bodies of each kind are carried on, by the kind's number.
    reaches: Vec<Reaches>,
}

/// The steps a kind's bodies are carried on by (`kept`): those of a walk, at the rate of its parts, and a fall's ticks.
struct Reaches {
    walk: facets::Reach,
    fall: facets::Reach,
}

impl OnFacets {
    fn new(walk: facets::Limit, habitus: &MorkHabitusTable, rate: Rate, tick_hz: u32) -> Self {
        let reaches = (0..=u8::MAX).map_while(|kind| habitus.of(kind)).map(|habitus| {
            let of = |hz: u32| facets::Reach::of(&kept(habitus), hz, walk);
            Reaches { walk: of(rate.hz()), fall: of(tick_hz) }
        });
        Self { reaches: reaches.collect(), cells: facets::Cells::new(walk) }
    }
}

/// Carries `fall` on by `dt` seconds through the world `terrain` holds, by the core's own step of an actor of `kind` and
/// its `habitus`, for no longer than `limit` seconds from the word. The wire does not tell what the actor's input is:
/// it is taken to keep the speed it has (`kept`) and to ask no jump. What stops it, stops it until the next word, as
/// it does the server's actor before its input takes it on again. Returns what `Fall::carry` does.
fn carry_fallen<S: RemoteTerrain>(
    on: Option<&mut OnFacets>,
    fall: &mut Fall,
    (kind, habitus): (u8, &MorkHabitus),
    terrain: &S,
    dt: f32,
    [limit, tick]: [f32; 2],
) -> MorkPosition {
    let input = |state: &ActorState| MoveInput { yaw: state.yaw, pitch: state.pitch, ..MoveInput::neutral() };
    if let Some(on) = on {
        let (cells, reach) = (&mut on.cells, &on.reaches[usize::from(kind)].fall);
        fall.carry(dt, [limit, tick], |state| facets::step_actor(cells, reach, state, input(state), terrain).state)
    } else {
        let kept = kept(habitus);
        fall.carry(dt, [limit, tick], |state| movement::step(&kept, tick, state, input(state), terrain))
    }
}

/// Carries the fall of `remote`, one in the air, on by the frame's `dt` seconds, and returns what `Fall::carry` does.
/// One told buried whose ground has come in since falls anew first, from the word, as far as it had come.
fn carry_on<S: RemoteTerrain>(
    mut on: Option<&mut OnFacets>,
    remote: &mut Remote,
    (terrain, habitus): (&S, &MorkHabitus),
    dt: f32,
    times: [f32; 2],
) -> MorkPosition {
    let of = (remote.kind, habitus);
    let cells = on.as_deref_mut().map(|on| &mut on.cells);
    if !remote.fall.across && !buried(cells, habitus, terrain, remote.told.position) {
        let seconds = remote.fall.seconds;
        remote.fall = Fall { across: true, ..Fall::from(&remote.told) };
        carry_fallen(on.as_deref_mut(), &mut remote.fall, of, terrain, seconds, times);
    }
    carry_fallen(on, &mut remote.fall, of, terrain, dt, times)
}

/// Whether the middle of the box of an actor of `habitus` at `position` is in the ground `terrain` holds, which a chunk
/// that is not held is. One that only reaches into it, as far as the wire rounds or a straight line cuts, is not.
fn buried<S: RemoteTerrain>(
    cells: Option<&mut facets::Cells>,
    habitus: &MorkHabitus,
    terrain: &S,
    position: MorkPosition,
) -> bool {
    let Some(middle) = position.moved([0.0, habitus.height / 2.0, 0.0]) else { return false };
    let Some(cells) = cells else { return terrain.solid(middle.voxel()) };
    let at = facets::feet_of(&middle);
    let point = facets::Aabb { low: at, high: at.map(|unit| unit + 1) };
    let origin = ChunkPos::new(middle.chunk[0], middle.chunk[1], middle.chunk[2]);
    cells.gather(terrain, origin, &point).is_err() || cells.overlaps(&point)
}

/// The tangent of the steepest walkable slope, for how the drawn boxes follow the ground. Rooted here: the tangent the limit
/// holds is rounded down for the sweeps, and the search below a box needs one that is not too small.
fn walk_tangent(limit: facets::Limit) -> f64 {
    #[allow(clippy::cast_precision_loss, reason = "at most 2^31, exact in f64")]
    let squared = limit.squared_tangent() as f64;
    (squared / 65_536.0).sqrt()
}
/// Vertical slack added to the rise of a way at the walk limit when anchoring slope probes to `told.position.y`.
const TOLD_ANCHOR_SLACK_M: f32 = 0.15;
/// Maximum vertical offset from `told.position.y` that a continuous-slope probe may chase.
const MAX_TOLD_ANCHOR_M: f32 = 2.0;
/// Vertical slack added to the rise of a frame's step at the walk limit when checking frame-to-frame slope continuity.
const STEP_CONTINUITY_SLACK_M: f32 = 0.15;
/// The least rate (m/s) at which rendered box height tracks or relaxes (`7.0 cm/frame` at 60 fps).
const MIN_GROUND_SPEED: f32 = 4.2;
/// The walking speed (m/s) whose climb at the walk limit the rendered box height keeps up with, so that continuous
/// slopes track with zero lag.
const TRACKED_WALK_MPS: f32 = 3.5;
/// Decay rate (1/s) pulling `ground_correction` back toward zero when no walkable slope supports
/// the actor (doorstep, cliff rim, low roof, cold chunk).
const GROUND_CORR_DECAY_PER_S: f32 = 4.0;
/// Exponential time constant (seconds) for easing the centre-of-body slope lowering in and out
/// on landing, takeoff, and slope transitions.
const SLOPE_DROP_TAU: f32 = 0.10;
/// Maximum rate (m/s) at which `slope_drop` changes (`2.0 cm/frame` at 60 fps), so that no figure jumps over a ridge
/// or the edge of a hole in a roof; combined with `max_ground_speed` (`7.0 cm/frame` at 50 degrees), every grounded
/// 60 Hz frame there moves at most `9.0 cm < 12 cm`.
const MAX_DROP_SPEED: f32 = 1.2;
/// Slack (in movement units, ~3.1 cm) allowed above the single-plane drop estimate for slight
/// tetrahedron curvature on a continuous slope, still far below any voxel ledge or pit.
const CONTINUOUS_DROP_SLACK_U: i32 = facets::METRE / 32;

/// Maximum rate (m/s) at which rendered box height tracks or relaxes where `limit` is walked up.
fn max_ground_speed(limit: facets::Limit) -> f32 {
    #[allow(clippy::cast_possible_truncation, reason = "a tangent below 2^8, rounded as any f32")]
    let tan = walk_tangent(limit) as f32;
    MIN_GROUND_SPEED.max(TRACKED_WALK_MPS * tan)
}

/// Maximum centre-of-body lowering under a walkable faceted slope: `√2 × radius × tan` of the walk limit.
fn max_centre_drop_units(radius: i32, limit: facets::Limit) -> i32 {
    let tan_walk = walk_tangent(limit);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "bounded non-negative drop <= 1 m")]
    let cap = (f64::from(radius) * std::f64::consts::SQRT_2 * tan_walk).floor() as i32;
    cap.max(0)
}

/// Drop from the uphill corner of a square footprint of half-width `radius` to its centre on a
/// single plane with depth gradient `[gx, gy, gz]` (`gy < 0`).
fn plane_drop_units([gx, gy, gz]: [i32; 3], radius: i32) -> i32 {
    if gy >= 0 {
        return 0;
    }
    let num = (i64::from(gx).abs() + i64::from(gz).abs()) * i64::from(radius);
    let den = i64::from(gy).abs();
    i32::try_from((num + den - 1) / den).unwrap_or(i32::MAX)
}

/// Eases `current` toward `target` over `dt` with exponential time constant `SLOPE_DROP_TAU`,
/// capped at `MAX_DROP_SPEED * dt`.
fn ease_slope_drop(current: f32, target: f32, dt: f32) -> f32 {
    if dt <= 0.0 {
        return current;
    }
    let alpha = 1.0 - (-dt / SLOPE_DROP_TAU).exp();
    let step = ((target - current) * alpha).clamp(-MAX_DROP_SPEED * dt, MAX_DROP_SPEED * dt);
    (current + step).max(0.0)
}

/// Continuous walkable natural slope support under a grounded walker: the box's uphill support
/// position (same X/Z as the walker) and how far to lower the rendered row so its middle rests on
/// the natural slanted facet below (`0.0` on flat ground, roofs, ledges, or pit rims).
struct FacetSupport {
    support: MorkPosition,
    target_drop: f32,
}

/// What a walker's drawn height goes by between two looks at the ground under it, a tick apart: its carry follows the
/// ground, so what it is off it changes little until the next.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Under {
    /// Not looked at since it was last off its feet.
    Unasked,
    /// Nothing that its height may follow (`probe_faceted_walker`).
    Other,
    /// A slope, this far over the body, less than nothing under it, and this far under its box in its middle.
    Slope { lift: f32, drop: f32 },
}

impl Under {
    /// What was `found` under a body at `body`.
    fn of(body: MorkPosition, found: Option<FacetSupport>) -> Self {
        found.map_or(Self::Other, |found| Self::Slope { lift: body.to(&found.support)[1], drop: found.target_drop })
    }
}

/// Seconds into a tick of `tick` seconds at which the entry `id` asks the ground: the words come on ticks, and the
/// walkers would otherwise all ask in the frame that brings them.
fn asking_moment(id: u16, tick: f32) -> f32 {
    (f32::from(id % ASKING_MOMENTS) + 0.5) / f32::from(ASKING_MOMENTS) * tick
}

/// Probes drawn faceted ground (`DrawnOnly(terrain)`) for continuous walkable natural slope
/// support under `probe`'s X/Z near `probe.y`, anchored to `told_pos` and bounded by `max_step`
/// from `prev_box` (when `Some`). Reuses one `Cells::gather` for both the box support and the thin
/// centre sweep. Returns `None` on cubes (doorsteps, roofs), cuts (dug pits, ledges), steep
/// slopes, unheld chunks, ceilings that cannot fit the body, or height discontinuities. Allocates
/// nothing.
fn probe_faceted_walker<S: RemoteTerrain>(
    cells: &mut facets::Cells,
    habitus: &MorkHabitus,
    terrain: &S,
    probe: MorkPosition,
    told_pos: MorkPosition,
    max_told_delta: f32,
    prev_box_and_step: Option<(MorkPosition, f32)>,
) -> Option<FacetSupport> {
    if !probe.is_valid() {
        return None;
    }
    let limit = cells.limit();
    let feet = facets::feet_of(&probe);
    let body = facets::BodyBox::new(habitus.radius, habitus.height);
    let max_drop_u = max_centre_drop_units(body.radius, limit);
    #[allow(clippy::cast_possible_truncation, reason = "bounded search window <= 2 voxels")]
    let search_u = prev_box_and_step.map_or(facets::VOXEL, |(_, max_step)| {
        ((f64::from(max_step) * f64::from(facets::METRE)).ceil() as i32).clamp(facets::VOXEL / 2, 2 * facets::VOXEL)
    });
    let bounds = facets::Aabb {
        low: [
            feet[0] - body.radius,
            feet[1].saturating_sub(search_u).saturating_sub(max_drop_u),
            feet[2] - body.radius,
        ],
        high: [
            feet[0] + body.radius,
            feet[1].saturating_add(search_u).saturating_add(body.height),
            feet[2] + body.radius,
        ],
    };
    let origin = ChunkPos::new(probe.chunk[0], probe.chunk[1], probe.chunk[2]);
    let drawn = DrawnOnly(terrain);
    if cells.gather(&drawn, origin, &bounds).is_err() {
        return None;
    }

    let slab_at = |y: i32| facets::Aabb {
        low: [feet[0] - body.radius, y, feet[2] - body.radius],
        high: [feet[0] + body.radius, y + 1, feet[2] + body.radius],
    };

    let (support_y, box_face) = if cells.overlaps(&slab_at(feet[1])) {
        // Rising slope: find the lowest open footprint slab above `feet[1]` within `search_u`,
        // never jumping past a ceiling onto a roof, then sweep down onto the slope surface.
        const STEPS: [i32; 6] = [
            facets::VOXEL / 8,
            facets::VOXEL / 4,
            facets::VOXEL / 2,
            facets::VOXEL,
            facets::VOXEL + facets::VOXEL / 2,
            2 * facets::VOXEL,
        ];
        let mut found = None;
        for step_y in STEPS {
            let step = step_y.min(search_u);
            let y_air = feet[1] + step;
            let slab = slab_at(y_air);
            if !cells.overlaps(&slab) {
                let down = cells.sweep(&slab, facets::Axis::Y, -step);
                if let Some(face) = down.met {
                    found = Some((y_air + down.moved, face));
                }
                break;
            }
            if step >= search_u {
                break;
            }
        }
        found?
    } else {
        let down = cells.sweep(&slab_at(feet[1]), facets::Axis::Y, -search_u);
        (feet[1] + down.moved, down.met?)
    };

    // Only walkable natural facets carry continuous slope placement; cubes (doorsteps, roofs),
    // cuts (dug pits, ledges), steep slopes, and unheld chunks wait for the server's word.
    let facets::Face::Facet(box_g) = box_face else {
        return None;
    };
    if !limit.holds(box_g) {
        return None;
    }

    let support = facets::position_of(probe.chunk, [feet[0], support_y, feet[2]]);
    if told_pos.to(&support)[1].abs() > max_told_delta {
        return None;
    }
    if let Some((prev_box, max_step)) = prev_box_and_step
        && prev_box.to(&support)[1].abs() > max_step
    {
        return None;
    }
    if cells.overlaps(&body.at([feet[0], support_y, feet[2]])) {
        return None;
    }

    let target_drop = centre_slope_drop(cells, feet, support_y, box_g, body.radius, max_drop_u);
    Some(FacetSupport { support, target_drop })
}

/// Thin sweep under the body's centre on the already-gathered cells, lowering the rendered row
/// only when both footprint support and centre contact are walkable inclined natural facets on
/// the same continuous stretch of ground.
fn centre_slope_drop(
    cells: &facets::Cells,
    feet: [i32; 3],
    support_y: i32,
    box_g: [i32; 3],
    radius: i32,
    max_drop_u: i32,
) -> f32 {
    if box_g[0] == 0 && box_g[2] == 0 {
        return 0.0;
    }
    let limit = cells.limit();
    let centre_slab =
        facets::Aabb { low: [feet[0] - 1, support_y, feet[2] - 1], high: [feet[0] + 1, support_y + 1, feet[2] + 1] };
    let mid = cells.sweep(&centre_slab, facets::Axis::Y, -max_drop_u);
    let drop_u = match mid.met {
        Some(facets::Face::Facet(mid_g)) if limit.holds(mid_g) && (mid_g[0] != 0 || mid_g[2] != 0) => {
            let drop_u = -mid.moved;
            let expected = plane_drop_units(box_g, radius)
                .max(plane_drop_units(mid_g, radius))
                .saturating_add(CONTINUOUS_DROP_SLACK_U);
            if drop_u <= expected { drop_u.min(max_drop_u) } else { 0 }
        }
        _ => 0,
    };
    #[allow(
        clippy::cast_precision_loss,
        reason = "a drop of at most the capped few metres, exact to sub-micrometre in f32"
    )]
    let target_drop = drop_u as f32 / facets::METRE as f32;
    target_drop
}

/// Decays a remote's `ground_correction` smoothly toward zero without leaping, keeping the
/// rendered box height within `speed * dt` of `prev_box` (`max_ground_speed`).
fn decay_ground_correction(remote: &mut Remote, prev_box: MorkPosition, shown: MorkPosition, speed: f32, dt: f32) {
    let decay = 1.0 - (-GROUND_CORR_DECAY_PER_S * dt).exp();
    let desired_box = shown.moved([0.0, remote.ground_correction * (1.0 - decay), 0.0]).unwrap_or(shown);
    let box_step = prev_box.to(&desired_box)[1].clamp(-speed * dt, speed * dt);
    let new_box = prev_box.moved([0.0, box_step, 0.0]).unwrap_or(desired_box);
    remote.ground_correction = shown.to(&new_box)[1];
}

/// The times a frame's drawn heights go by, in seconds.
#[derive(Clone, Copy)]
struct Moment {
    /// Since the last frame.
    dt: f32,
    /// Between two ticks of the server.
    tick: f32,
    /// Of a whole carry.
    carry: f32,
    /// What share of its gap in height the frame leaves a body.
    left: f32,
}

/// Updates `remote`'s separate eased faceted height correction and centre-of-body slope lowering
/// without altering the carried body-box position `next`. The ground is looked at where each part of the way ends as it
/// is walked, and once a tick under a body that walks none: within a part the body is on a straight line, which cuts the
/// ground's ridges.
fn update_faceted_walker<S: RemoteTerrain>(
    cells: &mut facets::Cells,
    remote: &mut Remote,
    ground: (&S, &MorkHabitus),
    [here, next]: [MorkPosition; 2],
    ahead: [f32; 3],
    Moment { dt, tick, carry, left }: Moment,
) {
    let shown = next.moved(ahead).unwrap_or(next);
    let prev_box = here.moved([0.0, remote.ground_correction, 0.0]).unwrap_or(here);
    remote.looks_in -= dt;
    let walked = remote.carry.looked != remote.carry.walked;
    let due = remote.looks_in <= PART_ROUNDING * tick;
    if walked {
        // Not again until after the next part is.
        (remote.carry.looked, remote.looks_in) = (remote.carry.walked, 1.5 * tick);
    } else if due {
        remote.looks_in = (remote.looks_in + tick).max(0.0);
    }
    if walked || due || remote.under == Under::Unasked {
        let coming = remote.carry.coming(remote.age / carry);
        let there = shown.moved(coming).unwrap_or(shown);
        let before = prev_box.moved([0.0, coming[1], 0.0]).unwrap_or(prev_box);
        let on_way = if walked { under_way(cells, remote, ground, there) } else { None };
        remote.under =
            on_way.unwrap_or_else(|| Under::of(there, look_under(cells, remote, ground, [here, before, there])));
    } else if let Under::Slope { lift, .. } = &mut remote.under {
        // What the body itself has closed of it.
        *lift *= left;
    }
    let speed = max_ground_speed(cells.limit());
    if let Under::Slope { lift, drop } = remote.under {
        let support = shown.moved([0.0, lift, 0.0]).unwrap_or(shown);
        let box_step = prev_box.to(&support)[1].clamp(-speed * dt, speed * dt);
        let new_box = prev_box.moved([0.0, box_step, 0.0]).unwrap_or(support);
        remote.ground_correction = shown.to(&new_box)[1];
        remote.slope_drop = ease_slope_drop(remote.slope_drop, drop, dt);
    } else {
        decay_ground_correction(remote, prev_box, shown, speed, dt);
        remote.slope_drop = ease_slope_drop(remote.slope_drop, 0.0, dt);
    }
}

/// What is under the end of the way `remote` has walked, where its body, `there` by then, is on that way: the step that
/// ended there found how high the box stands, so that only the ground under its middle is asked for. `None` where that
/// does not tell what bears the box, and the whole look has to (`look_under`): the walk ended off its feet, the body is
/// beside its way, the ground drawn is not yet the one walked on, or what is under the middle is no slope that the box
/// would rest on at this height.
fn under_way<S: RemoteTerrain>(
    cells: &mut facets::Cells,
    remote: &Remote,
    (terrain, habitus): (&S, &MorkHabitus),
    there: MorkPosition,
) -> Option<Under> {
    if !remote.carry.stands() {
        return None;
    }
    let end = remote.told.position.moved(remote.carry.end())?;
    let off = there.to(&end);
    if off.iter().any(|metres| metres.abs() > ON_ITS_WAY_METRES) {
        return None;
    }
    let (limit, body) = (cells.limit(), facets::BodyBox::new(habitus.radius, habitus.height));
    let max_drop_u = max_centre_drop_units(body.radius, limit);
    let feet = facets::feet_of(&end);
    if !drawn_as_walked(terrain, end.chunk, feet, [body.radius, max_drop_u]) {
        return None;
    }
    let middle =
        facets::Aabb { low: [feet[0] - 1, feet[1], feet[2] - 1], high: [feet[0] + 1, feet[1] + 1, feet[2] + 1] };
    let down = max_drop_u + CONTINUOUS_DROP_SLACK_U;
    let bounds = facets::Aabb { low: [middle.low[0], middle.low[1] - down, middle.low[2]], ..middle };
    let origin = ChunkPos::new(end.chunk[0], end.chunk[1], end.chunk[2]);
    cells.gather(&DrawnOnly(terrain), origin, &bounds).ok()?;
    let mid = cells.sweep(&middle, facets::Axis::Y, -down);
    let (drop_u, face) = (-mid.moved, mid.met?);
    let facets::Face::Facet(towards) = face else {
        // A floor right under it bears the box too, and is no slope.
        return (drop_u <= 1).then_some(Under::Other);
    };
    if !limit.holds(towards) || (drop_u - plane_drop_units(towards, body.radius)).abs() > CONTINUOUS_DROP_SLACK_U {
        return None;
    }
    #[allow(clippy::cast_precision_loss, reason = "a metre at most, exact in f32")]
    let drop = drop_u.min(max_drop_u) as f32 / facets::METRE as f32;
    let level = towards[0] == 0 && towards[2] == 0;
    Some(Under::Slope { lift: off[1], drop: if level { 0.0 } else { drop } })
}

/// Whether the ground about a box at `feet` in `chunk`, `radius` to each side and `down` under it, is drawn as it is
/// walked on. Where a block was put down or broken it is not, until the chunk's new mesh is there.
fn drawn_as_walked<S: RemoteTerrain>(terrain: &S, chunk: [i32; 3], feet: [i32; 3], [radius, down]: [i32; 2]) -> bool {
    let low = facets::position_of(chunk, [feet[0] - radius, feet[1] - down, feet[2] - radius]).chunk;
    let high = facets::position_of(chunk, [feet[0] + radius, feet[1], feet[2] + radius]).chunk;
    (low[1]..=high[1])
        .flat_map(|y| (low[2]..=high[2]).map(move |z| (y, z)))
        .flat_map(|(y, z)| (low[0]..=high[0]).map(move |x| ChunkPos::new(x, y, z)))
        .all(|at| match (terrain.drawn_chunk(at), facets::Ground::chunk(terrain, at)) {
            (Some(drawn), Some(walked)) => std::ptr::eq(drawn, walked),
            _ => false,
        })
}

/// The slope that `remote` walks on once its body is at `shown`, which was at `here` a frame ago, and drawn at the height
/// of `prev_box` less what it climbs on the way.
fn look_under<S: RemoteTerrain>(
    cells: &mut facets::Cells,
    remote: &Remote,
    (terrain, habitus): (&S, &MorkHabitus),
    [here, prev_box, shown]: [MorkPosition; 3],
) -> Option<FacetSupport> {
    #[allow(clippy::cast_possible_truncation, reason = "a tangent below 2^8, rounded as any f32")]
    let tan = walk_tangent(cells.limit()) as f32;
    let told_delta = remote.told.position.to(&shown);
    let max_told_delta = (told_delta[0].hypot(told_delta[2]) * tan + TOLD_ANCHOR_SLACK_M).min(MAX_TOLD_ANCHOR_M);
    let step_delta = here.to(&shown);
    let max_step = (step_delta[0].hypot(step_delta[2]) * tan + STEP_CONTINUITY_SLACK_M).min(2.0 * VOXEL_METRES);
    let anchored_y = remote.told.position.to(&prev_box)[1].clamp(-max_told_delta, max_told_delta);
    let probe_y = remote.told.position.moved([0.0, anchored_y, 0.0]).unwrap_or(prev_box);
    let probe = at_height(shown, probe_y, 0.0);
    let told = remote.told.position;
    probe_faceted_walker(cells, habitus, terrain, probe, told, max_told_delta, Some((prev_box, max_step)))
}

/// `body`, at `above` metres over the height of `of`: its place across is kept to the bit.
fn at_height(body: MorkPosition, of: MorkPosition, above: f32) -> MorkPosition {
    let Some(MorkPosition { chunk: [_, chunk, _], offset: [_, offset, _] }) = of.moved([0.0, above, 0.0]) else {
        return body;
    };
    MorkPosition { chunk: [body.chunk[0], chunk, body.chunk[2]], offset: [body.offset[0], offset, body.offset[2]] }
}

/// `next`, for a body of `habitus` on its way down from `here` to `goal`, no lower than a ledge or slope it has yet to
/// leave lets it come where the table's pump has it, `ahead` on: it closes its gap on a straight line, which leads into
/// them. Ground its goal is over as well, or that it is in already, does not hold it: its actor has passed that.
///
/// On facets a body that is on its carried way already asks nothing, as the ground was asked for that, or every walker
/// down a slope would in every frame.
fn come_down<S: RemoteTerrain>(
    footing: &mut Footing<'_, S>,
    places: [MorkPosition; 3],
    ahead: [f32; 3],
) -> MorkPosition {
    let [here, next, goal] = places;
    let drop = here.to(&next)[1] + ahead[1];
    if drop >= 0.0 {
        return next;
    }
    let Some(shown) = next.moved(ahead) else { return next };
    let across = [shown, goal].map(|to| {
        let [x, _, z] = here.to(&to);
        [here.offset[0] + x, here.offset[1], here.offset[2] + z]
    });
    let height = match footing {
        Footing::Cubes(terrain, habitus) => {
            height_held(&Collider::of(habitus, here.chunk, *terrain), places, across, drop)
        }
        Footing::Facets(ground) => {
            if shown.to(&goal)[1] >= -ON_ITS_WAY_METRES {
                return next;
            }
            let under = across.map(|[x, y, z]| [x, y + drop, z]);
            let room = ground.room(here.chunk, across.into_iter().chain(under));
            room.and_then(|room| height_held(&room, places, across, drop))
        }
    };
    height.map_or(next, |height| at_height(next, here, height - ahead[1]))
}

/// How far over where it is, less than nothing, `room` holds a body that is to come down by `drop` (`come_down`), for
/// its places `across`, where it is shown and at its goal. `None` where nothing holds it.
fn height_held(
    room: &impl Room,
    [here, _, goal]: [MorkPosition; 3],
    [shown, at_goal]: [[f32; 3]; 2],
    drop: f32,
) -> Option<f32> {
    // A drop that reaches no other layer of voxels asks the ground nothing, so a walker on the flat costs nothing.
    let mut held = shown;
    if !room.fall(&mut held, drop) || room.overlaps(shown) {
        return None;
    }
    let mut free = at_goal;
    let under = here.to(&goal)[1] < held[1] - here.offset[1] - VOXEL_METRES;
    if under && room.fall(&mut free, drop) && free[1] >= held[1] - MOVE_ROUNDING_METRES {
        return None;
    }
    Some(held[1] - here.offset[1])
}

/// The parts of equal time a word's carry is taken through the ground in: the ticks of a floor interval at the tick rate
/// the game ships, so that the way is the server's own steps and cuts no corner into a ledge it leaves.
const STRIDES: usize = 15;

/// One part more than the carry's time has: a frame that begins before its end is carried whole.
const PARTS: usize = STRIDES + 1;

/// How far into a part the carry comes before the part is walked: what the frames' times are out by in adding up, so
/// that one that ends on a part's end asks for no more than it.
const PART_ROUNDING: f32 = 1e-3;

/// The moments of a tick at which entries ask for the part of their way the carry comes to next, each by its slot: the
/// words come on ticks, and the walkers would otherwise all ask in the frame that brings them.
const ASKING_MOMENTS: u16 = 8;

/// The way a word carries its actor until the next turn of the floor is due: metres from where it was told at the end
/// of each part of that time. A part is walked through the ground only once the carry comes to it, or the body does
/// that is ahead of its word, as most words are replaced by the next long before their way's end.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Carry {
    ends: [[f32; 3]; PARTS],
    /// Whether the way is walked through the ground, and so takes a step up all at once.
    stepped: bool,
    /// How steep a climb, as its tangent, is walked along the way rather than taken as a step: none on cubes.
    climb: f32,
    /// How many of `ends` are filled in, from the first.
    walked: usize,
    /// At which of them the actor stands, a bit each, from the lowest.
    stood: u16,
    /// Where the last of them leaves the walk.
    foot: Foot,
    /// How many there were when the ground under their last was looked at for the height its actor is drawn at.
    looked: usize,
}

impl Carry {
    /// At the velocity told, for `seconds`, where no ground is held to say otherwise.
    fn straight(state: &ActorState, seconds: f32) -> Self {
        #[allow(clippy::cast_precision_loss)] // a handful of parts
        let at = |part: usize| state.velocity.map(|speed| speed * seconds * (part + 1) as f32 / STRIDES as f32);
        Self { ends: std::array::from_fn(at), walked: PARTS, ..Self::default() }
    }

    /// The way of an actor through the ground of `footing` at the velocity told, none of it walked yet. One that is not
    /// walking on the ground across it, or told in the ground, is carried straight, and the ground is not asked for
    /// it again.
    fn through<S: RemoteTerrain>(footing: &mut Footing<'_, S>, state: &ActorState, seconds: f32) -> Self {
        let [x, _, z] = state.velocity;
        let walking = state.mode.on_foot() && state.grounded && (x != 0.0 || z != 0.0);
        if !walking || footing.told_in_it(state) {
            return Self::straight(state, seconds);
        }
        Self { foot: Self::told(footing, state), climb: footing.climb(), stepped: true, ..Self::default() }
    }

    /// The foot of a walk that has yet to leave where its actor was told.
    fn told<S: RemoteTerrain>(footing: &Footing<'_, S>, state: &ActorState) -> Foot {
        let velocity = state.velocity.map(|speed| speed * footing.share());
        Foot { at: state.position.offset, velocity, grounded: state.grounded }
    }

    /// Drops the parts from the first that ends inside the ground as it is now and has not been passed by a body at
    /// `body`, metres from where the actor was told, with its carry at `part` and `left` of its horizontal gap left
    /// after a carry's time, to be walked again from the one before.
    fn go_back<S: RemoteTerrain>(
        &mut self,
        footing: &mut Footing<'_, S>,
        state: &ActorState,
        seconds: f32,
        body: [f32; 3],
        part: f32,
        left: f32,
    ) {
        if !self.stepped || self.walked == 0 {
            return;
        }
        let (chunk, from) = (state.position.chunk, state.position.offset);
        let first = match footing {
            Footing::Cubes(terrain, habitus) => {
                self.first_barred(&Collider::of(habitus, chunk, *terrain), from, body, part, left)
            }
            Footing::Facets(ground) => {
                let place = |end: [f32; 3]| [0, 1, 2].map(|axis| from[axis] + end[axis]);
                let ends = self.ends[..self.walked].iter().map(|end| place(*end));
                // Most have no new block in their way.
                if ground.room(chunk, ends.clone()).is_none_or(|room| !ends.clone().any(|end| room.overlaps(end))) {
                    return;
                }
                let goal = self.at(part);
                // A body too far off its way to be read along with it is judged from where its carry has it.
                [body, goal]
                    .into_iter()
                    .find_map(|body| {
                        let eased = ends.clone().map(|end| [0, 1, 2].map(|axis| end[axis] + body[axis] - goal[axis]));
                        let places = ends.clone().chain(eased).chain([place(body)]);
                        Some(self.first_barred(&ground.room(chunk, places)?, from, body, part, left))
                    })
                    .flatten()
            }
        };
        let Some(first) = first else { return };
        self.walked = first;
        let Some(last) = first.checked_sub(1) else {
            self.foot = Self::told(footing, state);
            return;
        };
        let (end, before) = (self.ends[last], last.checked_sub(1).map_or([0.0; 3], |before| self.ends[before]));
        let grounded = self.stood >> last & 1 != 0;
        #[allow(clippy::cast_precision_loss)] // a handful of parts
        let rate = footing.share() * STRIDES as f32 / seconds;
        let mut velocity = [0, 1, 2].map(|axis| (end[axis] - before[axis]) * rate);
        if grounded {
            velocity[1] = 0.0;
        }
        self.foot = Foot { at: [0, 1, 2].map(|axis| from[axis] + end[axis]), velocity, grounded };
    }

    /// The first part that is to be walked again (`go_back`) as `room`, in metres in the chunk of an actor told at
    /// `from`, has it, if any is.
    ///
    /// A filled part is passed when the ground lets the body travel from `body` along the rest of its eased way to a
    /// later clear part without stopping: ground put behind the body draws it nowhere, while a block between where it
    /// is drawn and where it is going stops it, however far off its line it is drawn.
    fn first_barred(&self, room: &impl Room, from: [f32; 3], body: [f32; 3], part: f32, left: f32) -> Option<usize> {
        let place = |end: [f32; 3]| [0, 1, 2].map(|axis| from[axis] + end[axis]);
        let at_body = place(body);
        let goal = self.at(part);
        let gap = [body[0] - goal[0], 0.0, body[2] - goal[2]];
        let eased = |k: usize| {
            #[allow(clippy::cast_precision_loss)] // a handful of parts
            let ahead = ((k + 1) as f32 / STRIDES as f32 - part).max(0.0);
            let share = left.powf(ahead);
            let end = self.ends[k];
            place([end[0] + gap[0] * share, end[1], end[2] + gap[2] * share])
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
        let start = ((part.max(0.0) * STRIDES as f32 + PART_ROUNDING).floor() as usize).min(self.walked);
        let mut cur = at_body;
        let mut hit = None;
        for k in start..self.walked {
            let next = eased(k);
            if !room.clear_slide(cur, next) || (k + 1 < self.walked && room.bars(next)) {
                hit = Some(k);
                break;
            }
            cur = next;
        }
        let last = place(self.ends[self.walked - 1]);
        if hit.is_none() && (!room.clear_slide(cur, last) || room.overlaps(last)) {
            hit = Some(self.walked - 1);
        }
        let hit = hit?;
        let mut first = None;
        for i in (0..self.walked).rev() {
            let end = place(self.ends[i]);
            if room.overlaps(end) {
                first = Some(i);
            } else if i < hit && room.clear_slide(at_body, end) {
                break;
            }
        }
        first
    }

    /// Walks the next parts of the way of `state` while `wanted` and there are any, as the ground is now and as the
    /// core walks it: a wall stops it, a step is walked up, and past an edge it falls. With no ground held it goes on
    /// straight.
    fn walk<S: RemoteTerrain>(
        &mut self,
        footing: Option<&mut Footing<'_, S>>,
        state: &ActorState,
        seconds: f32,
        wanted: impl Fn(&Self) -> bool,
    ) {
        if self.walked == PARTS || !wanted(self) {
            return;
        }
        #[allow(clippy::cast_precision_loss)] // a handful of parts
        let dt = seconds / STRIDES as f32;
        let Some(footing) = footing else {
            return self.walk_by(state, wanted, |foot| {
                let at = [0, 1, 2].map(|axis| foot.at[axis] + state.velocity[axis] * dt);
                Foot { at, ..foot }
            });
        };
        match footing {
            Footing::Cubes(terrain, habitus) => {
                let [x, _, z] = state.velocity;
                let collider = Collider::of(habitus, state.position.chunk, *terrain);
                self.walk_by(state, wanted, |Foot { mut at, mut velocity, grounded }| {
                    let step = grounded.then_some(habitus.step_height);
                    collider.walk(&mut at, 0, x * dt, step);
                    collider.walk(&mut at, 2, z * dt, step);
                    velocity[1] = (velocity[1] - habitus.gravity * dt).max(-habitus.terminal_speed);
                    let stopped = collider.fall(&mut at, velocity[1] * dt);
                    let grounded = stopped && velocity[1] <= 0.0;
                    if stopped {
                        velocity[1] = 0.0;
                    }
                    Foot { at, velocity, grounded }
                });
            }
            Footing::Facets(ground) => self.walk_by(state, wanted, ground.steps(state)),
        }
    }

    /// Walks as `walk` does, each part of the way by a `step`.
    fn walk_by(&mut self, state: &ActorState, wanted: impl Fn(&Self) -> bool, mut step: impl FnMut(Foot) -> Foot) {
        let from = state.position.offset;
        while self.walked < PARTS && wanted(self) {
            self.foot = step(self.foot);
            self.ends[self.walked] = [0, 1, 2].map(|axis| self.foot.at[axis] - from[axis]);
            self.stood = self.stood & !(1 << self.walked) | u16::from(self.foot.grounded) << self.walked;
            self.walked += 1;
        }
    }

    /// Walks as far as the carry is `part` of its time on.
    fn walk_to<S: RemoteTerrain>(
        &mut self,
        footing: Option<&mut Footing<'_, S>>,
        state: &ActorState,
        seconds: f32,
        part: f32,
    ) {
        #[allow(clippy::cast_precision_loss)] // a handful of parts
        let parts = (part.max(0.0) * STRIDES as f32).min(PARTS as f32) - PART_ROUNDING;
        #[allow(clippy::cast_precision_loss)] // a handful of parts
        self.walk(footing, state, seconds, |carry| (carry.walked as f32) < parts);
    }

    /// Whether a move by `metres` climbs the ground as it is walked up, and not by a step.
    fn climbs(&self, [x, y, z]: [f32; 3]) -> bool {
        self.climb > 0.0 && y <= x.hypot(z) * self.climb + MOVE_ROUNDING_METRES
    }

    /// Where the walk has come to, in metres from where the actor was told.
    fn end(&self) -> [f32; 3] {
        self.walked.checked_sub(1).map_or([0.0; 3], |last| self.ends[last])
    }

    /// Whether the walk has come to somewhere the actor stands.
    fn stands(&self) -> bool {
        self.walked.checked_sub(1).is_some_and(|last| self.stood & 1 << last != 0)
    }

    /// What is left of the way that is walked from `part` of the carry's time on: nothing of one that asks no ground.
    fn coming(&self, part: f32) -> [f32; 3] {
        if !self.stepped {
            return [0.0; 3];
        }
        let (end, at) = (self.end(), self.at(part));
        [0, 1, 2].map(|axis| end[axis] - at[axis])
    }

    /// Metres from where the actor was told, `part` of the carry's time on, one being its end, or where the walk has
    /// come to, if not so far. A step up is taken at the end of its part, so that the way never leads above the ground
    /// on either side of it.
    fn at(&self, part: f32) -> [f32; 3] {
        let Some(last) = self.walked.checked_sub(1) else { return [0.0; 3] };
        #[allow(clippy::cast_precision_loss)] // a handful of parts
        let parts = (part.max(0.0) * STRIDES as f32).min(self.walked as f32);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // from 0 to `PARTS`
        let done = (parts.floor() as usize).min(last);
        #[allow(clippy::cast_precision_loss)] // a handful of parts
        let within = parts - done as f32;
        let from = if done == 0 { [0.0; 3] } else { self.ends[done - 1] };
        let to = self.ends[done];
        let by = [0, 1, 2].map(|axis| to[axis] - from[axis]);
        let mut at = [0, 1, 2].map(|axis| from[axis] + by[axis] * within);
        if self.stepped && by[1] > 0.0 && !self.climbs(by) && within < 1.0 {
            at[1] = from[1];
        }
        at
    }

    /// Where the body of an actor told as `state`, now at `here`, is put: at `next`, but on an axis the ground cut its
    /// way short along, no farther than the way's end or where it is already. A body ahead of its word closes on the
    /// way while following it, and would otherwise be taken on past the end of one that stops at a wall. `ahead` is how
    /// far the table's pump takes it on after this. The way is walked here as far as the body goes.
    fn held<S: RemoteTerrain>(
        &mut self,
        footing: Option<&mut Footing<'_, S>>,
        state: &ActorState,
        seconds: f32,
        [here, next]: [MorkPosition; 2],
        ahead: [f32; 3],
    ) -> MorkPosition {
        let (now, at) = (state.position.to(&here), state.position.to(&next));
        let short = |carry: &Self| {
            let end = carry.end();
            // By more than the frames' adding up is out, or a body on its way's end would ask for the next part.
            [0, 2].iter().any(|&axis| {
                let velocity = state.velocity[axis];
                (at[axis] + ahead[axis] - end[axis]) * velocity > MOVE_ROUNDING_METRES * velocity.abs()
            })
        };
        self.walk(footing, state, seconds, short);
        #[allow(clippy::cast_precision_loss)] // a handful of parts
        let seconds = seconds * self.walked as f32 / STRIDES as f32;
        let end = self.end();
        let mut by = [0.0; 3];
        for axis in [0, 2] {
            let (velocity, end, now) = (state.velocity[axis], end[axis], now[axis]);
            if end.abs() + MOVE_ROUNDING_METRES < (velocity * seconds).abs() {
                let bound = if velocity > 0.0 { end.max(now) } else { end.min(now) } - ahead[axis];
                by[axis] = if velocity > 0.0 { bound.min(at[axis]) } else { bound.max(at[axis]) } - at[axis];
            }
        }
        next.moved(by).unwrap_or(next)
    }
}

/// Where easing takes the body of an actor last told as `state`, `age` seconds ago, along the way its word carries it
/// for `seconds`. `None` past the world's numbers.
fn goal(state: &ActorState, carry: &Carry, age: f32, seconds: f32) -> Option<MorkPosition> {
    state.position.moved(carry.at(age / seconds))
}

fn metres_between(from: &MorkPosition, to: &MorkPosition) -> f32 {
    let [x, y, z] = from.to(to);
    x.hypot(y).hypot(z)
}

/// Whether an actor of `habitus`, told at `from` and `seconds` later at `to`, was put there rather than moved: it is
/// farther across than its kind moves, or higher up from the ground than `steps` of its step, one for each tick it
/// had to climb in (the own actor's words come each tick, so it is given one). The own actor's step lag ends on
/// it, and any other actor is drawn there at once, so that the two are told by one rule. How far it moves is its kind's
/// fastest (`highest_speed`), whatever its mode: a flier that lands coasts at its flight's speed until the air slows
/// it. The fastest counts the climb speeds too, which only loosens the test: a teleport it lets through is eased, and
/// none exists yet. The wire carries no mark of a teleport: the words tell where an actor is, not how it came there.
fn teleported(
    habitus: &MorkHabitus,
    from: &ActorState,
    to: &ActorState,
    seconds: f32,
    steps: u64,
    faceted: bool,
) -> bool {
    let [x, rise, z] = from.position.to(&to.position);
    let across =
        if faceted { habitus.highest_speed().max(habitus.terminal_speed / 2.0) } else { habitus.highest_speed() };
    let moved = x.hypot(z) <= across * seconds + MOVE_ROUNDING_METRES;
    let step_rise =
        if faceted && habitus.step_height >= VOXEL_METRES { 2.0 * VOXEL_METRES } else { habitus.step_height };
    #[allow(clippy::cast_precision_loss)]
    let climbable = step_rise * steps as f32;
    !moved || (from.grounded && to.grounded && rise > climbable)
}

#[derive(Clone, Copy)]
struct Remote {
    id: u16,
    incarnation: u8,
    kind: u8,
    handle: MorkActorHandle,
    told: ActorState,
    /// The server tick `told` is of.
    told_tick: u64,
    /// Seconds since `told`.
    age: f32,
    /// The way `told` carries it on.
    carry: Carry,
    /// Where `carry` had it at `age`, kept for the next frame, which closes the gap to there.
    carried: MorkPosition,
    /// Whether its words come in turns: farther apart than half a floor interval.
    in_turn: bool,
    /// Where `told` has been carried to through the ground, for one told in the air on foot.
    fall: Fall,
    /// The round of `follow` that last found it in the told set.
    followed: u64,
    /// Whether it is the player's own.
    own: bool,
    /// How far below `told` it is drawn from its eyes, if it is the player's own.
    step: StepLag,
    /// Where the player's own is shown once the core predicts it (`Remotes::show_own`); `told` until then. The step
    /// lag and the body's motion follow this pose, not the server's word, which comes after the climb was shown.
    shown: Option<ActorState>,
    /// The server tick the last swing it was told of began, `None` before its first.
    swung: Option<u64>,
    /// Whether it chases, as last told.
    chasing: bool,
    /// The ladder its body faces while it climbs: the player's own, the one it is shown holding; another's, the one
    /// read around it when it was last told. `None` faces the body the way it looks.
    ladder: Option<Facing>,
    /// Separate eased vertical correction (metres) from carried body-box height to continuous
    /// drawn faceted slope support, kept apart from the carried position so non-slope drops and
    /// rises wait for the server's word without snapping.
    ground_correction: f32,
    /// Rendered lowering (metres, >= 0) from the body box's uphill slope support down to the
    /// natural walkable slope plane under the figure's middle, eased in and out over ~0.1 s.
    slope_drop: f32,
    /// What the two go by, on faceted ground.
    under: Under,
    /// Seconds until that is looked at again.
    looks_in: f32,
}

/// Whose word `Remotes::tell` hears.
#[derive(Clone, Copy)]
#[allow(clippy::large_enum_variant)] // one at a time, on the stack
enum Word {
    /// The player's own: its build is not heard, its step lag follows the move, and its ladder is the one shown.
    Own,
    /// Another's, `age` seconds old, climbing `ladder` as read around it, and carried on as `carry` says; `fall` is
    /// that of one in the air on foot, carried as far as the word is old, where the ground is held.
    Other { age: f32, ladder: Option<Facing>, carry: Carry, fall: Option<Fall> },
}

impl Remote {
    /// Whether `wire` tells of the actor this entry shows, not of another that was given its id.
    const fn is_the_actor_of(&self, wire: &ActorWire) -> bool {
        self.incarnation == wire.incarnation && self.kind == wire.kind
    }

    /// What the table is told of its motion: the pose the player's own is shown at, or the last word's, its body
    /// turned to its ladder. The own is shown ahead of the server's word, so a grab it predicts climbs at once.
    fn motion(&self) -> Motion {
        let state = self.shown.unwrap_or(self.told);
        Motion { chasing: self.chasing, ..Motion::from_state(&ActorState { ladder: self.ladder, ..state }) }
    }

    /// Hears the own actor, of `habitus`, move from `from` to `to` `seconds` after it was there, which the step lag
    /// follows: a step up it walked, on the ground at both ends, no higher than its step and no farther across than
    /// it moves, lags by the rise, for `step_seconds`; a move it could not have made, farther across or higher up
    /// from the ground at once, is a teleport (`teleported`), and ends the lag; any other, a walk, a jump, a flight
    /// or a fall, leaves it as it is, so the view moves with the actor.
    fn hear_step(
        &mut self,
        habitus: &MorkHabitus,
        from: &ActorState,
        to: &ActorState,
        seconds: f32,
        step_seconds: f32,
        faceted: bool,
    ) {
        let rise = from.position.to(&to.position)[1];
        let grounded = from.grounded && to.grounded;
        if teleported(habitus, from, to, seconds, 1, faceted) {
            self.step = StepLag::default();
        } else if grounded && rise > 0.0 {
            self.step = StepLag { metres: self.step.metres + rise, seconds_left: step_seconds };
        }
    }
}

pub struct Remotes<'a> {
    /// The entry of each slot of the server's table, by slot: the actor drawn for it.
    entries: &'a mut [Option<Remote>],
    /// The most actors drawn at once: the table's rows past the crowd's, so that the server's actors never take the
    /// crowd's.
    allowance: usize,
    /// One past the highest slot an entry was made for in the session: the walks over the entries stop there.
    reach: usize,
    /// How many times `follow` ran, which marks the entries the told set still names.
    round: u64,
    easing: Easing,
    /// How each kind walks and flies, which tells a step up from a teleport.
    habitus: MorkHabitusTable,
    /// How each kind hunts, which tells how long a bashing kind's swing winds up.
    hunt: HuntTable,
    /// Seconds a tick of the server takes, which a deed's age is told in.
    tick_seconds: f64,
    tick_hz: u32,
    /// The floor interval of the server (`told::floor_interval`): how many ticks it issues between one turn of a
    /// member of the floor and the next.
    floor_ticks: u64,
    /// Actors of the frame being read that are yet to arrive.
    expecting: u8,
    /// Header of the frame being read (`tick` dates the player's own actor in `on_actor`).
    heard: ActorsHeader,
    /// Sequence number of the own build currently swinging while awaiting its server outcome.
    own_build: Option<u32>,
    /// What faceted ground is asked with: `Some` exactly where the session's world is faceted, allocated once
    /// (`set_walk`).
    facets: Option<Box<OnFacets>>,
    /// The replica's `placed_epoch` when last told, and whether it has moved since the last `advance`.
    placed_epoch: u64,
    placed: bool,
    /// How many mobs the last `advance` carried over the ground (`Remotes::carried`).
    carried: u32,
}

impl<'a> Remotes<'a> {
    /// The entries for a server whose table holds `slots`, laid in `arena`, drawing at most `allowance` of its actors
    /// at once, of the kinds `habitus` and `hunt` tell, from a server ticking at `tick_hz`.
    pub fn new(
        arena: &Arena<'a>,
        slots: usize,
        allowance: usize,
        easing: Easing,
        habitus: &MorkHabitusTable,
        hunt: &HuntTable,
        tick_hz: u32,
    ) -> Result<Self, Full> {
        Ok(Self {
            entries: arena.slice(slots, None)?,
            allowance,
            reach: 0,
            round: 0,
            easing,
            habitus: *habitus,
            hunt: *hunt,
            tick_seconds: 1.0 / f64::from(tick_hz),
            tick_hz,
            floor_ticks: u64::from(floor_interval(tick_hz)),
            expecting: 0,
            heard: ActorsHeader::default(),
            own_build: None,
            facets: None,
            placed_epoch: 0,
            placed: false,
            carried: 0,
        })
    }

    /// Configures faceted-ground handling for this session, where `walk` is the steepest ground walked up. It allocates
    /// only where that is new, so that `follow` and `advance` never do.
    pub fn set_walk(&mut self, walk: Option<facets::Limit>) {
        if walk == self.facets.as_ref().map(|on| on.cells.limit()) {
            return;
        }
        let rate = Rate::of(self.tick_hz, self.floor_ticks);
        self.facets = walk.map(|walk| Box::new(OnFacets::new(walk, &self.habitus, rate, self.tick_hz)));
    }

    /// How many of the actors but the players the last `advance` carried over the ground: those whose way it walks
    /// through the ground (`Carry::stepped`) and took on, level, at no less than `SLOWEST_WALK_MPS`. How a body is
    /// eased onto its way does not count, nor does a way drawn straight.
    pub fn carried(&self) -> u32 {
        self.carried
    }

    /// The kind of the players' actors.
    pub fn player_kind(&self) -> u8 {
        self.habitus.player_kind()
    }

    /// The entries made, by slot.
    fn made(&self) -> impl Iterator<Item = &Remote> {
        self.entries[..self.reach].iter().flatten()
    }

    fn made_mut(&mut self) -> impl Iterator<Item = &mut Remote> {
        self.entries[..self.reach].iter_mut().flatten()
    }

    /// The entry of the player's own actor.
    fn own_remote(&mut self) -> Option<&mut Remote> {
        self.made_mut().find(|remote| remote.own)
    }

    /// A frame of `count` actors begins, saying `header` of the client's inputs; they follow one by one.
    pub fn begin_frame(&mut self, header: ActorsHeader, count: u8) {
        self.expecting = count;
        self.heard = header;
    }

    /// Whether the frame under way has an actor yet to come: one past its count is ignored (`on_actor`).
    pub const fn awaits_actor(&self) -> bool {
        self.expecting > 0
    }

    /// One actor of the frame, the player's own being `own`: of the frame, the player's own alone is heard, its state
    /// returned, and it is drawn as the others. The others are the told set's (`follow`).
    pub fn on_actor(
        &mut self,
        rigs: &Rigs<'_>,
        table: &mut Table<'_>,
        wire: &ActorWire,
        own: u16,
    ) -> Option<ActorState> {
        if self.expecting == 0 {
            return None;
        }
        self.expecting -= 1;
        if wire.id != own {
            return None;
        }
        self.tell(rigs, table, wire, self.heard.tick, &Word::Own);
        Some(wire.state)
    }

    /// Draws the others as the told set `told` says, as of its `newest` tick: each actor in it, by the word of its
    /// tick; none that is not, which the server's silence or its departure has let go. The player's own is the frame's,
    /// and stays. An actor's word that is no newer than the one it is drawn by changes nothing. A climber's ladder is
    /// read from `terrain` as its word is heard, where a world is held, and a falling actor's word is carried through
    /// it by the word's age (`Fall`), where a body put somewhere at once, a new one among them, is put.
    pub fn follow<S: RemoteTerrain>(
        &mut self,
        rigs: &Rigs<'_>,
        table: &mut Table<'_>,
        told: &[ToldActor],
        newest: u64,
        own: u16,
        terrain: Option<&S>,
    ) {
        if let Some(walk) = terrain.and_then(RemoteTerrain::walk_limit) {
            self.set_walk(Some(walk));
        }
        self.round += 1;
        let tick_seconds = self.tick_seconds;
        let (seconds, tick_length) = (self.carry_seconds(), self.tick_length());
        let rate = Rate::of(self.tick_hz, self.floor_ticks);
        let faceted = self.facets.is_some();
        for actor in told.iter().filter(|actor| actor.wire.id != own) {
            let wire = &actor.wire;
            let tick = newest - actor.silent;
            // Borrowed, as every told actor's is looked at every frame and an entry holds its whole way.
            let held = self.entries.get(usize::from(wire.id)).and_then(Option::as_ref);
            let is_new = held.is_none_or(|held| !held.is_the_actor_of(wire));
            let newer = is_new || held.is_some_and(|held| tick > held.told_tick);
            if newer {
                // Ticks silent, a few dozen at most.
                #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
                let age = (actor.silent as f64 * tick_seconds) as f32;
                let habitus = self.habitus.of(wire.kind).copied();
                let seen = terrain.zip(habitus.as_ref());
                let ladder = seen.and_then(|(terrain, habitus)| {
                    if faceted {
                        facets::ladder_seen(habitus, &wire.state, terrain)
                    } else {
                        ladder_seen(habitus, &wire.state, terrain)
                    }
                });
                let mut footing = seen.map(|seen| Footing::of(seen, self.facets.as_deref_mut(), wire.kind, rate));
                let mut carry = footing.as_mut().map_or_else(
                    || Carry::straight(&wire.state, seconds),
                    |footing| Carry::through(footing, &wire.state, seconds),
                );
                // As far as the word is old, which is where it puts an actor at once.
                carry.walk_to(footing.as_mut(), &wire.state, seconds, age.min(seconds) / seconds);
                let fall = seen.filter(|_| airborne(&wire.state)).map(|(terrain, habitus)| {
                    let mut on = self.facets.as_deref_mut();
                    let mut fall = Fall::from(&wire.state);
                    fall.across = !buried(on.as_deref_mut().map(|on| &mut on.cells), habitus, terrain, fall.at);
                    carry_fallen(on, &mut fall, (wire.kind, habitus), terrain, age, [seconds, tick_length]);
                    fall
                });
                let put = self.tell(rigs, table, wire, tick, &Word::Other { age, ladder, carry, fall });
                if let Some((handle, goal)) = put {
                    // The handle is the table's own, and the position comes of the wire's finite numbers.
                    let _ = table.place_at_once(handle, goal);
                }
                if (is_new || put.is_some())
                    && let Some(Some(remote)) = self.entries.get_mut(usize::from(wire.id))
                {
                    remote.ground_correction = 0.0;
                    remote.slope_drop = 0.0;
                    remote.under = Under::Unasked;
                    if faceted
                        && fall.is_none()
                        && wire.state.mode.on_foot()
                        && wire.state.grounded
                        && let Some((terrain, habitus)) = seen
                    {
                        let anchor = put.map_or(wire.state.position, |(_, goal)| goal);
                        let on = self.facets.as_mut().expect("a faceted session has its cells");
                        if let Some(found) = probe_faceted_walker(
                            &mut on.cells,
                            habitus,
                            terrain,
                            anchor,
                            wire.state.position,
                            TOLD_ANCHOR_SLACK_M,
                            None,
                        ) {
                            remote.slope_drop = found.target_drop;
                        }
                    }
                    let _ = table.set_render_y_offset(remote.handle, -remote.slope_drop);
                }
            }
            if let Some(Some(remote)) = self.entries.get_mut(usize::from(wire.id)) {
                remote.followed = self.round;
            }
        }
        let round = self.round;
        for slot in &mut self.entries[..self.reach] {
            if let Some(remote) = slot.as_ref().filter(|remote| remote.followed != round && !remote.own) {
                let _ = table.despawn(remote.handle);
                *slot = None;
            }
        }
    }

    /// The actor of slot `id` is let go, its word having come past the horizon of the one held: whatever is drawn of
    /// it is of an actor that left, even where its incarnation has come round to the same.
    pub fn retire(&mut self, table: &mut Table<'_>, id: u16) {
        if let Some(slot) = self.entries.get_mut(usize::from(id))
            && let Some(remote) = slot.filter(|remote| !remote.own)
        {
            let _ = table.despawn(remote.handle);
            *slot = None;
        }
    }

    /// The player's own actor is shown at `pose`, which `seconds` have passed since the last shown: the core's
    /// prediction of where the server has it by the tick it is stamped for, or the server's word where it
    /// cannot. The step lag follows it (`Remote::hear_step`), so that a climb is lagged once, as it is shown, and its
    /// body turns to the ladder it holds.
    pub fn show_own(&mut self, table: &mut Table<'_>, pose: &ActorState, seconds: f32) {
        let step_seconds = self.easing.step_seconds;
        let faceted = self.facets.is_some();
        let Some(remote) = self.entries[..self.reach].iter_mut().flatten().find(|remote| remote.own) else { return };
        let Some(habitus) = self.habitus.of(remote.kind) else { return };
        let placed = remote.shown.is_none();
        let from = remote.shown.unwrap_or(remote.told);
        remote.hear_step(habitus, &from, pose, seconds, step_seconds, faceted);
        remote.shown = Some(*pose);
        remote.ladder = pose.ladder;
        // The handle is the table's own and the numbers are finite: the wire and the step made them.
        let _ = table.set_motion(remote.handle, remote.motion());
        if placed {
            // The first pose shown since it was put somewhere: it stands there as it faces, not turning to it.
            let _ = table.face_at_once(remote.handle);
        }
    }

    /// The player's own actor in the table, once the server has told of it and it has room there.
    pub fn own(&self) -> Option<MorkActorHandle> {
        self.made().find(|remote| remote.own).map(|remote| remote.handle)
    }

    /// The body drawn for the actor of slot `id`, as a scripted client tells one from another.
    #[cfg(any(test, feature = "test-inputs"))]
    pub fn body_of(&self, id: u16) -> Option<MorkActorHandle> {
        self.entries.get(usize::from(id)).copied().flatten().map(|remote| remote.handle)
    }

    /// Metres the player's own actor is drawn below where the server has it, seen from its eyes, as it rises up a
    /// step: the eye is lowered by as much. The lag the next `advance` places it by.
    pub fn own_step_lag(&self) -> f32 {
        self.made().find(|remote| remote.own).map_or(0.0, |remote| remote.step.metres)
    }

    /// The player's own actor plays a build of `kind` from its start, as judged for the input of
    /// sequence number `seq`.
    pub fn start_own_action(&mut self, table: &mut Table<'_>, kind: BuildKind, seq: u32) {
        if let Some(handle) = self.own() {
            // The handle is the table's own, and the start is a finite time.
            let _ = table.set_action(handle, Some(Action::playing(kind, 0.0)));
            self.own_build = Some(seq);
        }
    }

    /// The server said the build of `seq` landed: if it is the strike currently playing, let it play on.
    pub fn keep_own_action(&mut self, seq: u32) {
        if self.own_build == Some(seq) {
            self.own_build = None;
        }
    }

    /// The server said builds in `first..=last` did not take effect: if the own strike currently playing
    /// belongs to one of them, cut it short so it fades out.
    pub fn cut_own_action(&mut self, table: &mut Table<'_>, first: u32, last: u32) {
        if self.own_build.is_some_and(|seq| seq >= first && seq <= last) {
            self.own_build = None;
            if let Some(handle) = self.own() {
                // The handle is the table's own.
                let _ = table.cut_action(handle);
            }
        }
    }

    /// The server put the player's own actor somewhere or faced it, so that what the player was doing is of a place it
    /// has left: its build that plays from the click, waiting to be told whether it took effect, is dropped and
    /// its strike cut short, a step it was rising is let go, and its body faces as it is put, not turning from a ladder
    /// it held.
    pub fn reset_own(&mut self, table: &mut Table<'_>) {
        let striking = self.own_build.take().is_some();
        if let Some(remote) = self.own_remote() {
            remote.step = StepLag::default();
            remote.shown = None;
            remote.ladder = None;
            // The handle is the table's own, and the numbers are the wire's.
            let _ = table.set_motion(remote.handle, remote.motion());
            let _ = table.face_at_once(remote.handle);
            if striking {
                // The handle is the table's own.
                let _ = table.cut_action(remote.handle);
            }
        }
    }

    /// The entry of the actor `wire` tells of, made if it has none. `None` for one that is left
    /// undrawn: of a kind the client does not have, past the allowance, or with no room in the table.
    fn entry_for(&mut self, rigs: &Rigs<'_>, table: &mut Table<'_>, wire: &ActorWire, tick: u64) -> Option<usize> {
        let at = usize::from(wire.id);
        let held = *self.entries.get(at)?;
        if held.is_some_and(|held| held.is_the_actor_of(wire)) {
            return Some(at);
        }
        if let Some(held) = held {
            // The slot was let go and given to another, which words lost or reordered may have hidden.
            let _ = table.despawn(held.handle);
            self.entries[at] = None;
        }
        if self.entries[..self.reach].iter().flatten().count() >= self.allowance {
            return None;
        }
        let heading = heading_radians(wire.state.yaw);
        let handle = table.spawn(rigs, u32::from(wire.kind), u32::from(wire.id), wire.state.position, heading).ok()?;
        let (id, incarnation, kind) = (wire.id, wire.incarnation, wire.kind);
        let (told, step, shown, chasing, ladder) = (wire.state, StepLag::default(), None, wire.chasing, None);
        self.entries[at] = Some(Remote {
            id,
            incarnation,
            kind,
            handle,
            told,
            told_tick: tick,
            age: 0.0,
            carry: Carry::default(),
            carried: wire.state.position,
            in_turn: false,
            fall: Fall::from(&wire.state),
            followed: 0,
            own: false,
            step,
            shown,
            swung: None,
            chasing,
            ladder,
            ground_correction: 0.0,
            slope_drop: 0.0,
            under: Under::Unasked,
            looks_in: asking_moment(id, self.tick_length()),
        });
        self.reach = self.reach.max(at + 1);
        Some(at)
    }

    /// What `wire` tells of its actor, as of `tick`, in the `word` of whose it is. Returns the body of another's
    /// actor and where the word puts it at once, if it does, for the caller to put there.
    fn tell(
        &mut self,
        rigs: &Rigs<'_>,
        table: &mut Table<'_>,
        wire: &ActorWire,
        tick: u64,
        word: &Word,
    ) -> Option<(MorkActorHandle, MorkPosition)> {
        let at = self.entry_for(rigs, table, wire, tick)?;
        let (tick_seconds, step_seconds) = (self.tick_seconds, self.easing.step_seconds);
        let carry_seconds = self.carry_seconds();
        let remote = self.entries[at].as_mut().expect("`entry_for` made the entry");
        // Server ticks between this actor's own last word and this one, not the age of either's arrival: an actor
        // that is told rarely (every dozens of ticks, by the sender's refresh) moves the whole while.
        let elapsed = tick.saturating_sub(remote.told_tick);
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        let seconds = (elapsed as f64 * tick_seconds) as f32;
        let from = remote.told;
        let own = matches!(word, Word::Own);
        let (age, carry, fall) = match *word {
            Word::Own => (0.0, Carry::straight(&wire.state, carry_seconds), None),
            Word::Other { age, ladder, carry, fall } => {
                remote.ladder = ladder;
                (age, carry, fall)
            }
        };
        let mut put = None;
        let faceted = self.facets.is_some();
        // A word older than its carry stands at its end.
        let carried_for = age.min(carry_seconds);
        let goal = goal(&wire.state, &carry, carried_for, carry_seconds).unwrap_or(wire.state.position);
        let goal = fall.map_or(goal, |fall| fall.goal(goal));
        match (self.habitus.of(wire.kind), own) {
            // The climb was shown as the core predicted it, which the step lag follows (`show_own`).
            (Some(_), true) if remote.shown.is_some() => {}
            (Some(habitus), true) => remote.hear_step(habitus, &from, &wire.state, seconds, step_seconds, faceted),
            (Some(habitus), false) => {
                remote.step = StepLag::default();
                // Judged by the ticks between two words, not whether a turn was lost: two intervals apart is a
                // silence (a server that skips a period still numbers it, so punctual turns pass for one only when a
                // whole interval is skipped, and an actor newly on the floor can lose a sooner turn without hitting
                // this). Only the word that ends the gap is judged: after a late word, the punctual one is eased.
                let missed = elapsed >= 2 * self.floor_ticks;
                let far = missed
                    && table
                        .position_of(remote.handle)
                        .is_ok_and(|drawn| metres_between(&drawn, &goal) > self.easing.snap_metres);
                // No ticks have passed for an actor whose first word this is: it has no drawn place to ease from, and in
                // the air it has left where it was told since an old word was made.
                let first = elapsed == 0 && fall.is_some();
                if far || first || teleported(habitus, &from, &wire.state, seconds, elapsed.max(1), faceted) {
                    put = Some((remote.handle, goal));
                }
            }
            (None, _) => remote.step = StepLag::default(),
        }
        remote.told = wire.state;
        remote.told_tick = tick;
        remote.own = own;
        remote.chasing = wire.chasing;
        remote.age = carried_for;
        remote.carry = carry;
        remote.carried = goal;
        remote.in_turn = elapsed * 2 > self.floor_ticks;
        remote.fall = fall.unwrap_or(Fall::from(&wire.state));
        // The handle is the table's own and the numbers are finite: the wire decoded them.
        let _ = table.set_motion(remote.handle, remote.motion());
        if own {
            return put;
        }
        // A build whose age saturated is long past, and plays nothing; the word's own age is on it.
        let action = wire.last_deed.and_then(|last: LastDeed| {
            let Deed::Build(kind) = last.deed else { return None };
            Some(Action::playing(kind, f64::from(last.ticks()?) * tick_seconds + f64::from(age)))
        });
        let _ = table.set_action(remote.handle, action);
        // A swing is played once, from as far in as its age puts it; one whose age saturated is long past.
        if let Some(last @ LastDeed { deed: Deed::Bash, .. }) = wire.last_deed
            && let Some(ticks) = last.ticks()
            && let Some(bash) = self.hunt.bash(wire.kind)
        {
            let began = tick.saturating_sub(u64::from(ticks));
            if remote.swung != Some(began) {
                remote.swung = Some(began);
                let elapsed = f64::from(ticks) * tick_seconds + f64::from(age);
                // The handle is the table's own, and the content's wind-up and the age are finite.
                let _ = table.play_attack(remote.handle, bash.windup_s, elapsed);
            }
        }
        let _ = table.set_wielded(remote.handle, wire.wielded);
        put
    }

    /// Each actor drawn is drawn by the light its body stands in, as `light_of` gives it for an actor's id and
    /// incarnation, and by the slotless default while none is found.
    pub fn light(&self, table: &mut Table<'_>, light_of: impl Fn(u16, u8) -> Option<ActorLight>) {
        for remote in self.made() {
            let light =
                light_of(remote.id, remote.incarnation).map_or(MorkActorLight::slotless(), MorkActorLight::from);
            // The handle is the table's own, and a light found is within the levels.
            let _ = table.set_light(remote.handle, light);
        }
    }

    /// Blocks have been put down as often as `epoch` says. When that has moved, what has been walked ahead of the bodies
    /// is looked at again in the next frame. A block that goes leaves at most two ticks of the way out of date.
    pub fn placed_at(&mut self, epoch: u64) {
        self.placed |= std::mem::replace(&mut self.placed_epoch, epoch) != epoch;
    }

    /// How long a silent actor is carried on at its last velocity: until its next turn of the floor is due. Past that
    /// its word is lost, or the server or the actor gone, and walking on would only walk it away from where it is.
    fn carry_seconds(&self) -> f32 {
        #[allow(clippy::cast_precision_loss)] // a floor interval is a few dozen ticks
        let ticks = self.floor_ticks as f32;
        ticks * self.tick_length()
    }

    /// Seconds a tick of the server takes.
    fn tick_length(&self) -> f32 {
        #[allow(clippy::cast_possible_truncation)] // a fraction of a second
        let seconds = self.tick_seconds as f32;
        seconds
    }

    /// Eases every actor toward where its last word puts it now, along the way it carries it, over `dt` seconds; the
    /// player's own, when it is seen `from_its_eyes`, goes where the server last said, lagging below it by its step
    /// lag, as the eye does over it this frame, and the lag then falls by `dt`. Where the world `terrain` is held,
    /// another falling closes on where its word has it through that world (`Fall`), as that moves this frame.
    ///
    /// Another's body moves as its carry does, and closes what is left of its gap on the way: an actor told in turn
    /// over the time to its next word, one told more often as quickly as the content says.
    pub fn advance<S: RemoteTerrain>(
        &mut self,
        table: &mut Table<'_>,
        dt: f32,
        from_its_eyes: bool,
        terrain: Option<&S>,
    ) {
        if let Some(walk) = terrain.and_then(RemoteTerrain::walk_limit) {
            self.set_walk(Some(walk));
        }
        let placed = std::mem::take(&mut self.placed);
        let ease = 1.0 - (-self.easing.blend_per_second * dt).exp();
        let carry_seconds = self.carry_seconds();
        let tick = self.tick_length();
        let turn = 1.0 - self.easing.turn_left.powf(dt / carry_seconds);
        let fast_left = (-self.easing.blend_per_second * carry_seconds).exp();
        let rate = Rate::of(self.tick_hz, self.floor_ticks);
        let faceted = self.facets.is_some();
        self.carried = 0;
        for remote in self.entries[..self.reach].iter_mut().flatten() {
            // A frame that begins before the carry's end is carried whole, by a part of the way at most; a beginning
            // short of the end by what the frames' times are out by in adding up is at it.
            #[allow(clippy::cast_precision_loss)] // a handful of parts
            let (out_by, longest) = (PART_ROUNDING / STRIDES as f32, PARTS as f32 / STRIDES as f32);
            let was_age = remote.age;
            if remote.age < carry_seconds * (1.0 - out_by) {
                remote.age = (remote.age + dt).min(carry_seconds * longest);
            }
            if remote.own && from_its_eyes {
                advance_own_first_person(table, remote, dt);
                continue;
            }
            remote.step.advance(dt);
            // What is shown is the pose at the horizon already: it is not carried on by its velocity.
            let shown = remote.shown.map(|shown| shown.position);
            let ground = terrain.zip(self.habitus.of(remote.kind));
            let mut footing = ground.map(|ground| Footing::of(ground, self.facets.as_deref_mut(), remote.kind, rate));
            // Up to a tick before the carry comes there: none the body needs is missing.
            let early = asking_moment(remote.id, tick);
            // None is asked early past the carry's end, which only a frame across it goes beyond.
            let asked = (remote.age + early).min(carry_seconds.max(remote.age));
            if placed
                && let Some(footing) = footing.as_mut()
                && let Ok(body) = table.position_of(remote.handle)
            {
                let left = if remote.in_turn && !remote.own { self.easing.turn_left } else { fast_left };
                remote.carry.go_back(
                    footing,
                    &remote.told,
                    carry_seconds,
                    remote.told.position.to(&body),
                    was_age / carry_seconds,
                    left,
                );
            }
            remote.carry.walk_to(footing.as_mut(), &remote.told, carry_seconds, asked / carry_seconds);
            let falling = ground.filter(|_| !remote.own && airborne(&remote.told));
            let before = falling.map_or(remote.fall.at, |seen| {
                carry_on(self.facets.as_deref_mut(), remote, seen, dt, [carry_seconds, tick])
            });
            let Some(goal) = shown.or_else(|| goal(&remote.told, &remote.carry, remote.age, carry_seconds)) else {
                continue;
            };
            let goal = if falling.is_some() { remote.fall.goal(goal) } else { goal };
            let was = std::mem::replace(&mut remote.carried, goal);
            if remote.carry.stepped && remote.kind != self.habitus.player_kind() {
                let [x, _, z] = was.to(&goal);
                self.carried += u32::from(dt > 0.0 && x.hypot(z) >= SLOWEST_WALK_MPS * dt);
            }
            let Ok(here) = table.position_of(remote.handle) else { continue };
            // What is closed is the gap from where the carry had the body a frame ago; its move since is followed whole.
            let from = (!remote.own && shown.is_none()).then_some(was);
            let [x, y, z] = here.to(&from.unwrap_or(goal));
            let across = if remote.in_turn && !remote.own && !airborne(&remote.told) { turn } else { ease };
            // What a body is over its way down a slope goes with what it is behind on it, or it would sink into it.
            let up = if y > 0.0 || remote.carry.climbs([x, -y, z]) { across } else { ease };
            let mut by = [x * across, y * up, z * across];
            if let Some(from) = from {
                let [x, y, z] = from.to(&goal);
                // A step a walker takes up is eased, as its goal takes it all at once; a slope and a fall are followed.
                let y = if remote.told.mode.on_foot() && !remote.carry.climbs([x, y, z]) { y.min(0.0) } else { y };
                // The table's pump carries the body on by its velocity after this, so it is put that far short.
                let [vx, vy, vz] = remote.told.velocity.map(|speed| speed * dt);
                by = [by[0] + x - vx, by[1] + y - vy, by[2] + z - vz];
            }
            // A gap past the world's numbers cannot be eased: the actor goes there. A teleport was placed when heard.
            let mut next = here.moved(by).unwrap_or(goal);
            let ahead = remote.told.velocity.map(|speed| speed * dt);
            let mut footing = ground.map(|ground| Footing::of(ground, self.facets.as_deref_mut(), remote.kind, rate));
            if from.is_some() {
                next = remote.carry.held(footing.as_mut(), &remote.told, carry_seconds, [here, next], ahead);
            }
            let mut next = match falling {
                Some(_) => advance_airborne_remote(remote, faceted, before, [here, next], [dt, ease]),
                None => next,
            };
            if from.is_some()
                && remote.told.mode.on_foot()
                && let Some(footing) = footing.as_mut()
            {
                next = come_down(footing, [here, next, goal], ahead);
            }
            let _ = table.place(remote.handle, next);
            if let Some(on) = self.facets.as_deref_mut() {
                let moment = Moment { dt, tick, carry: carry_seconds, left: 1.0 - up };
                let seen = [here, next, goal];
                update_faceted_render_offset(&mut on.cells, remote, ground, from.is_some(), seen, ahead, moment);
                let _ = table.set_render_y_offset(remote.handle, remote.ground_correction - remote.slope_drop);
            }
        }
    }
}

/// Places the own actor from its first-person eyes with any slope render offset cleared.
fn advance_own_first_person(table: &mut Table<'_>, remote: &mut Remote, dt: f32) {
    // A lag that would take it out of the world's numbers, which a few steps' never does, is not drawn.
    let pose = remote.shown.unwrap_or(remote.told).position;
    let lagging = pose.moved([0.0, -remote.step.metres, 0.0]);
    let _ = table.place(remote.handle, lagging.unwrap_or(pose));
    remote.ground_correction = 0.0;
    remote.slope_drop = 0.0;
    let _ = table.set_render_y_offset(remote.handle, 0.0);
    remote.step.advance(dt);
}

/// Draws an airborne remote after its fall against authoritative ground (`ReplicaTerrain`), closing what it is off it by,
/// across and down, without passing under it. The gap is from `before`, where the ground as it is now has the fall a
/// frame ago, so that what a change of ground moves it by is eased out like the rest. Eases any prior faceted height
/// correction and slope drop out without jumping.
fn advance_airborne_remote(
    remote: &mut Remote,
    faceted: bool,
    before: MorkPosition,
    [here, next]: [MorkPosition; 2],
    [dt, ease]: [f32; 2],
) -> MorkPosition {
    let [gap_x, gap, gap_z] = before.to(&here);
    let gap_visual = gap + remote.ground_correction;
    let fell_y = before.to(&remote.fall.at)[1];
    let mut over = gap * (1.0 - ease);
    if gap < 0.0 {
        // Under the fall it never goes down, or what is left of the gap takes it through the floor.
        over = over.max((gap - fell_y).min(0.0));
    }
    if faceted {
        let mut over_visual = gap_visual * (1.0 - ease);
        if gap_visual < 0.0 {
            over_visual = over_visual.max((gap_visual - fell_y).min(0.0));
        }
        remote.ground_correction = over_visual - over;
        remote.slope_drop = ease_slope_drop(remote.slope_drop, 0.0, dt);
    }
    // The table's pump carries the body on by its velocity after this, so it is put that far short.
    let [vx, vy, vz] = remote.told.velocity.map(|speed| speed * dt);
    let left = [gap_x * (1.0 - ease) - vx, over - vy, gap_z * (1.0 - ease) - vz];
    match remote.fall.at.moved(left) {
        Some(drawn) if remote.fall.across => drawn,
        _ => at_height(next, remote.fall.at, over - vy),
    }
}

/// Updates `remote`'s separate faceted height correction and slope-lowering render offset for one
/// frame, sparing airborne remotes (already updated in the falling branch) and keeping carried
/// body boxes unchanged.
fn update_faceted_render_offset<S: RemoteTerrain>(
    cells: &mut facets::Cells,
    remote: &mut Remote,
    ground: Option<(&S, &MorkHabitus)>,
    walking_carry: bool,
    [here, next, goal]: [MorkPosition; 3],
    ahead: [f32; 3],
    moment: Moment,
) {
    let dt = moment.dt;
    if walking_carry
        && remote.told.mode.on_foot()
        && remote.told.grounded
        && let Some(ground) = ground
    {
        update_faceted_walker(cells, remote, ground, [here, next], ahead, moment);
        return;
    }
    remote.under = Under::Unasked;
    if remote.own {
        remote.ground_correction = 0.0;
        let own_state = remote.shown.unwrap_or(remote.told);
        let target_drop = if own_state.mode.on_foot()
            && own_state.grounded
            && let Some((terrain, habitus)) = ground
        {
            probe_faceted_walker(cells, habitus, terrain, goal, goal, TOLD_ANCHOR_SLACK_M, None)
                .map_or(0.0, |found| found.target_drop)
        } else {
            0.0
        };
        remote.slope_drop = ease_slope_drop(remote.slope_drop, target_drop, dt);
    } else if !airborne(&remote.told) && (remote.ground_correction != 0.0 || remote.slope_drop != 0.0) {
        let shown = next.moved(ahead).unwrap_or(next);
        let prev_box = here.moved([0.0, remote.ground_correction, 0.0]).unwrap_or(here);
        decay_ground_correction(remote, prev_box, shown, max_ground_speed(cells.limit()), dt);
        remote.slope_drop = ease_slope_drop(remote.slope_drop, 0.0, dt);
    }
}
