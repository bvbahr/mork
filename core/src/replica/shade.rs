//! Limb-by-limb flashlight shading on actors, driven from the replica on the API thread.
//!
//! Each live beam slot has at most one `Task::Shade` job in flight at a time, reading a pinned
//! beam opacity box buffer (`beam_pins`) and a pinned pose snapshot (`snap_pins`) and writing to
//! the slot's non-published shade output buffer. Published records are valid while their inputs
//! match, or for at most `MAX_SHADE_AGE_PUMPS` actor pumps after an input changes; past that age
//! (or when a beam has no record for an actor yet, or an actor's slot changed generation) the
//! fragment shader falls back to its exact voxel walk.
//!
//! When `shade.mode` is `ShadeMode::InStep` (fixed at `Replica::new` for picture and light-check
//! runs), the main thread shades synchronously through the same `shade_beam_snapshot` function and
//! submits no shade jobs.

use crate::actors::position::MorkPosition;
use crate::actors::rigs::Rigs;
use crate::actors::table::{MorkActorHandle, MorkPlacement, Table};
use crate::clock;
use crate::session::{LIGHT_SLOTS, SHADE_SNAPSHOTS, ShadeJob, SlotState, Task};
use crate::world::cone::{
    BEAM_BOX_WORDS, Beam, MorkBounds, OpacityBox, ShadeActorPose, proof_from, shade_beam_snapshot,
    shade_snapshots_match,
};
use crate::world::coords::VOXELS_PER_METRE;

use super::Replica;
use super::check::MorkLightCheck;

/// How many actor pumps behind a changed pose or beam a published shade record may lag before
/// fragments fall back to exact voxel walks.
pub const MAX_SHADE_AGE_PUMPS: u64 = 2;

/// Output slice handed to `Replica::pack_shades` did not have room for the packed headers and
/// records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShadeBufferTooSmall;

/// How a session runs flashlight limb shading: fixed when `Replica` is constructed so a caller can
/// never switch modes while a worker owns a shade output.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShadeMode {
    /// Shade jobs run asynchronously on the worker pool.
    #[default]
    Workers,
    /// Picture and light-check runs shade synchronously on the main thread and submit no shade jobs.
    InStep,
}

/// One live published beam's inputs while packing shade records for a frame.
#[derive(Clone, Copy)]
struct LiveBeam<'a> {
    slot: u32,
    beam: Beam,
    from: Option<[f32; 3]>,
    data: Option<(&'a [u32], &'a [u32])>,
}

impl<'a> LiveBeam<'a> {
    /// The published bone bit-record for `handle`, if this beam holds an age-valid one for it.
    fn record_for(&self, handle: MorkActorHandle, max_actors: usize, wpr: usize) -> Option<&'a [u32]> {
        let (gens, rec_words) = self.data?;
        let actor_slot = handle.slot as usize;
        (handle.generation != 0 && actor_slot < max_actors && gens[actor_slot] == handle.generation)
            .then(|| &rec_words[actor_slot * wpr..(actor_slot + 1) * wpr])
    }
}

/// Inputs to `Replica::pack_shades`: the drawn rows of the frame being uploaded.
pub struct ShadePackInput<'a> {
    pub camera: &'a MorkPosition,
    pub handles: &'a [MorkActorHandle],
    pub bounds: &'a [MorkBounds],
    pub placements: Option<&'a [MorkPlacement]>,
    pub submitted: &'a [u32],
    pub drawn_pump: u64,
}

/// A published shade output for one light slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PublishedShade {
    pub(super) output: u32,
    pub(super) beam_life: u32,
    pub(super) pose_rev: u64,
    pub(super) box_rev: u64,
    pub(super) beam_pose_rev: u64,
    /// The newest actor pump at which every input (`pose_rev`, `box_rev`, `beam_pose_rev`) still
    /// matched this record. Advances while inputs stay unchanged and freezes as soon as any input
    /// changes, so `drawn_pump - valid_pump <= MAX_SHADE_AGE_PUMPS` bounds motion lag without
    /// expiring a record that stood still.
    pub(super) valid_pump: u64,
}

