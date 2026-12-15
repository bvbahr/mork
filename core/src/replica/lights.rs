//! The light slots (D-KVS3DS6QHWFJRKUP): one for each actor the server's last frame told
//! of, which holds the light its body stands in and, while it wields an item that gives light, the
//! grid of that light around its eye. A slot is lit by a worker in the box around the actor's body
//! (`world::light::ActorBox`), from the chunks and column tops of the box as the client holds them,
//! which the job pins as a mesh job does; it is due again when the actor's body, eye or light
//! changes, or the chunks or tops of its box do.
//!
//! A job writes the one of the slot's two buffers that is not published, and its result is
//! published whole, on this thread, when its completion is taken: the client never sees a grid
//! half written, nor one of an actor the slot no longer holds. A slot whose actor leaves the
//! frame, is replaced or puts its light away withdraws it at once; a job under way for it is an
//! orphan, whose completion only gives back what it pinned.
//!
//! What the client draws is the lights merged: carried lights of one
//! colour whose lit voxels fit one grid are drawn as one, the brightest of their grids voxel by
//! voxel in a grid centred on what they light, so that the GPU shades fewer. The picture is never
//! darker than the lights drawn apart, and can be slightly brighter between voxels where two
//! overlap, since a face interpolates after the brightest is taken (D-DM4OXZNMGQ7R2LQA). Each
//! pump that published or withdrew a light merges them again on this thread, into the lead's
//! merged buffer (`session::MERGED_BUFFER`); the slots it draws for are not drawn themselves.

// A box's sides and chunk counts are a few dozen: every cast between them and voxel coordinates
// is exact.
#![allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]

use crate::clock;
use crate::content::{LightContent, LightShape, MorkHabitus};
use crate::movement::ActorState;
use crate::session::MERGED_BUFFER;
use crate::session::{LIGHT_SLOTS, LightJob, MAX_CONE_JOBS_OUT, NO_SLOT, SlotState, Task};
use crate::world::cone::Beam;
use crate::world::light::{
    ACTOR_BOX_CHUNKS, ACTOR_BOX_CHUNKS_A_SIDE, ACTOR_BOX_COLUMNS, ACTOR_BOX_SIDE, ActorLight, Body, CARRIED_GRID_SIDE,
    CARRIED_LIGHT_BYTES, CARRIED_REACH, MAX_LIGHT, box_chunk_offset, carried_corner, cube_index, sections,
};
use crate::world::{ChunkPos, ColumnPos, VoxelPos};

use super::Replica;
use super::beams::{BeamLight, BeamSlot, ConeOut};

/// What the client says of one actor of the server's frame, which its slot is lit from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LitActor {
    pub id: u16,
    pub incarnation: u8,
    /// The voxels its body spans, which must fit an actor's box (`Body::fits`).
    pub body: Body,
    /// The voxel its eye is in, one of its body's.
    pub eye: VoxelPos,
    /// The level of the point light it carries; 0 for none.
    pub level: u8,
    /// The colour of that light, sRGB, of full value; black for none.
    pub colour: [u8; 3],
    /// The cone light it carries, posed at its eye along its look, which floods no grid
    /// (`replica::beams`).
    pub beam: Option<BeamLight>,
}

impl LitActor {
    /// Actor `id`, `incarnation` of a kind of `habitus`, as `state` says, carrying `light`: its body
    /// the voxels its habitus's box meets, its eye the voxel its eyes are in, and a cone light's
    /// pose its eyes and its look. `None` for one so near the world's last chunk that its box does
    /// not fit in the world.
    pub fn of(
        id: u16,
        incarnation: u8,
        habitus: &MorkHabitus,
        state: &ActorState,
        light: Option<LightContent>,
    ) -> Option<Self> {
        let feet = &state.position;
        let body = Body::of_actor(habitus, feet)?;
        let eyes = feet.moved([0.0, habitus.eye_height, 0.0])?;
        let [ex, ey, ez] = eyes.voxel();
        let eye = VoxelPos::new(ex, ey, ez);
        let (mut level, mut colour, mut beam) = (0, [0; 3], None);
        match light {
            Some(LightContent { shape: LightShape::Point, level: point, colour: tint }) => {
                (level, colour) = (point, tint);
            }
            Some(LightContent { shape: LightShape::Cone(cone), level, colour }) => {
                beam = Some(BeamLight { beam: Beam::new(cone, level, &eyes, state.yaw, state.pitch), colour });
            }
            None => {}
        }
        Some(Self { id, incarnation, body, eye, level, colour, beam })
    }

