//! The server's counters: how the tick loop keeps its rate, how sessions end, and what the wire
//! carries per connection. They are what the performance budgets are measured with: the tick
//! budget is a percentile, so durations are histograms, and bandwidth is a rate per player, so
//! bytes come with the time they were carried in. A tick's work is counted twice: by the sim
//! thread's CPU, which the tick budget is judged on, and by the wall clock, which also counts the
//! sim's waits, for a CPU and for its own (a chunk load not yet done, the generation queue's
//! lock), and so tells how the host is keeping up (D-CBCY4M2MH23FPM7A). A generation thread's job
//! is counted by its CPU alone: the deadline a load has is held by the sim, as the loads it waited
//! for (`load_overruns`).

use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Mutex, PoisonError, TryLockError};
use std::time::{Duration, Instant};

use mork_core::actors::position::MorkPosition;
use mork_core::build::{Build, Denied};
use mork_core::metrics::{Distribution, Histogram};
use mork_core::net::MorkLinkStats;
use mork_core::net::server::{SessionEnd, Traffic};
use mork_core::net::trust::Fingerprint;
use mork_core::protocol::{DATAGRAM_ENVELOPE_BYTES, Decline, Tag};
use mork_core::{clock, thread_cpu};

use crate::actors::ActorHandle;
use crate::stages::{Obstruction, Pursued, StageLog, TickStages, ToldTick};

/// One entry for each reason a join is declined, indexed by `Decline::index`.
const REASONS: usize = Decline::all().len();
/// One entry for each reason the rules deny a build, indexed by `Denied::index`.
const DENIALS: usize = Denied::all().len();

/// What set a voxel: a player's build, the operator's desk, or a mob's hit that broke the block.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EditCause {
    Player,
    Desk,
    Bash,
}

/// One entry for each cause, indexed by it.
const CAUSES: usize = EditCause::Bash as usize + 1;

/// What a datagram the sim queued carries.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Carried {
    /// A tick's actors, every part.
    Actors,
    Edits,
    /// The digests of chunks and of columns.
    Digests,
    Builds,
    /// The tick's number.
    Tick,
    Cracks,
}

impl Carried {
    pub const ALL: [Self; 6] = [Self::Actors, Self::Edits, Self::Digests, Self::Builds, Self::Tick, Self::Cracks];

    fn of(datagram: &[u8]) -> Option<Self> {
        match Tag::from_byte(*datagram.first()?)? {
            Tag::Actors | Tag::ActorsPart => Some(Self::Actors),
            Tag::Edits => Some(Self::Edits),
            Tag::Digests | Tag::ColumnDigests => Some(Self::Digests),
            Tag::Builds => Some(Self::Builds),
            Tag::Tick => Some(Self::Tick),
            Tag::Cracks => Some(Self::Cracks),
            _ => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Actors => "actors",
            Self::Edits => "edits",
            Self::Digests => "digests",
            Self::Builds => "builds",
            Self::Cracks => "cracks",
            Self::Tick => "tick",
        }
    }
}

/// `hunt_ticks` (high 32 bits) and `perception_lights` (low 32 bits) published together in one
/// atomic word, each wrapping independently so a reader takes wrapping differences over a window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HuntWord {
    pub hunt_ticks: u32,
    pub perception_lights: u32,
}

impl HuntWord {
    pub const fn pack(self) -> u64 {
        ((self.hunt_ticks as u64) << 32) | (self.perception_lights as u64)
    }

    #[allow(clippy::cast_possible_truncation)] // deliberate 32-bit field unpack
    pub const fn unpack(raw: u64) -> Self {
        Self { hunt_ticks: (raw >> 32) as u32, perception_lights: raw as u32 }
    }

    /// Wrapping difference `(self - earlier)` for each field independently.
    #[must_use]
    pub const fn since(self, earlier: Self) -> Self {
        Self {
            hunt_ticks: self.hunt_ticks.wrapping_sub(earlier.hunt_ticks),
            perception_lights: self.perception_lights.wrapping_sub(earlier.perception_lights),
        }
    }
}

/// What navigation has done, summed over its body classes: counts since the server started, and gauges as of the
/// last tick. All zero where no kind navigates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NavStats {
    /// Work units spent on graphs and field builds.
    pub work_units: u64,
    /// Of those, the units paid for graph column scans and edge tests, which the rest are not.
    pub graph_units: u64,
    /// Graph columns built, first or again after a change of ground.
    pub columns_built: u64,
    /// Field builds started, finished (taken into a slot), restarted by a change under them, and discarded,
    /// finished or not, with no pursuer left to take them.
    pub builds_started: u64,
    pub builds_completed: u64,
    pub builds_restarted: u64,
    pub builds_discarded: u64,
    /// Of the restarts, those an edit caused: the rest are a chunk's that came or went.
    pub restarts_by_edit: u64,
    /// Builds started to replace a field that routes follow, the world having changed under it or it having stopped
    /// short of a follower; and of those, the ones an edit made dirty.
    pub rebuilds: u64,
    pub rebuilds_by_edit: u64,
    /// Of those completed, the builds that stopped at their followers, short of their boxes.
    pub builds_stopped: u64,
    /// Builds whose goal was no cell of its place's graph when the build started or was restarted.
    pub builds_without_goal: u64,
    /// Routes a pursuer took by adopting a completed build, and by following a slot already complete.
    pub routes_adopted: u64,
    pub routes_shared: u64,
    /// Routes a pursuer lost because a completed build took the slot it followed, with every slot taken.
    pub routes_released_by_saturation: u64,
    /// Slots whose last follower moved on, discarding the field.
    pub slots_released: u64,
    /// Lookups of the cell a remembered place falls in, over all pursuers.
    pub goal_lookups: u64,
    /// Ticks a pursuer asked its route which way to go.
    pub headings_asked: u64,
    /// Of those, the ticks it steered straight instead, for want of a route, a cell or an edge.
    pub pursuits_without_route: u64,
    /// Of those, the ticks a route's next edge was not in the graph any more.
    pub pursuits_off_graph: u64,
    /// Of those without a route, the ticks a field that stopped short of its box gave its goal's pursuer no heading.
    pub followers_missed: u64,
    /// Gauges: slots holding a complete field, goals waiting for a build, and the longest a pursuer has
    /// followed its route, in ticks.
    pub slots_in_use: u32,
    pub wanted_goals: u32,
    pub oldest_route_ticks: u64,
    /// The simulation tick number the gauges are as of, which counts the periods a tick missed, as a route's
    /// age does: two snapshots' ages are compared against it, not against the ticks the server executed.
    pub tick: u64,
}

/// What the pack's push has done (`spacing`), counted since the server started. All zero where no kind is spaced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpacingStats {
    /// Others a pursuer read to be pushed by (separation), over all pursuers: at most pursuers × candidates a
    /// tick.
    pub candidates: u64,
    /// Pursuer-ticks a push was left out: the pursuer was at a passage one lane wide, bound for it by its route or
    /// stopped beside it, and the pack pushed it (D-RKBGQLEFAYO4LGIZ).
    pub spared: u64,
}

/// Unfolding spot tries refused, each reason counted apart since the server started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HerdRefusals {
    /// Spot lay within or on the edge of a player's horizontal reach.
    pub player: u64,
    /// Spot overlapped another actor's horizontal footprint.
    pub body: u64,
    /// Spot lay within `edited_margin_m` of an edited chunk.
    pub changed_ground: u64,
    /// Spot overlapped nothing solid, and nothing bore the body.
    pub no_ground: u64,
    /// A solid block overlapped the body at the generator's ground height.
    pub in_block: u64,
    /// The ground check asked for more than the per-spot voxel read limit.
    pub reads: u64,
    /// No free actor or mob slot was available (including despawn-held slots).
    pub no_slot: u64,
    /// A try held over ticks for its chunks to be built was given up (faceted ground).
    pub held: u64,
}

impl HerdRefusals {
    /// Refusals counted after `before`.
    #[must_use]
    pub(crate) const fn since(&self, before: &Self) -> Self {
        Self {
            player: self.player.saturating_sub(before.player),
            body: self.body.saturating_sub(before.body),
            changed_ground: self.changed_ground.saturating_sub(before.changed_ground),
            no_ground: self.no_ground.saturating_sub(before.no_ground),
            in_block: self.in_block.saturating_sub(before.in_block),
            reads: self.reads.saturating_sub(before.reads),
            no_slot: self.no_slot.saturating_sub(before.no_slot),
            held: self.held.saturating_sub(before.held),
        }
    }

    /// Sum of refused unfolding tries across every reason.
    #[must_use]
    pub const fn total(&self) -> u64 {
        self.player
            + self.body
            + self.changed_ground
            + self.no_ground
            + self.in_block
            + self.reads
            + self.no_slot
            + self.held
    }
}

/// Members folded into a herd since the server started, split by where they went.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HerdFolds {
    /// Folded back into their own herd.
    pub own: u64,
    /// Folded into another herd of their kind within `join_radius_m`.
    pub near: u64,
    /// Began a new herd line of their own.
    pub new_line: u64,
}

impl HerdFolds {
    /// Total members folded since the server started.
    pub const fn total(self) -> u64 {
        self.own + self.near + self.new_line
    }
}

/// Live mobs currently away for at least `fold_after_s` looks that could not fold, split by what
/// prevented folding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HerdStayedLive {
    /// Could not fold because no nearby herd had room and no line in `max_herds` was free.
    pub no_line: u32,
    /// Unherded mob that could not fold because `max_members` had no room.
    pub no_room: u32,
}

impl HerdStayedLive {
    /// Total live mobs currently away long enough that stayed live.
    pub const fn total(self) -> u32 {
        self.no_line + self.no_room
    }
}