/// A shade job currently out with the workers for one light slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ShadeOut {
    pub(super) output: u32,
    pub(super) box_buffer: u32,
    pub(super) snapshot: u32,
    pub(super) beam_life: u32,
    pub(super) pose_rev: u64,
    pub(super) box_rev: u64,
    pub(super) beam_pose_rev: u64,
    pub(super) pose_pump: u64,
}

/// Per-light-slot flashlight shading state.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ShadeSlot {
    pub(super) due: bool,
    pub(super) published: Option<PublishedShade>,
    pub(super) in_flight: Option<ShadeOut>,
}

/// Session-wide flashlight shading state on `Replica`.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ShadeState {
    /// Fixed at `Replica::new`: whether limb shading runs on workers or synchronously in step.
    mode: ShadeMode,
    /// Snapshot (`0..SHADE_SNAPSHOTS`) holding the latest written actor poses.
    pub(super) active_snap: u32,
    /// Whether `active_snap` has been written at least once.
    pub(super) has_poses: bool,
    /// Monotonic revision bumped whenever poses (origin, actors, bounds, or bone middles) change.
    pub(super) pose_rev: u64,
    /// The newest `Table::pumps()` observed by `update_shade_poses`.
    pub(super) latest_pump: u64,
    /// In-flight shade jobs reading each pose snapshot.
    pub(super) snap_pins: [u16; SHADE_SNAPSHOTS as usize],
    /// Set when poses changed while both snapshots were pinned; blocks new shade submissions until
    /// a snapshot unpins and receives the newest poses.
    pub(super) snap_dirty: bool,
}

impl ShadeState {
    pub(super) fn new(mode: ShadeMode) -> Self {
        Self { mode, ..Self::default() }
    }

    pub(super) fn mode(self) -> ShadeMode {
        self.mode
    }
}

impl Replica {
    /// Whether any light slot currently holds an actor wielding a beam.
    pub fn has_live_beam(&self) -> bool {
        self.tables.lights.iter().any(|slot| slot.actor.is_some_and(|actor| actor.beam.is_some()))
    }

    /// Whether poses changed while both snapshots were pinned (or while no beam was live) and a
    /// snapshot is now free to take the newest poses before any light asks again.
    pub fn needs_pose_snapshot(&self) -> bool {
        self.api.has_shade()
            && self.shade.mode() == ShadeMode::Workers
            && self.has_live_beam()
            && self.shade.snap_dirty
            && self.free_shade_snapshot().is_some()
    }

    fn free_shade_snapshot(&self) -> Option<u32> {
        let other = 1 - self.shade.active_snap;
        if self.shade.snap_pins[other as usize] == 0 {
            Some(other)
        } else if self.shade.snap_pins[self.shade.active_snap as usize] == 0 {
            Some(self.shade.active_snap)
        } else {
            None
        }
    }

    /// Writes drawn poses into unpinned `snapshot` via `write`.
    #[allow(unsafe_code, clippy::cast_possible_truncation)] // caller guarantees pin count is 0; row count fits u32
    fn write_pose_snapshot_with(
        &mut self,
        snapshot: u32,
        camera: MorkPosition,
        write: impl FnOnce(&mut [ShadeActorPose], &mut [[f32; 3]]) -> usize,
    ) {
        assert_eq!(self.shade.snap_pins[snapshot as usize], 0, "pose snapshot {snapshot} is pinned");
        // SAFETY: pin count is 0, so no worker reads `snapshot`.
        let (header, actors, middles) = unsafe { self.api.shade_pose_snapshot_mut(snapshot) };
        let count = write(actors, middles);
        header.origin = camera;
        header.count = count as u32;
    }

    fn mark_live_beams_shade_due(&mut self) {
        for slot in self.tables.lights.iter_mut() {
            if slot.actor.is_some_and(|a| a.beam.is_some()) && slot.beam.published.is_some() {
                slot.shade.due = true;
            }
        }
    }

