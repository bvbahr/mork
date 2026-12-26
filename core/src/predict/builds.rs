//! The builds the player has sent and the server has not yet settled: what the client made of each
//! when it was judged, and where each stands. The table is the predictor's, beside its replay ring;
//! the replica is never written. An entry that writes the view lays its block over what the replica
//! holds, in the replay's collision, in the judge's reads and in the aim (`view`).
//!
//! The entries are kept sorted by chunk and then by sequence number, so that a query for a voxel
//! looks only at the entries of its chunk, and entries at one voxel apply in the order they were sent.
//! The table is as large as the content says (`world.predicted_builds`), at most `MAX_PREDICTED_BUILDS`:
//! it allocates nothing, and a build sent with the table full is not tracked.

use std::fmt;

use crate::build::{Build, BuildKind, Denied};
use crate::content::MAX_PREDICTED_BUILDS;
use crate::protocol::BUILD_OUTCOME_REPEATS;
use crate::replica::ChunkHeld;
use crate::session::OverlayVoxel;
use crate::world::block::AIR;
use crate::world::voxel::{PLAYER_WORK, Voxel};
use crate::world::{ChunkPos, VoxelPos};

/// The table's room in entries.
const TABLE: usize = MAX_PREDICTED_BUILDS as usize;

/// How many `Denied` reasons there are, for the per-reason tables in `MorkBuildCounts`.
pub const DENIED_REASONS: usize = 8;
const _: () = assert!(DENIED_REASONS == Denied::all().len());

/// Nanoseconds in a microsecond, for reporting wait durations.
const NANOS_PER_MICRO: u64 = 1_000;

/// Rolled-up predicted-build totals derived from `MorkBuildCounts`, saturating.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct MorkBuildRollup {
    /// Builds sent without a client guess, across every cause.
    pub unjudged: u64,
    /// Builds whose first judgement was denied, across every reason.
    pub judged_denied: u64,
    /// Server denial outcomes matched to tracked builds, across every reason.
    pub outcomes_denied: u64,
    /// Server outcomes heard across every kind and reason.
    pub outcomes_heard: u64,
    /// Builds whose client judgement disagreed with the server outcome, across every reason.
    pub mispredicted: u64,
}

/// Formats a `MorkBuildCounts` as the predicted-builds summary line (`builds predicted: ...\n`).
///
/// cbindgen:ignore
pub struct BuildReportLine<'a>(pub &'a MorkBuildCounts);

impl fmt::Display for BuildReportLine<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let builds = self.0;
        let rollup = builds.rollup();
        writeln!(
            f,
            "builds predicted: sent {}, judged {} landed / {} denied / {} unjudged \
             ({} fallback / {} unready / {} crowded / {} full-frame / {} no-slot / {} table-full), \
             outcomes {} landed / {} denied / {} unstored / {} dropped / {} refused, \
             rollbacks {}, mispredicted {}, missed {}, overlays {}, remeshes {}, \
             slots peak {}, waits {} (total {} us, max {} us)",
            builds.sent,
            builds.judged_landed,
            rollup.judged_denied,
            rollup.unjudged,
            builds.unjudged_fallback,
            builds.unjudged_unready,
            builds.unjudged_crowded,
            builds.unjudged_full_frame,
            builds.unjudged_no_slot,
            builds.unjudged_table_full,
            builds.outcomes_landed,
            rollup.outcomes_denied,
            builds.outcomes_unstored,
            builds.outcomes_dropped,
            builds.outcomes_refused,
            builds.rollbacks,
            rollup.mispredicted,
            builds.missed,
            builds.overlay_jobs,
            builds.shown_remeshes,
            builds.shown_slots_high_water,
            builds.shown_slot_waits,
            builds.shown_slot_wait_ns_total / NANOS_PER_MICRO,
            builds.shown_slot_wait_ns_max / NANOS_PER_MICRO,
        )
    }
}

/// What the predicted builds came to: counts, saturating, and no trace.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct MorkBuildCounts {
    /// Builds sent while a world was held.
    pub sent: u64,
    /// Builds whose first judgement was landed.
    pub judged_landed: u64,
    /// Builds whose first judgement was denied, indexed by `Denied::index`.
    pub judged_denied: [u64; 8],
    /// Builds sent without a guess, by cause.
    pub unjudged_fallback: u64,
    pub unjudged_unready: u64,
    pub unjudged_crowded: u64,
    pub unjudged_full_frame: u64,
    pub unjudged_no_slot: u64,
    pub unjudged_table_full: u64,
    /// Server outcomes matched to tracked builds.
    pub outcomes_landed: u64,
    pub outcomes_denied: [u64; 8],
    pub outcomes_unstored: u64,
    pub outcomes_dropped: u64,
    pub outcomes_refused: u64,
    /// Mispredictions: judged landed but server denied (by reason), or judged denied but server landed.
    pub mispredicted_denied: [u64; 8],
    pub mispredicted_landed: u64,
    /// Server denials of builds whose stamp followed the previous input's stamp by more than one tick.
    pub denials_after_stamp_gap: u64,
    /// Landed guesses undone by a server denial, unstored, dropped or refused outcome.
    pub rollbacks: u64,
    /// Tracked builds whose outcome was never heard before cover + R + 1 ticks.
    pub missed: u64,
    /// High-water marks.
    pub entries_high_water: u32,
    pub shown_slots_high_water: u32,
    /// Shown-slot rebuilds that waited (building, both slots pinned, or pool empty) and their durations.
    pub shown_slot_waits: u64,
    pub shown_slot_wait_ns_total: u64,
    pub shown_slot_wait_ns_max: u64,
    /// Completed `JobKind::Overlay` worker jobs for predicted builds.
    pub overlay_jobs: u64,
    /// Completed mesh worker jobs that read at least one shown slot (own or neighbour).
    pub shown_remeshes: u64,
}

