//! The players as the client draws them, its own among them: the server's last word on each, and
//! the actor in the table that shows it. The server tells of an actor at tick rate; between its
//! words the actor carries on at the velocity it was last told, and every frame it is eased toward
//! where that puts it, so that a step of the server is never seen as a jump. Its last build is
//! anchored alike: each word says how many ticks ago it took effect, and the table plays it on from
//! there by frame time until the next word.
//!
//! The player's own actor is told alike, but for two things. Its build plays from the moment the
//! player asked for it (`start_own_action`), so the server's word on it is not heard, which would
//! play it again. Seen from its eyes, it stands each frame where the server last said, as the camera
//! over it does, neither eased nor carried on.
//!
//! The entries are made once, with the session, and never grow past the table's capacity.

use mork_core::actors::compose::Action;
use mork_core::actors::motion::Motion;
use mork_core::actors::rigs::Rigs;
use mork_core::actors::table::{MorkActorHandle, MorkActorLight, Table};
use mork_core::build::BuildKind;
use mork_core::content::{MS_PER_SECOND, MorkRemoteEasing};
use mork_core::movement::{ActorState, heading_radians};
use mork_core::protocol::{ActorWire, LastBuild};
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
}

impl Easing {
    pub fn new(easing: MorkRemoteEasing) -> Self {
        let MorkRemoteEasing { blend_per_s, carry_ms } = easing;
        // Small whole numbers of content, exact in an f32.
        #[allow(clippy::cast_precision_loss)]
        Self { blend_per_second: blend_per_s as f32, carry_seconds: carry_ms as f32 / MS_PER_SECOND as f32 }
    }
}

struct Remote {
    id: u16,
    incarnation: u8,
    kind: u8,
    handle: MorkActorHandle,
    told: ActorState,
    /// Seconds since `told`.
    age: f32,
    /// Whether the frame being read has named it.
    named: bool,
    /// Whether it is the player's own.
    own: bool,
}

impl Remote {
    /// Whether `wire` tells of the actor this entry shows, not of another that was given its id.
    const fn is_the_actor_of(&self, wire: &ActorWire) -> bool {
        self.incarnation == wire.incarnation && self.kind == wire.kind
    }
}

pub struct Remotes {
    entries: Vec<Remote>,
    easing: Easing,
    /// Seconds a tick of the server takes, which a build's age is told in.
    tick_seconds: f64,
    /// Actors of the frame being read that are yet to arrive.
    expecting: u8,
}

impl Remotes {
    /// Entries for `capacity` actors of a server ticking at `tick_hz`.
    pub fn new(capacity: usize, easing: Easing, tick_hz: u32) -> Self {
        Self { entries: Vec::with_capacity(capacity), easing, tick_seconds: 1.0 / f64::from(tick_hz), expecting: 0 }
    }

    /// A frame of `count` actors begins; they follow one by one.
    pub fn begin_frame(&mut self, table: &mut Table<'_>, count: u8) {
        self.expecting = count;
        for remote in &mut self.entries {
            remote.named = false;
        }
        if count == 0 {
            self.end_frame(table);
        }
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

    /// The player's own actor in the table, once the server has told of it and it has room there.
    pub fn own(&self) -> Option<MorkActorHandle> {
        self.entries.iter().find(|remote| remote.own).map(|remote| remote.handle)
    }

    /// The player's own actor plays a build of `kind` from its start, as the player asks for it.
    pub fn start_own_action(&self, table: &mut Table<'_>, kind: BuildKind) {
        if let Some(handle) = self.own() {
            // The handle is the table's own, and the start is a finite time.
            let _ = table.set_action(handle, Some(Action { kind, seconds: 0.0 }));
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
        let told = wire.state;
        self.entries.push(Remote { id, incarnation, kind, handle, told, age: 0.0, named: true, own: false });
        Some(self.entries.len() - 1)
    }

    /// What `wire` tells of its actor, which is the player's own when `own` says so: its build is not heard.
    fn tell(&mut self, rigs: &Rigs<'_>, table: &mut Table<'_>, wire: &ActorWire, own: bool) {
        let Some(at) = self.entry_for(rigs, table, wire) else { return };
        let remote = &mut self.entries[at];
        remote.told = wire.state;
        remote.age = 0.0;
        remote.named = true;
        remote.own = own;
        let motion = Motion::from_state(&wire.state);
        // The handle is the table's own and the numbers are finite: the wire decoded them.
        let _ = table.set_motion(remote.handle, motion);
        if own {
            return;
        }
        // A build whose age saturated is long past, and plays nothing.
        let action = wire.last_build.and_then(|last: LastBuild| {
            Some(Action { kind: last.kind, seconds: f64::from(last.ticks()?) * self.tick_seconds })
        });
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
    /// own, when it is seen `from_its_eyes`, goes where the server last said.
    pub fn advance(&mut self, table: &mut Table<'_>, dt: f32, from_its_eyes: bool) {
        let ease = 1.0 - (-self.easing.blend_per_second * dt).exp();
        for remote in &mut self.entries {
            remote.age = (remote.age + dt).min(self.easing.carry_seconds);
            if remote.own && from_its_eyes {
                let _ = table.place(remote.handle, remote.told.position);
                continue;
            }
            let ahead = remote.told.velocity.map(|speed| speed * remote.age);
            let Some(goal) = remote.told.position.moved(ahead) else { continue };
            let Ok(here) = table.position_of(remote.handle) else { continue };
            let gap = here.to(&goal);
            // A gap too long to ease, or to take a step across, is a teleport: the actor goes there.
            let next = here.moved(gap.map(|metres| metres * ease)).unwrap_or(goal);
            let _ = table.place(remote.handle, next);
        }
    }
}
