//! The players as the client draws them, its own among them: the server's last word on each, and
//! the actor in the table that shows it. The server tells of an actor at tick rate; between its
//! words the actor carries on at the velocity it was last told, and every frame it is eased toward
//! where that puts it, so that a step of the server is never seen as a jump. Its last build is
//! anchored alike: each word says how many ticks ago it took effect, and the table plays it on from
//! there by frame time until the next word.
//!
//! The player's own actor is told alike, but for two things. Its build plays from the moment the
//! player asked for it (`start_own_action`), so the server's word on it is not heard, which would
//! play it again; once the server's word shows the build did not take effect, the strike is cut
//! short, as the others, who never see it, would have it (`hear_own_build`). Seen from its eyes, it
//! stands each frame where the server last said, as the camera over it does, neither eased nor
//! carried on, but for a step up: the sim lifts a walker up a step at once (D-4DJW22T654YXHX4K),
//! which would jolt the view, so the own actor and the eye with it are drawn lagging below it and
//! rise to it over the content's time (`StepLag`). The others' easing smooths their steps already.
//!
//! The entries are made once, with the session, and never grow past the table's capacity.

use mork_core::actors::compose::Action;
use mork_core::actors::motion::Motion;
use mork_core::actors::rigs::Rigs;
use mork_core::actors::table::{MorkActorHandle, MorkActorLight, Table};
use mork_core::build::BuildKind;
use mork_core::content::{MS_PER_SECOND, MorkHabitus, MorkHabitusTable, MorkRemoteEasing};
use mork_core::movement::{ActorState, heading_radians};
use mork_core::protocol::{ActorWire, ActorsHeader, LastBuild};
use mork_core::world::light::ActorLight;

#[cfg(test)]
mod tests;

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
}

impl Easing {
    pub fn new(easing: MorkRemoteEasing) -> Self {
        let MorkRemoteEasing { blend_per_s, carry_ms, step_ms } = easing;
        // Small whole numbers of content, exact in an f32.
        #[allow(clippy::cast_precision_loss)]
        let seconds = |ms: u32| ms as f32 / MS_PER_SECOND as f32;
        #[allow(clippy::cast_precision_loss)]
        Self { blend_per_second: blend_per_s as f32, carry_seconds: seconds(carry_ms), step_seconds: seconds(step_ms) }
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
    /// Whether the frame being read has named it.
    named: bool,
    /// Whether it is the player's own.
    own: bool,
    /// How far below `told` it is drawn from its eyes, if it is the player's own.
    step: StepLag,
    /// Where the player's own is shown once the core predicts it (`Remotes::show_own`); `told` until then. The step
    /// lag follows this pose, not the server's word, which comes after the climb was shown.
    shown: Option<ActorState>,
}

impl Remote {
    /// Whether `wire` tells of the actor this entry shows, not of another that was given its id.
    const fn is_the_actor_of(&self, wire: &ActorWire) -> bool {
        self.incarnation == wire.incarnation && self.kind == wire.kind
    }

    /// Hears the own actor, of `habitus`, move from `from` to `to` `seconds` after it was there, which the step lag
    /// follows: a step up it walked, on the ground at both ends, no higher than its step and no farther across than
    /// it moves, lags by the rise, for `step_seconds`; a move it could not have made, farther across or higher up
    /// from the ground at once, is a teleport, and ends the lag; any other, a walk, a jump, a flight or a fall,
    /// leaves it as it is, so the view moves with the actor. How far it moves is its kind's fastest, its flight's
    /// when it has one, whatever its mode: a flier that lands coasts at its flight's speed until the air slows it.
    fn hear_step(
        &mut self,
        habitus: &MorkHabitus,
        from: &ActorState,
        to: &ActorState,
        seconds: f32,
        step_seconds: f32,
    ) {
        let [x, rise, z] = from.position.to(&to.position);
        let fastest = habitus.flight().map_or(habitus.walk_speed, |flight| flight.speed.max(habitus.walk_speed));
        let moved = x.hypot(z) <= fastest * seconds + MOVE_ROUNDING_METRES;
        let grounded = from.grounded && to.grounded;
        if !moved || (grounded && rise > habitus.step_height) {
            self.step = StepLag::default();
        } else if grounded && rise > 0.0 {
            self.step = StepLag { metres: self.step.metres + rise, seconds_left: step_seconds };
        }
    }
}

/// The player's own build that plays from the click, while the server is yet to say whether it took effect: the
/// sequence number of the input that carries it, and the tick that input was stamped for.
#[derive(Clone, Copy)]
struct OwnBuild {
    seq: u32,
    tick: u64,
}

pub struct Remotes {
    entries: Vec<Remote>,
    easing: Easing,
    /// How each kind walks and flies, which tells a step up from a teleport.
    habitus: MorkHabitusTable,
    /// Seconds a tick of the server takes, which a build's age is told in.
    tick_seconds: f64,
    /// Actors of the frame being read that are yet to arrive.
    expecting: u8,
    /// What the frame being read says of the client's inputs.
    heard: ActorsHeader,
    own_build: Option<OwnBuild>,
}

impl Remotes {
    /// Entries for `capacity` actors, of the kinds `habitus` tells, from a server ticking at `tick_hz`.
    pub fn new(capacity: usize, easing: Easing, habitus: &MorkHabitusTable, tick_hz: u32) -> Self {
        Self {
            entries: Vec::with_capacity(capacity),
            easing,
            habitus: *habitus,
            tick_seconds: 1.0 / f64::from(tick_hz),
            expecting: 0,
            heard: ActorsHeader::default(),
            own_build: None,
        }
    }