    /// Advances `valid_pump` on every published shade record whose inputs still match the current
    /// revisions, so still scenes never age out while motion freezes `valid_pump` at the last match.
    fn refresh_valid_pumps(&mut self, pump: u64) {
        let pose_rev = self.shade.pose_rev;
        for slot in self.tables.lights.iter_mut() {
            if let Some(published) = slot.shade.published.as_mut()
                && published.beam_life == slot.beam_life
                && published.pose_rev == pose_rev
                && published.box_rev == slot.beam.box_rev
                && published.beam_pose_rev == slot.beam.pose_rev
            {
                published.valid_pump = pump;
            }
        }
    }

    /// Captures `table`'s drawn poses (relative to `camera`) for flashlight shading. In `in_step`
    /// mode shades every due published beam synchronously on this thread; otherwise diffs with no
    /// threshold (vertexless NaNs comparing unchanged) and submits shade jobs for due beams.
    pub fn update_shade_poses(&mut self, table: &Table<'_>, rigs: &Rigs<'_>, camera: MorkPosition) {
        self.update_shade_poses_with(
            table.pumps(),
            camera,
            |actors, middles| table.write_shade_poses(rigs, actors, middles),
            |actors, middles| table.shade_poses_match(rigs, actors, middles),
        );
    }

    fn update_shade_poses_with(
        &mut self,
        pump: u64,
        camera: MorkPosition,
        write: impl FnOnce(&mut [ShadeActorPose], &mut [[f32; 3]]) -> usize,
        matches: impl FnOnce(&[ShadeActorPose], &[[f32; 3]]) -> bool,
    ) {
        if !self.api.has_shade() || self.ending {
            return;
        }
        self.shade.latest_pump = pump;
        if self.shade.mode() == ShadeMode::InStep {
            self.write_pose_snapshot_with(0, camera, write);
            self.shade.active_snap = 0;
            self.shade.has_poses = true;
            self.shade.snap_dirty = false;
            self.shade.pose_rev += 1;
            self.mark_live_beams_shade_due();
            self.shade_in_step_due();
            return;
        }
        if !self.shade.has_poses {
            self.write_pose_snapshot_with(0, camera, write);
            self.shade.active_snap = 0;
            self.shade.has_poses = true;
            self.shade.snap_dirty = false;
            self.shade.pose_rev += 1;
            self.mark_live_beams_shade_due();
            self.shade_due();
            return;
        }
        let active = self.shade.active_snap;
        let other = 1 - active;
        if self.shade.snap_pins[other as usize] == 0 {
            self.write_pose_snapshot_with(other, camera, write);
            let same = !self.shade.snap_dirty
                && shade_snapshots_match(&self.api.shade_pose_snapshot(other), &self.api.shade_pose_snapshot(active));
            if same {
                self.refresh_valid_pumps(pump);
            } else {
                self.shade.active_snap = other;
                self.shade.snap_dirty = false;
                self.shade.pose_rev += 1;
                self.mark_live_beams_shade_due();
            }
        } else if self.shade.snap_pins[active as usize] == 0 {
            let same = !self.shade.snap_dirty && {
                let held = self.api.shade_pose_snapshot(active);
                held.origin == camera && matches(held.actors, held.middles)
            };
            if same {
                self.refresh_valid_pumps(pump);
            } else {
                self.write_pose_snapshot_with(active, camera, write);
                self.shade.snap_dirty = false;
                self.shade.pose_rev += 1;
                self.mark_live_beams_shade_due();
            }
        } else {
            let same = !self.shade.snap_dirty && {
                let held = self.api.shade_pose_snapshot(active);
                held.origin == camera && matches(held.actors, held.middles)
            };
            if same {
                self.refresh_valid_pumps(pump);
            } else {
                self.shade.snap_dirty = true;
                self.shade.pose_rev += 1;
                self.mark_live_beams_shade_due();
            }
        }
        if !self.shade.snap_dirty {
            self.shade_due();
        }
    }

    /// Writes `table`'s newest poses into a newly unpinned snapshot after `snap_dirty` was set,
    /// then submits shade jobs for due beams.
    pub fn refresh_dirty_shade_poses(&mut self, table: &Table<'_>, rigs: &Rigs<'_>, camera: MorkPosition) {
        self.refresh_dirty_shade_poses_with(table.pumps(), camera, |actors, middles| {
            table.write_shade_poses(rigs, actors, middles)
        });
    }