impl MorkBuildCounts {
    pub const NONE: Self = Self {
        sent: 0,
        judged_landed: 0,
        judged_denied: [0; DENIED_REASONS],
        unjudged_fallback: 0,
        unjudged_unready: 0,
        unjudged_crowded: 0,
        unjudged_full_frame: 0,
        unjudged_no_slot: 0,
        unjudged_table_full: 0,
        outcomes_landed: 0,
        outcomes_denied: [0; DENIED_REASONS],
        outcomes_unstored: 0,
        outcomes_dropped: 0,
        outcomes_refused: 0,
        mispredicted_denied: [0; DENIED_REASONS],
        mispredicted_landed: 0,
        denials_after_stamp_gap: 0,
        rollbacks: 0,
        missed: 0,
        entries_high_water: 0,
        shown_slots_high_water: 0,
        shown_slot_waits: 0,
        shown_slot_wait_ns_total: 0,
        shown_slot_wait_ns_max: 0,
        overlay_jobs: 0,
        shown_remeshes: 0,
    };

    /// Records the first judgement of a tracked build.
    pub(super) fn record_first_judgement(&mut self, judgement: Judgement) {
        match judgement {
            Judgement::Landed => self.judged_landed = self.judged_landed.saturating_add(1),
            Judgement::Denied(reason) => {
                let slot = &mut self.judged_denied[reason.index()];
                *slot = slot.saturating_add(1);
            }
            Judgement::Unjudged(cause) => match cause {
                Cause::Fallback => self.unjudged_fallback = self.unjudged_fallback.saturating_add(1),
                Cause::Unready => self.unjudged_unready = self.unjudged_unready.saturating_add(1),
                Cause::Crowded => self.unjudged_crowded = self.unjudged_crowded.saturating_add(1),
                Cause::FullFrame => self.unjudged_full_frame = self.unjudged_full_frame.saturating_add(1),
                Cause::NoSlot => self.unjudged_no_slot = self.unjudged_no_slot.saturating_add(1),
            },
        }
    }

    /// Total builds sent without a guess, across every cause, saturating.
    #[must_use]
    pub fn unjudged(&self) -> u64 {
        self.unjudged_fallback
            .saturating_add(self.unjudged_unready)
            .saturating_add(self.unjudged_crowded)
            .saturating_add(self.unjudged_full_frame)
            .saturating_add(self.unjudged_no_slot)
            .saturating_add(self.unjudged_table_full)
    }

    /// Total builds whose first judgement was denied, across every reason, saturating.
    #[must_use]
    pub fn judged_denied_total(&self) -> u64 {
        self.judged_denied.iter().copied().fold(0u64, u64::saturating_add)
    }

    /// Total server denial outcomes matched to tracked builds, across every reason, saturating.
    #[must_use]
    pub fn outcomes_denied_total(&self) -> u64 {
        self.outcomes_denied.iter().copied().fold(0u64, u64::saturating_add)
    }

    /// Total outcomes heard across every kind and reason, saturating.
    #[must_use]
    pub fn outcomes_heard(&self) -> u64 {
        self.outcomes_landed
            .saturating_add(self.outcomes_denied_total())
            .saturating_add(self.outcomes_unstored)
            .saturating_add(self.outcomes_dropped)
            .saturating_add(self.outcomes_refused)
    }

    /// Total mispredictions across every denial reason plus landed-after-denied, saturating.
    #[must_use]
    pub fn mispredicted(&self) -> u64 {
        self.mispredicted_denied.iter().copied().fold(self.mispredicted_landed, u64::saturating_add)
    }

    /// Rolled-up totals derived from these counts, saturating.
    #[must_use]
    pub fn rollup(&self) -> MorkBuildRollup {
        MorkBuildRollup {
            unjudged: self.unjudged(),
            judged_denied: self.judged_denied_total(),
            outcomes_denied: self.outcomes_denied_total(),
            outcomes_heard: self.outcomes_heard(),
            mispredicted: self.mispredicted(),
        }
    }

    /// What was counted since `earlier`, a copy of these counts taken before. The high-waters,
    /// which no difference says, are the most up to now.
    #[must_use]
    pub fn since(&self, earlier: &Self) -> Self {
        let by = |now: u64, before: u64| now.saturating_sub(before);
        let by_reason = |now: &[u64; 8], before: &[u64; 8]| std::array::from_fn(|i| by(now[i], before[i]));
        Self {
            sent: by(self.sent, earlier.sent),
            judged_landed: by(self.judged_landed, earlier.judged_landed),
            judged_denied: by_reason(&self.judged_denied, &earlier.judged_denied),
            unjudged_fallback: by(self.unjudged_fallback, earlier.unjudged_fallback),
            unjudged_unready: by(self.unjudged_unready, earlier.unjudged_unready),
            unjudged_crowded: by(self.unjudged_crowded, earlier.unjudged_crowded),
            unjudged_full_frame: by(self.unjudged_full_frame, earlier.unjudged_full_frame),
            unjudged_no_slot: by(self.unjudged_no_slot, earlier.unjudged_no_slot),
            unjudged_table_full: by(self.unjudged_table_full, earlier.unjudged_table_full),
            outcomes_landed: by(self.outcomes_landed, earlier.outcomes_landed),
            outcomes_denied: by_reason(&self.outcomes_denied, &earlier.outcomes_denied),
            outcomes_unstored: by(self.outcomes_unstored, earlier.outcomes_unstored),
            outcomes_dropped: by(self.outcomes_dropped, earlier.outcomes_dropped),
            outcomes_refused: by(self.outcomes_refused, earlier.outcomes_refused),
            mispredicted_denied: by_reason(&self.mispredicted_denied, &earlier.mispredicted_denied),
            mispredicted_landed: by(self.mispredicted_landed, earlier.mispredicted_landed),
            denials_after_stamp_gap: by(self.denials_after_stamp_gap, earlier.denials_after_stamp_gap),
            rollbacks: by(self.rollbacks, earlier.rollbacks),
            missed: by(self.missed, earlier.missed),
            entries_high_water: self.entries_high_water,
            shown_slots_high_water: self.shown_slots_high_water,
            shown_slot_waits: by(self.shown_slot_waits, earlier.shown_slot_waits),
            shown_slot_wait_ns_total: by(self.shown_slot_wait_ns_total, earlier.shown_slot_wait_ns_total),
            shown_slot_wait_ns_max: self.shown_slot_wait_ns_max,
            overlay_jobs: by(self.overlay_jobs, earlier.overlay_jobs),
            shown_remeshes: by(self.shown_remeshes, earlier.shown_remeshes),
        }
    }
}

