//! The world a replay, the judge and the aim read: the replica's, with the entries that write laid
//! over it (`builds`), and the other actors as the newest frame told them. The replica is never
//! written: it is the server's word, and a guess lives in the predictor's table until the server
//! says what became of it (D-X64KZJS6PXJEYSZI).
//!
//! The judge is `build::judge`, the server's own code, run on this world from the pose the server
//! judges from: `told_position` of the player's state at the start of the step that consumes the
//! build (`server/src/sim.rs#Sim::step_player`). Where the client cannot see what the server does,
//! it does not guess: a build whose judging read a voxel the client cannot vouch for, or whose
//! voxel another actor may have moved into since the frame the client saw it in, is not guessed at
//! (`Cause`).

use std::cell::{Cell, RefCell};

use super::builds::{Builds, Cause};
use super::{Crowd, Other, Rules, Terrain};
use crate::actors::position::MorkPosition;
use crate::build::{self, Aim, Build, Denied, EditPlan, Look, MAX_EDIT_CHUNKS, MAX_EDIT_VOXELS};
use crate::content::{MAX_PREDICTED_BUILDS, MorkHabitus};
use crate::movement::facets::{self, ChunkGround, Mark};
use crate::movement::{ActorState, Ladders, Solids};
use crate::protocol::{BUILD_OUTCOME_REPEATS, told_position};
use crate::replica::{ChunkHeld, Collision, Replica};
use crate::world::block::{AIR, Facing, MorkBlockId, MorkBlockTable};
use crate::world::coords::local_xyz;
use crate::world::ground;
use crate::world::plants::{ColumnPlants, PlantId, PlantRules};
use crate::world::voxel::Voxel;
use crate::world::{ChunkPos, ColumnPos, VoxelPos};

/// The most distinct chunks that active predicted builds may touch at once: up to
/// [`MAX_EDIT_CHUNKS`] per build across [`MAX_PREDICTED_BUILDS`] entries.
pub const MAX_PATCHED_GROUND_CHUNKS: usize = MAX_PREDICTED_BUILDS as usize * MAX_EDIT_CHUNKS;

/// The most speculative plant removals held at once: up to [`MAX_EDIT_VOXELS`] cleared voxels per
/// build across [`MAX_PREDICTED_BUILDS`] active builds, plus headroom for in-flight
/// `AwaitingPlant` confirmations whose primary chunk already left `Builds`.
pub const MAX_PATCHED_PLANTS: usize = MAX_PREDICTED_BUILDS as usize * MAX_EDIT_VOXELS * 2;

/// Owned copies of resident [`ChunkGround`]s touched by active predicted builds, patched with
/// predicted marks before each replay so [`Overlaid`] can lend `&ChunkGround` out through
/// `facets::Ground::chunk`.
///
/// Pre-allocated once when a world opens ([`Self::open`]) so replays never allocate; cleared
/// between replays ([`Self::clear`]) and released on [`Self::close`]. Commit 0 puts the type here;
/// Line C populates it from `Builds` before replay.
#[derive(Clone, Debug, Default)]
pub struct PatchedGrounds {
    entries: Vec<(ChunkPos, ChunkGround)>,
}

impl PatchedGrounds {
    /// An empty table with no allocation.
    pub const fn new() -> Self {
        Self { entries: Vec::new() }
    }

    /// Reserves room for up to `capacity` patched chunks (clamped to
    /// [`MAX_PATCHED_GROUND_CHUNKS`]) when a world opens, clearing prior entries.
    pub fn open(&mut self, capacity: usize) {
        self.entries.clear();
        self.entries.reserve(capacity.min(MAX_PATCHED_GROUND_CHUNKS));
    }

    /// Drops all patched entries and frees storage when a world ends.
    pub fn close(&mut self) {
        self.entries.clear();
        self.entries.shrink_to_fit();
    }

    /// Clears patched entries for the next replay while keeping reserved storage.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Returns the patched ground for `at`, if any predicted edit touched it.
    pub fn get(&self, at: ChunkPos) -> Option<&ChunkGround> {
        self.entries.iter().find(|(pos, _)| *pos == at).map(|(_, ground)| ground)
    }

    /// Clones `base` into the table if `at` is not yet present and returns a mutable reference to
    /// patch marks on, or `None` when reserved capacity is full (never reallocates during play).
    pub fn entry_or_clone(&mut self, at: ChunkPos, base: &ChunkGround) -> Option<&mut ChunkGround> {
        if let Some(idx) = self.entries.iter().position(|(pos, _)| *pos == at) {
            return Some(&mut self.entries[idx].1);
        }
        if self.entries.len() == self.entries.capacity() {
            return None;
        }
        self.entries.push((at, base.clone()));
        self.entries.last_mut().map(|(_, ground)| ground)
    }
}

