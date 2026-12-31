//! The player's own walk as the core runs it: which tick each input is stamped for, and where the player is
//! shown, which is where the server will say it stands by that tick (`mork_core::predict`). The client's
//! controls come in once a frame; whether an input goes with them, and the pose that follows, are the
//! core's to say, so that no second sender or second replay is made anywhere.

use mork_core::actors::position::MorkPosition;
use mork_core::build::{Aim, BuildKind, Look};
use mork_core::content::MorkHabitusTable;
use mork_core::held::Held;
use mork_core::movement::{ActorState, MorkMovementMode, step_seconds};
use mork_core::predict::{
    Base, Builds, Crowd, MorkBuildCounts, MorkBuildRollup, MorkPredictionCounts, Predictor, Rules, Schedule, Sent,
    Shown, Stamp, Terrain,
};
use mork_core::protocol::{ActorsHeader, BuildOutcome, ChunkEntry};
use mork_core::replica::{ChunkHeld, Replica};
use mork_core::world::ChunkPos;
use mork_core::world::block::MorkBlockTable;

/// What the walk's inputs and predicted builds came to, as the view shows it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkPrediction {
    /// The transport's smoothed round trip, in nanoseconds; 0 until it has a sample.
    pub rtt_ns: u64,
    /// The lead the last input was stamped with, in ticks, and how many stamps the server's allowance cut short.
    pub lead_ticks: u32,
    pub clipped: u64,
    /// How many inputs wait for the server to apply them.
    pub pending: u32,
    /// How many predicted builds are still tracked (pending, applied, or waiting for their chunk version).
    pub pending_builds: u32,
    /// 1 when a build sent now would be judged by the replay (`Predictor::live`), 0 otherwise.
    pub live: u8,
    /// What the replays came to.
    pub counts: MorkPredictionCounts,
    /// What the predicted builds came to.
    pub builds: MorkBuildCounts,
    /// Rolled-up predicted-build totals derived from `builds`.
    pub builds_rollup: MorkBuildRollup,
}

/// The pose to show the player, and how long after the one shown before it.
#[derive(Clone, Copy, Debug)]
pub struct Showing {
    pub pose: ActorState,
    /// Seconds since the pose shown before this one, to judge how far it may have moved.
    pub seconds: f32,
}

pub struct Walking {
    predictor: Predictor,
    schedule: Schedule,
    stale_after_ticks: u32,
    /// The kind of actor the player is, as the server last told it.
    kind: Option<u8>,
    /// What the server last said of the player, exactly: the pose to show where it cannot be predicted from, which is
    /// the one the predictor publishes for it. Aiming is from the told grid's rounding of it (`MorkPlayer::told_position`).
    heard: Option<ActorState>,
    /// The tick the pose shown last is for.
    shown_tick: Option<u64>,
    /// Last shown-slot wait, overlay and remesh totals read from the current world's `Replica`, for delta syncing.
    replica_shown_waits: u64,
    replica_shown_wait_ns_total: u64,
    replica_overlay_jobs: u64,
    replica_shown_remeshes: u64,
}

impl Walking {
    /// A walk that has heard nothing, whose inputs lead `lead_margin_ticks` further than a round trip asks.
    pub const fn new(lead_margin_ticks: u32) -> Self {
        Self {
            predictor: Predictor::new(),
            schedule: Schedule::new(lead_margin_ticks),
            stale_after_ticks: 0,
            kind: None,
            heard: None,
            shown_tick: None,
            replica_shown_waits: 0,
            replica_shown_wait_ns_total: 0,
            replica_overlay_jobs: 0,
            replica_shown_remeshes: 0,
        }
    }

    /// A join, whose server lets an intent go on for `stale_after_ticks` steps: nothing of the last session is kept
    /// but the lead's margin, which is the client's own.
    pub fn begin_session(&mut self, stale_after_ticks: u32) {
        *self = Self { stale_after_ticks, ..Self::new(self.schedule.margin()) };
    }