/// Why a build was sent without the client's guess of what the server will make of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The server's pose was shown, so no replay judged the build where the server will.
    Fallback,
    /// The judge read a voxel the client cannot vouch for: judging it would say it is not held.
    Unready,
    /// A place while the told set may omit a bystander: it is incomplete (a part of the window unheard, or
    /// untold or overloaded) or names an actor kind with no habitus.
    FullFrame,
    /// A place whose voxel lies where another actor may have moved to since the frame it was seen in.
    Crowded,
    /// A build in a chunk with no shown slot when the shown-slot pool has none free.
    NoSlot,
}

/// What the client's judge made of a build, which is the server's rules (`build::judge`) run on what the
/// client knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Judgement {
    /// The block lands.
    Landed,
    /// The build changes nothing, for the reason.
    Denied(Denied),
    /// Not guessed, for the cause.
    Unjudged(Cause),
}

/// Where a build stands with the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// In the replay ring, not yet applied by the server: judged afresh in every replay.
    Pending,
    /// Retired from the ring by the server's word on the inputs it applied, its outcome not yet heard.
    Applied,
    /// The server said it landed, making the chunk's version `version`.
    Landed { version: u32 },
    /// Dropped by a residency stall (`ActorsHeader::stalled_seq`), its outcome not yet heard: the server never takes
    /// the build, so it writes nothing, whatever the replay judged, and the server's applying past it changes
    /// nothing of that. Only its `Dropped` outcome settles it.
    Stalled,
}

/// A build sent and not yet settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub seq: u32,
    pub build: Build,
    /// `None` until the replay has judged it, which a build the server's pose was shown for never is.
    pub judgement: Option<Judgement>,
    pub state: State,
    /// The tick of the first frame in this placement that covered the build (`applied_seq >= seq || refused_seq == seq`).
    pub cover_tick: Option<u64>,
    /// Whether this build's stamp followed the previous input's stamp by more than one tick.
    pub after_stamp_gap: bool,
    /// The newest version at which an edit of the entry's voxel has been heard while it is kept
    /// (`Builds::hear`), if any has.
    edited: Option<u32>,
    /// Whether a newer build at the entry's voxel has landed: the server takes builds in the order they
    /// were sent, so this one's block is no longer the voxel's, whether or not the newer is still kept.
    passed: bool,
    writes: bool,
}

impl Entry {
    /// Whether the entry's block is laid over the replica now.
    pub const fn writes(&self) -> bool {
        self.writes && !self.passed
    }

    /// The voxel a build that landed leaves where it was aimed.
    pub(super) fn voxel(&self) -> Voxel {
        let block = match self.build {
            Build::Break { .. } => AIR,
            Build::Place { block, .. } => block,
        };
        // An entry writes only for a build the judge or the server allowed.
        Voxel::new(block, PLAYER_WORK).expect("an allowed block has a word")
    }

    fn chunk(&self) -> ChunkPos {
        self.build.at().chunk()
    }
}

/// Pending entries' last judgements, saved before a replay starts so an aborted replay (`Why::Missing`)
/// can restore them and keep their blocks drawn while the walk falls back to the server's pose.
pub(super) struct SavedPending {
    judgements: [Option<Judgement>; TABLE],
}

/// The table of entries.
pub struct Builds {
    entries: [Option<Entry>; TABLE],
    len: usize,
    capacity: usize,
}

impl Builds {
    pub const fn new() -> Self {
        Self { entries: [None; TABLE], len: 0, capacity: 0 }
    }

    /// A world is held, and tracks at most `capacity` builds; nothing is kept of the last.
    pub fn open(&mut self, capacity: usize) {
        assert!(capacity <= TABLE, "the content check holds the table's ceiling");
        self.close();
        self.capacity = capacity;
    }

