//! The light slots (D-KVS3DS6QHWFJRKUP): one for each of the lit actors of the told set nearest the
//! player's eye, up to the slots there are, which holds the light its body stands in and, while it
//! wields an item that gives light, the grid of that light around its eye. The rest of the told
//! set take the slotless fallback (D-KVS3DS6QHWFJRKUP). Who holds a slot follows the told set, not
//! a frame or a word: the slots are reconciled against the set as it stands (`Replica::light_told`),
//! so an actor holds one while it is among the nearest of the set, whatever parts and ticks say
//! nothing of it, and gives it up when it leaves the set or others come nearer. A slot is lit by a
//! worker in the box around the actor's body
//! (`world::light::ActorBox`), from the chunks and column tops of the box as the client holds them,
//! which the job pins as a mesh job does; it is due again when the actor's body, eye or light
//! changes, or the chunks or tops of its box do.
//!
//! A job writes the one of the slot's two buffers that is not published, and its result is
//! published whole, on this thread, when its completion is taken: the client never sees a grid
//! half written, nor one of an actor the slot no longer holds. A slot whose actor leaves the
//! told set, is replaced or puts its light away withdraws it at once; a job under way for it is an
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
use crate::movement::eye_height;
use crate::session::MERGED_BUFFER;
use crate::session::{BEAM_BUFFERS, LIGHT_SLOTS, LightJob, MAX_CONE_JOBS_OUT, NO_SLOT, SlotState, Task};
use crate::world::cone::Beam;
use crate::world::light::{
    ACTOR_BOX_CHUNKS, ACTOR_BOX_CHUNKS_A_SIDE, ACTOR_BOX_COLUMNS, ACTOR_BOX_SIDE, ActorLight, Body,
    CARRIED_BLOCK_BYTES, CARRIED_BLOCKS_SIDE, CARRIED_GRID_SIDE, CARRIED_PACKED_BYTES, CARRIED_REACH, MAX_LIGHT,
    box_chunk_offset, carried_corner, pool, pooled_corner,
};
use crate::world::{ChunkPos, ColumnPos, VoxelPos};

use super::Replica;
use super::beams::{BeamLight, BeamSlot, ConeOut};
use super::shade::ShadeSlot;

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
    /// Actor `id`, `incarnation` of a kind of `habitus`, as `state` says on a server of `tick_hz`, carrying
    /// `light`: its body
    /// the voxels its habitus's box meets, its eye the voxel its eyes are in, and a cone light's
    /// pose its eyes and its look. `None` for one so near the world's last chunk that its box does
    /// not fit in the world.
    pub fn of(
        id: u16,
        incarnation: u8,
        habitus: &MorkHabitus,
        state: &ActorState,
        tick_hz: u32,
        light: Option<LightContent>,
    ) -> Option<Self> {
        let feet = &state.position;
        let body = Body::of_actor(habitus, feet)?;
        let eyes = feet.moved([0.0, eye_height(habitus, state, tick_hz), 0.0])?;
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
    /// Counts the distinct beams this light slot has held: bumped when a beam is put away or when
    /// the light slot is withdrawn, so a late shade result never attaches to a later beam.
    pub(super) beam_life: u32,
    /// In-flight shade jobs reading each beam opacity-box buffer of this slot (`0..BEAM_BUFFERS`).
    pub(super) beam_pins: [u16; BEAM_BUFFERS as usize],
    /// Limb-by-limb flashlight shading state for this light slot (`replica::shade`).
    pub(super) shade: ShadeSlot,
}

/// The light slots' share of the replica, beside its tables.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Lights {
    /// The client's player, whose beam takes precedence over other actors' beams.
    pub(super) own: u32,
    /// The voxel the player's eye is in, once its own actor is told: the lit actors nearest it hold the slots.
    eye: Option<VoxelPos>,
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
    /// Its bytes: the packed grid and its pooled copies, `CARRIED_LIGHT_BYTES` long, valid until the next pump.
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