/// How many herds stand in the table, what is folded, live and waiting, and what unfolding and
/// folding have done since the server started. All zero where no kind takes part in herds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HerdStats {
    /// Active lines in the herd table.
    pub herds: u32,
    /// Members currently folded across all active herds.
    pub folded: u32,
    /// Live mobs currently belonging to a herd.
    pub live: u32,
    /// Live herded mobs farther than `join_radius_m` from their herd's place, each as of its last
    /// look, which the herd pass gives it once a second.
    pub far_from_herd: u32,
    /// Active herds currently moving toward a trip goal (`rest_ticks == 0`).
    pub travelling: u32,
    /// Trips finished by herds since the server started.
    pub trips_completed: u64,
    /// Folded members currently in herds within unfolding reach of a player.
    pub waiting: u32,
    /// Active herds currently within unfolding reach of a player with folded members.
    pub waiting_herds: u32,
    /// Longest unfolding wait observed on any herd since the server started, in ticks.
    pub longest_wait_ticks: u64,
    /// Members unfolded into live mobs since the server started.
    pub unfolded: u64,
    /// Of `unfolded`, those placed farther than `near_radius_m` from their herd's place.
    pub unfolded_wide: u64,
    /// Unfolding tries refused, counted apart by reason.
    pub refused: HerdRefusals,
    /// Members folded into a herd since the server started, by destination.
    pub folds: HerdFolds,
    /// Live mobs currently away long enough that could not fold, by reason.
    pub stayed_live: HerdStayedLive,
}

/// Where a mob stands on a tick (`sim::states`). A hunter of the full tier is in the first of the seven states that
/// fits, in the order they are listed; the others are counted apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MobState {
    /// Not on the ground.
    InAir,
    /// More than its step height above or below its place, and at it across with no player in reach and in the
    /// open, or, after the states up to `Blocked`, held near it by its pack with a floor between.
    UnderOrOver,
    /// Within reach of the remembered place of a player in sight, with no obstruction.
    AtPlayer,
    /// At the place it last saw or heard one it no longer sees.
    AtEmptyPlace,
    /// Getting nowhere, with an obstruction.
    Blocked,
    /// Getting nowhere, with no block in its way.
    StuckUnobstructed,
    OnItsWay,
    /// A hunter of the reduced tier.
    Far,
    WithoutTarget,
}

impl MobState {
    pub const ALL: [Self; 9] = [
        Self::InAir,
        Self::UnderOrOver,
        Self::AtPlayer,
        Self::AtEmptyPlace,
        Self::Blocked,
        Self::StuckUnobstructed,
        Self::OnItsWay,
        Self::Far,
        Self::WithoutTarget,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::InAir => "in_air",
            Self::UnderOrOver => "under_or_over",
            Self::AtPlayer => "at_player",
            Self::AtEmptyPlace => "at_empty_place",
            Self::Blocked => "blocked",
            Self::StuckUnobstructed => "stuck_unobstructed",
            Self::OnItsWay => "on_its_way",
            Self::Far => "far",
            Self::WithoutTarget => "without_target",
        }
    }
}

/// Mob-ticks by state, counted since the server started: every mob of a tick is in one, so the states of a span of
/// ticks add up to the mobs of each. Beside them, and published with them so that the two are of the same ticks, the
/// mob-ticks the full tier stepped: a mob that waits, falls or walks on the reduced tier is in a state and takes none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MobStates {
    by_state: [u64; MobState::ALL.len()],
    full_steps: u64,
}

impl MobStates {
    pub const fn of(&self, state: MobState) -> u64 {
        self.by_state[state as usize]
    }

    /// The mob-ticks there were: the states' sum.
    pub fn mob_ticks(&self) -> u64 {
        self.by_state.iter().sum()
    }

    /// The mob-ticks of them that were stepped in full.
    pub const fn full_steps(&self) -> u64 {
        self.full_steps
    }

    /// Copies these counts with `state` set to `count`.
    #[must_use]
    pub const fn with(mut self, state: MobState, count: u64) -> Self {
        self.by_state[state as usize] = count;
        self
    }

    pub(crate) fn count(&mut self, state: MobState) {
        self.by_state[state as usize] += 1;
    }

    pub(crate) fn count_full_step(&mut self) {
        self.full_steps += 1;
    }

    /// What was counted after `before`.
    #[must_use]
    pub fn since(&self, before: &Self) -> Self {
        Self {
            by_state: std::array::from_fn(|state| self.by_state[state] - before.by_state[state]),
            full_steps: self.full_steps - before.full_steps,
        }
    }
}

/// What the connections that have ended carried.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EndedTraffic {
    pub connections: u64,
    pub sent_bytes: u64,
    pub received_bytes: u64,
    /// Their ages added up: the time base of the byte totals.
    pub age: Duration,
    /// The highest rate any one of them sent at over its life after the QUIC handshake.
    pub peak_sent_kbit_per_s: u64,
}

