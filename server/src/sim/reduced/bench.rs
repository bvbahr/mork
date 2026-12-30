//! Drives the reduced tier's round (`Sim::serve_reduced`) by hand, for measuring it on faceted ground.
//! Compiled only under `test-hooks`, on the herds' bench, which holds the block.

use mork_core::actors::position::MorkPosition;
use mork_core::movement::ActorState;
use mork_core::movement::facets;
use mork_core::net::MorkLinkStats;
use mork_core::world::block::MorkBlockTable;
use mork_core::world::plants::{PlantRemovalStore, PlantRules};
use mork_core::world::slope::reach::StepBox;
use mork_core::world::store::ChunkStore;
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};

use super::far::Outcome;
use super::{FacetView, Prepared, ReducedFaceted, Served, check_standing_faceted, no_input};
use crate::actors::ActorHandle;
use crate::generation::Job;
use crate::mobs::{Allowance, Target, Tier, Way, steer_towards_at_pace};
use crate::residency::Residency;
use crate::sim::herds::bench::HerdBench;
use crate::sim::{Seat, Sim, cost};

/// What the round may spend in a tick, and the dearest part of its work, both in units: a round with
/// more to do than it may spend ends less than that short of it.
pub const FAR_TICK_CAP: u32 = cost::FAR_CAP / cost::HUNDREDTHS;
pub const FAR_DEAREST_PART: u32 = cost::HOUSE_CHUNK;

/// What the round has done since the start.
#[derive(Clone, Copy, Debug, Default)]
pub struct FarTotals {
    pub turns: u64,
    pub falls: u64,
    pub charged: u64,
    pub promoted: u64,
}

/// What the round did, as [`HerdBench::far_work`] tells it.
#[derive(Clone, Copy, Debug, Default)]
pub struct FarWork {
    /// Boxes readied for the steps of ways, one for each way and one more each time its box changed,
    /// and for ticks of falls, one each.
    pub box_looks: u32,
    pub cold_looks: u32,
    pub checks: u32,
    pub steps: u32,
    /// Sweeps and looks of the steps and falls, as they are charged.
    pub sweeps: u32,
}

impl FarWork {
    /// What was done after `before` was read.
    #[must_use]
    pub const fn since(self, before: Self) -> Self {
        Self {
            box_looks: self.box_looks.wrapping_sub(before.box_looks),
            cold_looks: self.cold_looks.wrapping_sub(before.cold_looks),
            checks: self.checks.wrapping_sub(before.checks),
            steps: self.steps.wrapping_sub(before.steps),
            sweeps: self.sweeps.wrapping_sub(before.sweeps),
        }
    }
}

impl HerdBench {
    /// Puts the body of `kind` down at these metres, whose square is warm, and returns where it
    /// stands, if it does: a column with no land, as at a chimney, bears none.
    pub fn standing_at(&mut self, kind: u8, at: [f64; 2]) -> Option<ActorState> {
        self.ground_y(kind, at)?;
        let readied = self.ready_body(kind, at);
        let (stands, landed) = self.landed(kind, &readied);
        stands.then_some(landed)
    }

    /// A mob of `kind` in the reduced tier at `state`, due a turn.
    pub fn spawn_far(&mut self, kind: u8, state: ActorState) -> ActorHandle {
        let block = &mut self.block;
        block.sim.register_mob(&block.shared, kind, None, |_, _, _, _| Ok(state)).expect("mob slot free")
    }

    /// Puts a far mob back at `state`, due now, with no way and its place unchecked, as a new mob's
    /// is: falling, where it is not grounded. `hunted` is where it last saw `quarry`, and what it
    /// walks to.
    pub fn reset_far(&mut self, handle: ActorHandle, state: ActorState, quarry: ActorHandle, hunted: MorkPosition) {
        let sim = &mut self.block.sim;
        sim.actors.get_mut(handle).expect("live mob").state = state;
        let ran = sim.ran;
        let (mob, way) = sim.mobs.with_way(handle).expect("mob exists");
        mob.tier = if state.grounded {
            Tier::Standing { ask_at: ran, allowance: Allowance::Turn }
        } else {
            Tier::Falling(Allowance::Turn)
        };
        mob.ready = false;
        mob.hunt.as_mut().expect("a kind that hunts").target =
            Some(Target { handle: quarry, last_seen: hunted, ticks_unseen: 0 });
        *way = Way::NONE;
    }

    /// How many ticks a mob that is due a turn has waited for it; `None` for one that is not due.
    #[must_use]
    pub fn far_waiting(&self, handle: ActorHandle) -> Option<u64> {
        let sim = &self.block.sim;
        match sim.mobs.get(handle).expect("mob exists").tier {
            Tier::Standing { ask_at, .. } => (ask_at <= sim.ran).then(|| sim.ran - ask_at),
            Tier::Falling(_) => Some(0),
            Tier::Full => None,
        }
    }

