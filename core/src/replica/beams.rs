//! The beams (D-ZS43UVPNS5JBWJAV): a light slot whose actor wields a cone light draws it as a
//! beam, from two parts with different lives. Its pose, the eye and the look, is the actor's in the
//! newest frame told, written as the frame is read, with no job: turning in place and moving
//! within a voxel move the beam in that pump. Its opacity box, a bit a voxel around the eye's voxel
//! (`world::cone::OpacityBox`), is built by a cone job when the eye enters another voxel or a chunk
//! or column under the box changes, the job pinning the box's chunk slots and columns as a light
//! job does; `MAX_CONE_JOBS_OUT` are out at once, the client's own beam first,
//! then the beam that has waited longest for its turn.
//!
//! The pose is published only with an eye inside the published box's centre voxel, so the walk
//! never leaves its box: while the eye has left it and the new box is out, the beam keeps the
//! newest look and the last eye that was inside, and the new box and the job's eye are published
//! together. A box whose job was for an actor the slot no longer holds is dropped, as a grid is.

// A box's sides and chunk counts are a few dozen: every cast between them and voxel coordinates
// is exact.
#![allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]

use crate::actors::position::MorkPosition;
use crate::clock;
use crate::session::{BEAM_BUFFERS, ConeJob, LIGHT_SLOTS, MAX_CONE_JOBS_OUT, NO_SLOT, SlotState, Task};
use crate::world::cone::{
    BEAM_BOX_CHUNKS, BEAM_BOX_CHUNKS_A_SIDE, BEAM_BOX_COLUMNS, BEAM_BOX_SIDE, BEAM_BOX_WORDS, Beam, OpacityBox,
    beam_box_chunk_offset, beam_box_origin,
};
use crate::world::{ChunkPos, ColumnPos, VoxelPos};

use super::Replica;

/// How long another player's beam goes without a new box while much ordinary work waits. Each box takes a
/// worker as long as many meshes, and eight players on the move ask for some ninety a second: with all of
/// them asked for at once, new ground was there 1.6 to 1.75 times as late (D-AHGQ7ATNXARUGNTS).
const OTHERS_BOX_EVERY_NS: u64 = 250_000_000;
/// How many ordinary tasks waiting are much work. At about half a millisecond each they keep two workers
/// busy for some 60 ms.
pub(super) const MUCH_WAITS: usize = 256;

/// A cone light an actor wields, posed as the frame told, and its colour, sRGB of full value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeamLight {
    pub beam: Beam,
    pub colour: [u8; 3],
}

/// A beam's box as published.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeamBox {
    /// The beam buffer of the slot that holds it.
    pub buffer: u32,
    /// The voxel it is centred on.
    pub centre: VoxelPos,
}

/// A light slot's beam, as the API thread keeps it.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct BeamSlot {
    /// The box is not what the eye's voxel and the chunks under it are now.
    due: bool,
    pub(super) published: Option<BeamBox>,
    /// The pose drawn with the published box: the newest look, from an eye in its centre voxel.
    pub(super) pose: Option<BeamLight>,
    /// The beam the job under way was asked for, its eye in the job's centre voxel.
    pub(super) asked: Option<BeamLight>,
    /// Since when it waits for its turn (`clock::now_ns`): since its last box was asked for, and before
    /// its first since that fell due, 0 until then.
    waits_from: u64,
    /// Monotonic revision bumped whenever a new box is published for this beam.
    pub(super) box_rev: u64,
    /// Monotonic revision bumped whenever `pose` changes for this beam.
    pub(super) pose_rev: u64,
}

/// A cone job out: the light slot it is for, and the slot's tenancy and beam life then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ConeOut {
    pub(super) light: u8,
    tenancy: u32,
    beam_life: u32,
}

/// A published beam, for the client to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeamView {
    pub slot: u32,
    pub id: u16,
    pub incarnation: u8,
    pub pose: BeamLight,
    pub held: BeamBox,
    /// The box's words, `BEAM_BOX_WORDS` long, valid until the next pump.
    pub words: *const u32,
}

/// The chunks a box centred on `centre` meets, from its first, on each axis.
fn box_chunks(centre: VoxelPos) -> (ChunkPos, ChunkPos) {
    let origin = beam_box_origin(centre);
    let side = BEAM_BOX_SIDE as i32 - 1;
    (origin.chunk(), VoxelPos::new(origin.x + side, origin.y + side, origin.z + side).chunk())
}