    /// The world is gone, and with it every entry and the room for one.
    pub fn close(&mut self) {
        self.entries = [None; TABLE];
        self.len = 0;
        self.capacity = 0;
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The entries, in table order.
    pub fn iter(&self) -> impl Iterator<Item = &Entry> {
        self.entries[..self.len].iter().flatten()
    }

    /// The entry at `at`, which is below `len`.
    fn entry(&self, at: usize) -> &Entry {
        self.entries[at].as_ref().expect("an entry below the table's length")
    }

    fn entry_mut(&mut self, at: usize) -> &mut Entry {
        self.entries[at].as_mut().expect("an entry below the table's length")
    }

    fn position(&self, seq: u32) -> Option<usize> {
        (0..self.len).find(|&at| self.entry(at).seq == seq)
    }

    /// Makes an entry for the build of `seq`, pending; `false` for a table with no room.
    pub fn insert(&mut self, seq: u32, build: Build, judgement: Option<Judgement>) -> bool {
        self.insert_with_gap(seq, build, judgement, false)
    }

    /// Makes an entry for the build of `seq`, pending, noting whether its stamp followed a gap; `false`
    /// for a table with no room.
    pub(super) fn insert_with_gap(
        &mut self,
        seq: u32,
        build: Build,
        judgement: Option<Judgement>,
        after_stamp_gap: bool,
    ) -> bool {
        if self.len >= self.capacity {
            return false;
        }
        let entry = Entry {
            seq,
            build,
            judgement,
            state: State::Pending,
            cover_tick: None,
            after_stamp_gap,
            edited: None,
            passed: false,
            writes: false,
        };
        let key = (build.at().chunk(), seq);
        let at = self.entries[..self.len].partition_point(|held| {
            let held = held.as_ref().expect("an entry below the table's length");
            (held.chunk(), held.seq) < key
        });
        self.entries.copy_within(at..self.len, at + 1);
        self.entries[at] = Some(entry);
        self.len += 1;
        true
    }

    /// The entry of `seq`.
    pub fn get(&self, seq: u32) -> Option<Entry> {
        self.position(seq).map(|at| *self.entry(at))
    }

    /// An edit of the voxel `at`, making its chunk's version `version`, was heard. It is noted on every
    /// entry of that voxel, whatever its state: an edit can be heard before the outcome that says at
    /// which version the build landed, and the replica keeps the edit no longer than it needs it.
    pub(super) fn hear(&mut self, at: VoxelPos, version: u32) {
        for index in 0..self.len {
            let entry = self.entry_mut(index);
            if entry.build.at() == at {
                entry.edited = entry.edited.max(Some(version));
            }
        }
    }

    /// The voxel the newest entry that writes at `at` leaves there, if one does and the replica's word
    /// has not passed it. A landed entry yields to either of two: an edit of its voxel heard at a
    /// version newer than the one it landed at (`hear`), or the chunk's `heard_version` reaching that
    /// one. The first speaks of this voxel alone, holds past a gap, and holds for as long as the entry
    /// is kept; the second says the chunk read has the build and all before it, whether or not any edit
    /// of this voxel is still on its way. An entry not landed has no version, and yields to neither.
    /// An entry older than one that has landed at its voxel writes nothing more (`land_unresolved`).
    pub fn written(&self, at: VoxelPos, heard_version: impl FnOnce() -> Option<u32>) -> Option<Voxel> {
        if self.len == 0 {
            return None;
        }
        let chunk = at.chunk();
        let chunk_of = |held: &Option<Entry>| held.as_ref().expect("an entry below the table's length").chunk();
        let entries = &self.entries[..self.len];
        let first = entries.partition_point(|held| chunk_of(held) < chunk);
        if first == self.len || chunk_of(&entries[first]) != chunk {
            return None;
        }
        let rest = &entries[first..];
        let end = rest.partition_point(|held| chunk_of(held) == chunk);
        let entry = rest[..end].iter().flatten().rev().find(|entry| entry.writes() && entry.build.at() == at)?;
        if let State::Landed { version } = entry.state
            && (entry.edited.is_some_and(|edit| edit > version)
                || heard_version().is_some_and(|heard| version <= heard))
        {
            return None;
        }
        Some(entry.voxel())
    }

    /// Whether `chunk` currently has any entry that would write an overlay override when its
    /// resident chunk is at `resident` (matching `for_each_written_chunk`'s `count > 0` check).
    pub fn has_writing_entries(&self, chunk: ChunkPos, resident: Option<u32>) -> bool {
        if self.len == 0 {
            return false;
        }
        let chunk_of = |held: &Option<Entry>| held.as_ref().expect("an entry below the table's length").chunk();
        let entries = &self.entries[..self.len];
        let first = entries.partition_point(|held| chunk_of(held) < chunk);
        if first == self.len || chunk_of(&entries[first]) != chunk {
            return false;
        }
        let rest = &entries[first..];
        let end = rest.partition_point(|held| chunk_of(held) == chunk);
        rest[..end].iter().flatten().any(|entry| {
            if let State::Landed { version } = entry.state
                && resident.is_some_and(|rv| rv >= version)
            {
                return false;
            }
            entry.writes()
        })
    }

    /// Visits each chunk that has entries writing the view (or landed entries), passing its
    /// deduplicated `(voxel_index, voxel)` overrides in sequence order (newest wins) and the
    /// highest landed chunk version among its entries (0 if none have landed yet).
    ///
    /// A `State::Landed { version }` entry whose chunk is already resident at `>= version` never
    /// writes an override, so a reordered `BuildOutcome::Landed` cannot overwrite a newer edit.
    pub fn for_each_written_chunk<C>(
        &self,
        ctx: &mut C,
        mut resident_version: impl FnMut(&C, ChunkPos) -> Option<u32>,
        mut visit: impl FnMut(&mut C, ChunkPos, &[OverlayVoxel], u32),
    ) {
        let mut at = 0;
        while at < self.len {
            let chunk = self.entry(at).chunk();
            let resident = resident_version(ctx, chunk);
            let mut voxels = [OverlayVoxel::default(); TABLE];
            let mut count = 0usize;
            let mut max_landed = 0u32;
            while at < self.len && self.entry(at).chunk() == chunk {
                let entry = self.entry(at);
                if let State::Landed { version } = entry.state {
                    max_landed = max_landed.max(version);
                    if resident.is_some_and(|rv| rv >= version) {
                        at += 1;
                        continue;
                    }
                }
                if entry.writes() {
                    let index = u16::try_from(entry.build.at().index()).expect("voxel index fits u16");
                    let voxel = entry.voxel();
                    if let Some(existing) = voxels[..count].iter_mut().find(|v| v.index == index) {
                        existing.voxel = voxel;
                    } else {
                        voxels[count] = OverlayVoxel { index, voxel };
                        count += 1;
                    }
                }
                at += 1;
            }
            if count > 0 || max_landed > 0 {
                visit(ctx, chunk, &voxels[..count], max_landed);
            }
        }
    }

    /// A replay is about to run: untaken pending entries (`seq >= from`) write nothing until the
    /// replay has taken them, each in its own step. Returns every pending entry's judgement before
    /// the replay so `restore_pending` can put them back if the replay gives up over a gap.
    pub(super) fn start_replay(&mut self, from: Option<u32>) -> SavedPending {
        let mut judgements = [None; TABLE];
        for (at, saved) in judgements.iter_mut().enumerate().take(self.len) {
            let entry = self.entry_mut(at);
            if entry.state == State::Pending {
                *saved = entry.judgement;
                if from.is_some_and(|seq| entry.seq >= seq) {
                    entry.writes = false;
                }
            }
        }
        SavedPending { judgements }
    }

    /// A replay finished without reaching the remaining untaken pending entries (`seq >= from`):
    /// restore `writes` from their last judgement so an overdue landed build stays visible.
    pub(super) fn restore_untaken(&mut self, from: Option<u32>) {
        let Some(from) = from else { return };
        for at in 0..self.len {
            let entry = self.entry_mut(at);
            if entry.state == State::Pending && entry.seq >= from {
                entry.writes = entry.judgement == Some(Judgement::Landed);
            }
        }
    }

    /// A replay gave up over a gap (`Why::Missing`): every pending entry keeps the judgement it had
    /// before that replay and stays writing if that judgement was landed.
    pub(super) fn restore_pending(&mut self, saved: &SavedPending) {
        for (at, &judgement) in saved.judgements.iter().enumerate().take(self.len) {
            let entry = self.entry_mut(at);
            if entry.state == State::Pending {
                entry.judgement = judgement;
                entry.writes = judgement == Some(Judgement::Landed);
            }
        }
    }

    /// The replay judged the pending build of `seq`.
    pub fn judge(&mut self, seq: u32, judgement: Judgement) {
        if let Some(at) = self.position(seq) {
            let entry = self.entry_mut(at);
            if entry.state == State::Pending {
                (entry.judgement, entry.writes) = (Some(judgement), judgement == Judgement::Landed);
            }
        }
    }

    /// Commits the first judgements made during a completed replay: counts each pending entry that moved
    /// from `None` to `Some(judgement)` and returns the newest `(seq, kind)` whose first judgement lets
    /// the own strike play (`Landed` or `Unjudged`).
    pub(super) fn commit_first_judgements(
        &self,
        saved: &SavedPending,
        counts: &mut MorkBuildCounts,
    ) -> Option<(u32, BuildKind)> {
        let mut strike: Option<(u32, BuildKind)> = None;
        for (at, &before) in saved.judgements.iter().enumerate().take(self.len) {
            let entry = self.entry(at);
            if entry.state == State::Pending
                && before.is_none()
                && let Some(judged) = entry.judgement
            {
                counts.record_first_judgement(judged);
                if matches!(judged, Judgement::Landed | Judgement::Unjudged(_))
                    && strike.is_none_or(|(seq, _)| entry.seq > seq)
                {
                    strike = Some((entry.seq, entry.build.kind()));
                }
            }
        }
        strike
    }

    /// The server's stalls took the builds of the inputs not yet applied (past `applied_seq`) through `stalled_seq`:
    /// their entries stop writing, and stay so through the server's applying past them, until their `Dropped`
    /// outcome settles them.
    pub(super) fn stall(&mut self, applied_seq: u32, stalled_seq: u32) {
        for at in 0..self.len {
            let entry = self.entry_mut(at);
            if entry.state == State::Pending && entry.seq > applied_seq && entry.seq <= stalled_seq {
                (entry.state, entry.writes) = (State::Stalled, false);
            }
        }
    }

    /// The server has applied every input through `applied_seq`: the entries of those are no longer
    /// pending. One no replay ever took was never judged, and says so; returns how many were newly
    /// marked unjudged for want of a replay and the newest `(seq, kind)` among them so its strike
    /// can start.
    pub fn retire(&mut self, applied_seq: u32) -> (u64, Option<(u32, BuildKind)>) {
        let mut newly_unjudged = 0;
        let mut strike: Option<(u32, BuildKind)> = None;
        for at in 0..self.len {
            let entry = self.entry_mut(at);
            if entry.state == State::Pending && entry.seq <= applied_seq {
                if entry.judgement.is_none() {
                    entry.judgement = Some(Judgement::Unjudged(Cause::Fallback));
                    newly_unjudged += 1;
                    if strike.is_none_or(|(seq, _)| entry.seq > seq) {
                        strike = Some((entry.seq, entry.build.kind()));
                    }
                }
                let judgement = entry.judgement.expect("judgement set above");
                (entry.state, entry.writes) = (State::Applied, judgement == Judgement::Landed);
            }
        }
        (newly_unjudged, strike)
    }

    /// Marks every unresolved entry covered by this frame (`applied_seq >= seq || refused_seq == seq`)
    /// with `frame_tick` as its cover tick if not yet set, and drops any unresolved entry whose outcome
    /// was missed (`frame_tick > cover_tick + BUILD_OUTCOME_REPEATS`).
    pub(super) fn cover_and_expire(
        &mut self,
        frame_tick: u64,
        applied_seq: u32,
        refused_seq: u32,
        counts: &mut MorkBuildCounts,
    ) {
        let repeats = u64::from(BUILD_OUTCOME_REPEATS);
        for at in 0..self.len {
            let entry = self.entry_mut(at);
            if matches!(entry.state, State::Pending | State::Applied | State::Stalled)
                && (applied_seq >= entry.seq || refused_seq == entry.seq)
            {
                entry.cover_tick.get_or_insert(frame_tick);
            }
        }
        self.retain(|entry| {
            let missed = matches!(entry.state, State::Pending | State::Applied | State::Stalled)
                && entry.cover_tick.is_some_and(|cover| frame_tick > cover.saturating_add(repeats));
            if missed {
                counts.missed = counts.missed.saturating_add(1);
                if entry.judgement.is_none() {
                    counts.unjudged_fallback = counts.unjudged_fallback.saturating_add(1);
                }
            }
            !missed
        });
    }

    /// The server said the build of `seq` landed, making its chunk's version `version`: matches an
    /// unresolved entry (`Pending` or `Applied`) and ignores repeats of an already-landed entry.
    /// Returns the entry as it stood before landing.
    pub(super) fn land_unresolved(&mut self, seq: u32, version: u32) -> Option<Entry> {
        let at = self.position(seq)?;
        let entry = self.entry_mut(at);
        if matches!(entry.state, State::Landed { .. }) {
            return None;
        }
        let prior = *entry;
        entry.judgement.get_or_insert(Judgement::Unjudged(Cause::Fallback));
        (entry.state, entry.writes) = (State::Landed { version }, true);
        let voxel = entry.build.at();
        for index in 0..self.len {
            let older = self.entry_mut(index);
            if older.seq < seq && older.build.at() == voxel {
                older.passed = true;
            }
        }
        Some(prior)
    }

    /// The server said the build of `seq` landed, making its chunk's version `version`; whether an
    /// unresolved entry matched it. The entry writes from now on, whatever the client judged.
    pub fn land(&mut self, seq: u32, version: u32) -> bool {
        self.land_unresolved(seq, version).is_some()
    }

    /// Removes and returns the unresolved entry (`Pending` or `Applied`) for `seq`, if any.
    pub(super) fn remove_unresolved(&mut self, seq: u32) -> Option<Entry> {
        let at = self.position(seq)?;
        let entry = *self.entry(at);
        if matches!(entry.state, State::Landed { .. }) {
            return None;
        }
        self.entries.copy_within(at + 1..self.len, at);
        self.len -= 1;
        self.entries[self.len] = None;
        Some(entry)
    }

    /// Removes every unresolved entry (`Pending` or `Applied`) whose sequence lies in `first..=last`,
    /// calling `on_removed` for each.
    pub(super) fn remove_unresolved_in(&mut self, first: u32, last: u32, mut on_removed: impl FnMut(Entry)) {
        self.retain(|entry| {
            let matched = matches!(entry.state, State::Pending | State::Applied | State::Stalled)
                && entry.seq >= first
                && entry.seq <= last;
            if matched {
                on_removed(*entry);
            }
            !matched
        });
    }

    /// Keeps the entries `keep` says, in their order.
    fn retain(&mut self, mut keep: impl FnMut(&Entry) -> bool) {
        let mut kept = 0;
        for at in 0..self.len {
            let entry = *self.entry(at);
            if keep(&entry) {
                self.entries[kept] = Some(entry);
                kept += 1;
            }
        }
        self.entries[kept..self.len].fill(None);
        self.len = kept;
    }

    /// Lets go of the entries whose chunk the replica no longer tracks, and of the landed ones whose
    /// version it holds resident now.
    pub fn leave(&mut self, mut held: impl FnMut(ChunkPos) -> ChunkHeld) {
        self.retain(|entry| match (held(entry.chunk()), entry.state) {
            (ChunkHeld::Absent, _) => false,
            (ChunkHeld::Resident(resident), State::Landed { version }) => resident < version,
            (ChunkHeld::Loading | ChunkHeld::Resident(_), _) => true,
        });
    }

    /// Lets go of every entry belonging to `chunk`.
    pub fn leave_chunk(&mut self, chunk: ChunkPos) {
        self.retain(|entry| entry.chunk() != chunk);
    }

    /// The player was put somewhere else: what was sent was of the place left, so the pending entries go.
    pub fn drop_pending(&mut self) {
        self.retain(|entry| entry.state != State::Pending);
    }
}

impl Default for Builds {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::Look;
    use crate::content::tests_support::test_block;

