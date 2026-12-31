//! The player's own steps, taken before the server has said how they came out. The server stays the
//! authority: it names the player's state after a tick, with the input it applied last and the keys it
//! goes on with, and the client replays what it has sent and the server has not yet applied over that
//! state, with the step the server takes (`movement::step`), so that what it shows is where the server
//! will say the player stands, and the next word of the server corrects a replay that went another
//! way. Nothing is ever shown that the server's own data could not support: a chunk the client cannot
//! vouch for, a ring that has overflowed or a base too far behind give the server's pose, not a guess
//! (D-B55FU43Y54ZJ5EEM, D-276Z5EFVMZJ73CIW).
//!
//! The same module stamps the inputs: an input is stamped to arrive before the tick it is for, by a
//! lead that covers a round trip, once for each clock the client hears.

use std::cell::{Cell, RefCell};

use crate::build::{Aim, Build, BuildKind, Look, MAX_EDIT_CHUNKS, MAX_EDIT_VOXELS};
use crate::content::{MAX_INPUT_LEAD_TICKS, MAX_PREDICTED_BUILDS, MorkHabitus};
use crate::held::{Held, applied_at};
use crate::movement::facets::{self, ChunkGround};
use crate::movement::{Action, ActorState, Ladders, MoveInput, Solids, eye_height, step, tick_hz_of};
use crate::protocol::{BuildOutcome, ChunkEntry, OFFSET_QUANTUM_METRES, on_short_pitch, told_position};
use crate::replica::{ChunkCollision, ChunkHeld, Collision, Replica};
use crate::world::block::{Facing, MorkBlockTable};
use crate::world::coords::EDGE;
use crate::world::map::square_of;
use crate::world::plants::{ColumnPlants, PlantId, PlantRules};
use crate::world::voxel::Voxel;
use crate::world::{ChunkPos, ColumnPos, VoxelPos};

mod builds;
pub mod evidence;
mod view;

pub use builds::{
    BuildReportLine, Builds, Cause, DENIED_REASONS, Entry, Judgement, MorkBuildCounts, MorkBuildRollup, State,
};
use view::{FacetedOverlaid, Overlaid, ReplayPlants, ServerPlant};
pub use view::{MAX_PATCHED_GROUND_CHUNKS, MAX_PATCHED_PLANTS, PatchedGrounds, PatchedPlants};

#[cfg(test)]
mod build_tests;
#[cfg(test)]
mod faceted_tests;
#[cfg(test)]
mod stance_tests;
#[cfg(test)]
mod view_tests;

/// The inputs a client keeps for replay: one longest lead and one longest run of missing actor frames.
pub const REPLAY_RING_TICKS: u32 = 2 * MAX_INPUT_LEAD_TICKS;
pub const REPLAY_RING: usize = REPLAY_RING_TICKS as usize;

/// The bins of the histogram of how far a replay was from what was shown: the first through one offset
/// quantum, each next twice as far as the one before, the last everything beyond. A literal in
/// `MorkPredictionCounts::distances`, which the header takes it as, and held to it here.
pub const DISTANCE_BINS: usize = 32;
const _: () = assert!(DISTANCE_BINS == 32);

/// The lead an input is stamped with, in ticks: the first boundary strictly beyond a round trip, so that
/// on a link with none an input is one tick ahead, and no more than the server allows. `rtt_ns` is the
/// transport's smoothed round trip, if it has a sample. `margin` is the ticks the client's content adds beyond that
/// (`ClientContent::input_lead_margin_ticks`), which the allowance cuts like the rest. The second is whether the
/// allowance clipped it.
pub fn lead_ticks(allowed: u32, tick_hz: u32, rtt_ns: Option<u64>, margin: u32) -> (u32, bool) {
    let allowed = u128::from(allowed.max(1));
    let round_trip_ticks = u128::from(rtt_ns.unwrap_or(0)) * u128::from(tick_hz) / 1_000_000_000;
    let wanted = 1 + round_trip_ticks + u128::from(margin);
    // At most `allowed`, which is a u32.
    (u32::try_from(wanted.min(allowed)).expect("an allowance fits"), wanted > allowed)
}

/// What the schedule says of a clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stamp {
    /// An input for this tick is made now.
    At(u64),
    /// This clock, or a target no later than the last, has had its attempt.
    Skipped,
}

/// When inputs are made: one attempt for each clock the client hears, for a tick later than the one
/// before. A lead that shrinks waits for the clock to catch up, and one that grows leaves gaps; no input is
/// made twice for a clock or backfilled with the keys held now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Schedule {
    /// The clock of the last attempt.
    clock: Option<u64>,
    /// The tick the last attempt was for, since the last restart: the send horizon.
    horizon: Option<u64>,
    clipped: u64,
    lead: u32,
    /// The ticks every lead is made longer by (`lead_ticks`).
    margin: u32,
}

impl Schedule {
    /// A schedule that has made no attempt, whose leads are `margin` ticks longer than a round trip's.
    pub const fn new(margin: u32) -> Self {
        Self { clock: None, horizon: None, clipped: 0, lead: 0, margin }
    }

    /// The player is placed anew: what was stamped was for a place left, so the send horizon is let go and an
    /// input may be stamped for a tick before it. The clock stays, and with it the one attempt for each clock.
    pub fn restart(&mut self) {
        self.horizon = None;
    }

    /// The attempt for `clock`, which is spent by being claimed, whether the input that follows is
    /// queued or not: a full queue is the link's backlog, and the next clock's input goes instead.
    pub fn claim(&mut self, clock: u64, allowed: u32, tick_hz: u32, rtt_ns: Option<u64>) -> Stamp {
        let (lead, clipped) = lead_ticks(allowed, tick_hz, rtt_ns, self.margin);
        self.lead = lead;
        let Some(target) = clock.checked_add(u64::from(lead)) else { return Stamp::Skipped };
        if self.clock.is_some_and(|last| clock <= last) || self.horizon.is_some_and(|last| target <= last) {
            return Stamp::Skipped;
        }
        (self.clock, self.horizon) = (Some(clock), Some(target));
        self.clipped = self.clipped.saturating_add(u64::from(clipped));
        Stamp::At(target)
    }

    /// The tick the last attempt was for: the horizon the player's pose is shown at.
    pub fn horizon(&self) -> Option<u64> {
        self.horizon
    }

    /// The ticks every lead is made longer by.
    pub const fn margin(&self) -> u32 {
        self.margin
    }

    /// The lead of the last claim, in ticks.
    pub fn lead(&self) -> u32 {
        self.lead
    }

    /// How many stamps the server's allowance cut short.
    pub fn clipped(&self) -> u64 {
        self.clipped
    }

    /// Zeroes the clipped-stamp counter at a settled or measured window's start.
    pub fn clear_clipped(&mut self) {
        self.clipped = 0;
    }
}

/// Keys that move nothing, at no facing: what the ring holds before it holds an input.
const NO_INPUT: MoveInput = MoveInput::neutral();

/// An input as sent, kept until the server says it applied it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sent {
    pub seq: u32,
    pub stamp: u64,
    pub input: MoveInput,
    /// The build it carries, if it does, which the server applies one to a tick: the inputs behind it wait.
    pub build: Option<Build>,
}

impl Sent {
    /// Whether it carries a build or a ladder action, either of which the server applies to a tick of its own: the
    /// inputs behind it wait.
    pub fn keeps_place(&self) -> bool {
        self.build.is_some() || self.input.action != Action::None
    }
}

/// What the server last said of the player, from which the replay starts.
#[derive(Clone, Copy, Debug)]
pub struct Base {
    /// The tick the state is after.
    pub tick: u64,
    /// The body's exact state (`ActorsHeader::exact`), not the told grid's rounding of it, so that the replay steps the
    /// numbers the server stepped.
    pub state: ActorState,
    /// The intent the player goes on with while no input applies.
    pub held: Held,
    pub applied_seq: u32,
    pub refused_seq: u32,
    /// The newest input a stall of the server's dropped the build and the action of (`ActorsHeader::stalled_seq`).
    pub stalled_seq: u32,
}

/// The step's rules, which the content and the server's tick rate make.
#[derive(Clone, Copy)]
pub struct Rules<'a> {
    pub habitus: &'a MorkHabitus,
    pub step_seconds: f32,
    pub stale_after_ticks: u32,
}

/// What the replay may read of the world, and whether it was asked for what it cannot: the blocks as the
/// server's word and the edits heard make them, which the steps collide with, the judge reads and the aim
/// looks along.
pub trait Terrain: Solids + Ladders {
    /// Whether any query since the last `clear_gap` was of data the client cannot vouch for, which was
    /// answered as solid.
    fn gap(&self) -> bool;
    fn clear_gap(&self);
    /// Notes that a query read data the client cannot vouch for (such as a cold or unready chunk on
    /// faceted ground).
    fn note_gap(&self) {}
    /// The steepest ground that is walked up where this world uses map-driven faceted ground, or `None` on legacy
    /// cube/slope ground (`Replica::walk_limit`).
    fn walk_limit(&self) -> Option<facets::Limit> {
        None
    }
    /// Whether this world uses map-driven faceted ground.
    fn is_faceted(&self) -> bool {
        self.walk_limit().is_some()
    }
    /// What the blocks are.
    fn table(&self) -> &MorkBlockTable;
    /// What a prediction may read of the voxel (`Replica::collision`).
    fn collision(&self, at: VoxelPos) -> Collision;
    /// The voxel as the edits heard make it, where the client holds the chunk (`Replica::voxel`).
    fn voxel(&self, at: VoxelPos) -> Option<Voxel>;
    /// Whether the replica tracks `chunk`, and its resident version if one has arrived (`Replica::chunk_held`).
    fn chunk_held(&self, chunk: ChunkPos) -> ChunkHeld;
    /// The version of `chunk` through which what is read of it has everything (`Replica::heard_version`).
    fn heard_version(&self, chunk: ChunkPos) -> Option<u32>;
    /// Whether a predicted build in `chunk` can be drawn: true when `chunk` already holds a shown
    /// slot or the shown-slot pool has a free slot.
    fn has_shown_slot(&self, _chunk: ChunkPos) -> bool {
        true
    }
    /// Whether predicted builds spanning all distinct chunks in `chunks` can be drawn at once.
    /// Implementors with a finite shown-slot pool must override this to count distinct chunks
    /// together against available slots and states (`Replica::can_show_chunks`).
    fn has_shown_slots(&self, chunks: &[ChunkPos]) -> bool {
        chunks.iter().all(|&chunk| self.has_shown_slot(chunk))
    }
    /// The resident faceted ground for `chunk`, or `None` when not held or on non-faceted worlds.
    fn chunk_ground(&self, _chunk: ChunkPos) -> Option<&ChunkGround> {
        None
    }
    /// Standing-plant rules for faceted worlds, or `None` on non-faceted worlds.
    fn plant_rules(&self) -> Option<&PlantRules> {
        None
    }
    /// Standing plants owned by chunk column `at`, or `None` when the owning map square is cold on
    /// a faceted world.
    fn plant_column(&self, _at: ColumnPos) -> Option<ColumnPlants> {
        Some(ColumnPlants::EMPTY)
    }
    /// Visits every voxel in a resident chunk that has an authoritative edit queued ahead of its
    /// resident [`ChunkGround`] marks (`Replica::for_each_queued_edit`). `include_loose` is `true`
    /// for aiming and `false` for replay and judging.
    fn for_each_queued_edit(&self, _include_loose: bool, _visit: &mut dyn FnMut(VoxelPos)) {}
}

/// One of the actors the player builds among, as the server last told of it.
#[derive(Clone, Copy, Debug)]
pub struct Other<'a> {
    pub habitus: &'a MorkHabitus,
    pub state: &'a ActorState,
    /// The ticks the newest tick heard is past the one the actor was told at: how far it may have moved unseen.
    pub silent_ticks: u64,
}

/// The actors the player builds among, as the server's told set holds them (D-PLHL4VJV6T22U665).
pub trait Crowd {
    /// Every actor of the told set but the player's own, with the habitus of its kind.
    fn others(&self) -> impl Iterator<Item = Other<'_>>;
    /// Whether the told set may have left an actor out: it is incomplete or overloaded, or holds a kind the client
    /// cannot bound.
    fn told_incomplete(&self) -> bool;
}

/// The replica's chunks as a replay reads them: what is the server's word, and a gap anywhere else; and the
/// actors a build is judged among, `crowd`.
pub struct ReplicaTerrain<'a, C> {
    replica: &'a Replica,
    table: &'a MorkBlockTable,
    crowd: &'a C,
    plants: Option<&'a PlantRules>,
    gap: Cell<bool>,
    /// The chunk read last: a walk asks many voxels of one, and the replica borrowed cannot change under it.
    last: Cell<Option<ChunkCollision<'a>>>,
}

impl<'a, C: Crowd> ReplicaTerrain<'a, C> {
    pub fn new(replica: &'a Replica, table: &'a MorkBlockTable, crowd: &'a C) -> Self {
        Self { replica, table, crowd, plants: None, gap: Cell::new(false), last: Cell::new(None) }
    }

    pub fn with_plants(
        replica: &'a Replica,
        table: &'a MorkBlockTable,
        crowd: &'a C,
        plants: Option<&'a PlantRules>,
    ) -> Self {
        Self { replica, table, crowd, plants, gap: Cell::new(false), last: Cell::new(None) }
    }
}

impl<C: Crowd> Solids for ReplicaTerrain<'_, C> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        match self.collision(VoxelPos::new(voxel[0], voxel[1], voxel[2])) {
            Collision::Voxel(voxel) => self.table.solid(voxel.block()),
            // The world's edge stops an actor as it does on the server.
            Collision::Outside => true,
            Collision::Unready => {
                self.gap.set(true);
                true
            }
        }
    }
}

impl<C: Crowd> Ladders for ReplicaTerrain<'_, C> {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        match self.collision(VoxelPos::new(voxel[0], voxel[1], voxel[2])) {
            Collision::Voxel(voxel) => self.table.ladder(voxel.block()),
            Collision::Outside => None,
            // As `solid` does, so a replay that read what it cannot vouch for gives up.
            Collision::Unready => {
                self.gap.set(true);
                None
            }
        }
    }
}

impl<C: Crowd> Terrain for ReplicaTerrain<'_, C> {
    fn gap(&self) -> bool {
        self.gap.get()
    }

    fn clear_gap(&self) {
        self.gap.set(false);
    }

    fn note_gap(&self) {
        self.gap.set(true);
    }

    fn walk_limit(&self) -> Option<facets::Limit> {
        self.replica.walk_limit()
    }

    fn table(&self) -> &MorkBlockTable {
        self.table
    }

    fn collision(&self, at: VoxelPos) -> Collision {
        let chunk = at.chunk();
        let of =
            self.last.get().filter(|last| last.chunk == chunk).unwrap_or_else(|| self.replica.chunk_collision(chunk));
        self.last.set(Some(of));
        self.replica.collision_in(&of, at)
    }

    fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
        self.replica.voxel(at)
    }

    fn chunk_held(&self, chunk: ChunkPos) -> ChunkHeld {
        self.replica.chunk_held(chunk)
    }

    fn heard_version(&self, chunk: ChunkPos) -> Option<u32> {
        self.replica.heard_version(chunk)
    }

    fn has_shown_slot(&self, chunk: ChunkPos) -> bool {
        self.replica.can_show_chunk(chunk)
    }

    fn has_shown_slots(&self, chunks: &[ChunkPos]) -> bool {
        self.replica.can_show_chunks(chunks)
    }

    fn chunk_ground(&self, chunk: ChunkPos) -> Option<&ChunkGround> {
        self.replica.chunk_ground(chunk)
    }

    fn plant_rules(&self) -> Option<&PlantRules> {
        self.replica.is_faceted().then_some(self.plants).flatten()
    }

    fn plant_column(&self, at: ColumnPos) -> Option<ColumnPlants> {
        if !at.in_chunk_world() {
            return Some(ColumnPlants::EMPTY);
        }
        let Some(rules) = self.plant_rules() else {
            return Some(ColumnPlants::EMPTY);
        };
        let mask = if self.replica.column_is_followed(at) { self.replica.column_plant_mask(at)? } else { 0 };
        let sq = square_of(at.key());
        self.replica.read_square(sq, |built, source| ColumnPlants::of(&source.map, rules, built, source.seed, at, mask))
    }

    fn for_each_queued_edit(&self, include_loose: bool, visit: &mut dyn FnMut(VoxelPos)) {
        self.replica.for_each_queued_edit(include_loose, visit);
    }
}