impl Replica {
    /// What slot `at`'s actor wields now changes its beam: the pose follows its look, and its eye
    /// while that stays in the published box's centre voxel; a box is due for an eye in another.
    pub(super) fn tell_beam(&mut self, at: usize) {
        let wielded = self.tables.lights[at].actor.and_then(|actor| actor.beam);
        let Some(wielded) = wielded else {
            // Forget even an unpublished request: changes while put away do not mark it due.
            let cone = self.cone_out(at);
            if let Some(cone) = cone {
                self.api.cancel(Task::Cone(cone));
            }
            let light = &mut self.tables.lights[at];
            let had_beam = light.beam.published.is_some();
            let had_any = had_beam
                || light.beam.asked.is_some()
                || light.shade.in_flight.is_some()
                || light.shade.published.is_some()
                || light.shade.due;
            if had_any {
                light.beam_life = light.beam_life.wrapping_add(1);
            }
            light.beam = BeamSlot::default();
            light.shade.due = false;
            light.shade.published = None;
            if light.shade.in_flight.is_some() {
                self.api.cancel(Task::Shade(at as u32));
            }
            if had_beam {
                self.light_changed(at);
            }
            if self.shade.has_poses && !self.has_live_beam() {
                self.shade.snap_dirty = true;
            }
            return;
        };
        let light = &mut self.tables.lights[at];
        let beam = &mut light.beam;
        let (eye, before) = (wielded.beam.eye_voxel(), beam.pose);
        if let Some(held) = beam.published {
            let kept = beam.pose.filter(|_| held.centre != eye).map_or(wielded.beam, |pose| Beam {
                frame: pose.beam.frame,
                eye: pose.beam.eye,
                ..wielded.beam
            });
            beam.pose = Some(BeamLight { beam: kept, ..wielded });
        }
        let building = beam.asked.map(|asked| asked.beam.eye_voxel());
        let due = building.or(beam.published.map(|held| held.centre)) != Some(eye);
        beam.due |= due;
        if beam.pose != before {
            beam.pose_rev += 1;
            light.shade.due = true;
            // What a frame draws moved, though nothing needs mirroring anew.
            self.unsettle();
        }
    }

    /// The cone job out for slot `at`, if one is.
    pub(super) fn cone_out(&self, at: usize) -> Option<u32> {
        let cone = self.lights.cones.iter().position(|out| out.is_some_and(|out| usize::from(out.light) == at))?;
        Some(u32::try_from(cone).expect("cone jobs are few"))
    }

    /// The chunk at `pos` changed, arrived or was let go: the beams whose box meets it are due.
    pub(super) fn beam_chunk_changed(&mut self, pos: ChunkPos) {
        for slot in self.tables.lights.iter_mut() {
            let Some(wielded) = slot.actor.and_then(|actor| actor.beam) else { continue };
            let (first, last) = box_chunks(wielded.beam.eye_voxel());
            let within = |at: i32, low: i32, high: i32| (low..=high).contains(&at);
            if within(pos.x, first.x, last.x) && within(pos.y, first.y, last.y) && within(pos.z, first.z, last.z) {
                slot.beam.due = true;
            }
        }
    }

    /// The tops of the column at `pos` moved between `low` and `high`: the beams whose box they
    /// cross are due.
    pub(super) fn beam_column_changed(&mut self, pos: ColumnPos, low: i32, high: i32) {
        for slot in self.tables.lights.iter_mut() {
            let Some(wielded) = slot.actor.and_then(|actor| actor.beam) else { continue };
            let (first, last) = box_chunks(wielded.beam.eye_voxel());
            let origin = beam_box_origin(wielded.beam.eye_voxel());
            let meets = (first.x..=last.x).contains(&pos.x) && (first.z..=last.z).contains(&pos.z);
            if meets && low < origin.y + BEAM_BOX_SIDE as i32 && high >= origin.y {
                slot.beam.due = true;
            }
        }
    }

    /// Standing plants in `pos` changed: every beam whose cone box crosses `pos` is due.
    pub(super) fn beam_plant_column_changed(&mut self, pos: ColumnPos) {
        for slot in self.tables.lights.iter_mut() {
            let Some(wielded) = slot.actor.and_then(|actor| actor.beam) else { continue };
            let (first, last) = box_chunks(wielded.beam.eye_voxel());
            if (first.x..=last.x).contains(&pos.x) && (first.z..=last.z).contains(&pos.z) {
                slot.beam.due = true;
            }
        }
    }