    /// The voxel a build of `block` leaves.
    fn built(block: crate::world::block::MorkBlockId) -> Voxel {
        Voxel::new(block, PLAYER_WORK).expect("it fits")
    }

    fn look() -> Look {
        Look::new([0, 0, 1]).expect("a look")
    }

    /// A break of the voxel `at`.
    fn breaking(at: [i32; 3]) -> Build {
        Build::Break { at: VoxelPos::new(at[0], at[1], at[2]), look: look() }
    }

    /// A placing of stone at the voxel `at`.
    fn placing(at: [i32; 3]) -> Build {
        Build::Place { at: VoxelPos::new(at[0], at[1], at[2]), block: test_block("stone"), look: look() }
    }

    /// Voxels in the chunk `x` chunks along, `y` and `z` zero: a chunk is 16 voxels across.
    fn in_chunk(x: i32, voxel: i32) -> [i32; 3] {
        [16 * x + voxel, 0, 0]
    }

    fn table(capacity: usize) -> Builds {
        let mut table = Builds::new();
        table.open(capacity);
        table
    }

    /// The table with the entry of `seq` judged as `judgement`, as a replay does.
    fn judged(table: &mut Builds, seq: u32, judgement: Judgement) {
        table.judge(seq, judgement);
    }

    fn order(table: &Builds) -> Vec<u32> {
        table.iter().map(|entry| entry.seq).collect()
    }

