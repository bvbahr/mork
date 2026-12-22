//! What the server held after each tick, kept for a test that scores what a client showed against it: a client is
//! told none of it whole, and whom a zombie hunts not at all. Built by the `tap` feature alone, which no release
//! build of the server turns on.

use std::sync::PoisonError;

use mork_core::movement::ActorState;

use super::{Seat, Sim};
use crate::block::Shared;

/// What one client's sender holds an actor of its told set, or one leaving it, as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Held {
    Every,
    Floor,
    Departing,
}

#[derive(Clone, Copy, Debug)]
pub struct TappedActor {
    pub id: u16,
    pub incarnation: u8,
    pub mob: bool,
    pub state: ActorState,
    /// The id of the actor a mob hunts.
    pub hunts: Option<u16>,
}

#[derive(Clone, Copy, Debug)]
pub struct TappedHold {
    /// The id of the actor of the client whose sender it is.
    pub viewer: u16,
    pub id: u16,
    pub held: Held,
}

/// One tick the server ran.
#[derive(Clone, Copy, Debug)]
pub struct TappedTick<'a> {
    pub tick: u64,
    pub actors: &'a [TappedActor],
    pub holds: &'a [TappedHold],
}

/// The ticks recorded, in order, in room taken when it was asked for, so that recording allocates nothing on the
/// sim's thread.
#[derive(Debug)]
pub struct Tap {
    /// Each tick, with where its actors and its holds end.
    ticks: Vec<(u64, usize, usize)>,
    actors: Vec<TappedActor>,
    holds: Vec<TappedHold>,
    full: bool,
}

impl Tap {
    pub(crate) fn with_room(ticks: usize, actors: usize, viewers: usize) -> Self {
        Self {
            ticks: Vec::with_capacity(ticks),
            actors: Vec::with_capacity(ticks * actors),
            holds: Vec::with_capacity(ticks * viewers * actors),
            full: false,
        }
    }

    /// Whether the room ran out, so that the ticks end before the server's did.
    pub fn full(&self) -> bool {
        self.full
    }

    pub fn ticks(&self) -> impl Iterator<Item = TappedTick<'_>> {
        let mut from = (0, 0);
        self.ticks.iter().map(move |&(tick, actors, holds)| {
            let (actors_from, holds_from) = std::mem::replace(&mut from, (actors, holds));
            TappedTick { tick, actors: &self.actors[actors_from..actors], holds: &self.holds[holds_from..holds] }
        })
    }
}

impl Sim {
    /// Records the world as tick `tick` left it, and how each client's sender holds it after telling it.
    pub(super) fn tap(&self, shared: &Shared, tick: u64) {
        let mut tap = shared.tap.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(tap) = tap.as_mut() else { return };
        let room = tap.actors.capacity() - tap.actors.len();
        if tap.full || tap.ticks.len() == tap.ticks.capacity() || room < self.actors.capacity() {
            tap.full = true;
            return;
        }
        for (handle, actor) in self.actors.iter() {
            let hunts = self.mobs.get(handle).and_then(|mob| mob.target).map(|target| target.handle.id);
            tap.actors.push(TappedActor {
                id: handle.id,
                incarnation: handle.incarnation(),
                mob: self.mobs.is_mob(handle.id),
                state: actor.state,
                hunts,
            });
        }
        for client in self.clients.iter().filter(|client| client.seat == Seat::Occupied) {
            let Some(viewer) = client.actor else { continue };
            for (id, held) in client.sender.held() {
                if tap.holds.len() == tap.holds.capacity() {
                    tap.full = true;
                    break;
                }
                tap.holds.push(TappedHold { viewer: viewer.id, id, held });
            }
        }
        tap.ticks.push((tick, tap.actors.len(), tap.holds.len()));
    }
}