/// What the server currently says about one plant during [`PatchedPlants::reconcile`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ServerPlant {
    /// Column is no longer tracked by the client.
    Unfollowed,
    /// Column state is still loading or its map square is cold.
    Cold,
    /// Plant is still standing in the server's authoritative state.
    Standing,
    /// Plant is already removed in the server's authoritative state.
    Removed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlantPatchPhase {
    /// Derived from a `State::Pending` dig; writes only once the replay reaches `seq`.
    Pending,
    /// The build's pending input was stalled by the server (`Builds::stall`); silent until dropped.
    Stalled,
    /// Server applied `seq` (`State::Applied`), waiting for `BuildOutcome`.
    Applied,
    /// Server sent `BuildOutcome::Landed { seq, version }` for `primary_chunk`; `support_voxel`
    /// has not yet been confirmed cleared on the server.
    Landed {
        primary_version: u32,
        /// First frame tick at which `primary_chunk` reached `primary_version` while a second
        /// chunk's `support_voxel` had not yet cleared, bounding waiting when plans diverged.
        settle_tick: Option<u64>,
    },
    /// Server confirmed `support_voxel` became `Mark::Nothing`; held independently of `seq` until
    /// the server's plant mask confirms `id` is removed or the column/chunk leaves.
    AwaitingPlant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PlantPatch {
    seq: u32,
    id: PlantId,
    support_voxel: VoxelPos,
    primary_chunk: ChunkPos,
    /// Whether `support_voxel` was an unmarked natural sliver when cleared (a server edit turning
    /// it `Mark::Whole` immediately contradicts the speculative removal).
    was_sliver: bool,
    /// Whether `Predictor::hear` observed an edit setting `support_voxel` to `AIR` (`RampMode::is_off`).
    heard_air: bool,
    /// Last non-`AIR` block held square (`RampMode::is_off`) heard on `support_voxel` (judged against `table.solid`
    /// during reconciliation).
    heard_off_block: Option<MorkBlockId>,
    phase: PlantPatchPhase,
    writes: bool,
}

#[derive(Clone, Debug, Default)]
struct PatchedPlantsBuf {
    entries: Vec<PlantPatch>,
    /// Preallocated snapshot of `Pending` patches saved at `start_replay` for `restore_pending`
    /// and `restore_untaken`.
    saved_pending: Vec<PlantPatch>,
    /// Last active `(ColumnPos, mask)` set published to `Replica` via `sync_dirty_columns`.
    published: Vec<(ColumnPos, u8)>,
    /// Scratch buffer for `sync_dirty_columns` so dirty reconciliation never allocates.
    current_cols: Vec<(ColumnPos, u8)>,
}

/// Preallocated speculative plant removals derived from predicted digs' cleared voxels
/// (`DESIGN-obstacles.md` §4). Lives alongside [`PatchedGrounds`] in `Predictor`, allocates once in
/// [`Self::open`], and never allocates during play (`D-PSG42SGCEEZ762OS`).
#[derive(Clone, Debug, Default)]
pub struct PatchedPlants {
    inner: Option<Box<PatchedPlantsBuf>>,
}

impl PatchedPlants {
    /// An empty table with no allocation.
    pub const fn new() -> Self {
        Self { inner: None }
    }

    /// Reserves room for `build_capacity` predicted builds (clamped to [`MAX_PATCHED_PLANTS`])
    /// when a world opens, clearing prior entries.
    pub fn open(&mut self, build_capacity: usize) {
        let buf = self.inner.get_or_insert_with(|| Box::new(PatchedPlantsBuf::default()));
        buf.entries.clear();
        buf.saved_pending.clear();
        buf.published.clear();
        buf.current_cols.clear();
        let cap = (build_capacity.saturating_mul(MAX_EDIT_VOXELS).saturating_mul(2)).min(MAX_PATCHED_PLANTS);
        buf.entries.reserve(cap);
        let room = buf.entries.capacity();
        buf.saved_pending.reserve(room);
        buf.published.reserve(room);
        buf.current_cols.reserve(room);
    }

    /// Drops all entries and frees storage when a world ends.
    pub fn close(&mut self) {
        self.inner = None;
    }

    /// Number of tracked speculative plant removals (active, paused mid-replay, or awaiting plant).
    pub fn len(&self) -> usize {
        self.inner.as_deref().map_or(0, |buf| buf.entries.len())
    }

    /// Whether no speculative plant removals are currently tracked.
    pub fn is_empty(&self) -> bool {
        self.inner.as_deref().is_none_or(|buf| buf.entries.is_empty())
    }

    /// Active 4-bit speculative removal mask for `column` (bits `0..4`).
    pub fn active_mask(&self, column: ColumnPos) -> u8 {
        let Some(buf) = self.inner.as_deref() else {
            return 0;
        };
        let mut mask = 0u8;
        for entry in &buf.entries {
            if entry.writes && entry.id.column == column {
                mask |= 1u8 << entry.id.cell;
            }
        }
        mask
    }

    /// Masks any actively removed speculative plants out of `plants` for `column`.
    #[inline]
    pub fn apply(&self, column: ColumnPos, plants: ColumnPlants) -> ColumnPlants {
        plants.without_mask(self.active_mask(column))
    }

    /// Saves `Pending` patches before a replay and deactivates untaken pending ones (`seq >= from`)
    /// so each replay applies them at their own `seq`.
    pub(super) fn start_replay(&mut self, from: Option<u32>) {
        let Some(buf) = self.inner.as_deref_mut() else {
            return;
        };
        buf.saved_pending.clear();
        for entry in &mut buf.entries {
            if entry.phase == PlantPatchPhase::Pending {
                if buf.saved_pending.len() < buf.saved_pending.capacity() {
                    buf.saved_pending.push(*entry);
                }
                if from.is_some_and(|seq| entry.seq >= seq) {
                    entry.writes = false;
                }
            }
        }
    }

    /// Restores the saved `Pending` patches when a replay aborts over a gap (`Why::Missing`).
    pub(super) fn restore_pending(&mut self) {
        let Some(buf) = self.inner.as_deref_mut() else {
            return;
        };
        buf.entries.retain(|entry| entry.phase != PlantPatchPhase::Pending);
        for &saved in &buf.saved_pending {
            if buf.entries.len() < buf.entries.capacity() {
                buf.entries.push(saved);
            }
        }
        buf.saved_pending.clear();
    }

    /// Restores `writes` on untaken `Pending` patches (`seq >= from`) after a replay finishes.
    pub(super) fn restore_untaken(&mut self, from: Option<u32>) {
        let Some(buf) = self.inner.as_deref_mut() else {
            return;
        };
        if let Some(from) = from {
            for entry in &mut buf.entries {
                if entry.phase == PlantPatchPhase::Pending && entry.seq >= from {
                    entry.writes = buf
                        .saved_pending
                        .iter()
                        .any(|saved| saved.seq == entry.seq && saved.id == entry.id && saved.writes);
                }
            }
        }
        buf.saved_pending.clear();
    }

    /// Records one speculative removal for pending build `seq`, active immediately in the current
    /// replay step. Returns `false` if reserved capacity is full (never reallocates during play).
    pub(super) fn insert_pending(
        &mut self,
        seq: u32,
        id: PlantId,
        support_voxel: VoxelPos,
        primary_chunk: ChunkPos,
        was_sliver: bool,
    ) -> bool {
        let Some(buf) = self.inner.as_deref_mut() else {
            return false;
        };
        if let Some(existing) = buf
            .entries
            .iter_mut()
            .find(|entry| entry.phase == PlantPatchPhase::Pending && entry.seq == seq && entry.id == id)
        {
            existing.support_voxel = support_voxel;
            existing.primary_chunk = primary_chunk;
            existing.was_sliver = was_sliver;
            existing.writes = true;
            return true;
        }
        if buf.entries.len() == buf.entries.capacity() {
            return false;
        }
        buf.entries.push(PlantPatch {
            seq,
            id,
            support_voxel,
            primary_chunk,
            was_sliver,
            heard_air: false,
            heard_off_block: None,
            phase: PlantPatchPhase::Pending,
            writes: true,
        });
        true
    }

    /// Activates existing `Pending` patches of `seq` when `judge_faceted` kept its prior `Landed`
    /// judgement without re-judging anew.
    pub(super) fn activate_pending_seq(&mut self, seq: u32) {
        let Some(buf) = self.inner.as_deref_mut() else {
            return;
        };
        for entry in &mut buf.entries {
            if entry.phase == PlantPatchPhase::Pending && entry.seq == seq {
                entry.writes = true;
            }
        }
    }

    /// Drops `Pending` patches of `seq` (before re-deriving on a fresh judgement, or when denied).
    pub(super) fn remove_pending_seq(&mut self, seq: u32) {
        let Some(buf) = self.inner.as_deref_mut() else {
            return;
        };
        buf.entries.retain(|entry| !(entry.phase == PlantPatchPhase::Pending && entry.seq == seq));
    }

    /// Drops all unresolved (`Pending | Stalled | Applied`) patches of `seq` on
    /// `Denied`/`Unstored`/expiry.
    pub(super) fn remove_seq(&mut self, seq: u32) {
        let Some(buf) = self.inner.as_deref_mut() else {
            return;
        };
        buf.entries.retain(|entry| {
            !(entry.seq == seq
                && matches!(
                    entry.phase,
                    PlantPatchPhase::Pending | PlantPatchPhase::Stalled | PlantPatchPhase::Applied
                ))
        });
    }

    /// Drops all unresolved (`Pending | Stalled | Applied`) patches whose sequence lies in
    /// `first..=last` on `Dropped`/`Refused`.
    pub(super) fn remove_unresolved_in(&mut self, first: u32, last: u32) {
        let Some(buf) = self.inner.as_deref_mut() else {
            return;
        };
        buf.entries.retain(|entry| {
            !(entry.seq >= first
                && entry.seq <= last
                && matches!(
                    entry.phase,
                    PlantPatchPhase::Pending | PlantPatchPhase::Stalled | PlantPatchPhase::Applied
                ))
        });
    }

    /// Silences `Pending` patches of stalled inputs (`applied_seq < seq <= stalled_seq`).
    pub(super) fn stall(&mut self, applied_seq: u32, stalled_seq: u32) {
        let Some(buf) = self.inner.as_deref_mut() else {
            return;
        };
        for entry in &mut buf.entries {
            if entry.phase == PlantPatchPhase::Pending && entry.seq > applied_seq && entry.seq <= stalled_seq {
                entry.phase = PlantPatchPhase::Stalled;
                entry.writes = false;
            }
        }
    }

    /// Retires `Pending` patches with `seq <= applied_seq` to `Applied`.
    pub(super) fn retire(&mut self, applied_seq: u32) {
        let Some(buf) = self.inner.as_deref_mut() else {
            return;
        };
        for entry in &mut buf.entries {
            if entry.phase == PlantPatchPhase::Pending && entry.seq <= applied_seq {
                entry.phase = PlantPatchPhase::Applied;
                entry.writes = true;
            }
        }
    }

    /// Marks unresolved patches of `seq` as landed with primary chunk version `version`.
    pub(super) fn land(&mut self, seq: u32, version: u32) {
        let Some(buf) = self.inner.as_deref_mut() else {
            return;
        };
        for entry in &mut buf.entries {
            if entry.seq == seq
                && matches!(entry.phase, PlantPatchPhase::Pending | PlantPatchPhase::Stalled | PlantPatchPhase::Applied)
            {
                entry.phase = PlantPatchPhase::Landed { primary_version: version, settle_tick: None };
                entry.writes = true;
            }
        }
    }

    /// Drops `Pending` patches on teleport/reset (`Predictor::reset`).
    pub(super) fn drop_pending(&mut self) {
        let Some(buf) = self.inner.as_deref_mut() else {
            return;
        };
        buf.entries.retain(|entry| entry.phase != PlantPatchPhase::Pending);
        buf.saved_pending.clear();
    }

    /// Notes an authoritative server edit heard for voxel `at` (`Predictor::hear`).
    /// An `AIR` edit clears `support_voxel` to `Mark::Nothing` regardless of the block table, so
    /// the patch promotes immediately to `AwaitingPlant` and survives any pre-retirement replay
    /// that now sees air and denies the dig.
    pub(super) fn hear(&mut self, at: VoxelPos, voxel: Voxel) {
        if !voxel.mode().is_off() {
            return;
        }
        let Some(buf) = self.inner.as_deref_mut() else {
            return;
        };
        for entry in &mut buf.entries {
            if entry.support_voxel == at {
                if voxel.block() == AIR {
                    entry.heard_air = true;
                    entry.phase = PlantPatchPhase::AwaitingPlant;
                    entry.writes = true;
                } else {
                    entry.heard_off_block = Some(voxel.block());
                }
            }
        }
    }

    /// Drops patches whose `support_voxel` chunk (or `primary_chunk` before `AwaitingPlant`) is
    /// no longer held by the replica.
    pub(super) fn leave_absent(&mut self, mut held: impl FnMut(ChunkPos) -> ChunkHeld) {
        let Some(buf) = self.inner.as_deref_mut() else {
            return;
        };
        buf.entries.retain(|entry| {
            let support_chunk = entry.support_voxel.chunk();
            if matches!(held(support_chunk), ChunkHeld::Absent) {
                return false;
            }
            if !matches!(entry.phase, PlantPatchPhase::AwaitingPlant)
                && support_chunk != entry.primary_chunk
                && matches!(held(entry.primary_chunk), ChunkHeld::Absent)
            {
                return false;
            }
            true
        });
    }

    /// Drops patches tied to a chunk leaving the replica (`Predictor::leave_chunk`).
    pub(super) fn leave_chunk(&mut self, chunk: ChunkPos) {
        let Some(buf) = self.inner.as_deref_mut() else {
            return;
        };
        buf.entries.retain(|entry| {
            if entry.support_voxel.chunk() == chunk {
                return false;
            }
            if !matches!(entry.phase, PlantPatchPhase::AwaitingPlant) && entry.primary_chunk == chunk {
                return false;
            }
            true
        });
    }

    /// Reconciles every speculative removal against what the server says of *that plant* and *that
    /// voxel* (`DESIGN-obstacles.md` §4), never promoting solely on the primary chunk's version:
    /// - Confirmed removed by the server's plant mask -> dropped immediately.
    /// - Confirmed cleared (`Mark::Nothing`) on `support_voxel` after `Landed` -> promoted to
    ///   `AwaitingPlant` so the plant never returns when the chunk arrives before the column.
    /// - Uncleared once `support_voxel`'s own chunk settled (or contradicted / past the reorder
    ///   window for a second chunk) -> dropped so a removal that never happened cannot hang.
    pub(super) fn reconcile(
        &mut self,
        table: &MorkBlockTable,
        frame_tick: u64,
        mut chunk_held: impl FnMut(ChunkPos) -> ChunkHeld,
        mut heard_version: impl FnMut(ChunkPos) -> Option<u32>,
        mut voxel: impl FnMut(VoxelPos) -> Option<Voxel>,
        mut server_plant: impl FnMut(PlantId) -> ServerPlant,
    ) {
        let Some(buf) = self.inner.as_deref_mut() else {
            return;
        };
        buf.entries.retain_mut(|entry| {
            match server_plant(entry.id) {
                ServerPlant::Removed | ServerPlant::Unfollowed => return false,
                ServerPlant::Cold | ServerPlant::Standing => {}
            }
            let support_chunk = entry.support_voxel.chunk();
            let support_held = chunk_held(support_chunk);
            if matches!(support_held, ChunkHeld::Absent) {
                return false;
            }
            if !matches!(entry.phase, PlantPatchPhase::AwaitingPlant)
                && support_chunk != entry.primary_chunk
                && matches!(chunk_held(entry.primary_chunk), ChunkHeld::Absent)
            {
                return false;
            }
            let current_mark = voxel(entry.support_voxel).and_then(|v| ground::voxel_mark(v, table));
            let heard_non_air_mark =
                entry.heard_off_block.map(|b| if table.solid(b) { Mark::Whole } else { Mark::Nothing });
            let voxel_cleared =
                entry.heard_air || current_mark == Some(Mark::Nothing) || heard_non_air_mark == Some(Mark::Nothing);
            if voxel_cleared {
                entry.phase = PlantPatchPhase::AwaitingPlant;
                entry.writes = true;
                return true;
            }
            match &mut entry.phase {
                PlantPatchPhase::AwaitingPlant
                | PlantPatchPhase::Pending
                | PlantPatchPhase::Stalled
                | PlantPatchPhase::Applied => true,
                PlantPatchPhase::Landed { primary_version, settle_tick } => {
                    if support_chunk == entry.primary_chunk {
                        let reached = heard_version(entry.primary_chunk).is_some_and(|h| h >= *primary_version)
                            || matches!(support_held, ChunkHeld::Resident(rv) if rv >= *primary_version);
                        return !reached;
                    }
                    if entry.was_sliver
                        && (current_mark.is_some_and(Mark::is_built) || heard_non_air_mark == Some(Mark::Whole))
                    {
                        return false;
                    }
                    let primary_reached = heard_version(entry.primary_chunk).is_some_and(|h| h >= *primary_version)
                        || matches!(chunk_held(entry.primary_chunk), ChunkHeld::Resident(rv) if rv >= *primary_version);
                    if primary_reached {
                        let start = *settle_tick.get_or_insert(frame_tick);
                        if frame_tick > start.saturating_add(u64::from(BUILD_OUTCOME_REPEATS)) {
                            return false;
                        }
                    }
                    true
                }
            }
        });
    }

    /// Notifies `replica` of any column whose effective `(replica_mask | predicted_mask)` changed
    /// since the last sync, using preallocated buffers so play never allocates.
    pub(super) fn sync_dirty_columns(&mut self, replica: &mut Replica) {
        self.sync_dirty_columns_with(replica, Replica::column_plant_mask, Replica::note_plant_column_dirty);
    }

    fn sync_dirty_columns_with<C>(
        &mut self,
        ctx: &mut C,
        mut replica_mask: impl FnMut(&C, ColumnPos) -> Option<u8>,
        mut note_dirty: impl FnMut(&mut C, ColumnPos),
    ) {
        let Some(buf) = self.inner.as_deref_mut() else {
            return;
        };
        buf.current_cols.clear();
        for entry in &buf.entries {
            if !entry.writes {
                continue;
            }
            let col = entry.id.column;
            let bit = 1u8 << entry.id.cell;
            if let Some((_, mask)) = buf.current_cols.iter_mut().find(|(c, _)| *c == col) {
                *mask |= bit;
            } else {
                assert!(
                    buf.current_cols.len() < buf.current_cols.capacity(),
                    "PatchedPlants::current_cols must hold every active entry's column"
                );
                buf.current_cols.push((col, bit));
            }
        }
        for &(col, cur_mask) in &buf.current_cols {
            let prev_mask = buf.published.iter().find(|&&(c, _)| c == col).map_or(0, |&(_, m)| m);
            let rep_mask = replica_mask(ctx, col).unwrap_or(0);
            if (rep_mask | prev_mask) != (rep_mask | cur_mask) {
                note_dirty(ctx, col);
            }
        }
        for &(col, prev_mask) in &buf.published {
            if buf.current_cols.iter().any(|&(c, _)| c == col) {
                continue;
            }
            let rep_mask = replica_mask(ctx, col).unwrap_or(0);
            if (rep_mask | prev_mask) != rep_mask {
                note_dirty(ctx, col);
            }
        }
        buf.published.clear();
        assert!(
            buf.current_cols.len() <= buf.published.capacity(),
            "PatchedPlants::published must hold every active column"
        );
        buf.published.extend_from_slice(&buf.current_cols);
    }
}

/// The replica's world as `terrain` reads it, with the entries of `builds` that write laid over it.
pub(super) struct Overlaid<'a, T> {
    pub terrain: &'a T,
    pub builds: &'a Builds,
}