    #[test]
    fn the_entries_are_kept_by_chunk_and_then_by_sequence_whatever_order_they_come_in() {
        let mut table = table(8);
        assert!(table.insert(1, breaking(in_chunk(1, 0)), None));
        assert!(table.insert(2, breaking(in_chunk(0, 0)), None));
        assert!(table.insert(3, placing(in_chunk(1, 1)), None));
        assert!(table.insert(4, placing(in_chunk(0, 1)), None));
        assert_eq!(order(&table), [2, 4, 1, 3], "the chunk before, then the sequence");
        assert_eq!(table.len(), 4);
        assert_eq!(table.get(3).map(|entry| entry.seq), Some(3));
        assert_eq!(table.get(9), None);
    }

    #[test]
    fn a_voxel_reads_the_newest_entry_that_writes_at_it_and_no_entry_of_another_chunk() {
        let mut table = table(8);
        let voxel = |at: [i32; 3]| VoxelPos::new(at[0], at[1], at[2]);
        for (seq, build) in [(1, breaking(in_chunk(0, 5))), (2, placing(in_chunk(0, 5))), (3, placing(in_chunk(1, 5)))]
        {
            assert!(table.insert(seq, build, None));
        }
        assert_eq!(
            table.written(voxel(in_chunk(0, 5)), || None),
            None,
            "nothing writes before a judgement says it lands"
        );
        judged(&mut table, 1, Judgement::Landed);
        assert_eq!(table.written(voxel(in_chunk(0, 5)), || None), Some(built(AIR)), "a break leaves air");
        judged(&mut table, 2, Judgement::Landed);
        assert_eq!(
            table.written(voxel(in_chunk(0, 5)), || None),
            Some(built(test_block("stone"))),
            "the newer applies over the older"
        );
        judged(&mut table, 3, Judgement::Denied(Denied::Taken));
        assert_eq!(table.written(voxel(in_chunk(1, 5)), || None), None, "a denied build writes nothing");
        assert_eq!(table.written(voxel(in_chunk(0, 6)), || None), None, "another voxel of the chunk");
        assert_eq!(table.written(voxel(in_chunk(2, 5)), || None), None, "a chunk with no entry");
        judged(&mut table, 2, Judgement::Denied(Denied::Floating));
        assert_eq!(
            table.written(voxel(in_chunk(0, 5)), || None),
            Some(built(AIR)),
            "the older is what is left when the newer is denied"
        );
    }

    #[test]
    fn a_landed_entry_yields_to_a_heard_version_at_or_past_it_without_falling_back_to_older_entries() {
        let mut table = table(8);
        let at = VoxelPos::new(5, 0, 0);
        assert!(table.insert(1, placing(in_chunk(0, 5)), Some(Judgement::Landed)));
        assert!(table.insert(2, breaking(in_chunk(0, 5)), Some(Judgement::Landed)));
        table.retire(1);
        assert!(table.land(2, 11));
        assert_eq!(table.written(at, || Some(10)), Some(built(AIR)), "heard behind V: landed entry still writes");
        assert_eq!(
            table.written(at, || Some(11)),
            None,
            "heard at V: yields without falling back to older Applied seq 1"
        );
        assert_eq!(
            table.written(at, || Some(12)),
            None,
            "heard past V: yields without falling back to older Applied seq 1"
        );
        // A newer writing pending entry after seq 2 still applies over the heard version.
        assert!(table.insert(3, placing(in_chunk(0, 5)), None));
        judged(&mut table, 3, Judgement::Landed);
        assert_eq!(table.written(at, || Some(12)), Some(built(test_block("stone"))));
        // Once that one has landed, those older than it stay silent after it has left.
        assert!(table.land(3, 13));
        table.leave(|_| ChunkHeld::Resident(13));
        assert_eq!(order(&table), [1], "the landed two are in the chunk held");
        assert_eq!(table.written(at, || Some(13)), None);
        assert!(!table.has_writing_entries(at.chunk(), Some(13)));
    }