    /// The server put the player somewhere or faced it: what was sent is of a place left, and no input is
    /// stamped for a tick before the send horizon of the new placement, though one attempt for a clock holds still.
    pub fn restart(&mut self) {
        self.predictor.reset();
        self.schedule.restart();
        self.heard = None;
        self.shown_tick = None;
    }

    /// A world of `table`'s blocks is held, in which the player's builds are predicted up to `predicted_builds` at once
    /// (`MorkSessionSpec::predicted_builds`).
    pub fn begin_world(&mut self, predicted_builds: u32, table: &MorkBlockTable) {
        self.predictor.begin_world(predicted_builds, table);
        self.replica_shown_waits = 0;
        self.replica_shown_wait_ns_total = 0;
        self.replica_overlay_jobs = 0;
        self.replica_shown_remeshes = 0;
    }

    /// The world session ended while the connection stays up: drop what belongs to that world's replay,
    /// keeping the connection's schedule, actor kind, rules and counts.
    pub fn end_world(&mut self) {
        self.predictor.end_world();
        self.heard = None;
        self.shown_tick = None;
        self.replica_shown_waits = 0;
        self.replica_shown_wait_ns_total = 0;
        self.replica_overlay_jobs = 0;
        self.replica_shown_remeshes = 0;
    }

    /// The session ended: nothing is replayed or stamped until the next welcome. The lead's margin is the client's
    /// own, so it stays.
    pub fn end_session(&mut self) {
        *self = Self::new(self.schedule.margin());
    }

    /// Clears the replay counters and high-waters at a measured or settled window's start, keeping the ring and horizon.
    pub fn clear_counts(&mut self, replica: Option<&mut Replica>) {
        self.predictor.clear_counts();
        self.schedule.clear_clipped();
        if let Some(replica) = replica {
            replica.clear_shown_peaks();
            self.replica_shown_waits = replica.shown_slot_waits();
            self.replica_shown_wait_ns_total = replica.shown_slot_wait_ns_total();
            self.replica_overlay_jobs = replica.overlay_jobs();
            self.replica_shown_remeshes = replica.shown_remeshes();
            self.predictor.sync_shown_stats(replica.shown_slots_high_water(), 0, 0, 0, 0, 0);
        }
    }

    /// The server tells the player is an actor of `kind`, whose habitus its steps are of.
    pub fn hear_kind(&mut self, kind: u8) {
        self.kind = Some(kind);
    }