impl<T: Terrain> Overlaid<'_, T> {
    /// What a prediction may read of the voxel: the replica's word on it with the entries laid over,
    /// and `Unready` wherever the replica's is, since an entry over a chunk not current is no ground.
    pub fn collision(&self, at: VoxelPos) -> Collision {
        match self.terrain.collision(at) {
            Collision::Voxel(voxel) => {
                Collision::Voxel(self.builds.written(at, || self.terrain.heard_version(at.chunk())).unwrap_or(voxel))
            }
            other => other,
        }
    }

    /// The voxel as the server's word and the edits heard make it, with the entries laid over;
    /// `None` where the client holds no chunk of it. What a player aims at.
    pub fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
        self.terrain
            .voxel(at)
            .map(|voxel| self.builds.written(at, || self.terrain.heard_version(at.chunk())).unwrap_or(voxel))
    }
}

impl<T: Terrain> Solids for Overlaid<'_, T> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        if self.builds.is_empty() {
            return self.terrain.solid(voxel);
        }
        let at = VoxelPos::new(voxel[0], voxel[1], voxel[2]);
        match self.collision(at) {
            Collision::Voxel(voxel) => self.terrain.table().solid(voxel.block()),
            Collision::Outside => true,
            // Record the gap on `terrain` so the replay gives up over an unready chunk.
            Collision::Unready => self.terrain.solid(voxel),
        }
    }
}