    /// Asks for the boxes due, as many as cone jobs may be out: the own first, then the one that has waited
    /// longest. A beam just switched on begins to wait then, behind those already due, so that none is
    /// passed over for good. A beam whose box cannot be built yet waits for what it lacks, and keeps its
    /// place. While much ordinary work waits (`MUCH_WAITS`), another player's beam that is drawn already is
    /// asked for only every `OTHERS_BOX_EVERY_NS`: its light trails it by that much, and the ground is not
    /// kept waiting. The own is never held back, nor is a light's first box.
    pub(super) fn beam_due(&mut self, now: u64) {
        if self.ending {
            return;
        }
        let much_waits = self.pool.waiting() >= MUCH_WAITS;
        let mut due = [None; LIGHT_SLOTS as usize];
        for (at, due) in due.iter_mut().enumerate() {
            let slot = &mut self.tables.lights[at];
            let Some(actor) = slot.actor.filter(|actor| slot.beam.due && actor.beam.is_some()) else { continue };
            if slot.beam.waits_from == 0 {
                slot.beam.waits_from = now;
            }
            let (waits_from, others) = (slot.beam.waits_from, u32::from(actor.id) != self.lights.own);
            let drawn = slot.beam.published.is_some();
            let held_back = much_waits && others && drawn && now.saturating_sub(waits_from) < OTHERS_BOX_EVERY_NS;
            if !held_back && self.cone_out(at).is_none() {
                // One passed over in the pump that served another is as old as that one, and goes before it.
                *due = Some((others, waits_from, drawn, at));
            }
        }
        due.sort_unstable();
        for (_, _, _, at) in due.into_iter().flatten() {
            let Some(cone) = (0..MAX_CONE_JOBS_OUT).find(|&cone| {
                self.lights.cones[cone as usize].is_none() && self.api.state(Task::Cone(cone)) == SlotState::Free
            }) else {
                return;
            };
            let slot = self.tables.lights[at];
            let wielded = slot.actor.and_then(|actor| actor.beam).expect("a beam due is wielded");
            let Some(job) = self.cone_job_for(at, wielded.beam.eye_voxel(), slot.beam.published) else { continue };
            if !self.api.request_cone(cone, &job, clock::now_ns()) || !self.pool.submit(Task::Cone(cone)) {
                self.api.unrequest(Task::Cone(cone));
                // The queue has no room: the rest would find none either.
                return;
            }
            for source in job.sources.into_iter().filter(|&source| source != NO_SLOT) {
                self.tables.pins[source as usize] += 1;
            }
            for column in job.columns.into_iter().filter(|&column| column != NO_SLOT) {
                self.tables.columns[column as usize].pins += 1;
            }
            self.lights.cones[cone as usize] =
                Some(ConeOut { light: at as u8, tenancy: slot.tenancy, beam_life: slot.beam_life });
            let beam = &mut self.tables.lights[at].beam;
            (beam.due, beam.asked, beam.waits_from) = (false, Some(wielded), now);
        }
    }

    /// The held chunk slots and column records for a beam box centred on `centre`; `None` while a
    /// wanted chunk is yet to arrive or a followed column's tops are being found.
    pub(super) fn cone_sources_for(
        &self,
        centre: VoxelPos,
    ) -> Option<([u32; BEAM_BOX_CHUNKS], [u32; BEAM_BOX_COLUMNS])> {
        let (first, _) = box_chunks(centre);
        let mut sources = [NO_SLOT; BEAM_BOX_CHUNKS];
        for (n, source) in sources.iter_mut().enumerate() {
            let [dx, dy, dz] = beam_box_chunk_offset(n).map(|d| d as i32);
            let Some(index) = self.entry_of(ChunkPos::new(first.x + dx, first.y + dy, first.z + dz)) else { continue };
            let entry = &self.tables.entries[index];
            match entry.resident {
                Some(held) => *source = held.slot,
                None if entry.refused.is_some() => {}
                None => return None,
            }
        }
        let mut columns = [NO_SLOT; BEAM_BOX_COLUMNS];
        for (c, column) in columns.iter_mut().enumerate() {
            let (dx, dz) = (c % BEAM_BOX_CHUNKS_A_SIDE, c / BEAM_BOX_CHUNKS_A_SIDE);
            let pos = ColumnPos::new(first.x + dx as i32, first.z + dz as i32);
            let Some(record) = self.tables.column_of.get(pos.key()) else { continue };
            if !self.tables.columns[record as usize].is_lit() {
                return None;
            }
            *column = record;
        }
        Some((sources, columns))
    }