    /// The rules of a step for the player, on a server ticking at `tick_hz`; none until the server has told what
    /// kind of actor the player is, nor for a kind the content has no habitus for.
    pub fn rules<'a>(&self, habitus: &'a MorkHabitusTable, tick_hz: u32) -> Option<Rules<'a>> {
        Some(Rules {
            habitus: habitus.of(self.kind?)?,
            step_seconds: step_seconds(tick_hz),
            stale_after_ticks: self.stale_after_ticks,
        })
    }

    /// The attempt for `clock` (`Schedule::claim`).
    pub fn claim(&mut self, clock: u64, allowed: u32, tick_hz: u32, rtt_ns: Option<u64>) -> Stamp {
        self.schedule.claim(clock, allowed, tick_hz, rtt_ns)
    }

    /// The account of the predicted builds (`Predictor::builds`).
    pub fn builds(&self) -> &Builds {
        self.predictor.builds()
    }

    /// An input was queued, whoever stamped it.
    pub fn record(&mut self, sent: Sent) {
        self.predictor.record(sent);
    }

    /// The player is shown up to `tick`, for the inputs recorded: the pose to show, if there is one to go on from.
    pub fn extend<T: Terrain + Crowd>(&mut self, tick: u64, rules: &Rules<'_>, terrain: &T) -> Option<Showing> {
        let shown = self.predictor.extend(tick, rules, terrain)?;
        Some(self.showing(shown, tick, rules.step_seconds))
    }

    /// The server's word on the player: the replay goes on from it to the horizon of the inputs stamped.
    pub fn heard<T: Terrain + Crowd>(
        &mut self,
        header: &ActorsHeader,
        told: ActorState,
        rules: &Rules<'_>,
        terrain: &T,
    ) -> Showing {
        // The actor's record has the mode and not the rest of its climb: the header tells that, for the player alone.
        let told = ActorState {
            grab_pending: header.grab_pending,
            ladder: header.ladder.filter(|_| told.mode == MorkMovementMode::Climb),
            ..told
        };
        let held = Held::from_wire(header.held, told.yaw, told.pitch, self.stale_after_ticks);
        // The replay goes on from the body exactly as the server holds it, and not as the record's grid rounds it.
        let exact = ActorState {
            position: MorkPosition { offset: header.exact.offset, ..told.position },
            velocity: header.exact.velocity,
            ..told
        };
        let base = Base {
            tick: header.tick,
            state: exact,
            held,
            applied_seq: header.applied_seq,
            refused_seq: header.refused_seq,
            stalled_seq: header.stalled_seq,
        };
        self.heard = Some(exact);
        let target = self.schedule.horizon().unwrap_or(header.tick);
        let shown = self.predictor.rebase(&base, target, rules, terrain);
        self.showing(shown, header.tick, rules.step_seconds)
    }

    /// The server's word that a stall took the inputs through `header.stalled_seq` that it had not applied, heard
    /// before a later word replaces it in the pump: the replay of the later word must still drop what it dropped.
    pub fn stalled(&mut self, header: &ActorsHeader) {
        self.predictor.strip_stalled(header.applied_seq, header.stalled_seq);
    }

    /// An edit the session's stream told of (`Predictor::hear`).
    pub fn hear(&mut self, edit: &ChunkEntry) {
        self.predictor.hear(edit);
    }

    /// Lets go of entries whose chunk the replica no longer tracks, and of landed ones whose version
    /// the replica now holds resident (`Predictor::leave`).
    pub fn leave(&mut self, held: impl FnMut(ChunkPos) -> ChunkHeld) {
        self.predictor.leave(held);
    }

    /// Lets go of every entry belonging to `chunk` (`Predictor::leave_chunk`).
    pub fn leave_chunk(&mut self, chunk: ChunkPos) {
        self.predictor.leave_chunk(chunk);
    }

    /// The chunk of the tracked build `seq`, if any.
    pub fn build_chunk(&self, seq: u32) -> Option<ChunkPos> {
        self.predictor.entry(seq).map(|entry| entry.build.at().chunk())
    }

    /// Active 4-bit speculative plant removal mask for `column` (`Predictor::predicted_plant_mask`).
    pub fn predicted_plant_mask(&self, column: mork_core::world::ColumnPos) -> u8 {
        self.predictor.predicted_plant_mask(column)
    }

    /// Syncs the replica's shown slots with the entries currently writing the view, and updates the
    /// shown-slot high-water mark, wait counts/durations, and overlay/remesh job counts in
    /// `MorkBuildCounts`.
    pub fn sync_overlays(&mut self, replica: &mut Replica) {
        self.predictor.sync_overlays(replica);
        let waits = replica.shown_slot_waits();
        let wait_ns = replica.shown_slot_wait_ns_total();
        let overlays = replica.overlay_jobs();
        let remeshes = replica.shown_remeshes();
        let waits_delta = waits.saturating_sub(self.replica_shown_waits);
        let wait_ns_delta = wait_ns.saturating_sub(self.replica_shown_wait_ns_total);
        let overlays_delta = overlays.saturating_sub(self.replica_overlay_jobs);
        let remeshes_delta = remeshes.saturating_sub(self.replica_shown_remeshes);
        self.replica_shown_waits = waits;
        self.replica_shown_wait_ns_total = wait_ns;
        self.replica_overlay_jobs = overlays;
        self.replica_shown_remeshes = remeshes;
        self.predictor.sync_shown_stats(
            replica.shown_slots_high_water(),
            waits_delta,
            wait_ns_delta,
            replica.shown_slot_wait_ns_max(),
            overlays_delta,
            remeshes_delta,
        );
    }

    /// The habitus of the kind the server told the player is of, or of the content's player before it has.
    pub fn habitus_of<'a>(&self, habitus: &'a MorkHabitusTable) -> &'a mork_core::content::MorkHabitus {
        self.kind.and_then(|kind| habitus.of(kind)).unwrap_or_else(|| habitus.player())
    }

    /// What the player aims at looking along `look` (`Predictor::aim`): from where the server will be told the
    /// player stands at the horizon, and from `server`, the player as told, where the server's own is what is shown.
    pub fn aim<T: Terrain>(
        &self,
        habitus: &MorkHabitusTable,
        look: Look,
        server: &ActorState,
        terrain: &T,
    ) -> Option<Aim> {
        self.predictor.aim(self.habitus_of(habitus), look, server, terrain)
    }

    /// The pose `shown` says, from the server's word where it names none, at `tick` unless the replay is further.
    fn showing(&mut self, shown: Shown, tick: u64, step_seconds: f32) -> Showing {
        let (pose, tick) = match shown {
            Shown::Predicted(pose) => (pose, self.predictor.horizon().unwrap_or(tick)),
            Shown::Authority(_) => (self.heard.expect("a pose is heard before it is replayed"), tick),
        };
        let behind = self.shown_tick.map_or(0, |last| tick.saturating_sub(last));
        self.shown_tick = Some(tick);
        // A few ticks between two poses shown, at most.
        #[allow(clippy::cast_precision_loss)]
        let seconds = behind.min(u64::from(u16::MAX)) as f32 * step_seconds;
        Showing { pose, seconds }
    }

    /// Takes the newest build whose first judgement allows the own strike to play (`Predictor::take_strike`).
    pub fn take_strike(&mut self) -> Option<(u32, BuildKind)> {
        self.predictor.take_strike()
    }

    /// Matches a server build outcome against tracked builds (`Predictor::on_build_outcome`).
    /// Returns whether a newly seen pending refusal fenced the predictor.
    pub fn on_build_outcome(&mut self, outcome: BuildOutcome) -> bool {
        self.predictor.on_build_outcome(outcome)
    }

    /// Publishes a fenced fallback to the server's last told pose when a refusal fenced the predictor
    /// in a pump that received no fresh `Actors` frame for the player.
    pub fn fenced_fallback(&mut self) -> Option<Showing> {
        let pose = self.heard?;
        self.predictor.fall_back_fenced(pose);
        self.shown_tick = Some(self.predictor.frame_tick());
        Some(Showing { pose, seconds: 0.0 })
    }

    /// The view's account of the walk and predicted builds.
    pub fn prediction(&self, rtt_ns: Option<u64>) -> MorkPrediction {
        let builds = *self.predictor.build_counts();
        MorkPrediction {
            rtt_ns: rtt_ns.unwrap_or(0),
            lead_ticks: self.schedule.lead(),
            clipped: self.schedule.clipped(),
            pending: u32::try_from(self.predictor.pending()).unwrap_or(u32::MAX),
            pending_builds: u32::try_from(self.predictor.pending_builds()).unwrap_or(u32::MAX),
            live: u8::from(self.predictor.live()),
            counts: *self.predictor.counts(),
            builds,
            builds_rollup: builds.rollup(),
        }
    }

    #[cfg(test)]
    pub fn entry(&self, seq: u32) -> Option<mork_core::predict::Entry> {
        self.predictor.entry(seq)
    }

    #[cfg(test)]
    pub fn land(&mut self, seq: u32, version: u32) -> bool {
        self.predictor.land(seq, version)
    }
}

#[cfg(test)]
mod tests;