impl<T: Terrain> Ladders for Overlaid<'_, T> {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        if self.builds.is_empty() {
            return self.terrain.ladder(voxel);
        }
        match self.collision(VoxelPos::new(voxel[0], voxel[1], voxel[2])) {
            Collision::Voxel(voxel) => self.terrain.table().ladder(voxel.block()),
            Collision::Outside => None,
            Collision::Unready => self.terrain.ladder(voxel),
        }
    }
}

/// Maximum distinct plant columns cached across one prediction replay. Even a full replay window
/// with `+R_PLANT_MAX` border reaches far fewer than 32 columns; fixed inline storage allocates
/// nothing during play (`D-PSG42SGCEEZ762OS`).
const REPLAY_PLANT_CACHE: usize = 32;

#[derive(Default)]
struct ReplayPlantsBuf {
    entries: Vec<(ColumnPos, Option<ColumnPlants>)>,
    cursor: usize,
}

/// Per-replay fixed-capacity cache of [`ColumnPlants`] built from `Terrain::plant_column`.
/// Preallocated once in [`Self::open`] (`D-PSG42SGCEEZ762OS`), cleared at the start of every
/// faceted replay (`start_faceted_replay`) so removals arriving between replays are always seen,
/// and shared between `holds_faceted_box` and [`FacetedOverlaid::plant_column`] so each column is
/// worked out at most once per replay.
pub(super) struct ReplayPlants {
    inner: Option<Box<ReplayPlantsBuf>>,
}