    /// The job that builds the box of slot `at`'s beam around `centre` as held, into a buffer that
    /// is neither published nor pinned by an in-flight shade job; `None` while no buffer is free, a
    /// chunk of the box the client wants is yet to arrive, or the tops of a column it follows are
    /// being found.
    pub(super) fn cone_job_for(&self, at: usize, centre: VoxelPos, published: Option<BeamBox>) -> Option<ConeJob> {
        let pins = self.tables.lights[at].beam_pins;
        let buffer = (0..BEAM_BUFFERS)
            .find(|&buf| published.is_none_or(|held| held.buffer != buf) && pins[buf as usize] == 0)?;
        let (sources, columns) = self.cone_sources_for(centre)?;
        Some(ConeJob { centre, light: at as u32, buffer, sources, columns })
    }

    /// A cone job is done: what it pinned is given back, and its box published with the eye it was
    /// asked for, unless the slot's actor left or put the beam away meanwhile, or its eye came back
    /// into the published box's voxel.
    pub(super) fn complete_cone(&mut self, cone: u32) {
        let task = Task::Cone(cone);
        self.api.delivered(task);
        let job = self.api.cone_job(cone);
        let ready = self.api.state(task) == SlotState::Ready;
        assert!(self.api.release(task), "a cone job given back had its completion delivered");
        for source in job.sources.into_iter().filter(|&source| source != NO_SLOT) {
            self.unpin(source);
        }
        for column in job.columns.into_iter().filter(|&column| column != NO_SLOT) {
            self.tables.columns[column as usize].pins -= 1;
            self.retop(column as usize);
            self.bury_column(column);
        }
        let out = self.lights.cones[cone as usize].take().expect("a cone job delivered was out");
        let at = usize::from(out.light);
        let slot = &mut self.tables.lights[at];
        let current = slot
            .actor
            .and_then(|actor| actor.beam)
            .filter(|_| slot.tenancy == out.tenancy && slot.beam_life == out.beam_life);
        let Some((wielded, asked)) = current.zip(slot.beam.asked.take()) else {
            self.stats.jobs_orphaned += 1;
            return;
        };
        if !ready {
            // Cancelled with the session.
            return;
        }
        let now = wielded.beam.eye_voxel();
        if now != job.centre && slot.beam.published.is_some_and(|held| held.centre == now) {
            // The eye came back into the published box's voxel while this one was built: the beam
            // keeps the box it is in rather than step back to an eye it has left.
            return;
        }
        let held = BeamBox { buffer: job.buffer, centre: job.centre };
        let eye = if now == job.centre { wielded.beam } else { asked.beam };
        let slot = &mut self.tables.lights[at];
        slot.beam.published = Some(held);
        slot.beam.pose = Some(BeamLight { beam: Beam { frame: eye.frame, eye: eye.eye, ..wielded.beam }, ..wielded });
        slot.beam.box_rev += 1;
        slot.beam.pose_rev += 1;
        slot.shade.due = true;
        self.light_changed(at);
    }

    /// The beams published, slot by slot, each with its pose and box.
    pub fn beams(&self) -> impl Iterator<Item = BeamView> + '_ {
        self.tables.lights.iter().enumerate().filter_map(|(at, slot)| {
            let (actor, pose, held) = (slot.actor?, slot.beam.pose?, slot.beam.published?);
            let light = u32::try_from(at).expect("light slots are few");
            Some(BeamView {
                slot: light,
                id: actor.id,
                incarnation: actor.incarnation,
                pose,
                held,
                words: self.api.beam_buffer(light, held.buffer),
            })
        })
    }

    /// Whether a published beam lights `at`, walked through the box it is drawn with.
    pub fn beam_lit(&self, at: &MorkPosition) -> bool {
        self.beams().any(|view| {
            let beam = view.pose.beam;
            self.drawn_box(&view).light_at(&beam, beam.point(at)) > 0
        })
    }

    /// The box `view`'s beam is drawn with.
    #[allow(unsafe_code)] // the published boxes, read as the client reads them
    #[allow(clippy::unused_self)] // the borrow is what keeps the box from being written again
    fn drawn_box(&self, view: &BeamView) -> OpacityBox<'_> {
        // SAFETY: a published box's buffer is written again only by a job asked for after another was
        // published in a pump, and `self` is borrowed for as long as the box is.
        let words = unsafe { std::slice::from_raw_parts(view.words, BEAM_BOX_WORDS) };
        OpacityBox { words, centre: view.held.centre }
    }

    /// No beam is due a box or having one built.
    pub(super) fn beams_settled(&self) -> bool {
        self.lights.cones.iter().all(Option::is_none)
            && self.tables.lights.iter().all(|slot| !(slot.beam.due && slot.actor.is_some_and(|a| a.beam.is_some())))
    }
}

const _: () = assert!(LIGHT_SLOTS <= u8::MAX as u32, "a light slot's number is a byte");
const _: () = assert!(LIGHT_SLOTS <= u32::BITS, "a light slot has a bit of a mask");