/// Into `merged`, a packed grid whose lowest corner is `corner`, the brightest of what it holds and
/// `other`'s packed grid, whose lowest corner is `at`, voxel by voxel. Every grid's blocks are the
/// world's, so they are taken whole: `other`'s voxels outside the merged grid must be dark, as
/// `Lit::with` says they are. The pooled copies are left to be pooled again.
pub(crate) fn merge_grid(merged: &mut [u8], corner: VoxelPos, other: &[u8], at: VoxelPos) {
    let side = CARRIED_BLOCKS_SIDE as i32;
    let (into, from) = (pooled_corner(corner, 2), pooled_corner(at, 2));
    // On each axis, the blocks of `other` that `merged` has too, and how far along `merged` they are.
    let [(x0, x1, dx), (y0, y1, dy), (z0, z1, dz)] = std::array::from_fn(|axis| {
        let offset = from[axis] - into[axis];
        let low = (-offset).clamp(0, side);
        let high = (side - offset).clamp(low, side);
        (low.unsigned_abs() as usize, high.unsigned_abs() as usize, offset)
    });
    let shifted = |from: usize, by: i32| from.checked_add_signed(by as isize).expect("inside the merged grid");
    let byte =
        |x: usize, y: usize, z: usize| CARRIED_BLOCK_BYTES * (x + CARRIED_BLOCKS_SIDE * (z + CARRIED_BLOCKS_SIDE * y));
    let row_bytes = CARRIED_BLOCK_BYTES * (x1 - x0);
    if row_bytes == 0 {
        return;
    }
    for y in y0..y1 {
        for z in z0..z1 {
            // A row along x at once, which the compiler makes wide.
            let into = byte(shifted(x0, dx), shifted(y, dy), shifted(z, dz));
            let from = byte(x0, y, z);
            for (held, &pair) in merged[into..into + row_bytes].iter_mut().zip(&other[from..from + row_bytes]) {
                // Two voxels a byte, each the brighter.
                *held = (*held & 0x0f).max(pair & 0x0f) | (*held & 0xf0).max(pair & 0xf0);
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

/// How near the eye an actor is to a slot: the player's own actor first, then by distance, then by actor id, so
/// that no two actors tie.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Rank {
    /// `false` for the player's own actor, which sorts first.
    other: bool,
    /// The squared distance from the player's eye: opposite edges of the world are further apart than the squares
    /// fit 64 bits.
    pub(super) distance: u128,
    id: u16,
}

impl Rank {
    /// `actor`'s, for the player `own` whose eye is `eye`; the distance is 0 while the eye is not known.
    pub(super) fn of(actor: &LitActor, own: u32, eye: Option<VoxelPos>) -> Self {
        let apart = |from: i32, to: i32| u128::from((i64::from(to) - i64::from(from)).unsigned_abs()).pow(2);
        let distance =
            eye.map_or(0, |eye| apart(eye.x, actor.eye.x) + apart(eye.y, actor.eye.y) + apart(eye.z, actor.eye.z));
        Self { other: u32::from(actor.id) != own, distance, id: actor.id }
    }
}

/// The nearest actors offered, as many as there are slots, nearest first.
struct Nearest {
    held: [Option<(Rank, LitActor)>; LIGHT_SLOTS as usize],
    len: usize,
}

impl Default for Nearest {
    fn default() -> Self {
        Self { held: [None; LIGHT_SLOTS as usize], len: 0 }
    }
}

impl Nearest {
    /// Keeps `actor` if it is among the nearest so far.
    fn offer(&mut self, rank: Rank, actor: LitActor) {
        let full = self.len == self.held.len();
        let at = self.held[..self.len].iter().flatten().position(|(held, _)| rank < *held).unwrap_or(self.len);
        if full && at == self.len {
            return;
        }
        let end = self.len.min(self.held.len() - 1);
        self.held.copy_within(at..end, at + 1);
        self.held[at] = Some((rank, actor));
        self.len = (self.len + 1).min(self.held.len());
    }

    /// The nearest, nearest first.
    fn held(&self) -> impl Iterator<Item = &LitActor> {
        self.held[..self.len].iter().flatten().map(|(_, actor)| actor)
    }
}

/// The chunks an actor's box meets, from its first, on each axis.
fn box_chunks(body: Body) -> (ChunkPos, ChunkPos) {
    let origin = body.box_origin();
    let side = ACTOR_BOX_SIDE as i32 - 1;
    let last = VoxelPos::new(origin.x + side, origin.y + side, origin.z + side);
    (origin.chunk(), last.chunk())
}

impl Replica {
    /// The player's own actor is `own`: its beam takes precedence, and its eye is where the nearest lit actors are
    /// measured from.
    pub fn light_own(&mut self, own: u32) {
        self.lights.own = own;
    }

    /// The told set is now `actors`, those of it the client lights: the slots go to the nearest of them to the
    /// player's eye, the player's own actor first and equals by actor id, so who holds one depends on the set and
    /// on nothing of the order its words came in. A holder that still ranks keeps its slot, one that does not is
    /// withdrawn, and the slots it frees go to the nearest of the rest, which the set still has: no word of them is
    /// waited for. The rest take the slotless fallback.
    pub fn light_told(&mut self, actors: impl Iterator<Item = LitActor> + Clone) {
        // What the client tells is checked as the server's records are: a body too big for a box,
        // an eye outside it or a level past the brightest is no actor to light.
        let actors =
            actors.filter(|actor| actor.body.fits() && actor.body.holds(actor.eye) && actor.level <= MAX_LIGHT);
        let own = self.lights.own;
        self.lights.eye = actors.clone().find(|actor| u32::from(actor.id) == own).map(|actor| actor.eye);
        let mut nearest = Nearest::default();
        for actor in actors {
            nearest.offer(Rank::of(&actor, own, self.lights.eye), actor);
        }
        for at in 0..self.tables.lights.len() {
            if self.tables.lights[at].actor.is_some_and(|held| nearest.held().all(|actor| actor.id != held.id)) {
                self.withdraw_light(at);
            }
        }
        for actor in nearest.held() {
            let at = self.light_slot_for(actor).expect("each of the nearest has a slot: no more are ranked than slots");
            self.tell_light(at, *actor);
        }
    }

    /// The actor `id` was retired: the word that told of it came past its horizon from its last, so it is no
    /// continuation of the actor the light was of, even where the slot's number and incarnation are the same
    /// (the incarnation wraps). Its light is withdrawn, and the next `light_told` gives the new one its own.
    pub fn retire_light(&mut self, id: u16) {
        let held = self.tables.lights.iter().position(|slot| slot.actor.is_some_and(|held| held.id == id));
        if let Some(at) = held {
            self.withdraw_light(at);
        }
    }

    /// The slot for `actor`, one of the nearest: the one it holds, or a free one. An id let go and given to another
    /// withdraws the slot's tenancy first.
    fn light_slot_for(&mut self, actor: &LitActor) -> Option<usize> {
        let held = self.tables.lights.iter().position(|slot| slot.actor.is_some_and(|held| held.id == actor.id));
        let Some(at) = held else { return self.tables.lights.iter().position(|slot| slot.actor.is_none()) };
        if self.tables.lights[at].actor.is_some_and(|held| !held.is(actor.id, actor.incarnation)) {
            self.withdraw_light(at);
        }
        Some(at)
    }

    fn tell_light(&mut self, at: usize, actor: LitActor) {
        let slot = &mut self.tables.lights[at];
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

    /// Frees the slot of an actor gone: its light is withdrawn, and a job under way is an orphan.
    fn withdraw_light(&mut self, at: usize) {
        self.unsettle();
        if let Some(cone) = self.cone_out(at) {
            self.api.cancel(Task::Cone(cone));
        }
        let slot = &mut self.tables.lights[at];
        let had = slot.carried.is_some() || slot.beam.published.is_some();
        let light_id = u32::try_from(at).expect("light slots are few");
        if slot.job.is_some() {
            self.api.cancel(Task::Light(light_id));
        }
        if slot.shade.in_flight.is_some() {
            self.api.cancel(Task::Shade(light_id));
        }
        let tenancy = slot.tenancy.wrapping_add(1);
        let beam_life = slot.beam_life.wrapping_add(1);
        let beam_pins = slot.beam_pins;
        let shade_in_flight = slot.shade.in_flight;
        // What it merged is merged again when the change of its withdrawal is.
        let (drawn_by, merges) = (slot.drawn_by, slot.merges);
        *slot = LightSlot {
            job: slot.job,
            tenancy,
            beam_life,
            beam_pins,
            shade: ShadeSlot { due: false, published: None, in_flight: shade_in_flight },
            changed_at: slot.changed_at,
            drawn_by,
            merges,
            ..LightSlot::default()
        };
        if had {
            self.light_changed(at);
        }
        if self.shade.has_poses && !self.has_live_beam() {
            self.shade.snap_dirty = true;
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

    /// Standing plants in `pos` changed: invalidate overlapping actor body lights and beam cones
    /// without disturbing terrain meshes or skylight (`D-DN5S2O3ILYK6OQWP`).
    pub(super) fn light_plant_column_changed(&mut self, pos: ColumnPos) {
        for slot in self.tables.lights.iter_mut() {
            let Some(actor) = slot.actor else { continue };
            let (first, last) = box_chunks(actor.body);
            if (first.x..=last.x).contains(&pos.x) && (first.z..=last.z).contains(&pos.z) {
                slot.due = true;
            }
        }
        self.beam_plant_column_changed(pos);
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
    /// the published grids of the slots of `members`, and the pooled copies of that.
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
        for (light, bytes) in sources.into_iter().flatten() {
            // SAFETY: a published light's bytes are a whole carried light's, untouched by any worker
            // while it is published, and none of them is the merged buffer.
            let grid = unsafe { std::slice::from_raw_parts(bytes, CARRIED_PACKED_BYTES) };
            merge_grid(into, corner, grid, light.corner);
        }
        pool(corner, into);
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

    /// How many actors the light slot of actor `id` has held before it: a light given again to an actor retired is a
    /// new tenancy, where one the actor kept is the same. `None` while the actor holds no slot.
    pub fn light_tenancy(&self, id: u16) -> Option<u32> {
        self.tables.lights.iter().find(|slot| slot.actor.is_some_and(|actor| actor.id == id)).map(|slot| slot.tenancy)
    }

    /// The actors holding a light slot, as `(id, incarnation)`, by slot.
    pub fn light_holders(&self) -> impl Iterator<Item = (u16, u8)> + '_ {
        self.tables.lights.iter().filter_map(|slot| slot.actor.map(|actor| (actor.id, actor.incarnation)))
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
