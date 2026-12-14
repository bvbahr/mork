//! Shown slots for chunks with predicted builds (`DESIGN.md`, Drawn terrain).
//!
//! A chunk whose predicted entries write the view is drawn from one shown slot built by a
//! `JobKind::Overlay` worker job: the resident chunk with those voxels written in. Its mesh, and
//! its neighbours' meshes, read the shown slot (`MeshJob::sources`) and never its resident slot
//! while its entries write the view. Once the chunk has no entries that write the view and a
//! resident mesh at or after every landed version `V` has been drawn, the shown slot is released.
//!
//! This sub-step holds at most one shown slot per chunk: a change while that slot is building or
//! pinned by meshes in flight waits (`shown_slot_waits`) until the slot is free, then rebuilds
//! from the entries as they stand then.

use crate::clock;
use crate::content::MAX_PREDICTED_BUILDS;
use crate::session::{Job, JobKind, OverlayVoxel, SlotState, Task};
use crate::world::ChunkPos;

use super::{NO_ENTRY, Replica};

/// Sentinel in `Entry::shown` when the chunk has no shown-slot state.
pub(super) const NO_SHOWN: u32 = u32::MAX;

/// Test-only counters for the drawn-terrain invariants (`server/tests/world.rs#dig`).
#[cfg(any(test, feature = "test-hooks"))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrawnChecks {
    /// Mesh jobs submitted (for the chunk itself or a neighbour) that took a chunk's resident
    /// slot as a source while that chunk had predicted entries writing the view. Must stay 0.
    pub resident_source_while_writing: u64,
    /// Resident meshes drawn for a chunk at a version below its landed version `V` (or while
    /// active) after it had already drawn from a shown slot and before that slot was released.
    /// Must stay 0.
    pub resident_drawn_below_landed: u64,
    /// Shown-slot meshes published for chunks with predicted builds (reported, not asserted).
    pub shown_meshes_drawn: u64,
    /// Shown-slot rebuilds that waited because the chunk's single slot was still building or pinned.
    pub shown_slot_waits: u64,
    /// Shown slots currently in use (not on the free stack).
    pub shown_slots_in_use: u32,
    /// Highest number of shown slots in use at once.
    pub shown_slots_high_water: u32,
}

const MAX_VOXELS: usize = MAX_PREDICTED_BUILDS as usize;

#[cfg(any(test, feature = "test-hooks"))]
const MAX_OBSERVED: usize = 256;

/// Independent test-only observer of the predictor's writing state and drawn/landed floor per
/// chunk, kept separate from `ShownState` so `DrawnChecks` counters trip if `ShownState` or
/// `complete_mesh` ever violates a drawn invariant.
#[cfg(any(test, feature = "test-hooks"))]
#[derive(Clone, Copy, Debug)]
struct ObservedChunk {
    pos: ChunkPos,
    writing: bool,
    drawn_from_shown: bool,
    landed_floor: u32,
    sync_gen: u32,
}

#[cfg(any(test, feature = "test-hooks"))]
impl Default for ObservedChunk {
    fn default() -> Self {
        Self { pos: ChunkPos::new(0, 0, 0), writing: false, drawn_from_shown: false, landed_floor: 0, sync_gen: 0 }
    }
}

#[cfg(any(test, feature = "test-hooks"))]
pub(super) struct DrawnObserver {
    entries: [ObservedChunk; MAX_OBSERVED],
    len: usize,
}

#[cfg(any(test, feature = "test-hooks"))]
impl Default for DrawnObserver {
    fn default() -> Self {
        Self { entries: [ObservedChunk::default(); MAX_OBSERVED], len: 0 }
    }
}

#[cfg(any(test, feature = "test-hooks"))]
impl DrawnObserver {
    fn find(&self, pos: ChunkPos) -> Option<usize> {
        self.entries[..self.len].iter().position(|e| e.pos == pos)
    }

