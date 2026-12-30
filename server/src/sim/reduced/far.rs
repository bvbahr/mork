//! The reduced tier's round on faceted ground. It counts its work in the units of `cost`, pays for
//! each part before doing it, and ends at a cap, so that the tier's tick holds its share of a tick
//! however hard the ground. No clock is read: the same state gives the same order and places on every
//! host.
//!
//! What the cap ends is not lost. A mob whose turn or tick of fall it ends before anything is changed
//! stays due and is the one the next round begins with, with the whole cap, and the chunks and plant
//! columns about it are held in the cache until then. A turn it ends with places cleared keeps them,
//! and is due again when they are taken.

use mork_core::movement::MorkMovementMode;
use mork_core::movement::facets;
use mork_core::world::block::MorkBlockTable;
use mork_core::world::coords::VOXEL_METRES;
use mork_core::world::plants::{PlantRemovalStore, PlantRules};
use mork_core::world::store::ChunkStore;
use mork_core::world::{ChunkPos, VoxelPos};

use super::walk::{self, Cleared};
use super::{
    ASK_AGAIN_TICKS, FacetView, GroundCheck, Prepared, ReducedFaceted, Served, SpotBox, check_standing_faceted,
    in_a_block, no_input,
};
use crate::actors::{Actor, ActorHandle};
use crate::block::Shared;
use crate::mobs::{Allowance, Tier};
use crate::residency::Residency;
use crate::sim::{Sim, cost};

/// The turn the cap ended: whose box is held, and how many of its chunks residency held then.
#[derive(Clone, Copy)]
pub(super) struct HeldTurn {
    mob: ActorHandle,
    resident: u32,
}

/// What was done, counted where it is done and apart from what is paid for it.
#[cfg(any(test, feature = "test-hooks"))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::sim) struct Done {
    pub(super) turns: u32,
    /// Boxes readied for the steps of ways and for ticks of falls.
    pub(super) looks: u32,
    pub(super) cold_looks: u32,
    pub(super) checks: u32,
    pub(super) steps: u32,
    pub(super) sweeps: u32,
    pub(super) house_chunks: u32,
    pub(super) chunks: u32,
    pub(super) columns: u32,
    /// Steps thrown away for want of one more sweep.
    pub(super) broken: u32,
}

#[cfg(any(test, feature = "test-hooks"))]
impl Done {
    pub(super) fn add(&mut self, more: Self) {
        self.turns += more.turns;
        self.looks += more.looks;
        self.cold_looks += more.cold_looks;
        self.checks += more.checks;
        self.steps += more.steps;
        self.sweeps += more.sweeps;
        self.house_chunks += more.house_chunks;
        self.chunks += more.chunks;
        self.columns += more.columns;
        self.broken += more.broken;
    }

    /// What all of it costs, in hundredths.
    #[cfg(test)]
    pub(super) fn price(&self) -> u32 {
        self.turns * cost::FAR_TURN
            + self.looks * cost::FAR_LOOK
            + self.cold_looks * cost::FAR_COLD_LOOK
            + self.checks * cost::FAR_CHECK
            + self.steps * cost::FAR_STEP
            + self.sweeps * cost::FAR_SWEEP
            + (self.house_chunks * cost::HOUSE_CHUNK + self.chunks * cost::CHUNK + self.columns * cost::PLANT_COLUMN)
                * cost::HUNDREDTHS
    }
}

/// Pays `price` out of `left`, if it covers it.
#[must_use]
pub(super) fn pay(left: &mut u32, price: u32) -> bool {
    let rest = left.checked_sub(price);
    *left = rest.unwrap_or(*left);
    rest.is_some()
}

/// How the round's work on one mob ended.
pub(super) enum Outcome {
    /// Its turn or its tick of fall is taken.
    Done,
    /// A square under it is not there: it waits for a worker, and the round goes past it.
    Cold,
    /// The cap ended it with nothing of it taken: it is the next round's first, and its box is held.
    Cut,
    /// The cap ended its way with places cleared, which it keeps: its turn is over, and so is the round.
    Short,
}