impl ReplayPlants {
    pub const fn new() -> Self {
        Self { inner: None }
    }

    pub fn open(&mut self) {
        let buf = self.inner.get_or_insert_with(|| Box::new(ReplayPlantsBuf::default()));
        buf.entries.clear();
        buf.entries.reserve(REPLAY_PLANT_CACHE);
        buf.cursor = 0;
    }

    pub fn close(&mut self) {
        self.inner = None;
    }

    pub fn clear(&mut self) {
        if let Some(buf) = self.inner.as_deref_mut() {
            buf.entries.clear();
            buf.cursor = 0;
        }
    }

    pub fn get_or_fetch<T: Terrain>(&mut self, terrain: &T, at: ColumnPos) -> Option<ColumnPlants> {
        if !at.in_chunk_world() {
            return Some(ColumnPlants::EMPTY);
        }
        if let Some(buf) = self.inner.as_deref() {
            for &(col, plants) in &buf.entries {
                if col == at {
                    return plants;
                }
            }
        }
        let plants = terrain.plant_column(at);
        if let Some(buf) = self.inner.as_deref_mut() {
            let cap = buf.entries.capacity().min(REPLAY_PLANT_CACHE);
            if cap > 0 {
                if buf.entries.len() < cap {
                    buf.entries.push((at, plants));
                } else {
                    buf.entries[buf.cursor] = (at, plants);
                    buf.cursor = (buf.cursor + 1) % cap;
                }
            }
        }
        plants
    }
}