    fn is(&self, id: u16, incarnation: u8) -> bool {
        (self.id, self.incarnation) == (id, incarnation)
    }
}

/// A carried light as published: what the client mirrors of a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Carried {
    /// The buffer of the slot that holds it.
    pub buffer: u32,
    /// Its grid's lowest voxel.
    pub corner: VoxelPos,
    pub level: u8,
    /// sRGB, of full value.
    pub colour: [u8; 3],
}

/// A light slot, as the API thread keeps it.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct LightSlot {
    /// The actor the slot is of; `None` for a free slot.
    pub(super) actor: Option<LitActor>,
    /// The frame being read has named the actor.
    named: bool,
    /// What is published is not what the actor and its box are now.
    pub(super) due: bool,
    /// The slot's tenancy the job under way is for: a job for an actor withdrawn is an orphan
    /// even when the same actor is back in the slot.
    pub(super) job: Option<u32>,
    /// The colour of the light the job under way was asked for, published with the grid it makes,
    /// so that a publication is one moment's light, level and colour together.
    job_colour: [u8; 3],
    /// Counts the actors the slot has held: bumped each time one is withdrawn.
    pub(super) tenancy: u32,
    /// The light its body stands in, once a job found it.
    actor_light: Option<ActorLight>,
    carried: Option<Carried>,
    /// The change of the slots this slot's carried light last changed at.
    changed_at: u64,
    /// The slot whose merged light draws this one's, which is then not drawn itself.
    drawn_by: Option<u8>,
    /// The slots whose lights this one's merged buffer holds besides its own, a bit each; none
    /// while it draws its own light alone.
    merges: u64,
    /// The merged grid's lowest corner, while it merges any.
    merged_corner: Option<VoxelPos>,
    /// The beam of the cone light its actor wields (`replica::beams`).
    pub(super) beam: BeamSlot,
}

/// The light slots' share of the replica, beside its tables.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Lights {
    /// The client's player, whose beam takes precedence over other actors' beams.
    pub(super) own: u32,
    /// Actors of the frame being read that are yet to come.
    expecting: u8,
    /// Actors of the frame being read that found no slot free when told of: they take the slots of
    /// those the frame did not name when it ends, so that no actor named later loses its slot.
    waiting: [Option<LitActor>; LIGHT_SLOTS as usize],
    /// How many times a carried light or a beam's box was published or withdrawn, and how many of
    /// those the client has taken.
    changes: u64,
    taken: u64,
    /// The change the lights were last merged at.
    merged_through: u64,
    /// The cone jobs out, by record.
    pub(super) cones: [Option<ConeOut>; MAX_CONE_JOBS_OUT as usize],
}

/// A published carried light, for the client to mirror.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightSlotView {
    pub slot: u32,
    pub id: u16,
    pub incarnation: u8,
    pub carried: Carried,
    /// Its bytes: the grid and its pooled copies, `CARRIED_LIGHT_BYTES` long, valid until the next pump.
    pub bytes: *const u8,
    /// The slots whose lights it draws too, merged into its bytes, a bit each; none for one drawn alone.
    pub merges: u64,
}

/// The box of voxels carried lights of one colour light, which those that may be drawn as one
/// grid share: a light of level `L` lights the voxels within `L - 1` of its eye on each axis, and
/// its eye is its grid's centre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Lit {
    colour: [u8; 3],
    low: [i32; 3],
    high: [i32; 3],
}

impl Lit {
    fn of(light: &Carried) -> Self {
        let lit = i32::from(light.level) - 1;
        let eye = [light.corner.x, light.corner.y, light.corner.z].map(|corner| corner + CARRIED_REACH as i32);
        Self { colour: light.colour, low: eye.map(|at| at - lit), high: eye.map(|at| at + lit) }
    }