    pub(super) fn note_landed(&mut self, pos: ChunkPos, version: u32) {
        if let Some(at) = self.find(pos) {
            self.entries[at].landed_floor = self.entries[at].landed_floor.max(version);
        }
    }

    pub(super) fn observe_overlay(&mut self, pos: ChunkPos, has_voxels: bool, max_landed: u32, sync_gen: u32) {
        if has_voxels {
            if let Some(at) = self.find(pos) {
                let obs = &mut self.entries[at];
                obs.writing = true;
                obs.sync_gen = sync_gen;
                obs.landed_floor = obs.landed_floor.max(max_landed);
            } else {
                assert!(self.len < MAX_OBSERVED, "DrawnObserver capacity ({MAX_OBSERVED}) exceeded");
                self.entries[self.len] =
                    ObservedChunk { pos, writing: true, drawn_from_shown: false, landed_floor: max_landed, sync_gen };
                self.len += 1;
            }
        } else if max_landed > 0
            && let Some(at) = self.find(pos)
        {
            self.entries[at].landed_floor = self.entries[at].landed_floor.max(max_landed);
        }
    }

    pub(super) fn finish_sync(&mut self, sync_gen: u32) {
        let mut at = self.len;
        while at > 0 {
            at -= 1;
            if self.entries[at].sync_gen != sync_gen {
                self.entries[at].writing = false;
            }
            if !self.entries[at].writing && !self.entries[at].drawn_from_shown {
                self.len -= 1;
                self.entries[at] = self.entries[self.len];
            }
        }
    }

    pub(super) fn unwant(&mut self, pos: ChunkPos) {
        if let Some(at) = self.find(pos) {
            self.len -= 1;
            self.entries[at] = self.entries[self.len];
        }
    }

    pub(super) fn is_writing(&self, pos: ChunkPos) -> bool {
        self.find(pos).is_some_and(|at| self.entries[at].writing)
    }

    pub(super) fn on_shown_drawn(&mut self, pos: ChunkPos) {
        if let Some(at) = self.find(pos) {
            self.entries[at].drawn_from_shown = true;
        } else {
            assert!(self.len < MAX_OBSERVED, "DrawnObserver capacity ({MAX_OBSERVED}) exceeded");
            self.entries[self.len] =
                ObservedChunk { pos, writing: false, drawn_from_shown: true, landed_floor: 0, sync_gen: 0 };
            self.len += 1;
        }
    }

    /// Records a resident mesh being published for `pos` at `version`. Returns `true` when that
    /// violates the drawn invariant (published while writing or below `landed_floor` after a
    /// shown mesh was drawn).
    pub(super) fn on_resident_drawn(&mut self, pos: ChunkPos, version: u32) -> bool {
        let Some(at) = self.find(pos) else { return false };
        let obs = &mut self.entries[at];
        if !obs.drawn_from_shown {
            return false;
        }
        if obs.writing || version < obs.landed_floor {
            return true;
        }
        obs.drawn_from_shown = false;
        if !obs.writing {
            self.len -= 1;
            self.entries[at] = self.entries[self.len];
        }
        false
    }
}

/// Where the chunk's single shown slot stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SlotPhase {
    /// No overlay job is in flight and no completed overlay payload is held.
    Idle,
    /// A `JobKind::Overlay` job is currently in flight in `slot`.
    Building,
    /// `slot` holds a delivered `Ready` overlay payload.
    Ready,
}

