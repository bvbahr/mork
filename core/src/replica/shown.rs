//! Shown slots for chunks with predicted builds: overlays are drawn without mutating the
//! authoritative resident chunk.
//!
//! A chunk whose predicted entries write the view is drawn from a shown slot built by a
//! `JobKind::Overlay` worker job: the resident chunk with those voxels written in. Its mesh, and
//! its neighbours' meshes, read the shown slot (`MeshJob::sources`) and never its resident slot
//! while its entries write the view. Once the chunk has no entries that write the view and a
//! resident mesh at or after every landed version `V` has been drawn, the shown slot is released.
//!
//! A chunk holds at most two shown slots: the one currently drawn (`current`) and one being built
//! or still pinned by in-flight meshes (`Entry::shown_slots <= 2`). A rebuild while meshes pin the
//! old slot takes a fresh second slot from the pool; a further rebuild while both slots are held
//! waits (`shown_slot_waits`, with durations tracked in `shown_slot_wait_ns_total` and
//! `shown_slot_wait_ns_max`) until a pinned slot is freed, then runs one rebuild from the chunk's
//! entries as they stand at that moment.

use crate::clock;
use crate::session::{Job, JobKind, MAX_OVERLAY_VOXELS, OverlayVoxel, SlotState, Task};
use crate::world::ChunkPos;
use crate::world::block::AIR;
use crate::world::voxel::Voxel;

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
    /// Shown-slot rebuilds that waited because a slot was building, both slots were pinned, or the pool was empty.
    pub shown_slot_waits: u64,
    /// Total nanoseconds spent waiting across completed shown-slot waits.
    pub shown_slot_wait_ns_total: u64,
    /// Longest single shown-slot wait, in nanoseconds.
    pub shown_slot_wait_ns_max: u64,
    /// Shown slots currently in use (not on the free stack).
    pub shown_slots_in_use: u32,
    /// Highest number of shown slots in use at once.
    pub shown_slots_high_water: u32,
}

const MAX_VOXELS: usize = MAX_OVERLAY_VOXELS;

/// A place in a list of overrides that holds none.
const NO_VOXEL: OverlayVoxel = OverlayVoxel { index: 0, voxel: Voxel::bare(AIR).unwrap() };

#[cfg(any(test, feature = "test-hooks"))]
const MAX_OBSERVED: usize = 512;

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

/// Maximum number of shown slots one chunk may hold at once (one drawn, one building or pinned).
const MAX_CHUNK_SHOWN_SLOTS: u8 = 2;

/// Where the chunk's in-progress shown-slot build stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BuildingPhase {
    /// No overlay build is in flight and no slot is reserved for one.
    None,
    /// A slot is reserved for this chunk (after a failed `pool.submit`), not yet submitted.
    Reserved(u32),
    /// A `JobKind::Overlay` job is currently in flight in this slot.
    InFlight(u32),
}

/// Where the slot for an overlay submission came from, for rollback on failed `pool.submit`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SlotSource {
    Reserved,
    ReusedCurrent,
    Fresh,
}

/// Per-chunk shown-slot state, allocated from `Tables::shown_states` only while a chunk has
/// writing entries, so `Entry` stays compact and active states are bounded by `MAX_PREDICTED_BUILDS`.
#[derive(Clone, Copy)]
pub(super) struct ShownState {
    /// The `Replica` entry index this state belongs to.
    pub(super) entry: u32,
    /// The ready shown slot currently representing this chunk, if any.
    pub(super) current: Option<u32>,
    /// The slot currently building (or reserved after a failed submit) for this chunk.
    pub(super) building: BuildingPhase,
    /// True when the desired voxels or resident version changed and an overlay rebuild is owed.
    pub(super) dirty: bool,
    /// True once this chunk has drawn a mesh built from a shown slot during this shown-slot lifetime.
    pub(super) drawn: bool,
    /// Monotonic timestamp (`clock::now_ns().max(1)`) when the current wait began, or `0` if not waiting.
    pub(super) wait_started_ns: u64,
    /// The resident version of the latest built/building slot (`building` if `InFlight`, else `current`).
    pub(super) resident_version: u32,
    /// Last `overlay_sync_gen` in which this chunk had writing entries.
    pub(super) sync_gen: u32,
    /// Voxels currently built in `current`, or being built in `building` when `InFlight`.
    pub(super) built_len: u32,
    pub(super) built: [OverlayVoxel; MAX_VOXELS],
    /// Latest desired voxels to build.
    pub(super) desired_len: u32,
    pub(super) desired: [OverlayVoxel; MAX_VOXELS],
}