    /// The box both light, when they are of one colour and it fits one grid: then a grid around it
    /// holds every voxel either lights, and the two can be drawn as one.
    fn with(self, other: Self) -> Option<Self> {
        let low = std::array::from_fn(|axis| self.low[axis].min(other.low[axis]));
        let high = std::array::from_fn(|axis| self.high[axis].max(other.high[axis]));
        let fits = (0..3).all(|axis: usize| high[axis] - low[axis] < CARRIED_GRID_SIDE as i32);
        (self.colour == other.colour && fits).then_some(Self { colour: self.colour, low, high })
    }

    /// The lowest corner of the grid the box is centred in, rounding toward its low side.
    fn corner(self) -> VoxelPos {
        let side = CARRIED_GRID_SIDE as i32;
        let [x, y, z] = std::array::from_fn(|axis| {
            let spare = side - (self.high[axis] - self.low[axis] + 1);
            self.low[axis] - spare / 2
        });
        VoxelPos::new(x, y, z)
    }
}

/// Into `merged`, a cube `side` cells across whose first cell is at `first`, the brightest of what it
/// holds and `other`, a cube of as many cells whose first is at `at`, cell by cell, in whatever
/// coordinates both are laid in: `other`'s cells outside the merged cube are skipped, which
/// `Lit::with` says are dark. A lattice's points and a pooled copy's cells merge alike, as the
/// brightest of the lights' lattices is the lattice of the brightest of their voxels, and so is the
/// pooled copy.
pub(crate) fn merge_cells(merged: &mut [u8], first: [i32; 3], other: &[u8], at: [i32; 3], side: usize) {
    let cells = i32::try_from(side).expect("a few cells");
    // On each axis, the cells of `other`'s cube inside the merged one, and how far along it they are.
    let span = |offset: i32| {
        let from = (-offset).clamp(0, cells);
        let to = (cells - offset).clamp(0, cells);
        (from.unsigned_abs() as usize, to.max(from).unsigned_abs() as usize, offset)
    };
    let [(x0, x1, dx), (y0, y1, dy), (z0, z1, dz)] = std::array::from_fn(|axis| span(at[axis] - first[axis]));
    let shifted = |from: usize, by: i32| from.checked_add_signed(by as isize).expect("inside the merged cube");
    for y in y0..y1 {
        for z in z0..z1 {
            // A row along x at once, which the compiler makes wide.
            let into = cube_index(side, shifted(x0, dx), shifted(y, dy), shifted(z, dz));
            let from = cube_index(side, x0, y, z);
            let row = &other[from..from + (x1 - x0)];
            for (cell, &level) in merged[into..into + (x1 - x0)].iter_mut().zip(row) {
                *cell = (*cell).max(level);
            }
        }
    }
}

/// The lights merged, slot by slot: those each slot's grid holds besides its own light, a bit each,
/// that grid's lowest corner, and the slot whose grid holds a light merged into another's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Groups {
    pub merges: [u64; LIGHT_SLOTS as usize],
    pub corners: [Option<VoxelPos>; LIGHT_SLOTS as usize],
    pub drawn_by: [Option<u8>; LIGHT_SLOTS as usize],
}