/// Per-chunk shown-slot state, allocated from `Tables::shown_states` only while a chunk has
/// writing entries, so `Entry` stays compact and active states are bounded by `MAX_PREDICTED_BUILDS`.
#[derive(Clone, Copy)]
pub(super) struct ShownState {
    /// The `Replica` entry index this state belongs to.
    pub(super) entry: u32,
    /// The chunk slot from `free_shown_slots` assigned to this chunk, if acquired.
    pub(super) slot: Option<u32>,
    pub(super) phase: SlotPhase,
    /// True when the desired voxels or resident version changed and an overlay rebuild is owed.
    pub(super) dirty: bool,
    /// True once this chunk has drawn a mesh built from a shown slot during this shown-slot lifetime.
    pub(super) drawn: bool,
    /// The resident version `slot` was built (or is being built) from.
    pub(super) resident_version: u32,
    /// Last `overlay_sync_gen` in which this chunk had writing entries.
    pub(super) sync_gen: u32,
    /// Voxels currently built (or being built) in `slot`.
    pub(super) built_len: u32,
    pub(super) built: [OverlayVoxel; MAX_VOXELS],
    /// Latest desired voxels to build into `slot`.
    pub(super) desired_len: u32,
    pub(super) desired: [OverlayVoxel; MAX_VOXELS],
}

impl ShownState {
    pub(super) const VACANT: Self = Self {
        entry: NO_ENTRY,
        slot: None,
        phase: SlotPhase::Idle,
        dirty: false,
        drawn: false,
        resident_version: 0,
        sync_gen: 0,
        built_len: 0,
        built: [OverlayVoxel { index: 0, block: 0 }; MAX_VOXELS],
        desired_len: 0,
        desired: [OverlayVoxel { index: 0, block: 0 }; MAX_VOXELS],
    };

    fn built_slice(&self) -> &[OverlayVoxel] {
        &self.built[..self.built_len as usize]
    }
}

impl Replica {
    /// Whether `slot` is one of the session's shown slots (above the regular chunk slots).
    pub(super) fn is_shown_slot(&self, slot: u32) -> bool {
        slot >= self.shown_slot_base
    }

    /// Whether a predicted build in `pos` can be drawn: true when the chunk already holds a shown
    /// slot, or when the shown-slot pool has a free slot.
    pub fn can_show_chunk(&self, pos: ChunkPos) -> bool {
        if self.ending || self.predicted_slots == 0 {
            return false;
        }
        if let Some(index) = self.entry_of(pos) {
            let state_idx = self.tables.entries[index].shown;
            if state_idx != NO_SHOWN && self.tables.shown_states[state_idx as usize].slot.is_some() {
                return true;
            }
        }
        !self.tables.free_shown_slots.is_empty()
    }

    /// Shown slots currently held by entries or still pinned by in-flight meshes.
    pub fn shown_slots_in_use(&self) -> u32 {
        let free = u32::try_from(self.tables.free_shown_slots.len()).expect("shown slots fit u32");
        self.predicted_slots.saturating_sub(free)
    }

    /// Highest number of shown slots in use at once during this session.
    pub fn shown_slots_high_water(&self) -> u32 {
        self.shown_slots_high_water
    }

    /// Shown-slot rebuilds that waited because the chunk's single slot was still building or pinned.
    pub fn shown_slot_waits(&self) -> u64 {
        self.shown_slot_waits
    }