impl<C: Crowd> facets::Ground for ReplicaTerrain<'_, C> {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        self.replica.chunk_ground(at)
    }

    fn plant_rules(&self) -> Option<&PlantRules> {
        <Self as Terrain>::plant_rules(self)
    }

    fn plant_column(&self, at: ColumnPos) -> Option<ColumnPlants> {
        <Self as Terrain>::plant_column(self, at)
    }
}

impl<C: Crowd> Crowd for ReplicaTerrain<'_, C> {
    fn others(&self) -> impl Iterator<Item = Other<'_>> {
        self.crowd.others()
    }

    fn told_incomplete(&self) -> bool {
        self.crowd.told_incomplete()
    }
}

/// Why the server's pose is shown and not a replay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// An input was lost, refused or pushed out of the ring, and the server has yet to apply past it.
    Fenced,
    /// The base is further behind the target than the ring holds.
    TooFar,
    /// The replay asked for what the client cannot vouch for.
    Missing,
}

/// What the player is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shown {
    /// The replay's state at the target.
    Predicted(ActorState),
    /// The server's own.
    Authority(Why),
}

/// What the replays came to: counts, saturating, and no trace.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct MorkPredictionCounts {
    /// Fresh bases chosen for replay, before the replay was tried; seeds and resets are apart.
    pub eligible: u64,
    /// Seeds: the first base after a reset or a join, which has nothing shown to compare with.
    pub seeds: u64,
    /// Placement changes and joins the predictor was cleared for.
    pub resets: u64,
    /// Bases whose replay was compared with what was shown at the same tick.
    pub comparable: u64,
    /// Compared replays that differed at all, and those whose difference the wire shows, and those whose
    /// position matched but whose velocity, grounding or mode did not.
    pub corrections: u64,
    pub corrections_on_wire: u64,
    pub state_corrections: u64,
    /// Bases with nothing to compare with: none shown, or the base overtook what was.
    pub unmatched_unshown: u64,
    pub unmatched_overtaken: u64,
    /// Replays given up for what the client could not vouch for.
    pub stalls: u64,
    /// Entries to and exits from the server's pose, and how many were seen as a jump of what was shown.
    pub fallbacks_entered: u64,
    pub fallbacks_exited: u64,
    pub fallback_jumps: u64,
    /// Inputs lost to a full ring or a hole in the sequence, and bases refused for them.
    pub ring_overflows: u64,
    pub holes: u64,
    pub fenced: u64,
    pub too_far: u64,
    pub refusals: u64,
    /// Steps replayed, and the most one base took.
    pub steps: u64,
    pub steps_high_water: u32,
    /// The farthest a correction moved the player, in metres, and the sum of them.
    pub distance_max: f32,
    pub distance_sum: f64,
    pub distances: [u32; 32],
}

impl MorkPredictionCounts {
    const NONE: Self = Self {
        eligible: 0,
        seeds: 0,
        resets: 0,
        comparable: 0,
        corrections: 0,
        corrections_on_wire: 0,
        state_corrections: 0,
        unmatched_unshown: 0,
        unmatched_overtaken: 0,
        stalls: 0,
        fallbacks_entered: 0,
        fallbacks_exited: 0,
        fallback_jumps: 0,
        ring_overflows: 0,
        holes: 0,
        fenced: 0,
        too_far: 0,
        refusals: 0,
        steps: 0,
        steps_high_water: 0,
        distance_max: 0.0,
        distance_sum: 0.0,
        distances: [0; DISTANCE_BINS],
    };

    /// The smallest bin bound, in offset quanta, that holds `percent` of the corrections; 0 for none.
    pub fn distance_percentile_quanta(&self, percent: u32) -> u64 {
        let total: u64 = self.distances.iter().map(|&count| u64::from(count)).sum();
        let wanted = (total * u64::from(percent)).div_ceil(100);
        let mut seen = 0;
        for (bin, &count) in self.distances.iter().enumerate() {
            seen += u64::from(count);
            if total > 0 && seen >= wanted {
                return 1 << bin;
            }
        }
        0
    }

    /// What was counted since `earlier`, a copy of these counts taken before: every count and the histogram are
    /// their differences. `distance_max` is zero when no correction happened in the window; otherwise the two
    /// high-waters, which no difference says, are the most up to now.
    #[must_use]
    pub fn since(&self, earlier: &Self) -> Self {
        let by = |now: u64, before: u64| now.saturating_sub(before);
        let corrections = by(self.corrections, earlier.corrections);
        Self {
            eligible: by(self.eligible, earlier.eligible),
            seeds: by(self.seeds, earlier.seeds),
            resets: by(self.resets, earlier.resets),
            comparable: by(self.comparable, earlier.comparable),
            corrections,
            corrections_on_wire: by(self.corrections_on_wire, earlier.corrections_on_wire),
            state_corrections: by(self.state_corrections, earlier.state_corrections),
            unmatched_unshown: by(self.unmatched_unshown, earlier.unmatched_unshown),
            unmatched_overtaken: by(self.unmatched_overtaken, earlier.unmatched_overtaken),
            stalls: by(self.stalls, earlier.stalls),
            fallbacks_entered: by(self.fallbacks_entered, earlier.fallbacks_entered),
            fallbacks_exited: by(self.fallbacks_exited, earlier.fallbacks_exited),
            fallback_jumps: by(self.fallback_jumps, earlier.fallback_jumps),
            ring_overflows: by(self.ring_overflows, earlier.ring_overflows),
            holes: by(self.holes, earlier.holes),
            fenced: by(self.fenced, earlier.fenced),
            too_far: by(self.too_far, earlier.too_far),
            refusals: by(self.refusals, earlier.refusals),
            steps: by(self.steps, earlier.steps),
            steps_high_water: self.steps_high_water,
            distance_max: if corrections > 0 { self.distance_max } else { 0.0 },
            distance_sum: (self.distance_sum - earlier.distance_sum).max(0.0),
            distances: std::array::from_fn(|bin| self.distances[bin].saturating_sub(earlier.distances[bin])),
        }
    }
}

impl Default for MorkPredictionCounts {
    fn default() -> Self {
        Self::NONE
    }
}

/// How far a correction of `metres` is, as the bin of the histogram it falls in.
fn distance_bin(metres: f32) -> usize {
    let quanta = (metres / OFFSET_QUANTUM_METRES).ceil();
    if quanta <= 1.0 {
        return 0;
    }
    // A distance of a world is a few hundred million quanta at most, well within a u64.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let quanta = quanta as u64;
    let bin = (quanta - 1).bit_width() as usize;
    bin.min(DISTANCE_BINS - 1)
}

/// Where a replay stands: the state after `tick`, the intent it goes on with, and how many of the inputs
/// kept it has taken; and the server's pose it began from, which is shown where the replay cannot go on.
#[derive(Clone, Copy)]
struct Cursor {
    tick: u64,
    state: ActorState,
    held: Held,
    taken: usize,
    base: ActorState,
    /// Whether `state.pitch` is still the short-grid one of a base told in a change of stance
    /// (`protocol::on_short_pitch`): no input has brought an exact one since.
    coarse_pitch: bool,
    /// Standing-plant masks of up to 4 plant-owner columns overlapping the actor's `+R_PLANT_MAX`
    /// horizontal footprint on the previous faceted step, used to detect live or speculative plant
    /// removals for the pre-step `facets::bears` grounding recheck (`DESIGN-obstacles.md` §3).
    plant_snap: [(ColumnPos, u8); 4],
    plant_snap_len: u8,
}

/// The pose shown last, and the tick it is at.
#[derive(Clone, Copy)]
struct Horizon {
    tick: u64,
    state: ActorState,
    /// As `Cursor::coarse_pitch` was of this pose.
    coarse_pitch: bool,
}

/// What a completed rebase replay produced: the pose matching the last shown horizon (if any) and
/// the step counts of the two legs.
struct RebaseOutcome {
    matched: Option<(Horizon, ActorState, bool)>,
    stepped: u32,
    more: u32,
}

/// Lists the distinct in-world plant-owner columns within `+R_PLANT_MAX` horizontally of an
/// actor's body at `state` (at most `2×2 = 4` columns, since actor diameter + `2 * R_PLANT_MAX`
/// is well under one 8 m chunk edge).
fn plant_columns_for(reach: &facets::Reach, state: &ActorState) -> ([ColumnPos; 4], usize) {
    let mut out = [ColumnPos::new(0, 0); 4];
    if !state.position.is_valid() {
        return (out, 0);
    }
    let habitus = reach.habitus();
    let body = facets::BodyBox::new(habitus.radius, habitus.height).at(facets::feet_of(&state.position));
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "chunk edge in facet units")]
    let chunk_u = EDGE as i32 * facets::VOXEL;
    let Some(low_x) =
        state.position.chunk[0].checked_add(body.low[0].saturating_sub(facets::R_PLANT_MAX).div_euclid(chunk_u))
    else {
        return (out, 0);
    };
    let Some(high_x) =
        state.position.chunk[0].checked_add((body.high[0].saturating_add(facets::R_PLANT_MAX) - 1).div_euclid(chunk_u))
    else {
        return (out, 0);
    };
    let Some(low_z) =
        state.position.chunk[2].checked_add(body.low[2].saturating_sub(facets::R_PLANT_MAX).div_euclid(chunk_u))
    else {
        return (out, 0);
    };
    let Some(high_z) =
        state.position.chunk[2].checked_add((body.high[2].saturating_add(facets::R_PLANT_MAX) - 1).div_euclid(chunk_u))
    else {
        return (out, 0);
    };
    let mut len = 0usize;
    for cx in low_x..=high_x {
        for cz in low_z..=high_z {
            let col = ColumnPos::new(cx, cz);
            if col.in_chunk_world() && len < out.len() {
                out[len] = col;
                len += 1;
            }
        }
    }
    (out, len)
}

/// Whether the client holds every in-world chunk that the faceted step of `reach` at `state` may
/// read ([`facets::Reach::step_chunks`], which the server waits for too), with current resident data and a loaded
/// [`ChunkGround`], plus every in-world plant-owner column within `+R_PLANT_MAX` horizontally when standing plants
/// are active.
fn holds_faceted_box<T: Terrain>(
    reach: &facets::Reach,
    state: &ActorState,
    terrain: &T,
    plants: &RefCell<ReplayPlants>,
) -> bool {
    let Some((low, high)) = reach.step_chunks(&state.position) else {
        return false;
    };
    let chunks_held = (low.x..=high.x).all(|x| {
        (low.y..=high.y).all(|y| {
            (low.z..=high.z).all(|z| {
                let chunk = ChunkPos::new(x, y, z);
                !chunk.in_world()
                    || (matches!(terrain.chunk_held(chunk), ChunkHeld::Resident(_))
                        && terrain.chunk_ground(chunk).is_some()
                        && matches!(terrain.collision(chunk.voxel(0)), Collision::Voxel(_)))
            })
        })
    });
    if !chunks_held {
        return false;
    }
    if terrain.plant_rules().is_some() {
        let habitus = reach.habitus();
        let body = facets::BodyBox::new(habitus.radius, habitus.height).at(facets::feet_of(&state.position));
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "chunk edge in facet units")]
        let chunk_u = EDGE as i32 * facets::VOXEL;
        // The columns along x and along z whose plants may stand in the body's way, past what its step reads.
        let span = |axis: usize, side: i32| {
            let past = side.saturating_add(facets::R_PLANT_MAX);
            let low = body.low[axis].saturating_sub(past).div_euclid(chunk_u);
            let high = (body.high[axis].saturating_add(past) - 1).div_euclid(chunk_u);
            Some(state.position.chunk[axis].checked_add(low)?..=state.position.chunk[axis].checked_add(high)?)
        };
        let (Some(columns_x), Some(columns_z)) = (span(0, reach.most.side[0]), span(2, reach.most.side[1])) else {
            return false;
        };
        for cx in columns_x {
            for cz in columns_z.clone() {
                let col = ColumnPos::new(cx, cz);
                if col.in_chunk_world() && plants.borrow_mut().get_or_fetch(terrain, col).is_none() {
                    terrain.note_gap();
                    return false;
                }
            }
        }
    }
    true
}

/// Whether the client holds every chunk of the world that the box of an actor of `habitus` at `state` touches,
/// a chunk outside the world counting as held, as the server's does.
fn holds_box<T: Terrain>(habitus: &MorkHabitus, state: &ActorState, terrain: &T) -> bool {
    let (radius, height) = (habitus.radius, habitus.height);
    let (Some(low), Some(high)) =
        (state.position.moved([-radius, 0.0, -radius]), state.position.moved([radius, height, radius]))
    else {
        return false;
    };
    (low.chunk[0]..=high.chunk[0]).all(|x| {
        (low.chunk[1]..=high.chunk[1]).all(|y| {
            (low.chunk[2]..=high.chunk[2]).all(|z| {
                let chunk = ChunkPos::new(x, y, z);
                !chunk.in_world() || matches!(terrain.chunk_held(chunk), ChunkHeld::Resident(_))
            })
        })
    })
}

/// Accounts for a removed unresolved build entry (rollback or unjudged fallback).
fn account_removed(counts: &mut MorkBuildCounts, entry: Entry) {
    if entry.judgement == Some(Judgement::Landed) {
        counts.rollbacks = counts.rollbacks.saturating_add(1);
    } else if entry.judgement.is_none() {
        counts.unjudged_fallback = counts.unjudged_fallback.saturating_add(1);
    }
}

/// The player's own replay: the inputs sent and not yet applied, what is shown, and what the replays
/// came to. Its storage is its own size, set by the content's bounds: it allocates nothing.
pub struct Predictor {
    ring: [Sent; REPLAY_RING],
    first: usize,
    len: usize,
    /// The sequence number last recorded, to see a hole in the sequence.
    last_seq: u32,
    /// The stamp of the input last recorded, to tell when a build followed a stamp gap.
    last_stamp: Option<u64>,
    /// Until the server has applied this sequence, nothing is replayed.
    fence: u32,
    refused_seen: u32,
    cursor: Option<Cursor>,
    shown: Option<Horizon>,
    /// The pose last published, and whether it was the server's.
    published: Option<(ActorState, bool)>,
    /// Whether the next base is the first since a reset.
    seeding: bool,
    /// The builds sent and not yet settled, which a replay lays over the replica.
    builds: Builds,
    /// Owned copies of resident faceted grounds touched by predicted edits (`PatchedGrounds`).
    patched: RefCell<PatchedGrounds>,
    /// Speculative plant removals derived from predicted digs' cleared voxels (`PatchedPlants`).
    patched_plants: PatchedPlants,
    /// Fixed-size per-replay cache of `ColumnPlants`, cleared at every `rebase_faceted`/`extend`.
    replay_plants: RefCell<ReplayPlants>,
    /// Authoritative standing-plant masks around the actor from the last faceted replay, used to
    /// catch live removals arriving before the next `Actors` frame for the pre-step grounding check.
    last_live_plant_snap: [(ColumnPos, u8); 4],
    last_live_plant_snap_len: u8,
    /// Reusable facet cell scratch buffer for prediction replays, allocated once per world.
    cells: Option<Box<facets::Cells>>,
    /// The newest build whose first judgement lets the own strike play, drained by the caller.
    strike_to_start: Option<(u32, BuildKind)>,
    /// The tick of the newest frame heard, which the other actors are as of.
    frame_tick: u64,
    /// The server's tick rate as the last replay was handed it, which the eyes of one in a change of stance need.
    tick_hz: u32,
    counts: MorkPredictionCounts,
    build_counts: MorkBuildCounts,
}

impl Default for Predictor {
    fn default() -> Self {
        Self::new()
    }
}

impl Predictor {
    #[allow(clippy::large_stack_arrays)] // Fixed inline ring in the process block (D-PSG42SGCEEZ762OS): never heap-allocated.
    pub const fn new() -> Self {
        Self {
            ring: [Sent { seq: 0, stamp: 0, input: NO_INPUT, build: None }; REPLAY_RING],
            first: 0,
            len: 0,
            last_seq: 0,
            last_stamp: None,
            fence: 0,
            refused_seen: 0,
            cursor: None,
            shown: None,
            published: None,
            seeding: true,
            builds: Builds::new(),
            patched: RefCell::new(PatchedGrounds::new()),
            patched_plants: PatchedPlants::new(),
            replay_plants: RefCell::new(ReplayPlants::new()),
            last_live_plant_snap: [(ColumnPos::new(0, 0), 0); 4],
            last_live_plant_snap_len: 0,
            cells: None,
            strike_to_start: None,
            frame_tick: 0,
            tick_hz: 1,
            counts: MorkPredictionCounts::NONE,
            build_counts: MorkBuildCounts::NONE,
        }
    }

    pub fn counts(&self) -> &MorkPredictionCounts {
        &self.counts
    }

    pub fn build_counts(&self) -> &MorkBuildCounts {
        &self.build_counts
    }