/// How the published lights `carried`, slot by slot, are drawn (D-DM4OXZNMGQ7R2LQA): lights
/// of one colour whose lit voxels fit one grid (`Lit::with`) are drawn as one, in a grid centred on
/// what they light. A group grows from the light farthest from the middle of those left (the first
/// slot on a tie), by the nearest of those left whose light still fits it (on the largest axis,
/// then the first slot), and leads it, until no light is left: a group grown from the edge of a
/// crowd leaves the rest of it whole, as covering a line from its end does. A dark light, which
/// lights nothing, is left alone.
pub(crate) fn merged_groups(carried: &[Option<Carried>; LIGHT_SLOTS as usize]) -> Groups {
    let carried = carried.map(|light| light.filter(|light| light.level > 0));
    let lit = carried.map(|light| light.map(|light| Lit::of(&light)));
    let apart = |a: usize, b: usize| match (carried[a], carried[b]) {
        (Some(a), Some(b)) => {
            let (a, b) = (a.corner, b.corner);
            (a.x - b.x).abs().max((a.y - b.y).abs()).max((a.z - b.z).abs())
        }
        _ => i32::MAX,
    };
    let mut left: u64 = lit.iter().enumerate().fold(0, |mask, (at, c)| mask | u64::from(c.is_some()) << at);
    let mut groups = Groups {
        merges: [0; LIGHT_SLOTS as usize],
        corners: [None; LIGHT_SLOTS as usize],
        drawn_by: [None; LIGHT_SLOTS as usize],
    };
    while left != 0 {
        // The group that grows from `lead`: the lights it holds besides `lead`'s, and their box.
        let group = |lead: usize| {
            let mut joined = lit[lead].expect("a light left is lit");
            let (mut held, mut tried) = (0u64, 1u64 << lead);
            while let Some(next) = (0..lit.len())
                .filter(|&other| left & !tried & 1 << other != 0)
                .min_by_key(|&other| (apart(lead, other), other))
            {
                tried |= 1 << next;
                if let Some(with) = joined.with(lit[next].expect("a light left is lit")) {
                    (joined, held) = (with, held | 1 << next);
                }
            }
            (held, joined)
        };
        // Distances from the middle, scaled by the count left so that they stay whole.
        let corner = |at: usize| {
            let corner = carried[at].expect("a light left is lit").corner;
            [corner.x, corner.y, corner.z].map(i64::from)
        };
        let count = i64::from(left.count_ones());
        let sum = (0..lit.len()).filter(|&at| left & 1 << at != 0).fold([0i64; 3], |sum, at| {
            let corner = corner(at);
            std::array::from_fn(|axis| sum[axis] + corner[axis])
        });
        let from_middle = |at: usize| {
            let corner = corner(at);
            (0..3).map(|axis: usize| (corner[axis] * count - sum[axis]).pow(2)).sum::<i64>()
        };
        let lead = (0..lit.len())
            .filter(|&at| left & 1 << at != 0)
            .max_by(|&a, &b| from_middle(a).cmp(&from_middle(b)).then(b.cmp(&a)))
            .expect("a light is left");
        let (held, joined) = group(lead);
        left &= !(held | 1 << lead);
        if held == 0 {
            continue;
        }
        (groups.merges[lead], groups.corners[lead]) = (held, Some(joined.corner()));
        for other in (0..lit.len()).filter(|&other| held & 1 << other != 0) {
            groups.drawn_by[other] = Some(lead as u8);
        }
    }
    groups
}

/// The chunks an actor's box meets, from its first, on each axis.
fn box_chunks(body: Body) -> (ChunkPos, ChunkPos) {
    let origin = body.box_origin();
    let side = ACTOR_BOX_SIDE as i32 - 1;
    let last = VoxelPos::new(origin.x + side, origin.y + side, origin.z + side);
    (origin.chunk(), last.chunk())
}

impl Replica {
    /// A frame of `count` actors begins; they follow one by one (`light_actor`).
    pub fn light_frame(&mut self, count: u8, own: u32) {
        self.lights.own = own;
        self.lights.expecting = count;
        // A frame cut short by a lost datagram never ended: who waited in it is told of again.
        self.lights.waiting = [None; LIGHT_SLOTS as usize];
        for slot in self.tables.lights.iter_mut() {
            slot.named = false;
        }
        if count == 0 {
            self.end_light_frame();
        }
    }

    /// One actor of the frame; `None` for one told of that the client has no light for, as one of
    /// a kind it does not know. One past the frame's count is ignored, as the actors told of are.
    pub fn light_actor(&mut self, actor: Option<LitActor>) {
        if self.lights.expecting == 0 {
            return;
        }
        self.lights.expecting -= 1;
        // What the client tells is checked as the server's records are: a body too big for a box,
        // an eye outside it or a level past the brightest is no actor to light.
        let lit = actor.filter(|actor| actor.body.fits() && actor.body.holds(actor.eye) && actor.level <= MAX_LIGHT);
        if let Some(actor) = lit {
            self.tell_light(actor);
        }
        if self.lights.expecting == 0 {
            self.end_light_frame();
        }
    }

