//! The sim: one thread that owns the world and ticks at the content's rate against a monotonic
//! deadline (D-NQZOY45L24TQMRQ7). Everything that reaches the world is an input the sim takes at
//! a tick boundary: operator requests, who leaves, joins, then each client's wants and inputs,
//! clients in an order that rotates a place each tick so that none is always last, each client's in
//! the order it made them. The actors then step, and each client is told what it may see. A period
//! the sim overran is counted, not simulated, and the sim waits for no thread or task but one: a
//! chunk it sent to be generated is held from a tick the content names, so the sim waits at that
//! tick for a thread that is not done, which is counted, and a slow client costs only its own
//! datagrams.

use std::iter;
use std::sync::Arc;
use std::thread;
use std::time::Duration;
#[allow(clippy::disallowed_types, reason = "the pacing clock and its tests use monotonic deadlines")]
use std::time::Instant;

use mork_core::actors::position::MorkPosition;
use mork_core::build::{
    Build, Denied, EditPlan, MAX_EDIT_VOXELS, judge, judge_strike_plant, plan_faceted, stance_refuses,
};
use mork_core::content::{
    HerdSeed, HerdTable, HuntTable, KindSight, LightContent, LightShape, MAX_PLAYERS, MAX_PREDICTED_BUILDS,
    MORK_MAX_ACTOR_KINDS, MorkHabitus, MorkHabitusTable, ServerConfig, ServerWorldConfig,
};
use mork_core::movement::facets;
use mork_core::movement::{
    ActorState, Ladders, MorkModeAdmission, MorkMovementMode, MoveInput, duration_ticks, eye_height, held_to_speeds,
    jump_clears_step, overlaps_solid, step, step_seconds, stepping_mode, walking,
};
use mork_core::net::trust::Fingerprint;
use mork_core::protocol::{
    ActorsHeader, BUILD_OUTCOME_RING, BuildOutcome, ChunkDigest, ChunkVersions, ColumnDigest, Deed, EditsEncoder,
    ExactBody, MAX_DIGESTS, MAX_SECTION_EDITS, Message, PLANT_SECTION_BYTES, Part, PlantSection, Refusal, ToldFlags,
    chunk_section_bytes, column_section_bytes, digests_given_way, fold_check, struck_tick, told_position,
};
use mork_core::thread_cpu;
use mork_core::told::budget::Budget;
use mork_core::world::block::MorkBlockId;
use mork_core::world::chunk::Blocks;
use mork_core::world::codec::MAX_ENCODED_BYTES;
use mork_core::world::cone::Beam;
use mork_core::world::coords::{EDGE, VOXEL_METRES, local_xyz};
use mork_core::world::ground::{SquareMaker, SquareView, chunk_nodes, voxel_mark};
use mork_core::world::hash::fnv1a_step;
use mork_core::world::light::{ActorBox, Body, SkyLevels};
use mork_core::world::map::{Map, Q, Square, square_of};
use mork_core::world::perception::{BodyLight, Verdict, Viewer};
use mork_core::world::plants::{
    CELLS_PER_COLUMN, ColumnPlants, Plant, PlantId, PlantKind, PlantRemovalError, PlantRemovalStore, PlantRules, Pool,
};
use mork_core::world::sim_thread;
use mork_core::world::sky::{
    ColumnEdit, MAX_COLUMN_PAYLOAD_BYTES, SEEDED_HEIGHTS_HASH, SkyStore, UNTOUCHED, encode_column_payload,
};
use mork_core::world::slope::reach::StepBox;
use mork_core::world::store::{Captured, ChunkState, ChunkStore, EditError, EditEvent, TableSquares};
use mork_core::world::table::PosTable;
use mork_core::world::voxel::{PLAYER_WORK, RampMode, Voxel};
use mork_core::world::worldgen::Generator;
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};

use crate::ServerOptions;
use crate::actors::{
    Actor, ActorHandle, ActorTable, Done, Interest, NoSlot, PlacingRoom, Reach, Stance, mob_squares_there,
    rejoin_state, rejoin_state_faceted, restore_mob_state_faceted, spawn_mob_state, spawn_mob_state_faceted,
    spawn_state, spawn_state_faceted,
};
use crate::block::Shared;
use crate::characters::{CharacterId, Characters, Placed};
use crate::desk::{
    DespawnMobError, PerceptionReply, PerceptionState, Reply, Request, SpawnMobError, SpawnedMob, Weights,
};
use crate::devtools::admission;
use crate::gate::{Full, Gate};
use crate::generation::Job;
use crate::hearing::{Noise, Noises, loudest};
use crate::lane::{AnswerKind, AnswerSlot, Datagram, Lane, Phase, Want};
use crate::mobs::{
    Allowance, FoldBlock, LightCache, Look, Looks, Mob, Mobs, NotStepped, PerceptionScratch, Sample, SightMark, Target,
    Tier, Verdicts, WanderParams, WanderState, WanderStream, Way, looked_at, steer_towards,
};
use crate::nav::{Heading, Plan, Routes, SizingError};
use crate::pilot::{Exhausted, Pilot, Received};
use crate::residency::Residency;
use crate::spacing::{Bound, DoorStep, SpacingTable, to_a_door, to_a_door_faceted};
use crate::squares::{self, Asker};
use crate::stages::{self, Cracks, Laps, Stage, TickStages, ToldTick};
use crate::stats::{ActorsTold, EditCause, HerdStats, HerdStayedLive, HuntWord, MobState, MobStates};
use crate::told::{Outbox, Sender};

/// How often a sleeping sim looks up to see whether it has been asked to stop.
const STOP_POLL: Duration = Duration::from_millis(50);
/// The most wants of one seat's client a tick refuses for lying far from its player, on new ground. Such a refusal
/// takes nothing from the answers the tick may start, so this alone bounds what one who asks far apart costs.
const REFUSALS_PER_TICK: u32 = 64;

/// What a plan that changed the world made of the chunks: the version of that of its first voxel, and of each other
/// it changed.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Applied {
    pub(super) version: u32,
    pub(super) others: ChunkVersions,
}

/// The desk can count ticks over a recent interval without confusing skipped periods with lost
/// datagrams. Keep the last completed numbers and the exclusive lower bound they still cover.
const TICK_HISTORY: usize = 128;
struct TickHistory {
    numbers: [u64; TICK_HISTORY],
    next: usize,
    after: u64,
}

impl TickHistory {
    const fn new() -> Self {
        Self { numbers: [0; TICK_HISTORY], next: 0, after: 0 }
    }

    fn complete(&mut self, tick: u64) {
        self.after = self.numbers[self.next];
        self.numbers[self.next] = tick;
        self.next = (self.next + 1) % TICK_HISTORY;
    }

    fn last(&self) -> u64 {
        self.numbers[(self.next + TICK_HISTORY - 1) % TICK_HISTORY]
    }

    fn count(&self, after: u64, through: u64) -> Option<u64> {
        (self.after <= after && after <= through && through <= self.last())
            .then(|| self.numbers.iter().filter(|&&tick| after < tick && tick <= through).count() as u64)
    }
}

/// The sim's periods against the wall clock (D-ACRGUUGY43XFEXGW): a tick's number is the count of
/// periods since the sim began, so a period the sim overran, which is skipped, still has a number
/// and game time keeps following wall time.
#[allow(clippy::disallowed_types, reason = "the scheduler owns the next deadline, not the tick")]
struct Clock {
    period: Duration,
    /// When the next tick to run is due.
    due: Instant,
    /// The number of the tick last begun, or of the last period skipped since.
    tick: u64,
}

#[allow(clippy::disallowed_types, reason = "deadline arithmetic on instants the scheduler supplies")]
impl Clock {
    fn new(start: Instant, period: Duration) -> Self {
        Self { period, due: start + period, tick: 0 }
    }

    fn is_due(&self, now: Instant) -> bool {
        now >= self.due
    }

    fn until_due(&self, now: Instant) -> Duration {
        self.due.saturating_duration_since(now)
    }

    /// Starts the due tick: its number, and how late it begins.
    fn begin(&mut self, now: Instant) -> (u64, Duration) {
        self.tick += 1;
        (self.tick, now.saturating_duration_since(self.due))
    }

    /// Ends the tick begun, at `finished`, and returns the whole periods its work ran past. The
    /// period is over whether or not the work fitted in it; the next is the one after, and the
    /// periods past are counted and numbered, not made up.
    fn end(&mut self, finished: Instant) -> u64 {
        self.due += self.period;
        let behind = finished.saturating_duration_since(self.due).as_nanos() / self.period.as_nanos();
        let missed = u64::try_from(behind).unwrap_or(u64::MAX);
        self.due += self.period * u32::try_from(missed).unwrap_or(u32::MAX);
        self.tick += missed;
        missed
    }
}

#[derive(Clone, Copy)]
struct Subscription {
    pos: ChunkPos,
    /// The hash of the chunk as generated, once known: the state of the chunk until it is edited.
    base_hash: Option<u64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Seat {
    Vacant,
    Occupied,
    /// The player is knocking to come back, having just left, or waiting on new ground for the squares of the map
    /// round their character's place or for an actor's slot, so seat and character are theirs until they are let in,
    /// or a tick goes by without their knock.
    Held {
        player: Fingerprint,
        since: u64,
    },
}

/// What came of taking a client's wants in a tick.
#[derive(Clone, Copy)]
struct Starts {
    /// The answers started.
    started: u32,
    /// Whether a want was left for want of the client's part, not for want of an answer slot.
    wanting: bool,
}

/// What a want of a chunk gets, as `Sim::judge` says before anything is claimed for it.
#[derive(Clone, Copy)]
enum Judged {
    /// An answer, as any want: with the table's slot its square is there in, where it is to be generated on new
    /// ground.
    Answer(Option<u16>),
    /// An answer that refuses it and follows nothing: it is not one the client may follow.
    Refused(Refusal),
    /// Refused: its square is not among those the client's own player asks for.
    Far,
    /// Put off to the next tick: its square is among them and not there yet.
    Wait,
}

/// A join read at a gate this tick.
#[derive(Clone, Copy)]
struct Knock {
    gate: usize,
    player: Fingerprint,
    /// Its place in the order of arrival (`Gate::arrival`).
    arrival: u64,
}

/// What the sim knows of one seat's client.
struct Client {
    seat: Seat,
    /// The chunks it follows, the first `len` of the slice, in no order.
    subscriptions: Box<[Subscription]>,
    len: usize,
    /// Where each followed chunk is in `subscriptions`.
    index: PosTable<u32>,
    /// Where the next digests start, so every subscription gets its turn.
    cursor: usize,
    /// The columns whose heights it follows, the first `column_len` of the slice, in no order.
    columns: Box<[ColumnPos]>,
    column_len: usize,
    /// Where each followed column is in `columns`.
    column_index: PosTable<u32>,
    /// Where the next column digests start among the columns an edit changed the heights of.
    column_cursor: usize,
    /// A want taken from the ring that is not answered yet: no answer slot was free for it, the client's part was
    /// used up, or on new ground its square is on the way or its refusals of the tick are spent.
    deferred: Option<Want>,
    /// The wants refused this tick for lying far from the client's player, at most [`REFUSALS_PER_TICK`].
    far_refused: u32,
    /// What each of the lane's answer slots is answering, while it is not the sim's to fill: the
    /// sim's own note of it, since the slot's contents are another thread's to read by then.
    answering: Box<[Option<Want>]>,
    /// The lane's chunk buffers no answer has borrowed.
    free_chunk_buffers: Vec<u32>,
    /// The actor the client plays, while it has the seat and the actor is in the world.
    actor: Option<ActorHandle>,
    /// The character the actor is, held until the seat is free.
    character: Option<CharacterId>,
    /// The place in the order of arrival of the join that was let into the seat, while it is occupied.
    arrival: u64,
    pilot: Pilot,
    /// The actors the client is told of, and the schedule that keeps them.
    sender: Sender,
    /// The damaged blocks the client is told of.
    cracks: CrackSet,
    /// `Sim::ran` tick of the client's last accepted unarmed plant strike (for the 0.5 s cooldown).
    last_plant_strike: Option<u64>,
}

/// How many chunks and columns one client may follow at most.
#[derive(Clone, Copy)]
struct Follows {
    /// The slots of the actor table, which a client's told set is kept over.
    actors: usize,
    /// What a client's tick of actors may take.
    told: Budget,
    /// How long a departure is repeated.
    expiry_ticks: u8,
    /// How old a soon actor's last word is when it is repeated.
    close_turn_ticks: u32,
    chunks: usize,
    columns: usize,
    /// The answer slots of the client's lane.
    answers: usize,
    /// The chunk buffers of the client's lane.
    chunk_buffers: usize,
}

impl Follows {
    fn of(content: &ServerConfig) -> Self {
        Self {
            actors: content.capacity.actors as usize,
            told: content.told_budget(),
            expiry_ticks: content.expiry_ticks(),
            close_turn_ticks: content.world.told.close_turn_ticks,
            chunks: content.world.max_subscriptions() as usize,
            columns: content.world.max_column_subscriptions() as usize,
            answers: content.capacity.answers_in_flight as usize,
            chunk_buffers: content.capacity.chunk_answers_in_flight as usize,
        }
    }
}

impl Client {
    fn new(most: Follows, input_room: usize) -> Self {
        Self {
            seat: Seat::Vacant,
            actor: None,
            character: None,
            arrival: 0,
            pilot: Pilot::new(input_room),
            sender: Sender::new(most.told, most.expiry_ticks, most.close_turn_ticks, most.actors),
            cracks: CrackSet::new(),
            last_plant_strike: None,
            subscriptions: vec![Subscription { pos: ChunkPos::new(0, 0, 0), base_hash: None }; most.chunks]
                .into_boxed_slice(),
            len: 0,
            index: PosTable::new(most.chunks),
            cursor: 0,
            columns: vec![ColumnPos::new(0, 0); most.columns].into_boxed_slice(),
            column_len: 0,
            column_index: PosTable::new(most.columns),
            column_cursor: 0,
            deferred: None,
            far_refused: 0,
            answering: vec![None; most.answers].into_boxed_slice(),
            free_chunk_buffers: (0..most.chunk_buffers)
                .map(|at| u32::try_from(at).expect("a chunk buffer number fits"))
                .collect(),
        }
    }

    const fn bytes(most: Follows, input_room: usize) -> usize {
        size_of::<Self>()
            + most.chunks * size_of::<Subscription>()
            + PosTable::<u32>::bytes(most.chunks)
            + most.columns * size_of::<ColumnPos>()
            + PosTable::<u32>::bytes(most.columns)
            + most.answers * size_of::<Option<Want>>()
            + most.chunk_buffers * size_of::<u32>()
            + Pilot::bytes(input_room)
            + Sender::bytes(&most.told, most.actors)
    }

    /// Empties the seat of all its client was, and leaves it as `then`: free or held.
    fn vacate(&mut self, then: Seat) {
        self.seat = then;
        self.actor = None;
        self.sender.reset();
        self.cracks.clear();
        self.last_plant_strike = None;
        self.character = None;
        self.pilot.reset();
        self.len = 0;
        self.index.clear();
        self.cursor = 0;
        self.column_len = 0;
        self.column_index.clear();
        self.column_cursor = 0;
        self.deferred = None;
        self.far_refused = 0;
        self.answering.fill(None);
    }

    /// Frees a slot that is done with, giving back the chunk buffer its answer borrowed.
    fn free_answer(&mut self, slot: &AnswerSlot) {
        if let Some(chunk) = slot.answer().chunk.take() {
            self.free_chunk_buffers.push(chunk);
        }
        slot.pass_to(Phase::Free);
    }

    /// Stops following the heights of `column`, as `unfollow` does for a chunk.
    fn unfollow_column(&mut self, column: ColumnPos) {
        let Some(at) = self.column_index.get(column.key()) else { return };
        self.column_index.remove(column.key());
        self.column_len -= 1;
        let last = self.columns[self.column_len];
        if at as usize != self.column_len {
            self.columns[at as usize] = last;
            self.column_index.insert(last.key(), at).expect("the column moved was in the table already");
        }
        if self.column_cursor >= self.column_len {
            self.column_cursor = 0;
        }
    }

    /// Stops following `pos`: the last chunk followed takes its place, so the ones followed stay
    /// the first `len` and the digests' turn goes on over them.
    fn unfollow(&mut self, pos: ChunkPos) {
        let Some(at) = self.index.get(pos) else { return };
        self.index.remove(pos);
        self.len -= 1;
        let last = self.subscriptions[self.len];
        if at as usize != self.len {
            self.subscriptions[at as usize] = last;
            self.index.insert(last.pos, at).expect("the chunk moved was in the table already");
        }
        if self.cursor >= self.len {
            self.cursor = 0;
        }
    }

    /// Follows the heights of `column`, or says why not, as `follow` does for a chunk.
    fn follow_column(&mut self, column: ColumnPos) -> Result<(), Refusal> {
        if !column.in_world() {
            return Err(Refusal::OutOfWorld);
        }
        if self.column_index.get(column.key()).is_some() {
            return Ok(());
        }
        let at = u32::try_from(self.column_len).map_err(|_| Refusal::TooManyFollowed)?;
        let place = self.columns.get_mut(self.column_len).ok_or(Refusal::TooManyFollowed)?;
        self.column_index.insert(column.key(), at).map_err(|_| Refusal::TooManyFollowed)?;
        *place = column;
        self.column_len += 1;
        Ok(())
    }

    /// Writes the digests due this tick, at most `count`, into `out`, and returns how many: of the
    /// columns this client follows, those whose sky heights or standing plants an edit changed,
    /// each in its turn. The walk is over the client's own columns, which the content bounds, and
    /// never over every column the edits have changed.
    fn next_column_digests(
        &mut self,
        count: usize,
        sky: &SkyStore,
        plants: &PlantRemovalStore,
        out: &mut [ColumnDigest],
    ) -> usize {
        if sky.is_empty() && plants.used() == 0 {
            return 0;
        }
        let mut written = 0;
        for _ in 0..self.column_len {
            if written == count {
                break;
            }
            let column = self.columns[self.column_cursor];
            self.column_cursor = (self.column_cursor + 1) % self.column_len;
            let state = column_state_of(sky, plants, column);
            if state != UNTOUCHED {
                out[written] = ColumnDigest { column, state };
                written += 1;
            }
        }
        written
    }

    /// Follows `pos` and says where it is among the followed, or says why not: it is not in the world, or the
    /// client follows as many chunks as it may. A chunk it follows already is followed again at no cost.
    fn follow(&mut self, pos: ChunkPos) -> Result<usize, Refusal> {
        if !pos.in_world() {
            return Err(Refusal::OutOfWorld);
        }
        if let Some(at) = self.index.get(pos) {
            return Ok(at as usize);
        }
        let at = u32::try_from(self.len).map_err(|_| Refusal::TooManyFollowed)?;
        let place = self.subscriptions.get_mut(self.len).ok_or(Refusal::TooManyFollowed)?;
        self.index.insert(pos, at).map_err(|_| Refusal::TooManyFollowed)?;
        *place = Subscription { pos, base_hash: None };
        self.len += 1;
        Ok(at as usize)
    }

    /// Why `follow` would refuse `pos`, where it would.
    fn refusal_to_follow(&self, pos: ChunkPos) -> Option<Refusal> {
        if !pos.in_world() {
            Some(Refusal::OutOfWorld)
        } else if self.index.get(pos).is_none() && self.len == self.subscriptions.len() {
            Some(Refusal::TooManyFollowed)
        } else {
            None
        }
    }

    fn learn_base_hash(&mut self, pos: ChunkPos, hash: u64) {
        if let Some(at) = self.index.get(pos) {
            self.subscriptions[at as usize].base_hash = Some(hash);
        }
    }

    /// Writes the digests due this tick, at most `count`, into `out`, and returns how many.
    fn next_digests(&mut self, count: usize, store: &ChunkStore, out: &mut [ChunkDigest]) -> usize {
        let mut written = 0;
        for _ in 0..count.min(self.len) {
            let subscription = self.subscriptions[self.cursor];
            self.cursor = (self.cursor + 1) % self.len;
            let state = store
                .edited_state(subscription.pos)
                .or_else(|| subscription.base_hash.map(|hash| ChunkState { version: 0, hash }));
            if let Some(state) = state {
                out[written] = ChunkDigest { pos: subscription.pos, state };
                written += 1;
            }
        }
        written
    }
}

/// A sight a mob holds of a player: it saw them at their last look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sight {
    target: ActorHandle,
    /// Where they stood at that look.
    place: MorkPosition,
    /// Whether that look was this tick's.
    fresh: bool,
}

/// The look a mob of `sight` takes from where it stands; `None` where its eye is out of the world.
fn viewer_of(sight: KindSight, habitus: &MorkHabitus, state: &ActorState, tick_hz: u32) -> Option<Viewer> {
    let eye = state.position.moved([0.0, eye_height(habitus, state, tick_hz), 0.0])?;
    Some(Viewer { eye, yaw: state.yaw, field_of_view_deg: sight.field_of_view_deg, ranges: sight.ranges })
}

/// Where this tick takes a mob that means `intent`; one a block holds only turns.
fn stepped_or_held(
    held: bool,
    habitus: &MorkHabitus,
    dt: f32,
    state: &ActorState,
    intent: MoveInput,
    ground: &Residency,
) -> ActorState {
    if held {
        ActorState { yaw: intent.yaw, pitch: intent.pitch, ..reduced::in_a_block(state) }
    } else {
        step(habitus, dt, state, intent, ground)
    }
}

/// What a mob's senses gave one tick, which its hunt decides on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Senses {
    /// Of the players it holds a sight of, the one nearest where it stands now.
    seen: Option<Sight>,
    /// With none in sight and a target, whether the target is gone from the actor table.
    target_gone: bool,
    /// The noise the player it hunts made that it hears, unless this very tick's look saw them.
    heard: Option<Noise>,
    /// With none in sight and no target, the nearest noise that wakes it.
    woken_by: Option<Noise>,
}

/// The test seam on a mob's senses: what a watched mob's hunt was given each tick, and, for a control, the senses
/// of another run in their place, ahead of the choice of intent, so that its seen and unseen branches, its hearing
/// and its giving up all run on what it is told. Absent from a build that is not a test.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct SenseTape {
    watched: Option<ActorHandle>,
    told: Option<Vec<Senses>>,
    /// What the watched mob's hunt was given each tick it was stepped, told or its own.
    pub(crate) given: Vec<Senses>,
}

#[cfg(test)]
impl SenseTape {
    fn pass(&mut self, mob: ActorHandle, own: Senses) -> Senses {
        if self.watched != Some(mob) {
            return own;
        }
        let senses = self.told.as_ref().map_or(own, |told| told[self.given.len()]);
        self.given.push(senses);
        senses
    }
}

#[cfg(test)]
impl Sim {
    /// Watches `mob`, and, with `told`, gives it those senses tick by tick in place of its own.
    pub(crate) fn watch_senses(&mut self, mob: ActorHandle, told: Option<Vec<Senses>>) {
        self.tape = SenseTape { watched: Some(mob), told, given: Vec::new() };
    }

    /// What the watched mob's hunt was given each tick.
    pub(crate) fn senses_given(&self) -> &[Senses] {
        &self.tape.given
    }
}

/// Synthetic standing-plant override used only by server unit tests to build exact flat-ground
/// obstacle geometry (`DESIGN-obstacles.md` §2 case 2) without slope noise.
#[cfg(test)]
#[derive(Clone, Copy)]
pub(crate) struct TestPlants<'a> {
    pub(crate) rules: &'a PlantRules,
    pub(crate) col: ColumnPos,
    pub(crate) plants: ColumnPlants,
}

/// Zero-allocation faceted ground + standing plants view for player and mob stepping and queries
/// on resident chunks.
pub(crate) struct FacetGround<'a> {
    residency: &'a Residency,
    /// For the squares of the map its plants are derived from.
    store: Option<&'a ChunkStore>,
    pub(crate) rules: Option<&'a PlantRules>,
    removals: Option<&'a PlantRemovalStore>,
    #[cfg(test)]
    test_plants: Option<TestPlants<'a>>,
}

impl<'a> FacetGround<'a> {
    pub(crate) fn new(
        residency: &'a Residency,
        store: &'a ChunkStore,
        rules: Option<&'a PlantRules>,
        removals: &'a PlantRemovalStore,
    ) -> Self {
        Self {
            residency,
            store: store.on_new_ground().then_some(store),
            rules,
            removals: Some(removals),
            #[cfg(test)]
            test_plants: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn bare(residency: &'a Residency) -> Self {
        Self { residency, store: None, rules: None, removals: None, test_plants: None }
    }

    #[cfg(test)]
    pub(crate) fn with_test_plants(residency: &'a Residency, test: TestPlants<'a>) -> Self {
        Self { residency, store: None, rules: Some(test.rules), removals: None, test_plants: Some(test) }
    }

    /// Cached standing plants for `at` without deriving from cold map squares; `None` only when
    /// the column is in-world and not held in residency's plant cache.
    pub(crate) fn cached_plant_column(&self, at: ColumnPos) -> Option<ColumnPlants> {
        if !at.in_chunk_world() {
            return Some(ColumnPlants::EMPTY);
        }
        #[cfg(test)]
        if let Some(test) = self.test_plants {
            return Some(if at == test.col { test.plants } else { ColumnPlants::EMPTY });
        }
        #[cfg(test)]
        if let Some(col) = self.residency.test_plants_column(at, self.removals.map_or(0, |r| r.mask(at))) {
            return Some(col);
        }
        if self.store.is_none() || self.rules.is_none() {
            return Some(ColumnPlants::EMPTY);
        }
        let ver = self.removals.map_or(0, |removals| removals.version(at));
        self.residency.column_plants(at, ver)
    }
}

impl facets::Ground for FacetGround<'_> {
    fn chunk(&self, at: ChunkPos) -> Option<&facets::ChunkGround> {
        self.residency.chunk_ground(at)
    }

    fn plant_rules(&self) -> Option<&PlantRules> {
        self.rules
    }

    fn plant_column(&self, at: ColumnPos) -> Option<ColumnPlants> {
        if !at.in_chunk_world() {
            return Some(ColumnPlants::EMPTY);
        }
        #[cfg(test)]
        if let Some(test) = self.test_plants {
            return Some(if at == test.col { test.plants } else { ColumnPlants::EMPTY });
        }
        #[cfg(test)]
        if let Some(col) = self.residency.test_plants_column(at, self.removals.map_or(0, |r| r.mask(at))) {
            return Some(col);
        }
        let (Some(store), Some(rules)) = (self.store, self.rules) else {
            return Some(ColumnPlants::EMPTY);
        };
        let ver = self.removals.map_or(0, |removals| removals.version(at));
        if let Some(cached) = self.residency.column_plants(at, ver) {
            return Some(cached);
        }
        let mask = self.removals.map_or(0, |removals| removals.mask(at));
        let sq = square_of(at.key());
        store.with_square(sq, |map, built, seed| ColumnPlants::of(map, rules, built, seed, at, mask))
    }
}

impl Ladders for FacetGround<'_> {
    fn ladder(&self, voxel: [i32; 3]) -> Option<mork_core::world::block::Facing> {
        self.residency.ladder(voxel)
    }
}

/// What the squares of the start are made with, and how many were.
pub(crate) struct Start<'a> {
    /// None where the world has no squares.
    pub(crate) maker: Option<&'a mut SquareMaker<'static>>,
    pub(crate) made: u32,
}

/// Everyone who stands in the world, as the table's asker: by their actor's number.
fn askers<'a>(actors: &'a ActorTable, shared: &'a Shared) -> impl Iterator<Item = Asker> + 'a {
    let player_kind = shared.options.habitus_table.player_kind();
    actors.iter().map(move |(handle, actor)| asker(player_kind, handle, actor))
}

/// What the table is told of `actor`.
fn asker(player_kind: u8, handle: ActorHandle, actor: &Actor) -> Asker {
    let [x, _, z] = actor.state.position.voxel();
    Asker { number: handle.id.into(), player: actor.kind == player_kind, at: [x.into(), z.into()] }
}

/// The numbers of a square of the world.
fn square_numbers(square: Square) -> [i32; 2] {
    square.map(|number| i32::try_from(number).expect("the world's squares are few"))
}

pub(crate) struct Sim {
    /// What a watched mob's senses gave, and the senses a control is told in their place.
    #[cfg(test)]
    tape: SenseTape,
    store: ChunkStore,
    /// The heights sky light starts from, which the edits of `store` change.
    sky: SkyStore,
    generator: Generator,
    clients: Box<[Client]>,
    /// The joins being answered this tick, one for each player, in the order the gates were asked: room for every
    /// gate, read before anything else the tick does.
    knocks: Vec<Knock>,
    /// The changes this tick has made, which each client is told of together.
    edits: TickEdits,
    /// The damage blocks have taken and what hits are dealt by, where a kind bashes.
    bashing: Option<Bashing>,
    /// Separate unsaved LRU of standing-plant damage (512 entries, 60 s decay) on faceted worlds
    /// with plants; `None` (0 bytes) on non-faceted worlds.
    plant_damage: Option<damage::PlantDamage>,
    /// Fixed table of herds, where a kind takes part in herds.
    herds: Option<herds::Herds>,
    /// What a tick's digests are written into.
    digests: [ChunkDigest; MAX_DIGESTS],
    column_digests: [ColumnDigest; MAX_DIGESTS],
    /// Preallocated, persisted record of removed plants on faceted worlds (0 bytes when non-faceted).
    plant_removals: PlantRemovalStore,
    /// Shared standing-plant rules when faceted worldgen carries plants (`None` otherwise).
    plants: Option<Arc<PlantRules>>,
    /// How many answers have been dispatched, which is the order they go out in.
    dispatched: u64,
    actors: ActorTable,
    mobs: Mobs,
    light_cache: LightCache,
    verdicts: Verdicts,
    /// The last look at each player, which the verdicts of its tick are read with.
    looks: Looks,
    /// How many ticks the sim has run since the server started, the one under way not counted: what says whose turn a
    /// look is. Not the tick's number, which skipped periods keep, and which would then starve some ids.
    ran: u64,
    perception: PerceptionScratch,
    /// What the players made noise of this tick, which the mobs that hear read.
    noises: Noises,
    hunt_ticks: u32,
    perception_lights: u32,
    /// Where the mobs have stood, a mob-tick each.
    states: MobStates,
    completed: TickHistory,
    characters: Characters,
    /// The chunks around the players, which their steps collide with.
    residency: Residency,
    /// Reusable scratch for faceted body sweeps and queries (inline, zero heap allocation).
    facet_cells: facets::Cells,
    /// The room every placement of a player or a mob works in, on a faceted world only.
    placing: Option<PlacingRoom>,
    /// Faceted step reach by actor kind, built once at load (inline, zero heap allocation).
    facet_reaches: [Option<facets::Reach>; MORK_MAX_ACTOR_KINDS],
    /// What a mob's step can read, by the kind's number.
    step_boxes: [Option<StepBox>; MORK_MAX_ACTOR_KINDS],
    /// The routes of the mobs whose kinds navigate; `None` where no kind does.
    navigation: Option<Routes>,
    /// What keeps the hunters of the spaced kinds from standing on one another; `None` where no kind is spaced.
    spacing: Option<SpacingTable>,
    /// How the actors rank for the client being told, made afresh for each.
    interest: Interest,
    /// The records of the tick being told to a client, laid in its parts.
    outbox: Outbox,
    /// How long one tick lasts, in seconds, which is what an actor's step covers.
    step_seconds: f32,
    /// The table of the map's squares, on new ground.
    square_table: Option<squares::Table>,
    /// The tick's stages, timed where something keeps them.
    laps: Laps,
    reduced: Reduced,
}

/// How many inputs a player's queue holds: every build a client can predict at once (`MAX_PREDICTED_BUILDS`),
/// plus the walks between them and the lead window ahead, when a link that held its inputs lets them all through.
/// Overdue, an input that carries a build keeps its place (`Pilot::receive`), the walks between two fold into the
/// later one, and those after the last into one place. An input stamped ahead waits in its own, one for each tick
/// from now to the end of the lead window. The queue then applies a build a tick while about an input a tick comes,
/// so it grows no further. A ladder action keeps its place too and shares the room. One that finds the queue full
/// is refused.
pub(crate) fn input_room(lead_ticks: u32) -> usize {
    MAX_PREDICTED_BUILDS as usize + lead_ticks as usize + 2
}

/// Takes a mob from the full tier: it is the reduced tier's from here on, due at once and with no way, and it stands
/// until its turn gives it one, so that no full step is taken before a check of where it is.
fn leave_full_tier(mob: &mut Mob, way: &mut Way, state: &mut ActorState, ran: u64) {
    mob.tier = Tier::Standing { ask_at: ran, allowance: Allowance::Turn };
    *way = Way::NONE;
    (state.velocity[0], state.velocity[2]) = (0.0, 0.0);
}

/// Unified column state combining sky heights and standing-plant removals (`DESIGN-obstacles.md`
/// §4). Returns `sky.state(column)` unchanged when no plants have been removed in `column` so
/// non-faceted worlds keep the exact same version and hash to the bit.
fn column_state_of(sky: &SkyStore, plants: &PlantRemovalStore, column: ColumnPos) -> ChunkState {
    let sky_state = sky.state(column);
    let plant_ver = plants.version(column);
    if plant_ver == 0 {
        return sky_state;
    }
    let base_hash = if sky_state.version == 0 { SEEDED_HEIGHTS_HASH } else { sky_state.hash };
    ChunkState {
        version: sky_state.version.checked_add(plant_ver).expect("unified column version fits u32"),
        hash: fnv1a_step(base_hash, plants.mask(column)),
    }
}

const _: () =
    assert!(MAX_COLUMN_PAYLOAD_BYTES <= MAX_ENCODED_BYTES, "an answer slot's buffer holds a column's payload");

impl Sim {
    /// The navigation `content` asks for over the places residency holds, or `None` where no kind navigates.
    pub(crate) fn nav_plan(
        content: &ServerConfig,
        habitus: &MorkHabitusTable,
        hunt: &HuntTable,
    ) -> Result<Option<Plan>, SizingError> {
        Plan::of(content, resident_places(content), habitus, hunt)
    }

    pub(crate) fn new(
        options: &ServerOptions,
        store: ChunkStore,
        plant_removals: PlantRemovalStore,
        navigation: Option<&Plan>,
        sight_reach_voxels: usize,
    ) -> Self {
        let ServerOptions { content, blocks, habitus_table: habitus, worldgen, spawn_kit, .. } = options;
        let faceted = worldgen.is_faceted();
        let edits = tick_edits(content, &options.hunt_table, faceted);
        let (worldgen, spawn_kit) = (*worldgen, *spawn_kit);
        let most = Follows::of(content);
        let input_room = input_room(content.players.input_lead_ticks);
        let world = &content.world;
        let edited = world.max_edited_chunks as usize;
        let longest_run = blocks.blocks.iter().map(|block| block.ramp_length).max().unwrap_or(0);
        // A world without faceted ground never steps on facets, whatever slope its set names.
        let walk = worldgen.walk_limit().filter(|_| faceted).unwrap_or(facets::Limit::LEVEL);
        let facet_reaches = std::array::from_fn(|kind| {
            let kind = u8::try_from(kind).expect("a kind's number is a byte");
            habitus.of(kind).map(|habitus| facets::Reach::of(habitus, content.tick_hz, walk))
        });
        let step_boxes = std::array::from_fn(|kind| {
            let kind = u8::try_from(kind).expect("a kind's number is a byte");
            if faceted {
                facet_reaches[usize::from(kind)].map(|reach| StepBox::of_faceted(&reach, content.tick_hz))
            } else {
                habitus.of(kind).map(|habitus| StepBox::of(habitus, content.tick_hz, longest_run))
            }
        });
        let step_seconds = step_seconds(content.tick_hz);
        Self {
            reduced: Reduced::new(&store, edits, content.capacity.actors as usize),
            bashing: Bashing::of(content, &options.hunt_table, &options.toughness),
            plant_damage: faceted.then_some(content.world.bash).flatten().map(|limits| {
                damage::PlantDamage::new(
                    limits.damaged_blocks as usize,
                    u64::from(limits.damage_lasts_s) * u64::from(content.tick_hz),
                )
            }),
            herds: herds::Herds::of(content, &options.herd_table),
            store,
            plant_removals,
            plants: options.plants.clone(),
            sky: SkyStore::new(world.terrain_seed, worldgen, *blocks, edited),
            generator: Generator::new(),
            clients: (0..content.capacity.players).map(|_| Client::new(most, input_room)).collect(),
            knocks: Vec::with_capacity(content.capacity.pending_joins as usize),
            edits: TickEdits::new(edits, faceted),
            digests: [ChunkDigest { pos: ChunkPos::new(0, 0, 0), state: ChunkState { version: 0, hash: 0 } };
                MAX_DIGESTS],
            column_digests: [ColumnDigest { column: ColumnPos::new(0, 0), state: UNTOUCHED }; MAX_DIGESTS],
            dispatched: 0,
            actors: ActorTable::new(content.capacity.actors as usize, content.expiry_ticks()),
            mobs: Mobs::new(content.capacity.actors as usize, content.capacity.mob_room()),
            light_cache: LightCache::new(content.capacity.actors as usize),
            verdicts: Verdicts::new(content.capacity.actors as usize),
            looks: Looks::new(content.capacity.players as usize),
            ran: 0,
            perception: PerceptionScratch::new(content.capacity.actors as usize, sight_reach_voxels),
            noises: Noises::new(content.capacity.players as usize),
            #[cfg(test)]
            tape: SenseTape::default(),
            hunt_ticks: 0,
            perception_lights: 0,
            states: MobStates::default(),
            completed: TickHistory::new(),
            characters: Characters::new(
                content.capacity.characters as usize,
                u64::from(content.players.keep_character_after_s),
                content.tick_hz,
                spawn_kit,
            ),
            residency: if worldgen.is_faceted() {
                Residency::new_faceted(
                    resident_places(content),
                    resident_column_places(content),
                    content.capacity.players as usize,
                    content.capacity.loads_in_flight as usize,
                    content.world.sim_reach_chunks(),
                    content.world.chunk_loads_per_tick as usize,
                    u64::from(content.world.load_ticks),
                    blocks,
                )
            } else {
                Residency::new(
                    resident_places(content),
                    resident_column_places(content),
                    content.capacity.players as usize,
                    content.capacity.loads_in_flight as usize,
                    content.world.sim_reach_chunks(),
                    content.world.chunk_loads_per_tick as usize,
                    u64::from(content.world.load_ticks),
                    blocks,
                )
            },
            facet_cells: facets::Cells::new(walk),
            placing: faceted.then(|| PlacingRoom::new(blocks)),
            facet_reaches,
            step_boxes,
            navigation: navigation.as_ref().map(|plan| Routes::new(plan, content.capacity.actors as usize)),
            spacing: SpacingTable::of(&options.hunt_table, habitus, step_seconds, content.capacity.actors as usize),
            interest: Interest::new(content.capacity.actors as usize),
            outbox: Outbox::new(&most.told),
            step_seconds,
            square_table: options.worldgen.is_faceted().then(|| squares::Table::new(content)),
            laps: Laps::default(),
        }
    }

    /// The heap a sim made for `content` and kits of `kit_slots` holds, besides the struct itself,
    /// which lives in the block's owner.
    pub(crate) fn heap_bytes(
        content: &ServerConfig,
        kit_slots: usize,
        hunt: &HuntTable,
        herd: &HerdTable,
        navigation: Option<&Plan>,
        faceted: bool,
    ) -> usize {
        let squares =
            if faceted { squares::Table::bytes(content) + TableSquares::bytes(squares::slots_of(content)) } else { 0 };
        let plant_room = crate::storage::PlantRoom::of(content, faceted);
        let edits = tick_edits(content, hunt, faceted);
        content.capacity.players as usize
            * Client::bytes(Follows::of(content), input_room(content.players.input_lead_ticks))
            + content.capacity.pending_joins as usize * size_of::<Knock>()
            + ChunkStore::bytes(content.world.max_edited_chunks as usize)
            + PlantRemovalStore::bytes(plant_room.dig, plant_room.fell)
            + SkyStore::bytes(content.world.max_edited_chunks as usize)
            + Generator::heap_bytes()
            + TickEdits::bytes(edits, faceted)
            + Bashing::bytes(content, hunt)
            + if faceted {
                content.world.bash.map_or(0, |limits| damage::PlantDamage::bytes(limits.damaged_blocks as usize))
            } else {
                0
            }
            + herds::Herds::bytes(content, herd)
            + ActorTable::bytes(content.capacity.actors as usize)
            + Interest::bytes(content.capacity.actors as usize)
            + Outbox::bytes(&content.told_budget())
            + Mobs::bytes(content.capacity.actors as usize)
            + LightCache::bytes(content.capacity.actors as usize)
            + Verdicts::bytes(content.capacity.actors as usize)
            + Looks::bytes(content.capacity.players as usize)
            + Reduced::bytes(edits, faceted, content.capacity.actors as usize)
            + PerceptionScratch::heap_bytes(content.capacity.actors as usize)
            + Noises::bytes(content.capacity.players as usize)
            + Characters::bytes(content.capacity.characters as usize, kit_slots)
            + Residency::bytes(
                resident_places(content),
                resident_column_places(content),
                content.capacity.players as usize,
                content.capacity.loads_in_flight as usize,
            )
            + if faceted { Residency::ground_bytes(resident_places(content)) } else { 0 }
            + if faceted { Residency::plant_bytes(resident_column_places(content)) } else { 0 }
            + if faceted { PlacingRoom::bytes() } else { 0 }
            + navigation.map_or(0, |plan| plan.bytes(content.capacity.actors as usize))
            + SpacingTable::bytes(hunt, content.capacity.actors as usize)
            + squares
    }

    /// Breakdown of the extra sim heap bytes declared when `faceted` is enabled, for memory-accounting tests.
    #[cfg(test)]
    pub(crate) fn faceted_extra_parts(
        content: &ServerConfig,
        hunt: &HuntTable,
    ) -> (usize, usize, usize, usize, usize, usize, usize) {
        let plant_room = crate::storage::PlantRoom::of(content, true);
        let plain_edits = tick_edits(content, hunt, false);
        let faceted_edits = tick_edits(content, hunt, true);
        (
            PlantRemovalStore::bytes(plant_room.dig, plant_room.fell),
            Residency::plant_bytes(resident_column_places(content)),
            Reduced::bytes(faceted_edits, true, content.capacity.actors as usize)
                - Reduced::bytes(plain_edits, false, content.capacity.actors as usize),
            TickEdits::bytes(faceted_edits, true) - TickEdits::bytes(plain_edits, false),
            content.world.bash.map_or(0, |limits| damage::PlantDamage::bytes(limits.damaged_blocks as usize)),
            PlacingRoom::bytes(),
            Residency::ground_bytes(resident_places(content)),
        )
    }

    pub(crate) fn restore(
        &mut self,
        shared: &Shared,
        image: &crate::storage::Image,
        start: &mut Start<'_>,
    ) -> std::io::Result<()> {
        let mut scratch = mork_core::world::chunk::air();
        // Square by square, so that a save with edits in more squares than the table has spare slots takes one.
        let mut columns: Vec<_> =
            image.edited().iter().map(|chunk| (square_of(chunk.pos), chunk.pos.column())).collect();
        columns.sort_unstable();
        columns.dedup();
        for of_square in columns.chunk_by(|a, b| a.0 == b.0) {
            self.with_squares_at_start(shared, start, [square_numbers(of_square[0].0)], |sim| {
                for &(_, column) in of_square {
                    sim.sky.restore_column(column, &sim.store, &mut sim.generator, &mut scratch);
                }
                ((), None)
            });
        }
        self.characters.restore(&image.characters);
        let faceted = self.store.worldgen().is_faceted();
        if let Some(herds) = self.herds.as_mut() {
            herds.restore(&image.herds);
        }
        for mob in &image.mobs {
            let reach = self.facet_reaches.get(usize::from(mob.kind)).copied().flatten();
            let restored = |habitus: &MorkHabitus,
                            store: &ChunkStore,
                            removals: &PlantRemovalStore,
                            placing: Option<&mut PlacingRoom>| {
                if faceted {
                    let reach = reach.expect("validated mob kind has facet reach");
                    Ok(restore_mob_state_faceted(
                        placing.expect("a faceted world has a placing room"),
                        mob.state,
                        &reach,
                        store,
                        &shared.options.blocks,
                        shared.options.plants.as_deref(),
                        Some(removals),
                    ))
                } else {
                    let velocity = held_to_speeds(habitus, mob.state.velocity);
                    Ok(ActorState { velocity, ..mob.state })
                }
            };
            let [x, _, z] = mob.state.position.voxel();
            let squares = squares::mob_squares([x.into(), z.into()]);
            self.with_squares_at_start(shared, start, squares, |sim| {
                let registered = sim.register_mob(shared, mob.kind, mob.herd, restored);
                let newcomer = registered.as_ref().ok().copied();
                (registered, newcomer)
            })
            .map_err(|why| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("Cannot restore mob kind {}: {why:?}. Check content and actor capacity.", mob.kind),
                )
            })?;
        }
        Ok(())
    }

    /// Populates a new world's herd table from `seeds`, after content's own mobs are spawned.
    pub(crate) fn seed_herds(&mut self, shared: &Shared, seeds: &[HerdSeed]) {
        if let Some(herds) = self.herds.as_mut() {
            let options = &shared.options;
            herds.seed_new_world(
                options.secret_seed,
                options.content.tick_hz,
                &options.content.players,
                &options.herd_table,
                seeds,
            );
        }
    }

    /// Snapshot of current herd gauges and cumulative unfolding/folding counters.
    pub(crate) fn herd_stats(&self) -> HerdStats {
        let Some(herds) = self.herds.as_ref() else {
            return HerdStats::default();
        };
        let mut live = 0_u32;
        let mut far_from_herd = 0_u32;
        let mut stayed_live = HerdStayedLive::default();
        if self.mobs.count() > 0 {
            let join_radius_m = herds.limits.join_radius_m;
            let mut cached: Option<(herds::HerdId, MorkPosition)> = None;
            for (id, mob) in self.mobs.iter() {
                if let Some(block) = mob.fold_block {
                    match block {
                        FoldBlock::NoLine => stayed_live.no_line += 1,
                        FoldBlock::NoRoom => stayed_live.no_room += 1,
                    }
                }
                if let Some(herd_id) = mob.herd {
                    live += 1;
                    let place = match cached {
                        Some((cached_id, place)) if cached_id == herd_id => place,
                        _ => {
                            let place = herds
                                .get(herd_id)
                                .expect("live mob references an existing herd line")
                                .place
                                .to_position();
                            cached = Some((herd_id, place));
                            place
                        }
                    };
                    let (_, actor) = self.actors.occupant(id).expect("mob slot holds an actor");
                    if !herds::within_join_radius(&actor.state.position, &place, join_radius_m) {
                        far_from_herd += 1;
                    }
                }
            }
        }
        herds.stats(live, far_from_herd, stayed_live)
    }

    /// Publishes current herd gauges and unfolding/folding counters to the server's stats.
    pub(crate) fn publish_herds(&self, shared: &Shared) {
        shared.stats.publish_herds(self.herd_stats());
    }

    /// Refreshes the image of the world as the cut `cut`, taken at `tick`; what it did to the chunk image.
    pub(crate) fn capture(
        &mut self,
        file: &mut crate::storage::WorldFile,
        tick: u64,
        cut: crate::storage::Cut,
    ) -> Captured {
        let captured = file.capture(&mut self.store, &mut self.plant_removals, cut);
        self.characters.capture(&mut file.image.characters, tick, |seat| {
            self.actors.get(self.clients[seat].actor?).map(|actor| actor.state)
        });
        file.image.mobs.clear();
        for (handle, actor) in self.actors.iter() {
            if self.mobs.is_mob(handle.id) {
                file.image.mobs.push(crate::storage::SavedMob {
                    kind: actor.kind,
                    state: actor.state,
                    herd: self.mobs.herd_of(handle.id),
                });
            }
        }
        if let Some(herds) = self.herds.as_ref() {
            herds.capture(&mut file.image.herds);
        } else {
            file.image.herds.rows.clear();
            file.image.herds.next_id = std::num::NonZeroU32::MIN;
            file.image.herds.last_served = None;
        }
        captured
    }

    /// The sim thread's whole life.
    #[allow(
        clippy::disallowed_methods,
        clippy::disallowed_types,
        reason = "pace and measure the tick here; run_tick receives only its number"
    )]
    pub(crate) fn run(mut self, shared: &Arc<Shared>, file: crate::storage::WorldFile) {
        let _sim = sim_thread::enter();
        let start = Instant::now();
        let mut clock = Clock::new(start, Duration::from_secs(1) / shared.options.content.tick_hz);
        let mut saves = crate::storage::writer::Saves::launch(shared, file, start);
        let mut healthy = true;
        while !shared.is_stopping() {
            let started = Instant::now();
            if !clock.is_due(started) {
                thread::sleep(clock.until_due(started).min(STOP_POLL));
                continue;
            }
            let Some(started) = saves.admit(clock.due) else {
                healthy = false;
                break;
            };
            if shared.is_stopping() {
                break;
            }
            let (tick, lateness) = clock.begin(started);
            #[cfg(test)]
            shared.saves.control.begun.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let cpu_started = thread_cpu::used();
            let lit_before = self.perception_lights;
            let states_before = self.states;
            self.run_tick(shared, tick);
            let busy_cpu = thread_cpu::since(cpu_started);
            let finished = saves.finished();
            if !saves.in_time(finished) {
                healthy = false;
                break;
            }
            let missed = clock.end(finished);
            // Kept before the tick is counted, so that whoever has read the count finds its stages.
            if let Some((recording, busy_cpu)) = self.laps.recording().zip(busy_cpu) {
                let lit = self.perception_lights.wrapping_sub(lit_before);
                let (cpu, routes) = (self.laps.cpu(), self.laps.routes());
                let (told, edits) = (self.laps.told(), self.laps.edits());
                let states = self.states.since(&states_before);
                let (bashes, herds) = (self.laps.bashes(), self.laps.herds());
                let full_care_checks = self.laps.full_care_checks();
                let edited_chunks = u32::try_from(self.store.edited_chunks()).unwrap_or(u32::MAX);
                let spin = stages::spin();
                let figures = TickStages {
                    tick,
                    busy_cpu,
                    spin,
                    cpu,
                    routes,
                    lit,
                    told,
                    edits,
                    answers_started: self.laps.answers_started,
                    chunks_sent: self.laps.chunks_sent,
                    squares: self.laps.squares,
                    bashes,
                    herds,
                    full_care_checks,
                    edited_chunks,
                    states,
                };
                // What a pursuer holds of its route has not changed since its age was taken: the mobs' steps stamp
                // only where the crowd stood them, and no actor comes or goes after routing.
                let pursuits = self.pursuits().map(|(mob, since)| (mob, since.is_some()));
                shared.stats.keep_stages(recording, &figures, pursuits, self.laps.herd_placements());
            }
            shared.stats.record_tick(lateness, busy_cpu, finished - started, missed);
            if !saves.boundary(&mut self, clock.tick, clock.due.checked_sub(clock.period).expect("clock advanced")) {
                healthy = false;
                break;
            }
        }
        if !healthy || !saves.stop(&mut self, clock.tick) {
            shared.saves.fail();
            shared.signal_stop();
        }
        shared.saves.close();
    }

    /// One tick: who knocks, the operator's requests, who has left, the joins, what each client asked, the
    /// chunks held around the players, the players' steps, and then what each client is told. Clients go in
    /// an order that rotates a place each tick, so that none is always last.
    pub(crate) fn run_tick(&mut self, shared: &Shared, tick: u64) {
        // For the rigs that tick the sim on their own thread, which `run` has not marked.
        let _sim = sim_thread::enter();
        self.laps.start(shared.stats.recording_stages());
        self.actors.begin_tick(tick);
        self.take_knocks(shared, tick);
        self.end_holds(shared);
        self.take_operator_requests(shared);
        self.depart(shared, tick);
        self.take_squares(shared, tick);
        self.admit_joins(shared, tick);
        let tick_first = shared.options.content.sending.tick_first;
        if tick_first {
            self.laps.skip();
            self.announce_tick(shared, tick);
            self.laps.lap(Stage::Telling);
        }
        let seats = self.clients.len();
        let first = usize::try_from(tick % seats as u64).expect("a seat count fits");
        let order = |turn: usize| (first + turn) % seats;
        self.take_all_asks(shared, tick, order);
        self.ask_squares(shared, tick);
        self.laps.skip();
        self.keep_residency(tick, shared);
        self.laps.lap(Stage::Ground);
        self.noises.clear();
        for turn in 0..seats {
            self.step_player(order(turn), shared, tick);
        }
        self.laps.lap(Stage::Stepping);
        if self.herds.is_some() {
            let refused_before = self.laps.recording().map(|_| self.herds.as_ref().expect("herds present").refused());
            let out = self.step_herds(shared);
            if let Some(before) = refused_before {
                let refused = self.herds.as_ref().expect("herds present").refused().since(&before);
                self.laps.note_herds(stages::HerdCounts {
                    tries: out.tries,
                    reads: out.reads,
                    placed: out.placed,
                    folded: out.folded,
                    refused,
                });
            }
            self.laps.lap(Stage::Herds);
        }
        self.tier_mobs(shared);
        self.laps.lap(Stage::Stepping);
        self.step_navigation(shared, tick);
        self.note_route_ages(tick);
        self.step_mobs(shared, tick);
        self.laps.lap(Stage::Stepping);
        self.publish_pursuit(shared);
        self.laps.skip();
        self.edits.group();
        let told = (!tick_first).then(|| Datagram::of(&Message::Tick { tick }));
        for turn in 0..seats {
            self.tell(order(turn), shared, tick, told.as_ref());
        }
        self.edits.clear();
        self.laps.lap(Stage::Telling);
        // Last, so that a fault is told with the tick that met it.
        if let Some(there) = self.store.table_squares() {
            shared.stats.square_faults(there.faults());
        }
        self.ran += 1;
        self.completed.complete(tick);
    }

    /// Gives the mobs that hold a target the routes they ask for, by the places they remember their targets at,
    /// before the mobs step.
    #[allow(
        clippy::disallowed_methods,
        reason = "the stage's CPU is read for the stats alone: nothing the sim does depends on it"
    )]
    fn step_navigation(&mut self, shared: &Shared, tick: u64) {
        let Some(navigation) = self.navigation.as_mut() else { return };
        let (actors, mobs) = (&self.actors, &self.mobs);
        let cpu_started = thread_cpu::used();
        self.laps.skip();
        navigation.find_goals(&self.residency, tick, |id| {
            let (handle, actor) = actors.occupant(u16::try_from(id).expect("actor id fits"))?;
            let target = mobs.get(handle).filter(|mob| mob.tier == Tier::Full)?.target()?;
            let at = actor.state.position;
            Some(crate::nav::Want { kind: actor.kind, target: target.handle, place: target.last_seen, at })
        });
        self.laps.lap(Stage::Goals);
        navigation.build(&self.residency);
        self.laps.lap(Stage::Builds);
        shared.stats.record_nav_cpu(thread_cpu::since(cpu_started));
    }

    /// Each pursuer, with the tick it was given the route it follows, where it has one.
    fn pursuits(&self) -> impl Iterator<Item = (ActorHandle, Option<u64>)> {
        self.navigation.iter().flat_map(move |navigation| {
            (0..self.actors.capacity()).filter_map(move |id| {
                let id = u16::try_from(id).expect("actor id fits");
                let pursuing = navigation.pursuit(usize::from(id))?;
                let (mob, _) = self.actors.occupant(id)?;
                Some((mob, pursuing.route_since))
            })
        })
    }

    /// Takes the ages of the routes the pursuers hold this tick, where the tick's stages are kept.
    fn note_route_ages(&mut self, tick: u64) {
        if self.laps.recording().is_none() {
            return;
        }
        let mut ages = stages::RouteAges::default();
        for since in self.pursuits().filter_map(|(_, since)| since) {
            ages.routed += 1;
            ages.age_sum += tick - since;
            ages.age_max = ages.age_max.max(tick - since);
        }
        self.laps.note_routes(ages);
        self.laps.skip();
    }

    /// Publishes what navigation and the pack's push did and where the mobs have stood: one snapshot of the three a
    /// tick, after the mobs have stepped, mobs or none. The one this sim has no table for is all zero.
    fn publish_pursuit(&self, shared: &Shared) {
        let nav = self.navigation.as_ref().map(Routes::stats).unwrap_or_default();
        let spacing = self.spacing.as_ref().map(SpacingTable::stats).unwrap_or_default();
        shared.stats.publish_pursuit(nav, spacing, self.states);
    }

    /// Steps the mobs after players, tiering and navigation: takes looks, gathers the pack, walks
    /// the reduced tier, steps the full tier in ascending actor-id order, and applies due bash
    /// breaks. Publishes `hunt_ticks` and `perception_lights` together in one atomic word when at
    /// least one mob in the table has sight.
    fn step_mobs(&mut self, shared: &Shared, tick: u64) {
        self.take_looks(shared, tick);
        if self.mobs.count() == 0 {
            return;
        }
        self.gather_pack();
        self.walk_reduced_mobs(shared);
        // Of either tier: a mob that has sight and is not stepped this tick still counts it.
        let mut looking = false;
        for id in 0..self.actors.capacity() {
            let id = u16::try_from(id).expect("actor id fits");
            if let Some((handle, _)) = self.actors.occupant(id)
                && let Some(mob) = self.mobs.get(handle)
            {
                looking |= mob.sight.is_some();
                let stepped = (mob.tier == Tier::Full).then(|| self.step_mob(handle, shared, tick)).flatten();
                self.count_state(handle, stepped);
            }
        }
        self.break_due(shared);
        if looking {
            self.hunt_ticks = self.hunt_ticks.wrapping_add(1);
            let word = HuntWord { hunt_ticks: self.hunt_ticks, perception_lights: self.perception_lights };
            shared.stats.publish_hunt(word);
        }
    }

    /// The tick of each mob of the reduced tier: the place it takes, and its pause and target counted on.
    fn walk_reduced_mobs(&mut self, shared: &Shared) {
        self.laps.lap(Stage::Stepping);
        for id in 0..self.actors.capacity() {
            let id = u16::try_from(id).expect("actor id fits");
            if let Some((mob, _)) = self.actors.occupant(id)
                && self.mobs.get(mob).is_some_and(|mob| mob.tier != Tier::Full)
            {
                self.walk_reduced(mob);
                // A change of tier, either way, starts its sample and door memory anew.
                *self.mobs.sample_mut(mob) = Sample::NONE;
                *self.mobs.door_mut(mob) = DoorStep::NONE;
            }
        }
        shared.stats.reduced_walked(self.reduced.take_walked_mm());
        self.laps.lap(Stage::Reduced);
    }

    /// Says whose each mob's tick is, and then runs the reduced tier's round of falls and checks
    /// from the first actor that was not served, so that one it promotes participates in routing,
    /// the pack and stepping on this tick, and those it keeps are left out.
    fn tier_mobs(&mut self, shared: &Shared) {
        self.touch_reduced(shared);
        self.laps.lap(Stage::Reduced);
        let mut due = false;
        for id in 0..self.actors.capacity() {
            let id = u16::try_from(id).expect("actor id fits");
            if let Some((mob, _)) = self.actors.occupant(id).filter(|_| self.mobs.is_mob(id)) {
                due |= self.assign_tier(mob, shared);
            }
        }
        self.laps.lap(Stage::Stepping);
        if due {
            self.serve_reduced(shared);
            self.laps.lap(Stage::Reduced);
        } else {
            self.release_gone_turn();
        }
    }

    /// Keeps the look of each player whose turn this tick is, where they stand as the mobs begin to step, mobs or none:
    /// a mob that takes no part has no verdict of this tick, and so no sight until the next.
    fn take_looks(&mut self, shared: &Shared, tick: u64) {
        let player_kind = shared.options.habitus_table.player_kind();
        let every = shared.options.content.world.look_every_ticks;
        for id in 0..self.actors.capacity() {
            let id = u16::try_from(id).expect("actor id fits");
            if !looked_at(self.ran, id, every) {
                continue;
            }
            let Some((handle, actor)) = self.actors.occupant(id).filter(|(_, actor)| actor.kind == player_kind) else {
                continue;
            };
            let actors = &self.actors;
            self.looks.keep(Look { handle, tick, place: actor.state.position }, |held| actors.get(held).is_some());
        }
    }

    /// Gathers the pack of this tick: the spaced mobs of the full tier that hold a target, where they stand as
    /// mob stepping begins, so that what pushes a mob does not depend on the order the mobs step in.
    fn gather_pack(&mut self) {
        let Some(spacing) = self.spacing.as_mut() else { return };
        spacing.gather();
        for id in 0..self.actors.capacity() {
            let id = u16::try_from(id).expect("actor id fits");
            let Some((handle, actor)) = self.actors.occupant(id) else { continue };
            if self.mobs.get(handle).is_some_and(|mob| mob.tier == Tier::Full && mob.target().is_some()) {
                spacing.join(actor.kind, id, &actor.state.position);
            }
        }
    }

    /// Why the full tier does not step the mob at `position`, if it does not. It is wanted where every chunk
    /// its step can read is within the sim's reach of a player, which follows position alone, and ready where
    /// they are held too; until then it is told and perceives nothing, so that its full step never reads ground
    /// that is not held.
    fn not_stepped(&self, kind: u8, position: &MorkPosition) -> Option<NotStepped> {
        let read = self.step_boxes[usize::from(kind)].expect("a mob is only spawned of a kind the content has");
        let (low, high) = read.chunks(position);
        if !self.residency.wants(low, high) {
            Some(NotStepped::Unwanted)
        } else if !self.residency.holds(low, high) {
            Some(NotStepped::Waiting)
        } else {
            None
        }
    }

    /// Says whose the mob's tick is, and whether the reduced tier's round has it to serve. The full tier gives up
    /// one whose box is not ready, which is counted by why: it is the reduced tier's from here on, due at once and
    /// with no way, falling if it is in the air.
    fn assign_tier(&mut self, handle: ActorHandle, shared: &Shared) -> bool {
        let Some(&Actor { kind, state, .. }) = self.actors.get(handle) else { return false };
        let not_stepped = self.not_stepped(kind, &state.position);
        let ran = self.ran;
        let (mob, way) = self.mobs.with_way(handle).expect("mob exists");
        let ready = not_stepped.is_none();
        let was_ready = std::mem::replace(&mut mob.ready, ready);
        if !ready {
            // A climber holds its ladder with no input, and a flier hangs: only a walker off the ground falls.
            let falls = state.mode.on_foot() && !state.grounded;
            match mob.tier {
                Tier::Falling(_) => {}
                _ if falls => {
                    mob.tier = Tier::Falling(Allowance::Turn);
                    // An edit about it on this tick has it look on its first tick of fall.
                    let look = way.look;
                    *way = Way::NONE;
                    way.look = look;
                }
                Tier::Full => {
                    let state = &mut self.actors.get_mut(handle).expect("it was there").state;
                    leave_full_tier(mob, way, state, ran);
                }
                Tier::Standing { .. } => {}
            }
        } else if !was_ready && let Tier::Standing { ref mut ask_at, allowance } = mob.tier {
            // Its ground has just come to be held: a turn, and its check, are due.
            if *ask_at > ran || allowance == Allowance::Held {
                *ask_at = ran;
            }
        }
        let counted = not_stepped.filter(|_| !matches!(mob.tier, Tier::Falling(_)));
        mob.idle.count(counted);
        match counted {
            Some(NotStepped::Unwanted) => shared.stats.mob_unwanted(),
            Some(NotStepped::Waiting) => shared.stats.mob_waited(mob.idle.waiting_ticks),
            None => {}
        }
        match mob.tier {
            Tier::Full => false,
            Tier::Standing { ask_at, .. } => ask_at <= ran,
            Tier::Falling(_) => true,
        }
    }

    /// Whether a block in the body of a mob of the full tier holds it where it is this tick. A step stops a body only
    /// at the faces it comes to, so it would take one out through a block laid in it: that one keeps its place until
    /// the block is gone, as in the reduced tier. The voxels about it are all held, or it would not be this tier's.
    ///
    /// It is told standing while it is held. As a far mob's release has it, one let out over nothing is in the air in
    /// `state` from this tick, with neither a step up nor a jump.
    fn held_by_a_block(
        &mut self,
        handle: ActorHandle,
        kind: u8,
        habitus: &MorkHabitus,
        state: &mut ActorState,
    ) -> bool {
        let flies_through = habitus.fly_through().is_some() && state.mode == MorkMovementMode::FlyThrough;
        if self.store.worldgen().is_faceted() {
            let ground = FacetGround::new(&self.residency, &self.store, self.plants.as_deref(), &self.plant_removals);
            let inside =
                !flies_through && facets::overlaps_solid(&mut self.facet_cells, habitus, &state.position, &ground);
            let was = std::mem::replace(&mut self.mobs.with_way(handle).expect("mob exists").1.look, inside);
            if was && !inside {
                let reach = self.facet_reaches[usize::from(kind)].expect("mob kind has facet reach");
                if !facets::bears(&mut self.facet_cells, &reach, state, &ground) {
                    state.grounded = false;
                }
            }
            return inside;
        }
        let inside = !flies_through && overlaps_solid(habitus, &state.position, &self.residency);
        let was = std::mem::replace(&mut self.mobs.with_way(handle).expect("mob exists").1.look, inside);
        if was && !inside && !reduced::bears(habitus, self.step_seconds, state, &self.residency) {
            state.grounded = false;
        }
        inside
    }

    /// The full tier's tick of the mob `handle`; its state where it ends the tick holding a target.
    fn step_mob(&mut self, handle: ActorHandle, shared: &Shared, tick: u64) -> Option<MobState> {
        let mob_copy = self.mobs.get(handle).copied()?;
        let &Actor { kind, mut state, .. } = self.actors.get(handle)?;
        let habitus = shared.options.habitus_table.of(kind).expect("a mob is only spawned of a kind the content has");
        let viewer = mob_copy
            .sight
            .map(|sight| viewer_of(sight, habitus, &state, shared.options.content.tick_hz).ok_or(()))
            .transpose()
            .ok()?;
        let held = self.held_by_a_block(handle, kind, habitus, &mut state);
        self.laps.lap(Stage::Stepping);
        let senses = self.sense(handle, &mob_copy, &state.position, kind, viewer.as_ref(), shared, tick);
        self.laps.lap(Stage::Sensing);
        #[cfg(test)]
        let senses = self.tape.pass(handle, senses);
        let (mut intent, target) = self.mob_intent(handle, kind, habitus, &state, senses, shared);
        // A mob is chasing for as long as it holds a target, seen or walked to where it was last seen, and stops
        // on giving it up.
        let mut reset_sample = target.is_some_and(|t| mob_copy.target().is_none_or(|held| held.handle != t.handle));
        if target.is_none() || reset_sample {
            *self.mobs.door_mut(handle) = DoorStep::NONE;
        }
        if let Some(target) = target {
            shared.stats.mob_hunting();
            reset_sample |= self.pursuing(handle, kind, habitus, &state, &mut intent, target.last_seen);
        }
        let (stepped, blocked_plant, tried) = if self.store.worldgen().is_faceted() {
            let reach = self.facet_reaches[usize::from(kind)].expect("mob kind has facet reach");
            let jumps = intent.forward > 0
                && target.is_some()
                && (reset_sample || {
                    let hunt = shared.options.hunt_table.of(kind).expect("a mob with a target hunts");
                    self.may_jump_again(handle, hunt, shared.options.content.tick_hz)
                });
            let ground = FacetGround::new(&self.residency, &self.store, self.plants.as_deref(), &self.plant_removals);
            let (next, blocked_plant) = if held {
                (ActorState { yaw: intent.yaw, pitch: intent.pitch, ..reduced::in_a_block(&state) }, None)
            } else if jumps {
                let res = facets::step_jumping_actor(&mut self.facet_cells, &reach, &state, intent, &ground);
                (res.state, res.blocked_plant)
            } else {
                let res = facets::step_actor(&mut self.facet_cells, &reach, &state, intent, &ground);
                (res.state, res.blocked_plant)
            };
            (next, blocked_plant, facets::tried(&reach, &state, intent))
        } else {
            (
                stepped_or_held(held, habitus, self.step_seconds, &state, intent, &self.residency),
                None,
                walking(habitus, self.step_seconds, &state, intent),
            )
        };
        #[cfg(feature = "test-hooks")]
        if !held && self.store.worldgen().is_faceted() {
            siege_bench::hooks::count(&siege_bench::hooks::STEP_SWEEPS, u64::from(self.facet_cells.sweeps()));
            siege_bench::hooks::count(&siege_bench::hooks::CAPPED_STEPS, u64::from(self.facet_cells.reached_cap()));
        }
        self.keep_step(handle, stepped, target.is_some());
        let target = target?;
        let short = states::short_of(&state.position, &stepped.position, tried, self.step_seconds);
        let stepped = Stepped {
            habitus,
            hunt: shared.options.hunt_table.of(kind).expect("a mob with a target hunts"),
            // A hunter walks: nothing asks a mob to fly, and it grabs no ladder.
            tried,
            after: stepped,
            short,
            intent,
            place: target.last_seen,
            in_sight: senses.seen.is_some(),
            reset_sample,
            held,
            blocked_plant,
        };
        let (mob_state, judged) = self.hunter_state(handle, &stepped, shared.options.content.tick_hz);
        self.note_obstructions(shared, tick, handle, mob_state, &stepped, judged.stops);
        #[cfg(feature = "test-hooks")]
        let swept = self.facet_cells.sweeps();
        self.bash(shared, handle, kind, &stepped, mob_state, judged, tick);
        #[cfg(feature = "test-hooks")]
        siege_bench::hooks::count(
            &siege_bench::hooks::STRIKE_SWEEPS,
            u64::from(self.facet_cells.sweeps().saturating_sub(swept)),
        );
        Some(mob_state)
    }

    /// Updates `handle`'s hunt target and wander from `senses`, and returns its base move intent and current target.
    fn mob_intent(
        &mut self,
        handle: ActorHandle,
        kind: u8,
        habitus: &MorkHabitus,
        state: &ActorState,
        senses: Senses,
        shared: &Shared,
    ) -> (MoveInput, Option<Target>) {
        let tick_hz = shared.options.content.tick_hz;
        let arrive_m = || shared.options.hunt_table.of(kind).expect("a mob with hunt state hunts").arrive_m;
        let Mob { hunt, wander, herd, .. } = self.mobs.get_mut(handle).expect("mob exists");
        // A mob that does not hunt is given no senses to act on, and only wanders or stands.
        let intent = if let Some(hunt) = hunt.as_mut()
            && let Some(sight) = senses.seen
        {
            // A mob that turns to another target goes by no route until routing has one for it: the route it has
            // is for the first's places.
            let held = hunt.target;
            let turned = held.is_some_and(|held| held.handle != sight.target);
            if let Some(from) = held.filter(|_| turned) {
                self.verdicts.spend_heard(handle, from.handle);
            }
            // The place is the newest a look or a noise gave: a look's on its own tick and on taking the target, and
            // between looks whatever the mob has.
            let mut place = held.filter(|_| !turned && !sight.fresh).map_or(sight.place, |held| held.last_seen);
            if let Some(noise) = senses.heard {
                place = noise.place;
                self.verdicts.mark_heard(handle, sight.target);
                shared.stats.noise_heard_in_sight();
            }
            hunt.target = Some(Target { handle: sight.target, last_seen: place, ticks_unseen: 0 });
            // A target within reach is stood before, whatever route there is; beyond reach, cap a routed step by the
            // distance-only braking wish so a navigator neither snaps back to full speed near reach nor stalls beneath
            // an overhead target.
            let ground = FacetGround::new(&self.residency, &self.store, self.plants.as_deref(), &self.plant_removals);
            let mut facet_query = states::FacetQuery { cells: &mut self.facet_cells, ground };
            let facet = self.store.worldgen().is_faceted().then_some(&mut facet_query);
            states::steer_seen(habitus, arrive_m(), self.step_seconds, state, &place, &self.residency, facet, || {
                (!turned).then(|| routed(&mut self.navigation, &self.residency, kind, handle.id, state)).flatten()
            })
        } else if let Some(hunt) = hunt.as_mut()
            && let Some(ref mut target) = hunt.target
        {
            if senses.target_gone {
                hunt.target = None;
                if let Some(wander) = wander {
                    wander.reset_at(state.position);
                }
                MoveInput { yaw: state.yaw, ..MoveInput::default() }
            } else {
                // Only its own target's noise renews what it remembers: another player's neither turns it nor
                // keeps it.
                if let Some(noise) = senses.heard {
                    (target.last_seen, target.ticks_unseen) = (noise.place, 0);
                    shared.stats.target_reacquired_by_hearing();
                } else {
                    target.ticks_unseen += 1;
                }
                if target.ticks_unseen >= hunt.give_up_ticks {
                    hunt.target = None;
                    if let Some(wander) = wander {
                        wander.reset_at(state.position);
                    }
                    MoveInput { yaw: state.yaw, ..MoveInput::default() }
                } else {
                    let goal = target.last_seen;
                    let ground =
                        FacetGround::new(&self.residency, &self.store, self.plants.as_deref(), &self.plant_removals);
                    let mut facet_query = states::FacetQuery { cells: &mut self.facet_cells, ground };
                    let facet = self.store.worldgen().is_faceted().then_some(&mut facet_query);
                    let straight =
                        states::straight_to_remembered(habitus, arrive_m(), state, &goal, &self.residency, facet);
                    routed(&mut self.navigation, &self.residency, kind, handle.id, state).unwrap_or(straight)
                }
            }
        } else if let Some(hunt) = hunt.as_mut()
            && let Some(noise) = senses.woken_by
        {
            // Woken: it hunts the player who made the noise, from where they made it.
            hunt.target = Some(Target { handle: noise.source, last_seen: noise.place, ticks_unseen: 0 });
            shared.stats.mob_woken_by_hearing();
            let straight = steer_towards(&state.position, &noise.place, arrive_m(), state.yaw);
            routed(&mut self.navigation, &self.residency, kind, handle.id, state).unwrap_or(straight)
        } else if let Some(wander) = wander {
            let herds = self.herds.as_ref();
            let mob_herd = *herd;
            wander
                .step_intent(&state.position, state.yaw, tick_hz, || herds.and_then(|herds| herds.anchor_of(mob_herd?)))
        } else {
            MoveInput { yaw: state.yaw, ..MoveInput::default() }
        };
        (intent, hunt.and_then(|hunt| hunt.target))
    }

    /// Updates a pursuer's `intent` toward `place` and reports whether a new step to a door began this tick: with the
    /// push of its pack on it where its kind is spaced — or unpushed at the mouth of a door ahead, stepping along the
    /// wall to one where it finds no routes, and pushed again once in the lane — and a jump where one clears the step
    /// ahead.
    fn pursuing(
        &mut self,
        handle: ActorHandle,
        kind: u8,
        habitus: &MorkHabitus,
        state: &ActorState,
        intent: &mut MoveInput,
        place: MorkPosition,
    ) -> bool {
        let wish = *intent;
        let mut began_door = false;
        let faceted = self.store.worldgen().is_faceted();
        if let Some(spacing) = self.spacing.as_mut() {
            // A kind that follows routes is told by them that a door is ahead; any other looks for one.
            let routes = self.navigation.as_ref().filter(|routes| routes.navigates(kind));
            let door = self.mobs.door_mut(handle);
            let was_holding = door.is_holding();
            #[cfg(feature = "test-hooks")]
            let swept = self.facet_cells.sweeps();
            let facet_ground =
                FacetGround::new(&self.residency, &self.store, self.plants.as_deref(), &self.plant_removals);
            *intent = spacing.separated(kind, handle.id, state, wish, |kind_spacing, push| {
                routes.map_or_else(
                    || {
                        if faceted {
                            to_a_door_faceted(
                                habitus,
                                kind_spacing,
                                self.step_seconds,
                                state,
                                (wish, &place),
                                door,
                                (&mut self.facet_cells, &facet_ground, push),
                            )
                        } else {
                            to_a_door(
                                habitus,
                                kind_spacing,
                                self.step_seconds,
                                state,
                                (wish, &place),
                                door,
                                &self.residency,
                            )
                        }
                    },
                    |routes| routes.bound(usize::from(handle.id)).then_some(Bound::before(wish)),
                )
            });
            began_door = !was_holding && door.is_holding();
            #[cfg(feature = "test-hooks")]
            siege_bench::hooks::count(
                &siege_bench::hooks::DOOR_SWEEPS,
                u64::from(self.facet_cells.sweeps().saturating_sub(swept)),
            );
        }
        if !self.store.worldgen().is_faceted()
            && intent.forward > 0
            && jump_clears_step(habitus, self.step_seconds, state, *intent, &self.residency)
        {
            intent.jump = true;
        }
        began_door
    }

    /// Keeps what a step left of the mob `handle`, and tells the wander of one that is not chasing where it got to.
    fn keep_step(&mut self, handle: ActorHandle, state: ActorState, chasing: bool) {
        if !chasing && let Some(ref mut wander) = self.mobs.get_mut(handle).expect("mob exists").wander {
            wander.after_step(&state.position);
        }
        if let Some(actor) = self.actors.get_mut(handle) {
            actor.state = state;
            actor.chasing = chasing;
        }
    }

    /// What `handle`'s senses give this tick, which its hunt decides on, after it has looked through `viewer` at the
    /// players whose look this is, where its kind sees: the player it holds a sight of; the noise its
    /// target made that it hears, unless this very tick's look saw them; and, with no target and none in sight, the
    /// nearest noise that wakes it. A player it turns to by sight is its target from this tick.
    #[allow(clippy::too_many_arguments)]
    fn sense(
        &mut self,
        handle: ActorHandle,
        mob: &Mob,
        position: &MorkPosition,
        kind: u8,
        viewer: Option<&Viewer>,
        shared: &Shared,
        tick: u64,
    ) -> Senses {
        if let Some(viewer) = viewer {
            self.perceive_targets(handle, viewer, shared, tick);
        }
        let Some(hunt) = mob.hunt else { return Senses::default() };
        let seen = self.held_sight(handle, hunt.target, position, tick);
        let (mut target_gone, mut heard, mut woken_by) = (false, None, None);
        let hearing = shared.options.hearing_table.of(kind);
        let heard_of =
            |source| hearing.and_then(|ear| self.noises.heard_of(source, position, ear.range_scale)).copied();
        match (seen, hunt.target) {
            (Some(sight), _) => {
                if !sight.fresh {
                    heard = heard_of(sight.target);
                }
            }
            (None, Some(target)) if self.actors.get(target.handle).is_some() => heard = heard_of(target.handle),
            (None, Some(_)) => target_gone = true,
            (None, None) => {
                woken_by = hearing.and_then(|ear| self.noises.nearest(position, ear.range_scale)).copied();
            }
        }
        Senses { seen, target_gone, heard, woken_by }
    }

    /// Of the players `viewer_handle` holds a sight of, the one nearest where it stands now to where they stood at
    /// their look, the lower actor id of two at the same distance.
    fn held_sight(
        &self,
        viewer_handle: ActorHandle,
        hunted: Option<Target>,
        position: &MorkPosition,
        tick: u64,
    ) -> Option<Sight> {
        let mut best: Option<(f32, Sight)> = None;
        for look in self.looks.all() {
            if self.actors.get(look.handle).is_none() {
                continue;
            }
            let entry = self.verdicts.get(viewer_handle.id, look.handle.id);
            let counts = match entry.mark {
                SightMark::Unmarked => true,
                SightMark::Heard => hunted.is_some_and(|target| target.handle == look.handle),
                SightMark::Spent => false,
            };
            if !entry.is_of(viewer_handle, look.handle, look.tick) || entry.verdict != Verdict::Seen || !counts {
                continue;
            }
            let [dx, dy, dz] = position.to(&look.place);
            let dist_sq = dx * dx + dy * dy + dz * dz;
            if best.is_none_or(|(best_sq, held)| {
                dist_sq.total_cmp(&best_sq).then(look.handle.id.cmp(&held.target.id)).is_lt()
            }) {
                best = Some((dist_sq, Sight { target: look.handle, place: look.place, fresh: look.tick == tick }));
            }
        }
        best.map(|(_, sight)| sight)
    }

    /// Records `viewer_handle`'s verdict on every player whose look is this tick's.
    fn perceive_targets(&mut self, viewer_handle: ActorHandle, viewer: &Viewer, shared: &Shared, tick: u64) {
        let seen_from = shared.options.sight_table.seen_from_level();
        for index in 0..self.looks.all().len() {
            let Look { handle: target, tick: looked, place: target_pos } = self.looks.all()[index];
            if looked != tick {
                continue;
            }
            let Some(target_actor) = self.actors.get(target) else { continue };
            let target_habitus = shared.options.habitus_table.of(target_actor.kind).expect("player kind has habitus");
            let Some(body) = Body::of_actor(target_habitus, &target_pos) else { continue };
            if !viewer.in_range_and_fov(body) {
                self.verdicts.record(viewer_handle, target, tick, Verdict::OutOfSight, 0);
                continue;
            }
            let cached = self.light_cache.slot(target.id);
            if cached.tick != tick || cached.generation != target.generation {
                // A target that has not moved since the world last changed is lit from the world's
                // light it was already, which the flood made: only the sky's level and the carried
                // lights are new.
                let revision = self.residency.revision();
                let world_held = cached.generation == target.generation
                    && cached.world_revision == revision
                    && cached.light.holds_world_of(body);
                self.laps.lap(Stage::Sensing);
                let available = compute_body_light_into(
                    &self.actors,
                    &self.residency,
                    &self.sky,
                    shared,
                    tick,
                    body,
                    world_held,
                    &mut self.perception,
                    &mut cached.light,
                );
                self.laps.lap(Stage::Light);
                cached.tick = tick;
                cached.generation = target.generation;
                cached.world_revision = revision;
                cached.available = available;
                if available {
                    self.perception_lights = self.perception_lights.wrapping_add(1);
                    shared.stats.target_lit(world_held);
                }
            }
            if !cached.available {
                self.verdicts.record(viewer_handle, target, tick, Verdict::Unavailable, 0);
                continue;
            }
            let verdict = viewer.judge_lit(&cached.light, |v| self.residency.opaque(v));
            let lit_voxels = cached.light.lit_count(seen_from);
            self.verdicts.record(viewer_handle, target, tick, verdict, lit_voxels);
        }
    }

    /// The desk's spawn. Whoever a seat is held for needs an actor's slot when let in, so while one is held the desk
    /// is answered as while every free slot is held back. On new ground a seat is held for seconds, so there the desk
    /// gets a slot while more are free now, not held back, than seats are held.
    fn spawn_for_desk(
        &mut self,
        shared: &Shared,
        kind: u8,
        x: i32,
        z: i32,
        heading_deg: f32,
    ) -> Result<SpawnedMob, SpawnMobError> {
        let held = self.clients.iter().filter(|client| matches!(client.seat, Seat::Held { .. })).count();
        if held == 0 || self.square_table.is_some() && self.actors.free_now() > held {
            return self.spawn_mob(shared, kind, x, z, heading_deg);
        }
        shared.options.mob_habitus(kind)?;
        if !self.mobs.has_room() {
            return Err(SpawnMobError::NoRoom);
        }
        shared.stats.spawn_held();
        Err(SpawnMobError::Held)
    }

    fn take_operator_requests(&mut self, shared: &Shared) {
        let world = &shared.options.content.world;
        let weights = Weights { spawn: world.desk_spawn_weight };
        shared.desk.serve(world.desk_requests_per_tick, weights, |request| match request {
            Request::Ticks { after, through } => Reply::Ticks(self.completed.count(after, through)),
            Request::Edit { at, block, mode } => Reply::Edit(self.desk_edit(at, block, mode, shared)),
            Request::EditedState { pos } => Reply::EditedState(self.store.edited_state(pos)),
            Request::ColumnState { column } => Reply::ColumnState(self.column_state(column)),
            Request::SpawnMob { kind, x, z, heading_deg } => {
                Reply::SpawnMob(self.spawn_for_desk(shared, kind, x, z, heading_deg))
            }
            Request::DespawnMob { handle } => {
                let result = self.despawn_mob(handle);
                if result.is_ok() && self.herds.is_some() {
                    self.publish_herds(shared);
                }
                Reply::DespawnMob(result)
            }
            Request::Occupant { id, incarnation } => Reply::Occupant(self.occupant(id, incarnation)),
            Request::MobIdle { handle } => Reply::MobIdle(self.mobs.get(handle).map(|mob| mob.idle)),
            Request::Perception { mob, target } => Reply::Perception(self.perception(mob, target)),
            Request::DamageWithin { low, high } => Reply::DamageWithin(
                self.bashing.as_ref().map_or(0, |bashing| bashing.damage.taken_within(low, high, self.ran)),
            ),
        });
    }

    /// An edit taken from the desk, counted into the tick's `EditCounts`.
    fn desk_edit(
        &mut self,
        at: VoxelPos,
        block: MorkBlockId,
        mode: RampMode,
        shared: &Shared,
    ) -> Result<Option<EditEvent>, EditError> {
        let edit = self.set_voxel(at, block, mode, EditCause::Desk, shared);
        self.laps.note_edit(edit.is_ok(), matches!(edit, Ok(Some(_))));
        edit
    }

    /// Spawns every mob configured in `shared.mob_spawns`, in sorted-key order, at world creation.
    pub(crate) fn spawn_content_mobs(&mut self, shared: &Shared, start: &mut Start<'_>) {
        for spawn in shared.mob_spawns.as_slice() {
            let squares = squares::mob_squares([spawn.x.into(), spawn.z.into()]);
            let _ = self.with_squares_at_start(shared, start, squares, |sim| {
                let spawned = sim.spawn_mob(shared, spawn.kind, spawn.x, spawn.z, spawn.heading_deg);
                let newcomer = spawned.as_ref().ok().map(|mob| mob.handle);
                (spawned, newcomer)
            });
        }
    }

    /// Before the first tick: the spawn's squares are made, and asked for for good.
    pub(crate) fn make_spawn_squares(&mut self, shared: &Shared, start: &mut Start<'_>) {
        for square in squares::spawn_squares(&shared.options.content) {
            self.hold_square_at_start(shared, start, square);
            if let Some(table) = &mut self.square_table {
                table.pin(square);
            }
        }
        self.sync_squares();
    }

    /// Makes `square` in its slot where it is not there yet, on this thread; whether it did.
    fn hold_square_at_start(&mut self, shared: &Shared, start: &mut Start<'_>, square: [i32; 2]) -> bool {
        let (Some(table), Some(slots), Some(map), Some(maker)) =
            (&mut self.square_table, &shared.square_table, &shared.options.map, start.maker.as_deref_mut())
        else {
            return false;
        };
        let Some(slot) = table.hold_at_start(square) else { return false };
        let seed = shared.options.content.world.terrain_seed;
        slots.make_at_start(slot, square.map(i64::from), maker, map, seed);
        if let Some(there) = self.store.table_squares_mut() {
            there.add_there(square.map(i64::from), u16::try_from(slot).expect("the index numbers every slot"));
        }
        start.made += 1;
        true
    }

    /// Runs `run` with `squares` there, settles the table for the one that it says has come to stand, and lets go
    /// those made for it that nobody asks for. What this costs does not grow with those who stand already, so a
    /// start costs what its mobs and edits do. A mob's four always find slots: the mobs' room,
    /// `capacity.actors - capacity.players` with a player at least, stops the next mob, and the players' four each
    /// are free here.
    fn with_squares_at_start<R>(
        &mut self,
        shared: &Shared,
        start: &mut Start<'_>,
        squares: impl IntoIterator<Item = [i32; 2]>,
        run: impl FnOnce(&mut Self) -> (R, Option<ActorHandle>),
    ) -> R {
        let made: Vec<_> =
            squares.into_iter().filter(|&square| self.hold_square_at_start(shared, start, square)).collect();
        let (ran, newcomer) = run(self);
        if let Some(table) = &mut self.square_table {
            if let Some((handle, actor)) = newcomer.and_then(|handle| Some((handle, self.actors.get(handle)?))) {
                table.join_at_start(asker(shared.options.habitus_table.player_kind(), handle, actor));
            }
            for square in made {
                if table.let_go_at_start(square)
                    && let Some(there) = self.store.table_squares_mut()
                {
                    there.remove_there(square.map(i64::from));
                }
            }
        }
        ran
    }

    /// For a rig that puts things by hand where nobody asks: makes `square` there, in the table for good.
    #[cfg(test)]
    pub(crate) fn warm_square(&mut self, shared: &Shared, square: Square) {
        self.hold_square(shared, square);
        self.square_table.as_mut().expect("new ground").pin(square_numbers(square));
    }

    /// [`Self::warm_square`], but nobody asks for it: [`Self::drop_square`] or a settling of the table lets it go.
    #[cfg(any(test, feature = "test-hooks"))]
    pub(crate) fn hold_square(&mut self, shared: &Shared, square: Square) {
        let mut maker = SquareMaker::new();
        let mut start = Start { maker: Some(&mut maker), made: 0 };
        self.hold_square_at_start(shared, &mut start, square_numbers(square));
        self.sync_squares();
    }

    #[cfg(any(test, feature = "test-hooks"))]
    pub(crate) fn drop_square(&mut self, square: Square) {
        let gone = self.square_table.as_mut().expect("new ground").let_go_at_start(square_numbers(square));
        assert!(gone, "{square:?} is asked for, so it does not go");
        self.sync_squares();
    }

    /// Tells the store which squares are there, where that has changed.
    fn sync_squares(&mut self) {
        if let Some(table) = &mut self.square_table
            && table.take_changed()
            && let Some(there) = self.store.table_squares_mut()
        {
            there.set_there(table.there_squares());
        }
    }

    /// Stands and spawns a mob of `kind` at column `(x, z)` facing `heading_deg`, within
    /// the mobs' room (`capacity.actors - capacity.players`).
    pub(crate) fn spawn_mob(
        &mut self,
        shared: &Shared,
        kind: u8,
        x: i32,
        z: i32,
        heading_deg: f32,
    ) -> Result<SpawnedMob, SpawnMobError> {
        let mut tally = crate::SearchTally::default();
        let mut position = MorkPosition::default();
        let faceted = self.store.worldgen().is_faceted();
        let reach = self.facet_reaches.get(usize::from(kind)).copied().flatten();
        let handle = self.register_mob(shared, kind, None, |habitus, store, removals, placing| {
            let (state, work) = if faceted {
                let reach = reach.expect("validated mob kind has facet reach");
                if !mob_squares_there(x, z, &reach, store, shared.options.plants.is_some()) {
                    return Err(SpawnMobError::NoSquare);
                }
                spawn_mob_state_faceted(
                    placing.expect("a faceted world has a placing room"),
                    x,
                    z,
                    heading_deg,
                    &reach,
                    store,
                    &shared.options.blocks,
                    shared.options.plants.as_deref(),
                    Some(removals),
                )
            } else {
                spawn_mob_state(x, z, heading_deg, habitus, store, &shared.options.blocks)
            };
            tally = work;
            let state = state.ok_or(SpawnMobError::NoPlace(work))?;
            position = state.position;
            Ok(state)
        })?;
        Ok(SpawnedMob { handle, position, tally })
    }

    fn register_mob(
        &mut self,
        shared: &Shared,
        kind: u8,
        herd: Option<herds::HerdId>,
        place: impl FnOnce(
            &MorkHabitus,
            &ChunkStore,
            &PlantRemovalStore,
            Option<&mut PlacingRoom>,
        ) -> Result<ActorState, SpawnMobError>,
    ) -> Result<ActorHandle, SpawnMobError> {
        let options = &shared.options;
        let habitus = options.mob_habitus(kind)?;
        if !self.mobs.has_room() {
            return Err(SpawnMobError::NoRoom);
        }
        // Judged before the search for a place, which costs the more: a slot held back makes it vain.
        if let Err(no_slot) = self.actors.vacancy() {
            return Err(match no_slot {
                NoSlot::Full => SpawnMobError::NoRoom,
                NoSlot::Held => {
                    shared.stats.spawn_held();
                    SpawnMobError::Held
                }
            });
        }
        let state = place(habitus, &self.store, &self.plant_removals, self.placing.as_mut())?;
        let handle = self.actors.spawn(Actor::new(kind, state)).expect("the slot found before the place is still free");
        let wander = options.wander_table.of(kind).map(|wander| {
            let params = WanderParams::new(wander, habitus, options.content.tick_hz);
            let stream = WanderStream::for_mob(options.secret_seed, options.content.world.terrain_seed, handle);
            WanderState::new(params, state.position, stream)
        });
        let (sight, hunt) = (options.sight_table.spec(kind).copied(), options.hunt_table.of(kind));
        self.mobs.insert(handle, Mob::new(sight, hunt, options.content.tick_hz, wander, herd, self.ran));
        Ok(handle)
    }

    /// Removes the mob `handle` names, refusing free slots, players and slots another actor holds.
    /// If the mob was the last remaining member (folded or live) of its herd, removes that line too.
    pub(crate) fn despawn_mob(&mut self, handle: ActorHandle) -> Result<(), DespawnMobError> {
        self.despawn_mob_checked(handle, None)
    }

    /// Shared exit door for removing a live mob. When `owner_live_after` is `Some`, uses that
    /// pre-counted remaining live total for the mob's herd rather than rescanning `self.mobs`.
    fn despawn_mob_checked(
        &mut self,
        handle: ActorHandle,
        owner_live_after: Option<u32>,
    ) -> Result<(), DespawnMobError> {
        let Some((held, _)) = self.actors.occupant(handle.id) else { return Err(DespawnMobError::NotFound) };
        if !self.mobs.is_mob(handle.id) {
            return Err(DespawnMobError::NotAMob);
        }
        if held != handle {
            return Err(DespawnMobError::StaleHandle);
        }
        let owner = self.mobs.get(handle).and_then(|mob| mob.herd);
        self.mobs.remove(handle);
        if let Some(spacing) = self.spacing.as_mut() {
            spacing.forget(handle.id);
        }
        self.actors.despawn(handle);
        if let Some(herd_id) = owner
            && let Some(herds) = self.herds.as_mut()
            && herds.get(herd_id).is_some_and(|row| row.folded == 0)
        {
            let remaining = owner_live_after.unwrap_or_else(|| self.mobs.live_in_herd(herd_id));
            if remaining == 0 {
                herds.remove(herd_id);
            }
        }
        Ok(())
    }

    /// The handle of the actor in slot `id` that clients are told as `incarnation`.
    pub(crate) fn occupant(&self, id: u16, incarnation: u8) -> Option<ActorHandle> {
        self.actors.occupant(id).map(|(handle, _)| handle).filter(|handle| handle.incarnation() == incarnation)
    }

    /// Copies `mob`'s verdict at `target`'s last look, with that look's tick, and the last completed tick.
    pub(crate) fn perception(&self, mob: ActorHandle, target: ActorHandle) -> PerceptionReply {
        let tick = self.completed.last();
        if !self.mobs.is_mob(mob.id) || self.actors.get(mob).is_none() {
            return PerceptionReply { tick, state: PerceptionState::NoSuchMob };
        }
        if self.actors.get(target).is_none() {
            return PerceptionReply { tick, state: PerceptionState::NoSuchTarget };
        }
        let entry = self.verdicts.get(mob.id, target.id);
        let state = match self.looks.of(target) {
            Some(look) if entry.is_of(mob, target, look.tick) => {
                PerceptionState::Evaluated { look: look.tick, verdict: entry.verdict, lit_voxels: entry.lit_voxels }
            }
            _ => PerceptionState::NotEvaluated,
        };
        PerceptionReply { tick, state }
    }

    /// The sky levels perception uses at `tick`, from the day cycle in shared content.
    pub(crate) fn sky_levels(shared: &Shared, tick: u64) -> SkyLevels {
        shared
            .options
            .day
            .sky_at(shared.options.game_time_at_start_ms, shared.options.content.tick_hz, tick)
            .sim_levels()
    }

    /// Computes `body`'s per-voxel perceived light from the sim's assembled inputs at `tick`:
    /// held chunks and tops (overlaid with `sky` edits), carried point lights and beams of all
    /// actors, and `Day::sky_at`'s `SkyLevels`. Counts and returns `false` if any in-world box
    /// chunk or column top is not held.
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn compute_body_light(
        &self,
        shared: &Shared,
        tick: u64,
        body: Body,
        actor_box: &mut ActorBox,
        out: &mut BodyLight,
        point_lights: &mut [(VoxelPos, u8)],
        beams: &mut [Beam],
    ) -> bool {
        compute_body_light_parts(
            &self.actors,
            &self.residency,
            &self.sky,
            shared,
            tick,
            body,
            false,
            actor_box,
            point_lights,
            beams,
            out,
        )
    }

    /// `edit`, for the storage tests outside this module.
    #[cfg(test)]
    pub(crate) fn edit_for_test(
        &mut self,
        at: VoxelPos,
        block: MorkBlockId,
        shared: &Shared,
    ) -> Result<Option<EditEvent>, EditError> {
        self.edit(at, block, shared)
    }

    /// `set_voxel` as a player's digging and placing set one.
    fn edit(&mut self, at: VoxelPos, block: MorkBlockId, shared: &Shared) -> Result<Option<EditEvent>, EditError> {
        self.set_voxel(at, block, PLAYER_WORK, EditCause::Player, shared)
    }

    /// Unified state of `column`, combining sky heights and standing-plant removals.
    fn column_state(&self, column: ColumnPos) -> ChunkState {
        column_state_of(&self.sky, &self.plant_removals, column)
    }

    /// Whether replacing `current` with `next` at `at` clears solid ground or a natural sliver that
    /// may support a standing plant (`DESIGN-obstacles.md` §4).
    fn clears_plant_support(&self, at: VoxelPos, current: Voxel, next: Voxel, shared: &Shared) -> bool {
        if current == next {
            return false;
        }
        let table = &shared.options.blocks;
        if voxel_mark(next, table) != Some(facets::Mark::Nothing) {
            return false;
        }
        if table.solid(current.block()) {
            return true;
        }
        if voxel_mark(current, table).is_some() {
            return false;
        }
        let (lx, ly, lz) = local_xyz(at.index());
        if let Some(cg) = self.residency.chunk_ground(at.chunk()) {
            return cg.filled([lx, ly, lz]) || cg.sliver([lx, ly, lz]);
        }
        let sq = square_of(at.chunk());
        let check = |map: &Map, built: SquareView<'_>, seed: u64| {
            let cg = facets::ChunkGround::new(chunk_nodes(map, built, seed, at.chunk()));
            cg.filled([lx, ly, lz]) || cg.sliver([lx, ly, lz])
        };
        self.store.with_square(sq, check).unwrap_or(false)
    }

    /// Returns the standing plant whose support voxel is `at`, if any (at most one since plant
    /// cells partition each column into disjoint 8×8 quadrants).
    fn supported_plant_at(&self, at: VoxelPos) -> Option<(PlantId, Plant)> {
        let rules = self.plants.as_deref()?;
        let column = at.chunk().column();
        let ver = self.plant_removals.version(column);
        #[cfg(test)]
        if let Some(test_col) = self.residency.test_plants_column(column, self.plant_removals.mask(column)) {
            return test_col.iter(column).find(|(_, plant)| plant.support_voxel() == at);
        }
        let col = if let Some(cached) = self.residency.column_plants(column, ver) {
            cached
        } else {
            let sq = square_of(column.key());
            let mask = self.plant_removals.mask(column);
            self.store.with_square(sq, |map, built, seed| ColumnPlants::of(map, rules, built, seed, column, mask))?
        };
        col.iter(column).find(|(_, plant)| plant.support_voxel() == at)
    }

    /// Looks up a standing plant and its kind in the current resident ground.
    pub(super) fn standing_plant(&self, id: PlantId) -> Option<(Plant, PlantKind)> {
        let rules = self.plants.as_deref()?;
        let ground = FacetGround::new(&self.residency, &self.store, Some(rules), &self.plant_removals);
        let col = facets::Ground::plant_column(&ground, id.column)?;
        let (_, plant) = col.iter(id.column).find(|&(found, _)| found == id)?;
        Some((plant, *rules.kind(plant.kind)))
    }

    /// Marks `id` removed in `pool`, clears its damage entry, records the live `PlantEdit` for
    /// clients, wakes reduced-tier mobs whose box overlapped the plant, and rechecks grounding on
    /// every overlapping actor so an actor standing on a removed rock cannot jump on the next tick
    /// (`DESIGN-obstacles.md` §4).
    pub(super) fn remove_plant(
        &mut self,
        id: PlantId,
        plant: Plant,
        pool: Pool,
        shared: &Shared,
    ) -> Result<Option<PlantEdit>, PlantRemovalError> {
        if id.column.in_chunk_world() && !self.store.require_square(square_of(id.column.key())) {
            return Err(PlantRemovalError::NoSquare);
        }
        let Some(event) = self.plant_removals.remove(id, pool)? else {
            return Ok(None);
        };
        if let Some(damage) = self.plant_damage.as_mut() {
            damage.clear(id);
        }
        self.residency.refresh_column_plants(id.column, &self.store, self.plants.as_deref(), &self.plant_removals);
        let sky_state = self.sky.state(id.column);
        let version = sky_state.version.checked_add(event.version).ok_or(PlantRemovalError::VersionExhausted)?;
        let base_hash = if sky_state.version == 0 { SEEDED_HEIGHTS_HASH } else { sky_state.hash };
        let hash = fnv1a_step(base_hash, event.mask);
        let edit = PlantEdit { column: id.column, version, mask: event.mask, hash };
        if !TickEdits::keep(&mut self.edits.plants, edit) {
            shared.stats.outbox_dropped();
        }
        if let Some(rules) = self.plants.as_deref() {
            let kind = rules.kind(plant.kind);
            let centre = plant.centre_units();
            let radius = i64::from(kind.radius_units());
            let voxel_u = i64::from(facets::VOXEL);
            let base_y = plant.base_y_units(kind);
            let top_y = plant.top_y_units(kind);
            let to_vox = |u: i64| i32::try_from(u.div_euclid(voxel_u)).expect("plant voxel coordinate fits i32");
            let low = [to_vox(centre[0] - radius), to_vox(base_y), to_vox(centre[1] - radius)];
            let high = [to_vox(centre[0] + radius), to_vox(top_y), to_vox(centre[1] + radius)];
            self.reduced.note_plant(low, high);
            self.reduced.note(plant.support_voxel());
            let chunk_u = i64::try_from(EDGE).expect("EDGE fits i64") * voxel_u;
            let metre_u = f64::from(facets::METRE);
            #[allow(clippy::cast_possible_truncation, reason = "chunk-local metre offset fits i64")]
            let pos_u = |chunk: i32, off: f32| i64::from(chunk) * chunk_u + (f64::from(off) * metre_u).round() as i64;
            for slot_id in 0..self.actors.capacity() {
                let slot_id = u16::try_from(slot_id).expect("actor id fits");
                let Some((handle, &Actor { kind: actor_kind, state, .. })) = self.actors.occupant(slot_id) else {
                    continue;
                };
                if !state.grounded {
                    continue;
                }
                let habitus = shared
                    .options
                    .habitus_table
                    .of(actor_kind)
                    .expect("an actor is only spawned of a kind the content has");
                let pos = state.position;
                let ax = pos_u(pos.chunk[0], pos.offset[0]);
                let az = pos_u(pos.chunk[2], pos.offset[2]);
                #[allow(clippy::cast_possible_truncation, reason = "actor radius fits i64")]
                let reach_r = radius + (f64::from(habitus.radius) * metre_u).ceil() as i64 + voxel_u;
                let dx = (ax - centre[0]).abs();
                let dz = (az - centre[1]).abs();
                if dx > reach_r || dz > reach_r || dx * dx + dz * dz > reach_r * reach_r {
                    continue;
                }
                self.judge_support(handle, actor_kind, &state);
            }
        }
        Ok(Some(edit))
    }

    /// Sees to it that the actor `handle`, of `kind` and grounded in `state` beside a felled plant, takes no step
    /// from ground that is gone.
    fn judge_support(&mut self, handle: ActorHandle, kind: u8, state: &ActorState) {
        match self.mobs.get(handle).map(|mob| mob.tier) {
            // A mob of the reduced tier is left to its check, which the note of the felling makes due.
            Some(Tier::Standing { .. } | Tier::Falling(_)) => {}
            // Held chunks of the step box mean that the squares of the plants judging reads are there where the box
            // reaches farther than those plants do, as it does at the tick rate and terminal speed that ship, not at
            // every pair content may set; a mob's own step reads as far (`StepBox::plant_columns`). One whose box is
            // not held goes to the check too: the chunk may land before the tiers are next given out.
            Some(Tier::Full) if self.not_stepped(kind, &state.position).is_some() => {
                let ran = self.ran;
                let (mob, way) = self.mobs.with_way(handle).expect("mob exists");
                let state = &mut self.actors.get_mut(handle).expect("it was there").state;
                leave_full_tier(mob, way, state, ran);
            }
            // A player who cannot be judged is at its next step: the chunk it lacks may land before it is seen to
            // wait.
            None if !self.step_held(kind, &state.position, false) => {
                if let Some(client) = self.clients.iter_mut().find(|client| client.actor == Some(handle)) {
                    client.pilot.leave_unjudged();
                }
            }
            Some(Tier::Full) | None => self.fall_unless_borne(handle, kind, state),
        }
    }

    /// Clears `grounded` of the actor `handle`, of `kind` and in `state` on faceted ground, where nothing bears it.
    fn fall_unless_borne(&mut self, handle: ActorHandle, kind: u8, state: &ActorState) {
        let reach = self.facet_reaches[usize::from(kind)].expect("faceted actor has reach");
        let ground = FacetGround::new(&self.residency, &self.store, self.plants.as_deref(), &self.plant_removals);
        if !facets::bears(&mut self.facet_cells, &reach, state, &ground)
            && let Some(actor) = self.actors.get_mut(handle)
        {
            actor.state.grounded = false;
        }
    }

    /// Sets the voxel, and keeps what changed of the chunk and of the heights of its column for
    /// the tick to tell, also removing any faceted-ground plant whose support voxel this edit
    /// clears. The first edit of a chunk the sim holds copies it rather than generate it, so that
    /// only the desk's edits, which it caps, generate on the tick (D-6SOY4R5SXJMLFWWL): a player
    /// builds only in a held chunk.
    fn set_voxel(
        &mut self,
        at: VoxelPos,
        block: MorkBlockId,
        mode: RampMode,
        cause: EditCause,
        shared: &Shared,
    ) -> Result<Option<EditEvent>, EditError> {
        // A chunk lies whole in one square, and what an edit reads is of its chunk and column. The desk may name
        // a place where no square is; anyone else edits near a body, where one that is missing is a fault.
        let there = if cause == EditCause::Desk {
            !self.store.worldgen().is_faceted()
                || !at.chunk().in_world()
                || self.store.square_there(square_of(at.chunk()))
        } else {
            self.has_square_to_edit(at)
        };
        if !there {
            return Err(EditError::NoSquare);
        }
        let supported = if self.store.worldgen().is_faceted()
            && self.plants.is_some()
            && at.chunk().in_world()
            && let Some(next) = Voxel::new(block, mode)
            && self.store.allows(next).is_ok()
        {
            let current = self.residency.voxel(at).unwrap_or_else(|| self.store.voxel(at));
            if self.clears_plant_support(at, current, next, shared) {
                let found = self.supported_plant_at(at);
                if let Some((id, _)) = found {
                    if !self.plant_removals.can_remove(id.column, Pool::DigReserve) {
                        return Err(EditError::StoreFull);
                    }
                    let sky_v = self.sky.state(id.column).version;
                    let plant_v = self.plant_removals.version(id.column);
                    if sky_v
                        .checked_add(1)
                        .and_then(|v| v.checked_add(plant_v))
                        .and_then(|v| v.checked_add(1))
                        .is_none()
                    {
                        return Err(EditError::VersionExhausted);
                    }
                }
                found
            } else {
                None
            }
        } else {
            None
        };
        let event = self.set_voxel_raw(at, block, mode, cause, shared)?;
        if event.is_some()
            && let Some((id, plant)) = supported
        {
            let _ = self.remove_plant(id, plant, Pool::DigReserve, shared);
        }
        Ok(event)
    }

    /// Applies one voxel write and updates residency, sky heights, reduced-tier notes, and chunk/sky
    /// tick edits without checking plant support (callers handle plant removal atomically).
    fn set_voxel_raw(
        &mut self,
        at: VoxelPos,
        block: MorkBlockId,
        mode: RampMode,
        cause: EditCause,
        shared: &Shared,
    ) -> Result<Option<EditEvent>, EditError> {
        // Asked before the voxel changes: the sky's lookup reads the square, whether its chunk is held or not.
        if !self.has_square_to_edit(at) {
            return Err(EditError::NoSquare);
        }
        let worldgen = *self.store.worldgen();
        // What the voxel was is the block table's to compare, and only a voxel of the world has one.
        let before =
            at.chunk().in_world().then(|| self.residency.voxel(at).unwrap_or_else(|| self.store.voxel(at)).block());
        // The square a first edit of a chunk the sim does not hold makes its chunk of, held apart from the
        // store while that is written.
        let square = (worldgen.is_faceted()
            && at.chunk().in_world()
            && self.residency.chunk(at.chunk()).is_none()
            && self.store.edited_state(at.chunk()).is_none())
        .then(|| self.store.table_squares().and_then(|table| table.square(square_of(at.chunk()))));
        let square = square.flatten();
        let (residency, generator, seed) = (&self.residency, &mut self.generator, self.store.terrain_seed());
        let unedited = |blocks: &mut Blocks| {
            if !residency.copy(at.chunk(), blocks) {
                if worldgen.is_faceted() {
                    let square = square.as_ref().expect("an edit of new ground's unheld chunk has its square");
                    square
                        .read(|map, built, seed| {
                            let _ = mork_core::world::ground::generate_map_chunk(
                                &worldgen,
                                &shared.options.blocks,
                                map,
                                built,
                                seed,
                                at.chunk(),
                                blocks,
                            );
                        })
                        .expect("a square that is there is whole in its slot");
                } else {
                    generator.generate_chunk(&worldgen, seed, at.chunk(), blocks);
                }
                shared.stats.sim_generated();
            }
        };
        let edit = self.store.edit(at, block, mode, unedited);
        if let (Ok(Some(event)), Some(before)) = (edit, before) {
            shared.stats.edit_applied(cause);
            if let Some(bashing) = self.bashing.as_mut() {
                bashing.damage.clear(at);
            }
            self.reduced.note(at);
            self.residency.edited(event.pos, usize::from(event.index), event.voxel);
            if let Some(navigation) = self.navigation.as_mut() {
                navigation.edited(&self.residency, [at.x, at.y, at.z]);
            }
            if !TickEdits::keep(&mut self.edits.chunks, event) {
                shared.stats.outbox_dropped();
            }
            if let Some(mut change) = self.sky.edit(at, before, block, &self.store) {
                self.residency.tops_edited();
                let plant_ver = self.plant_removals.version(change.column);
                if plant_ver > 0 {
                    change.version = change.version.checked_add(plant_ver).expect("unified column version fits u32");
                    change.hash = fnv1a_step(change.hash, self.plant_removals.mask(change.column));
                }
                if !TickEdits::keep(&mut self.edits.columns, change) {
                    shared.stats.outbox_dropped();
                }
            }
        }
        edit
    }

    /// Whether the square that an edit of the voxel at `at` reads is there, where it reads one; counts a fault
    /// where it is not.
    fn has_square_to_edit(&self, at: VoxelPos) -> bool {
        !self.store.worldgen().is_faceted()
            || !at.chunk().in_world()
            || self.store.require_square(square_of(at.chunk()))
    }

    /// Applies every voxel write in `plan` atomically within one tick: pre-checks bounds, palette,
    /// residency, chunk store room, plant `DigReserve` room, and version room before mutating any
    /// voxel, then removes any standing plants whose support voxel the plan cleared. Returns the
    /// final [`EditEvent`] of the primary chunk (`plan.edits[0]`) — or the first changing edit's
    /// event if the primary chunk had no change — or `Ok(None)` if every write is a no-op.
    pub(super) fn apply_edit_plan(
        &mut self,
        plan: &EditPlan,
        cause: EditCause,
        shared: &Shared,
    ) -> Result<Option<Applied>, PlanError> {
        let mut touched = [(ChunkPos::new(0, 0, 0), 0u32); MAX_EDIT_VOXELS];
        let mut touched_len = 0usize;
        let mut new_chunks = 0usize;
        let mut plant_removals: [Option<(PlantId, Plant)>; MAX_EDIT_VOXELS] = [None; MAX_EDIT_VOXELS];
        let mut plant_removals_len = 0usize;
        let mut plant_cols = [(ColumnPos::new(0, 0), 0u32); MAX_EDIT_VOXELS];
        let mut plant_cols_len = 0usize;
        let mut new_dig_cols = 0usize;
        // Every square before anything is read of one or changed; the first that is missing is the plan's one fault.
        if !plan.iter().all(|edit| self.has_square_to_edit(edit.at)) {
            return Err(PlanError::Store(EditError::NoSquare));
        }
        let faceted_plants = self.store.worldgen().is_faceted() && self.plants.is_some();
        for edit in plan.iter() {
            let pos = edit.at.chunk();
            if !pos.in_world() {
                return Err(PlanError::Store(EditError::OutOfWorld));
            }
            self.store.allows(edit.voxel).map_err(PlanError::Store)?;
            let Some(current) = self.residency.voxel(edit.at) else {
                return Err(PlanError::NotHeld);
            };
            if current == edit.voxel {
                continue;
            }
            if let Some((_, bumps)) = touched[..touched_len].iter_mut().find(|(c, _)| *c == pos) {
                *bumps += 1;
            } else {
                if self.store.edited_state(pos).is_none() {
                    new_chunks += 1;
                }
                touched[touched_len] = (pos, 1);
                touched_len += 1;
            }
            if faceted_plants
                && self.clears_plant_support(edit.at, current, edit.voxel, shared)
                && let Some((id, plant)) = self.supported_plant_at(edit.at)
                && !plant_removals[..plant_removals_len].iter().any(|entry| entry.is_some_and(|(e, _)| e == id))
            {
                plant_removals[plant_removals_len] = Some((id, plant));
                plant_removals_len += 1;
                if let Some((_, bumps)) = plant_cols[..plant_cols_len].iter_mut().find(|(c, _)| *c == id.column) {
                    *bumps += 1;
                } else {
                    if self.plant_removals.entry(id.column).is_none() {
                        new_dig_cols += 1;
                    }
                    plant_cols[plant_cols_len] = (id.column, 1);
                    plant_cols_len += 1;
                }
            }
        }
        if self.store.edited_chunks() + new_chunks > self.store.capacity() {
            return Err(PlanError::Store(EditError::StoreFull));
        }
        if self.plant_removals.dig_used() + new_dig_cols > self.plant_removals.dig_cap() {
            return Err(PlanError::Store(EditError::StoreFull));
        }
        for &(pos, bumps) in &touched[..touched_len] {
            let base_version = self.store.edited_state(pos).map_or(0, |s| s.version);
            if base_version.checked_add(bumps).is_none() {
                return Err(PlanError::Store(EditError::VersionExhausted));
            }
            let col = pos.column();
            let plant_v = self.plant_removals.version(col);
            let extra_plants = plant_cols[..plant_cols_len].iter().find(|(c, _)| *c == col).map_or(0, |(_, b)| *b);
            let sky_v = self.sky.state(col).version;
            if sky_v
                .checked_add(bumps)
                .and_then(|v| v.checked_add(plant_v))
                .and_then(|v| v.checked_add(extra_plants))
                .is_none()
            {
                return Err(PlanError::Store(EditError::VersionExhausted));
            }
        }
        let primary_chunk = plan.edits[0].map(|e| e.at.chunk());
        let mut primary: Option<EditEvent> = None;
        let mut fallback: Option<EditEvent> = None;
        let mut others = ChunkVersions::NONE;
        for edit in plan.iter() {
            let event = self
                .set_voxel_raw(edit.at, edit.voxel.block(), edit.voxel.mode(), cause, shared)
                .map_err(PlanError::Store)?;
            if let Some(ev) = event {
                if Some(ev.pos) == primary_chunk {
                    primary = Some(ev);
                } else {
                    fallback.get_or_insert(ev);
                    let noted = primary_chunk.is_some_and(|chunk| others.note(chunk, ev.pos, ev.version));
                    assert!(noted, "a plan's chunks are its first voxel's and MAX_OTHER_CHUNKS beside it at most");
                }
            }
        }
        for &(id, plant) in plant_removals[..plant_removals_len].iter().flatten() {
            let _ = self.remove_plant(id, plant, Pool::DigReserve, shared);
        }
        Ok(primary.or(fallback).map(|event| Applied { version: event.version, others }))
    }

    /// Reads who knocks, at every gate, before the tick does anything they could bear on: a gate that does not
    /// knock here is not looked at again this tick. Of one player's joins only the newest stays among the knocks,
    /// the one at the keyboard, and the others are answered here (D-PGXHPDFUMPM7NPDX). A seat held for the player
    /// is theirs and not a join's, so the one that stays has waited as long as they have.
    fn take_knocks(&mut self, shared: &Shared, tick: u64) {
        let gates = shared.gates.len();
        let first = usize::try_from(tick % gates as u64).expect("a gate count fits");
        self.knocks.clear();
        for turn in 0..gates {
            let gate = (first + turn) % gates;
            let Some(player) = shared.gates[gate].take() else { continue };
            let arrival = shared.gates[gate].arrival();
            if let Some(at) = self.knocks.iter().position(|knock| knock.player == player) {
                let other = self.knocks[at];
                if other.arrival > arrival {
                    shared.gates[gate].replace();
                    continue;
                }
                shared.gates[other.gate].replace();
                self.knocks.remove(at);
            }
            self.knocks.push(Knock { gate, player, arrival });
        }
    }

    /// Frees every seat held for a player who does not knock on this tick.
    fn end_holds(&mut self, shared: &Shared) {
        for client in &mut self.clients {
            let Seat::Held { player, .. } = client.seat else { continue };
            if self.knocks.iter().any(|knock| knock.player == player) {
                continue;
            }
            self.characters.end_hold(self.characters.find(player).expect("a held character stays in the table"));
            client.seat = Seat::Vacant;
            shared.stats.seat_freed();
        }
    }

    /// Frees the seat of every client that is gone, on the tick that sees it gone, or holds it for the player, when
    /// they knock on this tick.
    fn depart(&mut self, shared: &Shared, tick: u64) {
        for (seat, lane) in shared.lanes.iter().enumerate() {
            if self.clients[seat].seat == Seat::Occupied && lane.has_left() {
                self.vacate_seat(seat, lane, shared, tick);
            }
        }
    }

    /// Keeps the character's place, takes its actor out, lets the character go as of this tick and empties the
    /// seat and its queues, which leaves the seat free or held. Nothing waits for a generation thread, whose timing
    /// must not decide what happens: an answer it still holds is marked dropped, so it is passed on unbuilt or
    /// unsent, and `reclaim` takes slot and buffer back without learning from it.
    fn vacate_seat(&mut self, seat: usize, lane: &Lane, shared: &Shared, tick: u64) {
        let client = &mut self.clients[seat];
        if let Some(actor) = client.actor.take() {
            if let (Some(character), Some(left)) = (client.character, self.actors.get(actor)) {
                self.characters.keep(character, &left.state);
            }
            self.actors.despawn(actor);
        }
        for slot in &lane.answers {
            match slot.phase() {
                Phase::Queued => slot.set_dropped(true),
                Phase::Deliver | Phase::Done => client.free_answer(slot),
                Phase::Free => {}
            }
        }
        while lane.outbox.pop().is_some() {}
        while lane.wants.pop().is_some() {}
        while lane.inputs.pop().is_some() {}
        lane.forget_leaving();
        let mut then = Seat::Vacant;
        if let Some(character) = client.character {
            self.characters.let_go(character, tick);
            let player = self.characters.get(character).player;
            if self.knocks.iter().any(|knock| knock.player == player) {
                self.characters.hold(character);
                then = Seat::Held { player, since: tick };
            }
        }
        client.vacate(then);
        if then == Seat::Vacant {
            shared.stats.seat_freed();
        }
    }

    /// The seat held for `player`, while one is.
    fn held_seat(&self, player: Fingerprint) -> Option<usize> {
        self.clients.iter().position(|client| matches!(client.seat, Seat::Held { player: held, .. } if held == player))
    }

    /// Where `player`'s join stands in the order of answering: the tick a seat has been held for them since, and
    /// after all those where none is.
    fn held_since(&self, player: Fingerprint) -> u64 {
        match self.held_seat(player).map(|seat| self.clients[seat].seat) {
            Some(Seat::Held { since, .. }) => since,
            _ => u64::MAX,
        }
    }

    /// Answers every join read at the gates this tick: those a seat is held for first, the longest held before the
    /// others, then the rest, each lot in the order the gates were asked.
    fn admit_joins(&mut self, shared: &Shared, tick: u64) {
        // By insertion, which keeps the gates' order among equals and allocates nothing.
        for next in 1..self.knocks.len() {
            let mut at = next;
            while at > 0 && self.held_since(self.knocks[at].player) < self.held_since(self.knocks[at - 1].player) {
                self.knocks.swap(at, at - 1);
                at -= 1;
            }
        }
        for knock in 0..self.knocks.len() {
            self.admit(self.knocks[knock], shared, tick);
        }
    }

    /// A join whose player's character the seat `playing` has. The one who joins last is the one at the keyboard: that
    /// session is ended and the join waits for it, unless the join came before the one that session began with, which
    /// it then had not knocked to meet.
    fn make_way(&self, playing: usize, arrival: u64, gate: &Gate, lane: &Lane) {
        if self.clients[playing].arrival > arrival {
            return gate.replace();
        }
        lane.supersede();
        gate.put_back();
    }

    /// Answers a join with a seat and an actor, which is the player's character where it was
    /// left, or a new one standing by the spawn column of the first vacant seat with room; or
    /// keeps it waiting in a held seat, on new ground, while the squares of the map round its
    /// character's place are not there or the actor's slot it needs is held back; or declines it
    /// when there is no seat, no place in the actor table, none the table of characters gives a
    /// new one, or no room for a new one to
    /// stand by any vacant seat's spawn column. A player whose character an earlier session still
    /// plays waits at the gate while that session is ended (`make_way`). A client admitted hears every tick after the
    /// one before this, so its first tick is this one.
    fn admit(&mut self, knock: Knock, shared: &Shared, tick: u64) {
        let Knock { gate, player, arrival } = knock;
        let gate: &Gate = &shared.gates[gate];
        let options = &shared.options;
        let character = self.characters.find(player);
        if let Some(playing) = character.and_then(|id| self.characters.seat(id)) {
            return self.make_way(playing, arrival, gate, &shared.lanes[playing]);
        }
        // A player a seat is held for has that one, and everybody else a vacant one.
        let held = self.held_seat(player);
        let mut vacant = self.clients.iter().enumerate().filter(|(_, client)| client.seat == Seat::Vacant);
        let Some(first) = held.or_else(|| vacant.next().map(|(seat, _)| seat)) else {
            return gate.decline(Full::Seats);
        };
        // On new ground who comes back waits in a held seat for whatever is missing, the squares of the map round
        // their place, which the seat asks for, or an actor's slot that is held back: both are then waited for side
        // by side, and neither the slot nor the character goes to anyone else meanwhile.
        if let (Some(id), Some(table)) = (character, &self.square_table) {
            let [x, _, z] = self.characters.get(id).state().position.voxel();
            if !table.has_a_player_s_squares([x.into(), z.into()]) || self.actors.vacancy() == Err(NoSlot::Held) {
                if held.is_none() {
                    self.characters.hold(id);
                    self.clients[first].seat = Seat::Held { player, since: tick };
                    shared.stats.seat_taken();
                }
                return gate.put_back();
            }
        }
        // A character stands where it was left, in whichever seat; a new one in the first vacant
        // seat whose spawn has room, so a seat a build walls in stays vacant and the join tries
        // the next (owner, walled-seat-0: next-seat), searching at most every seat once. One left
        // inside blocks is stood on its column.
        let faceted = self.store.worldgen().is_faceted();
        let player_reach = self.facet_reaches[usize::from(options.habitus_table.player_kind())];
        let placed = match character {
            Some(id) => {
                let left = self.characters.get(id).state();
                let placed = if faceted {
                    rejoin_state_faceted(
                        self.placing.as_mut().expect("a faceted world has a placing room"),
                        left,
                        &player_reach.expect("player has facet reach"),
                        &self.store,
                        &options.blocks,
                        options.plants.as_deref(),
                        Some(&self.plant_removals),
                    )
                } else {
                    rejoin_state(left, options.habitus_table.player(), &self.store, &options.blocks)
                };
                Some((first, placed))
            }
            None => iter::once(first).chain(vacant.map(|(seat, _)| seat)).find_map(|seat| {
                let players = &options.content.players;
                let placed = if faceted {
                    spawn_state_faceted(
                        self.placing.as_mut().expect("a faceted world has a placing room"),
                        players,
                        &player_reach.expect("player has facet reach"),
                        seat,
                        &self.store,
                        &options.blocks,
                        options.plants.as_deref(),
                        Some(&self.plant_removals),
                    )
                } else {
                    spawn_state(players, options.habitus_table.player(), seat, &self.store, &options.blocks)
                };
                placed.map(|state| (seat, state))
            }),
        };
        let Some((seat, state)) = placed else {
            return gate.decline(Full::Walled);
        };
        // The slot is looked for before the character is made and taken after it, so that a join
        // that fails on the character never spends a slot's hold on an actor nobody was told of.
        match self.actors.vacancy() {
            Ok(_) => {}
            // The join waits for the slot's hold to end, and a seat held for it stays held.
            Err(NoSlot::Held) => return gate.put_back(),
            Err(NoSlot::Full) => return gate.decline(Full::Actors),
        }
        let character = match character {
            Some(id) => id,
            None => match self.characters.create(player, &state) {
                Some(Placed::Added(id)) => id,
                Some(Placed::Replaced(id)) => {
                    shared.stats.character_replaced();
                    id
                }
                None => return gate.decline(Full::Characters),
            },
        };
        let actor = self
            .actors
            .spawn(Actor::new(options.habitus_table.player_kind(), state))
            .expect("the vacancy found above is still there");
        self.characters.take_up(character, seat, tick);
        let entered = self.actors.get_mut(actor).expect("the actor was just spawned");
        entered.wielded = self.characters.kit(character).wielded();
        let client = &mut self.clients[seat];
        client.seat = Seat::Occupied;
        client.actor = Some(actor);
        client.character = Some(character);
        client.arrival = arrival;
        client.pilot.seat(state.yaw, state.pitch, state.mode);
        // A held seat has stayed counted as taken.
        if held.is_none() {
            shared.stats.seat_taken();
        }
        gate.admit(seat, tick - 1, actor.id);
    }

    /// Takes what every client asked, in the tick's `order`, sharing the answers the tick may
    /// start (`world.answers_per_tick`) among the clients that want them. A client's part is the
    /// most answers it may start in a turn: first each seated client's part is an equal one of
    /// the budget; then, round after round, what is left is split into equal parts among the
    /// clients that used all of theirs and want more, until none is left or none wants more.
    fn take_all_asks(&mut self, shared: &Shared, tick: u64, order: impl Fn(usize) -> usize) {
        const _: () = assert!(MAX_PLAYERS <= u64::BITS, "a seat is a bit of the wanting set");
        let seats = self.clients.len();
        let budget = shared.options.content.world.answers_per_tick;
        let seated = self.clients.iter().filter(|client| client.seat == Seat::Occupied).count();
        // Content holds the budget to at least a seat's worth, so every seated client's part is one or more.
        let part = budget / u32::try_from(seated.max(1)).expect("a seat count fits");
        let (mut left, mut wanting) = (budget, 0_u64);
        for turn in 0..seats {
            let seat = order(turn);
            let starts = self.take_asks(seat, shared, tick, part);
            left -= starts.started;
            if starts.wanting {
                wanting |= 1 << seat;
            }
        }
        // A client stays in the rounds only having started all of its part, one or more, so each
        // round spends some of what is left or lets a client go: the rounds end.
        while left > 0 && wanting != 0 {
            let mut sharing = wanting.count_ones();
            for turn in 0..seats {
                let seat = order(turn);
                if left == 0 {
                    break;
                }
                if wanting & 1 << seat == 0 {
                    continue;
                }
                let part = left.div_ceil(sharing);
                sharing -= 1;
                let starts = self.apply_wants(seat, &shared.lanes[seat], shared, part);
                left -= starts.started;
                if !starts.wanting {
                    wanting &= !(1 << seat);
                }
            }
        }
        self.laps.answers_started = budget - left;
    }

    /// Takes in the squares of the map that are due, before anyone joins or asks on the tick.
    fn take_squares(&mut self, shared: &Shared, tick: u64) {
        if let (Some(table), Some(slots)) = (&mut self.square_table, &shared.square_table) {
            slots.take_in(table, tick, &shared.stats, &mut self.laps.squares);
        }
        self.sync_squares();
    }

    /// Settles who asks for which squares, by where everyone in the world stands and where the character of every
    /// held seat was left, and hands one out where the pace allows.
    fn ask_squares(&mut self, shared: &Shared, tick: u64) {
        if let (Some(table), Some(slots)) = (&mut self.square_table, &shared.square_table) {
            // A held seat asks for its player from where their character was left, by a number past the actors'.
            let first = shared.options.content.capacity.actors as usize;
            let characters = &self.characters;
            let held = self.clients.iter().enumerate().filter_map(|(seat, client)| {
                let Seat::Held { player, .. } = client.seat else { return None };
                let id = characters.find(player).expect("a held character stays in the table");
                let [x, _, z] = characters.get(id).state().position.voxel();
                Some(Asker { number: first + seat, player: true, at: [x.into(), z.into()] })
            });
            let askers = askers(&self.actors, shared).chain(held);
            slots.ask(table, tick, askers, &shared.stats, &mut self.laps.squares);
        }
        self.sync_squares();
    }

    /// Takes what the client asked since the last tick: the chunks it wants answered, starting at
    /// most its `part`, and the inputs its player is to apply.
    fn take_asks(&mut self, seat: usize, shared: &Shared, tick: u64, part: u32) -> Starts {
        let lane = &shared.lanes[seat];
        let none = Starts { started: 0, wanting: false };
        match self.clients[seat].seat {
            Seat::Vacant | Seat::Held { .. } => none,
            Seat::Occupied => {
                self.reclaim(seat, lane);
                self.clients[seat].far_refused = 0;
                let started = self.apply_wants(seat, lane, shared, part);
                self.take_inputs(seat, lane, shared, tick);
                started
            }
        }
    }

    /// Holds the chunks around the players, loading a bounded few of the missing ones.
    fn keep_residency(&mut self, tick: u64, shared: &Shared) {
        // Before anything is taken in or started: what lies in a square that the table has let go is given up.
        if self.square_table.as_mut().is_some_and(squares::Table::take_dropped) {
            self.residency.let_go(&self.store);
        }
        for (seat, client) in self.clients.iter().enumerate() {
            let centre = client.actor.and_then(|id| self.actors.get(id)).map(|actor| {
                let [x, y, z] = actor.state.position.chunk;
                ChunkPos::new(x, y, z)
            });
            self.residency.centre(seat, centre);
        }
        let overruns = self.residency.keep_with_plants(
            tick,
            &self.store,
            &shared.loads,
            &shared.jobs,
            self.plants.as_deref(),
            Some(&self.plant_removals),
        );
        shared.stats.load_overruns(overruns);
        self.laps.chunks_sent = self.residency.chunks_sent();
        shared.stats.residency_settled(self.residency.is_settled());
        let followed = |of: fn(&Client) -> usize| self.clients.iter().map(of).sum::<usize>() as u64;
        shared.stats.followed(followed(|client| client.len), followed(|client| client.column_len));
    }

    /// Puts the seat's player where and as `state` says, through the pilot's one relocation: what was in flight
    /// for the old placement is dropped and the client is told the new one with the next frame. At the last
    /// placement the seat is left as it was and the caller ends the session. Nothing places a player yet: the
    /// first producer is a respawn or a teleport, and until it exists only a test does.
    #[cfg_attr(not(test), allow(dead_code))]
    fn place(&mut self, seat: usize, state: ActorState) -> Result<(), Exhausted> {
        let client = &mut self.clients[seat];
        let Some(actor) = client.actor.and_then(|id| self.actors.get_mut(id)) else {
            return Ok(());
        };
        let state = state.unattached();
        client.pilot.relocate(state.yaw, state.pitch, state.mode)?;
        actor.state = state;
        Ok(())
    }

    /// Whether what an actor of `kind` at `position` reads to be stepped as a player is held. On the new ground that
    /// is what its step may read, the chunks its client waits for before it guesses the step
    /// (`facets::Reach::step_chunks`). A tick at which it `builds` waits for the chunks around it, which take in all
    /// a build reaches, and so does every step on the old ground.
    fn step_held(&self, kind: u8, position: &MorkPosition, builds: bool) -> bool {
        if builds || !self.store.worldgen().is_faceted() {
            let [x, y, z] = position.chunk;
            return self.residency.holds_around(ChunkPos::new(x, y, z));
        }
        let reach = self.facet_reaches[usize::from(kind)].expect("player kind has facet reach");
        reach.step_chunks(position).is_some_and(|(low, high)| self.residency.holds(low, high))
    }

    /// Applies the inputs due at this tick to the client's player, which takes the hand they choose,
    /// builds what they say, takes the movement mode they ask for if the server admits it, and
    /// steps, where what that reads is held ([`Self::step_held`]): an actor does not move through
    /// what the sim cannot see, nor build on it.
    fn step_player(&mut self, seat: usize, shared: &Shared, tick: u64) {
        let Some(id) = self.clients[seat].actor else { return };
        let Some(&Actor { kind, state, .. }) = self.actors.get(id) else { return };
        let habitus =
            shared.options.habitus_table.of(kind).expect("an actor is only spawned of a kind the content has");
        let builds = self.clients[seat].pilot.build_due(tick);
        let held = self.step_held(kind, &state.position, builds);
        #[cfg(feature = "test-hooks")]
        self.residency.record_step(tick, seat, &state.position, !held, &self.store);
        // The inputs wait while the actor does, so that none is told applied at a tick it did not move.
        if !held {
            let dropped = self.clients[seat].pilot.stall(tick);
            shared.stats.builds_stalled(dropped.builds);
            shared.stats.actions_stalled(dropped.actions);
            if let Some(actor) = self.actors.get_mut(id) {
                actor.state.grab_pending = false;
            }
            shared.stats.step_stalled();
            return;
        }
        // Before anything goes by `grounded`, which may be from before the wait. All that is read for it is at
        // hand: the chunks of the body's look, which are among those `step_held` asked for, and the plants of
        // columns round it, derived as every step's are from the squares, not from chunks.
        if self.clients[seat].pilot.take_unjudged() && state.grounded && self.store.worldgen().is_faceted() {
            self.fall_unless_borne(id, kind, &state);
        }
        let state = self.actors.get(id).map_or(state, |actor| actor.state);
        let due = self.clients[seat].pilot.apply_due(tick, shared.options.content.players.stale_after_ticks);
        let wielded = due.hand.map(|slot| {
            let character =
                self.clients[seat].character.expect("a seat holds its actor and its character together (admit)");
            self.characters.wield(character, slot);
            self.characters.kit(character).wielded()
        });
        // Judged from where the actors frame tells the actor stands as the tick the input applies
        // at begins, which is where its client aimed from when the input came in time and the
        // frame of the tick it heard last reached it; a late input, or a lost frame, aims from
        // elsewhere.
        let built = due.build.and_then(|(seq, build)| {
            let told = ActorState { position: told_position(&state.position), ..state };
            let outcome = self.build(seat, habitus, &told, seq, build, shared, tick);
            self.clients[seat].pilot.record_outcome(tick, outcome);
            matches!(outcome, BuildOutcome::Landed { .. } | BuildOutcome::Struck { .. } | BuildOutcome::Felled { .. })
                .then_some(build)
        });
        // Refresh state after `self.build`: removing a plant the player stands on clears
        // `grounded` immediately so they cannot jump on the same tick (`DESIGN-obstacles.md` §4).
        let state = self.actors.get(id).map_or(state, |actor| actor.state);
        if let Some(mode) = due.mode {
            match admission(shared.options.content.devtools.grant, habitus, mode) {
                MorkModeAdmission::Admitted => self.clients[seat].pilot.ask(mode),
                MorkModeAdmission::NotGranted | MorkModeAdmission::KindCannot | MorkModeAdmission::ByMovement => {
                    shared.stats.mode_denied();
                }
            }
        }
        let asked = self.clients[seat].pilot.asked();
        let stepped = if self.store.worldgen().is_faceted() {
            let reach = self.facet_reaches[usize::from(kind)].expect("player kind has facet reach");
            let ground = FacetGround::new(&self.residency, &self.store, self.plants.as_deref(), &self.plant_removals);
            let mode = facets::stepping_mode(&mut self.facet_cells, habitus, &state, asked, &ground);
            facets::step_actor(&mut self.facet_cells, &reach, &ActorState { mode, ..state }, due.intent, &ground).state
        } else {
            let mode = stepping_mode(habitus, &state, asked, &self.residency);
            step(habitus, self.step_seconds, &ActorState { mode, ..state }, due.intent, &self.residency)
        };
        if let Some(actor) = self.actors.get_mut(id) {
            actor.state = stepped;
            if let Some(wielded) = wielded {
                actor.wielded = wielded;
            }
            if let Some(build) = built {
                actor.last_deed = Some(Done { deed: Deed::Build(build.kind()), tick });
            }
        }
        if let Some(noise) = shared.options.hearing_table.noise()
            && let Some(radius_m) = loudest(&noise, &state, &stepped, built.is_some())
        {
            self.noises.make(seat, Noise { source: id, place: stepped.position, radius_m });
            shared.stats.noise_made();
        }
    }

    /// Resolves a player's unarmed strike against standing plant `id`, applying damage or felling
    /// into [`Pool::FellingPool`].
    #[allow(clippy::too_many_arguments, reason = "disjoint strike inputs and shared server context")]
    fn build_strike_plant(
        &mut self,
        seat: usize,
        habitus: &MorkHabitus,
        actor: &ActorState,
        seq: u32,
        build: Build,
        id: PlantId,
        look: mork_core::build::Look,
        shared: &Shared,
        tick: u64,
    ) -> BuildOutcome {
        let options = &shared.options;
        // The stance first: one who lies is told that, whatever else would be said of the strike.
        if stance_refuses(actor, build) {
            shared.stats.build_denied(Denied::Stance);
            return BuildOutcome::Denied { seq, reason: Denied::Stance };
        }
        let Some(strike) = options.player_strike else {
            shared.stats.build_denied(Denied::Empty);
            return BuildOutcome::Denied { seq, reason: Denied::Empty };
        };
        if !self.store.worldgen().is_faceted() || self.plants.is_none() || self.plant_damage.is_none() {
            shared.stats.build_denied(Denied::Empty);
            return BuildOutcome::Denied { seq, reason: Denied::Empty };
        }
        let cooldown = duration_ticks(strike.interval_s, options.content.tick_hz);
        let ran = self.ran;
        if self.clients[seat].last_plant_strike.is_some_and(|last| ran.saturating_sub(last) < cooldown) {
            shared.stats.build_denied(Denied::Taken);
            return BuildOutcome::Denied { seq, reason: Denied::Taken };
        }
        let ground = FacetGround::new(&self.residency, &self.store, self.plants.as_deref(), &self.plant_removals);
        let plant =
            match judge_strike_plant(habitus, &options.blocks, id, look, actor, &ground, |at| self.residency.voxel(at))
            {
                Ok(plant) => plant,
                Err(denied) => {
                    shared.stats.build_denied(denied);
                    return BuildOutcome::Denied { seq, reason: denied };
                }
            };
        let toughness = self.plants.as_deref().expect("checked").kind(plant.kind).toughness;
        if strike.strength <= toughness.threshold {
            shared.stats.build_denied(Denied::Empty);
            return BuildOutcome::Denied { seq, reason: Denied::Empty };
        }
        let taken_before = self.plant_damage.as_ref().map_or(0, |damage| damage.taken(id, ran));
        if taken_before.saturating_add(strike.strength) >= toughness.durability {
            return match self.remove_plant(id, plant, Pool::FellingPool, shared) {
                Ok(Some(edit)) => {
                    self.clients[seat].last_plant_strike = Some(ran);
                    shared.stats.build_applied(build);
                    BuildOutcome::Felled { seq, column_version: edit.version }
                }
                Ok(None) | Err(PlantRemovalError::OutOfWorld | PlantRemovalError::InvalidCell) => {
                    shared.stats.build_denied(Denied::Empty);
                    BuildOutcome::Denied { seq, reason: Denied::Empty }
                }
                Err(
                    PlantRemovalError::StoreFull | PlantRemovalError::VersionExhausted | PlantRemovalError::NoSquare,
                ) => {
                    shared.stats.build_unstored();
                    BuildOutcome::Unstored { seq }
                }
            };
        }
        let damage = self.plant_damage.as_mut().expect("checked");
        let blow =
            damage::PlantBlow { strength: strike.strength, from: from_plant(plant, &actor.position), look: plant.look };
        let hit = damage.hit_from(id, blow, Some(toughness), ran);
        debug_assert_eq!(hit, damage::Hit::Damaged);
        let stage = damage.stage(id, ran).expect("damaged plant carries a stage in 1..=3");
        self.clients[seat].last_plant_strike = Some(ran);
        shared.stats.build_applied(build);
        let side = damage.side(id, ran).expect("damaged plant carries a side");
        BuildOutcome::Struck { seq, stage, side, tick: struck_tick(tick) }
    }

    /// Makes of the world what `actor`, of `habitus`, builds, where the rules every actor builds by
    /// allow it and the store has room, and returns its outcome; what changes nothing is counted,
    /// by its reason.
    #[allow(clippy::too_many_arguments, reason = "who builds, what, and the tick, beside the shared server context")]
    fn build(
        &mut self,
        seat: usize,
        habitus: &MorkHabitus,
        actor: &ActorState,
        seq: u32,
        build: Build,
        shared: &Shared,
        tick: u64,
    ) -> BuildOutcome {
        let options = &shared.options;
        if let Build::StrikePlant { plant: id, look } = build {
            return self.build_strike_plant(seat, habitus, actor, seq, build, id, look, shared, tick);
        }
        let standing = self.actors.iter().map(|(_, other)| {
            let habitus =
                options.habitus_table.of(other.kind).expect("an actor is only spawned of a kind the content has");
            (habitus, &other.state)
        });
        let residency = &self.residency;
        if self.store.worldgen().is_faceted() {
            let read = |at| residency.voxel(at);
            let ground = FacetGround::new(residency, &self.store, self.plants.as_deref(), &self.plant_removals);
            let planned = plan_faceted(habitus, &options.blocks, build, actor, &ground, read, standing);
            return match planned {
                Err(denied) => {
                    shared.stats.build_denied(denied);
                    BuildOutcome::Denied { seq, reason: denied }
                }
                Ok(plan) => match self.apply_edit_plan(&plan, EditCause::Player, shared) {
                    Err(PlanError::NotHeld) => {
                        shared.stats.build_denied(Denied::NotHeld);
                        BuildOutcome::Denied { seq, reason: Denied::NotHeld }
                    }
                    Err(PlanError::Store(EditError::StoreFull | EditError::VersionExhausted | EditError::NoSquare)) => {
                        shared.stats.build_unstored();
                        BuildOutcome::Unstored { seq }
                    }
                    Ok(Some(Applied { version, others })) => {
                        shared.stats.build_applied(build);
                        BuildOutcome::Landed { seq, version, others }
                    }
                    other => unreachable!("an allowed faceted build made {other:?}"),
                },
            };
        }
        let read = |at| residency.voxel(at).map(Voxel::block);
        let judged = judge(habitus, &options.blocks, build, actor, read, standing);
        match judged.map(|block| self.edit(build.at(), block, shared)) {
            Err(denied) => {
                shared.stats.build_denied(denied);
                BuildOutcome::Denied { seq, reason: denied }
            }
            Ok(Err(EditError::StoreFull | EditError::VersionExhausted | EditError::NoSquare)) => {
                shared.stats.build_unstored();
                BuildOutcome::Unstored { seq }
            }
            // The rules allowed a change of a voxel the sim holds to a block the world has.
            Ok(Ok(Some(event))) => {
                shared.stats.build_applied(build);
                BuildOutcome::Landed { seq, version: event.version, others: ChunkVersions::NONE }
            }
            Ok(unexpected) => unreachable!("an allowed build made {unexpected:?}"),
        }
    }

    /// Takes back the answer slots the network task has delivered, noting what they learned of
    /// the chunks.
    fn reclaim(&mut self, seat: usize, lane: &Lane) {
        for slot in lane.answers.iter().filter(|slot| slot.phase() == Phase::Done) {
            // An answer the client let go of may never have been built, and says nothing.
            if !slot.is_dropped() {
                let answer = slot.answer();
                match answer.kind {
                    AnswerKind::Generate { .. } => {
                        self.clients[seat].learn_base_hash(answer.pos, answer.state.hash);
                    }
                    // Refused by a generation thread, the square given up since the want was taken. The sim's own
                    // refusals follow nothing. A newer want of the chunk would have dropped this answer, so it ends
                    // nothing that one follows. On old ground none drops it, and no thread refuses.
                    AnswerKind::Refused(_) if self.square_table.is_some() => self.clients[seat].unfollow(answer.pos),
                    AnswerKind::Refused(_) | AnswerKind::Edited | AnswerKind::Column | AnswerKind::ColumnRefused(_) => {
                    }
                }
            }
            self.clients[seat].free_answer(slot);
        }
        for (slot, answering) in lane.answers.iter().zip(&mut self.clients[seat].answering) {
            if slot.phase() == Phase::Free {
                *answering = None;
            }
        }
    }

    /// Drops, where they are, the answers on their way to the client that `is_of` what it let go or asked anew,
    /// so the stream's pace is spent on what is still wanted.
    fn drop_answers(&self, seat: usize, lane: &Lane, is_of: impl Fn(Want) -> bool) {
        for (slot, answering) in lane.answers.iter().zip(&self.clients[seat].answering) {
            if answering.is_some_and(&is_of) {
                slot.set_dropped(true);
            }
        }
    }

    /// A slot to put the answer to `want` in, noted as answering it, with a chunk buffer lent to
    /// it if the answer `carries_blocks`; the delivered ones are taken back if none is free.
    /// `None` when all are in flight.
    ///
    /// On new ground the answer to a want of a chunk replaces those to earlier wants of it, which are dropped:
    /// this one may refuse it, or be refused by its thread, and the wire takes the oldest answer that is ready, so
    /// an earlier one built late would follow the refusal and leave the client a chunk nobody follows.
    fn claim_answer(&mut self, seat: usize, lane: &Lane, want: Want, carries_blocks: bool) -> Option<usize> {
        let mut at = lane.free_answer();
        if at.is_none() || (carries_blocks && self.clients[seat].free_chunk_buffers.is_empty()) {
            self.reclaim(seat, lane);
            at = at.or_else(|| lane.free_answer());
        }
        let at = at?;
        let chunk = if carries_blocks { Some(self.clients[seat].free_chunk_buffers.pop()?) } else { None };
        if let Want::Chunk { pos, .. } = want
            && self.square_table.is_some()
        {
            self.drop_answers(seat, lane, |of| matches!(of, Want::Chunk { pos: old, .. } if old == pos));
        }
        self.clients[seat].answering[at] = Some(want);
        let slot = &lane.answers[at];
        slot.set_dropped(false);
        slot.answer().chunk = chunk;
        Some(at)
    }

    /// Applies what the client asked since the last tick, in the order it asked, starting at most
    /// its `part` of answers. What it lets go needs no answer, and is followed no longer from here,
    /// whatever is left of its part. A want with no answer slot to put its answer in, or none of
    /// its part left, is deferred, and the ring behind it fills: the network task then
    /// stops reading the client's control stream.
    fn apply_wants(&mut self, seat: usize, lane: &Lane, shared: &Shared, part: u32) -> Starts {
        let (mut popped, mut told) = (false, false);
        let mut starts = Starts { started: 0, wanting: false };
        loop {
            let want = match self.clients[seat].deferred.take() {
                Some(want) => want,
                None => match lane.wants.pop() {
                    Some(want) => {
                        popped = true;
                        want
                    }
                    None => break,
                },
            };
            match want {
                Want::NoChunk(gone) => {
                    self.clients[seat].unfollow(gone);
                    self.drop_answers(seat, lane, |of| matches!(of, Want::Chunk { pos, .. } if pos == gone));
                }
                Want::NoColumn(gone) => {
                    self.clients[seat].unfollow_column(gone);
                    self.drop_answers(seat, lane, |of| of == Want::Column(gone));
                }
                Want::Chunk { pos, full } => {
                    let verdict = match self.judge(seat, pos) {
                        Judged::Answer(slot) => Ok(slot),
                        Judged::Refused(reason) => Err(reason),
                        Judged::Far => {
                            if self.refuse_far(seat, lane, pos) {
                                told = true;
                                continue;
                            }
                            self.clients[seat].deferred = Some(want);
                            break;
                        }
                        Judged::Wait => {
                            self.clients[seat].deferred = Some(want);
                            break;
                        }
                    };
                    if starts.started == part {
                        self.clients[seat].deferred = Some(want);
                        starts.wanting = true;
                        break;
                    }
                    let carries_blocks = full || self.store.edited_state(pos).is_some();
                    let Some(answer) = self.claim_answer(seat, lane, want, carries_blocks) else {
                        self.clients[seat].deferred = Some(want);
                        break;
                    };
                    match verdict {
                        Ok(slot) => {
                            told |= self.dispatch(seat, lane, answer, pos, AnswerKind::Generate { full, slot }, shared);
                        }
                        Err(reason) => {
                            self.refuse(lane, answer, pos, reason);
                            told = true;
                        }
                    }
                    starts.started += 1;
                }
                Want::Column(_) if starts.started == part => {
                    self.clients[seat].deferred = Some(want);
                    starts.wanting = true;
                    break;
                }
                Want::Column(column) => {
                    let Some(answer) = self.claim_answer(seat, lane, want, false) else {
                        self.clients[seat].deferred = Some(want);
                        break;
                    };
                    self.dispatch_column(seat, lane, answer, column);
                    told = true;
                    starts.started += 1;
                }
            }
        }
        if popped {
            lane.want_room.notify_one();
        }
        // Once for all of them: the network task delivers till nothing is ready, and each waking costs the sim.
        if told {
            lane.wake.notify_one();
        }
        starts
    }

    /// Says what the want of the chunk at `pos` gets. A column's heights are not judged.
    fn judge(&self, seat: usize, pos: ChunkPos) -> Judged {
        let Some(table) = &self.square_table else { return Judged::Answer(None) };
        let client = &self.clients[seat];
        // Refused here and now: an answer slot claimed for it may take back answers that free a subscription, and
        // the want would then be followed with no square judged.
        if let Some(reason) = client.refusal_to_follow(pos) {
            return Judged::Refused(reason);
        }
        let square = square_of(pos);
        let asked = client.actor.and_then(|id| self.actors.get(id)).is_some_and(|actor| {
            let [x, _, z] = actor.state.position.voxel();
            table.a_player_asks([x.into(), z.into()], square)
        });
        if !asked {
            Judged::Far
        } else if self.store.edited_state(pos).is_some() {
            Judged::Answer(None)
        } else {
            table.there_slot(square).map_or(Judged::Wait, |slot| Judged::Answer(Some(slot)))
        }
    }

    /// Refuses the want of `pos` as far from the client's player, at once and following nothing; whether it did,
    /// which it does not once the client's refusals of the tick are spent, or while no answer slot is free.
    fn refuse_far(&mut self, seat: usize, lane: &Lane, pos: ChunkPos) -> bool {
        if self.clients[seat].far_refused == REFUSALS_PER_TICK {
            return false;
        }
        let Some(at) = self.claim_answer(seat, lane, Want::Chunk { pos, full: false }, false) else { return false };
        self.clients[seat].far_refused += 1;
        self.clients[seat].unfollow(pos);
        self.refuse(lane, at, pos, Refusal::FarFromPlayer);
        true
    }

    /// Answers in the slot with the refusal of `pos`, for the network task to deliver once it is woken.
    fn refuse(&mut self, lane: &Lane, at: usize, pos: ChunkPos, reason: Refusal) {
        let slot = &lane.answers[at];
        self.dispatched += 1;
        slot.set_order(self.dispatched);
        let mut answer = slot.answer();
        answer.pos = pos;
        answer.kind = AnswerKind::Refused(reason);
        drop(answer);
        slot.pass_to(Phase::Deliver);
    }

    /// Follows the chunk and starts its answer in the slot: built by a generation thread as `generate` says
    /// unless the chunk is edited, or ready at once when the want is refused. Returns whether it is ready, for the
    /// network task to be woken.
    fn dispatch(
        &mut self,
        seat: usize,
        lane: &Lane,
        at: usize,
        pos: ChunkPos,
        generate: AnswerKind,
        shared: &Shared,
    ) -> bool {
        if let Err(reason) = self.clients[seat].follow(pos) {
            self.refuse(lane, at, pos, reason);
            return true;
        }
        let slot = &lane.answers[at];
        self.dispatched += 1;
        slot.set_order(self.dispatched);
        let mut answer = slot.answer();
        answer.pos = pos;
        // An edited chunk was lent a buffer to copy it into.
        let edited = answer.chunk.and_then(|chunk| self.store.copy_edited(pos, &mut lane.chunk(chunk).blocks));
        if let Some(state) = edited {
            answer.kind = AnswerKind::Edited;
            answer.state = state;
        } else {
            answer.kind = generate;
        }
        drop(answer);
        slot.pass_to(Phase::Queued);
        let (lane_at, answer_at) = (u32::try_from(seat), u32::try_from(at));
        shared.jobs.push(Job::Answer {
            lane: lane_at.expect("a seat number fits"),
            answer: answer_at.expect("an answer slot number fits"),
        });
        false
    }

    /// Follows the column and answers in the slot at once with its heights as the sim holds them,
    /// or with the refusal: the sim has them in hand, so no thread need build the answer. The network task is still
    /// to be woken for it.
    fn dispatch_column(&mut self, seat: usize, lane: &Lane, at: usize, column: ColumnPos) {
        let slot = &lane.answers[at];
        self.dispatched += 1;
        slot.set_order(self.dispatched);
        {
            let mut answer = slot.answer();
            answer.pos = column.key();
            answer.heights.clear();
            if let Err(reason) = self.clients[seat].follow_column(column) {
                answer.kind = AnswerKind::ColumnRefused(reason);
            } else {
                answer.kind = AnswerKind::Column;
                answer.state = self.column_state(column);
                encode_column_payload(self.sky.heights(column), self.plant_removals.mask(column), &mut answer.heights);
            }
        }
        slot.pass_to(Phase::Deliver);
    }

    /// Hands the client's player the inputs it sent, to apply when their tick comes. One that
    /// finds no room, or is stamped too far ahead, is refused and the client is told which.
    fn take_inputs(&mut self, seat: usize, lane: &Lane, shared: &Shared, tick: u64) {
        let lead = shared.options.content.players.input_lead_ticks;
        let mut popped = false;
        while let Some(input) = lane.inputs.pop() {
            popped = true;
            let builds = input.build.is_some();
            match self.clients[seat].pilot.receive(input, tick, lead) {
                Received::Refused => shared.stats.input_refused(builds),
                Received::Late => shared.stats.input_late(),
                Received::Waiting | Received::Repeat | Received::Superseded => {}
            }
        }
        if popped {
            lane.input_room.notify_one();
        }
    }

    /// Puts this tick's number in each client's outbox and wakes its task, as the tick begins (`sending.tick_first`):
    /// the tick's work stands between it and what `tell` sends after, so that the transport may send the two in
    /// packets of their own, which the link loses separately. Told together they may share a packet, and the client's
    /// clock, which either advances, waits on a tick whose one packet was lost (D-GYSU6IRHWRKW2AAF).
    fn announce_tick(&mut self, shared: &Shared, tick: u64) {
        let told = Datagram::of(&Message::Tick { tick });
        for (client, lane) in self.clients.iter().zip(&shared.lanes) {
            if client.seat == Seat::Occupied && send(lane, shared, &told) {
                lane.wake.notify_one();
            }
        }
    }

    /// Puts the tick's number, unless `announce_tick` did, any active build outcomes, the actors in the client's
    /// interest, the cracks of its turn, and its digests and column digests in its outbox.
    fn tell(&mut self, seat: usize, shared: &Shared, tick: u64, tick_datagram: Option<&Datagram>) {
        let client = &mut self.clients[seat];
        if client.seat != Seat::Occupied {
            return;
        }
        let lane = &shared.lanes[seat];
        let mut queued = send_edits(&self.edits, client, lane, shared);
        queued |= tick_datagram.is_some_and(|datagram| send(lane, shared, datagram));
        let mut outcomes = [BuildOutcome::Unstored { seq: 1 }; BUILD_OUTCOME_RING];
        let count = client.pilot.outcomes_for(tick, &mut outcomes);
        if count > 0 {
            let datagram = Datagram::of_builds(&outcomes[..count]);
            if send(lane, shared, &datagram) {
                shared.stats.builds_datagram_sent(datagram.as_slice().len() as u64);
                queued = true;
            }
        }
        let mut cracked = SentCracks::default();
        if let Some(own) = client.actor {
            let world = &shared.options.content.world;
            let (mobs, hunted) = (&self.mobs, own);
            let reach = told_reach(world);
            self.interest.rank(&self.actors, own, reach, |handle| {
                if !mobs.is_mob(handle.id) {
                    Stance::Player
                } else if mobs.get(handle).and_then(Mob::target).is_some_and(|target| target.handle == hunted) {
                    Stance::Hunter
                } else {
                    Stance::Other
                }
            });
            let plan = client.sender.plan(tick, &self.actors, &self.interest, own, &mut self.outbox);
            let acknowledged = client.pilot.acknowledgement();
            let own_state = self.actors.get(own).map(|actor| actor.state).unwrap_or_default();
            let last = u8::try_from(plan.layout.used - 1).expect("a tick has at most 16 parts");
            let header = ActorsHeader {
                tick,
                applied_seq: acknowledged.applied_seq,
                applied_tick: acknowledged.applied_tick,
                refused_seq: acknowledged.refused_seq,
                stalled_seq: acknowledged.stalled_seq,
                placement: client.pilot.placement(),
                held: client.pilot.held(shared.options.content.players.stale_after_ticks),
                grab_pending: own_state.grab_pending,
                ladder: own_state.ladder,
                exact: ExactBody::of(&own_state),
                last_part: last,
                flags: ToldFlags { untold: plan.untold > 0, overloaded: plan.overloaded },
            };
            for index in 0..plan.layout.used {
                let (actors, departures) = self.outbox.part(&plan.layout, index);
                let datagram = if index == 0 {
                    Datagram::of_actors(&header, actors, departures)
                } else {
                    let part = Part { index: u8::try_from(index).expect("a tick has at most 16 parts"), last };
                    Datagram::of_actors_part(tick, part, actors, departures)
                };
                queued |= send(lane, shared, &datagram);
            }
            let damaged = cracks::Damaged {
                blocks: self.bashing.as_ref().map(|bashing| &bashing.damage),
                plants: self.plant_damage.as_ref(),
            };
            let turn = ((seat as u64, self.ran), tick, own_state.position);
            cracked = send_cracks(turn, damaged, &self.store, client, lane, shared);
            queued |= cracked.queued;
            self.laps.note_told();
            if let Some(recording) = self.laps.recording() {
                let bytes = u32::try_from(plan.layout.bytes).expect("a tick's bytes");
                let left = client.sender.left(tick, &self.actors, &self.interest, &plan.layout, &self.outbox);
                let told = ToldTick { tick, own: own.id, bytes, left, cracks: cracked.cracks };
                shared.stats.keep_told(recording, told);
            }
            shared.stats.actors_told(ActorsTold {
                in_interest: plan.in_interest,
                told: plan.told,
                parts: plan.layout.used,
                untold: plan.untold,
                exhausted: plan.exhausted,
                shed: plan.shed,
                repeated: plan.repeated,
            });
        }
        // Cracks take the room of digests, so that a tick sends no more payload for telling them; the
        // envelope of their datagram comes on top.
        let per_tick = shared.options.content.world.digests_per_tick as usize;
        let per_tick = per_tick.saturating_sub(digests_given_way(cracked.bytes));
        let count = client.next_digests(per_tick, &self.store, &mut self.digests);
        if count > 0 {
            queued |= send(lane, shared, &Datagram::of_digests(&self.digests[..count]));
        }
        let per_tick = shared.options.content.world.column_digests_per_tick as usize;
        let count = client.next_column_digests(per_tick, &self.sky, &self.plant_removals, &mut self.column_digests);
        if count > 0 {
            queued |= send(lane, shared, &Datagram::of_column_digests(&self.column_digests[..count]));
        }
        if queued {
            lane.wake.notify_one();
        }
    }
}

/// Computes `body`'s per-voxel perceived light into `out` using `scratch`; `world_held` says `out`
/// holds the world's light of `body` and the held chunks and tops are as they were when it was made.
#[allow(clippy::too_many_arguments)]
fn compute_body_light_into(
    actors: &ActorTable,
    residency: &Residency,
    sky_store: &SkyStore,
    shared: &Shared,
    tick: u64,
    body: Body,
    world_held: bool,
    scratch: &mut PerceptionScratch,
    out: &mut BodyLight,
) -> bool {
    compute_body_light_parts(
        actors,
        residency,
        sky_store,
        shared,
        tick,
        body,
        world_held,
        &mut scratch.actor_box,
        &mut scratch.point_lights,
        &mut scratch.beams,
        out,
    )
}

/// Computes `body`'s per-voxel perceived light into `out` from the sim's held chunks, tops, sky
/// edits and actors' carried lights.
#[allow(clippy::too_many_arguments)]
fn compute_body_light_parts(
    actors: &ActorTable,
    residency: &Residency,
    sky_store: &SkyStore,
    shared: &Shared,
    tick: u64,
    body: Body,
    world_held: bool,
    actor_box: &mut ActorBox,
    point_lights: &mut [(VoxelPos, u8)],
    beams: &mut [Beam],
    out: &mut BodyLight,
) -> bool {
    let mut points = 0usize;
    let mut cones = 0usize;
    for (_, actor) in actors.iter() {
        let Some(light) = shared.options.item_lights.of(actor.wielded) else { continue };
        let habitus =
            shared.options.habitus_table.of(actor.kind).expect("an actor is only spawned of a kind the content has");
        let eye_height = eye_height(habitus, &actor.state, shared.options.content.tick_hz);
        let Some(eyes) = actor.state.position.moved([0.0, eye_height, 0.0]) else { continue };
        match light {
            LightContent { shape: LightShape::Point, level, .. } => {
                let [ex, ey, ez] = eyes.voxel();
                point_lights[points] = (VoxelPos::new(ex, ey, ez), level);
                points += 1;
            }
            LightContent { shape: LightShape::Cone(cone), level, .. } => {
                beams[cones] = Beam::new(cone, level, &eyes, actor.state.yaw, actor.state.pitch);
                cones += 1;
            }
        }
    }
    let sky = Sim::sky_levels(shared, tick);
    let tops = |col, tops: &mut _| residency.column_tops(col, sky_store, tops);
    let chunk = |pos| residency.chunk(pos).map(|blocks| move |i: usize| blocks[i].block());
    let opaque = |v| residency.opaque(v);
    let (points, beams) = (&point_lights[..points], &beams[..cones]);
    let available = if world_held {
        out.relight(actor_box, &shared.options.blocks, sky, points, beams, tops, chunk, opaque)
    } else {
        out.compute(actor_box, body, &shared.options.blocks, sky, points, beams, tops, chunk, opaque)
    };
    if !available {
        shared.stats.perception_unavailable();
    }
    available
}

/// What a mob of a navigating kind steers by this tick: towards the next cell of its route, `None` where it has
/// none, which a mob steers straight at its target by (and the case is counted), or where it stands in its route's
/// goal.
fn routed(
    navigation: &mut Option<Routes>,
    residency: &Residency,
    kind: u8,
    id: u16,
    state: &ActorState,
) -> Option<MoveInput> {
    let routes = navigation.as_mut().filter(|routes| routes.navigates(kind))?;
    match routes.heading(usize::from(id), kind, &state.position, residency) {
        Heading::Toward(anchor) => Some(steer_towards(&state.position, &anchor, 0.0, state.yaw)),
        Heading::Arrived | Heading::Lost => None,
    }
}

/// A distance of content, in metres.
fn metres(distance: u32) -> f32 {
    f32::from(u16::try_from(distance).expect("content bounds a distance to the world's height"))
}

/// The places of the pool of chunks the sim holds for its players: the sim's reach around each of
/// them.
fn resident_places(content: &ServerConfig) -> usize {
    content.world.resident_per_player() as usize * content.capacity.players as usize
}

/// The places of the pool of column tops the sim holds for its players.
fn resident_column_places(content: &ServerConfig) -> usize {
    content.world.resident_columns_per_player() as usize * content.capacity.players as usize
}

/// Why an atomic multi-voxel [`EditPlan`] was refused before any voxel changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlanError {
    NotHeld,
    Store(EditError),
}

/// The most changes of each kind a tick makes: the desk's edits, a build of each player, and the blocks hits break.
/// On faceted ground each player build and bash break may clear up to [`MAX_EDIT_VOXELS`] voxels.
fn tick_edits(content: &ServerConfig, hunt: &HuntTable, faceted: bool) -> usize {
    let mult = if faceted { MAX_EDIT_VOXELS } else { 1 };
    content.world.desk_requests_per_tick as usize
        + (content.capacity.players as usize + Bashing::breaks(content, hunt)) * mult
}

/// One standing plant removal recorded during a tick, carrying its unified column version and hash.
#[derive(Clone, Copy)]
pub(super) struct PlantEdit {
    pub(super) column: ColumnPos,
    pub(super) version: u32,
    pub(super) mask: u8,
    pub(super) hash: u64,
}

/// The changes of one tick, the chunks', the columns' of heights, and standing-plant removals,
/// in room taken once.
struct TickEdits {
    chunks: Vec<EditEvent>,
    columns: Vec<ColumnEdit>,
    plants: Vec<PlantEdit>,
}

impl TickEdits {
    fn new(most: usize, faceted: bool) -> Self {
        Self {
            chunks: Vec::with_capacity(most),
            columns: Vec::with_capacity(most),
            plants: Vec::with_capacity(if faceted { most } else { 0 }),
        }
    }

    const fn bytes(most: usize, faceted: bool) -> usize {
        most * (size_of::<EditEvent>() + size_of::<ColumnEdit>() + if faceted { size_of::<PlantEdit>() } else { 0 })
    }

    /// False where `list` has no room, which only edits made outside a tick's requests can find.
    fn keep<T>(list: &mut Vec<T>, change: T) -> bool {
        let room = list.len() < list.capacity();
        if room {
            list.push(change);
        }
        room
    }

    /// Brings the changes of each chunk column together, and of each chunk in it, in the order of
    /// their versions.
    fn group(&mut self) {
        self.chunks.sort_unstable_by_key(|edit| (edit.pos.x, edit.pos.z, edit.pos.y, edit.version));
        self.columns.sort_unstable_by_key(|change| (change.column.x, change.column.z, change.version));
        self.plants.sort_unstable_by_key(|edit| (edit.column.x, edit.column.z, edit.version));
    }

    fn clear(&mut self) {
        self.chunks.clear();
        self.columns.clear();
        self.plants.clear();
    }
}

/// Tells the client the changes of the chunks and the columns it follows, in as few `Edits` as hold
/// them; `edits` is grouped. What one chunk column changed goes in one datagram where it fits, so
/// that a tick takes no more datagrams than it made edits. Whether any was queued.
fn send_edits(edits: &TickEdits, client: &Client, lane: &Lane, shared: &Shared) -> bool {
    let mut encoder = EditsEncoder::new();
    let mut queued = false;
    let mut flush = |encoder: &mut EditsEncoder| queued |= send(lane, shared, &Datagram::of_edits(encoder));
    let (mut chunks, mut columns, mut plants) = (&edits.chunks[..], &edits.columns[..], &edits.plants[..]);
    loop {
        let next_chunk = chunks.first().map(|edit| edit.pos.column());
        let next_column = columns.first().map(|change| change.column);
        let next_plant = plants.first().map(|edit| edit.column);
        let Some(column) =
            next_chunk.into_iter().chain(next_column).chain(next_plant).min_by_key(|column| (column.x, column.z))
        else {
            break;
        };
        let (voxels, rest) = chunks.split_at(chunks.iter().take_while(|edit| edit.pos.column() == column).count());
        chunks = rest;
        let (tops, rest) = columns.split_at(columns.iter().take_while(|change| change.column == column).count());
        columns = rest;
        let (plant_edits, rest) = plants.split_at(plants.iter().take_while(|edit| edit.column == column).count());
        plants = rest;
        let voxels = voxels
            .chunk_by(|one, next| one.pos == next.pos)
            .filter(|run| client.index.get(run[0].pos).is_some())
            .flat_map(|run| run.chunks(MAX_SECTION_EDITS));
        let followed = client.column_index.get(column.key()).is_some();
        let mut col_tops = if followed { tops } else { &[] };
        let mut col_plants = if followed { plant_edits } else { &[] };
        let top_bytes = col_tops.chunks(MAX_SECTION_EDITS).map(|run| column_section_bytes(run.len())).sum::<usize>();
        let plant_bytes = if col_plants.is_empty() {
            0
        } else {
            col_plants.len() * PLANT_SECTION_BYTES + encoder.plant_header_overhead()
        };
        let bytes = voxels.clone().map(|run| chunk_section_bytes(run.len())).sum::<usize>() + top_bytes + plant_bytes;
        if !encoder.is_empty() && !encoder.holds(column, bytes) {
            flush(&mut encoder);
        }
        for run in voxels {
            if !encoder.chunk_run(run) {
                flush(&mut encoder);
                assert!(encoder.chunk_run(run), "an empty datagram holds a section");
            }
        }
        // Emit sky-height runs and plant-removal runs in strict ascending unified version order.
        // Because one `Edits` datagram decodes every `ColumnSection` before every `PlantSection`,
        // flush before emitting a `ColumnSection` if a `PlantSection` for `column` is already staged.
        let mut col_has_plant = false;
        while !col_tops.is_empty() || !col_plants.is_empty() {
            let take_top = match (col_tops.first(), col_plants.first()) {
                (Some(t), Some(p)) => t.version < p.version,
                (Some(_), None) => true,
                (None, Some(_)) => false,
                (None, None) => unreachable!(),
            };
            if take_top {
                let mut len = 1usize;
                while len < col_tops.len()
                    && len < MAX_SECTION_EDITS
                    && col_tops[len].version == col_tops[len - 1].version + 1
                {
                    len += 1;
                }
                let (run, rest) = col_tops.split_at(len);
                col_tops = rest;
                if col_has_plant {
                    flush(&mut encoder);
                    col_has_plant = false;
                }
                if !encoder.column_run(run) {
                    flush(&mut encoder);
                    col_has_plant = false;
                    assert!(encoder.column_run(run), "an empty datagram holds a section");
                }
            } else {
                let mut len = 1usize;
                while len < col_plants.len()
                    && len < CELLS_PER_COLUMN
                    && col_plants[len].version == col_plants[len - 1].version + 1
                {
                    len += 1;
                }
                let (run, rest) = col_plants.split_at(len);
                col_plants = rest;
                let last = run[run.len() - 1];
                let section = PlantSection {
                    column,
                    count: u8::try_from(run.len()).expect("plant run fits u8"),
                    last: last.version,
                    check: fold_check(last.hash),
                    mask: last.mask,
                };
                if !encoder.plant(section) {
                    flush(&mut encoder);
                    assert!(encoder.plant(section), "an empty datagram holds a section");
                }
                col_has_plant = true;
            }
        }
    }
    if !encoder.is_empty() {
        flush(&mut encoder);
    }
    queued
}

/// The horizontal way from `plant` to an actor at `position`, in `Q`ths of a voxel.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    reason = "Q and a chunk's edge are small, and so is what lies within one"
)]
fn from_plant(plant: Plant, position: &MorkPosition) -> [i64; 2] {
    [0, 2].map(|axis| {
        let within = f64::from(position.offset[axis] / VOXEL_METRES) * Q as f64;
        i64::from(position.chunk[axis]) * EDGE as i64 * Q + within as i64 - plant.at[axis / 2]
    })
}

/// How far off an actor is told to a client, of whichever stance to its player.
fn told_reach(world: &ServerWorldConfig) -> Reach {
    Reach {
        horizontal: metres(world.interest.horizontal_m),
        vertical: metres(world.interest.vertical_m),
        near_player: metres(world.told.near_player_m),
        close_hunter: metres(world.told.close_hunter_m),
    }
}

/// What `send_cracks` sent a client.
#[derive(Default)]
struct SentCracks {
    /// Whether a datagram was queued.
    queued: bool,
    /// The bytes of it, whether or not the outbox held it.
    bytes: usize,
    cracks: Cracks,
}

/// Puts the cracks of its turn in the outbox of `client`, whose player stands at `position`, if it has any:
/// `turn` is its seat and the sim's ticks run, then the tick's number.
fn send_cracks(
    (turn, tick, position): ((u64, u64), u64, MorkPosition),
    damaged: cracks::Damaged,
    store: &ChunkStore,
    client: &mut Client,
    lane: &Lane,
    shared: &Shared,
) -> SentCracks {
    if damaged.blocks.is_none() && damaged.plants.is_none() {
        return SentCracks::default();
    }
    let [x, y, z] = position.voxel();
    let at = VoxelPos::new(x, y, z);
    let telling = client.cracks.tell(
        turn,
        at,
        damaged,
        &cracks::Follows {
            chunk: |chunk| client.index.get(chunk).is_some(),
            column: |column: ColumnPos| client.column_index.get(column.key()).is_some(),
        },
        |chunk| store.edited_state(chunk).map_or(0, |state| state.version),
    );
    let words = telling.words();
    let (mut queued, mut bytes) = (false, 0);
    if !words.is_empty() {
        let datagram = Datagram::of_cracks(tick, at.chunk(), words);
        bytes = datagram.as_slice().len();
        queued = send(lane, shared, &datagram);
    }
    let cracks = Cracks {
        told: u8::try_from(words.len()).expect("a turn's cracks"),
        chunks: u8::try_from(telling.chunks()).expect("a turn's chunks"),
        chose: telling.chose,
    };
    SentCracks { queued, bytes, cracks }
}

/// Puts a datagram in the client's outbox. A full outbox drops it, counted: what a lost datagram
/// leaves out, the digests make good.
fn send(lane: &Lane, shared: &Shared, datagram: &Datagram) -> bool {
    let sent = lane.outbox.push(*datagram);
    if sent {
        shared.stats.datagram_queued(datagram.as_slice(), &lane.datagram_bytes);
    } else {
        shared.stats.outbox_dropped();
    }
    sent
}

mod damage;

mod cracks;
use cracks::CrackSet;

mod bashing;
use bashing::Bashing;

pub(crate) mod cost;

pub(crate) mod herds;

pub(crate) mod reduced;
use reduced::Reduced;

mod states;

#[cfg(feature = "test-hooks")]
pub mod siege_bench;
use states::Stepped;

#[cfg(test)]
mod arms_length;

#[cfg(test)]
mod doorway;

#[cfg(test)]
mod far_wants;

#[cfg(test)]
mod hearing;

#[cfg(test)]
mod hunt_floor;

#[cfg(test)]
mod ladder;

#[cfg(test)]
mod leaving;

#[cfg(test)]
mod looks;

#[cfg(test)]
mod map_squares;

#[cfg(test)]
mod worker_speeds;

#[cfg(test)]
mod near_walkers;

#[cfg(test)]
mod pack;

#[cfg(test)]
mod passive;

#[cfg(test)]
mod plants_removal_tests;
#[cfg(test)]
mod plants_tests;
#[cfg(test)]
mod player_wait_tests;

#[cfg(test)]
mod torn_build_tests;

#[cfg(test)]
mod pursuit;

#[cfg(test)]
mod replan;

#[cfg(test)]
mod porch_tests;

#[cfg(test)]
mod shaped_tests;

#[cfg(test)]
mod walk_slope_tests;

#[cfg(test)]
mod spaced;

#[cfg(test)]
mod unrouted;

#[cfg(test)]
mod restart;

#[cfg(test)]
mod staircase;

#[cfg(test)]
mod waking;

#[cfg(test)]
mod tests {
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    use mork_core::actors::position::MorkPosition;
    use mork_core::build::{BuildKind, Denied, Look, aim_from, eyes};
    use mork_core::content::{BashContent, Toughness};
    use mork_core::movement::{Action, MorkMovementMode, MoveInput, reach_columns};
    use mork_core::net::MorkLinkStats;
    use mork_core::net::server::Input;
    use mork_core::protocol::{DamageWord, INCARNATIONS};
    use mork_core::world::block::AIR;
    use mork_core::world::block::Facing;
    use mork_core::world::coords::{MAX_Y, SHIFT};
    use mork_core::world::store::SavedChunk;
    use mork_core::world::worldgen::plot_building;

    use super::*;
    use crate::actors::search_columns;
    use crate::block::{Block, test_block as block, test_options, test_shared, test_worldgen};
    use crate::gate::Outcome;
    use crate::residency::Building;
    use crate::stats::ServerStats;

    /// Tick ceiling for single-threaded residency settling in tests so a scheduling regression
    /// fails by name rather than looping forever.
    const MAX_SETTLE_TICKS: u64 = 128;

    fn is_solid(id: MorkBlockId) -> bool {
        test_shared().table().solid(id)
    }

    const PERIOD: Duration = Duration::from_millis(10);

    /// How many ticks the walks below run.
    const WALK_TICKS: u64 = 160;

    /// What a walk has at the end of a tick: its actors, and each voxel of the walls across the hunters' ways
    /// with the damage it holds.
    #[derive(Debug, PartialEq)]
    struct Walked {
        actors: [ActorState; 5],
        walls: Vec<(MorkBlockId, u32)>,
        /// The `Cracks` the player's client, which follows the walls' chunks, was sent.
        cracks: Vec<Vec<u8>>,
    }

    /// The voxels of a wall across each of the two hunters' ways, three voxels on: the first walks along x,
    /// the second along z.
    fn walls_ahead(sim: &Sim, hunters: [ActorHandle; 2]) -> Vec<VoxelPos> {
        hunters
            .iter()
            .enumerate()
            .flat_map(|(hunter, &handle)| {
                let [x, y, z] = sim.actors.get(handle).expect("a mob").state.position.voxel();
                (0..6).flat_map(move |up| {
                    (-3..=3).map(move |across| {
                        let [ahead_x, ahead_z] = if hunter == 0 { [3, across] } else { [across, 3] };
                        VoxelPos::new(x + ahead_x, y + up, z + ahead_z)
                    })
                })
            })
            .collect()
    }

    /// The `Cracks` in the first client's outbox, which is emptied.
    fn cracks_sent(shared: &Shared) -> Vec<Vec<u8>> {
        std::iter::from_fn(|| shared.lanes[0].outbox.pop())
            .map(|datagram| datagram.as_slice().to_vec())
            .filter(|bytes| mork_core::protocol::cracks_in(bytes).is_some())
            .collect()
    }

    impl std::ops::Index<usize> for Walked {
        type Output = ActorState;

        fn index(&self, actor: usize) -> &ActorState {
            &self.actors[actor]
        }
    }

    /// What the one player's actor and two hunters spawned ahead of it were at the end of each tick
    /// of a walk, the stats of it, and how many loads fell due within the walk, with the chunks built
    /// as `building` says: the inputs are the same in every walk. The input made at a tick is stamped
    /// `stamp(tick, lead)`, `lead` being the content's.
    fn walked(building: Building, stamp: fn(u64, u64) -> u64) -> (Vec<Walked>, ServerStats, u64) {
        let mut options = test_options(|content| {
            content.world.chunk_loads_per_tick = 1;
            // Slow enough to stall the player for longer than its queue of inputs is deep.
            content.world.load_ticks = 8;
        });
        customize_hunter(&mut options, |hunter| {
            hunter.wander = Some(mork_core::content::WanderContent {
                pace_m_per_s: 1.5,
                pause_min_s: 0.5,
                pause_max_s: 1.0,
                radius_m: 4.0,
            });
            hunter.bash = Some(BashContent { strength: 40, interval_s: 0.2, windup_s: 0.1 });
        });
        let load_ticks = u64::from(options.content.world.load_ticks);
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let (players, seed) = (&options.content.players, options.content.world.terrain_seed);
        let state = spawn_state(players, options.habitus_table.player(), 0, &sim.store, &options.blocks);
        let actor = sim.actors.spawn(Actor::new(options.habitus_table.player_kind(), state.expect("room to stand")));
        let actor = actor.expect("room");
        (sim.clients[0].seat, sim.clients[0].actor) = (Seat::Occupied, Some(actor));
        // Ahead of the player and to its sides, in voxels: spawned before any ground is held, so that
        // each waits for it, and then walks after a target it remembers a chunk's edge off.
        let hunter = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
        let hunters = [([12, 20], [8.0, 0.0]), ([-14, 6], [0.0, 8.0])].map(|([x, z], [dx, dz])| {
            let spawned = sim.spawn_mob(&shared, hunter, players.spawn_x + x, players.spawn_z + z, 180.0);
            let spawned = spawned.expect("room to stand");
            let last_seen = spawned.position.moved([dx, 0.0, dz]).expect("in the world");
            let target = Target { handle: actor, last_seen, ticks_unseen: 0 };
            sim.mobs.get_mut(spawned.handle).expect("a mob").hunt.as_mut().expect("it hunts").target = Some(target);
            spawned.handle
        });
        // Far past every player's ground: one on a long leg, which an edit comes across, and one that falls.
        let [wanderer, faller] = [0, 40].map(|z| {
            let spawned = sim.spawn_mob(&shared, hunter, players.spawn_x + 600, players.spawn_z + z, 0.0);
            spawned.expect("room to stand")
        });
        let goal = wanderer.position.moved([6.0, 0.0, 0.0]).expect("in the world");
        let wander = sim.mobs.get_mut(wanderer.handle).expect("a mob").wander.as_mut().expect("it wanders");
        wander.phase =
            crate::mobs::WanderPhase::Walking { goal, ticks_left: 1000, best_dist_m: f32::MAX, stalled_ticks: 0 };
        let height = &mut sim.actors.get_mut(faller.handle).expect("a mob").state;
        (height.position, height.grounded) = (height.position.moved([0.0, 20.0, 0.0]).expect("in the world"), false);
        let [x, y, z] = wanderer.position.voxel();
        let walls = walls_ahead(&sim, hunters);
        for at in &walls {
            sim.clients[0].follow(at.chunk()).expect("follow chunk");
        }
        let mut states = Vec::new();
        let mut due_loads = 0;
        shared.loads.with_builder(building, test_worldgen(), seed, &shared.options.blocks, |on_load| {
            for tick in 1..=WALK_TICKS {
                let stamp = stamp(tick, u64::from(options.content.players.input_lead_ticks));
                let input =
                    MoveInput { forward: 127, strafe: if tick % 40 < 20 { 0 } else { 60 }, ..MoveInput::default() };
                assert!(shared.lanes[0].inputs.push(Input {
                    seq: u32::try_from(tick).expect("few"),
                    placement: 0,
                    tick: stamp,
                    input,
                    hand: None,
                    build: None,
                    mode: None,
                }));
                if tick == 1 {
                    for &at in &walls {
                        let _ = sim.edit(at, block("brick"), &shared);
                    }
                }
                if tick == 30 {
                    for (up, across) in (0..4).flat_map(|up| (-2..=2).map(move |across| (up, across))) {
                        let at = VoxelPos::new(x + 5, y + up, z + across);
                        let _ = sim.edit(at, block("stone"), &shared);
                    }
                }
                sim.run_tick(&shared, tick);
                let cracks = cracks_sent(&shared);
                let walkers = [actor, hunters[0], hunters[1], wanderer.handle, faller.handle];
                let damage = &sim.bashing.as_ref().expect("the hunters bash").damage;
                states.push(Walked {
                    actors: walkers.map(|of| sim.actors.get(of).expect("stays").state),
                    walls: walls.iter().map(|&at| (sim.store.voxel(at).block(), damage.taken(at, sim.ran))).collect(),
                    cracks,
                });
                while let Some(job) = shared.jobs.take() {
                    let Job::Load { slot } = job else {
                        unreachable!("the walk wants no chunk of a client");
                    };
                    if tick + load_ticks <= WALK_TICKS {
                        due_loads += 1;
                    }
                    on_load(slot as usize);
                }
            }
        });
        (states, shared.stats.snapshot(MorkLinkStats::default(), Vec::new()), due_loads)
    }

    #[test]
    fn the_same_inputs_give_the_same_actor_states_whatever_the_generation_threads_do() {
        // Chunks built long before they are due, and built only once the sim is already waiting on
        // each slot at its due tick. Inputs stamped ahead of their tick and behind it, as a client's are.
        let around = |tick: u64, _| (tick + tick % 3).saturating_sub(tick % 2);
        let (early, early_stats, early_due) = walked(Building::Promptly, around);
        let (late, late_stats, late_due) = walked(Building::Behind, around);
        assert!(
            early_stats.steps_stalled > 0,
            "the walk waits for its chunks, so it has a stall to be the same through"
        );
        let player_walked = early.last().expect("ticks")[0] != early[0][0];
        assert!(early_stats.steps_stalled < WALK_TICKS && player_walked, "and then it walks");
        assert!(early_stats.mobs_waiting > 0, "a hunter waits for its ground, to be the same through");
        let crossed =
            |hunter: usize| early.iter().any(|tick| tick[hunter].position.chunk != early[0][hunter].position.chunk);
        assert!(crossed(1) || crossed(2), "and one crosses from a chunk to another");
        let last = early.last().expect("ticks");
        assert_ne!(last[3].position, early[0][3].position, "the far one walks");
        assert!(last[4].position.to(&early[0][4].position)[1] > 5.0, "and one far has fallen");
        assert_eq!(
            (late_stats.mobs_waiting, late_stats.mobs_unwanted),
            (early_stats.mobs_waiting, early_stats.mobs_unwanted)
        );
        assert_eq!(early_due, late_due, "both walks dispatch the same loads");
        assert!(early_due > 0, "the walk dispatches loads that fall due within it");
        // Built on the ticking thread between ticks, none is late, whatever the host.
        assert_eq!(early_stats.load_overruns, 0); // wall: count
        // Held until `take_in` waits for each due slot, every due load overruns, whatever the host.
        assert_eq!(late_stats.load_overruns, late_due, "every due load overran and was waited for"); // wall: count
        assert_eq!(late_stats.steps_stalled, early_stats.steps_stalled);
        assert!(early.iter().any(|tick| tick.walls.iter().any(|&(_, taken)| taken > 0)), "a wall is damaged");
        assert!(early_stats.edits_by_cause[EditCause::Bash as usize] > 0, "and broken, to be the same through");
        assert!(early.iter().any(|tick| !tick.cracks.is_empty()), "and cracks told, to be the same");
        assert_eq!(late, early, "tick for tick");
    }

    /// Players spawned together on the test set's world, so that one voxel is within the reach of all,
    /// and stepping, the chunks around them held; every input of theirs builds what the test says.
    struct Builders {
        shared: Arc<Shared>,
        sim: Sim,
        actors: Vec<ActorHandle>,
        seed: u64,
        tick: u64,
    }

    impl Builders {
        fn stepping(seats: usize) -> Self {
            Self::stepping_by(seats, |_| {})
        }

        /// As `stepping`, the server's content further tuned by `tune`.
        fn stepping_by(seats: usize, tune: impl FnOnce(&mut ServerConfig)) -> Self {
            let options = test_options(|content| {
                content.players.spawn_spacing_voxels = 0;
                tune(content);
            });
            let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
            let (players, seed) = (&options.content.players, options.content.world.terrain_seed);
            let actors = (0..seats)
                .map(|seat| {
                    let state = spawn_state(players, options.habitus_table.player(), seat, &sim.store, &options.blocks)
                        .expect("room to stand");
                    let actor = sim.actors.spawn(Actor::new(options.habitus_table.player_kind(), state)).expect("room");
                    (sim.clients[seat].seat, sim.clients[seat].actor) = (Seat::Occupied, Some(actor));
                    actor
                })
                .collect();
            let mut builders = Self { shared, sim, actors, seed, tick: 0 };
            while !builders.sim.residency.is_settled() {
                builders.run(None);
            }
            builders
        }

        /// One tick at which every player makes `build`.
        fn run(&mut self, build: Option<Build>) {
            self.tick += 1;
            let (tick, lanes) = (self.tick, &self.shared.lanes[..self.actors.len()]);
            for lane in lanes {
                let seq = u32::try_from(tick).expect("few");
                let input =
                    Input { seq, placement: 0, tick, input: MoveInput::default(), hand: None, build, mode: None };
                assert!(lane.inputs.push(input));
            }
            self.sim.run_tick(&self.shared, tick);
            for lane in lanes {
                while lane.outbox.pop().is_some() {}
            }
            while let Some(Job::Load { slot }) = self.shared.jobs.take() {
                self.shared.loads.build(
                    slot as usize,
                    &mut self.sim.generator,
                    test_worldgen(),
                    self.seed,
                    &self.shared.options.blocks,
                );
            }
        }

        fn first(&self) -> ActorState {
            self.sim.actors.get(self.actors[0]).expect("the actor stays").state
        }
        /// Each player's last build that changed the world.
        fn last_builds(&self) -> Vec<Option<Done>> {
            self.actors.iter().map(|&actor| self.sim.actors.get(actor).expect("the actor stays").last_deed).collect()
        }

        /// The voxel `up` and `along` x from the one under the first player's feet.
        fn at(&self, up: i32, along: i32) -> VoxelPos {
            let [x, y, z] = self.first().position.moved([0.0, -0.25, 0.0]).expect("near").voxel();
            VoxelPos::new(x + along, y + up, z)
        }

        /// The ground under the first player: the first solid voxel below its feet, as it may stand
        /// on a neighbour's higher ground.
        fn ground(&self) -> VoxelPos {
            (0..4).map(|down| self.at(-down, 0)).find(|&at| is_solid(self.sim.store.voxel(at).block())).expect("ground")
        }

        /// The look from the first player's eyes toward the point `towards` of the way from the
        /// middle of `from` to the middle of `to`.
        fn toward(&self, from: VoxelPos, to: VoxelPos, towards: f32) -> Look {
            let eye = eyes(&self.first().position, self.shared.options.habitus_table.player().eye_height)
                .expect("in the world");
            let centre = |at: VoxelPos| MorkPosition::of_voxel_centre([at.x, at.y, at.z]);
            let point = centre(from).moved(centre(from).to(&centre(to)).map(|part| part * towards)).expect("near");
            Look::along(eye.to(&point)).expect("a direction")
        }

        /// A break of `at`, aimed at its middle.
        fn breaking(&self, at: VoxelPos) -> Build {
            Build::Break { at, look: self.toward(at, at, 0.0) }
        }

        /// A placing of a brick at `at`, aimed just inside the face of `against` that looks onto it.
        fn placing(&self, at: VoxelPos, against: VoxelPos) -> Build {
            Build::Place { at, block: block("brick"), look: self.toward(against, at, 0.49) }
        }

        /// Sets the voxel as the operator would.
        fn set(&mut self, at: VoxelPos, block: MorkBlockId) {
            assert!(self.sim.edit(at, block, &self.shared).expect("an edit of the world").is_some());
        }

        fn stats(&self) -> ServerStats {
            self.shared.stats.snapshot(MorkLinkStats::default(), Vec::new())
        }

        /// The players' breaks and placings that changed the world.
        fn applied(&self) -> (u64, u64) {
            let stats = self.stats();
            (stats.breaks_applied, stats.placings_applied)
        }
    }

    /// How many ticks the join below is watched for: past the content's load ticks for every chunk
    /// a step waits for.
    const JOIN_TICKS: u64 = 60;

    /// A returning player's character faces as it was left through every step before its first input,
    /// and the actors frame tells the placement it entered at and neutral keys.
    #[test]
    fn a_returning_player_keeps_the_facing_it_was_left_with_until_it_sends_an_input() {
        let options = test_options(|_| {});
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let seed = options.content.world.terrain_seed;
        let player = Fingerprint([3; 32]);
        let spawn =
            spawn_state(&options.content.players, options.habitus_table.player(), 0, &sim.store, &options.blocks);
        let left = ActorState { yaw: 40_000, ..spawn.expect("room to stand") };
        assert!(sim.characters.create(player, &left).is_some());
        assert!(shared.gates[0].claim(player));
        for tick in 1..=JOIN_TICKS {
            sim.run_tick(&shared, tick);
            while shared.lanes[0].outbox.pop().is_some() {}
            while let Some(Job::Load { slot }) = shared.jobs.take() {
                shared.loads.build(slot as usize, &mut Generator::new(), test_worldgen(), seed, &shared.options.blocks);
            }
            let actor = sim.clients[0].actor.expect("admitted at the first tick");
            let state = sim.actors.get(actor).expect("the actor stays").state;
            assert_eq!(state.yaw, 40_000, "facing as left, at tick {tick}");
        }
        assert!(sim_stats(&shared).steps_stalled < JOIN_TICKS, "the actor took steps, so facing was tested");
        assert_eq!(sim.clients[0].pilot.placement(), 0);
    }

    /// An input made for the placement a player was moved from, which reaches the sim only after the
    /// move, is dropped whole: it neither turns the player nor moves it, and the server counts it neither late
    /// nor refused. The next the player makes, for the new placement, is applied.
    #[test]
    fn an_input_made_before_a_relocation_that_arrives_after_it_is_dropped_whole() {
        const FORWARD: MoveInput = MoveInput { forward: 127, ..MoveInput::neutral() };
        let options = test_options(|_| {});
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let seed = options.content.world.terrain_seed;
        assert!(shared.gates[0].claim(Fingerprint([5; 32])));
        let mut tick = 0;
        let mut run = |sim: &mut Sim, ticks: u64| {
            for _ in 0..ticks {
                tick += 1;
                sim.run_tick(&shared, tick);
                while shared.lanes[0].outbox.pop().is_some() {}
                while let Some(Job::Load { slot }) = shared.jobs.take() {
                    shared.loads.build(slot as usize, &mut Generator::new(), test_worldgen(), seed, &options.blocks);
                }
            }
            tick
        };
        let now = run(&mut sim, JOIN_TICKS);
        let actor = sim.clients[0].actor.expect("admitted");
        let state = |sim: &Sim| sim.actors.get(actor).expect("the actor stays").state;
        let before = state(&sim);
        assert_eq!(sim.clients[0].pilot.placement(), 0);

        let placed = ActorState { yaw: 12_345, ..before };
        assert_eq!(sim.place(0, placed), Ok(()));
        assert_eq!(sim.clients[0].pilot.placement(), 1);

        // The old placement's input, stamped for a tick after the move, which the move overtook on the way.
        let old = Input { seq: 1, placement: 0, tick: now + 2, input: FORWARD, hand: None, build: None, mode: None };
        assert!(shared.lanes[0].inputs.push(old));
        let now = run(&mut sim, 6);
        let after = state(&sim);
        assert_eq!(
            (after.position, after.yaw),
            (placed.position, 12_345),
            "the dropped input moved or turned the player"
        );
        let counted = sim_stats(&shared);
        assert_eq!((counted.inputs_late, counted.inputs_refused), (0, 0), "a superseded input is neither");

        let new = Input { seq: 2, placement: 1, tick: now + 2, input: MoveInput { yaw: 20_000, ..FORWARD }, ..old };
        assert!(shared.lanes[0].inputs.push(new));
        run(&mut sim, 6);
        let after = state(&sim);
        assert_eq!(after.yaw, 20_000, "the input for the new placement turns the player");
        assert_ne!(after.position, placed.position, "the input for the new placement moves the player");

        // A vacant seat has no actor, so placing it leaves its pilot untouched.
        assert_eq!(sim.clients[1].actor, None);
        assert_eq!(sim.place(1, placed), Ok(()));
        assert_eq!(sim.clients[1].pilot.placement(), 0, "placing a vacant seat does not advance its pilot");

        // Exhausting placement leaves the actor's state and the pilot's placement untouched.
        sim.clients[0].pilot.set_placement(u32::MAX);
        let untouched = state(&sim);
        let elsewhere = ActorState { yaw: 1234, ..before };
        assert_eq!(sim.place(0, elsewhere), Err(Exhausted));
        assert_eq!(state(&sim), untouched, "exhausted relocation leaves actor state untouched");
        assert_eq!(sim.clients[0].pilot.placement(), u32::MAX);
    }

    /// A placement leaves the player holding no ladder and waiting for none, and asking to walk, as a player of a
    /// character left on a ladder or waiting to grab one is put back in the world.
    #[test]
    fn a_placement_after_a_pending_grab_or_a_hold_leaves_the_player_walking_and_asking_to_walk() {
        let options = test_options(|_| {});
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        assert!(shared.gates[0].claim(Fingerprint([5; 32])));
        for tick in 1..=JOIN_TICKS {
            sim.run_tick(&shared, tick);
            while shared.lanes[0].outbox.pop().is_some() {}
            while let Some(Job::Load { slot }) = shared.jobs.take() {
                let seed = options.content.world.terrain_seed;
                shared.loads.build(slot as usize, &mut Generator::new(), test_worldgen(), seed, &options.blocks);
            }
        }
        let actor = sim.clients[0].actor.expect("admitted");
        let before = sim.actors.get(actor).expect("the actor stays").state;
        for held in [
            ActorState { grab_pending: true, ..before },
            ActorState { mode: MorkMovementMode::Climb, ladder: Facing::of_shape(1), ..before },
        ] {
            assert_eq!(sim.place(0, held), Ok(()));
            let placed = sim.actors.get(actor).expect("the actor stays").state;
            assert_eq!((placed.mode, placed.grab_pending, placed.ladder), (MorkMovementMode::Walk, false, None));
            assert_eq!(sim.clients[0].pilot.asked(), MorkMovementMode::Walk, "so it never steps on as a climber");
        }
    }

    /// A stalled step takes no hold: a grab waiting for a ladder is not carried through the wait for the chunks,
    /// where the ladder cannot be seen, and an action the player pressed is counted and dropped.
    #[test]
    fn a_stalled_step_drops_a_pending_grab_and_counts_the_action_it_drops() {
        let options = test_options(|_| {});
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let state =
            spawn_state(&options.content.players, options.habitus_table.player(), 0, &sim.store, &options.blocks)
                .expect("room to stand");
        let actor = sim
            .actors
            .spawn(Actor::new(options.habitus_table.player_kind(), ActorState { grab_pending: true, ..state }))
            .expect("room");
        (sim.clients[0].seat, sim.clients[0].actor) = (Seat::Occupied, Some(actor));
        let grab = MoveInput { action: Action::Grab, grabbing: true, ..MoveInput::neutral() };
        assert!(shared.lanes[0].inputs.push(Input {
            seq: 1,
            placement: 0,
            tick: 1,
            input: grab,
            hand: None,
            build: None,
            mode: None,
        }));
        sim.run_tick(&shared, 1);
        let counted = sim_stats(&shared);
        assert_eq!((counted.steps_stalled, counted.actions_stalled), (1, 1), "stalled, with the grab dropped");
        assert!(!sim.actors.get(actor).expect("the actor stays").state.grab_pending, "the waiting grab ended");
    }

    /// The header tells what the actors' record has no room for, so that the player's replay can go on from it: a
    /// grab that waits for a ladder, which a key held on keeps waiting.
    #[test]
    fn a_header_tells_the_grab_the_player_waits_with() {
        use mork_core::protocol::{Tag, actors_in};

        let options = test_options(|_| {});
        let seed = options.content.world.terrain_seed;
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        assert!(shared.gates[0].claim(Fingerprint([7; 32])));
        let mut generator = Generator::new();
        let mut tick = 0;
        let mut step = |sim: &mut Sim| -> ActorsHeader {
            tick += 1;
            sim.run_tick(&shared, tick);
            let mut actors = None;
            while let Some(datagram) = shared.lanes[0].outbox.pop() {
                let bytes = datagram.as_slice();
                if bytes.first().copied().and_then(Tag::from_byte) == Some(Tag::Actors) {
                    actors = Some(actors_in(bytes).expect("valid Actors datagram").0);
                }
            }
            while let Some(Job::Load { slot }) = shared.jobs.take() {
                shared.loads.build(slot as usize, &mut generator, test_worldgen(), seed, &options.blocks);
            }
            actors.expect("seated player receives an Actors datagram each tick")
        };
        for _ in 0..JOIN_TICKS {
            step(&mut sim);
        }
        assert!(!step(&mut sim).grab_pending, "a player that has grabbed nothing waits for nothing");
        let grab = MoveInput { action: Action::Grab, grabbing: true, ..MoveInput::neutral() };
        let next = JOIN_TICKS + 2;
        assert!(shared.lanes[0].inputs.push(Input {
            seq: 1,
            placement: 0,
            tick: next,
            input: grab,
            hand: None,
            build: None,
            mode: None,
        }));
        let header = step(&mut sim);
        assert_eq!((header.applied_seq, header.grab_pending, header.ladder), (1, true, None), "no ladder is near");
        assert!(header.held.grabbing, "and the key is held on");
    }

    /// A late input applies at the very next tick boundary the sim runs, is counted as late, and
    /// its `Actors` datagram tells that exact tick; an input stamped past the lead window is
    /// refused and counted without applying.
    #[test]
    fn a_late_input_applies_at_the_next_tick_and_one_too_far_ahead_is_refused() {
        use mork_core::protocol::{Tag, actors_in};

        const FORWARD: MoveInput = MoveInput { forward: 127, yaw: 12_345, ..MoveInput::neutral() };
        let options = test_options(|_| {});
        let lead = u64::from(options.content.players.input_lead_ticks);
        let seed = options.content.world.terrain_seed;
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        assert!(shared.gates[0].claim(Fingerprint([6; 32])));
        let mut generator = Generator::new();
        let mut tick = 0;
        let mut step = |sim: &mut Sim| -> ActorsHeader {
            tick += 1;
            sim.run_tick(&shared, tick);
            let mut actors = None;
            while let Some(datagram) = shared.lanes[0].outbox.pop() {
                let bytes = datagram.as_slice();
                if bytes.first().copied().and_then(Tag::from_byte) == Some(Tag::Actors) {
                    actors = Some(actors_in(bytes).expect("valid Actors datagram").0);
                }
            }
            while let Some(Job::Load { slot }) = shared.jobs.take() {
                shared.loads.build(slot as usize, &mut generator, test_worldgen(), seed, &options.blocks);
            }
            actors.expect("seated player receives an Actors datagram each tick")
        };
        for _ in 0..JOIN_TICKS {
            step(&mut sim);
        }
        let actor = sim.clients[0].actor.expect("admitted");
        let before = sim.actors.get(actor).expect("the actor stays").state;
        assert!(sim_stats(&shared).steps_stalled < JOIN_TICKS, "the actor is stepping");

        // Push an input stamped for tick 1, long before the next boundary `applied_at`.
        let applied_at = JOIN_TICKS + 1;
        let late = Input { seq: 1, placement: 0, tick: 1, input: FORWARD, hand: None, build: None, mode: None };
        assert!(shared.lanes[0].inputs.push(late));
        let header = step(&mut sim);
        let after = sim.actors.get(actor).expect("the actor stays").state;
        assert_eq!(header.tick, applied_at);
        assert_eq!(header.applied_seq, 1, "the late input applied on the very next tick");
        assert_eq!(header.applied_tick, applied_at, "the tick it applied at, not the tick it was stamped for");
        assert_eq!(header.refused_seq, 0);
        assert_eq!(sim_stats(&shared).inputs_late, 1, "the late input was counted");
        assert_eq!(after.yaw, 12_345, "the late input turned the player on that tick");
        assert_ne!(after.position, before.position, "the late input moved the player on that tick");

        // An input stamped past the lead window is refused and never applies.
        let next = applied_at + 1;
        let too_far_tick = next + lead + 1;
        let too_far = Input { seq: 2, tick: too_far_tick, input: MoveInput { yaw: 23_456, ..FORWARD }, ..late };
        assert!(shared.lanes[0].inputs.push(too_far));
        let mut header = step(&mut sim);
        assert_eq!(header.tick, next);
        assert_eq!(header.refused_seq, 2, "the input past the lead was refused");
        assert_eq!(sim_stats(&shared).inputs_refused, 1, "the refused input was counted");
        while header.tick < too_far_tick {
            header = step(&mut sim);
        }
        let final_state = sim.actors.get(actor).expect("the actor stays").state;
        assert_eq!(header.tick, too_far_tick);
        assert_eq!(header.refused_seq, 2);
        assert_eq!(header.applied_seq, 1, "the refused input never applied");
        assert_eq!(header.applied_tick, applied_at);
        assert_eq!(final_state.yaw, 12_345, "the refused input's yaw never applied");
    }

    /// A player who joins over a building, on whose roof an edit has built, stands on what was built
    /// from the tick it is placed: through the ticks it waits for its chunks, and once it steps.
    #[test]
    fn a_joining_player_stands_on_the_building_and_the_edit_over_its_column_and_never_falls() {
        let seed = test_options(|_| {}).content.world.terrain_seed;
        let building = (0..).find_map(|plot| plot_building(test_worldgen(), seed, plot, 0)).expect("a building");
        let (x, z) = (i32::midpoint(building.min_x, building.max_x), i32::midpoint(building.min_z, building.max_z));
        let options = test_options(|content| (content.players.spawn_x, content.players.spawn_z) = (x, z));
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        // A post of glass on the roof, which stops an actor though light passes it, under mist, which stops neither.
        let post = building.roof + 3;
        for (y, name) in (building.roof + 1..=post).map(|y| (y, "glass")).chain([(post + 1, "mist")]) {
            assert!(sim.edit(VoxelPos::new(x, y, z), block(name), &shared).expect("an edit of the world").is_some());
        }
        assert!(shared.gates[0].claim(Fingerprint([1; 32])));
        let mut placed = None;
        for tick in 1..=JOIN_TICKS {
            sim.run_tick(&shared, tick);
            while shared.lanes[0].outbox.pop().is_some() {}
            while let Some(Job::Load { slot }) = shared.jobs.take() {
                shared.loads.build(slot as usize, &mut Generator::new(), test_worldgen(), seed, &shared.options.blocks);
            }
            let actor = sim.clients[0].actor.expect("admitted at the first tick");
            let state = sim.actors.get(actor).expect("the actor stays").state;
            let first = *placed.get_or_insert(state);
            assert!(state.grounded, "the player stands at tick {tick}");
            assert_eq!(state.position, first.position, "the player stays where it was put at tick {tick}");
        }
        let first = placed.expect("watched");
        assert_eq!(first.position.voxel(), [x, post + 1, z], "on the post");
        let stalled = sim_stats(&shared).steps_stalled;
        assert!(stalled < JOIN_TICKS, "the player stepped after {stalled} ticks waiting for its chunks");
    }

    /// A player new to the server whose first vacant seat's spawn columns are all walled to the
    /// world's top, by pillars along its row over every column the spawn searches, takes the next
    /// vacant seat, the walled one left vacant; and once every vacant seat is walled, a join is
    /// declined at the tick it is taken, no actor spawned, rather than put in rock.
    #[test]
    fn a_join_whose_spawn_is_walled_to_the_top_of_the_world_takes_the_next_seat_or_is_declined() {
        let options = test_options(|content| content.capacity.players = 3);
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let (players, habitus) = (&options.content.players, options.habitus_table.player());
        let span = search_columns(players.spawn_spacing_voxels, habitus) + reach_columns(habitus);
        let wall = |sim: &mut Sim, seat: i32| {
            let x = players.spawn_x + seat * players.spawn_spacing_voxels;
            for x in x - span..=x + span {
                let ground = sim.store.topmost_below(VoxelPos::new(x, MAX_Y, players.spawn_z), is_solid);
                for y in ground + 1..MAX_Y {
                    let at = VoxelPos::new(x, y, players.spawn_z);
                    assert!(sim.edit(at, block("stone"), &shared).expect("an edit of the world").is_some());
                }
            }
        };
        let answer = |gate: &Gate| pin!(gate.answer()).poll(&mut Context::from_waker(Waker::noop()));
        let vacant =
            |sim: &Sim, seat: usize| sim.clients[seat].seat == Seat::Vacant && sim.clients[seat].actor.is_none();

        wall(&mut sim, 0);
        wall(&mut sim, 1);
        assert!(shared.gates[0].claim(Fingerprint([1; 32])));
        sim.run_tick(&shared, 1);
        assert!(matches!(answer(&shared.gates[0]), Poll::Ready(Outcome::Admitted { seat: 2, tick: 0, .. })));
        assert!(vacant(&sim, 0) && vacant(&sim, 1), "the walled seats stay vacant");
        assert!(sim.clients[2].seat == Seat::Occupied && sim.clients[2].actor.is_some(), "the next seat is taken");

        // Every vacant seat is walled now.
        assert!(shared.gates[1].claim(Fingerprint([2; 32])));
        let started = mork_test_support::wall::Stopwatch::start();
        sim.run_tick(&shared, 2);
        println!("a join with two vacant seats, both walled: declined in a tick of {}", started.wall());
        assert_eq!(answer(&shared.gates[1]), Poll::Ready(Outcome::Full(Full::Walled)));
        assert!(vacant(&sim, 0) && vacant(&sim, 1), "the walled seats stay vacant");
        assert_eq!(sim.actors.iter().count(), 1, "no actor spawned for the declined join");
    }

    fn sim_stats(shared: &Shared) -> ServerStats {
        shared.stats.snapshot(MorkLinkStats::default(), Vec::new())
    }

    /// A player builds only in a chunk the sim holds, so its first edit of a chunk copies the chunk
    /// and generates nothing on the tick, beside the desk's edits that the cap bounds.
    #[test]
    fn a_builds_first_edit_of_a_chunk_generates_nothing_and_one_of_a_chunk_not_held_does() {
        let mut builders = Builders::stepping(1);
        let ground = builders.ground();
        assert_eq!(builders.sim.store.edited_state(ground.chunk()), None, "the chunk was never edited");
        builders.run(Some(builders.breaking(ground)));
        let stats = builders.stats();
        assert_eq!((stats.edits_applied, stats.sim_generations), (1, 0));

        let far = VoxelPos::new(ground.x + 40 * 16, ground.y, ground.z);
        assert_eq!(builders.sim.residency.voxel(far), None, "a chunk the sim does not hold");
        builders.set(far, block("brick"));
        assert_eq!(builders.stats().sim_generations, 1);
        builders.set(VoxelPos::new(far.x + 1, far.y, far.z), block("brick"));
        assert_eq!(builders.stats().sim_generations, 1, "the chunk's next edit finds it in the store");
    }

    #[test]
    fn the_welcome_carries_the_cap_the_server_loaded_by() {
        use mork_core::content::ServerLocal;

        let folder = mork_test_support::content::compiled("test");
        let loaded = ServerLocal::load(&folder, crate::block::test_shared()).expect("the test content loads");
        let options = crate::block::test_options(|_| {});
        // The test player's aim reaches 5 m, which leaves a ramp 5 cells.
        assert_eq!(loaded.ramp_cap, 5);
        assert_eq!(crate::session::welcome_to(&options, 0, 0).ramp_cap, loaded.ramp_cap);
        // The welcome passes on what it was given and works nothing out of its own.
        let options = crate::server::ServerOptions { ramp_cap: 3, ..options };
        assert_eq!(crate::session::welcome_to(&options, 0, 0).ramp_cap, 3);
    }

    #[test]
    fn digging_and_placing_leave_off_and_so_does_the_same_material_put_back() {
        let mut builders = Builders::stepping(1);
        // The ground two voxels ahead, so that the player neither falls in nor stands in the way.
        let ground = (0..4)
            .map(|down| builders.at(-down, 2))
            .find(|&at| is_solid(builders.sim.store.voxel(at).block()))
            .expect("ground");
        let under = VoxelPos::new(ground.x, ground.y - 1, ground.z);
        let natural = builders.sim.store.voxel(ground);
        assert_eq!(natural.mode(), RampMode::Default, "ground as the seed made it");
        let generated = builders.sim.store.edited_state(ground.chunk());
        assert_eq!(generated, None);

        builders.run(Some(builders.breaking(ground)));
        assert_eq!(Some(builders.sim.store.voxel(ground)), Voxel::new(AIR, RampMode::Off), "dug");

        let look = builders.toward(under, ground, 0.49);
        builders.run(Some(Build::Place { at: ground, block: natural.block(), look }));
        assert_eq!(builders.applied(), (1, 1));
        let put_back = Voxel::new(natural.block(), RampMode::Off);
        assert_eq!(Some(builders.sim.store.voxel(ground)), put_back, "put back");
        assert_eq!(builders.sim.residency.voxel(ground), put_back, "as the sim collides with it");
    }

    #[test]
    fn two_players_building_on_one_voxel_at_one_tick_change_it_once() {
        let mut builders = Builders::stepping(2);
        let at = |builders: &Builders, up, along| builders.at(up, along);
        // The other voxel is in the air beside their heads, under a block it is placed against.
        let ground = builders.ground();
        let (beside, above) = (at(&builders, 4, 2), at(&builders, 5, 2));
        assert!(
            !is_solid(builders.sim.store.voxel(beside).block()) && !is_solid(builders.sim.store.voxel(above).block())
        );
        builders.set(above, block("stone"));

        // Align to the seat-rotation boundary so seat 0 leads the break tick and seat 1 leads the
        // place tick, regardless of how many ticks residency took to settle.
        while !(builders.tick + 1).is_multiple_of(builders.sim.clients.len() as u64) {
            builders.run(None);
        }

        builders.run(Some(builders.breaking(ground)));
        assert!(!is_solid(builders.sim.store.voxel(ground).block()));
        assert_eq!(builders.applied(), (1, 0));
        assert_eq!(builders.stats().denied_for(Denied::Empty), 1, "the second found nothing to break");
        // Only the build that changed the world is the one its player is seen to make.
        let broke = Some(Done { deed: Deed::Build(BuildKind::Break), tick: builders.tick });
        let mut seen = builders.last_builds();
        seen.sort_unstable_by_key(Option::is_some);
        assert_eq!(seen, [None, broke], "one player broke the ground, and the other is seen to build nothing");

        builders.run(Some(builders.placing(beside, above)));
        assert_eq!(
            (builders.sim.store.voxel(beside).block(), builders.sim.residency.voxel(beside).map(Voxel::block)),
            (block("brick"), Some(block("brick")))
        );
        assert_eq!(builders.applied(), (1, 1));
        assert_eq!(builders.stats().denied_for(Denied::Taken), 1, "the second found the voxel taken");

        // Where one of them stands, and a block farther than either reaches.
        let placed = Some(Done { deed: Deed::Build(BuildKind::Place), tick: builders.tick });
        let seen = builders.last_builds();
        assert!(seen.contains(&placed) && seen.iter().all(Option::is_some), "the placer is seen to place: {seen:?}");
        let far = at(&builders, 0, 40);
        builders.sim.edit(far, block("stone"), &builders.shared).expect("an edit of the world");
        builders.run(Some(builders.placing(at(&builders, 1, 0), at(&builders, 0, 0))));
        builders.run(Some(builders.breaking(far)));
        assert_eq!(builders.last_builds(), seen, "a denied build leaves the last one as it was");
        let stats = builders.stats();
        assert_eq!(builders.applied(), (1, 1));
        assert_eq!((stats.denied_for(Denied::Occupied), stats.denied_for(Denied::OutOfReach)), (2, 2));
        assert_eq!(stats.builds_ignored(), 6);
    }

    #[test]
    fn a_break_behind_a_wall_and_a_placing_in_the_air_change_nothing_and_are_counted() {
        let mut builders = Builders::stepping(1);
        // At eye height ahead: a wall, the block behind it, and the air beyond them.
        let (wall, behind, beyond) = (builders.at(4, 2), builders.at(4, 3), builders.at(7, 3));
        builders.set(wall, block("stone"));
        builders.set(behind, block("stone"));
        let around = [[0, 0, 0], [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
        let open = around.iter().all(|[x, y, z]| {
            !is_solid(builders.sim.store.voxel(VoxelPos::new(beyond.x + x, beyond.y + y, beyond.z + z)).block())
        });
        assert!(open, "the test wants open air at {beyond:?}");

        builders.run(Some(builders.breaking(behind)));
        builders.run(Some(builders.placing(beyond, VoxelPos::new(beyond.x + 1, beyond.y, beyond.z))));
        let stats = builders.stats();
        assert_eq!((stats.denied_for(Denied::Unseen), stats.denied_for(Denied::Floating)), (1, 1));
        assert_eq!((builders.applied(), stats.builds_ignored()), ((0, 0), 2));
        assert_eq!(
            (builders.sim.store.voxel(behind).block(), builders.sim.store.voxel(beyond).block()),
            (block("stone"), AIR)
        );

        // In sight once the wall is gone, and a face to place against.
        builders.run(Some(builders.breaking(wall)));
        builders.run(Some(builders.placing(wall, behind)));
        assert_eq!((builders.applied(), builders.stats().builds_ignored()), ((1, 1), 2));
    }

    #[test]
    fn a_break_aimed_from_where_the_actors_frame_told_the_player_it_stands_is_allowed() {
        // A flat floor under the bottom of the player's chunk, and air above it, as far as the player
        // reaches from anywhere in the chunk, so that what the terrain is around it does not matter.
        const FLOOR: std::ops::RangeInclusive<i32> = -12..=28;
        let mut builders = Builders::stepping(1);
        let chunk = builders.first().position.chunk;
        let corner = ChunkPos::new(chunk[0], chunk[1], chunk[2]).voxel(0);
        for (along, up, across) in FLOOR.flat_map(|a| (-1..=5).flat_map(move |u| FLOOR.map(move |c| (a, u, c)))) {
            let at = VoxelPos::new(corner.x + along, corner.y + up, corner.z + across);
            builders.sim.edit(at, if up < 0 { block("stone") } else { AIR }, &builders.shared).expect("an edit");
        }
        // Off the 1/8192 m grid the frame tells positions on; the first aims, from where it was told,
        // across a voxel edge that its exact position aims to the other side of.
        let offsets = [[0.044_194_162, 0.0, 0.366_873_03], [2.705_173, 0.0, 5.123_456_7], [6.250_049, 0.0, 1.414_3]];
        let looks = [[-12186, -19794, -23095], [9000, -20000, 3000], [-15000, -18000, 14000], [100, -30000, -9000]];
        let mut sent = 0;
        for offset in offsets {
            for parts in looks {
                let exact = MorkPosition { chunk, offset };
                let id = builders.actors[0];
                builders.sim.actors.get_mut(id).expect("the actor stays").state.position = exact;
                let look = Look::new(parts).expect("a direction");
                let residency = &builders.sim.residency;
                let told = told_position(&exact);
                let options = &builders.shared.options;
                let read = |at| residency.voxel(at).map(Voxel::block);
                let aimed = aim_from(
                    options.habitus_table.player(),
                    &options.blocks,
                    &told,
                    options.habitus_table.player().eye_height,
                    look,
                    read,
                );
                let aimed = aimed.expect("the floor is in reach");
                builders.run(Some(aimed.breaking()));
                sent += 1;
                assert_eq!(builders.applied(), (sent, 0), "from {offset:?} along {parts:?}");
                builders.set(aimed.hit, block("stone"));
            }
        }
    }

    #[test]
    fn what_a_client_lets_go_is_followed_no_longer_and_its_answer_is_dropped_where_it_is() {
        let options = test_options(|_| {});
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        sim.clients[0].seat = Seat::Occupied;
        let lane = &shared.lanes[0];
        let (kept, gone) = (ChunkPos::new(0, 0, 0), ChunkPos::new(1, 0, 0));
        let asks = [
            Want::Chunk { pos: kept, full: false },
            Want::Chunk { pos: gone, full: false },
            Want::Column(kept.column()),
            Want::Column(gone.column()),
        ];
        for want in asks {
            assert!(lane.wants.push(want));
        }
        sim.run_tick(&shared, 1);
        assert_eq!((sim.clients[0].len, sim.clients[0].column_len), (2, 2));
        let slot_of =
            |sim: &Sim, want| sim.clients[0].answering.iter().position(|of| *of == Some(want)).expect("noted");
        let (kept_slot, gone_slot) = (slot_of(&sim, asks[0]), slot_of(&sim, asks[1]));

        // The chunk and its column are let go while the chunk's answer waits to be built.
        assert!(lane.wants.push(Want::NoChunk(gone)) && lane.wants.push(Want::NoColumn(gone.column())));
        sim.run_tick(&shared, 2);
        assert_eq!(
            sim.clients[0].subscriptions[..sim.clients[0].len].iter().map(|s| s.pos).collect::<Vec<_>>(),
            [kept]
        );
        assert_eq!(sim.clients[0].columns[..sim.clients[0].column_len], [kept.column()]);
        assert!(lane.answers[gone_slot].is_dropped() && !lane.answers[kept_slot].is_dropped());
        assert_eq!(lane.answers[gone_slot].phase(), Phase::Queued, "the slot is its builder's still");

        // Wanted again before the dropped answer has left: a new answer, and the old one stays dropped.
        assert!(lane.wants.push(asks[1]));
        sim.run_tick(&shared, 3);
        let answering = sim.clients[0].answering.iter().zip(&lane.answers).filter(|(of, _)| **of == Some(asks[1]));
        assert_eq!(answering.map(|(_, slot)| slot.is_dropped()).collect::<Vec<_>>(), [true, false]);
        assert_eq!(sim.clients[0].len, 2);

        // The dropped slot comes back unbuilt and is the sim's again, with nothing learnt from it.
        lane.answers[gone_slot].pass_to(Phase::Done);
        sim.run_tick(&shared, 4);
        assert_eq!(lane.answers[gone_slot].phase(), Phase::Free);
        assert_eq!(sim.clients[0].answering[gone_slot], None);
        let followed = &sim.clients[0].subscriptions[..2];
        assert!(followed.iter().all(|subscription| subscription.base_hash.is_none()));
    }

    #[test]
    fn on_old_ground_a_refusal_taken_back_late_ends_nothing_a_later_want_follows() {
        let Block { shared, mut sim, .. } = Block::allocate(&test_options(|_| {}), &[], &[]);
        sim.clients[0].seat = Seat::Occupied;
        let lane = &shared.lanes[0];
        let others = (1..).map(|x| ChunkPos::new(x, 0, 0));
        for other in others.take(sim.clients[0].subscriptions.len()) {
            sim.clients[0].follow(other).expect("room");
        }
        let want = Want::Chunk { pos: ChunkPos::new(0, 0, 0), full: false };
        assert!(lane.wants.push(want));
        sim.run_tick(&shared, 1);
        let refused = sim.clients[0].answering.iter().position(|of| *of == Some(want)).expect("noted");
        assert_eq!(lane.answers[refused].answer().kind, AnswerKind::Refused(Refusal::TooManyFollowed));

        // One is let go and the chunk asked for again, before the refusal has left.
        assert!(lane.wants.push(Want::NoChunk(ChunkPos::new(1, 0, 0))) && lane.wants.push(want));
        sim.run_tick(&shared, 2);
        lane.answers[refused].pass_to(Phase::Done);
        sim.run_tick(&shared, 3);
        assert_eq!(lane.answers[refused].phase(), Phase::Free, "taken back");
        assert!(sim.clients[0].index.get(ChunkPos::new(0, 0, 0)).is_some(), "still followed");
    }

    /// The answers ticks start, chunks and columns alike, when the clients seated at the first
    /// seats ask at once for as many as `asks` says each, the tick starting at most `budget` and
    /// each client having `slots` answer slots, none of which comes back: what each client
    /// started at each tick, until all it may are. Holds every tick to the budget's rule: no more
    /// than the budget, all of it while there are wants with slots for it, and to every client
    /// that wants more, at least an equal part of it with the others that want; and every
    /// client's answers to the first of what it asked for, in order.
    fn started_per_tick(budget: u32, slots: u32, asks: &[usize]) -> Vec<Vec<usize>> {
        let options = test_options(|content| {
            content.world.answers_per_tick = budget;
            let capacity = &mut content.capacity;
            capacity.answers_in_flight = slots;
            capacity.chunk_answers_in_flight = capacity.chunk_answers_in_flight.min(slots);
        });
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let may: Vec<usize> = asks.iter().map(|&asked| asked.min(slots as usize)).collect();
        let most = asks.iter().copied().max().unwrap_or(0);
        let wants: Vec<Want> = (0..most)
            .map(|x| {
                let pos = ChunkPos::new(i32::try_from(x).expect("a few"), 0, 0);
                if x % 3 == 0 { Want::Column(pos.column()) } else { Want::Chunk { pos, full: false } }
            })
            .collect();
        for (seat, &asked) in asks.iter().enumerate() {
            sim.clients[seat].seat = Seat::Occupied;
            for &want in &wants[..asked] {
                assert!(shared.lanes[seat].wants.push(want));
            }
        }
        let budget = budget as usize;
        let (mut ticks, mut before) = (Vec::new(), vec![0; asks.len()]);
        for tick in 1.. {
            sim.run_tick(&shared, tick);
            let started: Vec<usize> = (0..asks.len())
                .map(|seat| {
                    let mut answering: Vec<_> = sim.clients[seat].answering.iter().flatten().copied().collect();
                    answering.sort_by_key(|want| wants.iter().position(|of| of == want));
                    assert_eq!(answering, wants[..answering.len()], "seat {seat} at tick {tick}");
                    answering.len()
                })
                .collect();
            let wanted: Vec<usize> = may.iter().zip(&before).map(|(may, then)| may - then).collect();
            let this_tick: Vec<usize> = started.iter().zip(&before).map(|(now, then)| now - then).collect();
            let asking = wanted.iter().filter(|&&wanted| wanted > 0).count();
            let total: usize = this_tick.iter().sum();
            assert_eq!(total, budget.min(wanted.iter().sum()), "at tick {tick}: {this_tick:?} of {wanted:?}");
            for (seat, (&got, &wanted)) in this_tick.iter().zip(&wanted).enumerate() {
                let least = if wanted == 0 { 0 } else { wanted.min(budget / asking) };
                assert!(got >= least, "seat {seat} started {got} of {wanted} at tick {tick}: {this_tick:?}");
            }
            ticks.push(this_tick);
            if started == may {
                break;
            }
            before = started;
        }
        ticks
    }

    #[test]
    fn a_skipped_period_is_not_a_lost_tick() {
        let mut history = TickHistory::new();
        for tick in [1, 2, 4, 6, 7, 10] {
            history.complete(tick);
        }
        // Heard 4, 6 and 7. The same lifetime count and endpoints can mean an overrun at 5
        // or a dropped datagram at 5, depending on when the sim skipped a period.
        let mut dropped = TickHistory::new();
        for tick in [1, 4, 5, 6, 7, 10] {
            dropped.complete(tick);
        }
        assert_eq!(history.count(3, 7), Some(3));
        assert_eq!(dropped.count(3, 7), Some(4));
        assert_eq!(history.count(4, 6), Some(1));
        for tick in 11..=10 + TICK_HISTORY as u64 {
            history.complete(tick);
        }
        assert_eq!(history.count(3, 7), None);
        assert_eq!(history.count(10, history.last()), Some(TICK_HISTORY as u64));
    }

    /// The answers a tick may start are shared among the clients that want them: an equal part to
    /// each seated client, and what is left, round after round, to those that want more. Eight
    /// players whose view distances fill together start them over a few ticks; a lone player, or
    /// one joining among idle ones, may start the whole budget, as far as its answer slots allow.
    #[test]
    fn a_tick_starts_no_more_answers_than_content_allows_shared_among_the_clients_that_want_them() {
        const BUDGET: u32 = 20;
        const SLOTS: u32 = 256;
        assert_eq!(started_per_tick(BUDGET, SLOTS, &[12; 8]).len(), 5, "eight times twelve, twenty a tick");
        assert_eq!(started_per_tick(BUDGET, SLOTS, &[12]), [[12]], "a lone player is not held to a part");
        assert_eq!(started_per_tick(BUDGET, SLOTS, &[40])[..2], [[20], [20]], "nor is the budget its to exceed");
        assert_eq!(started_per_tick(BUDGET, 4, &[40])[0], [4], "its answer slots bound it");
        // One wants less than its part of five; the others share what it leaves.
        assert_eq!(started_per_tick(BUDGET, SLOTS, &[1, 12, 12, 12])[0].iter().sum::<usize>(), 20);
        // Two of the eight seats taken, then one of the two wanting nothing.
        assert_eq!(started_per_tick(BUDGET, SLOTS, &[40, 40])[0], [10, 10]);
        assert_eq!(started_per_tick(BUDGET, SLOTS, &[40, 0])[0], [20, 0]);
        // A join among seven seated and idle.
        let joining = started_per_tick(BUDGET, SLOTS, &[0, 0, 0, 40, 0, 0, 0, 0]);
        assert_eq!(joining.iter().map(|tick| tick[3]).collect::<Vec<_>>(), [20, 20]);
        // In the order from seat 1: seat 0 wants less than its second part, which goes back to
        // seat 1 in a later round.
        assert_eq!(started_per_tick(BUDGET, SLOTS, &[8, 40, 0])[0], [8, 12, 0]);
        // At the third tick seats 2 and 3 run out of answer slots in the rounds after the first;
        // what they leave goes to seat 0, which comes between them in the order from seat 3.
        assert_eq!(started_per_tick(BUDGET, 20, &[40, 0, 40, 40])[2], [8, 0, 6, 6]);
    }

    #[test]
    fn a_stall_refuses_no_input_of_a_client_that_stamps_the_full_lead() {
        let (walk, counted, _) = walked(Building::Promptly, |tick, lead| tick + lead);
        assert!(counted.steps_stalled > 2 * u64::from(test_options(|_| {}).content.players.input_lead_ticks));
        assert_eq!(counted.inputs_refused, 0);
        assert_ne!(walk.last().expect("ticks")[0], walk[0][0], "and the player walks once its chunks are held");
    }

    #[test]
    #[allow(clippy::disallowed_methods, clippy::disallowed_types, reason = "anchor synthetic deadlines")]
    fn a_period_the_work_ran_past_is_skipped_and_still_numbered() {
        let start = Instant::now(); // wall: synthetic
        let mut clock = Clock::new(start, PERIOD);
        assert!(!clock.is_due(start));

        let (first, lateness) = clock.begin(start + PERIOD);
        assert_eq!((first, lateness), (1, Duration::ZERO));
        // Work that took until 35 ms ran through the period that ended at 20.
        assert_eq!(clock.end(start + Duration::from_millis(35)), 1);

        let (next, lateness) = clock.begin(start + Duration::from_millis(35));
        assert_eq!(next, 3, "the 30 ms period is the third, as the wall clock counts");
        assert_eq!(lateness, Duration::from_millis(5));
        assert_eq!(clock.end(start + Duration::from_millis(36)), 0);
        assert_eq!(clock.begin(start + Duration::from_millis(40)).0, 4);
    }

    #[test]
    #[allow(clippy::disallowed_methods, clippy::disallowed_types, reason = "anchor synthetic deadlines")]
    fn work_that_fits_its_period_skips_none() {
        let start = Instant::now(); // wall: synthetic
        let mut clock = Clock::new(start, PERIOD);
        for number in 1..=5 {
            let at = start + PERIOD * number;
            assert_eq!(clock.begin(at).0, u64::from(number));
            assert_eq!(clock.end(at + Duration::from_millis(3)), 0);
        }
    }

    #[test]
    fn a_box_whose_chunk_or_column_is_pending_is_unavailable_and_counted() {
        let options = test_options(|content| {
            content.world.chunk_loads_per_tick = 4;
            content.world.load_ticks = 2;
        });
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let state =
            spawn_state(&options.content.players, options.habitus_table.player(), 0, &sim.store, &options.blocks)
                .expect("room to stand");
        let actor = sim.actors.spawn(Actor::new(options.habitus_table.player_kind(), state)).expect("room");
        (sim.clients[0].seat, sim.clients[0].actor) = (Seat::Occupied, Some(actor));
        let body = Body::of_actor(options.habitus_table.player(), &state.position).expect("body fits");
        let mut actor_box = ActorBox::new();
        let mut light = BodyLight::default();
        let mut points = [(VoxelPos::new(0, 0, 0), 0); 16];
        let mut beams = Vec::new();

        // Tick 1: nothing is held yet, chunks are pending.
        sim.run_tick(&shared, 1);
        assert!(!sim.compute_body_light(&shared, 1, body, &mut actor_box, &mut light, &mut points, &mut beams));
        assert_eq!(shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).perception_unavailable, 1);

        // Drain loads until all chunks are held around the player, before columns finish settling.
        let mut tick = 1u64;
        let seed = options.content.world.terrain_seed;
        while !sim.residency.is_settled() {
            assert!(tick <= MAX_SETTLE_TICKS, "residency did not settle within {MAX_SETTLE_TICKS} ticks");
            while let Some(Job::Load { slot }) = shared.jobs.take() {
                shared.loads.build(slot as usize, &mut Generator::new(), test_worldgen(), seed, &options.blocks);
            }
            tick += 1;
            sim.run_tick(&shared, tick);
            while shared.lanes[0].outbox.pop().is_some() {}
            if sim.residency.holds_around(ChunkPos::new(
                state.position.chunk[0],
                state.position.chunk[1],
                state.position.chunk[2],
            )) && !sim.residency.is_settled()
            {
                let _ =
                    sim.compute_body_light(&shared, tick, body, &mut actor_box, &mut light, &mut points, &mut beams);
            }
        }
        // Once settled, every in-world chunk and column of the body's box is held.
        let before = shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).perception_unavailable;
        assert!(sim.compute_body_light(&shared, tick, body, &mut actor_box, &mut light, &mut points, &mut beams));
        assert_eq!(shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).perception_unavailable, before);
    }

    #[test]
    fn an_edit_under_a_target_changes_its_light_on_the_tick_it_lands() {
        let mut builders = Builders::stepping(1);
        // Empty the player's hand so sky/block light alone decides the body's light.
        builders.sim.actors.get_mut(builders.actors[0]).expect("actor").wielded = 0;
        let state = builders.first();
        let body = Body::of_actor(builders.shared.options.habitus_table.player(), &state.position).expect("body fits");
        let mut actor_box = ActorBox::new();
        let mut light_before = BodyLight::default();
        let mut light_after = BodyLight::default();
        let mut points = [(VoxelPos::new(0, 0, 0), 0); 16];
        let mut beams = Vec::new();

        // Build an opaque roof above the player so sky light is blocked; body is dark without a lamp.
        let roof_y = body.high.y + 3;
        for dz in -10..=10 {
            for dx in -10..=10 {
                let at = VoxelPos::new(body.low.x + dx, roof_y, body.low.z + dz);
                if builders.sim.store.voxel(at).block() == AIR {
                    builders.set(at, block("stone"));
                }
            }
        }
        let under = VoxelPos::new(body.low.x, body.low.y - 1, body.low.z);
        builders.set(under, block("stone"));
        assert!(builders.sim.compute_body_light(
            &builders.shared,
            builders.tick,
            body,
            &mut actor_box,
            &mut light_before,
            &mut points,
            &mut beams,
        ));

        // Place a lamp directly under the target: its light changes on the very same tick.
        builders.set(under, block("lamp"));
        assert!(builders.sim.compute_body_light(
            &builders.shared,
            builders.tick,
            body,
            &mut actor_box,
            &mut light_after,
            &mut points,
            &mut beams,
        ));
        let foot_voxel = body.low;
        assert!(
            light_after.level(foot_voxel) > light_before.level(foot_voxel),
            "lamp edit under target raised its perceived light immediately ({} -> {})",
            light_before.level(foot_voxel),
            light_after.level(foot_voxel)
        );
    }

    #[test]
    fn a_box_at_the_worlds_vertical_edge_is_lit_as_core_lights_it() {
        let options = test_options(|_| {});
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        // Stand a player at the very top of the world (MAX_Y - 2), so its ActorBox reaches above MAX_Y.
        let top_voxel = VoxelPos::new(0, MAX_Y - 2, 0);
        let top_chunk = top_voxel.chunk();
        let state = ActorState {
            position: MorkPosition::of_voxel_centre([top_voxel.x, top_voxel.y, top_voxel.z]),
            ..ActorState::default()
        };
        let actor = sim.actors.spawn(Actor::new(options.habitus_table.player_kind(), state)).expect("room");
        (sim.clients[0].seat, sim.clients[0].actor) = (Seat::Occupied, Some(actor));

        let seed = options.content.world.terrain_seed;
        let mut tick = 0u64;
        while !sim.residency.is_settled() {
            assert!(tick < MAX_SETTLE_TICKS, "residency did not settle within {MAX_SETTLE_TICKS} ticks");
            tick += 1;
            sim.run_tick(&shared, tick);
            while shared.lanes[0].outbox.pop().is_some() {}
            while let Some(Job::Load { slot }) = shared.jobs.take() {
                shared.loads.build(slot as usize, &mut Generator::new(), test_worldgen(), seed, &options.blocks);
            }
        }
        // Keep the player at the top edge after residency settles.
        sim.actors.get_mut(actor).expect("actor").state.position = state.position;
        sim.actors.get_mut(actor).expect("actor").wielded = 0;

        let body = Body::of_actor(options.habitus_table.player(), &state.position).expect("body fits");
        assert!(body.box_chunks().1.y > top_chunk.y, "box reaches above the world's vertical edge");

        let mut actor_box = ActorBox::new();
        let mut sim_light = BodyLight::default();
        let mut points = [(VoxelPos::new(0, 0, 0), 0); 16];
        let mut beams = Vec::new();
        assert!(sim.compute_body_light(&shared, tick, body, &mut actor_box, &mut sim_light, &mut points, &mut beams));

        // Compare directly against core's BodyLight::compute with freshly generated chunks and tops.
        let mut core_light = BodyLight::default();
        let mut generator_tops = Generator::new();
        let mut generator_chunks = Generator::new();
        let mut scratch = mork_core::world::chunk::air();
        let sky = Sim::sky_levels(&shared, tick);
        assert!(core_light.compute(
            &mut actor_box,
            body,
            &options.blocks,
            sky,
            &[],
            &[],
            |col, tops| {
                *tops = generator_tops.column_tops(test_worldgen(), seed, col.x, col.z, &options.blocks, &mut scratch);
                true
            },
            |pos| {
                let mut blocks = mork_core::world::chunk::air();
                generator_chunks.generate_chunk(test_worldgen(), seed, pos, &mut blocks);
                Some(move |i: usize| blocks[i].block())
            },
            |_| false,
        ));
        assert_eq!(sim_light, core_light, "server light at world's vertical edge equals core model");
    }

    /// Flat stone arena around the first player's spawn so mobs and players walk unimpeded on
    /// open noon ground.
    pub(super) struct Arena {
        pub(super) shared: Arc<Shared>,
        pub(super) sim: Sim,
        pub(super) floor_y: i32,
        pub(super) centre: (i32, i32),
        seed: u64,
        pub(super) tick: u64,
    }

    impl Arena {
        pub(super) fn open() -> Self {
            Self::open_with(|_| {})
        }

        pub(super) fn open_with(customize: impl FnOnce(&mut crate::ServerOptions)) -> Self {
            let mut arena = Self::bare_with(customize);
            arena.lay_floor();
            arena
        }

        /// Options sized for an in-process `Arena`, trimming network streaming and unused capacities.
        pub(super) fn options(customize: impl FnOnce(&mut crate::ServerOptions)) -> crate::ServerOptions {
            let mut options = test_options(|content| {
                content.players.spawn_spacing_voxels = 0;
                content.world.generation_threads = 0;
                content.world.max_edited_chunks = 64;
                content.world.view_distance.horizontal_m = 16;
                content.world.view_distance.vertical_m = 16;
                content.capacity.players = 2;
                content.capacity.answers_in_flight = 1;
                content.capacity.chunk_answers_in_flight = 1;
                content.capacity.characters = 16;
                content.capacity.pending_joins = 1;
                content.capacity.joins_in_flight = 1;
                content.capacity.operator_requests = 4;
                content.capacity.input_ring = 16;
            });
            customize(&mut options);
            options
        }

        /// `open_with` with no floor laid, for a course that lays its own ground.
        pub(super) fn bare_with(customize: impl FnOnce(&mut crate::ServerOptions)) -> Self {
            let options = Self::options(customize);
            Self::on(&options, Block::allocate(&options, &[], &[]))
        }

        /// The arena of `block`, which was made with `options`, its ground as the block has it.
        pub(super) fn on(options: &crate::ServerOptions, block: Block) -> Self {
            let Block { shared, sim, .. } = block;
            let seed = options.content.world.terrain_seed;
            let centre = (options.content.players.spawn_x, options.content.players.spawn_z);
            Self { shared, sim, floor_y: 64, centre, seed, tick: 0 }
        }

        /// Lays a flat stone floor at `floor_y` and clears the air above it across a 33x33 voxel area.
        pub(super) fn lay_floor(&mut self) {
            self.lay_floor_as(false);
        }

        /// `lay_floor` with dirty chunks so a save captures the floor.
        pub(super) fn edit_floor(&mut self) {
            self.lay_floor_as(true);
        }

        fn lay_floor_as(&mut self, dirty: bool) {
            let stone = block("stone");
            let floor = |height| if height == 0 { stone } else { AIR };
            self.lay_as([-16, 0, -16], [16, 8, 16], floor, dirty);
        }

        /// Fills the box of voxels from `low` to `high`, each counted from the arena's centre column and its floor,
        /// with the block `id` chooses for each height over the floor. An edit hashes its whole chunk, too dear for
        /// a wide floor, so before the first tick, when no one has seen the ground, a column of chunks that neither
        /// an edit nor the sky has a record of goes into the store as whole chunks, as a load's does (marked dirty
        /// when a save will capture them).
        pub(super) fn lay(&mut self, low: [i32; 3], high: [i32; 3], id: impl Fn(i32) -> MorkBlockId) {
            self.lay_as(low, high, id, false);
        }

        fn lay_as(&mut self, low: [i32; 3], high: [i32; 3], id: impl Fn(i32) -> MorkBlockId, dirty: bool) {
            let ((x, z), floor) = (self.centre, self.floor_y);
            let low = VoxelPos::new(x + low[0], floor + low[1], z + low[2]);
            let high = VoxelPos::new(x + high[0], floor + high[1], z + high[2]);
            let (first, last) = (low.chunk(), high.chunk());
            let mut scratch = mork_core::world::chunk::air();
            let mut saved = SavedChunk::empty();
            for chunk_x in first.x..=last.x {
                for chunk_z in first.z..=last.z {
                    let chunks = (first.y..=last.y).map(|chunk_y| ChunkPos::new(chunk_x, chunk_y, chunk_z));
                    let column = ColumnPos::new(chunk_x, chunk_z);
                    let whole = self.sim.ran == 0
                        && self.sim.sky.heights(column).is_none()
                        && chunks.clone().all(|chunk| self.sim.store.edited_state(chunk).is_none());
                    for chunk in chunks {
                        self.lay_chunk(chunk, [low, high], &id, whole, dirty, &mut scratch, &mut saved);
                    }
                    if whole {
                        self.sim.sky.restore_column(column, &self.sim.store, &mut self.sim.generator, &mut scratch);
                    }
                }
            }
        }

        /// The part of `lay`'s box in `chunk`, as a whole chunk or an edit a voxel.
        #[allow(clippy::too_many_arguments)]
        fn lay_chunk(
            &mut self,
            chunk: ChunkPos,
            [low, high]: [VoxelPos; 2],
            id: &impl Fn(i32) -> MorkBlockId,
            whole: bool,
            dirty: bool,
            generated: &mut mork_core::world::chunk::Blocks,
            saved: &mut SavedChunk,
        ) {
            if whole {
                self.sim.generator.generate_chunk(
                    self.sim.store.worldgen(),
                    self.sim.store.terrain_seed(),
                    chunk,
                    generated,
                );
                saved.pos = chunk;
                saved.version = 1;
                saved.blocks.copy_from_slice(generated);
            }
            let span = |low: i32, high: i32, chunk: i32| low.max(chunk << SHIFT)..=high.min(((chunk + 1) << SHIFT) - 1);
            for x in span(low.x, high.x, chunk.x) {
                for y in span(low.y, high.y, chunk.y) {
                    for z in span(low.z, high.z, chunk.z) {
                        let (at, block) = (VoxelPos::new(x, y, z), id(y - self.floor_y));
                        if whole {
                            saved.blocks[at.index()] = Voxel::new(block, PLAYER_WORK).expect("a block of the palette");
                        } else {
                            let _ = self.sim.edit(at, block, &self.shared);
                        }
                    }
                }
            }
            // As with edits, a chunk that the box leaves as generated takes no room in the store.
            if whole && *saved.blocks != *generated {
                let stored = if dirty { self.sim.store.restore_dirty(saved) } else { self.sim.store.restore(saved) };
                stored.expect("room for the arena's ground");
            }
        }

        /// The world of the content set `set`, its own terrain and buildings as they generate and its mobs placed,
        /// no floor laid and no player yet.
        pub(super) fn generated(set: &str) -> Self {
            Self::generated_with(set, |_| {})
        }

        /// `generated`, with the set's options as `customize` leaves them.
        pub(super) fn generated_with(set: &str, customize: impl FnOnce(&mut crate::ServerOptions)) -> Self {
            use mork_core::content::{ServerLocal, SharedContent};
            let folder = mork_test_support::content::compiled(set);
            let shared = SharedContent::load(&folder).expect("the set's shared content loads");
            let ServerLocal { server, mob_spawns, herd_seeds, ramp_cap } =
                ServerLocal::load(&folder, &shared).expect("the set loads");
            let spawns = server.resolve_mob_spawns(shared.actors()).expect("the set's mobs resolve");
            let _ = (mob_spawns, herd_seeds);
            let mut options = crate::block::options_of(&shared, &server.config(), ramp_cap);
            customize(&mut options);
            let Block { shared, sim, .. } = Block::allocate(&options, &[], &spawns);
            let seed = options.content.world.terrain_seed;
            let centre = (options.content.players.spawn_x, options.content.players.spawn_z);
            Self { shared, sim, floor_y: 0, centre, seed, tick: 0 }
        }

        /// A player in seat `seat`, standing where a joining player does.
        pub(super) fn join(&mut self, seat: usize) -> ActorHandle {
            let options = &self.shared.options;
            let state = crate::actors::spawn_state(
                &options.content.players,
                options.habitus_table.player(),
                seat,
                &self.sim.store,
                &options.blocks,
            )
            .expect("room to stand");
            let kind = options.habitus_table.player_kind();
            let handle = self.sim.actors.spawn(Actor::new(kind, state)).expect("actor room");
            (self.sim.clients[seat].seat, self.sim.clients[seat].actor) = (Seat::Occupied, Some(handle));
            handle
        }

        pub(super) fn standing_at(&self, dx: f32, dz: f32) -> ActorState {
            self.standing_on(dx, dz, self.floor_y)
        }

        fn standing_on(&self, dx: f32, dz: f32, surface_y: i32) -> ActorState {
            let pos = MorkPosition::of_voxel_centre([self.centre.0, surface_y + 1, self.centre.1])
                .moved([dx, 1e-3 - mork_core::world::coords::VOXEL_METRES / 2.0, dz])
                .expect("in world");
            ActorState { position: pos, grounded: true, ..ActorState::default() }
        }

        /// `standing_at` past the floor `open` lays, with a patch of floor under it: a player left in the
        /// air falls out of the reach that mobs are stepped in.
        #[allow(clippy::cast_possible_truncation)] // metres within a few chunks
        pub(super) fn standing_past_the_floor_at(&mut self, dx: f32, dz: f32) -> ActorState {
            let voxel = |at: i32, metres: f32| at + (metres / mork_core::world::coords::VOXEL_METRES).round() as i32;
            let (x, z) = (voxel(self.centre.0, dx), voxel(self.centre.1, dz));
            for across in -1..=1 {
                for along in -1..=1 {
                    let _ =
                        self.sim.edit(VoxelPos::new(x + across, self.floor_y, z + along), block("stone"), &self.shared);
                }
            }
            self.standing_at(dx, dz)
        }

        pub(super) fn add_player(&mut self, seat: usize, dx: f32, dz: f32) -> ActorHandle {
            let kind = self.shared.options.habitus_table.player_kind();
            let handle = self.sim.actors.spawn(Actor::new(kind, self.standing_at(dx, dz))).expect("actor room");
            (self.sim.clients[seat].seat, self.sim.clients[seat].actor) = (Seat::Occupied, Some(handle));
            handle
        }

        fn add_hunter(&mut self, dx: f32, dz: f32) -> ActorHandle {
            self.add_mob("mork.test:hunter", dx, dz)
        }

        /// A mob of the test kind `key`, standing at `dx`, `dz` metres from the arena's centre.
        pub(super) fn add_mob(&mut self, key: &str, dx: f32, dz: f32) -> ActorHandle {
            let kind = test_shared().actors().kind_number(key).expect("a test kind");
            let habitus = self.shared.options.habitus_table.of(kind).expect("the kind's habitus");
            let sight = self.shared.options.sight_table.spec(kind).copied();
            let hunt = self.shared.options.hunt_table.of(kind);
            let state = self.standing_at(dx, dz);
            let handle = self.sim.actors.spawn(Actor::new(kind, state)).expect("actor room");
            let wander = self.shared.options.wander_table.of(kind).map(|w| {
                let params = WanderParams::new(w, habitus, self.shared.options.content.tick_hz);
                let stream = WanderStream::for_mob(
                    self.shared.options.secret_seed,
                    self.shared.options.content.world.terrain_seed,
                    handle,
                );
                WanderState::new(params, state.position, stream)
            });
            self.sim.mobs.insert(
                handle,
                crate::mobs::Mob::new(sight, hunt, self.shared.options.content.tick_hz, wander, None, self.sim.ran),
            );
            handle
        }

        /// Whether `mob` was given a heading this tick.
        pub(super) fn headed(&self, mob: ActorHandle) -> bool {
            self.sim.navigation.as_ref().is_some_and(|routes| routes.headed(usize::from(mob.id)).1)
        }

        /// Makes the four squares that meet at the world's origin there, for a rig that puts things by hand near
        /// it: which of them the spawn's own asks reach goes by the view.
        pub(super) fn warm_origin(&mut self) {
            for square in [[-1, -1], [-1, 0], [0, -1], [0, 0]] {
                self.sim.warm_square(&self.shared, square);
            }
        }

        pub(super) fn step_tick(&mut self) {
            self.tick += 1;
            self.sim.run_tick(&self.shared, self.tick);
            for lane in &self.shared.lanes {
                while lane.outbox.pop().is_some() {}
            }
            while let Some(Job::Load { slot }) = self.shared.jobs.take() {
                self.shared.loads.build(
                    slot as usize,
                    &mut self.sim.generator,
                    &self.shared.options.worldgen,
                    self.seed,
                    &self.shared.options.blocks,
                );
            }
            // New ground has a table of squares too, and the sim waits for those that are due.
            if let (Some(squares), Some(map)) = (&self.shared.square_table, &self.shared.options.map) {
                squares.make_handed(map, self.shared.options.content.world.terrain_seed);
            }
        }

        /// Whether the next tick looks at `player`.
        pub(super) fn looks_next(&self, player: ActorHandle) -> bool {
            looked_at(self.sim.ran, player.id, self.look_every())
        }

        /// `world.look_every_ticks`, the ticks from one look at a player to the next.
        pub(super) fn look_every(&self) -> u32 {
            self.shared.options.content.world.look_every_ticks
        }

        /// Whether the look `mob` took at `player` was the tick just run's, and saw them. A mob holds that sight, its
        /// count at 0, until the player's next look, so neither says that the tick saw them.
        pub(super) fn saw_at(&self, mob: ActorHandle, player: ActorHandle) -> bool {
            let reply = self.sim.perception(mob, player);
            matches!(reply.state, PerceptionState::Evaluated { look, verdict: Verdict::Seen, .. } if look == reply.tick)
        }

        /// Whether `mob` saw `player` at their last look, which is while it holds a sight of them.
        pub(super) fn holds_sight(&self, mob: ActorHandle, player: ActorHandle) -> bool {
            let reply = self.sim.perception(mob, player);
            matches!(reply.state, PerceptionState::Evaluated { verdict: Verdict::Seen, .. })
        }

        /// Runs `tick`, which steps the arena one tick, until `due` holds of the ticks ahead. The looks come round
        /// every `look_every` ticks, so a phase of them that has not come by then never does.
        pub(super) fn run_until_phase(&mut self, due: impl Fn(&Self) -> bool, mut tick: impl FnMut(&mut Self)) {
            let every = self.look_every();
            for _ in 0..every {
                if due(self) {
                    return;
                }
                tick(self);
            }
            assert!(due(self), "the looks came round in {every} ticks without the phase the course waits for");
        }

        /// `run_until_phase` for the tick that looks at `player`, which is left to run.
        pub(super) fn run_until_look(&mut self, player: ActorHandle, tick: impl FnMut(&mut Self)) {
            self.run_until_phase(|arena| arena.looks_next(player), tick);
        }

        /// Steps up to and through the next tick that looks at `player`: one tick at least, `look_every` at most.
        pub(super) fn step_to_look(&mut self, player: ActorHandle) {
            self.run_until_look(player, Self::step_tick);
            self.step_tick();
        }

        pub(super) fn settle(&mut self) {
            let start = self.tick;
            self.step_tick();
            while !self.sim.residency.is_settled() {
                assert!(
                    self.tick - start < MAX_SETTLE_TICKS,
                    "arena residency did not settle within {MAX_SETTLE_TICKS} ticks"
                );
                self.step_tick();
            }
        }

        pub(super) fn stats(&self) -> ServerStats {
            self.shared.stats.snapshot(MorkLinkStats::default(), Vec::new())
        }

        /// Lets the hold of every slot freed so far run out: the ticks it takes pass unrun, as a
        /// tick the server missed does.
        pub(super) fn wait_out_the_hold(&mut self) {
            self.tick += u64::from(self.shared.options.content.expiry_ticks()) + 1;
            self.sim.actors.begin_tick(self.tick);
        }

        /// Who `mob` holds as its hunt target.
        fn target_of(&self, mob: ActorHandle) -> Option<ActorHandle> {
            self.sim.mobs.get(mob).expect("mob").target().map(|target| target.handle)
        }
    }

    #[test]
    fn hunt_targets_nearest_seen_breaks_ties_by_id_and_switches_to_nearer() {
        let mut arena = Arena::open();
        let p0 = arena.add_player(0, -4.0, 0.0);
        let p1 = arena.add_player(1, 4.0, 0.0);
        assert!(p0.id < p1.id);
        arena.settle();
        let mob = arena.add_hunter(0.0, 0.0);
        // Once round the players' turns, so that the mob has had its look at both.
        for _ in 0..arena.look_every() {
            arena.step_tick();
        }
        // Back to the middle, as near the one as the other, whichever of them it looked at first and walked towards.
        arena.sim.actors.get_mut(mob).expect("mob").state = arena.standing_at(0.0, 0.0);
        arena.step_tick();
        assert_eq!(arena.target_of(mob), Some(p0), "tie broken by lowest id");

        // Move p1 closer than p0; hunter switches to p1.
        arena.sim.actors.get_mut(p1).expect("p1").state = arena.standing_at(2.0, 0.0);
        arena.step_to_look(p1);
        assert_eq!(arena.target_of(mob), Some(p1), "nearer player takes over");
    }

    #[test]
    fn hunt_walks_to_last_seen_stands_and_forgets_after_give_up() {
        let mut arena = Arena::open();
        // Place p0 at 2.5 m: outside reach (1.5 m) and well within walk_speed * give_up_s (4.0 m)
        // so the hunter can reach last_seen, stand there while still remembering, then forget.
        let p0 = arena.add_player(0, 2.5, 0.0);
        arena.settle();
        let mob = arena.add_hunter(0.0, 0.0);
        arena.step_to_look(p0);
        let target = arena.sim.mobs.get(mob).expect("mob").target().expect("seen");
        assert_eq!(target.handle, p0);
        let last_seen = target.last_seen;

        // Move p0 15 m away (inside 16 m sim_reach so residency stays held, outside 12 m sight).
        arena.sim.actors.get_mut(p0).expect("p0").state = arena.standing_past_the_floor_at(15.0, 0.0);
        // The first look that fails is where it starts to count.
        arena.step_to_look(p0);
        assert_eq!(arena.sim.mobs.get(mob).expect("mob").target().expect("remembered").ticks_unseen, 1);
        let give_up = arena.sim.mobs.get(mob).expect("mob").hunt.expect("it hunts").give_up_ticks;
        let dist_to_last_seen = |arena: &Arena| {
            let d = arena.sim.actors.get(mob).expect("mob").state.position.to(&last_seen);
            d[0].hypot(d[2])
        };
        let dist_at_loss = dist_to_last_seen(&arena);
        assert!(dist_at_loss > 1.5, "separated from last_seen at loss ({dist_at_loss} m)");

        // Step through the unseen window: mob walks toward last_seen, arrives within its kind's
        // `arrive_m` with ticks to spare, then stands still while still remembering.
        let kind = arena.sim.actors.get(mob).expect("mob").kind;
        let arrive_m = arena.shared.options.hunt_table.of(kind).expect("it hunts").arrive_m;
        let mut arrived_at_tick = None;
        for unseen in 2..give_up {
            arena.step_tick();
            assert!(
                arena.sim.mobs.get(mob).expect("mob").target().is_some(),
                "still remembers at unseen tick {unseen} (< {give_up})"
            );
            if arrived_at_tick.is_none() && dist_to_last_seen(&arena) <= arrive_m {
                arrived_at_tick = Some(unseen);
                break;
            }
        }
        let arrived = arrived_at_tick.expect("hunter arrived within arrive_m before give_up");
        assert!(
            arrived + 10 < give_up,
            "hunter arrived at unseen tick {arrived}, leaving room to verify standing before {give_up}"
        );

        // Allow any deceleration tick to finish, then assert zero movement across the remaining
        // ticks while still remembering the target.
        let mut remaining = (give_up - 1) - arrived;
        while remaining > 0 && arena.sim.actors.get(mob).expect("mob").state.velocity.iter().any(|v| v.abs() > 0.0) {
            arena.step_tick();
            remaining -= 1;
        }
        assert!(remaining >= 5, "hunter came to rest with {remaining} remembering ticks left");
        let stand_pos = arena.sim.actors.get(mob).expect("mob").state.position;
        assert!(dist_to_last_seen(&arena) <= arrive_m, "stopped within {arrive_m} m ({} m)", dist_to_last_seen(&arena));
        for _ in 0..remaining {
            arena.step_tick();
            assert!(arena.sim.mobs.get(mob).expect("mob").target().is_some(), "still remembers while standing");
            let pos = arena.sim.actors.get(mob).expect("mob").state.position;
            let moved = stand_pos.to(&pos);
            assert_eq!(moved, [0.0, 0.0, 0.0], "hunter moved while standing at last_seen: {moved:?}");
        }

        // One more unseen tick reaches give_up_ticks and forgets the target.
        arena.step_tick();
        assert!(arena.sim.mobs.get(mob).expect("mob").target().is_none(), "forgot target after give_up_s");
    }

    #[test]
    fn hunt_drops_target_on_despawn_and_when_another_actor_takes_its_slot() {
        let mut arena = Arena::open();
        // Keeps the mob's ground held, out of its 12 m sight, on a patch of floor so that it does not fall away.
        let anchor = arena.add_player(0, 13.0, 0.0);
        arena.sim.actors.get_mut(anchor).expect("anchor").state = arena.standing_past_the_floor_at(13.0, 0.0);
        let p1 = arena.add_player(1, 4.0, 0.0);
        arena.settle();
        let mob = arena.add_hunter(0.0, 0.0);
        arena.step_to_look(p1);
        assert_eq!(arena.target_of(mob), Some(p1));

        // Despawn p1: target is dropped on the next tick.
        arena.sim.actors.despawn(p1);
        arena.sim.clients[1].actor = None;
        arena.step_tick();
        assert_eq!(arena.target_of(mob), None, "dropped on despawn");

        // Spawn a new player in the same slot, acquire it, then replace it out of sight.
        arena.wait_out_the_hold();
        let p1_new = arena.add_player(1, 4.0, 0.0);
        assert_eq!(p1_new.id, p1.id);
        arena.step_to_look(p1_new);
        assert_eq!(arena.target_of(mob), Some(p1_new));
        arena.sim.actors.despawn(p1_new);
        arena.wait_out_the_hold();
        let p1_third = arena.add_player(1, 15.0, 0.0);
        assert_eq!(p1_third.id, p1.id);
        arena.step_tick();
        assert_eq!(arena.target_of(mob), None, "dropped when another actor took the slot");
    }

    /// The wire tells 32 incarnations apart; a slot's occupant 32 spawns on is the one the wire
    /// cannot tell from the first, and a hunt target kept past its player still reaches nobody.
    #[test]
    fn a_stale_hunt_target_reaches_no_new_occupant_of_its_slot_past_the_wire_s_incarnations() {
        let mut arena = Arena::open();
        let _anchor = arena.add_player(0, 15.0, 0.0); // keeps residency held, out of 12 m sight
        let seen = arena.add_player(1, 4.0, 0.0);
        arena.settle();
        let mob = arena.add_hunter(0.0, 0.0);
        arena.step_to_look(seen);
        assert_eq!(arena.target_of(mob), Some(seen));

        let mut stranger = seen;
        for _ in 0..INCARNATIONS {
            assert!(arena.sim.actors.despawn(stranger));
            arena.wait_out_the_hold();
            stranger = arena.add_player(1, 15.0, 0.0);
        }
        assert_eq!((stranger.id, stranger.incarnation()), (seen.id, seen.incarnation()), "told as the same actor");
        arena.step_tick();
        assert_eq!(arena.target_of(mob), None, "the hunter holds no stranger for the player it saw");
    }

    #[test]
    fn hunt_reacquires_target_before_and_after_giving_up() {
        let mut arena = Arena::open();
        let p0 = arena.add_player(0, 4.0, 0.0);
        arena.settle();
        let mob = arena.add_hunter(0.0, 0.0);
        arena.step_to_look(p0);
        let give_up = arena.sim.mobs.get(mob).expect("mob").hunt.expect("it hunts").give_up_ticks;

        // Lose sight for half of give_up, then return into sight: ticks_unseen resets to 0.
        arena.sim.actors.get_mut(p0).expect("p0").state = arena.standing_past_the_floor_at(15.0, 0.0);
        for _ in 0..give_up / 2 {
            arena.step_tick();
        }
        assert!(arena.sim.mobs.get(mob).expect("mob").target().expect("still tracking").ticks_unseen > 0);
        arena.sim.actors.get_mut(p0).expect("p0").state = arena.standing_at(4.0, 0.0);
        arena.step_to_look(p0);
        assert_eq!(arena.sim.mobs.get(mob).expect("mob").target().expect("reacquired").ticks_unseen, 0);

        // Lose sight past give_up, then return into sight: reacquired cleanly. Off to the side, as the
        // mob walks toward where it last saw the player and would see it again straight past there.
        arena.sim.actors.get_mut(p0).expect("p0").state = arena.standing_past_the_floor_at(0.0, 15.0);
        arena.step_to_look(p0);
        for _ in 0..give_up - 1 {
            arena.step_tick();
        }
        assert!(arena.sim.mobs.get(mob).expect("mob").target().is_none());
        arena.sim.actors.get_mut(p0).expect("p0").state = arena.standing_at(4.0, 0.0);
        arena.step_to_look(p0);
        assert_eq!(arena.target_of(mob), Some(p0), "reacquired after give_up");
    }

    /// A mob is told chasing while it holds a target, seen or walked to where it was last seen, and not before it
    /// has one or once it has given up; a player is never told so.
    #[test]
    fn a_hunter_is_chasing_while_it_holds_a_target() {
        let mut arena = Arena::open();
        let p0 = arena.add_player(0, 4.0, 0.0);
        arena.settle();
        let mob = arena.add_hunter(0.0, 0.0);
        let chasing = |arena: &Arena, id| arena.sim.actors.get(id).expect("actor").chasing;
        assert!(!chasing(&arena, mob), "no target before its first tick");
        arena.step_to_look(p0);
        assert!(chasing(&arena, mob), "a target in sight");
        let give_up = arena.sim.mobs.get(mob).expect("mob").hunt.expect("it hunts").give_up_ticks;
        // Off to the side, as the mob would see the player again straight past where it goes.
        arena.sim.actors.get_mut(p0).expect("p0").state = arena.standing_past_the_floor_at(0.0, 15.0);
        arena.step_to_look(p0);
        for _ in 0..give_up - 2 {
            arena.step_tick();
            assert!(chasing(&arena, mob), "still after where it was last seen");
        }
        arena.step_tick();
        assert!(arena.sim.mobs.get(mob).expect("mob").target().is_none());
        assert!(!chasing(&arena, mob), "given up");
        assert!(!chasing(&arena, p0), "a player never chases");
    }

    #[test]
    fn hunt_stops_at_reach_and_does_nothing_more() {
        let mut arena = Arena::open();
        let kind = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
        let reach = arena.shared.options.habitus_table.of(kind).expect("habitus").reach;
        let p0 = arena.add_player(0, reach * 0.6, 0.0);
        arena.settle();
        let mob = arena.add_hunter(0.0, 0.0);
        let initial_pos = arena.sim.actors.get(mob).expect("mob").state.position;
        arena.step_to_look(p0);
        let before = arena.stats().mobs_hunting;
        for _ in 0..30 {
            arena.step_tick();
        }
        assert_eq!(arena.stats().mobs_hunting - before, 30, "the mob holds its target on every tick");
        assert_eq!(arena.target_of(mob), Some(p0), "seen");
        let final_state = arena.sim.actors.get(mob).expect("mob").state;
        assert_eq!(final_state.position, initial_pos, "mob stops at reach and does not advance");
        assert_eq!(final_state.velocity, [0.0; 3]);
    }

    #[test]
    fn a_mob_far_from_every_player_stands_counted_apart_from_those_that_wait() {
        let mut arena = Arena::open();
        let _p0 = arena.add_player(0, 0.0, 0.0);
        arena.settle();
        let mob = arena.add_hunter(200.0, 0.0); // far outside sim_reach
        let [x, y, z] = arena.sim.actors.get(mob).expect("mob").state.position.voxel();
        // Ground under it: one that nothing bears falls, and a faller is counted by neither.
        let _ = arena.sim.edit(VoxelPos::new(x, y - 1, z), block("stone"), &arena.shared);
        let before = arena.stats();
        for _ in 0..5 {
            arena.step_tick();
        }
        let after = arena.stats();
        assert_eq!(after.mobs_unwanted - before.mobs_unwanted, 5);
        assert_eq!(after.mobs_waiting - before.mobs_waiting, 0, "not one of those that wait for their ground");
        assert_eq!(after.steps_stalled - before.steps_stalled, 0, "counted apart from players' stalls");
        let diff = after.hunt.since(before.hunt);
        assert_eq!((diff.hunt_ticks, diff.perception_lights), (5, 0));
    }

    #[test]
    fn hunt_lights_each_target_once_a_turn_for_multiple_mobs() {
        // The two players are lit on different ticks only at an interval of two at least.
        let mut arena = Arena::open_with(|options| options.content.world.look_every_ticks = 4);
        let every = arena.look_every();
        let _p0 = arena.add_player(0, 3.0, 0.0);
        let _p1 = arena.add_player(1, -3.0, 0.0);
        arena.settle();
        let _m0 = arena.add_hunter(0.0, 0.0);
        let _m1 = arena.add_hunter(0.0, 1.0);
        let _m2 = arena.add_hunter(0.0, -1.0);
        let before = arena.stats();
        for _ in 0..2 * every {
            let lit = arena.stats().hunt.perception_lights;
            arena.step_tick();
            assert!(arena.stats().hunt.perception_lights - lit <= 1, "two ids in two phases, three mobs");
        }
        let after = arena.stats();
        let diff = after.hunt.since(before.hunt);
        assert_eq!(diff.hunt_ticks, 2 * every);
        assert_eq!(diff.perception_lights, 4, "2 players, each lit twice in two turns across 3 mobs");
        assert_eq!(
            (
                after.world_light_floods - before.world_light_floods,
                after.world_light_reuses - before.world_light_reuses
            ),
            (2, 2),
            "each standing player's world is flooded once, and kept after"
        );
    }

    /// A hunter's hold on a player who stands still, the player's body, and the light the hunter
    /// has kept of it over three ticks, which is the light a fresh flood gives.
    struct Stood {
        arena: Arena,
        player: ActorHandle,
        body: Body,
    }

    impl Stood {
        fn new() -> Self {
            let mut arena = Arena::open();
            let player = arena.add_player(0, 3.0, 0.0);
            arena.settle();
            arena.add_hunter(0.0, 0.0);
            let habitus = arena.shared.options.habitus_table.player();
            let position = arena.sim.actors.get(player).expect("player").state.position;
            let body = Body::of_actor(habitus, &position).expect("fits");
            let mut stood = Self { arena, player, body };
            for _ in 0..3 {
                stood.step();
                assert_eq!(stood.kept(), stood.fresh(), "the light of a target that has not moved");
            }
            stood
        }

        /// The voxel column of the body's first voxel.
        fn column(&self) -> (i32, i32) {
            (self.body.low.x, self.body.low.z)
        }

        /// Steps through the target's next look, which is when its light is made.
        fn step(&mut self) {
            self.arena.step_to_look(self.player);
        }

        /// The light the hunter holds of the target.
        fn kept(&mut self) -> BodyLight {
            self.arena.sim.light_cache.slot(self.player.id).light
        }

        /// The light a flood of the world as it is now gives the body.
        fn fresh(&self) -> BodyLight {
            let (mut actor_box, mut light) = (ActorBox::new(), BodyLight::default());
            let (mut points, mut beams) = ([(VoxelPos::new(0, 0, 0), 0); 16], Vec::new());
            let (tick, body) = (self.arena.tick, self.body);
            assert!(self.arena.sim.compute_body_light(
                &self.arena.shared,
                tick,
                body,
                &mut actor_box,
                &mut light,
                &mut points,
                &mut beams
            ));
            light
        }

        fn edit(&mut self, at: VoxelPos, name: &str) {
            self.arena.sim.edit(at, block(name), &self.arena.shared).expect("an edit of the world");
        }

        /// The effective tops of the body's column.
        fn tops(&self) -> mork_core::world::light::ColumnTops {
            let (x, z) = self.column();
            let mut tops = [0; mork_core::world::coords::AREA];
            let column = VoxelPos::new(x, 0, z).chunk().column();
            assert!(self.arena.sim.residency.column_tops(column, &self.arena.sim.sky, &mut tops));
            tops
        }

        /// That the light the hunter keeps after an edit is the light a fresh flood gives, which is
        /// not the light it kept before.
        fn assert_relit_by(&mut self, edit: impl FnOnce(&mut Self), what: &str) {
            let before = self.kept();
            edit(self);
            self.step();
            let kept = self.kept();
            assert_eq!(kept, self.fresh(), "{what}: kept as a flood of the world as it is");
            assert_ne!(kept, before, "{what}: the edit changed the light the body has");
        }
    }

    #[test]
    fn a_roof_over_a_still_target_in_a_held_chunk_is_seen_in_its_light() {
        let mut stood = Stood::new();
        let (cx, cz) = stood.arena.centre;
        let floor_y = stood.arena.floor_y;
        stood.assert_relit_by(
            |stood| {
                for dz in -2..=2 {
                    for dx in 1..=5 {
                        stood.edit(VoxelPos::new(cx + dx * 2, floor_y + 5, cz + dz), "stone");
                    }
                }
            },
            "a roof",
        );
    }

    #[test]
    fn an_edit_far_above_the_held_chunks_that_only_moves_a_top_is_seen_in_a_still_targets_light() {
        let mut stood = Stood::new();
        let (x, z) = stood.column();
        let far = VoxelPos::new(x, 600, z);
        assert!(stood.arena.sim.residency.chunk(far.chunk()).is_none(), "the chunk is not held");
        let tops = stood.tops();
        stood.assert_relit_by(|stood| stood.edit(far, "stone"), "a block far above");
        assert_ne!(stood.tops(), tops, "the edit moved the column's top");
    }

    #[test]
    fn an_edit_in_a_held_chunk_that_moves_no_top_is_seen_in_a_still_targets_light() {
        let mut stood = Stood::new();
        let (x, z) = stood.column();
        let beside = VoxelPos::new(x + 1, stood.arena.floor_y + 1, z);
        let tops = stood.tops();
        stood.assert_relit_by(|stood| stood.edit(beside, "lamp"), "a lamp beside the body");
        assert_eq!(stood.tops(), tops, "the edit moved no top");
    }

    #[test]
    fn hunt_is_deterministic_across_two_runs_from_the_same_start() {
        let run = || {
            let mut arena = Arena::open();
            let _p0 = arena.add_player(0, 6.0, 2.0);
            arena.settle();
            let mob = arena.add_hunter(0.0, 0.0);
            let mut trace = Vec::new();
            for _ in 0..60 {
                arena.step_tick();
                trace.push(arena.sim.actors.get(mob).expect("mob").state);
            }
            trace
        };
        assert_eq!(run(), run(), "two runs from the same start step identically");
    }

    #[test]
    fn hunt_counters_count_ticks_lights_wrap_and_unavailable_apart() {
        let mut arena = Arena::open();
        let p0 = arena.add_player(0, 15.0, 0.0); // out of 12 m sight
        arena.settle();

        // No mob in table: adds nothing to hunt_ticks or perception_lights.
        let before = arena.stats().hunt;
        arena.step_tick();
        assert_eq!(arena.stats().hunt.since(before), HuntWord { hunt_ticks: 0, perception_lights: 0 });

        // Mob with no target in range: adds 1 to hunt_ticks, 0 to perception_lights.
        let _mob = arena.add_hunter(0.0, 0.0);
        let before = arena.stats().hunt;
        arena.step_tick();
        assert_eq!(arena.stats().hunt.since(before), HuntWord { hunt_ticks: 1, perception_lights: 0 });

        // Independent 32-bit wrapping of hunt_ticks and perception_lights.
        arena.sim.actors.get_mut(p0).expect("p0").state = arena.standing_at(3.0, 0.0);
        arena.settle();
        // Each counter wraps alone on a tick with a look, and the other keeps its remainder.
        for (hunt_ticks, perception_lights) in [(u32::MAX, 5), (5, u32::MAX)] {
            arena.run_until_look(p0, Arena::step_tick);
            (arena.sim.hunt_ticks, arena.sim.perception_lights) = (hunt_ticks, perception_lights);
            arena.shared.stats.publish_hunt(HuntWord { hunt_ticks, perception_lights });
            let before = arena.stats().hunt;
            arena.step_tick();
            let after = arena.stats().hunt;
            assert_eq!(
                after,
                HuntWord {
                    hunt_ticks: hunt_ticks.wrapping_add(1),
                    perception_lights: perception_lights.wrapping_add(1)
                }
            );
            assert_eq!(after.since(before), HuntWord { hunt_ticks: 1, perception_lights: 1 });
        }

        // Unavailable target: adds 1 to hunt_ticks, 0 to perception_lights, and counts perception_unavailable.
        let options = test_options(|content| {
            content.world.chunk_loads_per_tick = 8;
            content.world.load_ticks = 1;
        });
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let p_state =
            spawn_state(&options.content.players, options.habitus_table.player(), 0, &sim.store, &options.blocks)
                .expect("spawn");
        let p_id = sim.actors.spawn(Actor::new(options.habitus_table.player_kind(), p_state)).expect("room");
        (sim.clients[0].seat, sim.clients[0].actor) = (Seat::Occupied, Some(p_id));
        let kind = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
        let m_id = sim.actors.spawn(Actor::new(kind, p_state)).expect("room");
        sim.mobs.insert(
            m_id,
            crate::mobs::Mob::new(
                options.sight_table.spec(kind).copied(),
                options.hunt_table.of(kind),
                options.content.tick_hz,
                None,
                None,
                sim.ran,
            ),
        );
        // Load just enough ticks that the mob's box is held, while columns are still pending (not settled).
        let seed = options.content.world.terrain_seed;
        let mut tick = 0u64;
        let mut saw_unavailable = false;
        while !sim.residency.is_settled() {
            assert!(tick < MAX_SETTLE_TICKS, "residency did not settle within {MAX_SETTLE_TICKS} ticks");
            let before_s = shared.stats.snapshot(MorkLinkStats::default(), Vec::new());
            tick += 1;
            sim.run_tick(&shared, tick);
            while shared.lanes[0].outbox.pop().is_some() {}
            while let Some(Job::Load { slot }) = shared.jobs.take() {
                shared.loads.build(slot as usize, &mut Generator::new(), test_worldgen(), seed, &options.blocks);
            }
            let after_s = shared.stats.snapshot(MorkLinkStats::default(), Vec::new());
            if after_s.perception_unavailable > before_s.perception_unavailable {
                let diff = after_s.hunt.since(before_s.hunt);
                assert_eq!((diff.hunt_ticks, diff.perception_lights), (1, 0));
                saw_unavailable = true;
                break;
            }
        }
        assert!(saw_unavailable, "encountered an unavailable perception tick while columns were pending");
    }

    #[test]
    fn desk_spawn_checks_errors_and_shares_room_with_content_spawns() {
        let options = test_options(|content| {
            content.capacity.players = 2;
            content.capacity.actors = 4; // mob_room = 2
        });
        let hunter = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
        let content_spawn = mork_core::content::MobSpawn {
            kind: hunter,
            x: options.content.players.spawn_x,
            z: options.content.players.spawn_z,
            heading_deg: 90.0,
        };
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[content_spawn]);
        assert_eq!(sim.mobs.count(), 1, "content spawn took 1 of 2 mob slots");

        // Typed errors: unknown kind, the players' kind, column outside world.
        assert_eq!(sim.spawn_mob(&shared, 250, 0, 0, 0.0), Err(SpawnMobError::UnknownKind));
        assert_eq!(
            sim.spawn_mob(&shared, options.habitus_table.player_kind(), 0, 0, 0.0),
            Err(SpawnMobError::PlayersKind)
        );
        assert!(matches!(sim.spawn_mob(&shared, hunter, i32::MAX, 0, 0.0), Err(SpawnMobError::NoPlace(_))));

        // Desk spawn takes the second and last mob slot; a third fails with NoRoom before searching.
        let spawned = sim
            .spawn_mob(&shared, hunter, options.content.players.spawn_x + 4, options.content.players.spawn_z, 0.0)
            .expect("second mob fits");
        assert_eq!(sim.mobs.count(), 2);
        assert_eq!(
            Some(spawned.position),
            sim.actors.get(spawned.handle).map(|actor| actor.state.position),
            "the spawn says where the mob stands"
        );
        assert_eq!(
            sim.spawn_mob(&shared, hunter, options.content.players.spawn_x + 8, options.content.players.spawn_z, 0.0),
            Err(SpawnMobError::NoRoom)
        );
        assert_eq!(sim.despawn_mob(spawned.handle), Ok(()));
        assert_eq!(sim.mobs.count(), 1);
    }

    #[test]
    fn a_restart_restores_movement_and_never_replaces_removed_mobs() {
        use crate::storage::{Cut, Room, Seeds, WorldFile};
        use mork_test_support::{Scratch, thread_allocations};
        let folder = Scratch::new("saved-mobs");
        let options = test_options(|content| {
            content.capacity.players = 2;
            content.capacity.actors = 4;
        });
        let kind = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
        let (x, z) = (options.content.players.spawn_x, options.content.players.spawn_z);
        let first = mork_core::content::MobSpawn { kind, x, z, heading_deg: 90.0 };
        let spawns = [first, mork_core::content::MobSpawn { x: x + 4, ..first }];
        let open = || {
            let room = Room::new(
                &options.content,
                options.spawn_kit.slots(),
                options.herd_table.any(),
                options.worldgen.is_faceted(),
            );
            let (file, store, plants) = WorldFile::open(folder.path(), test_shared(), room, || Seeds {
                terrain: options.content.world.terrain_seed,
                secret: options.secret_seed,
            })
            .expect("open");
            let block =
                Block::from_world(&options, &[], &spawns, &[], store, plants, (!file.created).then_some(&file.image))
                    .expect("restore");
            (file, block)
        };
        let (mut file, Block { shared, mut sim, .. }) = open();
        let [first, second] = [0, 1].map(|id| sim.actors.occupant(id).expect("spawned from content").0);
        let actor = sim.actors.get_mut(first).expect("first");
        actor.state.position = actor.state.position.moved([0.25, 1.0, -0.5]).expect("move");
        actor.state.velocity = [0.5, 1.25, -2.0];
        actor.state.grounded = false;
        actor.state.pitch = -123;
        sim.despawn_mob(second).expect("remove");
        sim.spawn_mob(&shared, kind, x + 8, z, 45.0).expect("desk addition");
        let population = |sim: &Sim| sim.actors.iter().map(|(_, actor)| (actor.kind, actor.state)).collect::<Vec<_>>();
        for count in [2, 0] {
            let expected = population(&sim);
            let before = thread_allocations();
            sim.capture(&mut file, 0, Cut::default());
            assert_eq!(thread_allocations(), before);
            file.publish().expect("save");
            drop(file);
            let (loaded, block) = open();
            file = loaded;
            sim = block.sim;
            assert_eq!(sim.mobs.count(), count);
            assert_eq!(population(&sim), expected);
            for id in 0..u16::try_from(count).expect("few") {
                sim.despawn_mob(sim.actors.occupant(id).expect("live").0).expect("remove");
            }
        }
    }

    #[test]
    fn a_restored_velocity_is_held_to_what_the_retuned_kind_reaches() {
        use crate::storage::{Cut, Room, Seeds, WorldFile};
        use mork_test_support::Scratch;
        let folder = Scratch::new("retuned-mobs");
        let mut options = test_options(|content| {
            content.capacity.players = 2;
            content.capacity.actors = 6;
        });
        let kind = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
        let (x, z) = (options.content.players.spawn_x, options.content.players.spawn_z);
        let spawns = [0, 4, 8].map(|east| mork_core::content::MobSpawn { kind, x: x + east, z, heading_deg: 90.0 });
        let open = |options: &crate::ServerOptions| {
            let room = Room::new(
                &options.content,
                options.spawn_kit.slots(),
                options.herd_table.any(),
                options.worldgen.is_faceted(),
            );
            let (file, store, plants) = WorldFile::open(folder.path(), test_shared(), room, || Seeds {
                terrain: options.content.world.terrain_seed,
                secret: options.secret_seed,
            })
            .expect("open");
            let block =
                Block::from_world(options, &[], &spawns, &[], store, plants, (!file.created).then_some(&file.image))
                    .expect("restore");
            (file, block)
        };
        let (mut file, Block { mut sim, .. }) = open(&options);
        // Past the retuned speeds one way, the other way, and within them: a flier's descent, faster than its fall.
        let saved = [[60.0, 60.0, -60.0], [-60.0, -60.0, 60.0], [0.5, -2.5, -0.0]];
        for (id, velocity) in (0..).zip(saved) {
            let handle = sim.actors.occupant(id).expect("spawned from content").0;
            let state = &mut sim.actors.get_mut(handle).expect("mob").state;
            (state.mode, state.velocity) = (MorkMovementMode::Fly, velocity);
        }
        sim.capture(&mut file, 0, Cut::default());
        file.publish().expect("save");
        drop(file);

        customize_hunter(&mut options, |hunter| {
            hunter.habitus.walk_speed = 1.0;
            hunter.habitus.jump_speed = 2.0;
            hunter.habitus.terminal_speed = 1.5;
            hunter.habitus.flight =
                mork_core::content::MorkFlight { able: 1, speed: 1.0, climb_speed: 3.0, acceleration: 10.0 };
            hunter.habitus.fly_through = mork_core::content::MorkFlight::default();
        });
        let (_file, Block { sim, .. }) = open(&options);
        let bits = sim.actors.iter().map(|(_, actor)| actor.state.velocity.map(f32::to_bits)).collect::<Vec<_>>();
        let held = [[1.0, 3.0, -1.0], [-1.0, -3.0, 1.0], saved[2]];
        assert_eq!(bits, held.map(|velocity| velocity.map(f32::to_bits)));
    }

    #[test]
    fn desk_despawn_refuses_player_free_slot_and_stale_handle() {
        let mut arena = Arena::open();
        let p0 = arena.add_player(0, 0.0, 0.0);
        let hunter = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
        let spawned = arena.sim.spawn_mob(&arena.shared, hunter, arena.centre.0, arena.centre.1, 0.0).expect("spawn");
        let handle = spawned.handle;

        assert_eq!(arena.sim.despawn_mob(ActorHandle { id: 999, generation: 1 }), Err(DespawnMobError::NotFound));
        assert_eq!(arena.sim.despawn_mob(ActorHandle { id: 10, generation: 1 }), Err(DespawnMobError::NotFound));
        assert_eq!(arena.sim.despawn_mob(p0), Err(DespawnMobError::NotAMob));
        assert_eq!(
            arena.sim.despawn_mob(ActorHandle { generation: handle.generation + 1, ..handle }),
            Err(DespawnMobError::StaleHandle)
        );
        assert_eq!(arena.sim.despawn_mob(handle), Ok(()));
        assert_eq!(arena.sim.despawn_mob(handle), Err(DespawnMobError::NotFound));
    }

    /// A handle kept past its mob, when the slot has since held as many mobs as the wire tells
    /// apart, still reaches no mob: the new one in the slot is another's, though clients are told
    /// it as the same.
    #[test]
    fn desk_despawn_by_a_stale_handle_removes_no_new_occupant_past_the_wire_s_incarnations() {
        let mut arena = Arena::open();
        let hunter = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
        let (x, z) = arena.centre;
        let stale = arena.sim.spawn_mob(&arena.shared, hunter, x, z, 0.0).expect("spawn").handle;
        let mut current = stale;
        for _ in 0..INCARNATIONS {
            assert_eq!(arena.sim.despawn_mob(current), Ok(()));
            arena.wait_out_the_hold();
            current = arena.sim.spawn_mob(&arena.shared, hunter, x, z, 0.0).expect("spawn").handle;
        }
        assert_eq!((current.id, current.incarnation()), (stale.id, stale.incarnation()), "told as the same mob");
        assert_eq!(arena.sim.despawn_mob(stale), Err(DespawnMobError::StaleHandle));
        assert!(arena.sim.mobs.get(current).is_some(), "the slot's mob stays");
        assert_eq!(arena.sim.despawn_mob(current), Ok(()));
    }

    #[test]
    #[allow(clippy::too_many_lines)] // exercises every perception verdict and error case in one arena
    fn desk_perception_read_reports_every_verdict_and_error() {
        // Use a dark sky (level 0) so we can test Dark (0 lit), Dark (candle too far), Hidden, and Seen.
        let mut options = test_options(|content| content.players.spawn_spacing_voxels = 0);
        // A read between two looks, which answers for the one before it, takes an interval of two at least.
        options.content.world.look_every_ticks = 4;
        options.day = mork_core::world::day::Day::new(
            1,
            0,
            &[
                mork_core::world::day::Phase {
                    at_ms: 0,
                    sky_level: 0,
                    sky_floor: 0,
                    sky_colour: [0, 0, 0],
                    light_colour: [255, 255, 255],
                },
                mork_core::world::day::Phase {
                    at_ms: 43_200_000,
                    sky_level: 0,
                    sky_floor: 0,
                    sky_colour: [0, 0, 0],
                    light_colour: [255, 255, 255],
                },
            ],
        );
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let seed = options.content.world.terrain_seed;
        let (cx, cz) = (options.content.players.spawn_x, options.content.players.spawn_z);
        let floor_y = 64;
        for dz in -16..=16 {
            for dx in -16..=16 {
                let _ = sim.edit(VoxelPos::new(cx + dx, floor_y, cz + dz), block("stone"), &shared);
                for dy in 1..=6 {
                    let _ = sim.edit(VoxelPos::new(cx + dx, floor_y + dy, cz + dz), AIR, &shared);
                }
            }
        }
        let standing = |dx: f32, dz: f32| {
            let pos = MorkPosition::of_voxel_centre([cx, floor_y + 1, cz])
                .moved([dx, 1e-3 - mork_core::world::coords::VOXEL_METRES / 2.0, dz])
                .expect("in world");
            ActorState { position: pos, grounded: true, ..ActorState::default() }
        };
        let p_handle =
            sim.actors.spawn(Actor::new(options.habitus_table.player_kind(), standing(4.0, 0.0))).expect("room");
        (sim.clients[0].seat, sim.clients[0].actor) = (Seat::Occupied, Some(p_handle));

        let hunter = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
        let m_handle = sim.actors.spawn(Actor::new(hunter, standing(0.0, 0.0))).expect("room");
        let (sight, hunt) = (options.sight_table.spec(hunter).copied(), options.hunt_table.of(hunter));
        sim.mobs.insert(m_handle, Mob::new(sight, hunt, options.content.tick_hz, None, None, sim.ran));
        let nobody = |id| ActorHandle { id, generation: 1 };

        // Before any tick: NotEvaluated, plus NoSuchMob / NoSuchTarget checks.
        assert_eq!(sim.perception(nobody(999), p_handle).state, PerceptionState::NoSuchMob);
        assert_eq!(sim.perception(nobody(10), p_handle).state, PerceptionState::NoSuchMob);
        assert_eq!(sim.perception(p_handle, p_handle).state, PerceptionState::NoSuchMob);
        assert_eq!(sim.perception(m_handle, nobody(999)).state, PerceptionState::NoSuchTarget);
        assert_eq!(sim.perception(m_handle, nobody(10)).state, PerceptionState::NoSuchTarget);
        assert_eq!(sim.perception(m_handle, p_handle).state, PerceptionState::NotEvaluated);

        let mut tick = 0u64;
        let step_tick = |sim: &mut Sim, tick: &mut u64| {
            *tick += 1;
            sim.run_tick(&shared, *tick);
            while shared.lanes[0].outbox.pop().is_some() {}
            while let Some(Job::Load { slot }) = shared.jobs.take() {
                shared.loads.build(slot as usize, &mut Generator::new(), test_worldgen(), seed, &options.blocks);
            }
        };

        // Steps through the player's next look, which the read answers.
        let step_to_look = |sim: &mut Sim, tick: &mut u64| {
            let every = options.content.world.look_every_ticks;
            let looked = (0..every).any(|_| {
                let looks = looked_at(sim.ran, p_handle.id, every);
                step_tick(sim, tick);
                looks
            });
            assert!(looked, "no tick of {every} looked at the player");
        };

        // Settle residency, catching an Unavailable verdict along the way.
        let mut saw_unavailable = false;
        let settle_start = tick;
        while !sim.residency.is_settled() {
            assert!(tick - settle_start < MAX_SETTLE_TICKS, "residency did not settle within {MAX_SETTLE_TICKS} ticks");
            step_tick(&mut sim, &mut tick);
            if matches!(
                sim.perception(m_handle, p_handle).state,
                PerceptionState::Evaluated { verdict: Verdict::Unavailable, lit_voxels: 0, .. }
            ) {
                saw_unavailable = true;
            }
        }
        assert!(saw_unavailable, "observed Unavailable verdict before columns settled");

        // 1. Dark with 0 lit voxels (empty hand, dark sky).
        sim.actors.get_mut(p_handle).expect("p").wielded = 0;
        sim.actors.get_mut(p_handle).expect("p").state = standing(4.0, 0.0);
        sim.actors.get_mut(m_handle).expect("m").state = standing(0.0, 0.0);
        step_to_look(&mut sim, &mut tick);
        assert_eq!(
            sim.perception(m_handle, p_handle),
            PerceptionReply {
                tick,
                state: PerceptionState::Evaluated { look: tick, verdict: Verdict::Dark, lit_voxels: 0 }
            }
        );

        // 2. Dark with lit_voxels > 0: candle carrier beyond candle's range (~5.5 m) but within 12 m.
        let candle = test_shared().items().item_number("mork.test:candle").expect("candle");
        sim.actors.get_mut(p_handle).expect("p").wielded = candle;
        sim.actors.get_mut(p_handle).expect("p").state = standing(8.0, 0.0);
        step_tick(&mut sim, &mut tick);
        let settle_start = tick;
        while !sim.residency.is_settled() {
            assert!(
                tick - settle_start < MAX_SETTLE_TICKS,
                "residency did not settle after candle move within {MAX_SETTLE_TICKS} ticks"
            );
            step_tick(&mut sim, &mut tick);
        }
        step_to_look(&mut sim, &mut tick);
        match sim.perception(m_handle, p_handle) {
            PerceptionReply {
                tick: t,
                state: PerceptionState::Evaluated { look, verdict: Verdict::Dark, lit_voxels },
            } => {
                assert_eq!((t, look), (tick, tick));
                assert!(lit_voxels > 0, "candle lights body voxels even when too far");
            }
            other => panic!("expected Dark with lit_voxels > 0, got {other:?}"),
        }

        // 3. Seen with glowstick within glowstick's range.
        let glowstick = test_shared().items().item_number("mork.test:glowstick").expect("glowstick");
        sim.actors.get_mut(p_handle).expect("p").wielded = glowstick;
        sim.actors.get_mut(p_handle).expect("p").state = standing(5.0, 0.0);
        step_tick(&mut sim, &mut tick);
        let settle_start = tick;
        while !sim.residency.is_settled() {
            assert!(
                tick - settle_start < MAX_SETTLE_TICKS,
                "residency did not settle after glowstick move within {MAX_SETTLE_TICKS} ticks"
            );
            step_tick(&mut sim, &mut tick);
        }
        step_to_look(&mut sim, &mut tick);
        match sim.perception(m_handle, p_handle) {
            PerceptionReply {
                tick: t,
                state: PerceptionState::Evaluated { look, verdict: Verdict::Seen, lit_voxels },
            } => {
                assert_eq!((t, look), (tick, tick));
                assert!(lit_voxels > 0);
            }
            other => panic!("expected Seen, got {other:?}"),
        }

        // 4. Hidden behind an opaque wall between mob and player.
        sim.actors.get_mut(m_handle).expect("m").state = standing(0.0, 0.0);
        sim.actors.get_mut(p_handle).expect("p").state = standing(5.0, 0.0);
        for dy in 1..=6 {
            for dz in -4..=4 {
                let _ = sim.edit(VoxelPos::new(cx + 5, floor_y + dy, cz + dz), block("stone"), &shared);
            }
        }
        step_to_look(&mut sim, &mut tick);
        match sim.perception(m_handle, p_handle) {
            PerceptionReply {
                tick: t,
                state: PerceptionState::Evaluated { look, verdict: Verdict::Hidden, lit_voxels },
            } => {
                assert_eq!((t, look), (tick, tick));
                assert!(lit_voxels > 0);
            }
            other => panic!("expected Hidden, got {other:?}"),
        }

        // 5. OutOfSight beyond 12 m.
        sim.actors.get_mut(p_handle).expect("p").state = standing(15.0, 0.0);
        step_to_look(&mut sim, &mut tick);
        assert_eq!(
            sim.perception(m_handle, p_handle),
            PerceptionReply {
                tick,
                state: PerceptionState::Evaluated { look: tick, verdict: Verdict::OutOfSight, lit_voxels: 0 }
            }
        );

        // Between looks the answer is the last look's, beside the last completed tick.
        let looked = tick;
        step_tick(&mut sim, &mut tick);
        assert_eq!(
            sim.perception(m_handle, p_handle),
            PerceptionReply {
                tick,
                state: PerceptionState::Evaluated { look: looked, verdict: Verdict::OutOfSight, lit_voxels: 0 }
            }
        );

        // 6. Stale handles after slot reuse report NoSuchMob / NoSuchTarget.
        let after_the_hold = tick + u64::from(options.content.expiry_ticks()) + 1;
        sim.despawn_mob(m_handle).expect("despawn");
        sim.actors.begin_tick(after_the_hold);
        let m_reused = sim.spawn_mob(&shared, hunter, cx, cz, 0.0).expect("respawn");
        assert_eq!(m_reused.handle.id, m_handle.id);
        assert_ne!(m_reused.handle, m_handle);
        assert_eq!(sim.perception(m_handle, p_handle).state, PerceptionState::NoSuchMob);
        assert_eq!(sim.perception(m_reused.handle, p_handle).state, PerceptionState::NotEvaluated);

        sim.actors.despawn(p_handle);
        sim.actors.begin_tick(after_the_hold + u64::from(options.content.expiry_ticks()) + 1);
        let p_reused =
            sim.actors.spawn(Actor::new(options.habitus_table.player_kind(), standing(4.0, 0.0))).expect("re");
        assert_eq!(p_reused.id, p_handle.id);
        assert_eq!(sim.perception(m_reused.handle, p_handle).state, PerceptionState::NoSuchTarget);
    }

    #[test]
    fn desk_prearranged_batch_serves_spawns_and_removal_spawn_pairs_in_one_tick() {
        let options = test_options(|content| {
            content.capacity.players = 8;
            content.capacity.actors = 16; // mob_room = 8
            content.capacity.operator_requests = 32;
            // 16 spawns at 2 and 8 despawns at 1 fill the tick's budget exactly.
            content.world.desk_spawn_weight = 2;
            content.world.desk_requests_per_tick = 16 * 2 + 8;
        });
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let hunter = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
        let (x, z) = (options.content.players.spawn_x, options.content.players.spawn_z);

        // Prearranged batch of 24 requests: 8 spawns (slots 0..8, generation 1), then 8 (despawn,
        // spawn) pairs whose handles follow from the first slot free of its hold: the slot just
        // despawned is held, so each spawn takes the next of the table's free slots 8..16.
        let mut batch = Vec::with_capacity(24);
        for _ in 0..8 {
            batch.push(Request::SpawnMob { kind: hunter, x, z, heading_deg: 0.0 });
        }
        for slot in 0u16..8 {
            batch.push(Request::DespawnMob { handle: ActorHandle { id: slot, generation: 1 } });
            batch.push(Request::SpawnMob { kind: hunter, x, z, heading_deg: 90.0 });
        }
        assert_eq!(batch.len(), 24);
        let ids = shared.desk.enqueue_batch_for_test(&batch);
        sim.run_tick(&shared, 1);
        let replies = shared.desk.take_replies_for_test(&ids);

        // First 8 spawns take slots 0..8 at generation 1.
        for (slot, reply) in replies[..8].iter().enumerate() {
            match reply {
                Reply::SpawnMob(Ok(spawned)) => {
                    assert_eq!(spawned.handle, ActorHandle { id: u16::try_from(slot).expect("fits"), generation: 1 });
                }
                other => panic!("expected SpawnMob Ok at {slot}, got {other:?}"),
            }
        }
        // Next 8 pairs despawn generation 1 and respawn into slots no hold keeps back.
        for slot in 0..8 {
            assert_eq!(replies[8 + 2 * slot], Reply::DespawnMob(Ok(())));
            match replies[8 + 2 * slot + 1] {
                Reply::SpawnMob(Ok(spawned)) => {
                    assert_eq!(
                        spawned.handle,
                        ActorHandle { id: u16::try_from(8 + slot).expect("fits"), generation: 1 }
                    );
                }
                other => panic!("expected respawn Ok at {slot}, got {other:?}"),
            }
        }
        assert_eq!(sim.mobs.count(), 8);
        for slot in 0u16..8 {
            assert!(sim.actors.occupant(slot).is_none(), "slot {slot} is free, held back from the respawns");
            assert!(sim.mobs.is_mob(slot + 8));
        }
    }

    #[test]
    fn a_ticks_edits_through_the_desk_are_counted_attempted_applied_and_changed() {
        let mut options = test_options(|_| {});
        options.stage_ticks = 1;
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        assert!(shared.stats.record_stages());
        let stone = crate::block::test_block("stone");
        let ask = |at, block| Request::Edit { at, block, mode: PLAYER_WORK };
        // A block laid high in the air, the same block laid again, and one outside the world.
        let at = VoxelPos::new(0, 100, 0);
        let outside = VoxelPos::new(0, i32::MAX, 0);
        let ids = shared.desk.enqueue_batch_for_test(&[ask(at, stone), ask(at, stone), ask(outside, stone)]);
        sim.run_tick(&shared, 1);
        let _ = shared.desk.take_replies_for_test(&ids);
        let counts = sim.laps.edits();
        assert_eq!((counts.attempted, counts.applied, counts.changed), (3, 2, 1));
    }

    /// A spawn that finds only held slots free is refused as held and counted, apart from one
    /// refused for want of the mobs' room; it is served once the hold is over.
    #[test]
    fn a_desk_spawn_finding_only_held_slots_is_refused_as_held_counted_and_served_after_the_hold() {
        let options = test_options(|content| {
            content.capacity.players = 1;
            content.capacity.actors = 2; // mob_room = 1
        });
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let hunter = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
        let (x, z) = (options.content.players.spawn_x, options.content.players.spawn_z);
        let held_count = || shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).spawns_held;
        let hold = u64::from(options.content.expiry_ticks());

        let seat = Actor::new(options.habitus_table.player_kind(), ActorState::default());
        sim.actors.begin_tick(1);
        sim.actors.spawn(seat).expect("the player's slot, which stays taken");
        let mob = sim.spawn_mob(&shared, hunter, x, z, 0.0).expect("spawn").handle;
        assert_eq!(sim.spawn_mob(&shared, hunter, x, z, 0.0), Err(SpawnMobError::NoRoom), "the mobs' room is full");
        assert_eq!(held_count(), 0, "a full room is no held slot");

        // The mob's slot is the table's only free one, freed at tick 1.
        sim.despawn_mob(mob).expect("despawn");
        for tick in 1..=1 + hold {
            sim.actors.begin_tick(tick);
            assert_eq!(
                sim.spawn_mob(&shared, hunter, x, z, 0.0),
                Err(SpawnMobError::Held),
                "freed at 1, held at {tick}"
            );
        }
        assert_eq!(held_count(), hold + 1, "every refusal is counted");

        sim.actors.begin_tick(2 + hold);
        let again = sim.spawn_mob(&shared, hunter, x, z, 0.0).expect("the hold is over").handle;
        assert_eq!((again.id, again.generation), (mob.id, mob.generation + 1));
        assert_eq!(held_count(), hold + 1, "an accepted spawn is not counted");
    }

    pub(super) fn dark_day() -> mork_core::world::day::Day {
        let dark = mork_core::world::day::Phase {
            at_ms: 0,
            sky_level: 0,
            sky_floor: 0,
            sky_colour: [0, 0, 0],
            light_colour: [255, 255, 255],
        };
        mork_core::world::day::Day::new(1, 0, &[dark, mork_core::world::day::Phase { at_ms: 43_200_000, ..dark }])
    }

    pub(super) fn customize_hunter(
        options: &mut crate::ServerOptions,
        edit: impl FnOnce(&mut mork_core::content::KindContent),
    ) {
        customize_kinds(options, [("mork.test:hunter", edit)]);
    }

    /// The test set's kinds as `options` has them with each of the kinds named edited, as `customize_hunter` does
    /// the hunter.
    pub(super) fn customize_kinds<E: FnOnce(&mut mork_core::content::KindContent)>(
        options: &mut crate::ServerOptions,
        edits: impl IntoIterator<Item = (&'static str, E)>,
    ) {
        let mut actors = test_shared().actors().clone();
        for (key, edit) in edits {
            edit(actors.kinds.get_mut(key).expect("a test kind"));
        }
        options.habitus_table = actors.habitus_table();
        options.sight_table = actors.sight_table();
        options.hunt_table = actors.hunt_table();
        options.hearing_table = actors.hearing_table();
        options.wander_table = actors.wander_table();
        options.herd_table = actors.herd_table();
    }

    #[test]
    fn wander_is_deterministic_stays_within_radius_walks_slowly_and_pauses_in_slack_stance() {
        use mork_core::content::WanderContent;
        use mork_test_support::thread_allocations;

        let wander = WanderContent { pace_m_per_s: 0.8, pause_min_s: 1.0, pause_max_s: 2.0, radius_m: 4.0 };
        let run = |secret_seed: u64| {
            let mut arena = Arena::open_with(|options| {
                options.secret_seed = secret_seed;
                options.day = dark_day();
                customize_hunter(options, |hunter| hunter.wander = Some(wander));
            });
            // Anchor player empty-handed under dark sky at the arena centre so residency covers
            // the whole wander disk while the mob stays idle.
            let p0 = arena.add_player(0, 0.0, 0.0);
            arena.sim.actors.get_mut(p0).expect("p0").wielded = 0;
            arena.settle();
            let mob = arena.add_hunter(0.0, 0.0);
            let home = arena.sim.actors.get(mob).expect("mob").state.position;
            let mut trace = Vec::with_capacity(450);
            let mut max_dist = 0.0_f32;
            let mut max_speed = 0.0_f32;
            let mut walk_ticks = 0u32;
            let mut pause_runs = Vec::with_capacity(64);
            let mut current_pause = 0u64;
            let mut legs_started = 0u32;
            let mut was_walking = false;
            let allocs_before = thread_allocations();
            for _ in 0..450 {
                arena.step_tick();
                let actor = arena.sim.actors.get(mob).expect("mob");
                assert!(!actor.chasing, "wandering mob must not set chasing");
                let [dx, _, dz] = home.to(&actor.state.position);
                let dist = dx.hypot(dz);
                assert!(dist <= wander.radius_m + 1e-4, "wander exceeded radius ({dist:.3} m > {} m)", wander.radius_m);
                max_dist = max_dist.max(dist);
                let speed = actor.state.velocity[0].hypot(actor.state.velocity[2]);
                max_speed = max_speed.max(speed);
                let walking = matches!(
                    arena.sim.mobs.get(mob).expect("mob").wander.expect("wander").phase,
                    crate::mobs::WanderPhase::Walking { .. }
                );
                if walking {
                    walk_ticks += 1;
                    if !was_walking {
                        legs_started += 1;
                        if current_pause > 0 {
                            pause_runs.push(current_pause);
                            current_pause = 0;
                        }
                    }
                } else {
                    current_pause += 1;
                }
                was_walking = walking;
                trace.push(actor.state);
            }
            let allocs = thread_allocations() - allocs_before;
            let stats = arena.stats();
            assert_eq!((stats.mobs_waiting, stats.mobs_unwanted), (0, 0), "stepped across the whole wander disk");
            (trace, max_dist, max_speed, walk_ticks, legs_started, pause_runs, allocs)
        };

        let (trace1, max_dist, max_speed, walk_ticks, legs_started, pause_runs, allocs) = run(42);
        let (trace2, ..) = run(42);
        let (trace3, ..) = run(99);

        assert_eq!(trace1, trace2, "two runs from the same seed wander identically");
        assert_ne!(trace1, trace3, "a different secret_seed produces a different wander stream");
        assert_eq!(allocs, 0, "steady wander ticks allocate nothing");
        assert!(max_dist > 1.0, "mob actually wandered away from home (max_dist={max_dist:.2} m)");
        assert!(
            max_speed > 0.3 && max_speed <= wander.pace_m_per_s + 0.05,
            "wander speed {max_speed:.3} m/s must exceed 0.3 m/s walk threshold and stay at wander pace"
        );
        assert!(walk_ticks >= 30 && legs_started >= 2, "expected multiple wander legs, got {legs_started}");
        assert!(pause_runs.len() >= 2, "expected multiple idle pauses, got {pause_runs:?}");
        for &pause in &pause_runs {
            assert!((30..=60).contains(&pause), "pause length {pause} ticks outside [30, 60]");
        }

        // Two mobs in the same world receive independent streams and diverge.
        let mut two = Arena::open_with(|options| {
            options.secret_seed = 42;
            options.day = dark_day();
            customize_hunter(options, |hunter| hunter.wander = Some(wander));
        });
        let p0 = two.add_player(0, 0.0, 0.0);
        two.sim.actors.get_mut(p0).expect("p0").wielded = 0;
        two.settle();
        let m0 = two.add_hunter(0.0, 0.0);
        let m1 = two.add_hunter(0.0, 0.0);
        for _ in 0..180 {
            two.step_tick();
        }
        assert_ne!(
            two.sim.actors.get(m0).expect("m0").state.position,
            two.sim.actors.get(m1).expect("m1").state.position,
            "distinct mobs wander on distinct seeded streams"
        );
    }

    #[test]
    fn wander_yields_to_chase_and_resumes_after_give_up() {
        use mork_core::content::WanderContent;

        let wander = WanderContent { pace_m_per_s: 0.7, pause_min_s: 0.5, pause_max_s: 1.0, radius_m: 3.0 };
        let mut arena = Arena::open_with(|options| {
            options.secret_seed = 7;
            options.day = dark_day();
            customize_hunter(options, |hunter| hunter.wander = Some(wander));
        });
        let p0 = arena.add_player(0, 5.0, 0.0);
        arena.sim.actors.get_mut(p0).expect("p0").wielded = 0;
        arena.settle();
        let mob = arena.add_hunter(0.0, 0.0);

        // Step until wandering starts walking.
        let mut saw_wander = false;
        for _ in 0..90 {
            arena.step_tick();
            if matches!(
                arena.sim.mobs.get(mob).expect("mob").wander.expect("wander").phase,
                crate::mobs::WanderPhase::Walking { .. }
            ) {
                saw_wander = true;
                break;
            }
        }
        assert!(saw_wander, "mob began wandering while idle");

        // Light up the player with a glowstick within range: mob immediately chases at full speed.
        let glowstick = test_shared().items().item_number("mork.test:glowstick").expect("glowstick");
        arena.sim.actors.get_mut(p0).expect("p0").wielded = glowstick;
        arena.run_until_look(p0, Arena::step_tick);
        let mut max_chase_speed = 0.0_f32;
        for _ in 0..15 {
            arena.step_tick();
            let actor = arena.sim.actors.get(mob).expect("mob");
            assert!(actor.chasing, "mob chases seen player");
            max_chase_speed = max_chase_speed.max(actor.state.velocity[0].hypot(actor.state.velocity[2]));
        }
        assert!(max_chase_speed > 1.5, "chase runs at full walk_speed, not wander pace ({max_chase_speed:.2} m/s)");

        // Player goes dark: mob gives up, pauses in slack stance, then resumes wandering near where it stopped.
        arena.sim.actors.get_mut(p0).expect("p0").wielded = 0;
        let give_up = arena.sim.mobs.get(mob).expect("mob").hunt.expect("it hunts").give_up_ticks;
        arena.step_to_look(p0);
        for _ in 0..give_up - 1 {
            arena.step_tick();
        }
        assert!(!arena.sim.actors.get(mob).expect("mob").chasing, "gave up chase");
        let new_home = arena.sim.mobs.get(mob).expect("mob").wander.expect("wander").home;
        let stop_pos = arena.sim.actors.get(mob).expect("mob").state.position;
        let [dx, _, dz] = stop_pos.to(&new_home);
        assert!(dx.hypot(dz) < 0.2, "wander home re-anchored where mob gave up");
        assert!(
            matches!(
                arena.sim.mobs.get(mob).expect("mob").wander.expect("wander").phase,
                crate::mobs::WanderPhase::Paused { .. }
            ),
            "enters slack pause after giving up"
        );
        let mut resumed = false;
        for _ in 0..90 {
            arena.step_tick();
            let actor = arena.sim.actors.get(mob).expect("mob");
            let [dx, _, dz] = new_home.to(&actor.state.position);
            assert!(dx.hypot(dz) <= wander.radius_m + 1e-4, "resumed wander stays within radius");
            if matches!(
                arena.sim.mobs.get(mob).expect("mob").wander.expect("wander").phase,
                crate::mobs::WanderPhase::Walking { .. }
            ) {
                resumed = true;
                break;
            }
        }
        assert!(resumed, "mob resumed wandering after giving up");
    }

    #[test]
    fn wander_abandons_blocked_leg_and_pauses() {
        use mork_core::content::WanderContent;

        let wander = WanderContent { pace_m_per_s: 0.9, pause_min_s: 0.5, pause_max_s: 0.5, radius_m: 6.0 };
        let mut arena = Arena::open_with(|options| {
            options.secret_seed = 13;
            options.day = dark_day();
            customize_hunter(options, |hunter| hunter.wander = Some(wander));
        });
        let (cx, cz) = arena.centre;
        let floor_y = arena.floor_y;
        // Box the mob inside a tight 3x3-voxel pen so any far wander goal is blocked by a 2-voxel wall.
        for dy in 1..=2 {
            for d in -2..=2 {
                let _ = arena.sim.edit(VoxelPos::new(cx + d, floor_y + dy, cz - 2), block("stone"), &arena.shared);
                let _ = arena.sim.edit(VoxelPos::new(cx + d, floor_y + dy, cz + 2), block("stone"), &arena.shared);
                let _ = arena.sim.edit(VoxelPos::new(cx - 2, floor_y + dy, cz + d), block("stone"), &arena.shared);
                let _ = arena.sim.edit(VoxelPos::new(cx + 2, floor_y + dy, cz + d), block("stone"), &arena.shared);
            }
        }
        let p0 = arena.add_player(0, 0.0, 0.0);
        arena.sim.actors.get_mut(p0).expect("p0").wielded = 0;
        arena.settle();
        let mob = arena.add_hunter(0.0, 0.0);

        let mut entered_walking = false;
        let mut abandoned_early = false;
        let mut walk_len = 0u64;
        for _ in 0..120 {
            arena.step_tick();
            match arena.sim.mobs.get(mob).expect("mob").wander.expect("wander").phase {
                crate::mobs::WanderPhase::Walking { .. } => {
                    entered_walking = true;
                    walk_len += 1;
                }
                crate::mobs::WanderPhase::Paused { .. } if entered_walking => {
                    abandoned_early = walk_len < 60;
                    break;
                }
                crate::mobs::WanderPhase::Paused { .. } => {}
            }
        }
        assert!(entered_walking, "mob started a wander leg");
        assert!(abandoned_early, "blocked wander leg abandoned early after {walk_len} ticks instead of timing out");
    }

    fn build_ledge(arena: &mut Arena, height_voxels: i32) {
        let (cx, cz) = arena.centre;
        let floor_y = arena.floor_y;
        for dz in -8..=8 {
            for dx in 3..=14 {
                for dy in 1..=height_voxels {
                    let _ =
                        arena.sim.edit(VoxelPos::new(cx + dx, floor_y + dy, cz + dz), block("stone"), &arena.shared);
                }
            }
        }
    }

    #[test]
    fn chasing_mob_jumps_a_climbable_ledge() {
        // 1. One-voxel ledge with step_height 0.3 m (cannot auto-step): chasing mob jumps and climbs onto it.
        let mut arena = Arena::open_with(|options| {
            customize_hunter(options, |hunter| {
                hunter.habitus.step_height = 0.3;
                hunter.habitus.jump_speed = 6.0;
                hunter.habitus.air_acceleration = 4.0;
            });
        });
        build_ledge(&mut arena, 1);
        let p0 = arena.add_player(0, 4.0, 0.0);
        let surface_y = arena.floor_y + 1;
        arena.sim.actors.get_mut(p0).expect("p0").state = arena.standing_on(4.0, 0.0, surface_y);
        arena.settle();
        let mob = arena.add_hunter(0.0, 0.0);
        let mut jumped = false;
        for _ in 0..90 {
            arena.step_tick();
            let state = arena.sim.actors.get(mob).expect("mob").state;
            if !state.grounded && state.velocity[1] > 0.0 {
                jumped = true;
            }
        }
        let end = arena.sim.actors.get(mob).expect("mob").state;
        assert!(jumped, "blocked chasing mob jumped the one-voxel ledge");
        assert_eq!(end.position.voxel()[1], surface_y + 1, "landed on top of the one-voxel ledge");
        assert!(end.grounded);

        // 2. Two-voxel ledge (1.0 m) with normal step_height 0.6 m and jump_speed 8.0: jumps and climbs onto it.
        let mut arena = Arena::open();
        build_ledge(&mut arena, 2);
        let p0 = arena.add_player(0, 4.0, 0.0);
        let surface_y = arena.floor_y + 2;
        arena.sim.actors.get_mut(p0).expect("p0").state = arena.standing_on(4.0, 0.0, surface_y);
        arena.settle();
        let mob = arena.add_hunter(0.0, 0.0);
        let mut jumped = false;
        for _ in 0..90 {
            arena.step_tick();
            let state = arena.sim.actors.get(mob).expect("mob").state;
            if !state.grounded && state.velocity[1] > 0.0 {
                jumped = true;
            }
        }
        let end = arena.sim.actors.get(mob).expect("mob").state;
        assert!(jumped, "chasing hunter jumped the two-voxel ledge");
        assert_eq!(end.position.voxel()[1], surface_y + 1, "landed on top of the two-voxel ledge");
    }

    fn assert_chases_to_ledge_without_jumping(arena: &mut Arena, mob: ActorHandle, label: &str) {
        let start = arena.sim.actors.get(mob).expect("mob").state.position;
        let mut saw_chasing = false;
        for _ in 0..60 {
            arena.step_tick();
            let actor = arena.sim.actors.get(mob).expect("mob");
            saw_chasing |= actor.chasing;
            let state = actor.state;
            assert!(state.grounded && state.velocity[1] == 0.0, "must not jump ({label})");
        }
        let end = arena.sim.actors.get(mob).expect("mob").state.position;
        assert!(saw_chasing, "mob saw and chased player ({label})");
        assert!(start.to(&end)[0] > 0.8, "mob walked east to ledge face ({label}, dx={})", start.to(&end)[0]);
        assert_eq!(end.voxel()[1], arena.floor_y + 1);
    }

    #[test]
    fn mob_skips_jumping_unclimbable_steppable_low_ceiling_or_idle_ledges() {
        // 1. Two-voxel wall with jump_speed 6.0 (zombie_1's jump apex ~0.65 m < 1.0 m): never jumps.
        let mut arena = Arena::open_with(|options| {
            customize_hunter(options, |hunter| hunter.habitus.jump_speed = 6.0);
        });
        build_ledge(&mut arena, 2);
        let p0 = arena.add_player(0, 4.0, 0.0);
        let surface_y = arena.floor_y + 2;
        arena.sim.actors.get_mut(p0).expect("p0").state = arena.standing_on(4.0, 0.0, surface_y);
        arena.settle();
        let mob = arena.add_hunter(0.0, 0.0);
        assert_chases_to_ledge_without_jumping(&mut arena, mob, "unclimbable two-voxel wall");

        // 2. One-voxel ledge with normal step_height 0.6 m: walked without jumping (D-4DJW22T654YXHX4K).
        let mut arena = Arena::open();
        build_ledge(&mut arena, 1);
        let p0 = arena.add_player(0, 4.0, 0.0);
        let surface_y = arena.floor_y + 1;
        arena.sim.actors.get_mut(p0).expect("p0").state = arena.standing_on(4.0, 0.0, surface_y);
        arena.settle();
        let mob = arena.add_hunter(0.0, 0.0);
        for _ in 0..90 {
            arena.step_tick();
            let state = arena.sim.actors.get(mob).expect("mob").state;
            assert!(state.grounded, "step_height 0.6 walks up one voxel without jumping");
        }
        assert_eq!(arena.sim.actors.get(mob).expect("mob").state.position.voxel()[1], surface_y + 1);

        // 3. One-voxel ledge with low ceiling over the ledge lip: low-step mob chases up to the
        // face and does not jump because there is no headroom on top.
        let mut arena = Arena::open_with(|options| {
            customize_hunter(options, |hunter| {
                hunter.habitus.step_height = 0.3;
                hunter.habitus.jump_speed = 6.0;
            });
        });
        build_ledge(&mut arena, 1);
        let (cx, cz) = arena.centre;
        let floor_y = arena.floor_y;
        for dz in -8..=8 {
            for dx in 3..=6 {
                let _ = arena.sim.edit(VoxelPos::new(cx + dx, floor_y + 4, cz + dz), block("stone"), &arena.shared);
            }
        }
        let surface_y = arena.floor_y + 1;
        let p0 = arena.add_player(0, 4.0, 0.0);
        arena.sim.actors.get_mut(p0).expect("p0").state = arena.standing_on(4.0, 0.0, surface_y);
        arena.settle();
        let mob = arena.add_hunter(0.0, 0.0);
        assert_chases_to_ledge_without_jumping(&mut arena, mob, "low ceiling over ledge lip");

        // 4. Idle wandering mob with low step_height surrounded by a one-voxel ledge does not jump.
        let mut arena = Arena::open_with(|options| {
            options.secret_seed = 19;
            options.day = dark_day();
            customize_hunter(options, |hunter| {
                hunter.habitus.step_height = 0.3;
                hunter.habitus.jump_speed = 6.0;
                hunter.wander = Some(mork_core::content::WanderContent {
                    pace_m_per_s: 0.9,
                    pause_min_s: 0.2,
                    pause_max_s: 0.2,
                    radius_m: 4.0,
                });
            });
        });
        let (cx, cz) = arena.centre;
        let floor_y = arena.floor_y;
        for d in -2..=2 {
            let _ = arena.sim.edit(VoxelPos::new(cx + d, floor_y + 1, cz - 2), block("stone"), &arena.shared);
            let _ = arena.sim.edit(VoxelPos::new(cx + d, floor_y + 1, cz + 2), block("stone"), &arena.shared);
            let _ = arena.sim.edit(VoxelPos::new(cx - 2, floor_y + 1, cz + d), block("stone"), &arena.shared);
            let _ = arena.sim.edit(VoxelPos::new(cx + 2, floor_y + 1, cz + d), block("stone"), &arena.shared);
        }
        let p0 = arena.add_player(0, 0.0, 0.0);
        arena.sim.actors.get_mut(p0).expect("p0").wielded = 0;
        arena.settle();
        let mob = arena.add_hunter(0.0, 0.0);
        let mut walked = false;
        for _ in 0..90 {
            arena.step_tick();
            let actor = arena.sim.actors.get(mob).expect("mob");
            assert!(!actor.chasing);
            assert!(actor.state.grounded && actor.state.velocity[1] == 0.0, "idle mob must not jump ledges");
            if actor.state.velocity[0].hypot(actor.state.velocity[2]) > 0.1 {
                walked = true;
            }
        }
        assert!(walked, "idle mob actually walked against the one-voxel ring");
    }

    /// Pops every datagram from `lane`'s outbox, returning the `Builds` outcomes (if any) and
    /// verifying that any `Builds` datagram precedes `Actors`.
    fn drain_builds_before_actors(lane: &Lane) -> Option<Vec<BuildOutcome>> {
        use mork_core::protocol::{Tag, builds_in};

        let mut builds = None;
        let mut saw_actors = false;
        while let Some(datagram) = lane.outbox.pop() {
            let bytes = datagram.as_slice();
            match bytes.first().copied().and_then(Tag::from_byte) {
                Some(Tag::Builds) => {
                    assert!(!saw_actors, "Builds datagram must be queued before Actors");
                    assert!(builds.is_none(), "at most one Builds datagram per tick");
                    builds = Some(builds_in(bytes).expect("valid Builds datagram").collect());
                }
                Some(Tag::Actors) => saw_actors = true,
                _ => {}
            }
        }
        assert!(saw_actors, "seated player receives an Actors datagram each tick");
        builds
    }

    #[test]
    fn a_tick_is_announced_alone_as_it_begins_when_content_sends_it_first_and_told_once_to_each_seated_client() {
        use mork_core::protocol::Tag;

        let mut builders = Builders::stepping_by(1, |content| content.sending.tick_first = true);
        let lane = &builders.shared.lanes[0];
        while lane.outbox.pop().is_some() {}
        // A notification is held for the lane's task until it takes it: take what setup left, so that the one
        // seen after the announcement is the announcement's own, ready before `tell` has queued anything.
        let woken =
            |lane: &Lane| pin!(lane.wake.notified()).poll(&mut Context::from_waker(Waker::noop())) == Poll::Ready(());
        woken(lane);
        builders.tick += 1;
        let tick = builders.tick;
        builders.sim.announce_tick(&builders.shared, tick);
        assert!(woken(lane), "announcing the tick wakes the lane's task to send it as the tick begins");
        let announced = lane.outbox.pop().expect("the tick is announced");
        assert_eq!(Message::decode(announced.as_slice()), Some(Message::Tick { tick }));
        assert!(lane.outbox.pop().is_none(), "nothing but the tick goes out as it begins");
        assert!(builders.shared.lanes[1].outbox.pop().is_none(), "a vacant seat is not told");

        // The tick's own run announces it once, before everything it tells after its work.
        builders.sim.run_tick(&builders.shared, tick + 1);
        let tags: Vec<_> =
            std::iter::from_fn(|| lane.outbox.pop()).map(|datagram| datagram.as_slice().first().copied()).collect();
        let ticks = tags.iter().filter(|tag| **tag == Some(Tag::Tick as u8)).count();
        assert_eq!((ticks, tags.first()), (1, Some(&Some(Tag::Tick as u8))), "{tags:?}");
        assert!(tags.contains(&Some(Tag::Actors as u8)), "{tags:?}");
    }

    #[test]
    fn build_outcomes_travel_before_actors_for_landed_denied_and_unstored_and_repeat_for_r_ticks() {
        use mork_core::protocol::BUILD_OUTCOME_REPEATS;

        let mut builders = Builders::stepping(1);
        // No outcomes on a tick with no recent builds.
        builders.tick += 1;
        builders.sim.run_tick(&builders.shared, builders.tick);
        assert_eq!(drain_builds_before_actors(&builders.shared.lanes[0]), None);

        // Landed break carries the chunk's new version, rides R ticks, then stops.
        let ground = builders.ground();
        let landed_tick = builders.tick + 1;
        let landed_seq = u32::try_from(landed_tick).expect("few");
        let break_ground = builders.breaking(ground);
        builders.tick = landed_tick;
        assert!(builders.shared.lanes[0].inputs.push(Input {
            seq: landed_seq,
            placement: 0,
            tick: landed_tick,
            input: MoveInput::default(),
            hand: None,
            build: Some(break_ground),
            mode: None,
        }));
        builders.sim.run_tick(&builders.shared, landed_tick);
        let version = builders.sim.store.edited_state(ground.chunk()).expect("edited chunk").version;
        let expected = BuildOutcome::Landed { seq: landed_seq, version, others: ChunkVersions::NONE };
        assert_eq!(drain_builds_before_actors(&builders.shared.lanes[0]), Some(vec![expected]));
        for offset in 1..u64::from(BUILD_OUTCOME_REPEATS) {
            builders.tick += 1;
            builders.sim.run_tick(&builders.shared, builders.tick);
            assert_eq!(
                drain_builds_before_actors(&builders.shared.lanes[0]),
                Some(vec![expected]),
                "repeats at tick +{offset}"
            );
        }
        builders.tick += 1;
        builders.sim.run_tick(&builders.shared, builders.tick);
        assert_eq!(drain_builds_before_actors(&builders.shared.lanes[0]), None, "silent after R ticks");
        let (after, r) = (sim_stats(&builders.shared), u64::from(BUILD_OUTCOME_REPEATS));
        assert_eq!((after.builds_datagrams_sent, after.builds_bytes_sent), (r, r * 11), "one outcome of 9 bytes each");

        // Denied break of the now-empty ground voxel carries Denied::Empty.
        let denied_tick = builders.tick + 1;
        let denied_seq = u32::try_from(denied_tick).expect("few");
        builders.tick = denied_tick;
        assert!(builders.shared.lanes[0].inputs.push(Input {
            seq: denied_seq,
            placement: 0,
            tick: denied_tick,
            input: MoveInput::default(),
            hand: None,
            build: Some(break_ground),
            mode: None,
        }));
        builders.sim.run_tick(&builders.shared, denied_tick);
        assert_eq!(
            drain_builds_before_actors(&builders.shared.lanes[0]),
            Some(vec![BuildOutcome::Denied { seq: denied_seq, reason: Denied::Empty }])
        );

        // Unstored: fill the single edited-chunk slot elsewhere, then break an unedited held chunk.
        let options = test_options(|content| {
            content.players.spawn_spacing_voxels = 0;
            content.world.max_edited_chunks = 1;
        });
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let seed = options.content.world.terrain_seed;
        let state =
            spawn_state(&options.content.players, options.habitus_table.player(), 0, &sim.store, &options.blocks)
                .expect("room to stand");
        let actor = sim.actors.spawn(Actor::new(options.habitus_table.player_kind(), state)).expect("room");
        (sim.clients[0].seat, sim.clients[0].actor) = (Seat::Occupied, Some(actor));
        let mut tick = 0u64;
        while !sim.residency.is_settled() {
            tick += 1;
            sim.run_tick(&shared, tick);
            while shared.lanes[0].outbox.pop().is_some() {}
            while let Some(Job::Load { slot }) = shared.jobs.take() {
                shared.loads.build(slot as usize, &mut Generator::new(), test_worldgen(), seed, &options.blocks);
            }
        }
        let feet = sim.actors.get(actor).expect("actor").state.position;
        let [fx, fy, fz] = feet.moved([0.0, -0.25, 0.0]).expect("near").voxel();
        let target = (0..4)
            .map(|down| VoxelPos::new(fx, fy - down, fz))
            .find(|&at| is_solid(sim.store.voxel(at).block()))
            .expect("ground");
        // Occupy the only edited-chunk slot in a chunk far from the player.
        let far = VoxelPos::new(target.x + 40 * 16, target.y, target.z);
        assert!(sim.edit(far, block("brick"), &shared).expect("first edited chunk").is_some());
        assert_eq!(sim.store.edited_state(target.chunk()), None);
        let eye = eyes(&feet, options.habitus_table.player().eye_height).expect("in world");
        let centre = MorkPosition::of_voxel_centre([target.x, target.y, target.z]);
        let look = Look::along(eye.to(&centre)).expect("a direction");
        tick += 1;
        let seq = u32::try_from(tick).expect("few");
        assert!(shared.lanes[0].inputs.push(Input {
            seq,
            placement: 0,
            tick,
            input: MoveInput::default(),
            hand: None,
            build: Some(Build::Break { at: target, look }),
            mode: None,
        }));
        sim.run_tick(&shared, tick);
        assert_eq!(drain_builds_before_actors(&shared.lanes[0]), Some(vec![BuildOutcome::Unstored { seq }]));
        assert_eq!(sim_stats(&shared).builds_unstored, 1);
    }

    #[test]
    fn stalled_and_refused_builds_reach_the_outbox_as_spans_before_actors() {
        let options = test_options(|_| {});
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let state =
            spawn_state(&options.content.players, options.habitus_table.player(), 0, &sim.store, &options.blocks)
                .expect("room to stand");
        let actor = sim.actors.spawn(Actor::new(options.habitus_table.player_kind(), state)).expect("room");
        (sim.clients[0].seat, sim.clients[0].actor) = (Seat::Occupied, Some(actor));

        let look = Look::new([0, -1, 0]).expect("a look");
        let breaking = |seq: u32, tick: u64| Input {
            seq,
            placement: 0,
            tick,
            input: MoveInput::default(),
            hand: None,
            build: Some(Build::Break { at: VoxelPos::new(i32::try_from(seq).expect("few"), 0, 0), look }),
            mode: None,
        };
        let too_far = 1 + u64::from(options.content.players.input_lead_ticks) + 10;
        // Two due builds (dropped by stall before residency holds), and past the lead (refused on receipt) two builds
        // and a walk.
        let walking = Input { build: None, ..breaking(5, too_far + 2) };
        for input in [breaking(1, 1), breaking(2, 1), breaking(3, too_far), breaking(4, too_far + 1), walking] {
            assert!(shared.lanes[0].inputs.push(input));
        }
        sim.run_tick(&shared, 1);
        assert_eq!(
            drain_builds_before_actors(&shared.lanes[0]),
            Some(vec![BuildOutcome::Refused { first: 3, last: 4 }, BuildOutcome::Dropped { first: 1, last: 2 }])
        );
        let counted = sim_stats(&shared);
        assert_eq!((counted.builds_stalled, counted.builds_refused, counted.inputs_refused), (2, 2, 3));
        assert_eq!(counted.builds_ignored(), 4, "stalled and refused alike changed nothing");
    }

    #[test]
    fn a_tick_with_every_datagram_and_the_most_edits_drops_nothing_at_min_outbox() {
        use mork_core::protocol::Tag;

        for (tick_first, bashing) in [(false, false), (true, false), (false, true), (true, true)] {
            let (tags, edits) = a_full_tick_tags(tick_first, bashing);
            let told = iter::repeat_n(Some(Tag::Edits), edits);
            // Sent first, the tick's number leads what the tick's work queues after it: the early send in `run_tick`.
            let tick = iter::once(Some(Tag::Tick));
            // There are cracks where blocks take damage, after the tick's edits and before its digests.
            let cracks = bashing.then_some(Some(Tag::Cracks));
            let rest = [Tag::Builds, Tag::Actors, Tag::ActorsPart].map(Some).into_iter();
            let rest = rest.chain(cracks).chain([Tag::Digests, Tag::ColumnDigests].map(Some));
            let expected: Vec<_> = if tick_first {
                tick.chain(told).chain(rest).collect()
            } else {
                told.chain(tick).chain(rest).collect()
            };
            assert_eq!(tags, expected);
        }
    }

    /// More edits of one chunk in a tick than a section holds go as sections that follow each other, each saying its
    /// own last version.
    #[test]
    fn a_chunk_edited_more_than_a_section_holds_is_told_in_sections_that_follow() {
        use mork_core::protocol::{EditsRecord, edits_in};

        let edits = MAX_SECTION_EDITS + 8;
        let options = test_options(|content| {
            content.world.desk_requests_per_tick = u32::try_from(edits).expect("few");
            content.capacity.outbox = content.min_outbox();
        });
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let block = (-64..1024)
            .rev()
            .map(|y| sim.store.voxel(VoxelPos::new(0, y, 0)).block())
            .find(|&block| is_solid(block))
            .expect("ground");
        let pos = VoxelPos::new(0, 800, 0).chunk();
        sim.clients[0].seat = Seat::Occupied;
        sim.clients[0].follow(pos).expect("follow chunk");
        for n in 0..i32::try_from(edits).expect("few") {
            let at = VoxelPos::new(n % 16, 800 + n / 16, 0);
            assert!(sim.edit(at, block, &shared).expect("edits").is_some());
        }
        sim.run_tick(&shared, 1);

        let sections: Vec<(usize, u32)> = std::iter::from_fn(|| shared.lanes[0].outbox.pop())
            .filter_map(|datagram| edits_in(datagram.as_slice()).map(Iterator::collect::<Vec<_>>))
            .flatten()
            .filter_map(|record| match record {
                EditsRecord::Chunk(section) => Some((usize::from(section.count), section.last)),
                _ => None,
            })
            .collect();
        let full = u32::try_from(MAX_SECTION_EDITS).expect("few");
        assert_eq!(sections, [(MAX_SECTION_EDITS, full), (8, full + 8)]);
    }

    /// A client whose outbox is full, as one whose network task is behind has it, misses a tick's edits, counted; the
    /// digests of a later tick say what the chunk is now.
    #[test]
    fn a_full_outbox_drops_the_edits_counted_and_the_digests_tell_the_chunk_as_it_is() {
        let options = test_options(|content| content.capacity.outbox = 2);
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let block = (-64..1024)
            .rev()
            .map(|y| sim.store.voxel(VoxelPos::new(0, y, 0)).block())
            .find(|&block| is_solid(block))
            .expect("ground");
        let at = VoxelPos::new(0, 800, 0);
        sim.clients[0].seat = Seat::Occupied;
        sim.clients[0].follow(at.chunk()).expect("follow chunk");
        // Left undrained: the tick's number and the digest.
        sim.run_tick(&shared, 1);
        assert!(sim.edit(at, block, &shared).expect("edits").is_some());
        sim.run_tick(&shared, 2);
        assert!(sim_stats(&shared).datagrams_dropped > 0, "a full outbox counts what it drops");
        while shared.lanes[0].outbox.pop().is_some() {}

        sim.run_tick(&shared, 3);
        let digests: Vec<_> = std::iter::from_fn(|| shared.lanes[0].outbox.pop())
            .filter_map(|datagram| match Message::decode(datagram.as_slice()) {
                Some(Message::Digests(digests)) => Some(digests),
                _ => None,
            })
            .flatten()
            .collect();
        assert_eq!(
            digests,
            [ChunkDigest { pos: at.chunk(), state: sim.store.edited_state(at.chunk()).expect("edited") }]
        );
    }

    /// The datagrams, by tag, that a tick with every kind of datagram and the most edits there can be, each too far
    /// from the others to share a datagram, queues for its one client, run at the least outbox that holds them, the
    /// tick's number sent first or with the rest; and how many edits that is.
    fn a_full_tick_tags(tick_first: bool, bashing: bool) -> (Vec<Option<mork_core::protocol::Tag>>, usize) {
        use mork_core::protocol::Tag;

        let mut options = test_options(|content| {
            content.sending.tick_first = tick_first;
            content.players.spawn_spacing_voxels = 0;
            // 29 told every tick fill part 0 but for 33 bytes, so a floor record opens a second part.
            content.world.told.others_every_tick = 29;
            content.world.told.bytes_per_tick = 2000;
            content.capacity.actors = 40;
            content.world.desk_requests_per_tick = 4;
            let breaks = content.world.bash.expect("the test content states bashing").breaks_per_tick;
            content.capacity.outbox = content.min_outbox() + if bashing { breaks } else { 0 };
        });
        if bashing {
            customize_hunter(&mut options, |kind| {
                kind.bash = Some(BashContent { strength: 10, interval_s: 1.0, windup_s: 0.5 });
            });
        }
        let breaks = Bashing::breaks(&options.content, &options.hunt_table);
        assert_eq!(breaks > 0, bashing, "hits break blocks only where a kind bashes");
        let edits = tick_edits(&options.content, &options.hunt_table, options.worldgen.is_faceted());
        let least = u32::try_from(edits).expect("few") + 7;
        assert_eq!(options.content.capacity.outbox, least, "the edits, two parts of the tick and five beside");
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let seed = options.content.world.terrain_seed;
        let state =
            spawn_state(&options.content.players, options.habitus_table.player(), 0, &sim.store, &options.blocks)
                .expect("room to stand");
        let actor = sim.actors.spawn(Actor::new(options.habitus_table.player_kind(), state)).expect("room");
        (sim.clients[0].seat, sim.clients[0].actor) = (Seat::Occupied, Some(actor));

        let mut tick = 0u64;
        while !sim.residency.is_settled() {
            assert!(tick < MAX_SETTLE_TICKS, "residency did not settle within {MAX_SETTLE_TICKS} ticks");
            tick += 1;
            sim.run_tick(&shared, tick);
            while shared.lanes[0].outbox.pop().is_some() {}
            while let Some(Job::Load { slot }) = shared.jobs.take() {
                shared.loads.build(slot as usize, &mut Generator::new(), test_worldgen(), seed, &options.blocks);
            }
        }

        // So that the client's cracks are chosen on the tick judged below, and it has its turn.
        while bashing && !cracks::chooses(0, sim.ran) {
            tick += 1;
            sim.run_tick(&shared, tick);
            while shared.lanes[0].outbox.pop().is_some() {}
        }

        let feet = sim.actors.get(actor).expect("actor").state.position;
        // Thirty others stand beside it: 29 are told every tick and the thirtieth takes a second part.
        for index in 1..=30u8 {
            let position = feet.moved([0.25 * f32::from(index), 0.0, 0.0]).expect("near");
            let others = ActorState { position, ..sim.actors.get(actor).expect("actor").state };
            sim.actors.spawn(Actor::new(options.habitus_table.player_kind(), others)).expect("room");
        }
        let [fx, fy, fz] = feet.moved([0.0, -0.25, 0.0]).expect("near").voxel();
        let ground = (0..4)
            .map(|down| VoxelPos::new(fx, fy - down, fz))
            .find(|&at| is_solid(sim.store.voxel(at).block()))
            .expect("ground");

        // The desk's edits, the breaks of hits and all but one player's build, further apart than an `Edits` can say.
        let block = sim.store.voxel(ground).block();
        for k in 1..edits {
            let cause = if k < edits - breaks { EditCause::Player } else { EditCause::Bash };
            let x = ground.x + i32::try_from(k).expect("few") * 300 * 16;
            let at = VoxelPos::new(x, ground.y + 8, ground.z);
            sim.clients[0].follow(at.chunk()).expect("follow chunk");
            sim.clients[0].follow_column(at.chunk().column()).expect("follow column");
            assert!(sim.set_voxel(at, block, PLAYER_WORK, cause, &shared).expect("edits").is_some());
        }

        // Follow the edited chunk and its column so the tick queues Edits, Digests and
        // ColumnDigests alongside Tick, Builds and Actors.
        sim.clients[0].follow(ground.chunk()).expect("follow chunk");
        sim.clients[0].follow_column(ground.chunk().column()).expect("follow column");
        // A block of that chunk, not the one built at, is damaged.
        if let Some(bashing) = &mut sim.bashing {
            let beside = ground.chunk().voxel((ground.index() + 1) % mork_core::world::coords::VOLUME);
            let toughness = Some(Toughness { threshold: 0, durability: 100 });
            assert_eq!(bashing.damage.hit(beside, 1, toughness, sim.ran), damage::Hit::Damaged);
        }

        let eye = eyes(&feet, options.habitus_table.player().eye_height).expect("in world");
        let centre = MorkPosition::of_voxel_centre([ground.x, ground.y, ground.z]);
        let look = Look::along(eye.to(&centre)).expect("a direction");
        tick += 1;
        let seq = u32::try_from(tick).expect("few");
        assert!(shared.lanes[0].inputs.push(Input {
            seq,
            placement: 0,
            tick,
            input: MoveInput::default(),
            hand: None,
            build: Some(Build::Break { at: ground, look }),
            mode: None,
        }));

        sim.run_tick(&shared, tick);

        assert_eq!(sim_stats(&shared).datagrams_dropped, 0, "the minimum holds them all without dropping");
        let tags = std::iter::from_fn(|| shared.lanes[0].outbox.pop())
            .map(|datagram| datagram.as_slice().first().copied().and_then(Tag::from_byte))
            .collect();
        (tags, edits)
    }

    #[test]
    fn a_block_whose_chunk_is_let_go_between_the_choice_and_the_turn_is_not_told() {
        let mut options = test_options(|_| {});
        customize_hunter(&mut options, |kind| {
            kind.bash = Some(BashContent { strength: 10, interval_s: 1.0, windup_s: 0.5 });
        });
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let state =
            spawn_state(&options.content.players, options.habitus_table.player(), 0, &sim.store, &options.blocks)
                .expect("room to stand");
        let home = state.position.chunk;
        let actor = sim.actors.spawn(Actor::new(options.habitus_table.player_kind(), state)).expect("room");
        (sim.clients[0].seat, sim.clients[0].actor) = (Seat::Occupied, Some(actor));
        let chunks = [0, 1].map(|n| ChunkPos::new(home[0] + n, home[1], home[2]));
        let [let_go, kept] = chunks.map(|chunk| chunk.voxel(1));
        for at in [let_go, kept] {
            sim.clients[0].follow(at.chunk()).expect("follow chunk");
            let toughness = Some(Toughness { threshold: 0, durability: 100 });
            let damage = &mut sim.bashing.as_mut().expect("the hunter bashes").damage;
            assert_eq!(damage.hit(at, 40, toughness, 0), damage::Hit::Damaged);
        }
        // Both are chosen on the first tick run and told in its turn; the next choice is eight ticks on.
        let told = |sim: &mut Sim, tick| {
            sim.run_tick(&shared, tick);
            let seed = options.content.world.terrain_seed;
            while let Some(Job::Load { slot }) = shared.jobs.take() {
                shared.loads.build(slot as usize, &mut Generator::new(), test_worldgen(), seed, &options.blocks);
            }
            let sent = cracks_sent(&shared);
            let words = sent.iter().flat_map(|bytes| mork_core::protocol::cracks_in(bytes).expect("cracks").2);
            words.map(DamageWord::at).collect::<Vec<_>>()
        };
        let [let_go_block, kept_block] = [let_go, kept].map(mork_core::cracks::DamageAt::Block);
        assert_eq!(told(&mut sim, 1), [let_go_block, kept_block]);
        sim.clients[0].unfollow(let_go.chunk());
        let after: Vec<_> = (2..=8).flat_map(|tick| told(&mut sim, tick)).collect();
        assert_eq!(after, [kept_block; 3], "three turns before the next choice");
    }

    #[test]
    fn a_ticks_cracks_take_the_room_of_digests_also_of_ground_the_sim_does_not_hold() {
        const PER_TICK: usize = 8;
        let full_batch = 2 + 24 * PER_TICK;
        // No digest to give way, a batch shorter than a tick's, and a full one.
        for edited in [0, 2, 20] {
            let mut options = test_options(|content| {
                content.world.digests_per_tick = u32::try_from(PER_TICK).expect("few");
                content.world.desk_requests_per_tick = 32;
                content.world.max_edited_chunks = 32;
                content.capacity.outbox = 64;
            });
            customize_hunter(&mut options, |kind| {
                kind.bash = Some(BashContent { strength: 10, interval_s: 1.0, windup_s: 0.5 });
            });
            let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
            let state =
                spawn_state(&options.content.players, options.habitus_table.player(), 0, &sim.store, &options.blocks)
                    .expect("room to stand");
            let home = state.position.chunk;
            let actor = sim.actors.spawn(Actor::new(options.habitus_table.player_kind(), state)).expect("room");
            (sim.clients[0].seat, sim.clients[0].actor) = (Seat::Occupied, Some(actor));
            // Far off and high up, where no ground is held for anyone.
            let chunk = |n: i32| ChunkPos::new(home[0] + 40 + n, home[1] + 30, home[2]);
            for n in 0..edited {
                sim.clients[0].follow(chunk(n)).expect("follow chunk");
                assert!(sim.edit(chunk(n).voxel(0), block("brick"), &shared).expect("edits").is_some());
            }
            sim.clients[0].follow(chunk(0)).expect("follow chunk");
            let toughness = Some(Toughness { threshold: 0, durability: 100 });
            let damage = &mut sim.bashing.as_mut().expect("the hunter bashes").damage;
            for index in 1..=8 {
                assert_eq!(damage.hit(chunk(0).voxel(index), 40, toughness, 0), damage::Hit::Damaged);
            }
            let mut with_cracks = 0;
            for tick in 1..=16 {
                sim.run_tick(&shared, tick);
                let seed = options.content.world.terrain_seed;
                while let Some(Job::Load { slot }) = shared.jobs.take() {
                    shared.loads.build(slot as usize, &mut Generator::new(), test_worldgen(), seed, &options.blocks);
                }
                let (mut bytes, mut digests, mut cracks) = (0, 0, 0);
                while let Some(datagram) = shared.lanes[0].outbox.pop() {
                    match Message::decode(datagram.as_slice()) {
                        Some(Message::Digests(told)) => {
                            (bytes, digests) = (bytes + datagram.as_slice().len(), told.len());
                        }
                        Some(Message::Cracks { cracks: told, .. }) => {
                            let version = u32::from(edited > 0);
                            let sound = |word: &DamageWord| matches!(word, DamageWord::Block(crack) if (crack.stage, crack.version) == (2, version));
                            assert!(told.iter().all(sound), "{told:?}");
                            (bytes, cracks) = (bytes + datagram.as_slice().len(), datagram.as_slice().len());
                        }
                        _ => {}
                    }
                }
                with_cracks += usize::from(cracks > 0);
                assert!(bytes <= full_batch, "{edited} edited, tick {tick}: {bytes} bytes");
                let left = PER_TICK - cracks.div_ceil(24);
                assert_eq!(digests, left.min(usize::try_from(edited).expect("few")), "tick {tick}: {cracks} of cracks");
            }
            assert_eq!(with_cracks, 8, "a turn every second tick, each with cracks");
        }
    }

    /// A stranger knocking on the tick the sole seat's player leaves takes the seat on that tick, whether or not a
    /// thread still has an answer of the one gone, which the sim takes back later.
    #[test]
    fn a_stranger_knocking_on_the_tick_a_player_leaves_is_let_in_while_a_thread_still_has_an_answer() {
        use std::future::Future;
        use std::pin::pin;
        use std::task::{Context, Poll, Waker};

        let options = test_options(|content| {
            content.capacity.players = 1;
            content.capacity.characters = 2;
        });
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let seed = options.content.world.terrain_seed;
        let answer = |gate: &Gate| pin!(gate.answer()).poll(&mut Context::from_waker(Waker::noop()));
        let step = |sim: &mut Sim, tick| {
            sim.run_tick(&shared, tick);
            while let Some(Job::Load { slot }) = shared.jobs.take() {
                shared.loads.build(slot as usize, &mut Generator::new(), test_worldgen(), seed, &options.blocks);
            }
        };

        assert!(shared.gates[0].claim(Fingerprint([1; 32])));
        step(&mut sim, 1);
        assert!(matches!(answer(&shared.gates[0]), Poll::Ready(Outcome::Admitted { seat: 0, .. })));

        // A thread has an answer of the player's.
        shared.lanes[0].answers[0].pass_to(Phase::Queued);
        shared.lanes[0].leave();
        assert!(shared.gates[0].claim(Fingerprint([2; 32])));
        step(&mut sim, 2);
        assert!(matches!(answer(&shared.gates[0]), Poll::Ready(Outcome::Admitted { seat: 0, .. })));
        assert!(shared.lanes[0].answers[0].is_dropped(), "the answer is not the new client's");

        shared.lanes[0].answers[0].pass_to(Phase::Done);
        step(&mut sim, 3);
        assert_eq!(shared.lanes[0].answers[0].phase(), Phase::Free, "the slot comes back");
    }

    /// With every character's place taken, a stranger knocking on the tick a player leaves takes the place of that
    /// player's replaceable character on that tick, instead of being declined `Full::Characters`.
    #[test]
    fn a_stranger_takes_the_place_of_a_replaceable_character_on_the_tick_its_player_leaves() {
        let options = test_options(|content| {
            content.capacity.players = 2;
            content.capacity.characters = 2;
            content.players.keep_character_after_s = 1;
        });
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let seed = options.content.world.terrain_seed;
        let answer = |gate: &Gate| pin!(gate.answer()).poll(&mut Context::from_waker(Waker::noop()));
        let step = |sim: &mut Sim, tick| {
            sim.run_tick(&shared, tick);
            while let Some(Job::Load { slot }) = shared.jobs.take() {
                shared.loads.build(slot as usize, &mut Generator::new(), test_worldgen(), seed, &options.blocks);
            }
        };

        // Player 1 plays long enough to keep their character for good, then leaves so seat 0 is vacant.
        assert!(shared.gates[0].claim(Fingerprint([1; 32])));
        step(&mut sim, 1);
        assert!(matches!(answer(&shared.gates[0]), Poll::Ready(Outcome::Admitted { seat: 0, .. })));
        let leave_tick = 1 + u64::from(options.content.tick_hz);
        shared.lanes[0].leave();
        step(&mut sim, leave_tick);
        assert!(sim.clients[0].seat == Seat::Vacant);

        // Player 2 takes seat 0 (seat 1 stays vacant) with a fresh, replaceable character, then leaves.
        assert!(shared.gates[0].claim(Fingerprint([2; 32])));
        step(&mut sim, leave_tick + 1);
        assert!(matches!(answer(&shared.gates[0]), Poll::Ready(Outcome::Admitted { seat: 0, .. })));
        assert!(sim.clients[1].seat == Seat::Vacant);

        shared.lanes[0].answers[0].pass_to(Phase::Queued);
        shared.lanes[0].leave();
        assert!(shared.gates[0].claim(Fingerprint([3; 32])));

        step(&mut sim, leave_tick + 2);
        assert!(matches!(answer(&shared.gates[0]), Poll::Ready(Outcome::Admitted { seat: 0, .. })));
        assert_eq!(sim.characters.find(Fingerprint([2; 32])), None, "the one who left is replaced");
        assert!(sim.characters.find(Fingerprint([1; 32])).is_some(), "the one kept for good is not");
        assert_eq!(sim.actors.iter().count(), 1);
    }

    /// With one actor slot and one seat, a stranger knocking after the player left waits at the gate
    /// through the slot's hold, to its last held tick, and is admitted the tick after.
    #[test]
    fn a_stranger_waits_at_the_gate_through_the_hold_of_the_only_actor_slot_and_is_admitted_after() {
        use std::future::Future;
        use std::pin::pin;
        use std::task::{Context, Poll, Waker};

        let options = test_options(|content| {
            content.capacity.players = 1;
            content.capacity.actors = 1;
            content.capacity.characters = 2;
        });
        let hold = u64::from(options.content.expiry_ticks());
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let seed = options.content.world.terrain_seed;
        let answer = |gate: &Gate| pin!(gate.answer()).poll(&mut Context::from_waker(Waker::noop()));
        let step = |sim: &mut Sim, tick| {
            sim.run_tick(&shared, tick);
            while let Some(Job::Load { slot }) = shared.jobs.take() {
                shared.loads.build(slot as usize, &mut Generator::new(), test_worldgen(), seed, &options.blocks);
            }
        };

        assert!(shared.gates[0].claim(Fingerprint([1; 32])));
        step(&mut sim, 1);
        assert!(matches!(answer(&shared.gates[0]), Poll::Ready(Outcome::Admitted { seat: 0, .. })));
        assert_eq!(sim.actors.vacancy(), Err(NoSlot::Full), "the player holds the only slot");

        shared.lanes[0].leave();
        assert!(shared.gates[0].claim(Fingerprint([2; 32])));
        let mut freed = 2;
        step(&mut sim, freed);
        while sim.actors.iter().count() > 0 {
            freed += 1;
            step(&mut sim, freed);
        }
        assert_eq!(answer(&shared.gates[0]), Poll::Pending, "the stranger waits for the actor slot's hold");

        for tick in freed + 1..=freed + hold {
            step(&mut sim, tick);
            assert_eq!(answer(&shared.gates[0]), Poll::Pending, "the slot freed at {freed} is held at {tick}");
        }
        step(&mut sim, freed + hold + 1);
        assert!(
            matches!(answer(&shared.gates[0]), Poll::Ready(Outcome::Admitted { seat: 0, .. })),
            "admitted from the tick after the hold"
        );
    }

    /// With two seats where the vacant seat is walled and the other's player just left, a stranger knocking on that
    /// tick takes the seat left, instead of being declined `Full::Walled`.
    #[test]
    fn a_stranger_takes_the_seat_left_on_that_tick_when_the_vacant_seat_is_walled() {
        let options = test_options(|content| {
            content.capacity.players = 2;
            content.capacity.characters = 2;
        });
        let Block { shared, mut sim, .. } = Block::allocate(&options, &[], &[]);
        let (players, habitus) = (&options.content.players, options.habitus_table.player());
        let span = search_columns(players.spawn_spacing_voxels, habitus) + reach_columns(habitus);
        for x in players.spawn_x - span..=players.spawn_x + span {
            let ground = sim.store.topmost_below(VoxelPos::new(x, MAX_Y, players.spawn_z), is_solid);
            for y in ground + 1..MAX_Y {
                let at = VoxelPos::new(x, y, players.spawn_z);
                assert!(sim.edit(at, block("stone"), &shared).expect("an edit of the world").is_some());
            }
        }
        let seed = options.content.world.terrain_seed;
        let answer = |gate: &Gate| pin!(gate.answer()).poll(&mut Context::from_waker(Waker::noop()));
        let step = |sim: &mut Sim, tick| {
            sim.run_tick(&shared, tick);
            while let Some(Job::Load { slot }) = shared.jobs.take() {
                shared.loads.build(slot as usize, &mut Generator::new(), test_worldgen(), seed, &options.blocks);
            }
        };

        // Seat 0 is walled, so Player 1 takes seat 1.
        assert!(shared.gates[0].claim(Fingerprint([1; 32])));
        step(&mut sim, 1);
        assert!(matches!(answer(&shared.gates[0]), Poll::Ready(Outcome::Admitted { seat: 1, .. })));
        assert!(sim.clients[0].seat == Seat::Vacant);

        // Player 1 leaves seat 1 while a stranger knocks on the same tick.
        shared.lanes[1].answers[0].pass_to(Phase::Queued);
        shared.lanes[1].leave();
        assert!(shared.gates[0].claim(Fingerprint([2; 32])));

        step(&mut sim, 2);
        assert!(matches!(answer(&shared.gates[0]), Poll::Ready(Outcome::Admitted { seat: 1, .. })));
    }
}