    /// A frame of `count` actors begins, saying `header` of the client's inputs; they follow one by one.
    pub fn begin_frame(&mut self, table: &mut Table<'_>, header: ActorsHeader, count: u8) {
        self.expecting = count;
        self.heard = header;
        for remote in &mut self.entries {
            remote.named = false;
        }
        if count == 0 {
            self.end_frame(table);
        }
    }

    /// Whether the frame under way has an actor yet to come: one past its count is ignored (`on_actor`).
    pub const fn awaits_actor(&self) -> bool {
        self.expecting > 0
    }

    /// One actor of the frame, the player's own being `own`: its state is returned, and it is drawn as the others.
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
        let own = wire.id == own;
        self.tell(rigs, table, wire, own);
        if self.expecting == 0 {
            self.end_frame(table);
        }
        own.then_some(wire.state)
    }

    /// The player's own actor is shown at `pose`, which `seconds` have passed since the last shown: the core's
    /// prediction of where the server has it by the tick it is stamped for, or the server's word where it
    /// cannot. The step lag follows it (`Remote::hear_step`), so that a climb is lagged once, as it is shown.
    pub fn show_own(&mut self, pose: &ActorState, seconds: f32) {
        let step_seconds = self.easing.step_seconds;
        let Some(remote) = self.entries.iter_mut().find(|remote| remote.own) else { return };
        let Some(habitus) = self.habitus.of(remote.kind) else { return };
        let from = remote.shown.unwrap_or(remote.told);
        remote.hear_step(habitus, &from, pose, seconds, step_seconds);
        remote.shown = Some(*pose);
    }

    /// The player's own actor in the table, once the server has told of it and it has room there.
    pub fn own(&self) -> Option<MorkActorHandle> {
        self.entries.iter().find(|remote| remote.own).map(|remote| remote.handle)
    }

    /// Metres the player's own actor is drawn below where the server has it, seen from its eyes, as it rises up a
    /// step: the eye is lowered by as much. The lag the next `advance` places it by.
    pub fn own_step_lag(&self) -> f32 {
        self.entries.iter().find(|remote| remote.own).map_or(0.0, |remote| remote.step.metres)
    }

    /// The player's own actor plays a build of `kind` from its start, as the player asks for it in the input of
    /// sequence number `seq`, stamped for `tick`.
    pub fn start_own_action(&mut self, table: &mut Table<'_>, kind: BuildKind, seq: u32, tick: u64) {
        if let Some(handle) = self.own() {
            // The handle is the table's own, and the start is a finite time.
            let _ = table.set_action(handle, Some(Action::playing(kind, 0.0)));
            self.own_build = Some(OwnBuild { seq, tick });
        }
    }

    /// The server put the player's own actor somewhere or faced it, so that what the player was doing is of a place it
    /// has left: its build that plays from the click, waiting to be told whether it took effect, is dropped and
    /// its strike cut short, and a step it was rising is let go.
    pub fn reset_own(&mut self, table: &mut Table<'_>) {
        let striking = self.own_build.take().is_some();
        if let Some(remote) = self.entries.iter_mut().find(|remote| remote.own) {
            remote.step = StepLag::default();
            remote.shown = None;
            if striking {
                // The handle is the table's own.
                let _ = table.cut_action(remote.handle);
            }
        }
    }

    /// Hears in the frame being read, whose word on the own actor `handle` says its last build is `last_build`,
    /// whether the own build that plays from the click took effect. It did if the last build landed no earlier than
    /// the tick its input was stamped for, as an input applies at that tick or, late, after it; it did not if the
    /// input was applied or refused without that: the rules denied the build, or the sim dropped it while it waited
    /// on its chunks. Then the strike is cut short, so that the player sees no more of a build than the others, who
    /// are told of none. Only the newest build is followed, a click restarting the strike: of two sent close
    /// together, an earlier one landing late can stand for the newer.
    fn hear_own_build(&mut self, table: &mut Table<'_>, handle: MorkActorHandle, last_build: Option<LastBuild>) {
        let Some(build) = self.own_build else { return };
        let ActorsHeader { tick, applied_seq, refused_seq, .. } = self.heard;
        let landed = last_build
            .and_then(LastBuild::ticks)
            .and_then(|age| tick.checked_sub(u64::from(age)))
            .is_some_and(|landed| landed >= build.tick);
        if landed {
            self.own_build = None;
        } else if applied_seq >= build.seq || refused_seq == build.seq {
            // The handle is the table's own.
            let _ = table.cut_action(handle);
            self.own_build = None;
        }
    }