impl ShownState {
    pub(super) const VACANT: Self = Self {
        entry: NO_ENTRY,
        current: None,
        building: BuildingPhase::None,
        dirty: false,
        drawn: false,
        wait_started_ns: 0,
        resident_version: 0,
        sync_gen: 0,
        built_len: 0,
        built: [NO_VOXEL; MAX_VOXELS],
        desired_len: 0,
        desired: [NO_VOXEL; MAX_VOXELS],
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
    /// slot and state, or when the shown-slot and shown-state pools have room for it.
    pub fn can_show_chunk(&self, pos: ChunkPos) -> bool {
        self.can_show_chunks(&[pos])
    }

    /// Whether a predicted build touching every chunk in `chunks` (up to `MAX_EDIT_CHUNKS`) can be
    /// drawn without overflowing either the shown-slot pool or the `ShownState` pool: counts
    /// distinct chunks in `chunks` that do not already hold a shown slot or `ShownState`.
    pub fn can_show_chunks(&self, chunks: &[ChunkPos]) -> bool {
        if self.ending || self.predicted_slots == 0 {
            return false;
        }
        let mut needed_slots = 0usize;
        let mut needed_states = 0usize;
        for (i, &pos) in chunks.iter().enumerate() {
            if chunks[..i].contains(&pos) {
                continue;
            }
            if let Some(index) = self.entry_of(pos) {
                let entry = &self.tables.entries[index];
                if entry.shown_slots == 0 {
                    needed_slots += 1;
                }
                if entry.shown == NO_SHOWN {
                    needed_states += 1;
                }
            } else {
                needed_slots += 1;
                needed_states += 1;
            }
        }
        needed_slots <= self.tables.free_shown_slots.len() && needed_states <= self.tables.free_shown_states.len()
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

    /// Shown-slot rebuilds that waited because a slot was building, both slots were pinned, or the pool was empty.
    pub fn shown_slot_waits(&self) -> u64 {
        self.shown_slot_waits
    }

    /// Total nanoseconds spent waiting across completed shown-slot waits.
    pub fn shown_slot_wait_ns_total(&self) -> u64 {
        self.shown_slot_wait_ns_total
    }

    /// Longest single shown-slot wait, in nanoseconds.
    pub fn shown_slot_wait_ns_max(&self) -> u64 {
        self.shown_slot_wait_ns_max
    }

    /// Completed `JobKind::Overlay` worker jobs for predicted builds.
    pub fn overlay_jobs(&self) -> u64 {
        self.overlay_jobs
    }

    /// Completed mesh worker jobs that read at least one shown slot (own or neighbour).
    pub fn shown_remeshes(&self) -> u64 {
        self.shown_remeshes
    }

    /// Resets the shown-slot high-water mark to the slots currently in use and zeroes the max wait
    /// duration at the start of a measured or settled window.
    pub fn clear_shown_peaks(&mut self) {
        self.shown_slots_high_water = self.shown_slots_in_use();
        self.shown_slot_wait_ns_max = 0;
    }

    /// Test-only snapshot of the drawn-terrain invariant counters.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn drawn_checks(&self) -> DrawnChecks {
        DrawnChecks {
            shown_slot_waits: self.shown_slot_waits,
            shown_slot_wait_ns_total: self.shown_slot_wait_ns_total,
            shown_slot_wait_ns_max: self.shown_slot_wait_ns_max,
            shown_slots_in_use: self.shown_slots_in_use(),
            shown_slots_high_water: self.shown_slots_high_water,
            ..self.drawn_checks
        }
    }

    fn start_wait(&mut self, state_idx: usize) {
        let shown = &mut self.tables.shown_states[state_idx];
        if shown.wait_started_ns == 0 {
            shown.wait_started_ns = clock::now_ns().max(1);
            self.shown_slot_waits = self.shown_slot_waits.saturating_add(1);
        }
    }

    fn finish_wait(&mut self, state_idx: usize) {
        let started = std::mem::replace(&mut self.tables.shown_states[state_idx].wait_started_ns, 0);
        if started != 0 {
            let elapsed = clock::now_ns().saturating_sub(started);
            self.shown_slot_wait_ns_total = self.shown_slot_wait_ns_total.saturating_add(elapsed);
            self.shown_slot_wait_ns_max = self.shown_slot_wait_ns_max.max(elapsed);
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

    /// The version a resident mesh of `pos` must have before it takes the place of the shown one.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn release_floor(&self, pos: ChunkPos) -> Option<u32> {
        self.entry_of(pos).map(|index| self.tables.entries[index].release_version)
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
            if self.api.chunk_voxel(resident.slot, usize::from(voxel.index)) != Some(voxel.voxel) {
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
        let has_built = shown.current.is_some() || matches!(shown.building, BuildingPhase::InFlight(_));
        let needs_build =
            !has_built || shown.resident_version != resident.state.version || shown.built_slice() != desired_slice;

        shown.desired_len = u32::try_from(filtered_len).expect("overlay len fits u32");
        shown.desired[..filtered_len].copy_from_slice(desired_slice);

        if needs_build {
            let building = matches!(shown.building, BuildingPhase::InFlight(_));
            shown.dirty = true;
            if building {
                self.start_wait(state_idx);
            } else {
                self.try_start_overlay(index);
            }
        } else if shown.dirty {
            let ready = shown.current.is_some() && shown.building == BuildingPhase::None;
            shown.dirty = false;
            self.finish_wait(state_idx);
            if ready {
                self.touch_meshes(index);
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
            self.touch_meshes(index);
        }
    }

    /// Starts (or rebuilds) the chunk's `JobKind::Overlay` job: reuses a reserved or unpinned
    /// current slot in place, otherwise acquires a fresh second slot while meshes pin the old one,
    /// or waits when the chunk already holds two slots or the pool is empty.
    pub(super) fn try_start_overlay(&mut self, index: usize) {
        if self.ending {
            return;
        }
        let state_idx = self.tables.entries[index].shown;
        if state_idx == NO_SHOWN {
            return;
        }
        let state_idx = state_idx as usize;
        let shown = self.tables.shown_states[state_idx];
        if !shown.dirty || matches!(shown.building, BuildingPhase::InFlight(_)) {
            return;
        }
        let Some(resident) = self.tables.entries[index].resident else { return };

        let (slot, source_kind) = match shown.building {
            BuildingPhase::Reserved(reserved) => (reserved, SlotSource::Reserved),
            BuildingPhase::None => {
                if let Some(cur) = shown.current
                    && self.tables.pins[cur as usize] == 0
                {
                    assert!(self.api.release(Task::Chunk(cur)), "a ready shown slot had its completion delivered");
                    (cur, SlotSource::ReusedCurrent)
                } else if self.tables.entries[index].shown_slots < MAX_CHUNK_SHOWN_SLOTS {
                    let Some(fresh) = self.tables.free_shown_slots.pop() else {
                        self.start_wait(state_idx);
                        self.retry_shown(index);
                        return;
                    };
                    self.tables.entries[index].shown_slots += 1;
                    self.tables.owner[fresh as usize] = u32::try_from(index).expect("the held volume is small");
                    let in_use = self.shown_slots_in_use();
                    self.shown_slots_high_water = self.shown_slots_high_water.max(in_use);
                    (fresh, SlotSource::Fresh)
                } else {
                    // Both shown slots for this chunk are already pinned: wait until one is freed.
                    self.start_wait(state_idx);
                    return;
                }
            }
            BuildingPhase::InFlight(_) => unreachable!("checked above"),
        };

        let job = Job {
            kind: JobKind::Overlay,
            pos: self.tables.entries[index].pos,
            seed: 0,
            version: resident.state.version,
            expected_hash: 0,
            source: resident.slot,
            input_len: 0,
            record: 0,
        };
        let desired_len = shown.desired_len as usize;
        let submitted = self.api.request_overlay(slot, &job, &shown.desired[..desired_len], clock::now_ns())
            && self.pool.submit(Task::Chunk(slot));
        if !submitted {
            self.api.unrequest(Task::Chunk(slot));
            match source_kind {
                SlotSource::Fresh => {
                    self.tables.owner[slot as usize] = NO_ENTRY;
                    self.tables.entries[index].shown_slots -= 1;
                    self.tables.free_shown_slots.push(slot);
                }
                SlotSource::ReusedCurrent => {
                    // Keep the chunk's existing slot reserved so no other chunk can steal it
                    // while we wait for room in the worker queue (a chunk already drawing from a
                    // shown slot waits on it rather than falling back to its resident slot).
                    let shown = &mut self.tables.shown_states[state_idx];
                    shown.current = None;
                    shown.building = BuildingPhase::Reserved(slot);
                    shown.built_len = 0;
                }
                SlotSource::Reserved => {}
            }
            self.retry(index);
            return;
        }

        // Pin the resident chunk slot the overlay worker reads from.
        self.tables.pins[resident.slot as usize] += 1;
        self.finish_wait(state_idx);
        let shown = &mut self.tables.shown_states[state_idx];
        if source_kind == SlotSource::ReusedCurrent {
            shown.current = None;
        }
        shown.building = BuildingPhase::InFlight(slot);
        shown.dirty = false;
        shown.resident_version = resident.state.version;
        shown.built_len = shown.desired_len;
        shown.built[..desired_len].copy_from_slice(&shown.desired[..desired_len]);
        self.unsettle();
    }

    /// Handles completion of a `JobKind::Overlay` worker job for `index` in `slot`.
    pub(super) fn complete_overlay(&mut self, index: usize, slot: u32) {
        let ready = self.api.state(Task::Chunk(slot)) == SlotState::Ready;
        if ready {
            self.overlay_jobs = self.overlay_jobs.saturating_add(1);
        }
        let state_idx = self.tables.entries[index].shown;
        if state_idx == NO_SHOWN
            || self.tables.shown_states[state_idx as usize].building != BuildingPhase::InFlight(slot)
        {
            self.give_back(slot);
            return;
        }
        let state_idx = state_idx as usize;
        if ready {
            let dirty = self.tables.shown_states[state_idx].dirty;
            let old_current = self.tables.shown_states[state_idx].current.replace(slot);
            self.tables.shown_states[state_idx].building = BuildingPhase::None;
            if let Some(old) = old_current {
                self.retire(old);
            }
            if dirty {
                if self.tables.shown_states[state_idx].dirty
                    && self.tables.shown_states[state_idx].building == BuildingPhase::None
                {
                    self.try_start_overlay(index);
                }
            } else {
                self.touch_meshes(index);
            }
        } else {
            self.tables.shown_states[state_idx].building = BuildingPhase::None;
            self.tables.shown_states[state_idx].built_len = 0;
            self.give_back(slot);
            if !self.ending && self.tables.shown_states[state_idx].building == BuildingPhase::None {
                self.tables.shown_states[state_idx].dirty = true;
                self.retry(index);
            }
        }
    }

    /// Releases a chunk's shown-slot state and returns its slots (once unpinned) to `free_shown_slots`.
    pub(super) fn release_shown_state(&mut self, state_idx: usize) {
        let index = self.tables.shown_states[state_idx].entry as usize;
        self.tables.entries[index].shown = NO_SHOWN;
        self.free_shown_state(state_idx);
    }

    /// Releases a shown-slot state for a chunk that `unwant` has already vacated (with its shown
    /// slots' `owner` entries already cleared to `NO_ENTRY`).
    pub(super) fn unwant_shown(&mut self, state_idx: usize) {
        self.free_shown_state(state_idx);
    }

    fn give_back_idle_shown(&mut self, slot: u32) {
        let owner = std::mem::replace(&mut self.tables.owner[slot as usize], NO_ENTRY);
        self.tables.free_shown_slots.push(slot);
        if owner != NO_ENTRY && self.tables.places[owner as usize].is_some() {
            let entry = &mut self.tables.entries[owner as usize];
            debug_assert!(entry.shown_slots > 0);
            entry.shown_slots -= 1;
        }
    }

    fn free_shown_state(&mut self, state_idx: usize) {
        self.finish_wait(state_idx);
        let shown = self.tables.shown_states[state_idx];
        if let Some(current) = shown.current {
            self.retire(current);
        }
        match shown.building {
            BuildingPhase::None => {}
            BuildingPhase::Reserved(slot) => self.give_back_idle_shown(slot),
            BuildingPhase::InFlight(slot) => self.api.cancel(Task::Chunk(slot)),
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
    use crate::replica::tests::{SPEC, replica_and_pool};
    use crate::replica::{ChunkState, Resident};
    use crate::session::{MAX_OVERLAY_VOXELS, MorkSessionSpec, OverlayRecord, Task};
    use crate::world::voxel::{PLAYER_WORK, Voxel};

    fn hold_resident(replica: &mut Replica, pos: ChunkPos) {
        replica.want(pos).expect("room");
        let index = replica.entry_of(pos).expect("wanted");
        replica.tables.entries[index].resident = Some(Resident { slot: 0, state: ChunkState { version: 1, hash: 0 } });
        replica.tables.entries[index].drawing.due = false;
    }

    #[test]
    #[should_panic(expected = "DrawnObserver capacity")]
    fn drawn_observer_panics_past_capacity() {
        let mut observer = DrawnObserver::default();
        for i in 0..=MAX_OBSERVED {
            observer.observe_overlay(ChunkPos::new(i32::try_from(i).expect("small"), 0, 0), true, 0, 1);
        }
    }

    /// Guards `c2-review.md` point 3 and `plan-review.md` point 7: `can_show_chunks` counts
    /// distinct chunks together against both `free_shown_slots` and `free_shown_states`, and
    /// `OverlayRecord` holds up to `MAX_OVERLAY_VOXELS` (448) voxels cleanly.
    #[test]
    fn can_show_chunks_counts_slots_and_states_together_and_overlay_record_holds_448_voxels() {
        let spec = MorkSessionSpec { predicted_slots: 3, predicted_builds: 64, ..SPEC };
        let (mut replica, _) = replica_and_pool(&spec);
        let chunks = [ChunkPos::new(0, 0, 0), ChunkPos::new(1, 0, 0), ChunkPos::new(0, 1, 0), ChunkPos::new(0, 0, 1)];
        for pos in chunks {
            hold_resident(&mut replica, pos);
        }
        // Each chunk alone fits, and 3 distinct chunks fit, but all 4 together do not fit 3 slots.
        for pos in chunks {
            assert!(replica.can_show_chunk(pos), "single chunk {pos:?} fits 3 slots");
        }
        assert!(replica.can_show_chunks(&chunks[..3]), "3 distinct chunks fit 3 free slots");
        assert!(replica.can_show_chunks(&[chunks[0], chunks[0], chunks[1], chunks[2]]), "duplicate chunks count once");
        assert!(!replica.can_show_chunks(&chunks), "4 distinct chunks exceed 3 free slots");

        // Once chunks[0] already holds a shown slot + ShownState, 2 slots remain for 2 more chunks,
        // so [c0, c1, c2] still fits (only 2 additional) while [c0, c1, c2, c3] needs 3 > 2.
        let v = OverlayVoxel { index: 5, voxel: Voxel::new(1, PLAYER_WORK).expect("voxel") };
        replica.begin_overlay_sync();
        replica.set_overlay(chunks[0], &[v], 0);
        replica.finish_overlay_sync();
        assert!(replica.can_show_chunks(&chunks[..3]), "existing shown chunk does not double-count");
        assert!(!replica.can_show_chunks(&chunks), "3 new chunks still exceed 2 remaining slots");

        // If `free_shown_states` is exhausted even with free slots left, `can_show_chunks` declines.
        let mut drained = Vec::new();
        while let Some(idx) = replica.tables.free_shown_states.pop() {
            drained.push(idx);
        }
        assert!(replica.can_show_chunks(&[chunks[0]]), "chunk already holding ShownState still allowed");
        assert!(!replica.can_show_chunks(&[chunks[1]]), "no free ShownState declines new chunk");
        assert!(!replica.can_show_chunk(chunks[1]), "can_show_chunk shares ShownState guard");
        for idx in drained {
            replica.tables.free_shown_states.push(idx);
        }

        // `OverlayRecord` fits up to `MAX_OVERLAY_VOXELS` (448) voxels (> 64).
        let slot = replica.tables.free_shown_slots.pop().expect("free shown slot");
        let many: Vec<OverlayVoxel> = (0..MAX_OVERLAY_VOXELS)
            .map(|i| OverlayVoxel {
                index: u16::try_from(i).expect("fits u16"),
                voxel: Voxel::new(1, PLAYER_WORK).expect("voxel"),
            })
            .collect();
        let job = Job {
            kind: JobKind::Overlay,
            pos: chunks[0],
            seed: 0,
            version: 1,
            expected_hash: 0,
            source: 0,
            input_len: 0,
            record: 0,
        };
        assert!(replica.api.request_overlay(slot, &job, &many, 1), "448-voxel overlay fits OverlayRecord");
        // SAFETY: no worker thread runs in this unit test, and `request_overlay` initialized the record.
        #[allow(unsafe_code)]
        let worker = unsafe { replica.api.worker_side(Task::Chunk(slot)) };
        // SAFETY: `request_overlay` just wrote `slot`'s `OverlayRecord` and no worker is active.
        #[allow(unsafe_code)]
        let record: &OverlayRecord = unsafe { worker.overlay_input(slot) };
        assert_eq!(record.len as usize, MAX_OVERLAY_VOXELS);
        assert_eq!(record.voxels[MAX_OVERLAY_VOXELS - 1], many[MAX_OVERLAY_VOXELS - 1]);
    }
}