/// A snapshot of the server's counters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServerStats {
    pub ticks: u64,
    /// Ticks skipped because the loop fell a whole period or more behind.
    pub missed_ticks: u64,
    /// How late ticks began, against their due time, by the wall clock.
    pub lateness: Distribution,
    /// The sim thread's CPU on each tick's work (`thread_cpu::CLOCK`): what the tick budget is
    /// judged on. A tick whose CPU the system would not tell is not counted, so this may count fewer
    /// than `ticks`.
    pub busy_cpu: Distribution,
    /// Each tick's work by the wall clock: its CPU, its waits for one, and the sim's own waits for a
    /// chunk load not yet done or the generation queue's lock; the host's health beside `busy_cpu`.
    pub busy_wall: Distribution,
    /// The sim thread's CPU on each tick's navigation, which is in `busy_cpu`, on the ticks that have any.
    pub nav_cpu: Distribution,
    /// Jobs the generation threads built: answers for clients and chunks loaded for the sim.
    pub generation_jobs: u64,
    /// A generation thread's CPU on each job it built (`thread_cpu::CLOCK`). A job whose CPU the
    /// system would not tell is not counted, so this may count fewer than `generation_jobs`.
    pub generation_work: Distribution,
    /// Running and final cuts only. Startup publication precedes the scheduler.
    pub checkpoint_capture_cpu: Distribution,
    pub checkpoint_writer_wall: Distribution,
    pub checkpoint_bytes: u64,
    pub checkpoint_failures: u64,
    /// The chunk slots all running and final cuts copied: each cut's are the slots edited since the
    /// cut before.
    pub checkpoint_refreshed: u64,
    /// The most chunk slots one running or final cut copied.
    pub checkpoint_refreshed_max: u64,
    /// Age of the previous confirmed boundary as each periodic result reached the sim.
    pub checkpoint_age: Distribution,
    pub confirmed_game_ms: u64,
    pub sessions_started: u64,
    /// Sessions the client ended with a goodbye.
    pub sessions_ended_clean: u64,
    /// Joins declined, by the server at the hello or for want of a seat or by the client on the
    /// announcement or in the content stage, counted by reason (`Decline::index`). No seat was taken
    /// by any of them.
    pub sessions_declined: [u64; REASONS],
    /// Seats taken now, until the sim has freed each one a client has left.
    pub seats_taken: u64,
    /// Sessions that broke: a lost connection or a protocol breach.
    pub sessions_ended_lost: u64,
    /// Sessions ended because their player joined again: the later join takes the character over, or the wait
    /// for it.
    pub sessions_replaced: u64,
    /// Characters a player new to a full table took the place of.
    pub characters_replaced: u64,
    /// Mob spawns refused because every free actor slot was held back (`SpawnMobError::Held`), apart
    /// from those refused for a full table.
    pub spawns_held: u64,
    /// The shared content sent to clients that asked for it (`ContentWant`), and the bytes of its
    /// messages.
    pub content_sent: u64,
    pub content_bytes_sent: u64,
    /// Answers sent on control streams, chunk and column states and refusals alike, and their bytes.
    pub chunks_served: u64,
    pub chunk_bytes_served: u64,
    /// Answers never sent because the client let the chunk or the column go before they left.
    pub answers_dropped: u64,
    /// Edits that changed a voxel, all told and by cause (`EditCause`); those of `Bash` are the blocks hits broke.
    pub edits_applied: u64,
    pub edits_by_cause: [u64; CAUSES],
    /// Hits mobs dealt blocks, those too weak to damage theirs included.
    pub bash_hits: u64,
    /// Damaged blocks forgotten before their time because the damage table was full.
    pub bash_damage_forgotten: u64,
    /// Blocks hits broke that stayed, the store having refused the edit.
    pub bash_breaks_refused: u64,
    /// Chunks the sim generated itself, on the tick, for a first edit of a chunk it did not hold:
    /// the cost the desk's cap bounds (D-6SOY4R5SXJMLFWWL).
    pub sim_generations: u64,
    /// Builds of players that changed the world, breaks and placings apart.
    pub breaks_applied: u64,
    pub placings_applied: u64,
    /// Builds of players the rules every actor builds by denied, counted by reason (`Denied::index`).
    pub builds_denied: [u64; DENIALS],
    /// Builds the rules allowed but the store refused for lack of a slot or a successor version.
    pub builds_unstored: u64,
    /// Builds made while their player was stalled, as the sim cannot see what they would build on.
    pub builds_stalled: u64,
    /// Builds lost with an input that was refused (`inputs_refused`).
    pub builds_refused: u64,
    /// Ladder actions made while their player was stalled, which acts on nothing.
    pub actions_stalled: u64,
    /// `Builds` outcome datagrams queued to clients' outboxes, and their wire bytes.
    pub builds_datagrams_sent: u64,
    pub builds_bytes_sent: u64,
    /// Movement modes players asked for that the server does not admit for them: the player moves on
    /// as it did, and stays.
    pub modes_denied: u64,
    /// Chunk asks pushed back because the client's ring of them was full: the client was asking
    /// faster than the sim answers, and its control stream waited.
    pub want_pushbacks: u64,
    /// Inputs pushed back because the client's ring of them was full: the client sent more than the
    /// sim takes in a tick, and its input stream waited for the next.
    pub input_pushbacks: u64,
    /// Inputs that reached the sim after the tick they were made for, and so wait for the next
    /// boundary: one of a burst is applied, the newest, and the others are replaced by it.
    pub inputs_late: u64,
    /// Ticks a player stood still for want of chunks its step waits for: its residency was behind.
    pub steps_stalled: u64,
    /// Ticks a mob within the sim's reach of the players lacked a full step because the ground its step reads
    /// was not held yet (it may still have walked on the reduced tier), counted apart from players' stalls.
    pub mobs_waiting: u64,
    /// Ticks a mob lacked a full step because what its step reads was not all within the sim's reach of a
    /// player (it may still have walked on the reduced tier).
    pub mobs_unwanted: u64,
    /// The most ticks in a row any mob has waited for its ground.
    pub mob_wait_longest_ticks: u64,
    /// Ticks a mob held a target, seen or walked to where it was last seen, counted over the mobs.
    pub mobs_hunting: u64,
    /// Voxels the reduced tier read against its allowance, and the most charged to it in a tick
    /// (leaving out reads over held ground). On faceted ground, the units of work its round paid.
    pub reduced_reads: u64,
    pub reduced_reads_most: u64,
    /// Voxels it read of held chunks for falls and checks past a tick's allowance, which no allowance counts.
    pub reduced_held_reads: u64,
    /// Turns the reduced tier served, and the millimetres its mobs walked.
    pub reduced_turns: u64,
    pub reduced_walked_mm: u64,
    /// Ticks of a fall the reduced tier took, counted over the mobs, and ticks a falling mob stayed where it was.
    pub mob_falls: u64,
    pub mob_fall_waits: u64,
    /// Looks of the far tier that found a square it would have read not there, in a standing turn, a fall or a way,
    /// whether the round's cap paid for the look or not. It counts looks and neither mobs nor squares: a mob that
    /// looks again the next tick and misses again is counted again.
    pub mob_square_misses: u64,
    /// Checks of a reduced mob's place that gave it back to the full tier, and those that did not.
    pub mob_promotions: u64,
    pub mob_promotions_held_back: u64,
    /// The longest a standing mob has waited for a due turn's reads in the reduced round, in ticks
    /// (most turns only clear a way; standing mobs waiting for ground to be held, and falls, are not
    /// counted).
    pub mob_check_wait_longest_ticks: u64,
    /// Each tick's longest wait of a standing mob for a due turn's reads in the reduced round (not
    /// waits for ground to be held, nor falls), a tick as a microsecond: the `max` of what came
    /// between two readings is that span's longest, exact below 64 ticks.
    pub mob_check_waits: Distribution,
    /// Completed ticks with at least one mob that has sight in the table, and successful target light
    /// evaluations, read from one atomic word. A mob without sight takes no look, so it moves neither.
    pub hunt: HuntWord,
    /// Target lights whose world light was flooded, and those that reused the world light a
    /// target already had (`HuntWord::perception_lights` counts both).
    pub world_light_floods: u64,
    pub world_light_reuses: u64,
    /// What navigation did, as of the last tick.
    pub nav: NavStats,
    /// What the pack's push did, as of the last tick.
    pub spacing: SpacingStats,
    /// Where the mobs have stood.
    pub mob_states: MobStates,
    /// Herds standing in the table, folded members, and live members belonging to a herd.
    pub herds: HerdStats,
    /// Noises players made, and what the mobs that heard them did.
    pub noises_made: u64,
    pub noises_heard: u64,
    /// Of those heard, the noises a hunter took of its target to re-acquire it, and those that woke a wandering mob:
    /// the rest a hunter took of a target it still held a sight of.
    pub targets_reacquired_by_hearing: u64,
    pub mobs_woken_by_hearing: u64,
    /// The actors within a client's interest, and those in its told set, added up over every tick the sim told a
    /// client of its actors, which are `actors_client_ticks`: the datagrams those ticks took are `actors_parts`.
    pub actors_in_interest: u64,
    pub actors_told: u64,
    pub actors_client_ticks: u64,
    pub actors_parts: u64,
    /// The records of soon actors sent between their turns, on top of what the schedule sends.
    pub actors_repeated: u64,
    /// The actors within a client's interest and not in its told set, added up the same way: those the tick had no
    /// room for, those overload kept out, and those shed.
    pub actors_untold: u64,
    /// Of those, the candidates no shedding could make room for, counted apart from those that wait for a tick
    /// with room.
    pub actors_exhausted: u64,
    /// The actors overload took out of a told set, each a counted departure.
    pub actors_shed: u64,
    /// Perception light evaluations skipped because an in-world chunk or column top of the
    /// target's light box was not held by residency.
    pub perception_unavailable: u64,
    /// Loads the generation threads had not finished when the sim needed them, which it waited for.
    pub load_overruns: u64,
    /// The squares of the map that were being built and fell due, and those of them nobody wanted any
    /// more by then.
    pub squares_made: u64,
    pub squares_unwanted: u64,
    /// The squares that wait to be handed out, and those that are there, as of the last tick.
    pub squares_waiting: u64,
    pub squares_there: u64,
    /// The most ticks a player had wanted a square for when it came.
    pub square_player_wait_longest: u64,
    /// Squares no squares' thread had finished when they were due, which the sim waited for, and
    /// the longest it waited.
    pub square_overruns: u64,
    pub square_overrun_longest: Duration,
    /// The longest a squares' thread waited, over a square it had been handed, for whoever still read what its
    /// slot held.
    pub square_reader_wait_longest: Duration,
    /// Reads that found no square of the map, as of the last tick: a fault of the server's, and 0 in a sound one.
    pub square_faults: u64,
    /// Every chunk around every player that the sim wants held is held, as of the last tick.
    pub residency_settled: bool,
    /// The chunks, and the columns, the clients follow between them, as of the last tick.
    pub chunks_followed: u64,
    pub columns_followed: u64,
    /// Inputs the sim refused: stamped past the content's lead window, or with no room to wait in.
    pub inputs_refused: u64,
    /// Datagrams dropped because the client's outbox was full, which the digests make good.
    pub datagrams_dropped: u64,
    /// The bytes of the datagrams queued to clients' outboxes, each with its envelope as a budget charges it, by
    /// what they carry in the order of `Carried::ALL`.
    pub datagram_bytes: [u64; Carried::ALL.len()],
    /// Everything the server's socket has carried, over `uptime`.
    pub link: MorkLinkStats,
    pub uptime: Duration,
    /// The connections that have a seat now, one reading each.
    pub connections: Vec<Traffic>,
    /// The player of each of `connections`, in the same order.
    pub players: Vec<Fingerprint>,
    pub ended: EndedTraffic,
}

impl ServerStats {
    /// The number of the tick last ended, or of the last period skipped since: a tick's number
    /// counts the periods since the sim began, the ticks run and the periods skipped alike
    /// (D-ACRGUUGY43XFEXGW). Clients hear this tick, or, if it was a period skipped, the next.
    pub fn last_tick(&self) -> u64 {
        self.ticks + self.missed_ticks
    }

    /// Joins declined for any reason.
    pub fn declined(&self) -> u64 {
        self.sessions_declined.iter().sum()
    }

    /// Joins declined for `reason`.
    pub fn declined_for(&self, reason: Decline) -> u64 {
        self.sessions_declined[reason.index()]
    }

    /// Builds of players that changed nothing, for any reason.
    pub fn builds_ignored(&self) -> u64 {
        self.builds_denied.iter().sum::<u64>() + self.builds_unstored + self.builds_stalled + self.builds_refused
    }

    /// Builds the rules denied for `reason`.
    pub fn denied_for(&self, reason: Denied) -> u64 {
        self.builds_denied[reason.index()]
    }