/// Whether the chunks and plant columns about a mob can be had.
pub(super) enum Ready<'a> {
    Warm(FacetView<'a>),
    /// A square is not there. The look that found so is paid by [`ReducedFaceted::pay_cold`].
    Cold,
    /// The cap does not cover what it takes. What was built of it stays cached.
    Short,
}

impl ReducedFaceted {
    /// Readies the chunks and plant columns of `spot` out of `left`, in hundredths.
    #[allow(clippy::too_many_arguments, reason = "disjoint sim stores passed without allocating a wrapper")]
    pub(super) fn ready_far<'a>(
        &'a mut self,
        left: &mut u32,
        spot: SpotBox,
        residency: &'a Residency,
        store: &'a ChunkStore,
        table: &'a MorkBlockTable,
        plants: Option<&'a PlantRules>,
        removals: &'a PlantRemovalStore,
    ) -> Ready<'a> {
        let whole = *left / cost::HUNDREDTHS;
        let mut units = whole;
        let prepared = self.prepare_within(&mut units, spot, residency, store, table, plants, removals, false);
        *left -= (whole - units) * cost::HUNDREDTHS;
        match prepared {
            Some(Prepared::Ready { view, .. }) => Ready::Warm(view),
            Some(Prepared::Cold) => Ready::Cold,
            None => Ready::Short,
        }
    }

    /// Pays for a look that found a square not there, if `left` covers it.
    #[cfg_attr(
        not(any(test, feature = "test-hooks")),
        allow(clippy::unused_self, reason = "only tests and benches count the cold looks")
    )]
    #[must_use]
    pub(super) fn pay_cold(&mut self, left: &mut u32) -> bool {
        let paid = pay(left, cost::FAR_COLD_LOOK);
        #[cfg(any(test, feature = "test-hooks"))]
        {
            self.done.cold_looks += u32::from(paid);
        }
        paid
    }

    /// Holds the box of `mob`'s unfinished turn.
    fn hold_turn(&mut self, mob: ActorHandle, spot: SpotBox, residency: &Residency) {
        self.turn = Some(spot);
        self.held = Some(HeldTurn { mob, resident: spot.resident(residency) });
    }

    /// Lets the held box go.
    pub(super) fn release_turn(&mut self) {
        (self.turn, self.held) = (None, None);
    }

    /// Lets the held box go if a voxel of `voxels` or a plant in `boxes` is in it, or `all` is.
    pub(super) fn release_edited(&mut self, voxels: &[VoxelPos], boxes: &[([i32; 3], [i32; 3])], all: bool) {
        let Some(spot) = self.turn else { return };
        let chunk = |[x, y, z]: [i32; 3]| VoxelPos::new(x, y, z).chunk();
        let edited = voxels.iter().any(|&at| spot.holds_chunk(at.chunk()));
        let removed = boxes.iter().any(|&(low, high)| {
            let (low, high) = (chunk(low), chunk(high));
            let (first, last) = spot.columns;
            low.x <= last.x && high.x >= first.x && low.z <= last.z && high.z >= first.z
        });
        if all || edited || removed {
            self.release_turn();
        }
    }
}

impl SpotBox {
    fn chunk_positions(self) -> impl Iterator<Item = ChunkPos> {
        let (low, high) = self.chunks;
        (low.y..=high.y).flat_map(move |y| {
            (low.z..=high.z).flat_map(move |z| (low.x..=high.x).map(move |x| ChunkPos::new(x, y, z)))
        })
    }

    /// How many of its chunks residency holds.
    fn resident(self, residency: &Residency) -> u32 {
        let held = self.chunk_positions().filter(|&at| residency.chunk_ground(at).is_some()).count();
        u32::try_from(held).expect("a few chunks")
    }
}

impl Sim {
    /// Lets the held box go where its mob is gone or the full tier's, or ground of it that
    /// residency held has been given up.
    pub(in crate::sim) fn release_gone_turn(&mut self) {
        let Some(faceted) = self.reduced.faceted.as_mut() else { return };
        let (Some(spot), Some(held)) = (faceted.turn, faceted.held) else { return };
        let gone = self.actors.get(held.mob).is_none()
            || self.mobs.get(held.mob).is_none_or(|mob| mob.tier == Tier::Full)
            || spot.resident(&self.residency) < held.resident;
        if gone {
            faceted.release_turn();
        }
    }