/// Faceted world view pairing [`Overlaid`] with owned patched copies of resident [`ChunkGround`]s
/// and speculative [`PatchedPlants`] removals so `facets::Ground` reads predicted terrain and
/// plants together.
pub(super) struct FacetedOverlaid<'a, T> {
    pub overlaid: Overlaid<'a, T>,
    pub patched: &'a PatchedGrounds,
    pub patched_plants: &'a PatchedPlants,
    /// Optional per-replay plant cache shared with `holds_faceted_box` (`None` outside a replay).
    pub plants: Option<&'a RefCell<ReplayPlants>>,
    /// True for replay and judging (any unready or missing in-world chunk notes a gap);
    /// false for aiming (reads resident chunks directly without requiring `is_current`).
    pub strict_ground: bool,
}

impl<T: Terrain> Solids for FacetedOverlaid<'_, T> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        self.overlaid.solid(voxel)
    }
}

impl<T: Terrain> Ladders for FacetedOverlaid<'_, T> {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.overlaid.ladder(voxel)
    }
}

impl<T: Terrain> facets::Ground for FacetedOverlaid<'_, T> {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        if !at.in_world() {
            return None;
        }
        if self.strict_ground && !matches!(self.overlaid.terrain.collision(at.voxel(0)), Collision::Voxel(_)) {
            self.overlaid.terrain.note_gap();
            return None;
        }
        let found = self.patched.get(at).or_else(|| self.overlaid.terrain.chunk_ground(at));
        if found.is_none() && self.strict_ground {
            self.overlaid.terrain.note_gap();
        }
        found
    }

    fn plant_rules(&self) -> Option<&PlantRules> {
        self.overlaid.terrain.plant_rules()
    }

    fn plant_column(&self, at: ColumnPos) -> Option<ColumnPlants> {
        if !at.in_chunk_world() {
            return Some(ColumnPlants::EMPTY);
        }
        let found = match self.plants {
            Some(cache) => cache.borrow_mut().get_or_fetch(self.overlaid.terrain, at),
            None => self.overlaid.terrain.plant_column(at),
        };
        if found.is_none() && self.strict_ground {
            self.overlaid.terrain.note_gap();
        }
        found.map(|col| self.patched_plants.apply(at, col))
    }
}

/// Whether replacing the current voxel at `at` with `next` clears solid ground or an unmarked
/// natural sliver that may support a standing plant, matching `server/src/sim.rs`'s
/// `clears_plant_support`. Returns `Some(was_sliver)` when it clears support, else `None`.
pub(super) fn clears_plant_support<T: Terrain>(
    view: &FacetedOverlaid<'_, T>,
    at: VoxelPos,
    next: Voxel,
) -> Option<bool> {
    let table = view.overlaid.terrain.table();
    if ground::voxel_mark(next, table) != Some(Mark::Nothing) {
        return None;
    }
    let Collision::Voxel(current) = view.overlaid.collision(at) else {
        return None;
    };
    if current == next {
        return None;
    }
    if table.solid(current.block()) {
        return Some(false);
    }
    if ground::voxel_mark(current, table).is_some() {
        return None;
    }
    let cg = facets::Ground::chunk(view, at.chunk())?;
    let (lx, ly, lz) = local_xyz(at.index());
    if cg.filled([lx, ly, lz]) {
        return Some(false);
    }
    cg.sliver([lx, ly, lz]).then_some(true)
}

/// Rebuilds `patched` from authoritative queued edits not yet baked into resident
/// [`ChunkGround`] marks, then overlays every active predicted edit in `overlaid.builds`.
/// Returns `false` if `patched` ran out of reserved capacity.
pub(super) fn sync_patched<T: Terrain>(
    overlaid: &Overlaid<'_, T>,
    patched: &mut PatchedGrounds,
    strict_ground: bool,
) -> bool {
    patched.clear();
    let table = overlaid.terrain.table();
    let mut apply = |at: VoxelPos| -> bool {
        let voxel = if strict_ground {
            match overlaid.collision(at) {
                Collision::Voxel(v) => Some(v),
                Collision::Outside | Collision::Unready => None,
            }
        } else {
            overlaid.voxel(at)
        };
        let Some(voxel) = voxel else { return true };
        let chunk = at.chunk();
        let Some(base) = overlaid.terrain.chunk_ground(chunk) else { return true };
        let Some(ground) = patched.entry_or_clone(chunk, base) else { return false };
        let (lx, ly, lz) = local_xyz(at.index());
        ground.set_mark([lx, ly, lz], ground::voxel_mark(voxel, table));
        true
    };
    let mut ok = true;
    overlaid.terrain.for_each_queued_edit(!strict_ground, &mut |at| {
        if ok && !apply(at) {
            ok = false;
        }
    });
    if !ok {
        return false;
    }
    for entry in overlaid.builds.iter() {
        if !entry.writes() {
            continue;
        }
        for (i, edit) in entry.plan().iter().enumerate() {
            if !entry.edit_writes(i) {
                continue;
            }
            if overlaid.builds.written(edit.at, || overlaid.terrain.heard_version(edit.at.chunk())).is_none() {
                continue;
            }
            if !apply(edit.at) {
                return false;
            }
        }
    }
    true
}