    /// Each reason the rules deny a build for, with the builds denied for it.
    pub fn denials(&self) -> impl Iterator<Item = (Denied, u64)> + '_ {
        Denied::all().into_iter().map(|reason| (reason, self.denied_for(reason)))
    }

    /// The waits for ground and the map's squares, as the stop's lines give them.
    fn fmt_ground(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(
            f,
            "residency: steps stalled {} load overruns {} square overruns {} longest {:.1?}",
            self.steps_stalled, self.load_overruns, self.square_overruns, self.square_overrun_longest
        )?;
        writeln!(
            f,
            "squares: made {} unwanted {} waiting {} there {}; a player's longest wait {} ticks; faults {}",
            self.squares_made,
            self.squares_unwanted,
            self.squares_waiting,
            self.squares_there,
            self.square_player_wait_longest,
            self.square_faults
        )
    }

    /// The edits by what caused them and what hits did, as the stop's lines give them.
    fn fmt_edits(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let by = |cause: EditCause| self.edits_by_cause[cause as usize];
        writeln!(
            f,
            "edits: {} by players, {} by the desk; bashing: hits {} blocks broken {} damage forgotten {} breaks refused {}",
            by(EditCause::Player),
            by(EditCause::Desk),
            self.bash_hits,
            by(EditCause::Bash),
            self.bash_damage_forgotten,
            self.bash_breaks_refused
        )
    }

    /// The mobs' stepping and the actors told, as the stop's lines give them.
    fn fmt_actors(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(
            f,
            "mobs: hunting {} waiting {} not wanted {} mob-ticks, longest wait {} ticks",
            self.mobs_hunting, self.mobs_waiting, self.mobs_unwanted, self.mob_wait_longest_ticks,
        )?;
        writeln!(
            f,
            "reduced: {} voxels read against allowance ({} most in a tick), {} over held ground, {} fall mob-ticks, {} waited, \
             {} without a square",
            self.reduced_reads,
            self.reduced_reads_most,
            self.reduced_held_reads,
            self.mob_falls,
            self.mob_fall_waits,
            self.mob_square_misses,
        )?;
        writeln!(
            f,
            "reduced: {} turns, {} mm walked, longest wait for a turn's reads {} ticks",
            self.reduced_turns, self.reduced_walked_mm, self.mob_check_wait_longest_ticks,
        )?;
        writeln!(f, "promotions: {} moved, {} held back", self.mob_promotions, self.mob_promotions_held_back)?;
        writeln!(
            f,
            "hearing: noises made {} heard {} (targets re-acquired {}, mobs woken {})",
            self.noises_made, self.noises_heard, self.targets_reacquired_by_hearing, self.mobs_woken_by_hearing,
        )?;
        let nav = &self.nav;
        writeln!(
            f,
            "nav: work {} columns built {} builds started {} completed {} (stopped at followers {}) restarted {} discarded {} no-goal {}; \
             routes adopted {} shared {} released {}; slots in use {} released {}, wanted {}, oldest route {} ticks; \
             goal lookups {}; headings asked {}, pursuits without a route {} (edge gone {}, field stopped short {})",
            nav.work_units,
            nav.columns_built,
            nav.builds_started,
            nav.builds_completed,
            nav.builds_stopped,
            nav.builds_restarted,
            nav.builds_discarded,
            nav.builds_without_goal,
            nav.routes_adopted,
            nav.routes_shared,
            nav.routes_released_by_saturation,
            nav.slots_in_use,
            nav.slots_released,
            nav.wanted_goals,
            nav.oldest_route_ticks,
            nav.goal_lookups,
            nav.headings_asked,
            nav.pursuits_without_route,
            nav.pursuits_off_graph,
            nav.followers_missed,
        )?;
        writeln!(f, "spacing: candidates read {} spared {}", self.spacing.candidates, self.spacing.spared)?;
        self.fmt_herds(f)?;
        write!(f, "mob ticks by state:")?;
        for state in MobState::ALL {
            write!(f, " {} {}", state.name(), self.mob_states.of(state))?;
        }
        writeln!(f)?;
        writeln!(
            f,
            "told: client ticks {} parts {}; actors in interest {} told {} untold {} (exhausted {}) shed {} repeated {}",
            self.actors_client_ticks,
            self.actors_parts,
            self.actors_in_interest,
            self.actors_told,
            self.actors_untold,
            self.actors_exhausted,
            self.actors_shed,
            self.actors_repeated
        )
    }

    /// Herd table counts, travel activity, unfolding refusals and folding totals, as the stop's
    /// line gives them.
    fn fmt_herds(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let h = &self.herds;
        let r = &h.refused;
        let fl = &h.folds;
        let sl = &h.stayed_live;
        writeln!(
            f,
            "herds: {} lines, {} folded, {} live ({} far); travelling {} ({} trips); \
             waiting {} ({} lines), longest wait {} ticks; \
             unfolded {} ({} wide); refused: player {} body {} changed {} no ground {} in block {} reads {} \
             no slot {} held {}; folded {} (own {} near {} new {}); stayed live {} (no line {} no room {})",
            h.herds,
            h.folded,
            h.live,
            h.far_from_herd,
            h.travelling,
            h.trips_completed,
            h.waiting,
            h.waiting_herds,
            h.longest_wait_ticks,
            h.unfolded,
            h.unfolded_wide,
            r.player,
            r.body,
            r.changed_ground,
            r.no_ground,
            r.in_block,
            r.reads,
            r.no_slot,
            r.held,
            fl.total(),
            fl.own,
            fl.near,
            fl.new_line,
            sl.total(),
            sl.no_line,
            sl.no_room,
        )
    }
}

/// What a tick of the actors told one client came to: the actors within its interest, those in its told set, the
/// parts (datagrams) it took, those within the interest the set does not hold, of those the ones no shedding made
/// room for, those overload shed, and the records repeated between turns.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ActorsTold {
    pub(crate) in_interest: usize,
    pub(crate) told: usize,
    pub(crate) parts: usize,
    pub(crate) untold: usize,
    pub(crate) exhausted: usize,
    pub(crate) shed: usize,
    pub(crate) repeated: usize,
}

/// What the ticks of actors were made of, added up: how many client ticks, and what each came to.
#[derive(Clone, Copy, Debug, Default)]
struct Tally {
    client_ticks: u64,
    in_interest: u64,
    told: u64,
    parts: u64,
    untold: u64,
    exhausted: u64,
    shed: u64,
    repeated: u64,
}

#[derive(Debug)]
pub(crate) struct Counters {
    started: Instant,
    ticks: AtomicU64,
    missed_ticks: AtomicU64,
    lateness: Histogram,
    busy_cpu: Histogram,
    busy_wall: Histogram,
    nav_cpu: Histogram,
    jobs: AtomicU64,
    work: Histogram,
    checkpoint_capture_cpu: Histogram,
    checkpoint_writer_wall: Histogram,
    checkpoint_age: Histogram,
    checkpoint_bytes: AtomicU64,
    checkpoint_failures: AtomicU64,
    checkpoint_refreshed: AtomicU64,
    checkpoint_refreshed_max: AtomicU64,
    confirmed_game_ms: AtomicU64,
    want_pushbacks: AtomicU64,
    input_pushbacks: AtomicU64,
    inputs_late: AtomicU64,
    steps_stalled: AtomicU64,
    mobs_waiting: AtomicU64,
    mobs_unwanted: AtomicU64,
    mob_wait_longest_ticks: AtomicU64,
    mobs_hunting: AtomicU64,
    reduced_reads: AtomicU64,
    reduced_reads_most: AtomicU64,
    reduced_held_reads: AtomicU64,
    reduced_turns: AtomicU64,
    reduced_walked_mm: AtomicU64,
    mob_falls: AtomicU64,
    mob_fall_waits: AtomicU64,
    mob_square_misses: AtomicU64,
    mob_promotions: AtomicU64,
    mob_promotions_held_back: AtomicU64,
    mob_check_wait_longest_ticks: AtomicU64,
    mob_check_waits: Histogram,
    hunt_word: AtomicU64,
    world_light_floods: AtomicU64,
    world_light_reuses: AtomicU64,
    noises_made: AtomicU64,
    noises_heard: AtomicU64,
    targets_reacquired_by_hearing: AtomicU64,
    mobs_woken_by_hearing: AtomicU64,
    /// Under one lock, so that a snapshot's three are of one tick.
    pursuit: Mutex<(NavStats, SpacingStats, MobStates)>,
    /// Under one lock, so that a snapshot's three herd figures move together.
    herds: Mutex<HerdStats>,
    /// The number of the recording of stages, odd while one is under way: read once a tick without the lock, and
    /// written only under it.
    recording: AtomicU64,
    stages: Mutex<StageLog>,
    told: Mutex<Tally>,
    perception_unavailable: AtomicU64,
    load_overruns: AtomicU64,
    squares_made: AtomicU64,
    squares_unwanted: AtomicU64,
    squares_waiting: AtomicU64,
    squares_there: AtomicU64,
    square_player_wait_longest: AtomicU64,
    square_overruns: AtomicU64,
    square_overrun_longest_ns: AtomicU64,
    square_reader_wait_longest_ns: AtomicU64,
    square_faults: AtomicU64,
    residency_settled: AtomicBool,
    chunks_followed: AtomicU64,
    columns_followed: AtomicU64,
    inputs_refused: AtomicU64,
    datagrams_dropped: AtomicU64,
    datagram_bytes: [AtomicU64; Carried::ALL.len()],
    seats_taken: AtomicU64,
    sessions_started: AtomicU64,
    sessions_ended_clean: AtomicU64,
    sessions_declined: [AtomicU64; REASONS],
    sessions_ended_lost: AtomicU64,
    sessions_replaced: AtomicU64,
    characters_replaced: AtomicU64,
    spawns_held: AtomicU64,
    content_sent: AtomicU64,
    content_bytes_sent: AtomicU64,
    chunks_served: AtomicU64,
    chunk_bytes_served: AtomicU64,
    answers_dropped: AtomicU64,
    edits_by_cause: [AtomicU64; CAUSES],
    bash_hits: AtomicU64,
    bash_damage_forgotten: AtomicU64,
    bash_breaks_refused: AtomicU64,
    sim_generations: AtomicU64,
    breaks_applied: AtomicU64,
    placings_applied: AtomicU64,
    builds_denied: [AtomicU64; DENIALS],
    builds_unstored: AtomicU64,
    builds_stalled: AtomicU64,
    builds_refused: AtomicU64,
    actions_stalled: AtomicU64,
    builds_datagrams_sent: AtomicU64,
    builds_bytes_sent: AtomicU64,
    modes_denied: AtomicU64,
    ended_connections: AtomicU64,
    ended_sent_bytes: AtomicU64,
    ended_received_bytes: AtomicU64,
    ended_age_micros: AtomicU64,
    ended_peak_sent_kbit_per_s: AtomicU64,
}