    /// The box of chunks and plant columns about `actor` that a step of it may ask for.
    pub(super) fn far_spot(&self, actor: &Actor) -> SpotBox {
        let step_box = self.step_boxes[usize::from(actor.kind)].expect("mob kind has step box");
        SpotBox {
            chunks: step_box.chunks(&actor.state.position),
            columns: step_box.plant_columns(&actor.state.position),
        }
    }

    /// The faceted tier's round: the mobs that are due, falls and turns alike, over the ids from the
    /// one the cap last ended, each while the tick's cap covers it. The first it does not cover ends
    /// the round.
    pub(super) fn serve_far_round(&mut self, shared: &Shared) {
        self.release_gone_turn();
        let capacity = self.actors.capacity();
        let from = usize::from(self.reduced.next);
        let cap = self.reduced.cap.saturating_sub(self.reduced.touched);
        let (mut left, mut served, mut stopped) = (cap, Served::default(), None);
        for turn in 0..capacity {
            let id = u16::try_from((from + turn) % capacity).expect("actor id fits");
            let Some((handle, &actor)) = self.actors.occupant(id) else { continue };
            let asked = match self.mobs.get(handle).map(|mob| mob.tier) {
                Some(Tier::Standing { ask_at, .. }) if ask_at <= self.ran => Some(ask_at),
                Some(Tier::Falling(_)) => None,
                _ => continue,
            };
            let outcome = if stopped.is_some() {
                Outcome::Cut
            } else {
                let outcome = match asked {
                    Some(ask_at) => self.turn_far(shared, handle, &actor, ask_at, &mut left, &mut served),
                    None => self.fall_far(shared, handle, &actor, &mut left, &mut served),
                };
                if matches!(outcome, Outcome::Cut | Outcome::Short) {
                    stopped = Some(id);
                    let spot = self.far_spot(&actor);
                    let faceted = self.reduced.faceted.as_mut().expect("faceted");
                    if matches!(outcome, Outcome::Cut) {
                        faceted.hold_turn(handle, spot, &self.residency);
                    } else {
                        faceted.release_turn();
                    }
                } else if matches!(outcome, Outcome::Done) {
                    let faceted = self.reduced.faceted.as_mut().expect("faceted");
                    if faceted.held.is_some_and(|held| held.mob == handle) {
                        faceted.release_turn();
                    }
                }
                outcome
            };
            if matches!(outcome, Outcome::Cut) {
                match asked {
                    Some(ask_at) => served.longest_wait = served.longest_wait.max(self.ran + 1 - ask_at),
                    None => served.fall_waits += 1,
                }
            }
        }
        self.reduced.next = stopped.unwrap_or(self.reduced.next);
        #[cfg(test)]
        {
            self.reduced.paid = cap - left;
        }
        // Told as the tier's reads, in whole units.
        shared.stats.reduced_served(u64::from((cap - left) / cost::HUNDREDTHS), 0, served.falls, served.fall_waits);
        shared.stats.reduced_checked(served.moved, served.held_back, served.longest_wait);
        shared.stats.reduced_turns(served.turns);
        shared.stats.mob_square_misses(served.square_misses);
        self.laps.note_full_care_checks(served.full_care_checks);
    }