    /// How many inputs wait for the server's word.
    pub fn pending(&self) -> usize {
        self.len
    }

    /// Whether a build sent now would be judged by the replay.
    pub fn live(&self) -> bool {
        self.fence == 0 && self.cursor.is_some() && self.len < REPLAY_RING
    }

    /// The account of the predicted builds, which what is drawn of a block they write asks.
    pub fn builds(&self) -> &Builds {
        &self.builds
    }

    /// How many predicted builds are still tracked (pending, applied, or waiting for their chunk version).
    pub fn pending_builds(&self) -> usize {
        self.builds.len()
    }

    /// Takes the newest build whose first judgement allows the own strike to play, if any: none for one who lies or
    /// is on the way, who has no such swing.
    pub fn take_strike(&mut self) -> Option<(u32, BuildKind)> {
        let (seq, kind) = self.strike_to_start.take()?;
        (!self.lies_by(seq)).then_some((seq, kind))
    }

    /// Whether the player lies as far as the client knows as input `seq` is taken: as the pose published has it, or
    /// for a lying down sent before it that no replay has taken yet.
    fn lies_by(&self, seq: u32) -> bool {
        let taken = self.cursor.as_ref().map_or(0, |cursor| cursor.taken);
        self.published.is_some_and(|(state, _)| state.mode.lies())
            || (taken..self.len)
                .map(|at| self.kept(at))
                .any(|sent| sent.seq < seq && sent.input.action == Action::LieDown)
    }

    /// Active 4-bit speculative plant removal mask for `column` (`PatchedPlants::active_mask`).
    pub fn predicted_plant_mask(&self, column: ColumnPos) -> u8 {
        self.patched_plants.active_mask(column)
    }

    /// Number of speculative plant removals currently held (`PatchedPlants::len`).
    pub fn patched_plants_len(&self) -> usize {
        self.patched_plants.len()
    }

    /// A world of `table`'s blocks is held, in which at most `capacity` builds are kept an account of
    /// (`MorkSessionSpec::predicted_builds`, at most `MAX_PREDICTED_BUILDS`).
    pub fn begin_world(&mut self, capacity: u32, table: &MorkBlockTable) {
        assert!(capacity <= MAX_PREDICTED_BUILDS, "the session spec holds the table's ceiling");
        self.builds.open(capacity as usize, table);
        self.patched.borrow_mut().open(capacity as usize * MAX_EDIT_CHUNKS);
        self.patched_plants.open(capacity as usize);
        self.replay_plants.borrow_mut().open();
        self.last_live_plant_snap_len = 0;
        if self.cells.is_none() {
            // Room for the replays, each of which sets the limit of its world (`Terrain::walk_limit`).
            self.cells = Some(Box::new(facets::Cells::new(facets::Limit::LEVEL)));
        }
    }

    /// The account kept of the build of `seq`, if it is kept.
    pub fn entry(&self, seq: u32) -> Option<Entry> {
        self.builds.get(seq)
    }

    /// The server said the build of `seq` landed, making its chunk's version `version`; whether the build is
    /// kept an account of.
    pub fn land(&mut self, seq: u32, version: u32) -> bool {
        let landed = self.builds.land(seq, version);
        if landed {
            self.patched_plants.land(seq, version);
        }
        landed
    }

    /// An edit the session's stream told of (`Builds::hear`): the replica takes it, and the entries of its
    /// voxel note it.
    pub fn hear(&mut self, edit: &ChunkEntry) {
        let at = edit.pos.voxel(usize::from(edit.index));
        self.builds.hear(at, edit.version);
        self.patched_plants.hear(at, edit.voxel);
    }

    /// Lets go of entries whose chunk the replica no longer tracks, and of landed ones whose version
    /// the replica now holds resident (`Builds::leave`).
    pub fn leave(&mut self, mut held: impl FnMut(ChunkPos) -> ChunkHeld) {
        self.builds.leave(&mut held);
        self.patched_plants.leave_absent(held);
    }

    /// Lets go of every entry belonging to `chunk` (`Builds::leave_chunk`).
    pub fn leave_chunk(&mut self, chunk: ChunkPos) {
        self.builds.leave_chunk(chunk);
        self.patched_plants.leave_chunk(chunk);
    }

    /// Syncs the replica's shown slots and dirty plant columns with the entries currently writing
    /// the view.
    pub fn sync_overlays(&mut self, replica: &mut Replica) {
        replica.begin_overlay_sync();
        replica.clear_unwritten_overlays(|chunk, resident| self.builds.has_writing_entries(chunk, resident));
        self.builds.for_each_written_chunk(
            replica,
            |r, chunk| r.chunk(chunk).map(|c| c.state.version),
            Replica::set_overlay,
        );
        replica.finish_overlay_sync();
        if replica.is_faceted() {
            let table = replica.table();
            let frame_tick = self.frame_tick;
            self.patched_plants.reconcile(
                table,
                frame_tick,
                |chunk| replica.chunk_held(chunk),
                |chunk| replica.heard_version(chunk),
                |at| replica.voxel(at),
                |id| {
                    if !replica.column_is_followed(id.column) {
                        return ServerPlant::Unfollowed;
                    }
                    match replica.column_plant_mask(id.column) {
                        None => ServerPlant::Cold,
                        Some(mask) if (mask & (1u8 << id.cell)) != 0 => ServerPlant::Removed,
                        Some(_) => ServerPlant::Standing,
                    }
                },
            );
            self.patched_plants.sync_dirty_columns(replica);
        }
    }

    /// Updates the shown-slot high-water mark, wait counts/durations, and overlay/remesh job counts
    /// in `MorkBuildCounts`.
    pub fn sync_shown_stats(
        &mut self,
        high_water: u32,
        waits_delta: u64,
        wait_ns_delta: u64,
        wait_ns_max: u64,
        overlay_jobs_delta: u64,
        shown_remeshes_delta: u64,
    ) {
        self.build_counts.shown_slots_high_water = self.build_counts.shown_slots_high_water.max(high_water);
        self.build_counts.shown_slot_waits = self.build_counts.shown_slot_waits.saturating_add(waits_delta);
        self.build_counts.shown_slot_wait_ns_total =
            self.build_counts.shown_slot_wait_ns_total.saturating_add(wait_ns_delta);
        self.build_counts.shown_slot_wait_ns_max = self.build_counts.shown_slot_wait_ns_max.max(wait_ns_max);
        self.build_counts.overlay_jobs = self.build_counts.overlay_jobs.saturating_add(overlay_jobs_delta);
        self.build_counts.shown_remeshes = self.build_counts.shown_remeshes.saturating_add(shown_remeshes_delta);
    }

    /// What a player looking along `look` aims at, with an actor of `habitus`: from where the server will be
    /// told the player stands at the horizon, in the world the entries that write make with `terrain` (aim,
    /// replay collision and the drawn overlay each read the replica by rules of their own). While the server's
    /// pose is shown (or the replay is fenced) there is no horizon, and the aim is from `server`, the player as the
    /// server told it. The eyes are those of the stance of whichever is aimed from.
    pub fn aim<T: Terrain>(&self, habitus: &MorkHabitus, look: Look, server: &ActorState, terrain: &T) -> Option<Aim> {
        let from = match self.shown {
            Some(shown) if self.fence == 0 => {
                ActorState { position: told_position(&shown.state.position), ..shown.state }
            }
            _ => *server,
        };
        let (pose, eye) = (from.position, eye_height(habitus, &from, self.tick_hz));
        let overlaid = Overlaid { terrain, builds: &self.builds };
        if terrain.is_faceted() {
            let mut patched = self.patched.borrow_mut();
            let _ = view::sync_patched(&overlaid, &mut patched, false);
            drop(patched);
            let patched = self.patched.borrow();
            let view = FacetedOverlaid {
                overlaid,
                patched: &patched,
                patched_plants: &self.patched_plants,
                plants: None,
                strict_ground: false,
            };
            return view::aim_faceted(&view, habitus, look, &pose, eye);
        }
        view::aim(&overlaid, habitus, look, &pose, eye)
    }

    /// The tick of the pose shown last, if that was an unfenced replay: a target never goes back before it.
    pub fn horizon(&self) -> Option<u64> {
        (self.fence == 0).then_some(self.shown?.tick)
    }

    /// The tick of the newest frame heard (`base.tick` of the last `rebase`).
    pub fn frame_tick(&self) -> u64 {
        self.frame_tick
    }

    /// Records the newest build whose first judgement lets the own strike play.
    fn offer_strike(&mut self, seq: u32, kind: BuildKind) {
        if self.strike_to_start.is_none_or(|(current, _)| seq > current) {
            self.strike_to_start = Some((seq, kind));
        }
    }

    /// The player is somewhere else, or at a new join: what was sent was of a place left, and what was
    /// shown is not what comes next, nor is a pose of it a jump from what was published (resets are counted
    /// apart). The sequence goes on, as the connection's does.
    pub fn reset(&mut self) {
        self.builds.drop_pending();
        self.patched_plants.drop_pending();
        self.last_live_plant_snap_len = 0;
        self.first = 0;
        self.len = 0;
        self.last_stamp = None;
        self.fence = 0;
        self.refused_seen = 0;
        self.strike_to_start = None;
        self.cursor = None;
        self.shown = None;
        self.published = None;
        self.seeding = true;
        self.counts.resets = self.counts.resets.saturating_add(1);
    }

    /// A new session: nothing of the last is kept, the counts included.
    pub fn begin_session(&mut self) {
        *self = Self::new();
    }

    /// The world session ended while the connection stays up: drop the ring, cursor and sequence high-water so a
    /// world opened later starts its ring afresh without a false hole across inputs sent without a world. Keeps
    /// `refused_seen`, as the server's `Pilot` keeps echoing the connection's last `refused_seq`.
    pub fn end_world(&mut self) {
        self.builds.close();
        self.patched.borrow_mut().close();
        self.patched_plants.close();
        self.replay_plants.borrow_mut().close();
        self.last_live_plant_snap_len = 0;
        self.cells = None;
        self.first = 0;
        self.len = 0;
        self.last_seq = 0;
        self.last_stamp = None;
        self.fence = 0;
        self.strike_to_start = None;
        self.cursor = None;
        self.shown = None;
        self.published = None;
        self.seeding = true;
    }

    /// Clears the counters and high-waters at the start of a measured or settled window, keeping the ring and horizon intact.
    pub fn clear_counts(&mut self) {
        self.counts = MorkPredictionCounts::NONE;
        self.build_counts = MorkBuildCounts::NONE;
    }

    /// An input the server was sent, in the order it was sent.
    pub fn record(&mut self, sent: Sent) {
        let hole = self.last_seq != 0 && sent.seq != self.last_seq.wrapping_add(1);
        let after_stamp_gap = self.last_stamp.is_some_and(|prev| sent.stamp > prev.saturating_add(1));
        self.last_seq = sent.seq;
        self.last_stamp = Some(sent.stamp);
        if let Some(build) = sent.build {
            if matches!(build, Build::StrikePlant { .. }) {
                // Plant strikes are server-authoritative only: no HP or felling prediction,
                // no voxel overlay, no speculative plant removal; play the break swing only.
                self.offer_strike(sent.seq, build.kind());
            } else {
                self.build_counts.sent = self.build_counts.sent.saturating_add(1);
                // Judged where the replay takes it, which a build with no live unfenced replay to go on from, or one
                // that is lost to it, is not.
                let replayed = self.live() && !hole;
                let initial = (!replayed).then_some(Judgement::Unjudged(Cause::Fallback));
                if self.builds.insert_with_gap(sent.seq, build, initial, after_stamp_gap) {
                    let len = u32::try_from(self.builds.len()).expect("table length fits u32");
                    self.build_counts.entries_high_water = self.build_counts.entries_high_water.max(len);
                    if initial.is_some() {
                        self.build_counts.unjudged_fallback = self.build_counts.unjudged_fallback.saturating_add(1);
                        self.offer_strike(sent.seq, build.kind());
                    }
                } else {
                    self.build_counts.unjudged_table_full = self.build_counts.unjudged_table_full.saturating_add(1);
                    // Untracked: its strike plays on as before this slice.
                    self.offer_strike(sent.seq, build.kind());
                }
            }
        }
        if hole {
            self.counts.holes = self.counts.holes.saturating_add(1);
            self.lose(sent.seq);
        } else if self.len == REPLAY_RING {
            self.counts.ring_overflows = self.counts.ring_overflows.saturating_add(1);
            self.lose(sent.seq);
        } else {
            self.ring[(self.first + self.len) % REPLAY_RING] = sent;
            self.len += 1;
        }
    }

    /// Records a refusal of `seq` (from either an `Actors` frame's `refused_seq` or a `Builds`
    /// outcome's `Refused` span), fencing replays until the server applies past it. Only a newer
    /// refused sequence than already seen counts and raises the fence, so an outcome and a frame
    /// naming the same refusal fence once. Returns whether `seq` was a newly seen refusal.
    fn note_refusal(&mut self, seq: u32) -> bool {
        if seq != 0 && seq > self.refused_seen {
            self.refused_seen = seq;
            self.counts.refusals = self.counts.refusals.saturating_add(1);
            self.fence = self.fence.max(seq);
            return true;
        }
        false
    }

    /// Matches a server `BuildOutcome` against the unresolved entries in the build table (ignoring
    /// unknown seqs and repeats of already-applied outcomes), updates counts, clears dropped builds
    /// from the replay ring, and raises the walk fence for newly refused pending builds. Returns
    /// whether a newly seen pending refusal fenced the predictor (the caller defers any fallback
    /// publication until the end of the pump if no fresh `rebase` arrives).
    pub fn on_build_outcome(&mut self, outcome: BuildOutcome) -> bool {
        match outcome {
            BuildOutcome::Landed { seq, version, others } => {
                let Some(prior) = self.builds.land_unresolved(seq, version, others) else {
                    return false;
                };
                self.patched_plants.land(seq, version);
                self.build_counts.outcomes_landed = self.build_counts.outcomes_landed.saturating_add(1);
                match prior.judgement {
                    Some(Judgement::Denied(_)) => {
                        self.build_counts.mispredicted_landed = self.build_counts.mispredicted_landed.saturating_add(1);
                    }
                    None => {
                        self.build_counts.unjudged_fallback = self.build_counts.unjudged_fallback.saturating_add(1);
                        self.offer_strike(seq, prior.build.kind());
                    }
                    Some(Judgement::Landed | Judgement::Unjudged(_)) => {}
                }
                false
            }
            BuildOutcome::Denied { seq, reason } => {
                let Some(entry) = self.builds.remove_unresolved(seq) else {
                    return false;
                };
                self.patched_plants.remove_seq(seq);
                let slot = &mut self.build_counts.outcomes_denied[reason.index()];
                *slot = slot.saturating_add(1);
                if entry.after_stamp_gap {
                    self.build_counts.denials_after_stamp_gap =
                        self.build_counts.denials_after_stamp_gap.saturating_add(1);
                }
                if entry.judgement == Some(Judgement::Landed) {
                    let mis = &mut self.build_counts.mispredicted_denied[reason.index()];
                    *mis = mis.saturating_add(1);
                }
                if self.strike_to_start.is_some_and(|(s, _)| s == seq) {
                    self.strike_to_start = None;
                }
                account_removed(&mut self.build_counts, entry);
                false
            }
            BuildOutcome::Unstored { seq } => {
                let Some(entry) = self.builds.remove_unresolved(seq) else {
                    return false;
                };
                self.patched_plants.remove_seq(seq);
                self.build_counts.outcomes_unstored = self.build_counts.outcomes_unstored.saturating_add(1);
                if self.strike_to_start.is_some_and(|(s, _)| s == seq) {
                    self.strike_to_start = None;
                }
                account_removed(&mut self.build_counts, entry);
                false
            }
            BuildOutcome::Dropped { first, last } => self.on_build_span(first, last, false),
            BuildOutcome::Refused { first, last } => self.on_build_span(first, last, true),
            BuildOutcome::Struck { .. } | BuildOutcome::Felled { .. } => false,
        }
    }

