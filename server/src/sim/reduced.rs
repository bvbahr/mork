//! The reduced tier: what the sim does for a mob its full tier does not step. A mob that is in the air when its box
//! is not ready falls by the shared step, with no input, over the world's own ground, held by the sim or not, and
//! is this tier's until it lands. One that stands goes on standing.
//!
//! The full tier takes a mob back only once its place has passed a check against held ground: once its box is
//! ready, its body is to overlap nothing solid and something is to bear it. So is every mob that is new to the sim
//! or has landed. One that nothing bears falls; one with a block in its body stands, and is asked again.
//!
//! Falls and checks go through one round over the ids, under one allowance.
//!
//! The tier reads ground a voxel at a time, and its one bound is how many different voxels it reads, so that what it
//! does in a tick follows from the state alone. A voxel is the same from a held chunk, from an edited one and from
//! the generator, so where it was read from decides nothing.
//!
//! `TICK_READS` bounds what a tick reads of ground the tier cannot count on to be held. It does not bound a fall
//! or a check that reads past it: that one reads what it needs, however much that is, of held chunks alone, and is
//! the only mob served in its tick.

use std::cell::RefCell;

use mork_core::content::{MAX_BODY_METRES, MorkHabitus};
use mork_core::movement::{ActorState, Ladders, MorkMovementMode, MoveInput, Solids, overlaps_solid, rests_on, step};
use mork_core::world::VoxelPos;
use mork_core::world::block::Facing;
use mork_core::world::block::MorkBlockTable;
use mork_core::world::coords::{MAX_Y, MIN_Y, VOXEL_METRES};
use mork_core::world::store::ChunkStore;
use mork_core::world::voxel::Voxel;
use mork_core::world::worldgen::PointReader;

use super::Sim;
use crate::actors::{Actor, ActorHandle};
use crate::block::Shared;
use crate::mobs::{Allowance, Tier};
use crate::residency::Residency;

#[cfg(test)]
mod checks;
#[cfg(test)]
mod tests;

/// The most voxels the tier reads in a tick, but for a tick that serves a mob over held ground, which no count
/// bounds.
pub(crate) const TICK_READS: u32 = 500;
/// The most one mob's turn reads, a tick of its fall or a check, and what must be left of the tick's for a mob to
/// be served.
pub(crate) const SERVE_READS: u32 = 128;
/// The ticks the sim runs from a check a mob failed to the next.
pub(crate) const ASK_AGAIN_TICKS: u64 = 15;

/// The voxels a turn remembers having read are told apart by their place in a span of this many voxels, across and
/// up; two that share a place are read again, and counted again. A span is wider than the widest box lies on, so
/// that the voxels a box meets in a layer are each counted once.
const SPAN_ACROSS: usize = 16;
const SPAN_UP: usize = 16;
const REMEMBERED: usize = SPAN_ACROSS * SPAN_ACROSS * SPAN_UP;

const _: () = assert!(MAX_BODY_METRES / VOXEL_METRES + 1.0 < 16.0, "a box lies on fewer voxels than a span holds");

/// A voxel a turn has read.
#[derive(Clone, Copy)]
struct Read {
    turn: u64,
    at: VoxelPos,
    voxel: Voxel,
}

/// What the tier keeps between ticks and reads with.
pub(super) struct Reduced {
    /// The id the round goes on from: that of the first mob the last tick had no reads left for.
    next: u16,
    /// Which turn is being served; 0 is none, so that nothing is remembered from before the first.
    turn: u64,
    reader: PointReader,
    remembered: Box<[Option<Read>]>,
}

impl Reduced {
    pub(super) fn new(store: &ChunkStore) -> Self {
        Self {
            next: 0,
            turn: 0,
            reader: PointReader::new(*store.worldgen(), store.terrain_seed()),
            remembered: vec![None; REMEMBERED].into_boxed_slice(),
        }
    }

    pub(super) const fn bytes() -> usize {
        REMEMBERED * size_of::<Option<Read>>()
    }

    /// The world as a turn that may read `allowed` voxels sees it; with no allowance, the held chunks alone, as
    /// a full step sees them.
    fn ground<'a>(
        &'a mut self,
        residency: &'a Residency,
        store: &'a ChunkStore,
        table: &'a MorkBlockTable,
        allowed: Option<u32>,
    ) -> Ground<'a> {
        self.turn += 1;
        let turn = Turn {
            number: self.turn,
            reader: &mut self.reader,
            remembered: &mut self.remembered,
            allowed,
            read: 0,
            refused: false,
        };
        Ground { residency, store, table, turn: RefCell::new(turn) }
    }
}

struct Turn<'a> {
    number: u64,
    reader: &'a mut PointReader,
    remembered: &'a mut [Option<Read>],
    allowed: Option<u32>,
    read: u32,
    /// Whether a voxel was asked for past what the turn is allowed, so that what was made of it is not to be kept.
    refused: bool,
}