    /// One tick of a falling mob's fall. It is taken whole or not at all, its place and speed kept.
    /// One with a block in its body does not fall: it stands until the block is dug.
    fn fall_far(
        &mut self,
        shared: &Shared,
        handle: ActorHandle,
        actor: &Actor,
        left: &mut u32,
        served: &mut Served,
    ) -> Outcome {
        let spot = self.far_spot(actor);
        let reach = self.facet_reaches[usize::from(actor.kind)].expect("mob kind has facet reach");
        let habitus = reach.habitus();
        let plants = self.plants.as_deref();
        let faceted = self.reduced.faceted.as_mut().expect("faceted world carries ReducedFaceted");
        let blocks = &shared.options.blocks;
        if !pay(left, cost::FAR_LOOK) {
            return Outcome::Cut;
        }
        #[cfg(any(test, feature = "test-hooks"))]
        {
            faceted.done.looks += 1;
        }
        let view =
            match faceted.ready_far(left, spot, &self.residency, &self.store, blocks, plants, &self.plant_removals) {
                Ready::Warm(view) => view,
                Ready::Cold => {
                    served.square_misses += 1;
                    if !faceted.pay_cold(left) {
                        return Outcome::Cut;
                    }
                    served.fall_waits += 1;
                    return Outcome::Cold;
                }
                Ready::Short => return Outcome::Cut,
            };
        let look = self.mobs.with_way(handle).expect("mob exists").1.look;
        if look && !pay(left, cost::FAR_CHECK) {
            return Outcome::Cut;
        }
        #[cfg(any(test, feature = "test-hooks"))]
        let mut done = Done::default();
        let stuck = look && {
            #[cfg(any(test, feature = "test-hooks"))]
            {
                done.checks += 1;
            }
            facets::overlaps_solid(&mut self.facet_cells, habitus, &actor.state.position, &view)
        };
        let stepped = if stuck {
            Some(in_a_block(&actor.state))
        } else if pay(left, cost::FAR_STEP) {
            let mut replay = facets::Replay::with_budget(&mut self.facet_cells, *left / cost::FAR_SWEEP);
            let next = replay.step_actor(&reach, &actor.state, no_input(&actor.state), &view);
            *left -= replay.sweeps() * cost::FAR_SWEEP;
            #[cfg(any(test, feature = "test-hooks"))]
            {
                (done.steps, done.sweeps) = (1, replay.sweeps());
                done.broken = u32::from(next.is_none());
            }
            next
        } else {
            None
        };
        #[cfg(feature = "test-hooks")]
        if !stuck && stepped.is_some() {
            let sweeps = self.facet_cells.sweeps();
            faceted.note_sweeps(sweeps);
        }
        #[cfg(any(test, feature = "test-hooks"))]
        faceted.done.add(done);
        let Some(stepped) = stepped else { return Outcome::Cut };
        let after = if stuck {
            Tier::Standing { ask_at: self.ran + ASK_AGAIN_TICKS, allowance: Allowance::Turn }
        } else if stepped.grounded {
            Tier::Standing { ask_at: self.ran + 1, allowance: Allowance::Turn }
        } else {
            Tier::Falling(Allowance::Turn)
        };
        let (mob, way) = self.mobs.with_way(handle).expect("mob exists");
        mob.tier = after;
        *way = crate::mobs::Way::NONE;
        if stuck {
            way.bound(actor.state.position, habitus.radius, habitus.height, habitus.step_height + VOXEL_METRES);
        }
        if let Some(actor) = self.actors.get_mut(handle) {
            actor.state = stepped;
            served.falls += u64::from(!stuck);
        }
        Outcome::Done
    }