    fn refresh_dirty_shade_poses_with(
        &mut self,
        pump: u64,
        camera: MorkPosition,
        write: impl FnOnce(&mut [ShadeActorPose], &mut [[f32; 3]]) -> usize,
    ) {
        if !self.needs_pose_snapshot() || self.ending {
            return;
        }
        let Some(target) = self.free_shade_snapshot() else { return };
        self.shade.latest_pump = pump;
        self.write_pose_snapshot_with(target, camera, write);
        self.shade.active_snap = target;
        self.shade.has_poses = true;
        self.shade.snap_dirty = false;
        self.shade_due();
    }

    #[cfg(test)]
    pub(super) fn update_shade_poses_test(
        &mut self,
        pump: u64,
        camera: MorkPosition,
        actors: &[ShadeActorPose],
        middles: &[[f32; 3]],
    ) {
        let max_bones = self.api.shade_max_bones() as usize;
        self.update_shade_poses_with(
            pump,
            camera,
            |out_actors, out_middles| {
                out_actors[..actors.len()].copy_from_slice(actors);
                out_middles[..middles.len()].copy_from_slice(middles);
                actors.len()
            },
            |held_actors, held_middles| {
                let a = crate::world::cone::ShadeSnapshot { origin: camera, actors, middles, max_bones };
                let b = crate::world::cone::ShadeSnapshot {
                    origin: camera,
                    actors: held_actors,
                    middles: held_middles,
                    max_bones,
                };
                shade_snapshots_match(&a, &b)
            },
        );
    }

    #[cfg(test)]
    pub(super) fn refresh_dirty_shade_poses_test(
        &mut self,
        pump: u64,
        camera: MorkPosition,
        actors: &[ShadeActorPose],
        middles: &[[f32; 3]],
    ) {
        self.refresh_dirty_shade_poses_with(pump, camera, |out_actors, out_middles| {
            out_actors[..actors.len()].copy_from_slice(actors);
            out_middles[..middles.len()].copy_from_slice(middles);
            actors.len()
        });
    }

    /// Shades every due published beam synchronously on the main thread (`ShadeMode::InStep` runs),
    /// using the same `shade_beam_snapshot` function the worker calls and submitting no jobs.
    #[allow(unsafe_code, clippy::cast_possible_truncation)] // API-thread buffers in in-step mode (zero shade jobs out)
    pub(super) fn shade_in_step_due(&mut self) {
        if !self.api.has_shade()
            || self.shade.mode() != ShadeMode::InStep
            || !self.shade.has_poses
            || self.shade.snap_dirty
            || self.ending
        {
            return;
        }
        let active = self.shade.active_snap;
        let pose_rev = self.shade.pose_rev;
        let pump = self.shade.latest_pump;
        for at in 0..self.tables.lights.len() {
            let slot = self.tables.lights[at];
            if !slot.shade.due || slot.actor.is_none_or(|a| a.beam.is_none()) {
                continue;
            }
            let (Some(held), Some(pose)) = (slot.beam.published, slot.beam.pose) else { continue };
            let light = at as u32;
            let output = slot.shade.published.map_or(0, |p| 1 - p.output);
            let words_ptr = self.api.beam_buffer(light, held.buffer);
            // SAFETY: published beam buffer is untouched while published; in-step mode has no shade
            // worker jobs out, so reading `active` and writing `(light, output)` are disjoint and
            // exclusive to the API thread.
            unsafe {
                let box_words = std::slice::from_raw_parts(words_ptr, BEAM_BOX_WORDS);
                let box_ = OpacityBox { words: box_words, centre: held.centre };
                let snapshot = self.api.shade_pose_snapshot(active);
                let actors_ptr = snapshot.actors.as_ptr();
                let actors_len = snapshot.actors.len();
                let middles_ptr = snapshot.middles.as_ptr();
                let middles_len = snapshot.middles.len();
                let origin = snapshot.origin;
                let max_bones = snapshot.max_bones;
                let (gens_out, words_out) = self.api.shade_output_mut(light, output);
                let snap = crate::world::cone::ShadeSnapshot {
                    origin,
                    actors: std::slice::from_raw_parts(actors_ptr, actors_len),
                    middles: std::slice::from_raw_parts(middles_ptr, middles_len),
                    max_bones,
                };
                shade_beam_snapshot(&box_, &pose.beam, &snap, gens_out, words_out);
            }
            let slot = &mut self.tables.lights[at];
            slot.shade.due = false;
            slot.shade.published = Some(PublishedShade {
                output,
                beam_life: slot.beam_life,
                pose_rev,
                box_rev: slot.beam.box_rev,
                beam_pose_rev: slot.beam.pose_rev,
                valid_pump: pump,
            });
        }
    }