    fn tell_light(&mut self, actor: LitActor) {
        let slots = &mut self.tables.lights;
        let at = slots.iter().position(|slot| slot.actor.is_some_and(|held| held.id == actor.id));
        let at = match at {
            Some(at) if slots[at].actor.is_some_and(|held| held.is(actor.id, actor.incarnation)) => at,
            Some(at) => {
                // The id was let go and given to another, which a lost frame may have hidden.
                self.withdraw_light(at);
                at
            }
            None => {
                // A free slot, or else a wait for the frame's end, which frees the slots of those
                // it did not name: a frame tells of no more actors than there are slots.
                let Some(free) = slots.iter().position(|slot| slot.actor.is_none()) else {
                    let waiting = &mut self.lights.waiting;
                    let place = waiting.iter_mut().find(|place| place.is_none());
                    *place.expect("a frame tells of no more actors than there are slots") = Some(actor);
                    return;
                };
                free
            }
        };
        let slot = &mut self.tables.lights[at];
        slot.named = true;
        let before = slot.actor.replace(actor);
        let moved = before.is_none_or(|before| {
            (before.body, before.eye, before.level, before.colour) != (actor.body, actor.eye, actor.level, actor.colour)
        });
        slot.due |= moved;
        let put_away = actor.level == 0 && slot.carried.is_some();
        if moved {
            self.unsettle();
        }
        if put_away {
            let slot = &mut self.tables.lights[at];
            // Put away: withdrawn at once, not when the next job is done.
            slot.carried = None;
            self.light_changed(at);
        }
        self.tell_beam(at);
    }

    /// An actor the frame did not name has left the player's interest or the world; those that
    /// waited take the slots it frees.
    fn end_light_frame(&mut self) {
        for at in 0..self.tables.lights.len() {
            let slot = &self.tables.lights[at];
            if slot.actor.is_some() && !slot.named {
                self.withdraw_light(at);
            }
        }
        for place in 0..self.lights.waiting.len() {
            if let Some(actor) = self.lights.waiting[place].take() {
                self.tell_light(actor);
            }
        }
    }

    /// Frees the slot of an actor gone: its light is withdrawn, and a job under way is an orphan.
    fn withdraw_light(&mut self, at: usize) {
        self.unsettle();
        if let Some(cone) = self.cone_out(at) {
            self.api.cancel(Task::Cone(cone));
        }
        let slot = &mut self.tables.lights[at];
        let had = slot.carried.is_some() || slot.beam.published.is_some();
        if slot.job.is_some() {
            self.api.cancel(Task::Light(u32::try_from(at).expect("light slots are few")));
        }
        let tenancy = slot.tenancy.wrapping_add(1);
        // What it merged is merged again when the change of its withdrawal is.
        let (drawn_by, merges) = (slot.drawn_by, slot.merges);
        *slot =
            LightSlot { job: slot.job, tenancy, changed_at: slot.changed_at, drawn_by, merges, ..LightSlot::default() };
        if had {
            self.light_changed(at);
        }
    }

    pub(super) fn light_changed(&mut self, at: usize) {
        self.unsettle();
        self.lights.changes += 1;
        self.tables.lights[at].changed_at = self.lights.changes;
    }

    /// The chunk at `pos` changed, arrived or was let go: the slots whose box meets it are due.
    pub(super) fn light_chunk_changed(&mut self, pos: ChunkPos) {
        for slot in self.tables.lights.iter_mut() {
            let Some(actor) = slot.actor else { continue };
            let (first, last) = box_chunks(actor.body);
            let within = |at: i32, low: i32, high: i32| (low..=high).contains(&at);
            if within(pos.x, first.x, last.x) && within(pos.y, first.y, last.y) && within(pos.z, first.z, last.z) {
                slot.due = true;
            }
        }
        self.beam_chunk_changed(pos);
    }