    /// The turn of a standing mob that has been due it since the tick `ask_at`: the check of its
    /// place where its box is ready or nobody has checked it, and the way it walks until its next.
    /// It is the full tier's again where the box is ready, its body overlaps nothing solid and
    /// something bears it; one with a block in its body is asked again, and one that nothing bears
    /// falls.
    #[allow(clippy::too_many_lines, reason = "one turn, in the order it pays")]
    pub(super) fn turn_far(
        &mut self,
        shared: &Shared,
        handle: ActorHandle,
        actor: &Actor,
        ask_at: u64,
        left: &mut u32,
        served: &mut Served,
    ) -> Outcome {
        if !pay(left, cost::FAR_TURN) {
            return Outcome::Cut;
        }
        let spot = self.far_spot(actor);
        let reach = self.facet_reaches[usize::from(actor.kind)].expect("mob kind has facet reach");
        let step_box = self.step_boxes[usize::from(actor.kind)].expect("mob kind has step box");
        let (ran, plants) = (self.ran, self.plants.as_deref());
        let faceted = self.reduced.faceted.as_mut().expect("faceted world carries ReducedFaceted");
        #[cfg(any(test, feature = "test-hooks"))]
        {
            faceted.done.turns += 1;
        }
        let blocks = &shared.options.blocks;
        let view =
            match faceted.ready_far(left, spot, &self.residency, &self.store, blocks, plants, &self.plant_removals) {
                Ready::Warm(view) => view,
                Ready::Cold => {
                    served.square_misses += 1;
                    if !faceted.pay_cold(left) {
                        return Outcome::Cut;
                    }
                    let (mob, _) = self.mobs.with_way(handle).expect("mob exists");
                    mob.tier = Tier::Standing { ask_at: ran + 1, allowance: Allowance::Turn };
                    return Outcome::Cold;
                }
                Ready::Short => return Outcome::Cut,
            };
        let (mob, way) = self.mobs.with_way(handle).expect("mob exists");
        let ready = mob.ready;
        let mut state = actor.state;
        let checks = ready || !way.checked;
        let check = if checks {
            if !pay(left, cost::FAR_CHECK) {
                return Outcome::Cut;
            }
            check_standing_faceted(&mut self.facet_cells, &reach, &state, &view)
        } else {
            GroundCheck::Clear
        };
        #[cfg(any(test, feature = "test-hooks"))]
        {
            faceted.done.checks += u32::from(checks);
        }
        let mut next = ASK_AGAIN_TICKS;
        let mut outcome = Outcome::Done;
        match check {
            GroundCheck::TooManyReads => unreachable!("faceted standing check uses prepared ChunkGround"),
            GroundCheck::InBlock => {
                (state.velocity[0], state.velocity[2]) = (0.0, 0.0);
                way.drop_places();
                way.checked = false;
            }
            GroundCheck::NoGround => {
                *way = crate::mobs::Way::NONE;
                state.grounded = false;
                mob.tier = Tier::Falling(Allowance::Turn);
            }
            GroundCheck::Clear if ready => {
                served.moved += 1;
                *way = crate::mobs::Way::NONE;
                mob.tier = Tier::Full;
            }
            GroundCheck::Clear => {
                way.checked = true;
                if state.mode == MorkMovementMode::Walk {
                    // Choosing where to walk may begin a leg, and a turn that ends with nothing
                    // cleared leaves the mob as it was.
                    let (mut walker, mut cleared) = (*mob, *way);
                    cleared.drop_places();
                    let hunt = shared.options.hunt_table.of(actor.kind);
                    let made = walk::clear_faceted(
                        &mut walker,
                        &mut cleared,
                        &reach,
                        step_box,
                        hunt,
                        self.herds.as_ref(),
                        &state,
                        self.step_seconds,
                        shared.options.content.tick_hz,
                        faceted,
                        &mut self.facet_cells,
                        &self.residency,
                        &self.store,
                        blocks,
                        plants,
                        &self.plant_removals,
                        left,
                    );
                    let (Cleared::Whole { cold, .. } | Cleared::Capped { cold }) = made;
                    served.square_misses += u64::from(cold);
                    match made {
                        Cleared::Whole { next_ticks, cold, bounded } => {
                            // A square may come before the next tick, and a way that stops short of reading
                            // too far goes on from its end: such a way is due when its places are taken, as
                            // one the cap ends is.
                            next = if cold || bounded { (cleared.ahead().len() as u64).max(1) } else { next_ticks };
                        }
                        Cleared::Capped { .. } if cleared.ahead().is_empty() => {
                            let habitus = reach.habitus();
                            way.bound(
                                state.position,
                                habitus.radius,
                                habitus.height,
                                habitus.step_height + VOXEL_METRES,
                            );
                            return Outcome::Cut;
                        }
                        Cleared::Capped { .. } => {
                            next = cleared.ahead().len() as u64;
                            outcome = Outcome::Short;
                        }
                    }
                    (*mob, *way) = (walker, cleared);
                } else {
                    way.drop_places();
                }
            }
        }
        if matches!(mob.tier, Tier::Standing { .. }) {
            mob.tier = Tier::Standing { ask_at: ran + next, allowance: Allowance::Turn };
        }
        served.full_care_checks += u32::from(ready);
        served.held_back += u64::from(ready && matches!(check, GroundCheck::InBlock | GroundCheck::NoGround));
        served.turns += 1;
        served.longest_wait = served.longest_wait.max(ran - ask_at);
        let h = reach.habitus();
        way.bound(state.position, h.radius, h.height, h.step_height + VOXEL_METRES);
        if let Some(actor) = self.actors.get_mut(handle) {
            actor.state = state;
        }
        outcome
    }
}
