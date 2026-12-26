//! The players as the client draws them, its own among them: the server's last word on each, and
//! the actor in the table that shows it. The server tells of an actor at tick rate; between its
//! words the actor carries on at the velocity it was last told, and every frame it is eased toward
//! where that puts it, so that a step of the server is never seen as a jump. Its last build is
//! anchored alike: each word says how many ticks ago it took effect, and the table plays it on from
//! there by frame time until the next word. A mob's swing is anchored to the tick it began, which the age gives, and
//! started once: the words that tell it again would only make it jump. One told in the air on foot takes its height from where its word, carried
//! through the ground the client holds, has it (`carry_fallen`), or a word told just above the ground would draw it
//! under it until the next. Only that place is moved against the ground, and never the body: the body is where the
//! easing has it, which says nothing about where the actor could go.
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
//! one that missed a turn of the server's and is drawn far from where the word that ends the silence puts it, which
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
use mork_core::movement::{ActorState, Collider, Ladders, MorkMovementMode, Solids, heading_radians, ladder_seen};
use mork_core::predict::{Crowd, ReplicaTerrain, Terrain};
use mork_core::protocol::{ActorWire, ActorsHeader, Deed, LastDeed};
use mork_core::told::floor_interval;
use mork_core::world::ChunkPos;
use mork_core::world::block::Facing;
use mork_core::world::coords::VOXEL_METRES;
use mork_core::world::light::ActorLight;

use crate::told::ToldActor;

#[cfg(test)]
mod tests;

/// World terrain read by [`Remotes`] for climbing ladders and falling remote actors.
pub trait RemoteTerrain: Solids + Ladders + facets::Ground {
    /// Whether this world uses faceted ground (`MorkWorldgen::is_faceted`).
    fn is_faceted(&self) -> bool {
        false
    }
}

impl<C: Crowd> RemoteTerrain for ReplicaTerrain<'_, C> {
    fn is_faceted(&self) -> bool {
        Terrain::is_faceted(self)
    }
}

/// How the drawn actors follow the server's words, from the client's content.
#[derive(Clone, Copy)]
pub struct Easing {
    /// How quickly they close on where the server has them, in a second's fraction.
    blend_per_second: f32,
    /// How long a silent actor is carried on at its last velocity: past this the server is gone, or
    /// the actor, and walking on would only walk it through walls.
    carry_seconds: f32,
    /// How long the own actor seen from its eyes takes to rise up a step.
    step_seconds: f32,
    /// How far from its next word a silent actor may be drawn and still be eased there.
    snap_metres: f32,
}