    /// The tops of the column at `pos` moved between `low` and `high`: the slots whose box they
    /// light are due.
    pub(super) fn light_column_changed(&mut self, pos: ColumnPos, low: i32, high: i32) {
        let (reach, side) = (i32::from(MAX_LIGHT), ACTOR_BOX_SIDE as i32 - 1);
        for slot in self.tables.lights.iter_mut() {
            let Some(actor) = slot.actor else { continue };
            let (first, last) = box_chunks(actor.body);
            let origin = actor.body.box_origin();
            let meets = (first.x..=last.x).contains(&pos.x) && (first.z..=last.z).contains(&pos.z);
            // Sky light from a moved top reaches as far as it floods.
            if meets && low.saturating_sub(reach) <= origin.y + side && high.saturating_add(reach) >= origin.y {
                slot.due = true;
            }
        }
        self.beam_column_changed(pos, low, high);
    }

    /// Asks for the slots due whose boxes are there to be lit, each when no job of it is under way.
    pub(super) fn light_due(&mut self) {
        if self.ending {
            return;
        }
        for at in 0..self.tables.lights.len() {
            let slot = self.tables.lights[at];
            let Some(actor) = slot.actor.filter(|_| slot.due && slot.job.is_none()) else { continue };
            let light = u32::try_from(at).expect("light slots are few");
            if self.api.state(Task::Light(light)) != SlotState::Free {
                continue;
            }
            let Some(job) = self.light_job_for(actor, slot.carried) else { continue };
            if !self.api.request_light(light, &job, clock::now_ns()) || !self.pool.submit(Task::Light(light)) {
                self.api.unrequest(Task::Light(light));
                // The queue has no room: the rest would find none either.
                break;
            }
            for source in job.sources.into_iter().filter(|&source| source != NO_SLOT) {
                self.tables.pins[source as usize] += 1;
            }
            for column in job.columns.into_iter().filter(|&column| column != NO_SLOT) {
                self.tables.columns[column as usize].pins += 1;
            }
            let slot = &mut self.tables.lights[at];
            (slot.job, slot.due, slot.job_colour) = (Some(slot.tenancy), false, actor.colour);
        }
    }

    /// Merges the carried lights again when one was published or withdrawn since they were last
    /// merged, into the groups `merged_groups` makes. A slot whose merging changed, or one of whose
    /// lights did, is changed for the client.
    pub(super) fn merge_lights(&mut self) {
        if self.lights.changes == self.lights.merged_through {
            return;
        }
        let since = self.lights.merged_through;
        let slots = &self.tables.lights;
        let carried: [Option<Carried>; LIGHT_SLOTS as usize] =
            std::array::from_fn(|at| slots[at].actor.and(slots[at].carried));
        let Groups { merges, corners, drawn_by } = merged_groups(&carried);
        // The lights published or withdrawn since, before this marks any changed.
        let moved =
            (0..carried.len()).fold(0u64, |mask, at| mask | u64::from(self.tables.lights[at].changed_at > since) << at);
        for at in 0..carried.len() {
            let slot = self.tables.lights[at];
            let mut changed = slot.drawn_by != drawn_by[at] || slot.merges != merges[at];
            if merges[at] != 0 && (changed || slot.merged_corner != corners[at] || (merges[at] | 1 << at) & moved != 0)
            {
                self.merge_into(at, merges[at] | 1 << at, corners[at].expect("a merging slot's corner"));
                changed = true;
            }
            let slot = &mut self.tables.lights[at];
            (slot.drawn_by, slot.merges, slot.merged_corner) = (drawn_by[at], merges[at], corners[at]);
            if changed {
                self.light_changed(at);
            }
        }
        self.lights.merged_through = self.lights.changes;
    }