    /// Handles a `Dropped` (`refused = false`) or `Refused` (`refused = true`) outcome span; returns
    /// whether a newly seen pending refusal fenced the predictor.
    fn on_build_span(&mut self, first: u32, last: u32, refused: bool) -> bool {
        if self.strike_to_start.is_some_and(|(s, _)| s >= first && s <= last) {
            self.strike_to_start = None;
        }
        let mut max_pending_refused = 0u32;
        for at in 0..self.len {
            let sent = &mut self.ring[(self.first + at) % REPLAY_RING];
            if sent.seq >= first && sent.seq <= last {
                if refused {
                    max_pending_refused = max_pending_refused.max(sent.seq);
                } else {
                    sent.build = None;
                }
            }
        }
        let build_counts = &mut self.build_counts;
        self.builds.remove_unresolved_in(first, last, |entry| {
            if refused {
                build_counts.outcomes_refused = build_counts.outcomes_refused.saturating_add(1);
                if entry.state == State::Pending {
                    max_pending_refused = max_pending_refused.max(entry.seq);
                }
            } else {
                build_counts.outcomes_dropped = build_counts.outcomes_dropped.saturating_add(1);
            }
            account_removed(build_counts, entry);
        });
        self.patched_plants.remove_unresolved_in(first, last);
        max_pending_refused != 0 && self.note_refusal(max_pending_refused)
    }

    /// Publishes a fenced fallback to `told` when a refusal fenced the predictor in a pump with no
    /// fresh `rebase`: clears `cursor` and `shown` and records the authority publication (`Why::Fenced`).
    pub fn fall_back_fenced(&mut self, told: ActorState) -> Shown {
        self.shown = None;
        self.cursor = None;
        self.fall_back(told, Why::Fenced)
    }

    /// Inputs through `seq` cannot be replayed whole: what was kept is let go, and the server's pose is
    /// shown until it has applied past them. The inputs that follow are still kept.
    fn lose(&mut self, seq: u32) {
        self.first = 0;
        self.len = 0;
        self.fence = self.fence.max(seq);
        self.cursor = None;
    }

    /// Retires acknowledged inputs, builds, and speculative plant removals up to `base`, and
    /// reconciles held plant patches against the live replica.
    fn retire_for_base<T: Terrain>(&mut self, base: &Base, terrain: &T) {
        self.note_refusal(base.refused_seq);
        self.strip_stalled(base.applied_seq, base.stalled_seq);
        while self.len > 0 && self.ring[self.first].seq <= base.applied_seq {
            self.first = (self.first + 1) % REPLAY_RING;
            self.len -= 1;
        }
        // What the server has applied is its world at the base, and what the replica holds has no need of a guess.
        let (unjudged, retired_strike) = self.builds.retire(base.applied_seq);
        self.patched_plants.retire(base.applied_seq);
        self.build_counts.unjudged_fallback = self.build_counts.unjudged_fallback.saturating_add(unjudged);
        if let Some((seq, kind)) = retired_strike {
            self.offer_strike(seq, kind);
        }
        let patched_plants = &mut self.patched_plants;
        self.builds.cover_and_expire(base.tick, base.applied_seq, base.refused_seq, &mut self.build_counts, |seq| {
            patched_plants.remove_seq(seq);
        });
        self.builds.leave(|chunk| terrain.chunk_held(chunk));
        self.patched_plants.leave_absent(|chunk| terrain.chunk_held(chunk));
        self.reconcile_plants(terrain, base.tick);
        self.frame_tick = base.tick;
    }

    /// Replays from `base` to `target`, the tick the pose is for, and says what to show. A `target`
    /// before the pose shown last is taken as that, so that a lead that shrinks does not move the player
    /// back, and a `target` the base has passed is the base's own tick (a replay of no steps). Each fresh
    /// base is replayed once; `extend` takes a later target on the same base.
    pub fn rebase<T: Terrain + Crowd>(&mut self, base: &Base, target: u64, rules: &Rules<'_>, terrain: &T) -> Shown {
        self.tick_hz = tick_hz_of(rules.step_seconds);
        self.retire_for_base(base, terrain);
        let seed = std::mem::take(&mut self.seeding);
        if seed {
            self.counts.seeds = self.counts.seeds.saturating_add(1);
        } else {
            self.counts.eligible = self.counts.eligible.saturating_add(1);
        }
        let shown = self.shown.take();
        self.cursor = None;
        if self.fence != 0 && base.applied_seq < self.fence {
            self.counts.fenced = self.counts.fenced.saturating_add(1);
            return self.authority(base, Why::Fenced);
        }
        self.fence = 0;
        let target = target.max(shown.map_or(0, |shown| shown.tick)).max(base.tick);
        let steps = target - base.tick;
        if steps > REPLAY_RING as u64 {
            self.counts.too_far = self.counts.too_far.saturating_add(1);
            return self.authority(base, Why::TooFar);
        }
        let mut cursor = Cursor {
            tick: base.tick,
            state: base.state,
            held: base.held,
            taken: 0,
            base: base.state,
            coarse_pitch: base.state.mode.changes(),
            plant_snap: [(ColumnPos::new(0, 0), 0); 4],
            plant_snap_len: 0,
        };
        // The pending builds are in the replay's world only as it takes them, each at its own step.
        // Keep their judgements to put back if the replay gives up over a gap.
        let untaken = self.untaken_seq(cursor.taken);
        let saved = self.builds.start_replay(untaken);
        self.patched_plants.start_replay(untaken);
        let RebaseOutcome { matched, stepped, more } = if terrain.is_faceted() {
            match self.rebase_faceted(shown, seed, &mut cursor, target, rules, terrain) {
                Ok(ok) => ok,
                Err(done) => {
                    self.builds.restore_pending(&saved);
                    self.patched_plants.restore_pending();
                    return self.missing(base, done);
                }
            }
        } else {
            let mut stepped = 0u32;
            // Through what was shown first, to see how the server's word and the replay differ.
            let matched = match shown {
                Some(shown) if shown.tick >= base.tick => {
                    let Some(taken) = self.advance(&mut cursor, shown.tick, rules, terrain) else {
                        self.builds.restore_pending(&saved);
                        self.patched_plants.restore_pending();
                        return self.missing(base, 0);
                    };
                    stepped = taken;
                    Some((shown, cursor.state, cursor.coarse_pitch))
                }
                Some(_) => {
                    self.counts.unmatched_overtaken = self.counts.unmatched_overtaken.saturating_add(1);
                    None
                }
                None => {
                    if !seed {
                        self.counts.unmatched_unshown = self.counts.unmatched_unshown.saturating_add(1);
                    }
                    None
                }
            };
            let Some(more) = self.advance(&mut cursor, target, rules, terrain) else {
                self.builds.restore_pending(&saved);
                self.patched_plants.restore_pending();
                return self.missing(base, stepped);
            };
            RebaseOutcome { matched, stepped, more }
        };
        let remaining = self.untaken_seq(cursor.taken);
        self.builds.restore_untaken(remaining);
        self.patched_plants.restore_untaken(remaining);
        if let Some((seq, kind)) = self.builds.commit_first_judgements(&saved, &mut self.build_counts) {
            self.offer_strike(seq, kind);
        }
        self.count_steps(stepped + more);
        if let Some((shown, replayed, coarse_pitch)) = matched {
            self.compare(&shown.state, &replayed, shown.coarse_pitch || coarse_pitch);
        }
        self.cursor = Some(cursor);
        self.show(cursor.state, cursor.coarse_pitch, target)
    }

    /// The server's stalls dropped the action and the build of every input they took, and a stall takes a prefix of
    /// the queue: so every kept input past `applied_seq` through `stalled_seq` loses both here, keeping its levels,
    /// for the replay to fold what the server did, and its pending build entry stops writing.
    ///
    /// A client that hears several words of the server before it replays takes each one's stall through here, for a
    /// later word's applying past an input must not take from the replay that the server's stall dropped it.
    pub fn strip_stalled(&mut self, applied_seq: u32, stalled_seq: u32) {
        if stalled_seq <= applied_seq {
            return;
        }
        for at in 0..self.len {
            let sent = &mut self.ring[(self.first + at) % REPLAY_RING];
            if sent.seq > applied_seq && sent.seq <= stalled_seq {
                sent.build = None;
                sent.input.action = Action::None;
            }
        }
        self.builds.stall(applied_seq, stalled_seq);
        self.patched_plants.stall(applied_seq, stalled_seq);
    }

    /// Takes the same base on to a later `target`, with the inputs sent since; no new base, so nothing
    /// is compared. `None` for no replay to go on from, whose pose is the server's.
    pub fn extend<T: Terrain + Crowd>(&mut self, target: u64, rules: &Rules<'_>, terrain: &T) -> Option<Shown> {
        self.builds.leave(|chunk| terrain.chunk_held(chunk));
        self.patched_plants.leave_absent(|chunk| terrain.chunk_held(chunk));
        self.reconcile_plants(terrain, self.frame_tick);
        if self.fence != 0 {
            self.cursor = None;
            self.shown = None;
            return None;
        }
        let mut cursor = self.cursor.take()?;
        let shown = self.shown?;
        if target <= shown.tick {
            self.cursor = Some(cursor);
            return Some(Shown::Predicted(shown.state));
        }
        if target.saturating_sub(self.frame_tick) > REPLAY_RING as u64 {
            self.shown = None;
            self.counts.too_far = self.counts.too_far.saturating_add(1);
            return Some(self.fall_back(cursor.base, Why::TooFar));
        }
        let untaken = self.untaken_seq(cursor.taken);
        let saved = self.builds.start_replay(untaken);
        self.patched_plants.start_replay(untaken);
        let steps = if let Some(walk) = terrain.walk_limit() {
            let mut cells = self.cells.take().unwrap_or_else(|| Box::new(facets::Cells::new(walk)));
            cells.set_limit(walk);
            let (reach, out) = {
                let mut replay = facets::Replay::new(&mut cells);
                if let Some(reach) = self.start_faceted_replay(rules, terrain, &mut cursor, &mut replay) {
                    let out = self.advance_faceted(&mut replay, &reach, &mut cursor, target, rules, terrain);
                    (Some(reach), out)
                } else {
                    (None, None)
                }
            };
            self.cells = Some(cells);
            if let (Some(reach), Some(_)) = (reach, out) {
                self.record_plant_snaps(&reach, &mut cursor, terrain);
            }
            out
        } else {
            self.advance(&mut cursor, target, rules, terrain)
        };
        let Some(steps) = steps else {
            self.builds.restore_pending(&saved);
            self.patched_plants.restore_pending();
            self.shown = None;
            self.counts.stalls = self.counts.stalls.saturating_add(1);
            return Some(self.fall_back(cursor.base, Why::Missing));
        };
        let remaining = self.untaken_seq(cursor.taken);
        self.builds.restore_untaken(remaining);
        self.patched_plants.restore_untaken(remaining);
        if let Some((seq, kind)) = self.builds.commit_first_judgements(&saved, &mut self.build_counts) {
            self.offer_strike(seq, kind);
        }
        self.count_steps(steps);
        self.cursor = Some(cursor);
        Some(self.show(cursor.state, cursor.coarse_pitch, target))
    }

    /// Steps `cursor` to `to`, each tick taking the inputs due as the server's pilot does: the newest
    /// intent up to and including the first that builds or acts on a ladder, the rest waiting for the next tick. The
    /// inputs stay kept, for the next base to retire by the server's word. A build taken is judged, by
    /// the rules the server judges it by, in the world the entries before it make, and writes that world from
    /// then on if it lands. `None` where a step asked for what the client cannot vouch for, whose steps are to be
    /// thrown away.
    fn advance<T: Terrain + Crowd>(
        &mut self,
        cursor: &mut Cursor,
        to: u64,
        rules: &Rules<'_>,
        terrain: &T,
    ) -> Option<u32> {
        let mut steps = 0;
        while cursor.tick < to {
            let tick = cursor.tick + 1;
            let waiting = (cursor.taken..self.len).map(|at| self.kept(at)).map(|sent| (sent.stamp, sent.keeps_place()));
            let taken = applied_at(waiting, tick);
            let intent = if taken > 0 {
                let last = *self.kept(cursor.taken + taken - 1);
                let applied = cursor.held.apply(last.input);
                cursor.taken += taken;
                cursor.coarse_pitch = false;
                if let Some(build) = last.build {
                    self.judge(last.seq, build, tick, &cursor.state, rules, terrain);
                }
                applied
            } else {
                cursor.held.go_quiet(rules.stale_after_ticks);
                cursor.held.intent()
            };
            terrain.clear_gap();
            let world = Overlaid { terrain, builds: &self.builds };
            cursor.state = step(rules.habitus, rules.step_seconds, &cursor.state, intent, &world);
            // A step that reads no voxel (flying through blocks) raises no gap, so what the box touches is
            // held, whatever the mode, as the server waits for the chunks around the actor.
            if terrain.gap() || !holds_box(rules.habitus, &cursor.state, terrain) {
                return None;
            }
            cursor.tick = tick;
            steps += 1;
        }
        Some(steps)
    }

    /// Reconciles speculative plant removals against the server's current state of each plant and
    /// its support voxel (`PatchedPlants::reconcile`). No-op when empty or non-faceted.
    fn reconcile_plants<T: Terrain>(&mut self, terrain: &T, frame_tick: u64) {
        if self.patched_plants.is_empty() || !terrain.is_faceted() {
            return;
        }
        self.patched_plants.reconcile(
            terrain.table(),
            frame_tick,
            |chunk| terrain.chunk_held(chunk),
            |chunk| terrain.heard_version(chunk),
            |at| terrain.voxel(at),
            |id| match terrain.plant_column(id.column) {
                None => ServerPlant::Cold,
                Some(col) if col.plants[usize::from(id.cell)].is_none() => ServerPlant::Removed,
                Some(_) => ServerPlant::Standing,
            },
        );
    }

    /// Snapshots both effective (predicted) and authoritative standing-plant masks of the `<= 4`
    /// plant-owner columns overlapping `cursor.state` using `self.replay_plants`, so a removal
    /// arriving before the next `extend` or `rebase` triggers the pre-step grounding recheck.
    fn record_plant_snaps<T: Terrain>(&mut self, reach: &facets::Reach, cursor: &mut Cursor, terrain: &T) {
        if terrain.plant_rules().is_none() {
            return;
        }
        let (cols, col_len) = plant_columns_for(reach, &cursor.state);
        cursor.plant_snap_len = 0;
        self.last_live_plant_snap_len = 0;
        for &col in &cols[..col_len] {
            if let Some(raw) = self.replay_plants.borrow_mut().get_or_fetch(terrain, col) {
                let live = raw.standing_mask();
                let eff = self.patched_plants.apply(col, raw).standing_mask();
                cursor.plant_snap[usize::from(cursor.plant_snap_len)] = (col, eff);
                cursor.plant_snap_len += 1;
                self.last_live_plant_snap[usize::from(self.last_live_plant_snap_len)] = (col, live);
                self.last_live_plant_snap_len += 1;
            }
        }
    }

    /// Prepares faceted replay caches (dropping any cached plant columns so live removals arriving
    /// since the previous replay take effect, syncing patched chunks, and rechecking `grounded`
    /// via `facets::bears` once before stepping so a player never jumps off a rock that was
    /// removed) and returns the actor's reach, or `None` if patched storage is full or replay
    /// sweeps run out. Shared by [`Self::rebase_faceted`] and [`Self::extend`].
    fn start_faceted_replay<T: Terrain + Crowd>(
        &mut self,
        rules: &Rules<'_>,
        terrain: &T,
        cursor: &mut Cursor,
        replay: &mut facets::Replay<'_>,
    ) -> Option<facets::Reach> {
        let reach = facets::Reach::of(rules.habitus, tick_hz_of(rules.step_seconds), replay.limit());
        self.replay_plants.borrow_mut().clear();
        let synced = {
            let overlaid = Overlaid { terrain, builds: &self.builds };
            let mut patched = self.patched.borrow_mut();
            view::sync_patched(&overlaid, &mut patched, true)
        };
        if !synced {
            return None;
        }
        if cursor.state.grounded && terrain.plant_rules().is_some() {
            terrain.clear_gap();
            if holds_faceted_box(&reach, &cursor.state, terrain, &self.replay_plants) {
                let patched = self.patched.borrow();
                let world = FacetedOverlaid {
                    overlaid: Overlaid { terrain, builds: &self.builds },
                    patched: &patched,
                    patched_plants: &self.patched_plants,
                    plants: Some(&self.replay_plants),
                    strict_ground: true,
                };
                let borne = replay.bears(&reach, &cursor.state, &world);
                drop(patched);
                let borne = borne?;
                if !terrain.gap() {
                    cursor.state.grounded = borne;
                }
            }
        }
        Some(reach)
    }