/// Applies one newly landed predicted edit onto `patched` mid-replay without rebuilding the table.
pub(super) fn patch_edit<T: Terrain>(terrain: &T, patched: &mut PatchedGrounds, at: VoxelPos, voxel: Voxel) -> bool {
    let chunk = at.chunk();
    let Some(base) = terrain.chunk_ground(chunk) else { return true };
    let Some(ground) = patched.entry_or_clone(chunk, base) else { return false };
    let (lx, ly, lz) = local_xyz(at.index());
    ground.set_mark([lx, ly, lz], ground::voxel_mark(voxel, terrain.table()));
    true
}

/// Whether a build was denied for the stance of who builds, which no other actor and no chunk has a say in: the
/// verdict is as certain as the replay's own state, whatever the client cannot see.
fn stance_decides(denied: Option<&Denied>) -> bool {
    denied == Some(&Denied::Stance)
}

/// What the client's judge made of a faceted build.
pub(super) struct FacetedVerdict {
    pub result: Result<EditPlan, Denied>,
    pub cause: Option<Cause>,
}

/// Judges `build` on faceted ground by [`build::plan_faceted`], as the server will when the
/// player's state at the start of its step is `own`, `stale_ticks` after the newest frame.
pub(super) fn judge_faceted<T: Terrain + Crowd>(
    view: &FacetedOverlaid<'_, T>,
    rules: &Rules<'_>,
    build: Build,
    own: &ActorState,
    stale_ticks: u64,
) -> FacetedVerdict {
    let terrain = view.overlaid.terrain;
    terrain.clear_gap();
    let unready = Cell::new(false);
    let read = |at: VoxelPos| match view.overlaid.collision(at) {
        Collision::Voxel(voxel) => Some(voxel),
        Collision::Outside => None,
        Collision::Unready => {
            unready.set(true);
            None
        }
    };
    let told = ActorState { position: told_position(&own.position), ..*own };
    let standing =
        std::iter::once((rules.habitus, own)).chain(terrain.others().map(|other| (other.habitus, other.state)));
    let result = build::plan_faceted(rules.habitus, terrain.table(), build, &told, view, read, standing);
    let cause = if stance_decides(result.as_ref().err()) {
        None
    } else if unready.get() || terrain.gap() {
        Some(Cause::Unready)
    } else if let Some(crowd) = crowded_faceted(terrain, rules, build, &result, stale_ticks) {
        Some(crowd)
    } else if let Ok(plan) = &result {
        // Count every distinct chunk needing a shown slot across earlier writing builds (including
        // earlier builds judged in this replay before `sync_overlays` runs) together with `plan`.
        let mut chunks = [ChunkPos::new(0, 0, 0); MAX_PATCHED_GROUND_CHUNKS];
        let mut count = 0usize;
        let mut overflow = false;
        let mut push = |chunk: ChunkPos| {
            if !chunks[..count].contains(&chunk) {
                if count < chunks.len() {
                    chunks[count] = chunk;
                    count += 1;
                } else {
                    overflow = true;
                }
            }
        };
        for entry in view.overlaid.builds.iter() {
            if !entry.writes() {
                continue;
            }
            let caught_up =
                |(with, version)| matches!(terrain.chunk_held(with), ChunkHeld::Resident(rv) if rv >= version);
            for (i, edit) in entry.plan().iter().enumerate() {
                if entry.edit_writes(i) && !entry.retired_by(edit.at.chunk()).is_some_and(caught_up) {
                    push(edit.at.chunk());
                }
            }
        }
        for edit in plan.iter() {
            push(edit.at.chunk());
        }
        (overflow || !terrain.has_shown_slots(&chunks[..count])).then_some(Cause::NoSlot)
    } else {
        None
    };
    FacetedVerdict { result, cause }
}

/// Cardinal neighbour offsets for conservative bystander crowding checks when a faceted place was
/// denied as `Occupied` on a made-whole neighbouring ground voxel.
const CROWD_SIDES: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

fn crowded_faceted<T: Terrain + Crowd>(
    terrain: &T,
    rules: &Rules<'_>,
    build: Build,
    result: &Result<EditPlan, Denied>,
    stale_ticks: u64,
) -> Option<Cause> {
    let Build::Place { at, .. } = build else { return None };
    if terrain.told_incomplete() {
        return Some(Cause::FullFrame);
    }
    let near = |other: Other<'_>| {
        #[allow(clippy::cast_precision_loss)]
        let seconds =
            stale_ticks.saturating_add(other.silent_ticks).min(u64::from(u16::MAX)) as f32 * rules.step_seconds;
        // On facets a fall can slide sideways at up to half terminal_speed (DESIGN.md section 10).
        let speed = other.habitus.highest_speed().max(other.habitus.terminal_speed / 2.0);
        let margin = speed * seconds;
        match result {
            Ok(plan) => plan
                .iter()
                .any(|edit| build::stands_within_faceted(other.habitus, &other.state.position, edit.at, margin)),
            Err(Denied::Occupied) => {
                build::stands_within_faceted(other.habitus, &other.state.position, at, margin)
                    || CROWD_SIDES.iter().any(|&[dx, dy, dz]| {
                        let n = VoxelPos::new(at.x.wrapping_add(dx), at.y.wrapping_add(dy), at.z.wrapping_add(dz));
                        build::stands_within_faceted(other.habitus, &other.state.position, n, margin)
                    })
            }
            Err(_) => build::stands_within_faceted(other.habitus, &other.state.position, at, margin),
        }
    };
    terrain.others().any(near).then_some(Cause::Crowded)
}