    /// Writes slot `lead`'s merged buffer, a grid whose lowest corner is `corner`: the brightest of
    /// the published grids of the slots of `members`, section by section (`sections`).
    #[allow(unsafe_code)] // the published grids, read as the client reads them
    fn merge_into(&mut self, lead: usize, members: u64, corner: VoxelPos) {
        let sources: [Option<(Carried, *const u8)>; LIGHT_SLOTS as usize] = std::array::from_fn(|at| {
            (members & 1 << at != 0).then(|| {
                let carried = self.tables.lights[at].carried.expect("a merged slot holds a light");
                (carried, self.api.light_buffer(at as u32, carried.buffer))
            })
        });
        let into = self.api.merged_buffer(lead as u32);
        into.fill(0);
        let merged = sections(corner);
        for (light, bytes) in sources.into_iter().flatten() {
            // SAFETY: a published light's bytes are a whole carried light's, untouched by any worker
            // while it is published, and none of them is the merged buffer.
            let grid = unsafe { std::slice::from_raw_parts(bytes, CARRIED_LIGHT_BYTES) };
            for (into_section, section) in merged.iter().zip(sections(light.corner)) {
                merge_cells(
                    &mut into[into_section.bytes()],
                    into_section.first,
                    &grid[section.bytes()],
                    section.first,
                    section.side,
                );
            }
        }
    }

    /// The job that lights `actor`'s box as held, into the buffer not published; `None` while a
    /// chunk of the box the client wants is yet to arrive, or the tops of a column it follows are
    /// being found.
    fn light_job_for(&self, actor: LitActor, carried: Option<Carried>) -> Option<LightJob> {
        let (first, _) = box_chunks(actor.body);
        let mut sources = [NO_SLOT; ACTOR_BOX_CHUNKS];
        for (n, source) in sources.iter_mut().enumerate() {
            let [dx, dy, dz] = box_chunk_offset(n).map(|d| i32::try_from(d).expect("a box is a few chunks"));
            let Some(index) = self.entry_of(ChunkPos::new(first.x + dx, first.y + dy, first.z + dz)) else { continue };
            let entry = &self.tables.entries[index];
            match entry.resident {
                Some(held) => *source = held.slot,
                None if entry.refused.is_some() => {}
                None => return None,
            }
        }
        let mut columns = [NO_SLOT; ACTOR_BOX_COLUMNS];
        for (c, column) in columns.iter_mut().enumerate() {
            let (dx, dz) = (c % ACTOR_BOX_CHUNKS_A_SIDE, c / ACTOR_BOX_CHUNKS_A_SIDE);
            let pos = ColumnPos::new(first.x + dx as i32, first.z + dz as i32);
            let Some(record) = self.tables.column_of.get(pos.key()) else { continue };
            if !self.tables.columns[record as usize].is_lit() {
                return None;
            }
            *column = record;
        }
        let buffer = carried.map_or(0, |carried| 1 - carried.buffer);
        Some(LightJob { body: actor.body, eye: actor.eye, level: actor.level, buffer, sources, columns })
    }

    pub(super) fn complete_light(&mut self, light: u32) {
        let task = Task::Light(light);
        self.api.delivered(task);
        let job = self.api.light_job(light);
        let ready = self.api.state(task) == SlotState::Ready;
        let found = self.api.actor_light(light);
        assert!(self.api.release(task), "a light slot given back had its completion delivered");
        for source in job.sources.into_iter().filter(|&source| source != NO_SLOT) {
            self.unpin(source);
        }
        for column in job.columns.into_iter().filter(|&column| column != NO_SLOT) {
            self.tables.columns[column as usize].pins -= 1;
            self.retop(column as usize);
            self.bury_column(column);
        }
        let at = light as usize;
        let slot = &mut self.tables.lights[at];
        let Some(tenancy) = slot.job.take() else { unreachable!("a light job delivered was under way") };
        let Some(actor) = slot.actor.filter(|_| slot.tenancy == tenancy) else {
            // The actor left, or the slot is another's now, or the same actor's again, which a job
            // begun before it left was not for.
            self.stats.jobs_orphaned += 1;
            return;
        };
        if !ready {
            // Cancelled with the session.
            return;
        }
        slot.actor_light = Some(found);
        self.unsettle();
        let slot = &mut self.tables.lights[at];
        let (had, colour) = (slot.carried, slot.job_colour);
        // A light put away while the job ran stays away; one changed while it ran is published as it
        // was asked for, and the job its change made due publishes the new one.
        slot.carried = (job.level > 0 && actor.level > 0).then(|| Carried {
            buffer: job.buffer,
            corner: carried_corner(job.eye),
            level: job.level,
            colour,
        });
        if slot.carried.is_some() || had.is_some() {
            self.light_changed(at);
        }
    }