    /// Runs the faceted replay legs for [`Self::rebase`] under one shared [`facets::Replay`]
    /// sweep budget. Returns `Err(steps_done)` if a chunk is missing, patched ground storage is
    /// full, or the replay exhausts `REPLAY_SWEEPS`.
    fn rebase_faceted<T: Terrain + Crowd>(
        &mut self,
        shown: Option<Horizon>,
        seed: bool,
        cursor: &mut Cursor,
        target: u64,
        rules: &Rules<'_>,
        terrain: &T,
    ) -> Result<RebaseOutcome, u32> {
        let walk = terrain.walk_limit().expect("a faceted replay is of faceted ground");
        let mut cells = self.cells.take().unwrap_or_else(|| Box::new(facets::Cells::new(walk)));
        cells.set_limit(walk);
        let (reach, outcome) = {
            let mut replay = facets::Replay::new(&mut cells);
            let Some(reach) = self.start_faceted_replay(rules, terrain, cursor, &mut replay) else {
                drop(replay);
                self.cells = Some(cells);
                return Err(0);
            };
            let mut stepped = 0u32;
            let matched = match shown {
                Some(shown) if shown.tick >= cursor.tick => {
                    match self.advance_faceted(&mut replay, &reach, cursor, shown.tick, rules, terrain) {
                        Some(taken) => {
                            stepped = taken;
                            Ok(Some((shown, cursor.state, cursor.coarse_pitch)))
                        }
                        None => Err(0),
                    }
                }
                Some(_) => {
                    self.counts.unmatched_overtaken = self.counts.unmatched_overtaken.saturating_add(1);
                    Ok(None)
                }
                None => {
                    if !seed {
                        self.counts.unmatched_unshown = self.counts.unmatched_unshown.saturating_add(1);
                    }
                    Ok(None)
                }
            };
            let outcome = match matched {
                Ok(matched) => match self.advance_faceted(&mut replay, &reach, cursor, target, rules, terrain) {
                    Some(more) => Ok(RebaseOutcome { matched, stepped, more }),
                    None => Err(stepped),
                },
                Err(done) => Err(done),
            };
            (reach, outcome)
        };
        self.cells = Some(cells);
        if outcome.is_ok() {
            self.record_plant_snaps(&reach, cursor, terrain);
        }
        outcome
    }

    /// Checks whether any standing plant near `cursor` disappeared since the last snapshot, and
    /// seeds `cursor.plant_snap` on the first step of a replay.
    fn plant_removed_before_step<T: Terrain>(&self, reach: &facets::Reach, cursor: &mut Cursor, terrain: &T) -> bool {
        let mut removed = false;
        let (cols, col_len) = plant_columns_for(reach, &cursor.state);
        let mut pre_snap = [(ColumnPos::new(0, 0), 0u8); 4];
        let mut pre_len = 0u8;
        for &col in &cols[..col_len] {
            if let Some(raw) = self.replay_plants.borrow_mut().get_or_fetch(terrain, col) {
                let live_mask = raw.standing_mask();
                let eff_mask = self.patched_plants.apply(col, raw).standing_mask();
                if cursor.plant_snap_len == 0 {
                    if let Some(&(_, prev_live)) = self.last_live_plant_snap
                        [..usize::from(self.last_live_plant_snap_len)]
                        .iter()
                        .find(|&&(c, _)| c == col)
                        && (prev_live & !live_mask) != 0
                    {
                        removed = true;
                    }
                    if (live_mask & self.patched_plants.active_mask(col)) != 0 {
                        removed = true;
                    }
                } else if let Some(&(_, prev_eff)) =
                    cursor.plant_snap[..usize::from(cursor.plant_snap_len)].iter().find(|&&(c, _)| c == col)
                    && (prev_eff & !eff_mask) != 0
                {
                    removed = true;
                }
                pre_snap[usize::from(pre_len)] = (col, eff_mask);
                pre_len += 1;
            }
        }
        if cursor.plant_snap_len == 0 {
            cursor.plant_snap = pre_snap;
            cursor.plant_snap_len = pre_len;
        }
        removed
    }

    /// Checks whether a speculative build on this tick cleared any standing plant near `cursor`.
    fn plant_removed_by_build<T: Terrain>(&self, reach: &facets::Reach, cursor: &Cursor, terrain: &T) -> bool {
        let (cols, col_len) = plant_columns_for(reach, &cursor.state);
        for &col in &cols[..col_len] {
            if let Some(&(_, prev_eff)) =
                cursor.plant_snap[..usize::from(cursor.plant_snap_len)].iter().find(|&&(c, _)| c == col)
                && let Some(raw) = self.replay_plants.borrow_mut().get_or_fetch(terrain, col)
            {
                let cur_eff = self.patched_plants.apply(col, raw).standing_mask();
                if (prev_eff & !cur_eff) != 0 {
                    return true;
                }
            }
        }
        false
    }

    /// Snapshots the effective standing plant masks around `cursor` after a step.
    fn record_plant_snap<T: Terrain>(&self, reach: &facets::Reach, cursor: &mut Cursor, terrain: &T) {
        let (cols, col_len) = plant_columns_for(reach, &cursor.state);
        cursor.plant_snap_len = 0;
        for &col in &cols[..col_len] {
            if let Some(raw) = self.replay_plants.borrow_mut().get_or_fetch(terrain, col) {
                let eff = self.patched_plants.apply(col, raw).standing_mask();
                cursor.plant_snap[usize::from(cursor.plant_snap_len)] = (col, eff);
                cursor.plant_snap_len += 1;
            }
        }
    }

    /// Steps `cursor` to `to` on faceted ground under the shared `replay` sweep budget, judging
    /// builds via [`view::judge_faceted`], updating `patched` and `patched_plants` mid-replay when
    /// a build lands, and rechecking `grounded` via `facets::bears` before stepping whenever a
    /// live or speculative plant removal overlapped the grounded actor.
    fn advance_faceted<T: Terrain + Crowd>(
        &mut self,
        replay: &mut facets::Replay<'_>,
        reach: &facets::Reach,
        cursor: &mut Cursor,
        to: u64,
        rules: &Rules<'_>,
        terrain: &T,
    ) -> Option<u32> {
        let mut steps = 0;
        let has_plants = terrain.plant_rules().is_some();
        while cursor.tick < to {
            let tick = cursor.tick + 1;
            let mut check_grounding =
                has_plants && cursor.state.grounded && self.plant_removed_before_step(reach, cursor, terrain);
            let waiting = (cursor.taken..self.len).map(|at| self.kept(at)).map(|sent| (sent.stamp, sent.keeps_place()));
            let taken = applied_at(waiting, tick);
            let intent = if taken > 0 {
                let last = *self.kept(cursor.taken + taken - 1);
                let applied = cursor.held.apply(last.input);
                cursor.taken += taken;
                cursor.coarse_pitch = false;
                if let Some(build) = last.build
                    && !self.judge_faceted(last.seq, build, tick, &cursor.state, rules, terrain)
                {
                    return None;
                }
                applied
            } else {
                cursor.held.go_quiet(rules.stale_after_ticks);
                cursor.held.intent()
            };
            terrain.clear_gap();
            if !holds_faceted_box(reach, &cursor.state, terrain, &self.replay_plants) {
                return None;
            }
            if has_plants && cursor.state.grounded {
                if !check_grounding {
                    check_grounding = self.plant_removed_by_build(reach, cursor, terrain);
                }
                if check_grounding {
                    let patched = self.patched.borrow();
                    let world = FacetedOverlaid {
                        overlaid: Overlaid { terrain, builds: &self.builds },
                        patched: &patched,
                        patched_plants: &self.patched_plants,
                        plants: Some(&self.replay_plants),
                        strict_ground: true,
                    };
                    let borne = replay.bears(reach, &cursor.state, &world);
                    drop(patched);
                    let borne = borne?;
                    if terrain.gap() {
                        return None;
                    }
                    cursor.state.grounded = borne;
                }
            }
            let patched = self.patched.borrow();
            let world = FacetedOverlaid {
                overlaid: Overlaid { terrain, builds: &self.builds },
                patched: &patched,
                patched_plants: &self.patched_plants,
                plants: Some(&self.replay_plants),
                strict_ground: true,
            };
            let next = replay.step_actor(reach, &cursor.state, intent, &world);
            drop(patched);
            let next = next?;
            if terrain.gap() || !holds_faceted_box(reach, &next, terrain, &self.replay_plants) {
                return None;
            }
            cursor.state = next;
            cursor.tick = tick;
            if has_plants {
                self.record_plant_snap(reach, cursor, terrain);
            }
            steps += 1;
        }
        Some(steps)
    }

    /// Judges the faceted build of `seq` at `tick` using [`view::judge_faceted`], deriving any
    /// speculative plant removals from cleared support voxels into `self.patched_plants` and
    /// patching `self.patched` immediately if it lands so subsequent ticks step over it.
    /// Returns `false` if a plant column is cold or reserved patched storage is full.
    fn judge_faceted<T: Terrain + Crowd>(
        &mut self,
        seq: u32,
        build: Build,
        tick: u64,
        own: &ActorState,
        rules: &Rules<'_>,
        terrain: &T,
    ) -> bool {
        if matches!(build, Build::StrikePlant { .. }) {
            return true;
        }
        let Some(entry @ Entry { state: State::Pending, judgement, .. }) = self.builds.get(seq) else { return true };
        if matches!(judgement, Some(Judgement::Unjudged(_))) {
            return true;
        }
        let verdict = {
            let patched = self.patched.borrow();
            let view = FacetedOverlaid {
                overlaid: Overlaid { terrain, builds: &self.builds },
                patched: &patched,
                patched_plants: &self.patched_plants,
                plants: Some(&self.replay_plants),
                strict_ground: true,
            };
            view::judge_faceted(&view, rules, build, own, tick.saturating_sub(self.frame_tick))
        };
        let judged = match (judgement, verdict.cause) {
            (None, Some(cause)) => Judgement::Unjudged(cause),
            (Some(kept), Some(_)) => kept,
            (_, None) => {
                verdict.result.as_ref().map_or_else(|&reason| Judgement::Denied(reason), |_| Judgement::Landed)
            }
        };
        let plan = if judged == Judgement::Landed { verdict.result.ok() } else { None };
        // Derive speculative plant removals against the pre-`seq` terrain before applying `seq`'s
        // edits to `self.builds` and `self.patched`.
        let mut derived: [Option<(PlantId, VoxelPos, bool)>; MAX_EDIT_VOXELS] = [None; MAX_EDIT_VOXELS];
        let mut derived_len = 0usize;
        if judged == Judgement::Landed && verdict.cause.is_none() && terrain.plant_rules().is_some() {
            let active_plan = plan.unwrap_or_else(|| entry.plan());
            let patched = self.patched.borrow();
            let view = FacetedOverlaid {
                overlaid: Overlaid { terrain, builds: &self.builds },
                patched: &patched,
                patched_plants: &self.patched_plants,
                plants: Some(&self.replay_plants),
                strict_ground: true,
            };
            for edit in active_plan.iter() {
                if let Some(was_sliver) = view::clears_plant_support(&view, edit.at, edit.voxel) {
                    let col = edit.at.chunk().column();
                    let Some(plants) = facets::Ground::plant_column(&view, col) else {
                        return false;
                    };
                    if let Some((id, _)) = plants.iter(col).find(|(_, plant)| plant.support_voxel() == edit.at) {
                        derived[derived_len] = Some((id, edit.at, was_sliver));
                        derived_len += 1;
                    }
                }
            }
        }
        if verdict.cause.is_none() {
            self.patched_plants.remove_pending_seq(seq);
            let primary_chunk = entry.build.at().chunk();
            for &(id, support_voxel, was_sliver) in derived[..derived_len].iter().flatten() {
                if !self.patched_plants.insert_pending(seq, id, support_voxel, primary_chunk, was_sliver) {
                    return false;
                }
            }
        } else if judged == Judgement::Landed {
            self.patched_plants.activate_pending_seq(seq);
        } else {
            self.patched_plants.remove_pending_seq(seq);
        }
        self.builds.judge_plan(seq, judged, plan);
        if judged == Judgement::Landed {
            let mut patched = self.patched.borrow_mut();
            let active_plan = plan.unwrap_or_else(|| entry.plan());
            for edit in active_plan.iter() {
                if !view::patch_edit(terrain, &mut patched, edit.at, edit.voxel) {
                    return false;
                }
            }
        }
        true
    }

    /// Judges the build of `seq` that the step at `tick` takes, the player's state at its start being `own`.
    /// Only a pending entry is judged, and one that was never guessed is never: it keeps what it was sent as. A
    /// guess that is not to be taken for one now, because the client cannot see what the server does, keeps the
    /// judgement it had, as no remote passing by, or chunk briefly behind, flips a block that is drawn.
    fn judge<T: Terrain + Crowd>(
        &mut self,
        seq: u32,
        build: Build,
        tick: u64,
        own: &ActorState,
        rules: &Rules<'_>,
        terrain: &T,
    ) {
        if matches!(build, Build::StrikePlant { .. }) {
            return;
        }
        let Some(Entry { state: State::Pending, judgement, .. }) = self.builds.get(seq) else { return };
        if matches!(judgement, Some(Judgement::Unjudged(_))) {
            return;
        }
        let view = Overlaid { terrain, builds: &self.builds };
        let verdict = view::judge(&view, rules, build, own, tick.saturating_sub(self.frame_tick));
        let judged = match (judgement, verdict.cause) {
            (None, Some(cause)) => Judgement::Unjudged(cause),
            (Some(kept), Some(_)) => kept,
            (_, None) => verdict.result.map_or_else(Judgement::Denied, |_| Judgement::Landed),
        };
        self.builds.judge(seq, judged);
    }

    /// The `at`th input kept, the oldest first.
    fn kept(&self, at: usize) -> &Sent {
        &self.ring[(self.first + at) % REPLAY_RING]
    }

    /// The sequence number of the first untaken input in the ring from `taken`, if any remain.
    fn untaken_seq(&self, taken: usize) -> Option<u32> {
        (taken < self.len).then(|| self.kept(taken).seq)
    }

    fn count_steps(&mut self, steps: u32) {
        self.counts.steps = self.counts.steps.saturating_add(u64::from(steps));
        self.counts.steps_high_water = self.counts.steps_high_water.max(steps);
    }

    /// Notes how far the replay is from what was shown at its tick. A base told in a change of stance holds the look
    /// on the short grid alone, which a replay keeps while no input brings an exact one, also past the change's end:
    /// where either pose's pitch is such a one (`coarse`), the two are compared on that grid.
    fn compare(&mut self, shown: &ActorState, replayed: &ActorState, coarse: bool) {
        let look = |state: &ActorState| if coarse { on_short_pitch(state.pitch) } else { state.pitch };
        let differs = ActorState { pitch: look(shown), ..*shown } != ActorState { pitch: look(replayed), ..*replayed };
        self.counts.comparable = self.counts.comparable.saturating_add(1);
        if shown.position != replayed.position {
            let [x, y, z] = shown.position.to(&replayed.position).map(f64::from);
            // Metres, to a precision far finer than a quantum.
            #[allow(clippy::cast_possible_truncation)]
            let metres = (x * x + y * y + z * z).sqrt() as f32;
            self.counts.corrections = self.counts.corrections.saturating_add(1);
            self.counts.distance_sum += f64::from(metres);
            self.counts.distance_max = self.counts.distance_max.max(metres);
            let bin = distance_bin(metres);
            self.counts.distances[bin] = self.counts.distances[bin].saturating_add(1);
            if told_position(&shown.position) != told_position(&replayed.position) {
                self.counts.corrections_on_wire = self.counts.corrections_on_wire.saturating_add(1);
            }
        } else if differs {
            self.counts.state_corrections = self.counts.state_corrections.saturating_add(1);
        }
    }

    /// Gives up the replay for what could not be vouched for: nothing is kept of it.
    fn missing(&mut self, base: &Base, steps: u32) -> Shown {
        self.count_steps(steps);
        self.counts.stalls = self.counts.stalls.saturating_add(1);
        self.authority(base, Why::Missing)
    }

    /// The server's pose, for `why`.
    fn authority(&mut self, base: &Base, why: Why) -> Shown {
        self.shown = None;
        self.cursor = None;
        self.fall_back(base.state, why)
    }

    fn fall_back(&mut self, state: ActorState, why: Why) -> Shown {
        self.publish(state, true);
        Shown::Authority(why)
    }

    fn show(&mut self, state: ActorState, coarse_pitch: bool, tick: u64) -> Shown {
        self.shown = Some(Horizon { tick, state, coarse_pitch });
        self.publish(state, false);
        Shown::Predicted(state)
    }