    /// Submits `Task::Shade` jobs for due published beams when poses are available and not dirty.
    #[allow(clippy::cast_possible_truncation)] // light slot index fits u32
    pub(super) fn shade_due(&mut self) {
        if !self.api.has_shade()
            || self.shade.mode() != ShadeMode::Workers
            || !self.shade.has_poses
            || self.shade.snap_dirty
            || self.ending
        {
            return;
        }
        let snapshot = self.shade.active_snap;
        let pose_rev = self.shade.pose_rev;
        let pose_pump = self.shade.latest_pump;
        for at in 0..self.tables.lights.len() {
            let slot = self.tables.lights[at];
            if !slot.shade.due || slot.shade.in_flight.is_some() || slot.actor.is_none_or(|a| a.beam.is_none()) {
                continue;
            }
            let (Some(held), Some(pose)) = (slot.beam.published, slot.beam.pose) else { continue };
            let light = at as u32;
            if self.api.state(Task::Shade(light)) != SlotState::Free {
                continue;
            }
            let output = slot.shade.published.map_or(0, |p| 1 - p.output);
            let job = ShadeJob { beam: pose.beam, centre: held.centre, box_buffer: held.buffer, snapshot, output };
            if !self.api.request_shade(light, &job, clock::now_ns()) || !self.pool.submit_shade(light) {
                self.api.unrequest(Task::Shade(light));
                break;
            }
            let slot = &mut self.tables.lights[at];
            slot.beam_pins[held.buffer as usize] += 1;
            self.shade.snap_pins[snapshot as usize] += 1;
            slot.shade.due = false;
            slot.shade.in_flight = Some(ShadeOut {
                output,
                box_buffer: held.buffer,
                snapshot,
                beam_life: slot.beam_life,
                pose_rev,
                box_rev: slot.beam.box_rev,
                beam_pose_rev: slot.beam.pose_rev,
                pose_pump,
            });
        }
    }

    /// Retires one finished `Task::Shade(light)` completion: marks its ticket delivered and
    /// released, clears `in_flight`, and drops its beam-box and pose-snapshot pins, without
    /// publishing its output or requesting new work. Shared by `complete_shade` and session
    /// shutdown so every submitted shade job retires its resources exactly once.
    pub(super) fn retire_shade(&mut self, light: u32) -> (bool, ShadeOut) {
        let task = Task::Shade(light);
        self.api.delivered(task);
        let ready = self.api.state(task) == SlotState::Ready;
        assert!(self.api.release(task), "a shade job given back had its completion delivered");
        let at = light as usize;
        let out = self.tables.lights[at].shade.in_flight.take().expect("a shade job delivered was out");
        self.tables.lights[at].beam_pins[out.box_buffer as usize] -= 1;
        self.shade.snap_pins[out.snapshot as usize] -= 1;
        (ready, out)
    }