    /// The entry of the actor `wire` tells of, made if it has none. `None` for one that is left
    /// undrawn: of a kind the client does not have, or with no room in the table.
    fn entry_for(&mut self, rigs: &Rigs<'_>, table: &mut Table<'_>, wire: &ActorWire) -> Option<usize> {
        let at = self.entries.iter().position(|remote| remote.id == wire.id);
        if let Some(at) = at {
            if self.entries[at].is_the_actor_of(wire) {
                return Some(at);
            }
            // The id was let go and given to another, which a lost frame may have hidden.
            let _ = table.despawn(self.entries.swap_remove(at).handle);
        }
        let heading = heading_radians(wire.state.yaw);
        let handle = table.spawn(rigs, u32::from(wire.kind), u32::from(wire.id), wire.state.position, heading).ok()?;
        let (id, incarnation, kind) = (wire.id, wire.incarnation, wire.kind);
        let (told, told_tick, step) = (wire.state, self.heard.tick, StepLag::default());
        let shown = None;
        let entry =
            Remote { id, incarnation, kind, handle, told, told_tick, age: 0.0, named: true, own: false, step, shown };
        self.entries.push(entry);
        Some(self.entries.len() - 1)
    }

    /// What `wire` tells of its actor, which is the player's own when `own` says so: its build is not heard, and its
    /// step lag follows the move.
    fn tell(&mut self, rigs: &Rigs<'_>, table: &mut Table<'_>, wire: &ActorWire, own: bool) {
        let Some(at) = self.entry_for(rigs, table, wire) else { return };
        let (tick, tick_seconds, step_seconds) = (self.heard.tick, self.tick_seconds, self.easing.step_seconds);
        let remote = &mut self.entries[at];
        match self.habitus.of(wire.kind).filter(|_| own) {
            // The climb was shown as the core predicted it, which the step lag follows (`show_own`).
            Some(_) if remote.shown.is_some() => {}
            Some(habitus) => {
                // Ticks between two words the client heard, a few at most.
                #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
                let seconds = (tick.saturating_sub(remote.told_tick) as f64 * tick_seconds) as f32;
                let from = remote.told;
                remote.hear_step(habitus, &from, &wire.state, seconds, step_seconds);
            }
            None => remote.step = StepLag::default(),
        }
        remote.told = wire.state;
        remote.told_tick = tick;
        remote.age = 0.0;
        remote.named = true;
        remote.own = own;
        let motion = Motion { chasing: wire.chasing, ..Motion::from_state(&wire.state) };
        // The handle is the table's own and the numbers are finite: the wire decoded them.
        let _ = table.set_motion(remote.handle, motion);
        if own {
            let handle = remote.handle;
            self.hear_own_build(table, handle, wire.last_build);
            return;
        }
        // A build whose age saturated is long past, and plays nothing.
        let action = wire
            .last_build
            .and_then(|last: LastBuild| Some(Action::playing(last.kind, f64::from(last.ticks()?) * self.tick_seconds)));
        let _ = table.set_action(remote.handle, action);
        let _ = table.set_wielded(remote.handle, wire.wielded);
    }

    /// An actor the frame did not name has left the player's interest or the world.
    fn end_frame(&mut self, table: &mut Table<'_>) {
        self.entries.retain(|remote| {
            if !remote.named {
                let _ = table.despawn(remote.handle);
            }
            remote.named
        });
    }

    /// Each actor drawn is drawn by the light its body stands in, as `light_of` gives it for an actor's id and
    /// incarnation, and by the slotless default while none is found.
    pub fn light(&self, table: &mut Table<'_>, light_of: impl Fn(u16, u8) -> Option<ActorLight>) {
        for remote in &self.entries {
            let light =
                light_of(remote.id, remote.incarnation).map_or(MorkActorLight::slotless(), MorkActorLight::from);
            // The handle is the table's own, and a light found is within the levels.
            let _ = table.set_light(remote.handle, light);
        }
    }

    /// Eases every actor toward where its last word and its velocity put it now, over `dt` seconds; the player's
    /// own, when it is seen `from_its_eyes`, goes where the server last said, lagging below it by its step lag, as the
    /// eye does over it this frame, and the lag then falls by `dt`.
    pub fn advance(&mut self, table: &mut Table<'_>, dt: f32, from_its_eyes: bool) {
        let ease = 1.0 - (-self.easing.blend_per_second * dt).exp();
        for remote in &mut self.entries {
            remote.age = (remote.age + dt).min(self.easing.carry_seconds);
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
            let ahead =
                if remote.shown.is_some() { [0.0; 3] } else { remote.told.velocity.map(|speed| speed * remote.age) };
            let goal_from = remote.shown.unwrap_or(remote.told).position;
            let Some(goal) = goal_from.moved(ahead) else { continue };
            let Ok(here) = table.position_of(remote.handle) else { continue };
            let gap = here.to(&goal);
            // A gap too long to ease, or to take a step across, is a teleport: the actor goes there.
            let next = here.moved(gap.map(|metres| metres * ease)).unwrap_or(goal);
            let _ = table.place(remote.handle, next);
        }
    }
}