    /// Notes a pose published, and whether it was the server's: a change of kind that moves the pose is
    /// a jump the player sees.
    fn publish(&mut self, state: ActorState, authority: bool) {
        if let Some((last, was)) = self.published
            && was != authority
        {
            let counter =
                if authority { &mut self.counts.fallbacks_entered } else { &mut self.counts.fallbacks_exited };
            *counter = counter.saturating_add(1);
            if last.position != state.position {
                self.counts.fallback_jumps = self.counts.fallback_jumps.saturating_add(1);
            }
        }
        self.published = Some((state, authority));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::position::MorkPosition;
    use crate::content::{MAX_STALE_AFTER_TICKS, MAX_TICK_HZ};
    use crate::movement::MorkMovementMode;
    use crate::world::block::MorkBlockId;
    use crate::world::block::{AIR, MORK_SHAPE_LADDER_FIRST};

    const DT: f32 = 1.0 / 30.0;
    const STALE: u32 = 8;
    /// The first tick a base is after, with room before it for an input stamped long ago.
    const S: u64 = 100;

    /// A floor whose top face is at 4 m, everywhere, which can be taken away whole (`absent`) or from a
    /// spatial seam onward (`seam_z`): a world or neighbour chunk the client has not got, where any query is a gap.
    pub(super) struct Scene {
        absent: Cell<bool>,
        seam_z: Cell<Option<i32>>,
        gap: Cell<bool>,
        table: MorkBlockTable,
        stone: MorkBlockId,
        /// Whether a run of ladder stands in the voxel column (8, 8), facing +z, from the floor up eight voxels.
        ladder: bool,
        /// Another actor of the told set, and whether that set may have left one out.
        pub(super) bystander: Option<(MorkHabitus, ActorState)>,
        pub(super) incomplete: bool,
    }

    impl Scene {
        pub(super) fn new() -> Self {
            Self {
                absent: Cell::new(false),
                seam_z: Cell::new(None),
                gap: Cell::new(false),
                table: crate::content::tests_support::test_shared().table(),
                stone: crate::content::tests_support::test_block("stone"),
                ladder: false,
                bystander: None,
                incomplete: false,
            }
        }

        fn with_ladder() -> Self {
            Self { ladder: true, ..Self::new() }
        }

        fn unready(&self, voxel: [i32; 3]) -> bool {
            self.absent.get() || self.seam_z.get().is_some_and(|seam| voxel[2] >= seam)
        }
    }

    impl Solids for Scene {
        fn solid(&self, voxel: [i32; 3]) -> bool {
            if self.absent.get() || self.seam_z.get().is_some_and(|seam| voxel[2] >= seam) {
                self.gap.set(true);
                return true;
            }
            voxel[1] < 8
        }
    }

    impl Ladders for Scene {
        fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
            let on_the_run = voxel[0] == 8 && voxel[2] == 8 && (8..16).contains(&voxel[1]);
            (self.ladder && on_the_run).then(|| Facing::of_shape(MORK_SHAPE_LADDER_FIRST)).flatten()
        }
    }

    impl Terrain for Scene {
        fn gap(&self) -> bool {
            self.gap.get()
        }

        fn clear_gap(&self) {
            self.gap.set(false);
        }

        fn table(&self) -> &MorkBlockTable {
            &self.table
        }

        fn collision(&self, at: VoxelPos) -> Collision {
            if self.unready([at.x, at.y, at.z]) {
                return Collision::Unready;
            }
            Collision::Voxel(Voxel::bare(if at.y < 8 { self.stone } else { AIR }).expect("it fits"))
        }

        fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
            match self.collision(at) {
                Collision::Voxel(voxel) => Some(voxel),
                Collision::Outside | Collision::Unready => None,
            }
        }

        fn chunk_held(&self, chunk: ChunkPos) -> ChunkHeld {
            if self.unready([0, 0, chunk.z << crate::world::coords::SHIFT]) {
                ChunkHeld::Loading
            } else {
                ChunkHeld::Resident(0)
            }
        }