/// Where a voxel layer falls in a span of `span` layers, which repeats across the world.
fn place_of(layer: i32, span: usize) -> usize {
    let span = i32::try_from(span).expect("a span is a few voxels");
    usize::try_from(layer.rem_euclid(span)).expect("a remainder is not negative")
}

/// The world's ground, read a voxel at a time and counted. A voxel past the allowance is solid, which ends a sweep.
struct Ground<'a> {
    residency: &'a Residency,
    store: &'a ChunkStore,
    table: &'a MorkBlockTable,
    turn: RefCell<Turn<'a>>,
}

impl Ground<'_> {
    /// The voxel at `at`; `None` above and below the world, which is not read, past the allowance, and, for a
    /// turn with none, where no chunk is held.
    fn voxel(&self, at: [i32; 3]) -> Option<Voxel> {
        let [x, y, z] = at;
        if !(MIN_Y..MAX_Y).contains(&y) {
            return None;
        }
        let at = VoxelPos::new(x, y, z);
        let turn = &mut *self.turn.borrow_mut();
        let place =
            place_of(x, SPAN_ACROSS) + SPAN_ACROSS * (place_of(z, SPAN_ACROSS) + SPAN_ACROSS * place_of(y, SPAN_UP));
        if let Some(read) = turn.remembered[place].filter(|read| read.turn == turn.number && read.at == at) {
            return Some(read.voxel);
        }
        if turn.allowed == Some(turn.read) {
            turn.refused = true;
            return None;
        }
        let voxel = match self.residency.voxel(at) {
            Some(voxel) => voxel,
            None if turn.allowed.is_none() => return None,
            None => self
                .store
                .edited_voxel(at)
                .unwrap_or_else(|| Voxel::bare(turn.reader.block(at)).expect("worldgen places the palette's blocks")),
        };
        turn.read += 1;
        turn.remembered[place] = Some(Read { turn: turn.number, at, voxel });
        Some(voxel)
    }

    /// How many voxels the turn read, and whether it asked for more than it was allowed.
    fn end(self) -> (u32, bool) {
        let turn = self.turn.into_inner();
        (turn.read, turn.refused)
    }
}

impl Solids for Ground<'_> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        self.voxel(voxel).is_none_or(|voxel| self.table.solid(voxel.block()))
    }
}

impl Ladders for Ground<'_> {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.voxel(voxel).and_then(|voxel| self.table.ladder(voxel.block()))
    }
}

/// What the round's mobs did in a tick.
#[derive(Default)]
struct Served {
    reads: u32,
    held_reads: u32,
    falls: u64,
    fall_waits: u64,
    moved: u64,
    held_back: u64,
    longest_wait: u64,
}

impl Sim {
    /// Serves the mobs of the reduced tier that are due, falls and checks alike, in one round over the ids that goes
    /// on where the reads last ran out: a mob is served while the tick has its allowance left, and one that is not
    /// stays as it is, a faller where it is with its speed kept. One that reads past `SERVE_READS` is not taken, and
    /// is tried again as the only one served in a tick, with the whole of `TICK_READS`; one past that waits until the
    /// ground it reads is held, and takes a tick over that, alone too.
    pub(super) fn serve_reduced(&mut self, shared: &Shared) {
        let capacity = self.actors.capacity();
        let from = usize::from(self.reduced.next);
        let (mut left, mut served) = (TICK_READS, Served::default());
        let (mut stopped, mut any) = (None, false);
        for turn in 0..capacity {
            let id = u16::try_from((from + turn) % capacity).expect("actor id fits");
            let Some((handle, &actor)) = self.actors.occupant(id) else { continue };
            let Some(tier) = self.mobs.get(handle).map(|mob| mob.tier) else { continue };
            let (allowance, asked) = match tier {
                Tier::Full => continue,
                Tier::Standing { ask_at, .. } if ask_at > self.ran => continue,
                Tier::Standing { ask_at, allowance } => (allowance, Some(ask_at)),
                Tier::Falling(allowance) => (allowance, None),
            };
            // One whose ground is still to come holds nobody up. A check is due only once its ground is held.
            if asked.is_none()
                && allowance == Allowance::Held
                && self.not_stepped(actor.kind, &actor.state.position).is_some()
            {
                served.fall_waits += 1;
                continue;
            }
            let alone = allowance != Allowance::Turn;
            let needed = if alone { TICK_READS } else { SERVE_READS };
            if stopped.is_some() || left < needed || (alone && any) {
                stopped.get_or_insert(id);
                match asked {
                    Some(ask_at) => served.longest_wait = served.longest_wait.max(self.ran + 1 - ask_at),
                    None => served.fall_waits += 1,
                }
                continue;
            }
            any = true;
            let read = match asked {
                Some(ask_at) => self.check_mob(shared, handle, &actor, ask_at, allowance, &mut served),
                None => self.fall_mob(shared, handle, &actor, allowance, &mut served),
            };
            match allowance {
                Allowance::Turn => (served.reads, left) = (served.reads + read, left - read),
                Allowance::Alone => (served.reads, left) = (served.reads + read, 0),
                Allowance::Held => (served.held_reads, left) = (served.held_reads + read, 0),
            }
        }
        self.reduced.next = stopped.unwrap_or(self.reduced.next);
        shared.stats.reduced_served(
            u64::from(served.reads),
            u64::from(served.held_reads),
            served.falls,
            served.fall_waits,
        );
        shared.stats.reduced_checked(served.moved, served.held_back, served.longest_wait);
    }