    /// The places of the mob's way that it has still to take.
    pub fn way_len(&mut self, handle: ActorHandle) -> usize {
        self.block.sim.mobs.with_way(handle).expect("mob exists").1.ahead().len()
    }

    /// Where the mob is.
    #[must_use]
    pub fn mob_state(&self, handle: ActorHandle) -> ActorState {
        self.block.sim.actors.get(handle).expect("live mob").state
    }

    /// What the round may spend in a tick from now on, in hundredths of a unit.
    pub fn set_far_cap(&mut self, hundredths: u32) {
        self.block.sim.reduced.set_cap(hundredths);
    }

    /// The next round starts from the first actor.
    pub fn restart_far_round(&mut self) {
        self.block.sim.reduced.next = 0;
    }

    /// Counts a tick as run.
    pub fn advance_far_tick(&mut self) {
        self.block.sim.ran += 1;
    }

    /// The reduced tier's round of a tick, and nothing else.
    pub fn serve_far(&mut self) {
        let block = &mut self.block;
        block.sim.serve_reduced(&block.shared);
    }

    #[must_use]
    pub fn far_totals(&self) -> FarTotals {
        let stats = self.block.shared.stats.snapshot(MorkLinkStats::default(), Vec::new());
        FarTotals {
            turns: stats.reduced_turns,
            falls: stats.mob_falls,
            charged: stats.reduced_reads,
            promoted: stats.mob_promotions,
        }
    }

    /// What the far round has done, ever, so a caller takes it across what it asks for.
    #[must_use]
    pub fn far_work(&self) -> FarWork {
        let sim = &self.block.sim;
        let done = sim.reduced.faceted.as_ref().expect("faceted world").done;
        FarWork {
            box_looks: done.looks,
            cold_looks: done.cold_looks,
            checks: done.checks,
            steps: done.steps,
            sweeps: done.sweeps,
        }
    }

    /// Makes everything in the faceted tier's caches cold but what the boxes of bodies of `kind` at
    /// `kept` hold, and the caches stay as full as they were.
    pub fn cool_facets(&mut self, kind: u8, kept: &[ActorState]) {
        let step_box = self.block.sim.step_boxes[usize::from(kind)].expect("step box");
        let (mut chunks, mut columns) = (Vec::new(), Vec::new());
        for state in kept {
            let (low, high) = step_box.chunks(&state.position);
            for (x, z) in (low.z..=high.z).flat_map(|z| (low.x..=high.x).map(move |x| (x, z))) {
                chunks.extend((low.y..=high.y).map(|y| ChunkPos::new(x, y, z)));
            }
            let (low, high) = step_box.plant_columns(&state.position);
            for z in low.z..=high.z {
                columns.extend((low.x..=high.x).map(|x| ColumnPos::new(x, z)));
            }
        }
        self.block.sim.reduced.faceted_mut().expect("faceted world").cool(&chunks, &columns);
    }

    /// Whether the next round starts with this mob.
    #[must_use]
    pub fn far_is_next(&self, handle: ActorHandle) -> bool {
        self.block.sim.reduced.next == handle.id
    }

    /// Gives a far mob `goal` as where it last saw `quarry`, seen just now, and leaves its turn and
    /// its way as they are.
    pub fn hunt_far(&mut self, handle: ActorHandle, quarry: ActorHandle, goal: MorkPosition) {
        let (mob, _) = self.block.sim.mobs.with_way(handle).expect("mob exists");
        mob.hunt.as_mut().expect("a kind that hunts").target =
            Some(Target { handle: quarry, last_seen: goal, ticks_unseen: 0 });
    }

    /// A far mob that no round will find due.
    pub fn defer_far(&mut self, handle: ActorHandle) {
        let (mob, _) = self.block.sim.mobs.with_way(handle).expect("mob exists");
        mob.tier = Tier::Standing { ask_at: u64::MAX, allowance: Allowance::Turn };
    }

    /// Has a far mob's place already checked, so that its turns do not check it again.
    pub fn mark_checked(&mut self, handle: ActorHandle) {
        self.block.sim.mobs.with_way(handle).expect("mob exists").1.checked = true;
    }