    /// Delivers one finished `Task::Shade(light)` completion: always releases pins regardless of
    /// what became of the beam, and publishes the output only if `beam_life` still matches.
    pub(super) fn complete_shade(&mut self, light: u32) {
        let (ready, out) = self.retire_shade(light);
        let at = light as usize;
        let slot = &mut self.tables.lights[at];
        let alive = ready
            && slot.beam_life == out.beam_life
            && slot.actor.is_some_and(|a| a.beam.is_some())
            && slot.beam.published.is_some();
        if !alive {
            if ready {
                self.stats.jobs_orphaned += 1;
            }
            return;
        }
        let current_inputs = out.pose_rev == self.shade.pose_rev
            && out.box_rev == slot.beam.box_rev
            && out.beam_pose_rev == slot.beam.pose_rev;
        let valid_pump = if current_inputs { self.shade.latest_pump } else { out.pose_pump };
        slot.shade.published = Some(PublishedShade {
            output: out.output,
            beam_life: out.beam_life,
            pose_rev: out.pose_rev,
            box_rev: out.box_rev,
            beam_pose_rev: out.beam_pose_rev,
            valid_pump,
        });
        if !current_inputs {
            slot.shade.due = true;
        }
    }

    /// Packs the published, age-valid shade records for the frame's drawn actors into `words`:
    /// `2 * rows` header words (`[shaded_mask, first_word | (words_per_record << 24)]` per row)
    /// followed by compacted per-beam bone bit-records for submitted rows only. Returns
    /// `(words_used, actors_walked)` where `actors_walked` counts submitted actors inside at least
    /// one live beam that lacked a valid record for it and will walk on the GPU.
    #[allow(unsafe_code, clippy::cast_possible_truncation, clippy::cast_precision_loss)] // API thread reads published outputs not written by any in-flight job; counts fit u32
    pub fn pack_shades(
        &self,
        input: &ShadePackInput<'_>,
        words: &mut [u32],
    ) -> Result<(u32, u32), ShadeBufferTooSmall> {
        let rows = input.handles.len();
        if rows == 0 {
            return Ok((0, 0));
        }
        let header_words = rows.checked_mul(2).ok_or(ShadeBufferTooSmall)?;
        if words.len() < header_words {
            return Err(ShadeBufferTooSmall);
        }
        let wpr = self.api.shade_words_per_record() as usize;
        if wpr >= 256 {
            return Err(ShadeBufferTooSmall);
        }
        let max_actors = self.api.shade_actors() as usize;
        let pose_rev = self.shade.pose_rev;
        let mut live: [Option<LiveBeam<'_>>; LIGHT_SLOTS as usize] = [None; LIGHT_SLOTS as usize];
        let mut live_count = 0usize;
        for (at, slot) in self.tables.lights.iter().enumerate() {
            if slot.actor.is_none_or(|a| a.beam.is_none()) {
                continue;
            }
            let (Some(pose), Some(_held)) = (slot.beam.pose, slot.beam.published) else {
                continue;
            };
            let from = proof_from(pose.beam.frame, input.camera);
            let output = slot.shade.published.filter(|pub_shade| {
                self.api.has_shade()
                    && pub_shade.beam_life == slot.beam_life
                    && ((pub_shade.pose_rev == pose_rev
                        && pub_shade.box_rev == slot.beam.box_rev
                        && pub_shade.beam_pose_rev == slot.beam.pose_rev)
                        || input.drawn_pump.saturating_sub(pub_shade.valid_pump) <= MAX_SHADE_AGE_PUMPS)
            });
            let data = output.map(|pub_shade| {
                // SAFETY: `pub_shade.output` is published; any in-flight shade job writes `1 - output`.
                unsafe { self.api.shade_output(at as u32, pub_shade.output) }
            });
            live[live_count] = Some(LiveBeam { slot: at as u32, beam: pose.beam, from, data });
            live_count += 1;
        }
        if live_count == 0 {
            return Ok((0, 0));
        }

        // Size and bound the whole output before writing any word so a refusal leaves `words`
        // untouched; both passes share `LiveBeam::record_for` so their counts cannot drift.
        let mut needed = header_words;
        for (row, &handle) in input.handles.iter().enumerate() {
            if input.submitted[row] == 0 {
                continue;
            }
            if needed >= (1 << 24) {
                return Err(ShadeBufferTooSmall);
            }
            for entry in live[..live_count].iter().flatten() {
                if entry.record_for(handle, max_actors, wpr).is_some() {
                    needed = needed.checked_add(wpr).ok_or(ShadeBufferTooSmall)?;
                }
            }
        }
        let needed_u32 = u32::try_from(needed).map_err(|_| ShadeBufferTooSmall)?;
        if needed > words.len() {
            return Err(ShadeBufferTooSmall);
        }

        let voxels = VOXELS_PER_METRE as f32;
        let mut cursor = header_words;
        let mut walked = 0_u32;
        for (row, &handle) in input.handles.iter().enumerate() {
            if input.submitted[row] == 0 {
                words[2 * row] = 0;
                words[2 * row + 1] = 0;
                continue;
            }
            let bounds = &input.bounds[row];
            let first_word = cursor;
            let mut shaded_mask = 0_u32;
            let mut missing_in_beam = false;
            for entry in live[..live_count].iter().flatten() {
                if let Some(record) = entry.record_for(handle, max_actors, wpr) {
                    let end = cursor + wpr;
                    words[cursor..end].copy_from_slice(record);
                    cursor = end;
                    shaded_mask |= 1 << entry.slot;
                } else if !missing_in_beam && let Some(from) = entry.from {
                    let low_y = input.placements.map_or(bounds.low[1], |p| p[row].offset[1]);
                    let low =
                        [from[0] + bounds.low[0] * voxels, from[1] + low_y * voxels, from[2] + bounds.low[2] * voxels];
                    let high: [f32; 3] = std::array::from_fn(|axis| from[axis] + bounds.high[axis] * voxels);
                    if (0..3).all(|axis| low[axis] <= high[axis]) && entry.beam.looks_into_widened(low, high) {
                        missing_in_beam = true;
                    }
                }
            }
            words[2 * row] = shaded_mask;
            words[2 * row + 1] = (first_word as u32) | ((wpr as u32) << 24);
            if missing_in_beam {
                walked += 1;
            }
        }
        debug_assert_eq!(cursor, needed);
        Ok((needed_u32, walked))
    }

    /// Holds published shade records for light slot `at` against a fresh walk through `held` (built
    /// from the chunks currently held in `check_light`): any vertex-bearing bone whose record bit is
    /// 0 where the straight walk from the lamp to the bone's middle is clear is counted in
    /// `out.bad_records`, apart from pixel counts, whatever the cone, range or brightness say at
    /// that middle.
    #[allow(unsafe_code, clippy::cast_possible_truncation, clippy::cast_precision_loss)] // API thread reads published output not written by any in-flight job
    pub(super) fn check_shade_records_for_beam(
        &self,
        at: usize,
        beam: &Beam,
        held: &OpacityBox<'_>,
        out: &mut MorkLightCheck,
    ) {
        if !self.api.has_shade() || !self.shade.has_poses {
            return;
        }
        let slot = &self.tables.lights[at];
        let Some(pub_shade) = slot.shade.published.filter(|p| p.beam_life == slot.beam_life) else {
            return;
        };
        let snapshot = self.api.shade_pose_snapshot(self.shade.active_snap);
        let Some(from) = proof_from(beam.frame, &snapshot.origin) else { return };
        // SAFETY: `pub_shade.output` is published; any in-flight shade job writes `1 - output`.
        let (gens, rec_words) = unsafe { self.api.shade_output(at as u32, pub_shade.output) };
        let wpr = self.api.shade_words_per_record() as usize;
        let voxels = VOXELS_PER_METRE as f32;
        for (index, actor) in snapshot.actors.iter().enumerate() {
            let actor_slot = actor.handle.slot as usize;
            if actor.handle.generation == 0 || actor_slot >= gens.len() || gens[actor_slot] != actor.handle.generation {
                continue;
            }
            let record = &rec_words[actor_slot * wpr..(actor_slot + 1) * wpr];
            let middles =
                &snapshot.middles[index * snapshot.max_bones..index * snapshot.max_bones + actor.bones as usize];
            for (bone, &middle) in middles.iter().enumerate() {
                if !middle[1].is_finite() {
                    continue;
                }
                if (record[bone / 32] >> (bone % 32)) & 1 != 0 {
                    continue;
                }
                let point: [f32; 3] = std::array::from_fn(|axis| from[axis] + middle[axis] * voxels);
                if held.sees(beam, point) {
                    out.bad_records += 1;
                }
            }
        }
    }
}