    /// Test-only snapshot of the drawn-terrain invariant counters.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn drawn_checks(&self) -> DrawnChecks {
        DrawnChecks {
            shown_slot_waits: self.shown_slot_waits,
            shown_slots_in_use: self.shown_slots_in_use(),
            shown_slots_high_water: self.shown_slots_high_water,
            ..self.drawn_checks
        }
    }

    /// Records that a predicted build in `pos` landed at chunk version `version`, raising the
    /// chunk's release floor `V` even if the entry leaves `Builds` on the same pump.
    pub fn note_landed(&mut self, pos: ChunkPos, version: u32) {
        if self.ending || self.predicted_slots == 0 {
            return;
        }
        #[cfg(any(test, feature = "test-hooks"))]
        self.drawn_observer.note_landed(pos, version);
        let Some(index) = self.entry_of(pos) else { return };
        let entry = &mut self.tables.entries[index];
        if entry.shown != NO_SHOWN || entry.releasing {
            entry.release_version = entry.release_version.max(version);
        }
    }

    /// Begins a sync pass from `Predictor::builds` into the replica's shown slots.
    pub fn begin_overlay_sync(&mut self) {
        self.overlay_sync_gen = self.overlay_sync_gen.wrapping_add(1);
    }

    /// Clears any active `ShownState` whose chunk is no longer written (`!keep(pos, resident)`),
    /// freeing its `ShownState` before new chunks are added in the same sync pass so
    /// `shown_capacity` (`MAX_PREDICTED_BUILDS`) is never exceeded across a chunk replacement.
    pub fn clear_unwritten_overlays(&mut self, mut keep: impl FnMut(ChunkPos, Option<u32>) -> bool) {
        if self.ending || self.predicted_slots == 0 {
            return;
        }
        let mut at = self.tables.active_shown.len();
        while at > 0 {
            at -= 1;
            let state_idx = self.tables.active_shown.as_slice()[at] as usize;
            let index = self.tables.shown_states[state_idx].entry as usize;
            let entry = &self.tables.entries[index];
            let pos = entry.pos;
            let resident = entry.resident.map(|r| r.state.version);
            if !keep(pos, resident) {
                self.clear_overlay(state_idx);
            }
        }
    }

    /// Updates the desired overlay for `pos` from its currently writing entries and highest landed
    /// version `max_landed`. Entries whose voxel already equals the resident block are skipped.
    pub fn set_overlay(&mut self, pos: ChunkPos, voxels: &[OverlayVoxel], max_landed: u32) {
        if self.ending || self.predicted_slots == 0 {
            return;
        }
        let Some(index) = self.entry_of(pos) else { return };
        let Some(resident) = self.tables.entries[index].resident else { return };

        #[cfg(any(test, feature = "test-hooks"))]
        self.drawn_observer.observe_overlay(pos, !voxels.is_empty(), max_landed, self.overlay_sync_gen);

        if voxels.is_empty() {
            let entry = &mut self.tables.entries[index];
            if entry.shown != NO_SHOWN || entry.releasing {
                entry.release_version = entry.release_version.max(max_landed);
            }
            return;
        }

        let mut filtered = [OverlayVoxel::default(); MAX_VOXELS];
        let mut filtered_len = 0usize;
        for &voxel in voxels.iter().take(MAX_VOXELS) {
            if self.api.chunk_block(resident.slot, usize::from(voxel.index)) != Some(voxel.block) {
                filtered[filtered_len] = voxel;
                filtered_len += 1;
            }
        }

        let state_idx = if self.tables.entries[index].shown == NO_SHOWN {
            let Some(fresh) = self.tables.free_shown_states.pop() else { return };
            self.tables.active_shown.push(fresh);
            self.tables.entries[index].shown = fresh;
            self.tables.shown_states[fresh as usize] =
                ShownState { entry: u32::try_from(index).expect("the held volume is small"), ..ShownState::VACANT };
            self.shown_entries += 1;
            self.unsettle();
            fresh as usize
        } else {
            self.tables.entries[index].shown as usize
        };

        let entry = &mut self.tables.entries[index];
        entry.release_version = entry.release_version.max(max_landed);

        let shown = &mut self.tables.shown_states[state_idx];
        shown.sync_gen = self.overlay_sync_gen;

        let desired_slice = &filtered[..filtered_len];
        let needs_build = shown.slot.is_none()
            || shown.phase == SlotPhase::Idle
            || shown.resident_version != resident.state.version
            || shown.built_slice() != desired_slice;

        shown.desired_len = u32::try_from(filtered_len).expect("overlay len fits u32");
        shown.desired[..filtered_len].copy_from_slice(desired_slice);

        if needs_build {
            let busy = shown
                .slot
                .is_some_and(|slot| shown.phase == SlotPhase::Building || self.tables.pins[slot as usize] > 0);
            if busy {
                if !shown.dirty {
                    self.shown_slot_waits = self.shown_slot_waits.saturating_add(1);
                }
                shown.dirty = true;
            } else {
                shown.dirty = true;
                self.try_start_overlay(index);
            }
        } else if shown.dirty {
            let ready = shown.phase == SlotPhase::Ready;
            shown.dirty = false;
            if ready {
                self.touch(index);
            }
        }
    }

    /// Ends a sync pass: any shown-slot chunk not seen in this pass has no writing entries left
    /// and begins releasing back to its resident slot.
    pub fn finish_overlay_sync(&mut self) {
        if self.ending || self.predicted_slots == 0 {
            return;
        }
        let sync_gen = self.overlay_sync_gen;
        #[cfg(any(test, feature = "test-hooks"))]
        self.drawn_observer.finish_sync(sync_gen);
        let mut at = self.tables.active_shown.len();
        while at > 0 {
            at -= 1;
            let state_idx = self.tables.active_shown.as_slice()[at] as usize;
            if self.tables.shown_states[state_idx].sync_gen != sync_gen {
                self.clear_overlay(state_idx);
            }
        }
    }

    /// Frees a chunk's `ShownState` and shown slot once it has no remaining writing entries. If the
    /// chunk already drew from a shown slot (or was already releasing) and still has a resident
    /// chunk, marks `Entry::releasing` so it waits for a resident mesh `>= release_version`.
    pub(super) fn clear_overlay(&mut self, state_idx: usize) {
        let shown = self.tables.shown_states[state_idx];
        let index = shown.entry as usize;
        let has_resident = self.tables.entries[index].resident.is_some();
        if (shown.drawn || self.tables.entries[index].releasing) && has_resident {
            if !self.tables.entries[index].releasing {
                self.tables.entries[index].releasing = true;
                self.releasing_entries += 1;
            }
        } else {
            if self.tables.entries[index].releasing {
                self.tables.entries[index].releasing = false;
                self.releasing_entries -= 1;
            }
            self.tables.entries[index].release_version = 0;
        }
        self.release_shown_state(state_idx);
        if has_resident {
            self.touch(index);
        }
    }

    /// Starts (or rebuilds) the chunk's `JobKind::Overlay` job in its single shown slot when the
    /// slot is free and unpinned.
    pub(super) fn try_start_overlay(&mut self, index: usize) {
        if self.ending {
            return;
        }
        let state_idx = self.tables.entries[index].shown;
        if state_idx == NO_SHOWN {
            return;
        }
        let shown = self.tables.shown_states[state_idx as usize];
        if !shown.dirty || shown.phase == SlotPhase::Building {
            return;
        }
        let Some(resident) = self.tables.entries[index].resident else { return };

        let had_slot = shown.slot.is_some();
        let slot = if let Some(existing) = shown.slot {
            if self.tables.pins[existing as usize] > 0 {
                return;
            }
            if shown.phase == SlotPhase::Ready {
                assert!(self.api.release(Task::Chunk(existing)), "a ready shown slot had its completion delivered");
            }
            existing
        } else {
            let Some(fresh) = self.tables.free_shown_slots.pop() else {
                self.retry_shown(index);
                return;
            };
            let in_use = self.shown_slots_in_use();
            self.shown_slots_high_water = self.shown_slots_high_water.max(in_use);
            fresh
        };

        let job = Job {
            kind: JobKind::Overlay,
            pos: self.tables.entries[index].pos,
            seed: 0,
            version: resident.state.version,
            expected_hash: 0,
            source: resident.slot,
            input_len: 0,
            edit_index: 0,
            edit_block: 0,
        };
        let desired_len = shown.desired_len as usize;
        let submitted = self.api.request_overlay(slot, &job, &shown.desired[..desired_len], clock::now_ns())
            && self.pool.submit(Task::Chunk(slot));
        if !submitted {
            self.api.unrequest(Task::Chunk(slot));
            let shown = &mut self.tables.shown_states[state_idx as usize];
            if had_slot {
                // Keep the chunk's existing slot reserved in `Idle` so no other chunk can steal it
                // while we wait for room in the worker queue (`DESIGN.md`, Drawn terrain).
                shown.slot = Some(slot);
                shown.phase = SlotPhase::Idle;
                shown.built_len = 0;
            } else {
                self.tables.owner[slot as usize] = NO_ENTRY;
                self.tables.free_shown_slots.push(slot);
                shown.slot = None;
                shown.phase = SlotPhase::Idle;
            }
            self.retry(index);
            return;
        }

        // Pin the resident chunk slot the overlay worker reads from.
        self.tables.pins[resident.slot as usize] += 1;
        self.tables.owner[slot as usize] = u32::try_from(index).expect("the held volume is small");
        let shown = &mut self.tables.shown_states[state_idx as usize];
        shown.slot = Some(slot);
        shown.phase = SlotPhase::Building;
        shown.dirty = false;
        shown.resident_version = resident.state.version;
        shown.built_len = shown.desired_len;
        shown.built[..desired_len].copy_from_slice(&shown.desired[..desired_len]);
        self.unsettle();
    }

    /// Handles completion of a `JobKind::Overlay` worker job for `index` in `slot`.
    pub(super) fn complete_overlay(&mut self, index: usize, slot: u32) {
        let state_idx = self.tables.entries[index].shown;
        if state_idx == NO_SHOWN || self.tables.shown_states[state_idx as usize].slot != Some(slot) {
            self.give_back(slot);
            return;
        }
        let state_idx = state_idx as usize;
        if self.api.state(Task::Chunk(slot)) == SlotState::Ready {
            self.tables.shown_states[state_idx].phase = SlotPhase::Ready;
            if self.tables.shown_states[state_idx].dirty {
                self.try_start_overlay(index);
            } else {
                self.touch(index);
            }
        } else {
            self.give_back(slot);
            let shown = &mut self.tables.shown_states[state_idx];
            shown.slot = None;
            shown.phase = SlotPhase::Idle;
            if !self.ending {
                shown.dirty = true;
                self.retry(index);
            }
        }
    }

    /// Releases a chunk's shown-slot state and returns its slot (once unpinned) to `free_shown_slots`.
    pub(super) fn release_shown_state(&mut self, state_idx: usize) {
        let shown = self.tables.shown_states[state_idx];
        self.tables.entries[shown.entry as usize].shown = NO_SHOWN;
        self.free_shown_state(state_idx, shown.slot, shown.phase);
    }

    /// Releases a shown-slot state for a chunk that `unwant` has already vacated.
    pub(super) fn unwant_shown(&mut self, state_idx: usize) {
        let shown = self.tables.shown_states[state_idx];
        self.free_shown_state(state_idx, shown.slot, shown.phase);
    }

    fn retire_shown_slot(&mut self, slot: u32, phase: SlotPhase) {
        match phase {
            SlotPhase::Idle => {
                self.tables.owner[slot as usize] = NO_ENTRY;
                self.tables.free_shown_slots.push(slot);
            }
            SlotPhase::Building => {
                self.tables.owner[slot as usize] = NO_ENTRY;
                self.api.cancel(Task::Chunk(slot));
            }
            SlotPhase::Ready => self.retire(slot),
        }
    }

    fn free_shown_state(&mut self, state_idx: usize, slot: Option<u32>, phase: SlotPhase) {
        if let Some(slot) = slot {
            self.retire_shown_slot(slot, phase);
        }
        let target = u32::try_from(state_idx).expect("shown state index fits u32");
        if let Some(pos) = self.tables.active_shown.as_slice().iter().position(|&id| id == target) {
            self.tables.active_shown.swap_remove(pos);
        }
        self.tables.shown_states[state_idx] = ShownState::VACANT;
        self.tables.free_shown_states.push(target);
        self.shown_entries -= 1;
        self.unsettle();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "DrawnObserver capacity")]
    fn drawn_observer_panics_past_capacity() {
        let mut observer = DrawnObserver::default();
        for i in 0..=MAX_OBSERVED {
            observer.observe_overlay(ChunkPos::new(i32::try_from(i).expect("small"), 0, 0), true, 0, 1);
        }
    }
}