impl Default for Counters {
    #[allow(clippy::too_many_lines, reason = "one line a counter")]
    fn default() -> Self {
        Self {
            started: Instant::now(),
            ticks: AtomicU64::default(),
            missed_ticks: AtomicU64::default(),
            lateness: Histogram::default(),
            busy_cpu: Histogram::default(),
            busy_wall: Histogram::default(),
            nav_cpu: Histogram::default(),
            jobs: AtomicU64::default(),
            work: Histogram::default(),
            checkpoint_capture_cpu: Histogram::default(),
            checkpoint_writer_wall: Histogram::default(),
            checkpoint_age: Histogram::default(),
            checkpoint_bytes: AtomicU64::default(),
            checkpoint_failures: AtomicU64::default(),
            checkpoint_refreshed: AtomicU64::default(),
            checkpoint_refreshed_max: AtomicU64::default(),
            confirmed_game_ms: AtomicU64::default(),
            want_pushbacks: AtomicU64::default(),
            input_pushbacks: AtomicU64::default(),
            inputs_late: AtomicU64::default(),
            steps_stalled: AtomicU64::default(),
            mobs_waiting: AtomicU64::default(),
            mobs_unwanted: AtomicU64::default(),
            mob_wait_longest_ticks: AtomicU64::default(),
            mobs_hunting: AtomicU64::default(),
            reduced_reads: AtomicU64::default(),
            reduced_reads_most: AtomicU64::default(),
            reduced_held_reads: AtomicU64::default(),
            reduced_turns: AtomicU64::default(),
            reduced_walked_mm: AtomicU64::default(),
            mob_falls: AtomicU64::default(),
            mob_fall_waits: AtomicU64::default(),
            mob_square_misses: AtomicU64::default(),
            mob_promotions: AtomicU64::default(),
            mob_promotions_held_back: AtomicU64::default(),
            mob_check_wait_longest_ticks: AtomicU64::default(),
            mob_check_waits: Histogram::default(),
            hunt_word: AtomicU64::default(),
            world_light_floods: AtomicU64::default(),
            world_light_reuses: AtomicU64::default(),
            noises_made: AtomicU64::default(),
            noises_heard: AtomicU64::default(),
            targets_reacquired_by_hearing: AtomicU64::default(),
            mobs_woken_by_hearing: AtomicU64::default(),
            pursuit: Mutex::default(),
            herds: Mutex::default(),
            recording: AtomicU64::default(),
            stages: Mutex::default(),
            told: Mutex::default(),
            perception_unavailable: AtomicU64::default(),
            load_overruns: AtomicU64::default(),
            squares_made: AtomicU64::default(),
            squares_unwanted: AtomicU64::default(),
            squares_waiting: AtomicU64::default(),
            squares_there: AtomicU64::default(),
            square_player_wait_longest: AtomicU64::default(),
            square_overruns: AtomicU64::default(),
            square_overrun_longest_ns: AtomicU64::default(),
            square_reader_wait_longest_ns: AtomicU64::default(),
            square_faults: AtomicU64::default(),
            residency_settled: AtomicBool::default(),
            chunks_followed: AtomicU64::default(),
            columns_followed: AtomicU64::default(),
            inputs_refused: AtomicU64::default(),
            datagrams_dropped: AtomicU64::default(),
            datagram_bytes: Default::default(),
            seats_taken: AtomicU64::default(),
            sessions_started: AtomicU64::default(),
            sessions_ended_clean: AtomicU64::default(),
            sessions_declined: std::array::from_fn(|_| AtomicU64::default()),
            sessions_ended_lost: AtomicU64::default(),
            sessions_replaced: AtomicU64::default(),
            characters_replaced: AtomicU64::default(),
            spawns_held: AtomicU64::default(),
            content_sent: AtomicU64::default(),
            content_bytes_sent: AtomicU64::default(),
            chunks_served: AtomicU64::default(),
            chunk_bytes_served: AtomicU64::default(),
            answers_dropped: AtomicU64::default(),
            edits_by_cause: Default::default(),
            bash_hits: AtomicU64::default(),
            bash_damage_forgotten: AtomicU64::default(),
            bash_breaks_refused: AtomicU64::default(),
            sim_generations: AtomicU64::default(),
            breaks_applied: AtomicU64::default(),
            placings_applied: AtomicU64::default(),
            builds_denied: std::array::from_fn(|_| AtomicU64::default()),
            builds_unstored: AtomicU64::default(),
            builds_stalled: AtomicU64::default(),
            builds_refused: AtomicU64::default(),
            actions_stalled: AtomicU64::default(),
            builds_datagrams_sent: AtomicU64::default(),
            builds_bytes_sent: AtomicU64::default(),
            modes_denied: AtomicU64::default(),
            ended_connections: AtomicU64::default(),
            ended_sent_bytes: AtomicU64::default(),
            ended_received_bytes: AtomicU64::default(),
            ended_age_micros: AtomicU64::default(),
            ended_peak_sent_kbit_per_s: AtomicU64::default(),
        }
    }
}

impl Counters {
    pub(crate) fn captured(&self, cpu: Option<Duration>, refreshed: usize) {
        if let Some(cpu) = cpu {
            self.checkpoint_capture_cpu.record(cpu);
        }
        let refreshed = u64::try_from(refreshed).unwrap_or(u64::MAX);
        self.checkpoint_refreshed.fetch_add(refreshed, Relaxed);
        self.checkpoint_refreshed_max.fetch_max(refreshed, Relaxed);
    }

    pub(crate) fn published(&self, wall: Duration, bytes: Option<u64>) {
        self.checkpoint_writer_wall.record(wall);
        if let Some(bytes) = bytes {
            self.checkpoint_bytes.fetch_add(bytes, Relaxed);
        } else {
            self.checkpoint_failures.fetch_add(1, Relaxed);
        }
    }

    pub(crate) fn checkpoint_age(&self, age: Duration) {
        self.checkpoint_age.record(age);
    }

    pub(crate) fn confirm(&self, game_ms: u64) {
        self.confirmed_game_ms.store(game_ms, Relaxed);
    }

    pub(crate) fn confirmed_game_ms(&self) -> u64 {
        self.confirmed_game_ms.load(Relaxed)
    }

    #[cfg(test)]
    pub(crate) fn refreshed(&self) -> u64 {
        self.checkpoint_refreshed.load(Relaxed)
    }

    /// Counts a tick: `busy_cpu` is `None` when the system would not tell the sim thread's CPU, or
    /// its clock ran back.
    pub(crate) fn record_tick(&self, lateness: Duration, busy_cpu: Option<Duration>, busy_wall: Duration, missed: u64) {
        self.ticks.fetch_add(1, Relaxed);
        self.missed_ticks.fetch_add(missed, Relaxed);
        self.lateness.record(lateness);
        if let Some(busy_cpu) = busy_cpu {
            self.busy_cpu.record(busy_cpu);
        }
        self.busy_wall.record(busy_wall);
    }

    /// Counts a tick's navigation: `cpu` is `None` when the system would not tell the sim thread's CPU, or its
    /// clock ran back.
    pub(crate) fn record_nav_cpu(&self, cpu: Option<Duration>) {
        if let Some(cpu) = cpu {
            self.nav_cpu.record(cpu);
        }
    }

    /// Counts a job a generation thread built: `work` is `None` when the system would not tell the
    /// thread's CPU, or its clock ran back.
    pub(crate) fn record_work(&self, work: Option<Duration>) {
        self.jobs.fetch_add(1, Relaxed);
        if let Some(work) = work {
            self.work.record(work);
        }
    }

    pub(crate) fn want_pushed_back(&self) {
        self.want_pushbacks.fetch_add(1, Relaxed);
    }

    pub(crate) fn input_pushed_back(&self) {
        self.input_pushbacks.fetch_add(1, Relaxed);
    }

    pub(crate) fn input_late(&self) {
        self.inputs_late.fetch_add(1, Relaxed);
    }

    pub(crate) fn step_stalled(&self) {
        self.steps_stalled.fetch_add(1, Relaxed);
    }

    /// A mob waited this tick, the `in_a_row`th in a row.
    pub(crate) fn mob_waited(&self, in_a_row: u32) {
        self.mobs_waiting.fetch_add(1, Relaxed);
        self.mob_wait_longest_ticks.fetch_max(u64::from(in_a_row), Relaxed);
    }

    pub(crate) fn mob_unwanted(&self) {
        self.mobs_unwanted.fetch_add(1, Relaxed);
    }

    /// The reduced tier's round of a tick: the voxels it read within its allowance and over held ground, the falls
    /// it took and the mobs that waited.
    pub(crate) fn reduced_served(&self, reads: u64, held_reads: u64, falls: u64, waits: u64) {
        self.reduced_held_reads.fetch_add(held_reads, Relaxed);
        self.reduced_reads.fetch_add(reads, Relaxed);
        self.reduced_reads_most.fetch_max(reads, Relaxed);
        self.mob_falls.fetch_add(falls, Relaxed);
        self.mob_fall_waits.fetch_add(waits, Relaxed);
    }

    /// The checks of the reduced tier's round of a tick: the mobs it gave back to the full tier, those it did not,
    /// and the longest a standing mob waited for a due turn's reads in the round (excluding waits for ground to be
    /// held).
    pub(crate) fn reduced_checked(&self, moved: u64, held_back: u64, longest_wait: u64) {
        self.mob_promotions.fetch_add(moved, Relaxed);
        self.mob_promotions_held_back.fetch_add(held_back, Relaxed);
        self.mob_check_wait_longest_ticks.fetch_max(longest_wait, Relaxed);
        self.mob_check_waits.record(Duration::from_micros(longest_wait));
    }

    pub(crate) fn mob_square_misses(&self, misses: u64) {
        self.mob_square_misses.fetch_add(misses, Relaxed);
    }

    pub(crate) fn reduced_turns(&self, turns: u64) {
        self.reduced_turns.fetch_add(turns, Relaxed);
    }

    pub(crate) fn reduced_walked(&self, mm: u64) {
        self.reduced_walked_mm.fetch_add(mm, Relaxed);
    }

    pub(crate) fn mob_hunting(&self) {
        self.mobs_hunting.fetch_add(1, Relaxed);
    }

    pub(crate) fn noise_made(&self) {
        self.noises_made.fetch_add(1, Relaxed);
    }

    /// Counts a noise a hunter took of its target, to find it again.
    pub(crate) fn target_reacquired_by_hearing(&self) {
        self.noises_heard.fetch_add(1, Relaxed);
        self.targets_reacquired_by_hearing.fetch_add(1, Relaxed);
    }

    /// Counts a noise a hunter took of a target it holds a sight of, which finds nothing again.
    pub(crate) fn noise_heard_in_sight(&self) {
        self.noises_heard.fetch_add(1, Relaxed);
    }

    /// Counts a noise that woke a wandering mob.
    pub(crate) fn mob_woken_by_hearing(&self) {
        self.noises_heard.fetch_add(1, Relaxed);
        self.mobs_woken_by_hearing.fetch_add(1, Relaxed);
    }

    pub(crate) fn publish_hunt(&self, word: HuntWord) {
        self.hunt_word.store(word.pack(), Relaxed);
    }