    /// One turn of a standing far mob, and nothing else of the round. Returns whether it was taken:
    /// one that found a square cold is not.
    pub fn far_turn(&mut self, handle: ActorHandle) -> bool {
        let block = &mut self.block;
        let actor = *block.sim.actors.get(handle).expect("live mob");
        let (ran, mut served) = (block.sim.ran, Served::default());
        let mut left = u32::MAX;
        let outcome = block.sim.turn_far(&block.shared, handle, &actor, ran, &mut left, &mut served);
        matches!(outcome, Outcome::Done) && served.full_care_checks == 0
    }

    /// Seats `player`, so that the sim holds the ground about them.
    pub fn seat_player(&mut self, player: ActorHandle) {
        let client = &mut self.block.sim.clients[0];
        (client.seat, client.actor) = (Seat::Occupied, Some(player));
    }

    /// Puts `player` at `position`.
    pub fn place_player(&mut self, player: ActorHandle, position: MorkPosition) {
        self.block.sim.actors.get_mut(player).expect("live player").state.position = position;
    }

    /// The part of a tick before the round, for mobs as the game has them: the sim keeps the ground
    /// about the seated player, its loads done at once, and says whose each mob's tick is. Whether
    /// any is due the round.
    pub fn assign_far_tiers(&mut self, tick: u64) -> bool {
        let seed = self.block.shared.options.content.world.terrain_seed;
        let Self { block, .. } = self;
        let (shared, sim): (_, &mut Sim) = (&block.shared, &mut block.sim);
        sim.actors.begin_tick(tick);
        sim.keep_residency(tick, shared);
        while let Some(job) = shared.jobs.take() {
            if let Job::Load { slot } = job {
                shared.loads.build(
                    slot as usize,
                    &mut sim.generator,
                    &shared.options.worldgen,
                    seed,
                    &shared.options.blocks,
                );
            }
        }
        let mut due = false;
        for id in 0..sim.actors.capacity() {
            let id = u16::try_from(id).expect("actor id fits");
            if let Some((mob, _)) = sim.actors.occupant(id).filter(|_| sim.mobs.is_mob(id)) {
                due |= sim.assign_tier(mob, shared);
            }
        }
        due
    }

    /// The tick's pass over what was edited, which comes before the round.
    pub fn touch_far(&mut self) {
        let block = &mut self.block;
        block.sim.touch_reduced(&block.shared);
    }

    /// The tick's walk of the far mobs along their ways, which comes after the round.
    pub fn walk_far(&mut self) {
        let block = &mut self.block;
        block.sim.walk_reduced_mobs(&block.shared);
    }

    /// Fills what the next [`Self::touch_far`] has to go through: as many edited voxels and as many
    /// removed plants as a tick can note, along 24 m of `x` about `middle`. Returns both counts.
    pub fn note_edits(&mut self, middle: MorkPosition) -> (usize, usize) {
        let reduced = &mut self.block.sim.reduced;
        let at = |i: usize| {
            #[allow(clippy::cast_precision_loss, reason = "under fifty")]
            let along = (i % 48) as f32 / 2.0 - 12.0;
            middle.moved([along, 0.0, 0.0]).expect("in the world").voxel()
        };
        for i in 0..reduced.notes.capacity() - reduced.notes.len() {
            let [x, y, z] = at(i);
            reduced.note(VoxelPos::new(x, y, z));
        }
        for i in 0..reduced.plant_boxes.capacity() - reduced.plant_boxes.len() {
            let [x, y, z] = at(i);
            reduced.note_plant([x, y, z], [x + 1, y + 4, z + 1]);
        }
        assert!(!reduced.dropped, "no edit past what the tick has room for");
        (reduced.notes.len(), reduced.plant_boxes.len())
    }

    /// The most sweeps any one step of a way or tick of a fall made in the round since the last ask.
    pub fn take_most_sweeps(&mut self) -> u32 {
        std::mem::take(&mut self.block.sim.reduced.faceted_mut().expect("faceted world").most_sweeps)
    }

    /// The sweeps of the last step, fall or check, as the sim counts them in any build.
    #[must_use]
    pub fn last_sweeps(&self) -> u32 {
        self.block.sim.facet_cells.sweeps()
    }

    /// Sets a whole voxel of rock at `at`, as a player's building does.
    pub fn set_rock(&mut self, at: [i32; 3]) {
        let rock = self.block.shared.options.worldgen.rock;
        let [x, y, z] = at;
        self.block.sim.edit(VoxelPos::new(x, y, z), rock, &self.block.shared).expect("edited chunk room");
    }