/// What a player looking along `look` from eyes `eye_height` above the feet of an actor of `habitus` at
/// `feet` aims at on faceted ground in `view`.
pub(super) fn aim_faceted<T: Terrain>(
    view: &FacetedOverlaid<'_, T>,
    habitus: &MorkHabitus,
    look: Look,
    feet: &MorkPosition,
    eye_height: f32,
) -> Option<Aim> {
    let table = view.overlaid.terrain.table();
    build::aim_faceted(habitus, table, feet, eye_height, look, view, |at| view.overlaid.voxel(at))
}

/// What the client's judge made of a build.
pub(super) struct Verdict {
    /// What the server's rules say, in the world the client has.
    pub result: Result<MorkBlockId, Denied>,
    /// Why that is not to be taken for a guess, if it is not.
    pub cause: Option<Cause>,
}

/// Judges `build` by the server's rules, as the server will when the player's state at the start of its
/// step is `own`, `stale_ticks` after the newest frame the others were seen in.
pub(super) fn judge<T: Terrain + Crowd>(
    view: &Overlaid<'_, T>,
    rules: &Rules<'_>,
    build: Build,
    own: &ActorState,
    stale_ticks: u64,
) -> Verdict {
    let unready = Cell::new(false);
    let read = |at: VoxelPos| match view.collision(at) {
        Collision::Voxel(voxel) => Some(voxel.block()),
        // The world's edge is no voxel the server holds either.
        Collision::Outside => None,
        Collision::Unready => {
            unready.set(true);
            None
        }
    };
    // From where the server is told the player stands, with the others as the frame told them, and the
    // player's own box where it is.
    let told = ActorState { position: told_position(&own.position), ..*own };
    let standing =
        std::iter::once((rules.habitus, own)).chain(view.terrain.others().map(|other| (other.habitus, other.state)));
    let result = build::judge(rules.habitus, view.terrain.table(), build, &told, read, standing);
    let cause = if stance_decides(result.as_ref().err()) {
        None
    } else if unready.get() {
        Some(Cause::Unready)
    } else if let Some(crowd) = crowded(view.terrain, rules, build, stale_ticks) {
        Some(crowd)
    } else if result.is_ok() && !view.terrain.has_shown_slot(build.at().chunk()) {
        Some(Cause::NoSlot)
    } else {
        None
    };
    Verdict { result, cause }
}

/// Why a placing may not be what the server will judge it for want of knowing who is where: the client
/// sees each of the others as the server last told of it, its own `silent_ticks` and the `stale_ticks`
/// of the newest tick heard before, and anyone may have moved as far as the kind's highest speed carries
/// it since. A told set that may have left an actor out is not known at all.
fn crowded<T: Terrain + Crowd>(terrain: &T, rules: &Rules<'_>, build: Build, stale_ticks: u64) -> Option<Cause> {
    let Build::Place { at, .. } = build else { return None };
    if terrain.told_incomplete() {
        return Some(Cause::FullFrame);
    }
    let near = |other: Other<'_>| {
        // A few ticks, a few hundred at the most: exact in an f32.
        #[allow(clippy::cast_precision_loss)]
        let seconds =
            stale_ticks.saturating_add(other.silent_ticks).min(u64::from(u16::MAX)) as f32 * rules.step_seconds;
        build::stands_within(other.habitus, &other.state.position, at, other.habitus.highest_speed() * seconds)
    };
    terrain.others().any(near).then_some(Cause::Crowded)
}

/// What a player looking along `look` from eyes `eye_height` above the feet of an actor of `habitus` at `feet`
/// aims at, in the world `view` shows.
pub(super) fn aim<T: Terrain>(
    view: &Overlaid<'_, T>,
    habitus: &MorkHabitus,
    look: Look,
    feet: &MorkPosition,
    eye_height: f32,
) -> Option<Aim> {
    let table = view.terrain.table();
    build::aim_from(habitus, table, feet, eye_height, look, |at| view.voxel(at).map(Voxel::block))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patched_plants_dirty_column_buffers_match_entry_capacity() {
        let mut pp = PatchedPlants::new();
        pp.open(1);
        let entry_cap = MAX_EDIT_VOXELS * 2;
        assert!(entry_cap > MAX_EDIT_CHUNKS * 2, "entry capacity exceeds the old 8-column budget");
        let buf = pp.inner.as_deref().expect("open allocates inner buffers");
        assert!(buf.published.capacity() >= buf.entries.capacity());
        assert!(buf.current_cols.capacity() >= buf.entries.capacity());

        for i in 0..entry_cap {
            let cx = i32::try_from(i).expect("small column index");
            let col = ColumnPos::new(cx, 0);
            let id = PlantId { column: col, cell: 0 };
            let support = VoxelPos::new(cx * 16, 0, 0);
            let primary = ChunkPos::new(cx, 0, 0);
            assert!(
                pp.insert_pending(u32::try_from(i + 1).expect("small seq"), id, support, primary, false),
                "entry {i} fits in open(1) capacity {entry_cap}"
            );
        }

        let mut dirty = Vec::new();
        pp.sync_dirty_columns_with(&mut dirty, |_, _| Some(0), Vec::push);
        assert_eq!(dirty.len(), entry_cap, "every distinct entry column must be marked dirty on appear");
        for i in 0..entry_cap {
            let col = ColumnPos::new(i32::try_from(i).expect("small index"), 0);
            assert!(dirty.contains(&col), "missing dirty notification for {col:?}");
        }

        dirty.clear();
        pp.sync_dirty_columns_with(&mut dirty, |_, _| Some(0), Vec::push);
        assert!(dirty.is_empty(), "unchanged published columns do not re-dirty");

        for i in 0..entry_cap {
            pp.remove_seq(u32::try_from(i + 1).expect("small seq"));
        }
        pp.sync_dirty_columns_with(&mut dirty, |_, _| Some(0), Vec::push);
        assert_eq!(dirty.len(), entry_cap, "every distinct entry column must be marked dirty on rollback");
    }
}