    #[test]
    fn a_table_with_no_room_takes_no_entry_and_a_capacity_of_none_takes_none() {
        let mut full = table(2);
        assert!(full.insert(1, breaking(in_chunk(0, 0)), None));
        assert!(full.insert(2, breaking(in_chunk(0, 1)), None));
        assert!(!full.insert(3, breaking(in_chunk(0, 2)), None), "no room");
        assert_eq!(order(&full), [1, 2]);
        let mut none = table(0);
        assert!(!none.insert(1, breaking(in_chunk(0, 0)), None));
        assert!(none.is_empty());
    }

    #[test]
    fn opening_the_table_forgets_the_last_world_and_closing_it_takes_the_room_away() {
        let mut table = table(4);
        assert!(table.insert(1, breaking(in_chunk(0, 0)), None));
        table.open(2);
        assert!(table.is_empty(), "nothing of the last world");
        assert!(table.insert(1, breaking(in_chunk(0, 0)), None));
        assert!(table.insert(2, breaking(in_chunk(0, 1)), None));
        assert!(!table.insert(3, breaking(in_chunk(0, 2)), None), "the new capacity");
        table.close();
        assert!(table.is_empty());
        assert!(!table.insert(1, breaking(in_chunk(0, 0)), None), "no world, no room");
    }

    #[test]
    fn a_pending_entry_writes_only_in_the_replay_that_took_it_and_the_others_from_the_base() {
        let mut table = table(8);
        for seq in 1_u32..=3 {
            assert!(table.insert(seq, breaking(in_chunk(0, seq.cast_signed())), None));
            judged(&mut table, seq, Judgement::Landed);
        }
        table.retire(1);
        table.land(2, 7);
        assert_eq!(
            table.iter().map(|entry| (entry.state, entry.writes())).collect::<Vec<_>>(),
            [(State::Applied, true), (State::Landed { version: 7 }, true), (State::Pending, true)]
        );
        let _ = table.start_replay(Some(1));
        assert_eq!(
            table.iter().map(Entry::writes).collect::<Vec<_>>(),
            [true, true, false],
            "applied and landed entries are in the server's world at the base, the pending one is not yet"
        );
        table.restore_untaken(Some(3));
        assert_eq!(
            table.iter().map(Entry::writes).collect::<Vec<_>>(),
            [true, true, true],
            "an untaken landed pending entry writes again once the replay ends"
        );
        let saved = table.start_replay(Some(3));
        judged(&mut table, 3, Judgement::Denied(Denied::OutOfReach));
        table.restore_pending(&saved);
        assert_eq!(table.get(3).map(|entry| (entry.judgement, entry.writes())), Some((Some(Judgement::Landed), true)));
    }

    #[test]
    fn the_server_applying_an_input_retires_its_entry_and_an_unjudged_one_is_said_to_be_for_want_of_a_replay() {
        let mut table = table(8);
        assert!(table.insert(1, breaking(in_chunk(0, 0)), Some(Judgement::Landed)));
        assert!(table.insert(2, breaking(in_chunk(0, 1)), Some(Judgement::Denied(Denied::Empty))));
        assert!(table.insert(3, breaking(in_chunk(0, 2)), None));
        assert!(table.insert(4, breaking(in_chunk(0, 3)), None));
        table.retire(3);
        let states: Vec<_> = table.iter().map(|entry| (entry.seq, entry.state)).collect();
        assert_eq!(
            states,
            [(1, State::Applied), (2, State::Applied), (3, State::Applied), (4, State::Pending)],
            "through the sequence the server applied"
        );
        assert_eq!(table.get(1).and_then(|entry| entry.judgement), Some(Judgement::Landed), "a judgement is kept");
        assert_eq!(table.get(2).and_then(|entry| entry.judgement), Some(Judgement::Denied(Denied::Empty)));
        assert_eq!(
            table.get(3).and_then(|entry| entry.judgement),
            Some(Judgement::Unjudged(Cause::Fallback)),
            "never judged, applied before any replay took it"
        );
        assert_eq!(table.get(4).and_then(|entry| entry.judgement), None, "still waiting for its turn");
        assert_eq!(table.iter().map(Entry::writes).collect::<Vec<_>>(), [true, false, false, false]);
    }

    #[test]
    fn a_landed_word_is_the_servers_and_writes_whatever_the_client_judged() {
        let mut table = table(8);
        assert!(table.insert(1, placing(in_chunk(0, 0)), Some(Judgement::Denied(Denied::Floating))));
        assert!(table.insert(2, placing(in_chunk(0, 1)), Some(Judgement::Unjudged(Cause::Crowded))));
        assert!(table.insert(3, placing(in_chunk(0, 2)), None));
        assert!(table.land(1, 5));
        assert!(table.land(2, 6));
        assert!(table.land(3, 7));
        assert!(!table.land(9, 6), "no entry of that build");
        let landed: Vec<_> = table.iter().map(|entry| (entry.state, entry.writes())).collect();
        assert_eq!(
            landed,
            [
                (State::Landed { version: 5 }, true),
                (State::Landed { version: 6 }, true),
                (State::Landed { version: 7 }, true)
            ]
        );
        assert_eq!(
            table.written(VoxelPos::new(1, 0, 0), || None),
            Some(built(test_block("stone"))),
            "the block the build places, as the server's word has it"
        );
        assert_eq!(
            table.get(1).and_then(|entry| entry.judgement),
            Some(Judgement::Denied(Denied::Floating)),
            "what the client judged stays, for what the outcome says of it"
        );
        assert_eq!(
            table.get(3).and_then(|entry| entry.judgement),
            Some(Judgement::Unjudged(Cause::Fallback)),
            "a build that landed before any replay reached it is marked unjudged for want of a replay"
        );
    }