    /// Publishes what navigation and the pack's push have done and where the mobs have stood, as of this tick's end,
    /// all at once: a reader bounds the one's counts by another's tick.
    pub(crate) fn publish_pursuit(&self, nav: NavStats, spacing: SpacingStats, mob_states: MobStates) {
        *self.pursuit.lock().unwrap_or_else(PoisonError::into_inner) = (nav, spacing, mob_states);
    }

    /// Publishes the herd table's line, folded, and live-member counts together.
    pub(crate) fn publish_herds(&self, herds: HerdStats) {
        *self.herds.lock().unwrap_or_else(PoisonError::into_inner) = herds;
    }

    /// Counters with `log`'s room for the stages of ticks.
    pub(crate) fn with_stage_room(log: StageLog) -> Self {
        Self { stages: Mutex::new(log), ..Self::default() }
    }

    /// Keeps the stages from the next tick on, dropping what was kept before; false where there is no room.
    pub(crate) fn record_stages(&self) -> bool {
        let mut log = self.stages.lock().unwrap_or_else(PoisonError::into_inner);
        log.clear();
        // The next odd number, or the next even one where there is no room.
        let next = (self.recording.load(Relaxed) + 1) | 1;
        self.recording.store(if log.has_room() { next } else { next + 1 }, Relaxed);
        log.has_room()
    }

    /// Ends the recording under way, if there is one, and gives a copy of what it kept.
    pub(crate) fn take_stages(&self) -> Option<StageLog> {
        let log = self.stages.lock().unwrap_or_else(PoisonError::into_inner);
        let recording = self.recording_stages()?;
        self.recording.store(recording + 1, Relaxed);
        Some(log.clone())
    }

    /// The number of the recording under way, if there is one.
    pub(crate) fn recording_stages(&self) -> Option<u64> {
        Some(self.recording.load(Relaxed)).filter(|recording| recording % 2 == 1)
    }

    /// Keeps a tick that began in `recording`, with its pursuits and herd placements: all of them,
    /// or none where the log is full, that recording has ended or another holds the log. It never
    /// waits, as the sim calls it.
    pub(crate) fn keep_stages(
        &self,
        recording: u64,
        tick: &TickStages,
        pursuits: impl IntoIterator<Item = Pursued>,
        placements: &[(ActorHandle, MorkPosition)],
    ) {
        let mut log = match self.stages.try_lock() {
            Ok(log) => log,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return,
        };
        if self.recording_stages() == Some(recording) {
            log.keep(tick, pursuits, placements);
        }
    }

    /// Keeps `obstruction` of a tick that began in `recording`, as `keep_stages` keeps the tick: without waiting.
    pub(crate) fn keep_obstruction(&self, recording: u64, obstruction: Obstruction) {
        let mut log = match self.stages.try_lock() {
            Ok(log) => log,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return,
        };
        if self.recording_stages() == Some(recording) {
            log.keep_obstruction(obstruction);
        }
    }

    /// Keeps `told` of a tick that began in `recording`, as `keep_stages` keeps the tick: without waiting.
    pub(crate) fn keep_told(&self, recording: u64, told: ToldTick) {
        let mut log = match self.stages.try_lock() {
            Ok(log) => log,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return,
        };
        if self.recording_stages() == Some(recording) {
            log.keep_told(told);
        }
    }

    /// Counts a target's light made: `reused` says its world light was kept, not flooded again.
    pub(crate) fn target_lit(&self, reused: bool) {
        let counter = if reused { &self.world_light_reuses } else { &self.world_light_floods };
        counter.fetch_add(1, Relaxed);
    }

    /// Counts a tick of actors told one client.
    /// The totals move together under one lock, which only the sim thread takes to write and
    /// a snapshot takes to read, so that a snapshot never holds a tick without its actors.
    pub(crate) fn actors_told(&self, tick: ActorsTold) {
        let mut totals = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        totals.in_interest += tick.in_interest as u64;
        totals.told += tick.told as u64;
        totals.parts += tick.parts as u64;
        totals.untold += tick.untold as u64;
        totals.exhausted += tick.exhausted as u64;
        totals.shed += tick.shed as u64;
        totals.repeated += tick.repeated as u64;
        totals.client_ticks += 1;
    }

    pub(crate) fn perception_unavailable(&self) {
        self.perception_unavailable.fetch_add(1, Relaxed);
    }

    pub(crate) fn load_overruns(&self, count: usize) {
        self.load_overruns.fetch_add(count as u64, Relaxed);
    }

    /// A square that was due: whether somebody still wanted it, and how long a player had.
    pub(crate) fn square_made(&self, wanted: bool, player_waited: Option<u64>) {
        self.squares_made.fetch_add(1, Relaxed);
        self.squares_unwanted.fetch_add(u64::from(!wanted), Relaxed);
        self.square_player_wait_longest.fetch_max(player_waited.unwrap_or(0), Relaxed);
    }

    pub(crate) fn squares_held(&self, waiting: u32, there: u32) {
        self.squares_waiting.store(waiting.into(), Relaxed);
        self.squares_there.store(there.into(), Relaxed);
    }

    /// Reads have found no square of the map `so_far` times.
    pub(crate) fn square_faults(&self, so_far: u64) {
        self.square_faults.store(so_far, Relaxed);
    }

    /// The sim waited `waited` for a square that was due.
    pub(crate) fn square_overrun(&self, waited: Duration) {
        self.square_overruns.fetch_add(1, Relaxed);
        self.square_overrun_longest_ns.fetch_max(u64::try_from(waited.as_nanos()).unwrap_or(u64::MAX), Relaxed);
    }

    /// A square was taken in whose thread had waited this long for readers.
    pub(crate) fn square_reader_waited(&self, waited_ns: u64) {
        self.square_reader_wait_longest_ns.fetch_max(waited_ns, Relaxed);
    }

    pub(crate) fn residency_settled(&self, settled: bool) {
        self.residency_settled.store(settled, Relaxed);
    }

    pub(crate) fn followed(&self, chunks: u64, columns: u64) {
        self.chunks_followed.store(chunks, Relaxed);
        self.columns_followed.store(columns, Relaxed);
    }

    /// Counts a refused input, and the build it `builds` with it.
    pub(crate) fn input_refused(&self, builds: bool) {
        self.inputs_refused.fetch_add(1, Relaxed);
        self.builds_refused.fetch_add(u64::from(builds), Relaxed);
    }

    /// Counts `datagram` in the totals, with its envelope, and in `seat`'s own without: a connection's datagrams share
    /// packets, so only their payloads are parts of what it carried.
    pub(crate) fn datagram_queued(&self, datagram: &[u8], seat: &[AtomicU64; Carried::ALL.len()]) {
        if let Some(carried) = Carried::of(datagram) {
            let charged = datagram.len() + DATAGRAM_ENVELOPE_BYTES;
            self.datagram_bytes[carried as usize].fetch_add(charged as u64, Relaxed);
            seat[carried as usize].fetch_add(datagram.len() as u64, Relaxed);
        }
    }

    pub(crate) fn outbox_dropped(&self) {
        self.datagrams_dropped.fetch_add(1, Relaxed);
    }

    pub(crate) fn seat_taken(&self) {
        self.seats_taken.fetch_add(1, Relaxed);
    }

    pub(crate) fn seat_freed(&self) {
        self.seats_taken.fetch_sub(1, Relaxed);
    }

    pub(crate) fn character_replaced(&self) {
        self.characters_replaced.fetch_add(1, Relaxed);
    }

    pub(crate) fn spawn_held(&self) {
        self.spawns_held.fetch_add(1, Relaxed);
    }

    pub(crate) fn content_sent(&self, bytes: u64) {
        self.content_sent.fetch_add(1, Relaxed);
        self.content_bytes_sent.fetch_add(bytes, Relaxed);
    }

    pub(crate) fn chunk_served(&self, bytes: u64) {
        self.chunks_served.fetch_add(1, Relaxed);
        self.chunk_bytes_served.fetch_add(bytes, Relaxed);
    }

    pub(crate) fn answer_dropped(&self) {
        self.answers_dropped.fetch_add(1, Relaxed);
    }

    pub(crate) fn edit_applied(&self, cause: EditCause) {
        self.edits_by_cause[cause as usize].fetch_add(1, Relaxed);
    }

    pub(crate) fn bash_hit(&self) {
        self.bash_hits.fetch_add(1, Relaxed);
    }

    pub(crate) fn bash_damage_forgotten(&self, blocks: u64) {
        self.bash_damage_forgotten.fetch_add(blocks, Relaxed);
    }

    pub(crate) fn bash_break_refused(&self) {
        self.bash_breaks_refused.fetch_add(1, Relaxed);
    }

    pub(crate) fn sim_generated(&self) {
        self.sim_generations.fetch_add(1, Relaxed);
    }

    pub(crate) fn build_applied(&self, build: Build) {
        let applied = match build {
            Build::Break { .. } | Build::StrikePlant { .. } => &self.breaks_applied,
            Build::Place { .. } => &self.placings_applied,
        };
        applied.fetch_add(1, Relaxed);
    }

    pub(crate) fn build_denied(&self, reason: Denied) {
        self.builds_denied[reason.index()].fetch_add(1, Relaxed);
    }

    pub(crate) fn build_unstored(&self) {
        self.builds_unstored.fetch_add(1, Relaxed);
    }

    pub(crate) fn builds_stalled(&self, count: usize) {
        self.builds_stalled.fetch_add(count as u64, Relaxed);
    }

    pub(crate) fn actions_stalled(&self, count: usize) {
        self.actions_stalled.fetch_add(count as u64, Relaxed);
    }

    pub(crate) fn builds_datagram_sent(&self, bytes: u64) {
        self.builds_datagrams_sent.fetch_add(1, Relaxed);
        self.builds_bytes_sent.fetch_add(bytes, Relaxed);
    }

    pub(crate) fn mode_denied(&self) {
        self.modes_denied.fetch_add(1, Relaxed);
    }

    pub(crate) fn session_started(&self) {
        self.sessions_started.fetch_add(1, Relaxed);
    }