        fn heard_version(&self, _chunk: ChunkPos) -> Option<u32> {
            Some(0)
        }
    }

    impl Crowd for Scene {
        fn others(&self) -> impl Iterator<Item = Other<'_>> {
            self.bystander.iter().map(|(habitus, state)| Other { habitus, state, silent_ticks: 0 })
        }

        fn told_incomplete(&self) -> bool {
            self.incomplete
        }
    }

    fn standing() -> ActorState {
        let position = MorkPosition { chunk: [0, 0, 0], offset: [2.0, 4.0, 2.0] };
        ActorState { position, grounded: true, ..ActorState::default() }
    }

    const FORWARD: MoveInput = MoveInput { forward: 127, ..NO_INPUT };

    fn sent(seq: u32, stamp: u64, input: MoveInput) -> Sent {
        Sent { seq, stamp, input, build: None }
    }

    /// A break of the voxel under the player's feet, which the walks of these tests never judge.
    fn a_break() -> Build {
        Build::Break { at: VoxelPos::new(4, 7, 4), look: Look::new([0, -1, 0]).expect("a look") }
    }

    fn base(tick: u64, state: ActorState, applied_seq: u32) -> Base {
        Base { tick, state, held: Held::facing(0, 0), applied_seq, refused_seq: 0, stalled_seq: 0 }
    }

    /// What `ticks` steps of `intents` come to, one a tick, then the last one on.
    fn stepped(from: ActorState, intents: &[MoveInput], ticks: usize) -> ActorState {
        let habitus = crate::content::tests_support::test_habitus();
        let scene = Scene::new();
        (0..ticks).fold(from, |state, tick| step(&habitus, DT, &state, intents[tick.min(intents.len() - 1)], &scene))
    }

    fn predicted(shown: Shown) -> ActorState {
        match shown {
            Shown::Predicted(state) => state,
            Shown::Authority(why) => panic!("the server's pose was shown: {why:?}"),
        }
    }

    #[test]
    fn a_lead_covers_a_round_trip_and_no_more_than_the_server_allows() {
        let ms = |ms: u64| Some(ms * 1_000_000);
        // (allowed, tick rate, round trip, lead, clipped)
        let cases = [
            (8, 30, None, 1, false),
            (8, 30, ms(1), 1, false),
            (8, 30, ms(33), 1, false),
            (8, 30, ms(34), 2, false),
            (8, 30, ms(100), 4, false),
            (8, 30, ms(400), 8, true),
            (15, 30, ms(10_000), 15, true),
            (8, 30, Some(u64::MAX), 8, true),
            (0, 30, ms(100), 1, true),
        ];
        for (allowed, hz, rtt, lead, clipped) in cases {
            assert_eq!(lead_ticks(allowed, hz, rtt, 0), (lead, clipped), "{allowed} allowed, {hz} Hz, {rtt:?}");
        }
    }

    #[test]
    fn a_margin_lengthens_the_lead_by_its_ticks_and_the_allowance_still_cuts_it() {
        let ms = |ms: u64| Some(ms * 1_000_000);
        // (allowed, tick rate, round trip, margin, lead, clipped)
        let cases = [
            (8, 30, None, 4, 5, false),
            (8, 30, ms(33), 4, 5, false),
            (8, 30, ms(100), 4, 8, false),
            (8, 30, ms(100), 5, 8, true),
            (8, 30, ms(400), 4, 8, true),
            (8, 30, ms(100), 0, 4, false),
            (3, 30, None, 4, 3, true),
            (0, 30, None, 4, 1, true),
            (8, 30, Some(u64::MAX), u32::MAX, 8, true),
        ];
        for (allowed, hz, rtt, margin, lead, clipped) in cases {
            assert_eq!(
                lead_ticks(allowed, hz, rtt, margin),
                (lead, clipped),
                "{allowed} allowed, {hz} Hz, {rtt:?}, margin {margin}"
            );
        }
        // Whatever the round trip, a margin moves the unclipped lead by exactly its ticks.
        for rtt in [None, ms(1), ms(34), ms(70)] {
            let (plain, _) = lead_ticks(64, 30, rtt, 0);
            assert_eq!(lead_ticks(64, 30, rtt, 4), (plain + 4, false), "{rtt:?}");
        }
    }

    #[test]
    fn a_server_at_its_largest_welcome_limits_is_covered_by_the_ring() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: MAX_STALE_AFTER_TICKS };
        // The largest lead is as far as the clock may be ahead of what the server has applied, and the ring holds
        // twice: one maximum lead plus one maximum window of missing actor frames ahead of `base_tick`.
        assert_eq!(lead_ticks(MAX_INPUT_LEAD_TICKS, MAX_TICK_HZ, Some(u64::MAX), 0), (MAX_INPUT_LEAD_TICKS, true));
        let base_tick: u64 = 1000;
        let max_lead = u64::from(MAX_INPUT_LEAD_TICKS);
        let full_window = 2 * max_lead;
        let first_clock = base_tick + 1 - max_lead;
        let mut schedule = Schedule::default();
        let mut predictor = Predictor::new();
        let mut stamps = Vec::with_capacity(usize::try_from(full_window).expect("bounded"));
        for i in 0..full_window {
            let Stamp::At(tick) = schedule.claim(first_clock + i, MAX_INPUT_LEAD_TICKS, MAX_TICK_HZ, Some(u64::MAX))
            else {
                panic!("clock {} was skipped", first_clock + i);
            };
            stamps.push(tick);
            let seq = u32::try_from(i + 1).expect("fits");
            predictor.record(sent(seq, tick, FORWARD));
        }
        assert_eq!(stamps.len(), usize::try_from(full_window).expect("bounded"));
        assert!(stamps.windows(2).all(|pair| pair[0] < pair[1]), "stamps rise");
        let horizon = schedule.horizon().expect("stamps claimed");
        assert_eq!(horizon, base_tick + full_window);
        let shown = predictor.rebase(&base(base_tick, standing(), 0), horizon, &rules, &scene);
        assert!(matches!(shown, Shown::Predicted(_)), "full 2*MAX_INPUT_LEAD_TICKS window replays: {shown:?}");
        assert_eq!(
            (predictor.counts().ring_overflows, predictor.counts().too_far),
            (0, 0),
            "ring covers maximum lead plus maximum missing-frame window"
        );
        assert_eq!(predictor.counts().steps_high_water, 2 * MAX_INPUT_LEAD_TICKS);

        // A held intent lasts the longest stale limit and then goes neutral, however far the replay goes.
        let mut stale = Predictor::new();
        stale.record(sent(1, S + 1, FORWARD));
        let steps = MAX_STALE_AFTER_TICKS as usize + 8;
        let shown = stale.rebase(&base(S, standing(), 0), S + steps as u64, &rules, &scene);
        let mut intents = vec![FORWARD; 1 + MAX_STALE_AFTER_TICKS as usize];
        intents.push(NO_INPUT);
        assert_eq!(predicted(shown), stepped(standing(), &intents, steps));
    }

    #[test]
    fn the_schedule_makes_one_attempt_for_each_clock_and_later_than_the_last() {
        let mut schedule = Schedule::default();
        let mut claim = |clock, rtt: Option<u64>| schedule.claim(clock, 8, 30, rtt.map(|ms| ms * 1_000_000));
        assert_eq!(claim(10, None), Stamp::At(11));
        assert_eq!(claim(10, None), Stamp::Skipped, "no second input for a clock");
        assert_eq!(claim(10, Some(200)), Stamp::Skipped, "a round trip that grows is no new clock");
        assert_eq!(claim(11, None), Stamp::At(12));
        assert_eq!(claim(12, Some(100)), Stamp::At(16), "a lead that grows leaves a gap");
        assert_eq!(claim(13, None), Stamp::Skipped, "a lead that shrinks waits");
        assert_eq!(claim(14, None), Stamp::Skipped, "until the clock reaches past the last target");
        assert_eq!(claim(15, None), Stamp::Skipped);
        assert_eq!(claim(16, None), Stamp::At(17));
        assert_eq!((schedule.horizon(), schedule.lead(), schedule.clipped()), (Some(17), 1, 0));
        let mut clipping = Schedule::default();
        assert_eq!(clipping.claim(1, 8, 30, Some(1_000_000_000)), Stamp::At(9));
        assert_eq!(clipping.clipped(), 1, "a stamp the allowance cut short is counted");
        assert_eq!(clipping.claim(u64::MAX, 8, 30, None), Stamp::Skipped, "a tick that is no tick");
    }

    #[test]
    fn a_schedule_with_a_margin_stamps_that_many_ticks_further_ahead_and_keeps_it_when_restarted() {
        let rtt = Some(100_000_000);
        let (mut plain, mut margined) = (Schedule::default(), Schedule::new(4));
        assert_eq!(plain.claim(10, 8, 30, rtt), Stamp::At(14));
        assert_eq!(margined.claim(10, 8, 30, rtt), Stamp::At(18));
        assert_eq!((margined.lead(), margined.clipped()), (8, 0));
        margined.restart();
        assert_eq!(margined.claim(11, 8, 30, rtt), Stamp::At(19), "a restart keeps the margin");
        let mut cut = Schedule::new(4);
        assert_eq!(cut.claim(1, 3, 30, None), Stamp::At(4), "the allowance cuts it");
        assert_eq!(cut.clipped(), 1);
    }

    #[test]
    fn a_restarted_schedule_lets_go_its_horizon_and_keeps_the_one_attempt_for_each_clock() {
        let mut schedule = Schedule::default();
        assert_eq!(schedule.claim(10, 8, 30, Some(100_000_000)), Stamp::At(14));
        schedule.restart();
        assert_eq!(schedule.horizon(), None, "no input of the place left is the horizon");
        assert_eq!(schedule.claim(10, 8, 30, None), Stamp::Skipped, "the clock had its attempt");
        assert_eq!(schedule.claim(9, 8, 30, None), Stamp::Skipped, "and no earlier clock has another");
        assert_eq!(schedule.claim(11, 8, 30, None), Stamp::At(12), "a tick before the old horizon is stamped");
        assert_eq!(schedule.horizon(), Some(12));
    }

    #[test]
    fn a_replay_takes_the_steps_the_server_takes() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        predictor.record(sent(1, S + 1, FORWARD));
        let shown = predictor.rebase(&base(S, standing(), 0), S + 6, &rules, &scene);
        assert_eq!(predicted(shown), stepped(standing(), &[FORWARD], 6));
        assert_ne!(predicted(shown).position, standing().position, "it moved before the server said so");
        // The intent goes on while nothing applies, and turns neutral after the stale limit.
        let mut late = Predictor::new();
        late.record(sent(1, S + 1, FORWARD));
        let ticks = 1 + STALE as usize + 4;
        let shown = late.rebase(&base(S, standing(), 0), S + ticks as u64, &rules, &scene);
        let mut intents = vec![FORWARD; 1 + STALE as usize];
        intents.push(NO_INPUT);
        assert_eq!(predicted(shown), stepped(standing(), &intents, ticks));
    }

    #[test]
    fn a_replay_applies_what_is_due_as_the_pilot_does_and_a_build_takes_its_tick_alone() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let turned = MoveInput { forward: 127, yaw: 16_384, ..NO_INPUT };
        let mut predictor = Predictor::new();
        // Both are due at the first step; the first builds, so the second waits for the next.
        predictor.record(Sent { build: Some(a_break()), ..sent(1, S + 1, FORWARD) });
        predictor.record(sent(2, S + 1, turned));
        let shown = predictor.rebase(&base(S, standing(), 0), S + 3, &rules, &scene);
        assert_eq!(predicted(shown), stepped(standing(), &[FORWARD, turned], 3));
        // An overdue pair with no build folds to the newest, at the first step.
        let mut folded = Predictor::new();
        folded.record(sent(1, S - 9, FORWARD));
        folded.record(sent(2, S - 3, turned));
        let shown = folded.rebase(&base(S, standing(), 0), S + 3, &rules, &scene);
        assert_eq!(predicted(shown), stepped(standing(), &[turned], 3));
    }

    /// A body on the floor 0.5 m before the panel of the scene's ladder, which it looks at.
    fn before_the_ladder() -> ActorState {
        let position = MorkPosition { chunk: [0, 0, 0], offset: [4.25, 4.0, 3.9] };
        ActorState { position, grounded: true, ..ActorState::default() }
    }

    const GRAB: MoveInput = MoveInput { action: Action::Grab, grabbing: true, ..NO_INPUT };
    const LET_GO: MoveInput = MoveInput { action: Action::LetGo, grabbing: true, ..NO_INPUT };

    #[test]
    fn a_replay_takes_a_ladder_action_at_its_tick_alone_and_each_of_two_overdue_ones_in_order() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::with_ladder());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let by_hand = |intents: &[MoveInput]| {
            intents.iter().fold(before_the_ladder(), |state, &input| step(&habitus, DT, &state, input, &scene))
        };
        let mode_after = |inputs: &[(u64, MoveInput)], ticks: u64| {
            let mut predictor = Predictor::new();
            for (seq, &(stamp, input)) in (1..).zip(inputs) {
                predictor.record(sent(seq, stamp, input));
            }
            predicted(predictor.rebase(&base(S, before_the_ladder(), 0), S + ticks, &rules, &scene))
        };
        let held = MoveInput { action: Action::None, ..GRAB };

        // A grab at its tick climbs on, and the key that stays down grabs nothing again once the body has let go.
        let attached = mode_after(&[(S + 1, GRAB)], 4);
        assert_eq!(attached.mode, MorkMovementMode::Climb);
        assert_eq!(attached, by_hand(&[GRAB, held, held, held]), "the key resumes with no new action");
        let released = mode_after(&[(S + 1, GRAB), (S + 3, LET_GO)], 6);
        assert_eq!(released.mode, MorkMovementMode::Walk, "the press let go, and the key held on takes no new hold");
        assert_eq!(released, by_hand(&[GRAB, held, LET_GO, held, held, held]));

        // A hold and a tap overdue together each act once, in the order they were made.
        for (first, second, mode) in [(GRAB, LET_GO, MorkMovementMode::Walk), (LET_GO, GRAB, MorkMovementMode::Climb)] {
            let both = mode_after(&[(S - 9, first), (S - 9, second)], 2);
            assert_eq!(both.mode, mode, "{first:?} then {second:?}");
            assert_eq!(both, by_hand(&[first, second]));
        }
    }

    #[test]
    fn a_replay_of_a_jump_from_a_ladder_that_an_edit_removed_lets_go_without_its_impulse() {
        let habitus = crate::content::tests_support::test_habitus();
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let (ladder, removed) = (Scene::with_ladder(), Scene::new());
        let held = step(&habitus, DT, &before_the_ladder(), GRAB, &ladder);
        assert_eq!(held.mode, MorkMovementMode::Climb);
        let jump = MoveInput { jump: true, ..NO_INPUT };
        let replayed = |scene: &Scene| {
            let mut predictor = Predictor::new();
            predictor.record(sent(1, S + 1, jump));
            predicted(predictor.rebase(&base(S, held, 0), S + 1, &rules, scene))
        };
        let hop = replayed(&ladder);
        let dropped = replayed(&removed);
        assert_eq!(hop, step(&habitus, DT, &held, jump, &ladder));
        assert_eq!(dropped, step(&habitus, DT, &held, jump, &removed));
        assert!(hop.velocity[1] > 0.0, "the ladder gives its jump");
        assert!(dropped.mode == MorkMovementMode::Walk && dropped.velocity[1] <= 0.0, "the removed one gives none");
    }

    #[test]
    fn the_applied_prefix_is_retired_by_sequence_whatever_its_stamp() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        (1..=4).for_each(|seq| predictor.record(sent(seq, S + u64::from(seq), FORWARD)));
        predictor.rebase(&base(S, standing(), 0), S + 4, &rules, &scene);
        assert_eq!(predictor.pending(), 4, "replay retires nothing");
        // Applied through 2, in however many ticks the server took: a late input is still pending.
        predictor.rebase(&base(S + 1, standing(), 2), S + 4, &rules, &scene);
        assert_eq!(predictor.pending(), 2);
        predictor.rebase(&base(S + 2, standing(), 4), S + 4, &rules, &scene);
        assert_eq!(predictor.pending(), 0);
    }

    #[test]
    fn a_lead_that_shrinks_does_not_move_the_player_back() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        predictor.record(sent(1, S + 1, FORWARD));
        let far = predicted(predictor.rebase(&base(S, standing(), 0), S + 8, &rules, &scene));
        let near = predicted(predictor.rebase(&base(S, standing(), 0), S + 3, &rules, &scene));
        assert_eq!(near, far, "the pose shown last is the horizon");
        assert_eq!(predictor.horizon(), Some(S + 8));
        assert_eq!(predictor.counts().comparable, 1);
        assert_eq!(predictor.counts().corrections, 0);
    }

    #[test]
    fn a_base_that_overtakes_what_was_shown_has_nothing_to_compare_with() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        predictor.record(sent(1, S + 1, FORWARD));
        predictor.rebase(&base(S, standing(), 0), S + 4, &rules, &scene);
        let overtaking = predictor.rebase(&base(S + 6, standing(), 1), S + 9, &rules, &scene);
        assert!(matches!(overtaking, Shown::Predicted(_)), "the target is still ahead");
        let counts = predictor.counts();
        assert_eq!((counts.seeds, counts.eligible, counts.comparable, counts.unmatched_overtaken), (1, 1, 0, 1));
        let behind = predictor.rebase(&base(S + 12, standing(), 1), S + 9, &rules, &scene);
        assert_eq!(behind, Shown::Predicted(standing()), "a base past the target is the replay of no steps");
        assert_eq!(predictor.horizon(), Some(S + 12));
        let counts = predictor.counts();
        assert_eq!((counts.unmatched_overtaken, counts.fallbacks_entered), (2, 0));
    }

    #[test]
    fn a_base_past_the_horizon_is_the_replay_of_no_steps_and_what_the_next_input_goes_on_from() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        predictor.record(sent(1, S + 1, FORWARD));
        predictor.rebase(&base(S, standing(), 0), S + 1, &rules, &scene);

        let after = stepped(standing(), &[FORWARD], 1);
        let first_idle = predictor.rebase(&base(S + 5, after, 1), S + 1, &rules, &scene);
        assert_eq!(first_idle, Shown::Predicted(after));
        assert_eq!(predictor.horizon(), Some(S + 5));
        assert_eq!((predictor.counts().unmatched_overtaken, predictor.counts().fallbacks_entered), (1, 0));

        let second_idle = predictor.rebase(&base(S + 6, after, 1), S + 1, &rules, &scene);
        assert_eq!(second_idle, Shown::Predicted(after));
        assert_eq!(predictor.horizon(), Some(S + 6));
        assert_eq!((predictor.counts().unmatched_overtaken, predictor.counts().fallbacks_entered), (2, 0));

        predictor.record(sent(2, S + 7, FORWARD));
        let next = predictor.extend(S + 7, &rules, &scene).expect("a live cursor at the S + 6 base");
        assert_eq!(next, Shown::Predicted(stepped(after, &[FORWARD], 1)));
        assert_eq!(predictor.counts().fallbacks_entered, 0);
    }

    #[test]
    fn an_overdue_input_past_an_overtaking_base_is_taken_on_the_first_step_after_it() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        predictor.record(sent(1, S + 1, FORWARD));
        predictor.rebase(&base(S, standing(), 0), S + 1, &rules, &scene);
        // Two overdue non-build inputs stamped before the overtaking base and not yet applied:
        // the pilot's due-prefix rule folds them on the first step after the base (taking the newest intent).
        let right = MoveInput { strafe: 127, ..NO_INPUT };
        predictor.record(sent(2, S + 2, FORWARD));
        predictor.record(sent(3, S + 3, right));

        let overtaken = predictor.rebase(&base(S + 5, standing(), 1), S + 1, &rules, &scene);
        assert_eq!(overtaken, Shown::Predicted(standing()));
        assert_eq!(predictor.horizon(), Some(S + 5));
        let next = predictor.extend(S + 6, &rules, &scene).expect("a live cursor at S + 5");
        assert_eq!(next, Shown::Predicted(stepped(standing(), &[right], 1)), "both overdue inputs fold to the newest");
    }

    #[test]
    fn extend_past_the_replay_ring_falls_back_too_far() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        predictor.rebase(&base(S, standing(), 0), S, &rules, &scene);
        let far = predictor.extend(S + REPLAY_RING as u64 + 1, &rules, &scene);
        assert_eq!(far, Some(Shown::Authority(Why::TooFar)));
        assert_eq!(predictor.horizon(), None);
        assert_eq!((predictor.counts().too_far, predictor.counts().steps_high_water), (1, 0));
        assert_eq!(predictor.counts().fallbacks_entered, 1);
    }

    #[test]
    fn a_base_at_what_was_shown_is_compared_with_it_and_is_what_the_next_input_goes_on_from() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        predictor.record(sent(1, S + 1, FORWARD));
        predictor.rebase(&base(S, standing(), 0), S + 1, &rules, &scene);
        // The word of the very tick shown, which applied the input: nothing is left to replay.
        let after_one = stepped(standing(), &[FORWARD], 1);
        let mut applied = Held::facing(0, 0);
        applied.apply(FORWARD);
        let caught_up =
            Base { tick: S + 1, state: after_one, held: applied, applied_seq: 1, refused_seq: 0, stalled_seq: 0 };
        let shown = predictor.rebase(&caught_up, S + 1, &rules, &scene);
        assert_eq!(shown, Shown::Predicted(after_one), "the pose told is the replay of no steps");
        assert_eq!((predictor.counts().comparable, predictor.counts().corrections), (1, 0));
        // The next input goes on from it, whatever the server has yet to say.
        predictor.record(sent(2, S + 2, FORWARD));
        let next = predictor.extend(S + 2, &rules, &scene).expect("a base to go on from");
        assert_eq!(next, Shown::Predicted(stepped(standing(), &[FORWARD], 2)));
        assert_eq!(predictor.counts().fallbacks_entered, 0);
    }

    #[test]
    fn a_correction_is_counted_where_the_server_differed_and_a_match_is_not() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        predictor.record(sent(1, S + 1, FORWARD));
        predictor.rebase(&base(S, standing(), 0), S + 6, &rules, &scene);
        // The server's next word is what the replay said of tick S + 2, and applied the input.
        let after_two = stepped(standing(), &[FORWARD], 2);
        let held = Held::facing(0, 0);
        let mut applied = held;
        applied.apply(FORWARD);
        let agreed =
            Base { tick: S + 2, state: after_two, held: applied, applied_seq: 1, refused_seq: 0, stalled_seq: 0 };
        predictor.rebase(&agreed, S + 7, &rules, &scene);
        assert_eq!((predictor.counts().comparable, predictor.counts().corrections), (1, 0), "it went as said");
        // A server that stalled, and says the player is a hand behind: a correction of that size.
        let after_three = stepped(standing(), &[FORWARD], 3);
        let behind = after_three.position.moved([0.0, 0.0, -0.25]).expect("a short move");
        let stalled = Base { state: ActorState { position: behind, ..after_three }, tick: S + 3, ..agreed };
        let before = predictor.counts().corrections;
        predictor.rebase(&stalled, S + 8, &rules, &scene);
        let counts = predictor.counts();
        assert_eq!((counts.comparable, counts.corrections), (2, before + 1));
        assert_eq!(counts.corrections_on_wire, 1, "a quarter of a metre is on the wire");
        assert!(counts.distance_max > 0.2 && counts.distance_max < 0.3, "{}", counts.distance_max);
        assert_eq!(counts.distances.iter().map(|&count| u64::from(count)).sum::<u64>(), 1);
        assert_eq!(counts.distances[distance_bin(counts.distance_max)], 1);
    }

    /// The base a server that applied the one input at its first tick tells at `ticks` after `S`.
    fn told_at(ticks: usize) -> Base {
        let mut held = Held::facing(0, 0);
        held.apply(FORWARD);
        Base {
            tick: S + ticks as u64,
            state: stepped(standing(), &[FORWARD], ticks),
            held,
            applied_seq: 1,
            refused_seq: 0,
            stalled_seq: 0,
        }
    }

    /// A trace of the server's words, one a tick for `LENGTH` ticks, each replayed `LEAD` ticks on, and what the
    /// counters come to: the exact counts of what a run of a kind of trace must count.
    const LENGTH: usize = 6;
    const LEAD: u64 = 3;

    fn traced(predictor: &mut Predictor, scene: &Scene, tell: impl Fn(usize) -> Base) -> MorkPredictionCounts {
        let habitus = crate::content::tests_support::test_habitus();
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let before = *predictor.counts();
        for ticks in 1..=LENGTH {
            let word = tell(ticks);
            predictor.rebase(&word, word.tick + LEAD, &rules, scene);
        }
        predictor.counts().since(&before)
    }

    fn started() -> Predictor {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        predictor.record(sent(1, S + 1, FORWARD));
        predictor.rebase(&base(S, standing(), 0), S + LEAD, &rules, &scene);
        predictor
    }

    #[test]
    fn a_clean_trace_counts_every_word_compared_and_no_correction() {
        let scene = Scene::new();
        let counts = traced(&mut started(), &scene, told_at);
        // The first word of the trace is of the tick the seed was for, past it: no word to compare is overtaken.
        assert_eq!((counts.eligible, counts.comparable, counts.corrections), (6, 6, 0));
        assert_eq!((counts.distance_max.to_bits(), counts.distance_sum.to_bits()), (0, 0));
        assert_eq!((counts.fallbacks_entered, counts.stalls, counts.holes, counts.fenced), (0, 0, 0, 0));
    }

    #[test]
    fn a_trace_off_by_less_than_the_wire_shows_is_one_correction_none_on_it() {
        let scene = Scene::new();
        let nudge = |ticks| {
            let word = told_at(ticks);
            let position = word.state.position.moved([OFFSET_QUANTUM_METRES / 8.0, 0.0, 0.0]).expect("a nudge");
            Base { state: ActorState { position, ..word.state }, ..word }
        };
        let counts = traced(&mut started(), &scene, nudge);
        // The replay goes on from the nudged word, so the nudge is one correction, not one for each word.
        assert_eq!((counts.comparable, counts.corrections, counts.corrections_on_wire), (6, 1, 0));
        assert_eq!(counts.distances[0], 1, "in the first bin");
        assert!(counts.distance_max > 0.0 && counts.distance_max < OFFSET_QUANTUM_METRES, "{}", counts.distance_max);
    }

    #[test]
    fn a_trace_that_loses_its_coverage_compares_nothing_and_counts_the_stalls() {
        let scene = Scene::new();
        let mut predictor = started();
        scene.absent.set(true);
        let counts = traced(&mut predictor, &scene, told_at);
        assert_eq!((counts.comparable, counts.corrections, counts.stalls), (0, 0, 6));
        assert_eq!((counts.fallbacks_entered, counts.fallbacks_exited), (1, 0), "entered once, however long it lasts");
        scene.absent.set(false);
        let back = traced(&mut predictor, &scene, |ticks| told_at(ticks + LENGTH));
        assert_eq!((back.fallbacks_exited, back.stalls), (1, 0), "the first word with data leaves the fallback");
    }

    #[test]
    fn a_trace_of_refusals_is_fenced_until_the_server_applies_past_them() {
        let scene = Scene::new();
        let refused = |ticks| Base { refused_seq: 1, applied_seq: 0, ..told_at(ticks) };
        let counts = traced(&mut started(), &scene, refused);
        assert_eq!((counts.refusals, counts.fenced, counts.comparable), (1, 6, 0), "one refusal, told six times");
        assert_eq!((counts.fallbacks_entered, counts.fallback_jumps), (1, 1), "one entry to the server's pose");
    }

    #[test]
    fn a_difference_the_wire_cannot_show_is_counted_apart() {
        let mut predictor = Predictor::new();
        let state = standing();
        let nudged = ActorState {
            position: state.position.moved([OFFSET_QUANTUM_METRES / 8.0, 0.0, 0.0]).expect("a nudge"),
            ..state
        };
        assert_eq!(told_position(&state.position), told_position(&nudged.position), "below what the wire tells");
        predictor.compare(&state, &nudged, false);
        let flown = ActorState { velocity: [0.0, 1.0, 0.0], ..state };
        predictor.compare(&state, &flown, false);
        let counts = predictor.counts();
        assert_eq!((counts.comparable, counts.corrections, counts.corrections_on_wire), (2, 1, 0));
        assert_eq!(counts.state_corrections, 1, "a change of velocity alone is apart");
        assert_eq!((counts.distances[0], counts.distance_percentile_quanta(95)), (1, 1));
    }

    #[test]
    fn distances_fall_in_bins_of_twice_the_one_before() {
        let q = OFFSET_QUANTUM_METRES;
        let bins = [
            (0.0, 0),
            (q, 0),
            (q * 1.5, 1),
            (q * 2.0, 1),
            (q * 3.0, 2),
            (q * 4.0, 2),
            (q * 5.0, 3),
            (1.0e9, DISTANCE_BINS - 1),
        ];
        for (metres, bin) in bins {
            assert_eq!(distance_bin(metres), bin, "{metres} m");
        }
        let mut counts = MorkPredictionCounts::default();
        counts.distances[0] = 90;
        counts.distances[3] = 10;
        assert_eq!((counts.distance_percentile_quanta(50), counts.distance_percentile_quanta(95)), (1, 8));
    }

    #[test]
    fn a_full_ring_or_a_hole_in_the_sequence_shows_the_server_until_it_has_caught_up() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        let held = REPLAY_RING_TICKS;
        (1..=held).for_each(|seq| predictor.record(sent(seq, S + u64::from(seq), FORWARD)));
        assert_eq!(
            (predictor.pending(), predictor.counts().ring_overflows),
            (REPLAY_RING, 0),
            "the ring holds its size"
        );
        predictor.record(sent(held + 1, S + u64::from(held) + 1, FORWARD));
        assert_eq!((predictor.pending(), predictor.counts().ring_overflows), (0, 1), "one more is a loss");
        // Newer inputs are kept, and the server's pose is shown until it applied past the loss.
        predictor.record(sent(held + 2, S + u64::from(held) + 2, FORWARD));
        assert_eq!(predictor.pending(), 1);
        let fenced = predictor.rebase(&base(S, standing(), 3), S + 2, &rules, &scene);
        assert_eq!(fenced, Shown::Authority(Why::Fenced));
        let covered = predictor.rebase(&base(S + 1, standing(), held + 1), S + 3, &rules, &scene);
        assert!(matches!(covered, Shown::Predicted(_)), "a sample past the fence is replayed");
        assert_eq!(predictor.pending(), 1, "only what the server has applied is retired");
        let counts = predictor.counts();
        assert_eq!((counts.fenced, counts.fallbacks_entered, counts.fallbacks_exited), (1, 0, 1));

        let mut gapped = Predictor::new();
        gapped.record(sent(1, S + 1, FORWARD));
        assert!(matches!(gapped.rebase(&base(S, standing(), 0), S + 1, &rules, &scene), Shown::Predicted(_)));
        assert_eq!(gapped.horizon(), Some(S + 1));
        gapped.record(sent(3, S + 3, FORWARD));
        assert_eq!((gapped.counts().holes, gapped.pending()), (1, 0));
        assert_eq!(gapped.horizon(), None, "a fenced predictor has no horizon");
        let fenced = gapped.rebase(&base(S, standing(), 2), S + 3, &rules, &scene);
        assert_eq!(fenced, Shown::Authority(Why::Fenced), "the lost input's number is not passed");
    }

    #[test]
    fn a_refusal_suspends_the_replay_through_its_sequence() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        (1..=3).for_each(|seq| predictor.record(sent(seq, S + u64::from(seq), FORWARD)));
        let refusal = Base { refused_seq: 2, ..base(S + 1, standing(), 1) };
        assert_eq!(predictor.rebase(&refusal, S + 4, &rules, &scene), Shown::Authority(Why::Fenced));
        assert_eq!(
            predictor.rebase(&Base { applied_seq: 2, ..refusal }, S + 4, &rules, &scene),
            // The one input left applies at its own tick, the third of the base's, after two quiet steps.
            Shown::Predicted(stepped(standing(), &[NO_INPUT, FORWARD], 3))
        );
        assert_eq!(predictor.counts().refusals, 1, "a refusal told again is not a new one");
        // A later input that applies passes even a refused one.
        let mut passing = Predictor::new();
        (1..=3).for_each(|seq| passing.record(sent(seq, S + u64::from(seq), FORWARD)));
        passing.rebase(&refusal, S + 4, &rules, &scene);
        let applied = passing.rebase(&Base { applied_seq: 3, ..refusal }, S + 4, &rules, &scene);
        assert!(matches!(applied, Shown::Predicted(_)));
    }

    #[test]
    fn the_work_of_a_replay_is_bounded_by_the_ring() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        let ring = REPLAY_RING as u64;
        let far = predictor.rebase(&base(S, standing(), 0), S + ring + 1, &rules, &scene);
        assert_eq!(far, Shown::Authority(Why::TooFar), "no catching up beyond the ring");
        assert_eq!((predictor.counts().steps, predictor.counts().too_far), (0, 1));
        let most = predictor.rebase(&base(S, standing(), 0), S + ring, &rules, &scene);
        assert!(matches!(most, Shown::Predicted(_)));
        assert_eq!((predictor.counts().steps, predictor.counts().steps_high_water), (ring, REPLAY_RING_TICKS));
    }

    #[test]
    fn data_the_client_cannot_vouch_for_is_shown_as_the_server_has_it_until_it_can() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        predictor.record(sent(1, S + 1, FORWARD));
        assert!(matches!(predictor.rebase(&base(S, standing(), 0), S + 3, &rules, &scene), Shown::Predicted(_)));
        scene.absent.set(true);
        let missing = predictor.rebase(&base(S + 1, standing(), 1), S + 4, &rules, &scene);
        assert_eq!(missing, Shown::Authority(Why::Missing));
        assert_eq!(predictor.extend(S + 5, &rules, &scene), None, "nothing to go on from");
        scene.absent.set(false);
        let back = predictor.rebase(&base(S + 2, standing(), 1), S + 5, &rules, &scene);
        assert!(matches!(back, Shown::Predicted(_)), "retried from the base on the next sample");
        let counts = predictor.counts();
        assert_eq!((counts.stalls, counts.fallbacks_entered, counts.fallbacks_exited), (1, 1, 1));
        assert_eq!(counts.comparable, 0, "no replay is compared that was not made");
    }

    #[test]
    fn a_target_further_on_goes_on_from_the_replay_with_the_inputs_sent_since() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        assert_eq!(predictor.extend(S + 2, &rules, &scene), None, "no replay yet");
        predictor.record(sent(1, S + 1, FORWARD));
        predictor.rebase(&base(S, standing(), 0), S + 2, &rules, &scene);
        let turned = MoveInput { forward: 127, yaw: 8_192, ..NO_INPUT };
        predictor.record(sent(2, S + 3, turned));
        let shown = predictor.extend(S + 5, &rules, &scene).expect("a replay to go on from");
        assert_eq!(predicted(shown), stepped(standing(), &[FORWARD, FORWARD, turned], 5));
        assert_eq!(predictor.counts().eligible, 0, "going on is not a new base");
        let same = predictor.extend(S + 4, &rules, &scene).expect("a replay to go on from");
        assert_eq!(predicted(same), predicted(shown), "never back");
    }

    #[test]
    fn a_reset_clears_what_was_sent_and_shown_and_the_next_base_is_a_seed() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        predictor.record(sent(1, S + 1, FORWARD));
        predictor.rebase(&base(S, standing(), 0), S + 3, &rules, &scene);
        predictor.reset();
        assert_eq!(predictor.pending(), 0);
        predictor.record(sent(2, S + 5, FORWARD));
        predictor.rebase(&base(S + 4, standing(), 0), S + 6, &rules, &scene);
        let counts = predictor.counts();
        assert_eq!((counts.resets, counts.seeds, counts.eligible, counts.unmatched_unshown), (1, 2, 0, 0));
        assert_eq!(counts.comparable, 0, "what was shown before the reset is no comparison");
        predictor.begin_session();
        assert_eq!(*predictor.counts(), MorkPredictionCounts::default());
    }

    #[test]
    fn a_reset_is_no_jump_from_what_was_published_before_it() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        predictor.record(sent(1, S + 1, FORWARD));
        assert!(matches!(predictor.rebase(&base(S, standing(), 0), S + 4, &rules, &scene), Shown::Predicted(_)));
        predictor.reset();
        // The player stands elsewhere, where the world is not held: the server's pose is shown, and it is a
        // place, not a fall back from a replay.
        scene.absent.set(true);
        let elsewhere =
            ActorState { position: MorkPosition { chunk: [3, 0, 0], offset: [2.0, 4.0, 2.0] }, ..standing() };
        let shown = predictor.rebase(&base(S + 9, elsewhere, 0), S + 10, &rules, &scene);
        assert_eq!(shown, Shown::Authority(Why::Missing));
        let counts = predictor.counts();
        assert_eq!((counts.resets, counts.fallbacks_entered, counts.fallback_jumps), (1, 0, 0));
    }

    #[test]
    fn a_replay_that_stalls_in_going_on_shows_the_pose_the_server_said_not_how_far_it_got() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        predictor.record(sent(1, S + 1, FORWARD));
        let ahead = predicted(predictor.rebase(&base(S, standing(), 0), S + 3, &rules, &scene));
        assert_ne!(ahead, standing(), "the replay went on from the base");
        scene.absent.set(true);
        assert_eq!(predictor.extend(S + 6, &rules, &scene), Some(Shown::Authority(Why::Missing)));
        assert_eq!(predictor.published, Some((standing(), true)), "the server's pose, as it was told");
        assert_eq!(predictor.counts().stalls, 1);
    }

    #[test]
    fn a_walk_that_meets_an_unloaded_seam_falls_back_to_the_server_and_never_steps_into_it() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        // One metre short of chunk z = 1 (voxel z = 16, at 8.0 m): the starting box sits in valid terrain.
        let near_seam =
            ActorState { position: MorkPosition { chunk: [0, 0, 0], offset: [2.0, 4.0, 7.0] }, ..standing() };
        scene.seam_z.set(Some(16));

        let mut predictor = Predictor::new();
        predictor.record(sent(1, S + 1, FORWARD));
        // One tick stays short of the seam and predicts normally.
        let before_seam = predicted(predictor.rebase(&base(S, near_seam, 0), S + 1, &rules, &scene));
        assert!(before_seam.position.offset[2] > 7.0 && before_seam.position.chunk[2] == 0);
        assert_eq!(predictor.counts().stalls, 0);

        // Extending across the seam hits the unready neighbour chunk: partial steps are discarded back to
        // `base.state`, never publishing a pose inside or stopped against an invented wall at the seam.
        assert_eq!(predictor.extend(S + 15, &rules, &scene), Some(Shown::Authority(Why::Missing)));
        assert_eq!(predictor.published, Some((near_seam, true)), "discarded back to base, not stopped at the seam");
        assert_eq!((predictor.counts().stalls, predictor.counts().fallbacks_entered), (1, 1));

        // Rebasing directly across the seam likewise fails closed to `base.state`.
        let crossed = predictor.rebase(&base(S + 1, near_seam, 0), S + 16, &rules, &scene);
        assert_eq!(crossed, Shown::Authority(Why::Missing));
        assert_eq!(predictor.published, Some((near_seam, true)));
        assert_eq!(predictor.counts().stalls, 2);

        // Once the neighbour chunk is ready, replay resumes cleanly across the chunk boundary.
        scene.seam_z.set(None);
        let resumed = predicted(predictor.rebase(&base(S + 2, near_seam, 0), S + 17, &rules, &scene));
        assert!(resumed.position.chunk[2] >= 1, "crossed into the loaded neighbour chunk: {:?}", resumed.position);
        assert_eq!((predictor.counts().stalls, predictor.counts().fallbacks_exited), (2, 1));
    }

    #[test]
    fn a_fly_through_replay_gives_up_where_the_client_holds_no_chunk() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        assert!(habitus.fly_through().is_some(), "the test pack's player flies through blocks");
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        // Chunk z = 1 starts at 8 m, and the client holds none of it: a fly-through step reads no voxel, so no
        // gap tells.
        scene.seam_z.set(Some(16));
        let through = |z| ActorState {
            position: MorkPosition { chunk: [0, 0, 0], offset: [2.0, 6.0, z] },
            mode: MorkMovementMode::FlyThrough,
            ..ActorState::default()
        };

        let mut predictor = Predictor::new();
        predictor.record(sent(1, S + 1, FORWARD));
        let before_seam = predicted(predictor.rebase(&base(S, through(7.0), 0), S + 1, &rules, &scene));
        assert!(before_seam.position.offset[2] > 7.0, "short of the seam it predicts as it did");
        assert_eq!(predictor.extend(S + 30, &rules, &scene), Some(Shown::Authority(Why::Missing)), "into the chunk");
        assert_eq!(predictor.published, Some((through(7.0), true)), "the server's pose, as it was told");

        // The box touches the chunk before the position is in it.
        let mut at_the_edge = Predictor::new();
        at_the_edge.record(sent(1, S + 1, MoveInput::default()));
        let shown = at_the_edge.rebase(&base(S, through(7.8), 0), S + 1, &rules, &scene);
        assert_eq!(shown, Shown::Authority(Why::Missing), "a box over the edge of a chunk it does not hold");
        assert_eq!(at_the_edge.counts().stalls, 1);

        // Held, the same replay predicts on.
        scene.seam_z.set(None);
        let onwards = predicted(predictor.rebase(&base(S, through(7.0), 0), S + 30, &rules, &scene));
        assert!(onwards.position.chunk[2] >= 1, "crossed into the neighbour once the client holds it");
    }

    #[test]
    fn clearing_counts_resets_high_waters_without_dropping_the_ring_or_horizon() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        predictor.record(sent(1, S + 1, FORWARD));
        predictor.rebase(&base(S, standing(), 0), S + 4, &rules, &scene);
        let off = ActorState { position: standing().position.moved([0.0, 0.0, -0.25]).expect("nudge"), ..standing() };
        predictor.rebase(&base(S + 1, off, 0), S + 5, &rules, &scene);
        assert!(predictor.counts().distance_max > 0.2 && predictor.counts().steps_high_water > 0);
        predictor.clear_counts();
        assert_eq!(*predictor.counts(), MorkPredictionCounts::default());
        assert_eq!((predictor.pending(), predictor.horizon()), (1, Some(S + 5)));
    }

    #[test]
    fn showing_the_server_after_a_replay_is_a_jump_only_where_the_pose_moves() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        predictor.record(sent(1, S + 1, FORWARD));
        predictor.rebase(&base(S, standing(), 0), S + 4, &rules, &scene);
        let refusal = Base { refused_seq: 1, ..base(S + 1, standing(), 0) };
        assert_eq!(predictor.rebase(&refusal, S + 4, &rules, &scene), Shown::Authority(Why::Fenced));
        assert_eq!((predictor.counts().fallbacks_entered, predictor.counts().fallback_jumps), (1, 1));
    }

    #[test]
    fn live_agrees_with_record() {
        let (habitus, scene) = (crate::content::tests_support::test_habitus(), Scene::new());
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let mut predictor = Predictor::new();
        predictor.begin_world(16, &MorkBlockTable::default());

        // 1. Before the seed: live is false, and a build sent then is Unjudged(Fallback).
        assert!(!predictor.live(), "not live before seed");
        predictor.record(Sent { seq: 1, stamp: S + 1, input: NO_INPUT, build: Some(a_break()) });
        assert_eq!(
            predictor.entry(1).and_then(|e| e.judgement),
            Some(Judgement::Unjudged(Cause::Fallback)),
            "pre-seed build is Unjudged(Fallback)"
        );

        // 2. After seeding: live is true, and a build sent then is judged on extend.
        predictor.rebase(&base(S + 1, standing(), 1), S + 2, &rules, &scene);
        assert!(predictor.live(), "live after seed");
        predictor.record(Sent { seq: 2, stamp: S + 3, input: NO_INPUT, build: Some(a_break()) });
        assert_eq!(predictor.entry(2).and_then(|e| e.judgement), None, "live build is not pre-marked Fallback");
        predictor.extend(S + 3, &rules, &scene);
        assert!(
            matches!(predictor.entry(2).and_then(|e| e.judgement), Some(Judgement::Landed | Judgement::Denied(_))),
            "live build is judged: {:?}",
            predictor.entry(2)
        );

        // 3. A sequence hole while live still marks the build Unjudged(Fallback) and fences the predictor.
        assert!(predictor.live(), "still live before hole");
        predictor.record(Sent { seq: 4, stamp: S + 4, input: NO_INPUT, build: Some(a_break()) });
        assert_eq!(
            predictor.entry(4).and_then(|e| e.judgement),
            Some(Judgement::Unjudged(Cause::Fallback)),
            "hole build while live is Unjudged(Fallback)"
        );

        // 4. Under a fence (raised by the hole above): live is false, and a build sent then is Unjudged(Fallback).
        assert!(!predictor.live(), "not live under a fence");
        predictor.record(Sent { seq: 5, stamp: S + 5, input: NO_INPUT, build: Some(a_break()) });
        assert_eq!(
            predictor.entry(5).and_then(|e| e.judgement),
            Some(Judgement::Unjudged(Cause::Fallback)),
            "fenced build is Unjudged(Fallback)"
        );

        // 5. Clear the fence, then fill the replay ring: at a full ring, live is false and a build is Unjudged(Fallback).
        predictor.rebase(&base(S + 6, standing(), 5), S + 6, &rules, &scene);
        assert!(predictor.live(), "live once fence clears");
        let mut seq = 6u32;
        let mut stamp = S + 7;
        for _ in 0..REPLAY_RING {
            assert!(predictor.live(), "live while ring has room");
            predictor.record(sent(seq, stamp, NO_INPUT));
            seq += 1;
            stamp += 1;
        }
        assert!(!predictor.live(), "not live when replay ring is full");
        predictor.record(Sent { seq, stamp, input: NO_INPUT, build: Some(a_break()) });
        assert_eq!(
            predictor.entry(seq).and_then(|e| e.judgement),
            Some(Judgement::Unjudged(Cause::Fallback)),
            "full-ring build is Unjudged(Fallback)"
        );
    }
}