impl Easing {
    pub fn new(easing: MorkRemoteEasing) -> Self {
        let MorkRemoteEasing { blend_per_s, carry_ms, step_ms, snap_m } = easing;
        // Small whole numbers of content, exact in an f32.
        #[allow(clippy::cast_precision_loss)]
        let seconds = |ms: u32| ms as f32 / MS_PER_SECOND as f32;
        #[allow(clippy::cast_precision_loss)]
        Self {
            blend_per_second: blend_per_s as f32,
            carry_seconds: seconds(carry_ms),
            step_seconds: seconds(step_ms),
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

/// Whether an actor told as `state` is in the air on foot, whose height alone the ground has a say in.
fn airborne(state: &ActorState) -> bool {
    state.mode == MorkMovementMode::Walk && !state.grounded
}

/// Carries `remote.fallen` on by `dt` seconds at the velocity last told, through the world `terrain` holds as the core
/// moves a step, for no longer than `limit` seconds from the word.
fn carry_fallen<S: Solids + Ladders>(remote: &mut Remote, habitus: &MorkHabitus, dt: f32, limit: f32, terrain: &S) {
    let step = dt.min(limit - remote.fallen_seconds).max(0.0);
    remote.fallen_seconds += step;
    let [x, y, z] = remote.told.velocity.map(|speed| speed * step);
    let from = remote.fallen;
    let collider = Collider::of(habitus, from.chunk, terrain);
    let mut offset = from.offset;
    collider.slide(&mut offset, 0, x);
    collider.slide(&mut offset, 2, z);
    collider.fall(&mut offset, y);
    let to = MorkPosition { chunk: from.chunk, offset: collider.carried(offset) };
    remote.fallen = to.moved([0.0; 3]).unwrap_or(from);
}

/// Carries `remote.fallen` on by `dt` seconds through faceted ground `terrain` using exact
/// `facets::Cells` X, Z, Y sweeps. Never falls back to cube collision: cold chunks return `None`
/// from `facets::Ground::chunk` and count as solid so falling remotes stop cleanly above unheld
/// ground instead of sinking through it.
fn carry_fallen_faceted<S: RemoteTerrain>(
    cells: &mut facets::Cells,
    remote: &mut Remote,
    habitus: &MorkHabitus,
    dt: f32,
    limit: f32,
    terrain: &S,
) {
    let step = dt.min(limit - remote.fallen_seconds).max(0.0);
    remote.fallen_seconds += step;
    if step == 0.0 {
        return;
    }
    let from = remote.fallen;
    if !from.is_valid() {
        return;
    }
    let delta_m = remote.told.velocity.map(|speed| speed * step);
    #[allow(clippy::cast_possible_truncation, reason = "small frame displacement clamped well within i32")]
    let units = |metres: f32| (f64::from(metres) * f64::from(facets::METRE)).round().clamp(-1e9, 1e9) as i32;
    let [dx, dy, dz] = delta_m.map(units);
    let mut feet = facets::feet_of(&from);
    let mut body = facets::BodyBox::new(habitus.radius, habitus.height).at(feet);
    let bounds = facets::Aabb {
        low: [
            body.low[0].saturating_add(dx.min(0)),
            body.low[1].saturating_add(dy.min(0)),
            body.low[2].saturating_add(dz.min(0)),
        ],
        high: [
            body.high[0].saturating_add(dx.max(0)),
            body.high[1].saturating_add(dy.max(0)),
            body.high[2].saturating_add(dz.max(0)),
        ],
    };
    let origin = ChunkPos::new(from.chunk[0], from.chunk[1], from.chunk[2]);
    if cells.gather(terrain, origin, &bounds).is_err() {
        return;
    }
    if dx != 0 {
        let s = cells.sweep(&body, facets::Axis::X, dx);
        feet[0] += s.moved;
        body = body.moved(facets::Axis::X, s.moved);
    }
    if dz != 0 {
        let s = cells.sweep(&body, facets::Axis::Z, dz);
        feet[2] += s.moved;
        body = body.moved(facets::Axis::Z, s.moved);
    }
    if dy != 0 {
        let s = cells.sweep(&body, facets::Axis::Y, dy);
        feet[1] += s.moved;
    }
    remote.fallen = facets::position_of(from.chunk, feet);
}

/// `body`, at `above` metres over the height of `of`: its place across is kept to the bit.
fn at_height(body: MorkPosition, of: MorkPosition, above: f32) -> MorkPosition {
    let Some(MorkPosition { chunk: [_, chunk, _], offset: [_, offset, _] }) = of.moved([0.0, above, 0.0]) else {
        return body;
    };
    MorkPosition { chunk: [body.chunk[0], chunk, body.chunk[2]], offset: [body.offset[0], offset, body.offset[2]] }
}

/// Where easing takes the body of an actor last told as `state`, `age` seconds ago: there, carried on at its velocity
/// for no longer than `carry_seconds`. `None` past the world's numbers.
fn goal(state: &ActorState, age: f32, carry_seconds: f32) -> Option<MorkPosition> {
    state.position.moved(state.velocity.map(|speed| speed * age.min(carry_seconds)))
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
    /// Where `told` has been carried to through the ground, for one told in the air on foot.
    fallen: MorkPosition,
    /// Seconds of `told` that `fallen` has been carried.
    fallen_seconds: f32,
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
}

/// Whose word `Remotes::tell` hears.
#[derive(Clone, Copy)]
enum Word {
    /// The player's own: its build is not heard, its step lag follows the move, and its ladder is the one shown.
    Own,
    /// Another's, `age` seconds old, climbing `ladder` as read around it.
    Other { age: f32, ladder: Option<Facing> },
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
    /// The floor interval of the server (`told::floor_interval`): how many ticks it issues between one turn of a
    /// member of the floor and the next.
    floor_ticks: u64,
    /// Actors of the frame being read that are yet to arrive.
    expecting: u8,
    /// Header of the frame being read (`tick` dates remote actors' build actions).
    heard: ActorsHeader,
    /// Sequence number of the own build currently swinging while awaiting its server outcome.
    own_build: Option<u32>,
    /// Whether this session's world uses faceted ground (`MorkWorldgen::is_faceted`).
    faceted: bool,
    /// Pre-allocated scratch for faceted `carry_fallen` sweeps; allocated once when `faceted` is enabled.
    cells: Option<Box<facets::Cells>>,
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
            floor_ticks: u64::from(floor_interval(tick_hz)),
            expecting: 0,
            heard: ActorsHeader::default(),
            own_build: None,
            faceted: false,
            cells: None,
        })
    }