    /// Returns how many sessions have ended, this one included.
    pub(crate) fn session_ended(&self, end: SessionEnd, traffic: Traffic) -> u64 {
        self.ended_connections.fetch_add(1, Relaxed);
        self.ended_sent_bytes.fetch_add(traffic.sent_bytes, Relaxed);
        self.ended_received_bytes.fetch_add(traffic.received_bytes, Relaxed);
        self.ended_age_micros.fetch_add(u64::try_from(traffic.age.as_micros()).unwrap_or(u64::MAX), Relaxed);
        self.ended_peak_sent_kbit_per_s.fetch_max(traffic.sent_kbit_per_s(), Relaxed);
        let ended = match end {
            SessionEnd::Clean => &self.sessions_ended_clean,
            SessionEnd::Declined(reason) => &self.sessions_declined[reason.index()],
            SessionEnd::Lost => &self.sessions_ended_lost,
            SessionEnd::Replaced => &self.sessions_replaced,
        };
        ended.fetch_add(1, Relaxed);
        [&self.sessions_ended_clean, &self.sessions_ended_lost, &self.sessions_replaced]
            .into_iter()
            .chain(&self.sessions_declined)
            .map(|counter| counter.load(Relaxed))
            .sum()
    }

    /// What the sim publishes whole under a lock: the actors told, navigation/pack/mob states, and herd counts.
    fn published_whole(&self) -> (Tally, (NavStats, SpacingStats, MobStates), HerdStats) {
        let told = *self.told.lock().unwrap_or_else(PoisonError::into_inner);
        let pursuit = *self.pursuit.lock().unwrap_or_else(PoisonError::into_inner);
        let herds = *self.herds.lock().unwrap_or_else(PoisonError::into_inner);
        (told, pursuit, herds)
    }

    fn edits_by_cause(&self) -> [u64; CAUSES] {
        std::array::from_fn(|at| self.edits_by_cause[at].load(Relaxed))
    }

    #[allow(clippy::too_many_lines)] // one line per ServerStats field
    pub(crate) fn snapshot(&self, link: MorkLinkStats, seated: Vec<(Fingerprint, Traffic)>) -> ServerStats {
        let (players, connections) = seated.into_iter().unzip();
        let (told, (nav, spacing, mob_states), herds) = self.published_whole();
        // Sampled once, so that the total is the causes' sum while the sim counts on.
        let edits_by_cause = self.edits_by_cause();
        ServerStats {
            ticks: self.ticks.load(Relaxed),
            missed_ticks: self.missed_ticks.load(Relaxed),
            lateness: self.lateness.snapshot(),
            busy_cpu: self.busy_cpu.snapshot(),
            busy_wall: self.busy_wall.snapshot(),
            nav_cpu: self.nav_cpu.snapshot(),
            generation_jobs: self.jobs.load(Relaxed),
            generation_work: self.work.snapshot(),
            checkpoint_capture_cpu: self.checkpoint_capture_cpu.snapshot(),
            checkpoint_writer_wall: self.checkpoint_writer_wall.snapshot(),
            checkpoint_age: self.checkpoint_age.snapshot(),
            checkpoint_bytes: self.checkpoint_bytes.load(Relaxed),
            checkpoint_failures: self.checkpoint_failures.load(Relaxed),
            checkpoint_refreshed: self.checkpoint_refreshed.load(Relaxed),
            checkpoint_refreshed_max: self.checkpoint_refreshed_max.load(Relaxed),
            confirmed_game_ms: self.confirmed_game_ms(),
            want_pushbacks: self.want_pushbacks.load(Relaxed),
            input_pushbacks: self.input_pushbacks.load(Relaxed),
            inputs_late: self.inputs_late.load(Relaxed),
            steps_stalled: self.steps_stalled.load(Relaxed),
            mobs_waiting: self.mobs_waiting.load(Relaxed),
            mobs_unwanted: self.mobs_unwanted.load(Relaxed),
            mob_wait_longest_ticks: self.mob_wait_longest_ticks.load(Relaxed),
            mobs_hunting: self.mobs_hunting.load(Relaxed),
            reduced_reads: self.reduced_reads.load(Relaxed),
            reduced_reads_most: self.reduced_reads_most.load(Relaxed),
            reduced_held_reads: self.reduced_held_reads.load(Relaxed),
            reduced_turns: self.reduced_turns.load(Relaxed),
            reduced_walked_mm: self.reduced_walked_mm.load(Relaxed),
            mob_falls: self.mob_falls.load(Relaxed),
            mob_fall_waits: self.mob_fall_waits.load(Relaxed),
            mob_square_misses: self.mob_square_misses.load(Relaxed),
            mob_promotions: self.mob_promotions.load(Relaxed),
            mob_promotions_held_back: self.mob_promotions_held_back.load(Relaxed),
            mob_check_wait_longest_ticks: self.mob_check_wait_longest_ticks.load(Relaxed),
            mob_check_waits: self.mob_check_waits.snapshot(),
            hunt: HuntWord::unpack(self.hunt_word.load(Relaxed)),
            world_light_floods: self.world_light_floods.load(Relaxed),
            world_light_reuses: self.world_light_reuses.load(Relaxed),
            noises_made: self.noises_made.load(Relaxed),
            noises_heard: self.noises_heard.load(Relaxed),
            targets_reacquired_by_hearing: self.targets_reacquired_by_hearing.load(Relaxed),
            mobs_woken_by_hearing: self.mobs_woken_by_hearing.load(Relaxed),
            nav,
            spacing,
            mob_states,
            herds,
            actors_in_interest: told.in_interest,
            actors_told: told.told,
            actors_client_ticks: told.client_ticks,
            actors_parts: told.parts,
            actors_untold: told.untold,
            actors_exhausted: told.exhausted,
            actors_shed: told.shed,
            actors_repeated: told.repeated,
            perception_unavailable: self.perception_unavailable.load(Relaxed),
            load_overruns: self.load_overruns.load(Relaxed),
            squares_made: self.squares_made.load(Relaxed),
            squares_unwanted: self.squares_unwanted.load(Relaxed),
            squares_waiting: self.squares_waiting.load(Relaxed),
            squares_there: self.squares_there.load(Relaxed),
            square_player_wait_longest: self.square_player_wait_longest.load(Relaxed),
            square_overruns: self.square_overruns.load(Relaxed),
            square_overrun_longest: Duration::from_nanos(self.square_overrun_longest_ns.load(Relaxed)),
            square_reader_wait_longest: Duration::from_nanos(self.square_reader_wait_longest_ns.load(Relaxed)),
            square_faults: self.square_faults.load(Relaxed),
            residency_settled: self.residency_settled.load(Relaxed),
            chunks_followed: self.chunks_followed.load(Relaxed),
            columns_followed: self.columns_followed.load(Relaxed),
            inputs_refused: self.inputs_refused.load(Relaxed),
            datagrams_dropped: self.datagrams_dropped.load(Relaxed),
            datagram_bytes: std::array::from_fn(|at| self.datagram_bytes[at].load(Relaxed)),
            seats_taken: self.seats_taken.load(Relaxed),
            sessions_started: self.sessions_started.load(Relaxed),
            sessions_ended_clean: self.sessions_ended_clean.load(Relaxed),
            sessions_declined: std::array::from_fn(|at| self.sessions_declined[at].load(Relaxed)),
            sessions_ended_lost: self.sessions_ended_lost.load(Relaxed),
            sessions_replaced: self.sessions_replaced.load(Relaxed),
            characters_replaced: self.characters_replaced.load(Relaxed),
            spawns_held: self.spawns_held.load(Relaxed),
            content_sent: self.content_sent.load(Relaxed),
            content_bytes_sent: self.content_bytes_sent.load(Relaxed),
            chunks_served: self.chunks_served.load(Relaxed),
            chunk_bytes_served: self.chunk_bytes_served.load(Relaxed),
            answers_dropped: self.answers_dropped.load(Relaxed),
            edits_applied: edits_by_cause.iter().sum(),
            edits_by_cause,
            bash_hits: self.bash_hits.load(Relaxed),
            bash_damage_forgotten: self.bash_damage_forgotten.load(Relaxed),
            bash_breaks_refused: self.bash_breaks_refused.load(Relaxed),
            sim_generations: self.sim_generations.load(Relaxed),
            breaks_applied: self.breaks_applied.load(Relaxed),
            placings_applied: self.placings_applied.load(Relaxed),
            builds_denied: std::array::from_fn(|at| self.builds_denied[at].load(Relaxed)),
            builds_unstored: self.builds_unstored.load(Relaxed),
            builds_stalled: self.builds_stalled.load(Relaxed),
            builds_refused: self.builds_refused.load(Relaxed),
            actions_stalled: self.actions_stalled.load(Relaxed),
            builds_datagrams_sent: self.builds_datagrams_sent.load(Relaxed),
            builds_bytes_sent: self.builds_bytes_sent.load(Relaxed),
            modes_denied: self.modes_denied.load(Relaxed),
            link,
            uptime: self.started.elapsed(),
            connections,
            players,
            ended: self.ended_traffic(),
        }
    }

    /// What the sessions that have ended carried, summed.
    fn ended_traffic(&self) -> EndedTraffic {
        EndedTraffic {
            connections: self.ended_connections.load(Relaxed),
            sent_bytes: self.ended_sent_bytes.load(Relaxed),
            received_bytes: self.ended_received_bytes.load(Relaxed),
            age: Duration::from_micros(self.ended_age_micros.load(Relaxed)),
            peak_sent_kbit_per_s: self.ended_peak_sent_kbit_per_s.load(Relaxed),
        }
    }
}