    /// Only what a step of a way (`falling`: a tick of a fall) from `state` gathers, its box cached.
    pub fn gather_only(&mut self, kind: u8, state: &ActorState, goal: Option<&MorkPosition>) {
        let sim = &mut self.block.sim;
        let step_box = sim.step_boxes[usize::from(kind)].expect("step box");
        let reach = sim.facet_reaches[usize::from(kind)].expect("facet reach");
        let input = goal.map_or_else(
            || no_input(state),
            |goal| steer_towards_at_pace(&state.position, goal, 0.0, state.yaw, mork_core::movement::FULL_INPUT),
        );
        let view = look(
            sim.reduced.faceted.as_mut().expect("faceted world"),
            step_box,
            state,
            &sim.residency,
            &sim.store,
            &self.block.shared.options.blocks,
            sim.plants.as_deref(),
            &sim.plant_removals,
        );
        assert!(facets::gather_step(&mut sim.facet_cells, &reach, state, input, &view), "cells to gather");
    }

    /// One step of a way towards `goal`, as a turn takes it, the box cached among the rest.
    pub fn way_step(&mut self, kind: u8, state: &ActorState, goal: &MorkPosition) -> ActorState {
        let sim = &mut self.block.sim;
        let step_box = sim.step_boxes[usize::from(kind)].expect("step box");
        let reach = sim.facet_reaches[usize::from(kind)].expect("facet reach");
        let input = steer_towards_at_pace(&state.position, goal, 0.0, state.yaw, mork_core::movement::FULL_INPUT);
        let view = look(
            sim.reduced.faceted.as_mut().expect("faceted world"),
            step_box,
            state,
            &sim.residency,
            &sim.store,
            &self.block.shared.options.blocks,
            sim.plants.as_deref(),
            &sim.plant_removals,
        );
        facets::step_actor(&mut sim.facet_cells, &reach, state, input, &view).state
    }

    /// Gives `run` the check of a standing body, through the view of the box at `cached`: the look is made here,
    /// so that what `run` times is the checks alone. Every box checked is cached and its squares are there.
    pub fn standing_checks<R>(
        &mut self,
        kind: u8,
        cached: &ActorState,
        run: impl FnOnce(&mut dyn FnMut(&ActorState) -> bool) -> R,
    ) -> R {
        let sim = &mut self.block.sim;
        let step_box = sim.step_boxes[usize::from(kind)].expect("step box");
        let reach = sim.facet_reaches[usize::from(kind)].expect("facet reach");
        let view = look(
            sim.reduced.faceted.as_mut().expect("faceted world"),
            step_box,
            cached,
            &sim.residency,
            &sim.store,
            &self.block.shared.options.blocks,
            sim.plants.as_deref(),
            &sim.plant_removals,
        );
        run(&mut |state| {
            matches!(
                check_standing_faceted(&mut sim.facet_cells, &reach, state, &view),
                crate::sim::reduced::GroundCheck::Clear
            )
        })
    }

    /// A tick of a fall, its box cached.
    pub fn fall_step(&mut self, kind: u8, state: &ActorState) -> ActorState {
        let sim = &mut self.block.sim;
        let step_box = sim.step_boxes[usize::from(kind)].expect("step box");
        let reach = sim.facet_reaches[usize::from(kind)].expect("facet reach");
        let view = look(
            sim.reduced.faceted.as_mut().expect("faceted world"),
            step_box,
            state,
            &sim.residency,
            &sim.store,
            &self.block.shared.options.blocks,
            sim.plants.as_deref(),
            &sim.plant_removals,
        );
        facets::step_actor(&mut sim.facet_cells, &reach, state, no_input(state), &view).state
    }

    /// Asks the faceted tier for the box of a body at `state`, as every step and turn does.
    pub fn box_cached(&mut self, kind: u8, state: &ActorState) {
        let sim = &mut self.block.sim;
        let step_box = sim.step_boxes[usize::from(kind)].expect("step box");
        look(
            sim.reduced.faceted.as_mut().expect("faceted world"),
            step_box,
            state,
            &sim.residency,
            &sim.store,
            &self.block.shared.options.blocks,
            sim.plants.as_deref(),
            &sim.plant_removals,
        );
    }
}

/// The view of the box a body at `state` may read, its squares there.
#[allow(clippy::too_many_arguments, reason = "disjoint sim stores passed without allocating a wrapper")]
fn look<'a>(
    faceted: &'a mut ReducedFaceted,
    step_box: StepBox,
    state: &ActorState,
    residency: &'a Residency,
    store: &'a ChunkStore,
    table: &'a MorkBlockTable,
    plants: Option<&'a PlantRules>,
    removals: &'a PlantRemovalStore,
) -> FacetView<'a> {
    let (low, high) = step_box.chunks(&state.position);
    let columns = step_box.plant_columns(&state.position);
    let prepared = faceted.prepare(low, high, columns, residency, store, table, plants, removals, false);
    let Prepared::Ready { view, .. } = prepared else { panic!("the squares of the box are there") };
    view
}
