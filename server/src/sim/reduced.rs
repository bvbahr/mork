//! The reduced tier: what the sim does for a mob its full tier does not step. A mob that is in the air when its box
//! is not ready falls by the shared step, with no input, over the world's own ground, held by the sim or not, and
//! is this tier's until it lands. One that stands goes on standing.
//!
//! The tier reads ground a voxel at a time, and its one bound is how many different voxels it reads, so that what it
//! does in a tick follows from the state alone. A voxel is the same from a held chunk, from an edited one and from
//! the generator, so where it was read from decides nothing.
//!
//! `TICK_READS` bounds what a tick reads of ground the tier cannot count on to be held. It does not bound a fall
//! that reads past it and so waits for held ground: that one reads what a full step would, however much that is, of
//! held chunks alone, and is the only mob served in its tick.

use std::cell::RefCell;

use mork_core::content::MAX_BODY_METRES;
use mork_core::movement::{Ladders, MoveInput, Solids, step};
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
use crate::mobs::Fall;
use crate::residency::Residency;

#[cfg(test)]
mod tests;

/// The most voxels the tier reads in a tick, but for a tick that serves a fall over held ground, which no count
/// bounds.
pub(crate) const TICK_READS: u32 = 500;
/// The most one mob's fall of one tick reads, and what must be left of the tick's for a mob to be served.
pub(crate) const SERVE_READS: u32 = 128;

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

impl Sim {
    /// Steps the falling mobs, in one round over the ids that goes on where the reads last ran out: a mob is served
    /// while the tick has its allowance left, and one that is not stays where it is, its speed kept. A fall that
    /// reads past `SERVE_READS` is not taken, and is tried again as the only one served in a tick, with the whole of
    /// `TICK_READS`; one past that waits until the ground it reads is held, and takes a tick over that, alone too,
    /// before it is tried within the allowance again.
    pub(super) fn fall_mobs(&mut self, shared: &Shared) {
        let capacity = self.actors.capacity();
        let from = usize::from(self.reduced.next);
        let (mut left, mut reads, mut held_reads, mut falls, mut waits) = (TICK_READS, 0, 0, 0, 0);
        let (mut stopped, mut served) = (None, false);
        for turn in 0..capacity {
            let id = u16::try_from((from + turn) % capacity).expect("actor id fits");
            let Some((handle, &actor)) = self.actors.occupant(id) else { continue };
            let Some(fall) = self.mobs.get(handle).and_then(|mob| mob.fall) else { continue };
            // One whose ground is still to come holds nobody up.
            if fall == Fall::Held && self.not_stepped(actor.kind, &actor.state.position).is_some() {
                waits += 1;
                continue;
            }
            let alone = fall != Fall::Due;
            let needed = if alone { TICK_READS } else { SERVE_READS };
            if stopped.is_some() || left < needed || (alone && served) {
                stopped.get_or_insert(id);
                waits += 1;
                continue;
            }
            served = true;
            let (read, taken) = self.fall_mob(shared, handle, &actor, fall);
            falls += u64::from(taken);
            match fall {
                Fall::Due => (reads, left) = (reads + read, left - read),
                Fall::Alone => (reads, left) = (reads + read, 0),
                Fall::Held => (held_reads, left) = (held_reads + read, 0),
            }
        }
        self.reduced.next = stopped.unwrap_or(self.reduced.next);
        shared.stats.reduced_served(u64::from(reads), u64::from(held_reads), falls, waits);
    }

    /// One tick of a falling mob's fall, within what `fall` allows it; what it read and whether the fall was
    /// taken.
    fn fall_mob(&mut self, shared: &Shared, handle: ActorHandle, actor: &Actor, fall: Fall) -> (u32, bool) {
        let allowed = match fall {
            Fall::Due => Some(SERVE_READS),
            Fall::Alone => Some(TICK_READS),
            Fall::Held => None,
        };
        let habitus =
            shared.options.habitus_table.of(actor.kind).expect("a mob is only spawned of a kind the content has");
        let input = MoveInput { yaw: actor.state.yaw, pitch: actor.state.pitch, ..MoveInput::default() };
        let ground = self.reduced.ground(&self.residency, &self.store, &shared.options.blocks, allowed);
        let stepped = step(habitus, self.step_seconds, &actor.state, input, &ground);
        let (read, refused) = ground.end();
        let after = if refused {
            Some(if fall == Fall::Due { Fall::Alone } else { Fall::Held })
        } else if stepped.grounded {
            None
        } else {
            // The next tick of a fall that waited for held ground may fit the allowance.
            Some(if fall == Fall::Held { Fall::Alone } else { Fall::Due })
        };
        self.mobs.get_mut(handle).expect("mob exists").fall = after;
        if !refused && let Some(actor) = self.actors.get_mut(handle) {
            actor.state = stepped;
        }
        (read, !refused)
    }
}