    #[test]
    fn an_entry_leaves_with_its_chunk_and_a_landed_one_when_the_replica_holds_its_version() {
        let mut table = table(8);
        assert!(table.insert(1, breaking(in_chunk(0, 0)), Some(Judgement::Landed)));
        assert!(table.insert(2, breaking(in_chunk(1, 0)), Some(Judgement::Landed)));
        assert!(table.insert(3, breaking(in_chunk(2, 0)), Some(Judgement::Landed)));
        assert!(table.insert(4, breaking(in_chunk(3, 0)), None));
        table.retire(2);
        table.land(2, 5);
        table.land(3, 5);
        let at = |x: i32| ChunkPos::new(x, 0, 0);
        // Every chunk is resident at 4, except chunk 2 (at 5), chunk 3 (gone) and chunk 4 (loading).
        assert!(table.insert(5, breaking(in_chunk(4, 0)), Some(Judgement::Unjudged(Cause::Unready))));
        table.leave(|chunk| match chunk.x {
            2 => ChunkHeld::Resident(5),
            3 => ChunkHeld::Absent,
            4 => ChunkHeld::Loading,
            _ => ChunkHeld::Resident(4),
        });
        assert_eq!(
            order(&table),
            [1, 2, 5],
            "a landed entry goes when its version is held, a pending one when its chunk goes, and a loading chunk keeps its entry"
        );
        table.leave(|chunk| if chunk == at(1) { ChunkHeld::Absent } else { ChunkHeld::Resident(9) });
        assert_eq!(order(&table), [1, 5], "chunk 1 is gone; pending and applied entries wait for their outcome");
    }

    #[test]
    fn the_player_put_elsewhere_loses_what_was_pending_and_keeps_what_the_server_has_applied() {
        let mut table = table(8);
        assert!(table.insert(1, breaking(in_chunk(0, 0)), Some(Judgement::Landed)));
        assert!(table.insert(2, breaking(in_chunk(0, 1)), Some(Judgement::Landed)));
        assert!(table.insert(3, breaking(in_chunk(0, 2)), Some(Judgement::Landed)));
        table.retire(1);
        table.land(2, 3);
        table.drop_pending();
        assert_eq!(order(&table), [1, 2]);
    }

    #[test]
    fn build_counts_rollup_and_report_line_sum_and_saturate() {
        let counts = MorkBuildCounts {
            sent: 14,
            judged_landed: 10,
            judged_denied: [1, 2, 0, 0, 0, 0, 0, 0],
            unjudged_crowded: 1,
            outcomes_landed: 9,
            outcomes_denied: [1, 1, 1, 0, 0, 0, 0, 0],
            outcomes_unstored: 1,
            outcomes_dropped: 0,
            outcomes_refused: 1,
            mispredicted_denied: [0, 1, 0, 0, 0, 0, 0, 0],
            mispredicted_landed: 1,
            rollbacks: 2,
            missed: 0,
            shown_slots_high_water: 3,
            shown_slot_waits: 4,
            shown_slot_wait_ns_total: 1_250_000,
            shown_slot_wait_ns_max: 500_000,
            overlay_jobs: 11,
            shown_remeshes: 29,
            ..MorkBuildCounts::NONE
        };
        assert_eq!(
            counts.rollup(),
            MorkBuildRollup { unjudged: 1, judged_denied: 3, outcomes_denied: 3, outcomes_heard: 14, mispredicted: 2 }
        );
        assert_eq!(
            BuildReportLine(&counts).to_string(),
            "builds predicted: sent 14, judged 10 landed / 3 denied / 1 unjudged \
             (0 fallback / 0 unready / 1 crowded / 0 full-frame / 0 no-slot / 0 table-full), \
             outcomes 9 landed / 3 denied / 1 unstored / 0 dropped / 1 refused, \
             rollbacks 2, mispredicted 2, missed 0, overlays 11, remeshes 29, \
             slots peak 3, waits 4 (total 1250 us, max 500 us)\n"
        );
        let unjudged = MorkBuildCounts {
            sent: 21,
            unjudged_fallback: 1,
            unjudged_unready: 2,
            unjudged_crowded: 3,
            unjudged_full_frame: 4,
            unjudged_no_slot: 5,
            unjudged_table_full: 6,
            ..MorkBuildCounts::NONE
        };
        assert!(BuildReportLine(&unjudged).to_string().contains(
            "judged 0 landed / 0 denied / 21 unjudged \
             (1 fallback / 2 unready / 3 crowded / 4 full-frame / 5 no-slot / 6 table-full)"
        ));

        let maxed = MorkBuildCounts {
            sent: u64::MAX,
            judged_landed: u64::MAX,
            judged_denied: [u64::MAX; DENIED_REASONS],
            unjudged_fallback: u64::MAX,
            unjudged_unready: u64::MAX,
            unjudged_crowded: u64::MAX,
            unjudged_full_frame: u64::MAX,
            unjudged_no_slot: u64::MAX,
            unjudged_table_full: u64::MAX,
            outcomes_landed: u64::MAX,
            outcomes_denied: [u64::MAX; DENIED_REASONS],
            outcomes_unstored: u64::MAX,
            outcomes_dropped: u64::MAX,
            outcomes_refused: u64::MAX,
            mispredicted_denied: [u64::MAX; DENIED_REASONS],
            mispredicted_landed: u64::MAX,
            rollbacks: u64::MAX,
            missed: u64::MAX,
            shown_slots_high_water: u32::MAX,
            shown_slot_waits: u64::MAX,
            shown_slot_wait_ns_total: u64::MAX,
            shown_slot_wait_ns_max: u64::MAX,
            overlay_jobs: u64::MAX,
            shown_remeshes: u64::MAX,
            ..MorkBuildCounts::NONE
        };
        assert_eq!(
            maxed.rollup(),
            MorkBuildRollup {
                unjudged: u64::MAX,
                judged_denied: u64::MAX,
                outcomes_denied: u64::MAX,
                outcomes_heard: u64::MAX,
                mispredicted: u64::MAX,
            }
        );
        let line = BuildReportLine(&maxed).to_string();
        assert!(line.contains(
            "judged 18446744073709551615 landed / 18446744073709551615 denied / 18446744073709551615 unjudged"
        ));
        assert!(line.contains("mispredicted 18446744073709551615"));
    }
}