    /// Configures faceted-ground handling for this session and pre-allocates `facets::Cells` once
    /// when `faceted` is true so `follow` and `advance` never allocate.
    pub fn set_faceted(&mut self, faceted: bool) {
        self.faceted = faceted;
        if faceted && self.cells.is_none() {
            self.cells = Some(Box::new(facets::Cells::new(facets::Limit::walk())));
        }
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
        self.tell(rigs, table, wire, self.heard.tick, Word::Own);
        Some(wire.state)
    }

    /// Draws the others as the told set `told` says, as of its `newest` tick: each actor in it, by the word of its
    /// tick; none that is not, which the server's silence or its departure has let go. The player's own is the frame's,
    /// and stays. An actor's word that is no newer than the one it is drawn by changes nothing. A climber's ladder is
    /// read from `terrain` as its word is heard, where a world is held, a falling actor's word is carried through it by
    /// the word's age, and a falling body put somewhere at once is put at the height that has it.
    pub fn follow<S: RemoteTerrain>(
        &mut self,
        rigs: &Rigs<'_>,
        table: &mut Table<'_>,
        told: &[ToldActor],
        newest: u64,
        own: u16,
        terrain: Option<&S>,
    ) {
        if let Some(terrain) = terrain
            && terrain.is_faceted()
        {
            self.set_faceted(true);
        }
        self.round += 1;
        let tick_seconds = self.tick_seconds;
        let limit = self.fall_limit();
        let faceted = self.faceted;
        for actor in told.iter().filter(|actor| actor.wire.id != own) {
            let wire = &actor.wire;
            let tick = newest - actor.silent;
            let held = self.entries.get(usize::from(wire.id)).copied().flatten();
            let newer = held.is_none_or(|held| !held.is_the_actor_of(wire) || tick > held.told_tick);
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
                let put = self.tell(rigs, table, wire, tick, Word::Other { age, ladder });
                let mut fallen = None;
                if let Some((terrain, habitus)) = seen
                    && airborne(&wire.state)
                    && let Some(Some(remote)) = self.entries.get_mut(usize::from(wire.id))
                {
                    if faceted {
                        let cells =
                            self.cells.get_or_insert_with(|| Box::new(facets::Cells::new(facets::Limit::walk())));
                        carry_fallen_faceted(cells, remote, habitus, age, limit, terrain);
                    } else {
                        carry_fallen(remote, habitus, age, limit, terrain);
                    }
                    fallen = Some(remote.fallen);
                }
                if let Some((handle, goal)) = put {
                    let goal = fallen.map_or(goal, |fallen| at_height(goal, fallen, 0.0));
                    // The handle is the table's own, and the position comes of the wire's finite numbers.
                    let _ = table.place(handle, goal);
                }
            }
            if let Some(Some(remote)) = self.entries.get_mut(usize::from(wire.id)) {
                remote.followed = self.round;
            }
        }
        let round = self.round;
        for slot in &mut self.entries[..self.reach] {
            if let Some(remote) = slot.filter(|remote| remote.followed != round && !remote.own) {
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
        let faceted = self.faceted;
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
            fallen: wire.state.position,
            fallen_seconds: 0.0,
            followed: 0,
            own: false,
            step,
            shown,
            swung: None,
            chasing,
            ladder,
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
        word: Word,
    ) -> Option<(MorkActorHandle, MorkPosition)> {
        let at = self.entry_for(rigs, table, wire, tick)?;
        let (tick_seconds, step_seconds) = (self.tick_seconds, self.easing.step_seconds);
        let remote = self.entries[at].as_mut().expect("`entry_for` made the entry");
        // Server ticks between this actor's own last word and this one, not the age of either's arrival: an actor
        // that is told rarely (every dozens of ticks, by the sender's refresh) moves the whole while.
        let elapsed = tick.saturating_sub(remote.told_tick);
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        let seconds = (elapsed as f64 * tick_seconds) as f32;
        let from = remote.told;
        let own = matches!(word, Word::Own);
        let age = match word {
            Word::Own => 0.0,
            Word::Other { age, ladder } => {
                remote.ladder = ladder;
                age
            }
        };
        let mut put = None;
        let faceted = self.faceted;
        match (self.habitus.of(wire.kind), own) {
            // The climb was shown as the core predicted it, which the step lag follows (`show_own`).
            (Some(_), true) if remote.shown.is_some() => {}
            (Some(habitus), true) => remote.hear_step(habitus, &from, &wire.state, seconds, step_seconds, faceted),
            (Some(habitus), false) => {
                remote.step = StepLag::default();
                // A turn of the floor's missed leaves two intervals between the words on either side of it. Words
                // carry the number of their period, and the server numbers a period it skips: punctual turns lie that
                // much farther apart, which passes for a missed one only when a whole interval is skipped. An actor
                // just moved to the floor may have its first turn sooner, and missing that one is not told apart.
                // Only the word that ends the gap is judged: after a late word, the punctual one is eased.
                let missed = elapsed >= 2 * self.floor_ticks;
                let goal = goal(&wire.state, age, self.easing.carry_seconds).unwrap_or(wire.state.position);
                let far = missed
                    && table
                        .position_of(remote.handle)
                        .is_ok_and(|drawn| metres_between(&drawn, &goal) > self.easing.snap_metres);
                if far || teleported(habitus, &from, &wire.state, seconds, elapsed.max(1), faceted) {
                    put = Some((remote.handle, goal));
                }
            }
            (None, _) => remote.step = StepLag::default(),
        }
        remote.told = wire.state;
        remote.told_tick = tick;
        remote.own = own;
        remote.chasing = wire.chasing;
        remote.age = age;
        remote.fallen = wire.state.position;
        remote.fallen_seconds = 0.0;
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

    /// How long after its word a falling actor is carried through the ground: as far as the drawing of one in no
    /// world ends up, its carry and then the run of the table's pump while the easing holds it back.
    fn fall_limit(&self) -> f32 {
        self.easing.carry_seconds + 1.0 / self.easing.blend_per_second
    }

    /// Eases every actor toward where its last word and its velocity put it now, over `dt` seconds; the player's
    /// own, when it is seen `from_its_eyes`, goes where the server last said, lagging below it by its step lag, as the
    /// eye does over it this frame, and the lag then falls by `dt`. Where the world `terrain` is held, the height of
    /// another falling closes on where its word has it through that world, as that moves this frame.
    pub fn advance<S: RemoteTerrain>(
        &mut self,
        table: &mut Table<'_>,
        dt: f32,
        from_its_eyes: bool,
        terrain: Option<&S>,
    ) {
        if let Some(terrain) = terrain
            && terrain.is_faceted()
        {
            self.set_faceted(true);
        }
        let ease = 1.0 - (-self.easing.blend_per_second * dt).exp();
        let carry_seconds = self.easing.carry_seconds;
        let limit = self.fall_limit();
        let faceted = self.faceted;
        for remote in self.entries[..self.reach].iter_mut().flatten() {
            remote.age = (remote.age + dt).min(carry_seconds);
            if remote.own && from_its_eyes {
                // A lag that would take it out of the world's numbers, which a few steps' never does, is not drawn.
                let pose = remote.shown.unwrap_or(remote.told).position;
                let lagging = pose.moved([0.0, -remote.step.metres, 0.0]);
                let _ = table.place(remote.handle, lagging.unwrap_or(pose));
                remote.step.advance(dt);
                continue;
            }
            remote.step.advance(dt);
            // What is shown is the pose at the horizon already: it is not carried on by its velocity.
            let shown = remote.shown.map(|shown| shown.position);
            let Some(goal) = shown.or_else(|| goal(&remote.told, remote.age, carry_seconds)) else { continue };
            let Ok(here) = table.position_of(remote.handle) else { continue };
            let gap = here.to(&goal);
            // A gap past the world's numbers cannot be eased: the actor goes there. A teleport was placed when heard.
            let next = here.moved(gap.map(|metres| metres * ease)).unwrap_or(goal);
            let next = match terrain.zip(self.habitus.of(remote.kind)) {
                Some((terrain, habitus)) if !remote.own && airborne(&remote.told) => {
                    let (before, gap) = (remote.fallen, remote.fallen.to(&here)[1]);
                    if faceted {
                        let cells =
                            self.cells.get_or_insert_with(|| Box::new(facets::Cells::new(facets::Limit::walk())));
                        carry_fallen_faceted(cells, remote, habitus, dt, limit, terrain);
                    } else {
                        carry_fallen(remote, habitus, dt, limit, terrain);
                    }
                    let mut over = gap * (1.0 - ease);
                    if gap < 0.0 {
                        // Under `fallen` it never goes down, or what is left of the gap takes it through the floor.
                        over = over.max((gap - before.to(&remote.fallen)[1]).min(0.0));
                    }
                    // The table's pump carries the body on by its velocity after this, so it is put that far short.
                    at_height(next, remote.fallen, over - remote.told.velocity[1] * dt)
                }
                _ => next,
            };
            let _ = table.place(remote.handle, next);
        }
    }
}