impl std::fmt::Display for ServerStats {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "tick: ticks {} missed {}", self.ticks, self.missed_ticks)?;
        writeln!(f, "tick lateness [{}]: {}", clock::WALL, self.lateness)?;
        writeln!(f, "tick busy [{}]: {}", thread_cpu::CLOCK, self.busy_cpu)?;
        writeln!(f, "tick busy [{}]: {}", clock::WALL, self.busy_wall)?;
        writeln!(f, "tick navigation [{}]: {}", thread_cpu::CLOCK, self.nav_cpu)?;
        writeln!(f, "generation work [{}]: jobs {} {}", thread_cpu::CLOCK, self.generation_jobs, self.generation_work)?;
        writeln!(
            f,
            "checkpoints: bytes {} failures {} chunks refreshed {} (most in one cut {}) confirmed game ms {}",
            self.checkpoint_bytes,
            self.checkpoint_failures,
            self.checkpoint_refreshed,
            self.checkpoint_refreshed_max,
            self.confirmed_game_ms
        )?;
        writeln!(f, "checkpoint capture [{}]: {}", thread_cpu::CLOCK, self.checkpoint_capture_cpu)?;
        writeln!(f, "checkpoint writer [{}]: {}", clock::WALL, self.checkpoint_writer_wall)?;
        writeln!(f, "checkpoint age at periodic result [{}]: {}", clock::WALL, self.checkpoint_age)?;
        writeln!(
            f,
            "pressure: want pushbacks {} input pushbacks {} datagrams dropped {}",
            self.want_pushbacks, self.input_pushbacks, self.datagrams_dropped
        )?;
        writeln!(
            f,
            "inputs: late {} refused {}; movement modes denied {}",
            self.inputs_late, self.inputs_refused, self.modes_denied
        )?;
        self.fmt_ground(f)?;
        self.fmt_actors(f)?;
        writeln!(
            f,
            "sessions: started {} clean {} declined {} lost {} replaced {}; characters replaced {}; spawns held {}",
            self.sessions_started,
            self.sessions_ended_clean,
            self.declined(),
            self.sessions_ended_lost,
            self.sessions_replaced,
            self.characters_replaced,
            self.spawns_held
        )?;
        let by = |reason: Decline| self.sessions_declined[reason.index()];
        writeln!(
            f,
            "declined by reason: protocol {} worldgen {} server full {} asset pack missing {} content unusable {} \
             content mismatch {} too many actors {} no view distance fits {}",
            by(Decline::ProtocolDigest),
            by(Decline::WorldgenVersion),
            by(Decline::ServerFull),
            by(Decline::AssetPackMissing),
            by(Decline::ContentUnusable),
            by(Decline::ContentMismatch),
            by(Decline::TooManyActors),
            by(Decline::NoViewDistanceFits)
        )?;
        writeln!(f, "content: sent {} ({} bytes)", self.content_sent, self.content_bytes_sent)?;
        writeln!(
            f,
            "world: chunks served {} ({} bytes), answers dropped {}, edits applied {} ({} chunks generated on the tick), \
             followed {} chunks {} columns",
            self.chunks_served,
            self.chunk_bytes_served,
            self.answers_dropped,
            self.edits_applied,
            self.sim_generations,
            self.chunks_followed,
            self.columns_followed
        )?;
        self.fmt_edits(f)?;
        write!(
            f,
            "builds: applied {} breaks {} placings; ignored {} while stalled, {} with their input refused, \
             {} with the store full, denied",
            self.breaks_applied, self.placings_applied, self.builds_stalled, self.builds_refused, self.builds_unstored
        )?;
        for (reason, denied) in self.denials() {
            write!(f, " {reason:?} {denied}")?;
        }
        writeln!(f, "; outcomes {} datagrams {} bytes", self.builds_datagrams_sent, self.builds_bytes_sent)?;
        writeln!(
            f,
            "connections: ended {} sent {} bytes received {} bytes in {} ms, peak send {} kbit/s",
            self.ended.connections,
            self.ended.sent_bytes,
            self.ended.received_bytes,
            self.ended.age.as_millis(),
            self.ended.peak_sent_kbit_per_s
        )?;
        write!(
            f,
            "link: sent {} datagrams {} bytes, received {} datagrams {} bytes, dropped {} ({} by the rate limit), over {} ms",
            self.link.datagrams_sent,
            self.link.bytes_sent,
            self.link.datagrams_received,
            self.link.bytes_received,
            self.link.datagrams_dropped,
            self.link.datagrams_tail_dropped,
            self.uptime.as_millis()
        )
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::sync::atomic::Ordering::Relaxed;

    use super::*;
    use crate::stages::{RouteAges, Stage};

    fn keep(counters: &Counters, recording: u64, tick: u64, mob: ActorHandle) {
        let cpu = [Duration::ZERO; Stage::COUNT];
        let figures = TickStages {
            tick,
            busy_cpu: Duration::ZERO,
            spin: Duration::ZERO,
            cpu,
            routes: RouteAges::default(),
            lit: 0,
            told: 0,
            edits: crate::stages::EditCounts::default(),
            answers_started: 0,
            chunks_sent: 0,
            squares: crate::stages::SquareTick::default(),
            bashes: crate::stages::BashCounts::default(),
            herds: crate::stages::HerdCounts::default(),
            herd_parts: crate::stages::HerdParts::default(),
            full_care_checks: 0,
            edited_chunks: 0,
            states: MobStates::default(),
        };
        counters.keep_stages(recording, &figures, [(mob, true)], &[]);
    }

    #[test]
    fn a_tick_that_runs_while_the_log_is_taken_is_in_no_recording() {
        let mob = ActorHandle { id: 0, generation: 1 };
        let counters = Counters::with_stage_room(StageLog::new(2, 1));
        assert!(counters.record_stages());
        let began = counters.recording_stages().expect("recording");
        let taken = counters.take_stages().expect("recording");
        keep(&counters, began, 1, mob);
        assert!(taken.ticks().is_empty() && taken.pursuit(mob).is_none());
        assert!(counters.record_stages());
        keep(&counters, began, 1, mob);
        let next = counters.take_stages().expect("recording");
        assert!(next.ticks().is_empty() && next.pursuit(mob).is_none(), "a tick that began before the recording");
    }

    #[test]
    fn a_tick_that_finds_the_log_held_is_left_out_whole_without_waiting() {
        let [first, held_out, last] = [0, 1, 2].map(|id| ActorHandle { id, generation: 1 });
        let counters = Arc::new(Counters::with_stage_room(StageLog::new(3, 3)));
        assert!(counters.record_stages());
        let recording = counters.recording_stages().expect("recording");
        keep(&counters, recording, 1, first);
        let held = counters.stages.lock().expect("no panic under it");
        let (done, returned) = std::sync::mpsc::channel();
        let sim = counters.clone();
        std::thread::spawn(move || {
            keep(&sim, recording, 2, held_out);
            done.send(()).expect("the test waits");
        });
        returned.recv_timeout(Duration::from_secs(10)).expect("keeping a tick waited for the log"); // wall: guard
        drop(held);
        keep(&counters, recording, 3, last);
        let log = counters.take_stages().expect("recording");
        assert_eq!(log.ticks().iter().map(|tick| tick.tick).collect::<Vec<_>>(), [1, 3]);
        assert_eq!([first, held_out, last].map(|mob| log.pursuit(mob).is_some()), [true, false, true]);
    }

    #[test]
    fn a_snapshot_of_the_actors_told_holds_every_client_tick_with_its_actors() {
        let counters = Arc::new(Counters::default());
        let done = Arc::new(AtomicBool::new(false));
        let writer = {
            let (counters, done) = (counters.clone(), done.clone());
            std::thread::spawn(move || {
                for _ in 0..200_000 {
                    let tick = ActorsTold {
                        in_interest: 136,
                        told: 31,
                        parts: 2,
                        untold: 105,
                        exhausted: 4,
                        shed: 3,
                        repeated: 5,
                    };
                    counters.actors_told(tick);
                }
                done.store(true, Relaxed);
            })
        };
        while !done.load(Relaxed) {
            let stats = counters.snapshot(MorkLinkStats::default(), Vec::new());
            assert_eq!(
                stats.actors_in_interest,
                136 * stats.actors_client_ticks,
                "interest keeps pace with client ticks"
            );
            assert_eq!(stats.actors_told, 31 * stats.actors_client_ticks, "told keeps pace with client ticks");
            assert_eq!(stats.actors_parts, 2 * stats.actors_client_ticks, "parts keep pace with client ticks");
            assert_eq!(stats.actors_untold, 105 * stats.actors_client_ticks, "untold keeps pace with client ticks");
            assert_eq!(stats.actors_exhausted, 4 * stats.actors_client_ticks, "exhausted keeps pace with client ticks");
            assert_eq!(stats.actors_shed, 3 * stats.actors_client_ticks, "shed keeps pace with client ticks");
            assert_eq!(stats.actors_repeated, 5 * stats.actors_client_ticks, "repeats keep pace with client ticks");
        }
        writer.join().expect("writer ends");
        let stats = counters.snapshot(MorkLinkStats::default(), Vec::new());
        assert_eq!(
            (stats.actors_client_ticks, stats.actors_in_interest, stats.actors_told),
            (200_000, 27_200_000, 6_200_000)
        );
    }

    #[test]
    fn herd_refusals_since_subtracts_saturating_and_total_sums_all_reasons() {
        let before = HerdRefusals {
            player: 10,
            body: 2,
            changed_ground: 5,
            no_ground: 3,
            in_block: 7,
            reads: 1,
            no_slot: 4,
            held: 2,
        };
        let after = HerdRefusals {
            player: 13,
            body: 1,
            changed_ground: 5,
            no_ground: 9,
            in_block: 11,
            reads: 6,
            no_slot: 12,
            held: 9,
        };
        let delta = after.since(&before);
        assert_eq!(
            delta,
            HerdRefusals {
                player: 3,
                body: 0,
                changed_ground: 0,
                no_ground: 6,
                in_block: 4,
                reads: 5,
                no_slot: 8,
                held: 7
            }
        );
        assert_eq!(delta.total(), 33);
        assert_eq!(HerdRefusals::default().total(), 0);
    }
}