    /// One tick of a falling mob's fall, within what `allowance` allows it; what it read. A fall that asks for more
    /// is not taken.
    fn fall_mob(
        &mut self,
        shared: &Shared,
        handle: ActorHandle,
        actor: &Actor,
        allowance: Allowance,
        served: &mut Served,
    ) -> u32 {
        let habitus =
            shared.options.habitus_table.of(actor.kind).expect("a mob is only spawned of a kind the content has");
        let input = no_input(&actor.state);
        let ground = self.reduced.ground(&self.residency, &self.store, &shared.options.blocks, reads_of(allowance));
        let stepped = step(habitus, self.step_seconds, &actor.state, input, &ground);
        let (read, refused) = ground.end();
        let after = if refused {
            Tier::Falling(more_than(allowance))
        } else if stepped.grounded {
            Tier::Standing { ask_at: self.ran + 1, allowance: Allowance::Turn }
        } else {
            // The next tick of a fall that waited for held ground may fit the allowance.
            Tier::Falling(if allowance == Allowance::Held { Allowance::Alone } else { Allowance::Turn })
        };
        self.mobs.get_mut(handle).expect("mob exists").tier = after;
        if !refused && let Some(actor) = self.actors.get_mut(handle) {
            actor.state = stepped;
            served.falls += 1;
        }
        read
    }

    /// The check of a mob that has been due it since the tick `ask_at`, within what `allowance` allows; what it read.
    /// It is the full tier's again where its body overlaps nothing solid and something bears it. One with a block in
    /// its body is asked again, and one that nothing bears falls. A check that asks for more reads decides nothing.
    fn check_mob(
        &mut self,
        shared: &Shared,
        handle: ActorHandle,
        actor: &Actor,
        ask_at: u64,
        allowance: Allowance,
        served: &mut Served,
    ) -> u32 {
        let habitus =
            shared.options.habitus_table.of(actor.kind).expect("a mob is only spawned of a kind the content has");
        let state = &actor.state;
        let ground = self.reduced.ground(&self.residency, &self.store, &shared.options.blocks, reads_of(allowance));
        let inside = overlaps_solid(habitus, &state.position, &ground);
        let borne = !inside && bears(habitus, self.step_seconds, state, &ground);
        let (read, refused) = ground.end();
        let mut waited = self.ran - ask_at;
        let after = if refused {
            waited += 1;
            Tier::Standing { ask_at, allowance: more_than(allowance) }
        } else if borne {
            served.moved += 1;
            Tier::Full
        } else {
            served.held_back += 1;
            if inside {
                Tier::Standing { ask_at: self.ran + ASK_AGAIN_TICKS, allowance }
            } else {
                Tier::Falling(Allowance::Turn)
            }
        };
        served.longest_wait = served.longest_wait.max(waited);
        self.mobs.get_mut(handle).expect("mob exists").tier = after;
        if matches!(after, Tier::Falling(_))
            && let Some(actor) = self.actors.get_mut(handle)
        {
            actor.state.grounded = false;
        }
        read
    }
}

/// What a turn with `allowance` may read; `None` for as much held ground as it needs.
fn reads_of(allowance: Allowance) -> Option<u32> {
    match allowance {
        Allowance::Turn => Some(SERVE_READS),
        Allowance::Alone => Some(TICK_READS),
        Allowance::Held => None,
    }
}

/// What a mob is tried with after `allowance` was too little for it.
fn more_than(allowance: Allowance) -> Allowance {
    if allowance == Allowance::Turn { Allowance::Alone } else { Allowance::Held }
}

/// The input of a body nothing steers, which looks on the way it did.
fn no_input(state: &ActorState) -> MoveInput {
    MoveInput { yaw: state.yaw, pitch: state.pitch, ..MoveInput::default() }
}

/// Whether something bears a body where `state` has it: ground under it, or for a climber the ladder a step of `dt`
/// seconds goes on holding it by. A flier hangs.
fn bears<S: Solids + Ladders>(habitus: &MorkHabitus, dt: f32, state: &ActorState, ground: &S) -> bool {
    let held = || step(habitus, dt, state, no_input(state), ground).mode == MorkMovementMode::Climb;
    match state.mode {
        MorkMovementMode::Walk => rests_on(habitus, &state.position, ground),
        MorkMovementMode::Climb => held() || rests_on(habitus, &state.position, ground),
        MorkMovementMode::Fly | MorkMovementMode::FlyThrough => true,
    }
}