    /// The job that would light the box of each actor whose carried light is published, as held now;
    /// `None` for one whose box cannot be lit now.
    pub(super) fn carriers(&self) -> impl Iterator<Item = Option<LightJob>> + '_ {
        self.tables.lights.iter().filter_map(|slot| {
            let actor = slot.actor.filter(|actor| slot.carried.is_some() && actor.level > 0)?;
            Some(self.light_job_for(actor, slot.carried))
        })
    }

    /// No slot is due a new light or a beam's box, or being lit.
    pub(super) fn lights_settled(&self) -> bool {
        self.tables.lights.iter().all(|slot| !slot.due && slot.job.is_none()) && self.beams_settled()
    }

    /// The light the body of actor `id`, `incarnation` stands in, once its slot was lit.
    pub fn actor_light(&self, id: u16, incarnation: u8) -> Option<ActorLight> {
        self.tables.lights.iter().find(|slot| slot.actor.is_some_and(|actor| actor.is(id, incarnation)))?.actor_light
    }

    /// The carried lights published, slot by slot, each its own, whether or not it is drawn merged.
    pub fn light_slots(&self) -> impl Iterator<Item = LightSlotView> + '_ {
        self.tables.lights.iter().enumerate().filter_map(|(at, slot)| {
            let (actor, carried) = (slot.actor?, slot.carried?);
            let light = u32::try_from(at).expect("light slots are few");
            Some(LightSlotView {
                slot: light,
                id: actor.id,
                incarnation: actor.incarnation,
                carried,
                bytes: self.api.light_buffer(light, carried.buffer),
                merges: 0,
            })
        })
    }

    /// The carried lights as the client draws them, slot by slot: a light merged into another's is
    /// left out, and one that draws others too is its merged buffer, at the brightest level of
    /// those it holds. Its changes are `light_changes`.
    pub fn drawn_lights(&self) -> impl Iterator<Item = LightSlotView> + '_ {
        self.tables.lights.iter().enumerate().filter_map(|(at, slot)| {
            let (actor, mut carried) = (slot.actor?, slot.carried?);
            if slot.drawn_by.is_some() {
                return None;
            }
            if slot.merges != 0 {
                let most = (0..self.tables.lights.len())
                    .filter(|&other| slot.merges & 1 << other != 0)
                    .filter_map(|other| self.tables.lights[other].carried)
                    .fold(carried.level, |most, other| most.max(other.level));
                carried = Carried {
                    buffer: MERGED_BUFFER,
                    level: most,
                    corner: slot.merged_corner.expect("a merging slot's corner"),
                    ..carried
                };
            }
            let light = u32::try_from(at).expect("light slots are few");
            Some(LightSlotView {
                slot: light,
                id: actor.id,
                incarnation: actor.incarnation,
                carried,
                bytes: self.api.light_buffer(light, carried.buffer),
                merges: slot.merges,
            })
        })
    }

    /// How many times a carried light or a beam's box was published or withdrawn, and the slots that
    /// changed since the client took the changes through `light_slots_taken`, a bit each.
    pub fn light_changes(&self) -> (u64, u64) {
        let taken = self.lights.taken;
        let mask = self
            .tables
            .lights
            .iter()
            .enumerate()
            .fold(0u64, |mask, (at, slot)| if slot.changed_at > taken { mask | 1 << at } else { mask });
        (self.lights.changes, mask)
    }

    /// The client has mirrored the changes through `through`; false for one not yet made.
    pub fn light_slots_taken(&mut self, through: u64) -> bool {
        if through > self.lights.changes {
            return false;
        }
        self.lights.taken = self.lights.taken.max(through);
        true
    }
}

const _: () = assert!(LIGHT_SLOTS as usize <= u64::BITS as usize, "a slot changed is a bit of a word");
