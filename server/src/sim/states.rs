//! Where each mob stands on a tick, which is counted, and which bashing acts on. An obstruction is read on the tick
//! that asks (unloaded ground reads as solid and can be one), and the line it is looked for on runs to the remembered
//! place, so that a hunter knows no more than it saw.

#[cfg(test)]
use std::cell::Cell;
use std::cell::RefCell;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{HuntContent, MorkHabitus};
use mork_core::movement::facets::{
    self, Aabb, Axis, BodyBox, Face, Ground as FacetGroundTrait, METRE, R_PLANT_MAX, VOXEL,
};
use mork_core::movement::{
    ActorState, FULL_INPUT, Ladders, MoveInput, SKIN, Solids, bearing_voxels, duration_ticks, overhead_voxels,
    overlaps_solid, wish_direction,
};
use mork_core::world::block::Facing;
use mork_core::world::cone::line_of_sight_clear;
use mork_core::world::coords::{EDGE, VOXEL_METRES, VOXELS_PER_METRE, local_xyz};
use mork_core::world::ground::{SliverOwner, sliver_owner};
use mork_core::world::plants::PlantId;
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};

use crate::actors::ActorHandle;
use crate::block::Shared;
use crate::mobs::{Sample, Tier, steer_towards, yaw_from_radians};
use crate::residency::Residency;
use crate::stages::{OBSTRUCTIONS_EVERY, Obstruction};
use crate::stats::MobState;

use super::{FacetGround, Sim};

/// Faceted-world query context combining reusable sweep scratch with standing-plant lookup.
pub(super) struct FacetQuery<'a> {
    pub(super) cells: &'a mut facets::Cells,
    pub(super) ground: FacetGround<'a>,
}

/// Memoised result of `plant_ahead_toward_place` across a single hunter's state classification and
/// bash-target lookup in the same tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlantAhead {
    Unchecked,
    Known(Option<PlantId>),
}

#[cfg(test)]
thread_local! {
    static PLANT_AHEAD_PROBES: Cell<u64> = const { Cell::new(0) };
}

#[cfg(test)]
pub(super) fn reset_plant_ahead_probes() {
    PLANT_AHEAD_PROBES.with(|count| count.set(0));
}

#[cfg(test)]
pub(super) fn plant_ahead_probes() -> u64 {
    PLANT_AHEAD_PROBES.with(Cell::get)
}

#[cfg(test)]
mod tests;

#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
const CHUNK_VOXELS: i32 = EDGE as i32;
const CHUNK_UNITS: i32 = CHUNK_VOXELS * VOXEL;
/// Vertical bearing probe depth matching `facets::reach::PROBE` (~1.56 cm).
const BEARING_PROBE: i32 = METRE / 64;
/// Depth of the forward contact slab inspected for wall blocks (6.25 cm).
const WALL_SLAB_DEPTH: i32 = VOXEL / 8;

/// Outcome of probing forward along an axis on faceted ground while climbing walkable slopes.
#[derive(Clone, Copy)]
pub(super) enum WallProbe {
    Clear,
    Blocked { origin: [i32; 3], at: Aabb, ceiling: bool, plant: Option<PlantId> },
}

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn feet_of(position: &MorkPosition) -> [i32; 3] {
    position.offset.map(|metres| (metres * METRE as f32).round() as i32)
}

fn world_voxel(origin: [i32; 3], local: [i32; 3]) -> VoxelPos {
    VoxelPos::new(
        origin[0].wrapping_mul(CHUNK_VOXELS).wrapping_add(local[0]),
        origin[1].wrapping_mul(CHUNK_VOXELS).wrapping_add(local[1]),
        origin[2].wrapping_mul(CHUNK_VOXELS).wrapping_add(local[2]),
    )
}

fn face_bears(limit: facets::Limit, face: Face) -> bool {
    match face {
        Face::Cube(_) | Face::Cut | Face::PlantTop | Face::Unread => true,
        Face::Facet(grows) => limit.holds(grows),
        Face::PlantSide(_, _) => false,
    }
}

/// Resolves an unmarked natural sliver to its owning solid voxel; whole blocks, filled natural
/// voxels, orphan slivers whose owner is not solid, and unheld voxels stay themselves.
pub(super) fn resolve_facet_voxel(ground: &Residency, at: VoxelPos) -> VoxelPos {
    let Some(chunk) = ground.chunk_ground(at.chunk()) else {
        return at;
    };
    let (lx, ly, lz) = local_xyz(at.index());
    if chunk.mark([lx, ly, lz]).is_none()
        && chunk.sliver([lx, ly, lz])
        && let SliverOwner::Owned(owner) = sliver_owner(ground, at)
        && owner != at
        && let Some(owner_chunk) = ground.chunk_ground(owner.chunk())
    {
        let (ox, oy, oz) = local_xyz(owner.index());
        let owner_solid = match owner_chunk.mark([ox, oy, oz]) {
            Some(mark) => mark.is_built(),
            None => owner_chunk.filled([ox, oy, oz]),
        };
        if owner_solid {
            return owner;
        }
    }
    at
}

/// Calls `each` with every voxel in `origin`-relative coordinates whose solid faceted geometry
/// (or unheld chunk) overlaps `region`, resolving unmarked natural slivers to their owner.
/// When `held_only` is true, voxels in unheld chunks are skipped.
fn each_overlapping_faceted(
    cells: &mut facets::Cells,
    origin: [i32; 3],
    region: Aabb,
    ground: &Residency,
    held_only: bool,
    mut each: impl FnMut(VoxelPos),
) {
    if (0..3).any(|i| region.high[i] <= region.low[i]) {
        return;
    }
    let chunk_origin = ChunkPos::new(origin[0], origin[1], origin[2]);
    if cells.gather(ground, chunk_origin, &region).is_err() {
        return;
    }
    let low = region.low.map(|c| c.div_euclid(VOXEL));
    let high = region.high.map(|c| (c - 1).div_euclid(VOXEL));
    for vy in low[1]..=high[1] {
        for vz in low[2]..=high[2] {
            for vx in low[0]..=high[0] {
                let world_v = world_voxel(origin, [vx, vy, vz]);
                if held_only && ground.chunk_ground(world_v.chunk()).is_none() {
                    continue;
                }
                let clip = Aabb {
                    low: [region.low[0].max(vx * VOXEL), region.low[1].max(vy * VOXEL), region.low[2].max(vz * VOXEL)],
                    high: [
                        region.high[0].min((vx + 1) * VOXEL),
                        region.high[1].min((vy + 1) * VOXEL),
                        region.high[2].min((vz + 1) * VOXEL),
                    ],
                };
                if cells.overlaps_ground(&clip) {
                    each(resolve_facet_voxel(ground, world_v));
                }
            }
        }
    }
}

/// Probes whether a body of `habitus` at `position` can advance `by` units along `axis` on faceted
/// ground, climbing walkable natural slopes (those `facet.cells`'s limit holds). Returns `WallProbe::Blocked` at
/// the position where a wall, steep cliff, ceiling, standing plant, or unheld chunk stops it.
pub(super) fn probe_ahead_faceted(
    facet: &mut FacetQuery<'_>,
    habitus: &MorkHabitus,
    position: &MorkPosition,
    axis: usize,
    by: i32,
) -> WallProbe {
    let origin = position.chunk;
    let body_box = BodyBox::new(habitus.radius, habitus.height);
    let radius = body_box.radius;
    let body = body_box.at(feet_of(position));
    if by == 0 {
        return WallProbe::Clear;
    }
    let axis_enum = if axis == 0 { Axis::X } else { Axis::Z };
    let sign = by.signum();
    let limit = facet.cells.limit();
    let max_lift = limit.rise(by) + VOXEL / 4;
    let mut bounds = body;
    if by > 0 {
        bounds.high[axis] += by + WALL_SLAB_DEPTH;
    } else {
        bounds.low[axis] += by - WALL_SLAB_DEPTH;
    }
    bounds.low[1] -= VOXEL / 4;
    bounds.high[1] += max_lift + VOXEL / 4;
    if facet.cells.gather(&facet.ground, ChunkPos::new(origin[0], origin[1], origin[2]), &bounds).is_err() {
        return WallProbe::Blocked { origin, at: body, ceiling: false, plant: None };
    }
    if facet.cells.overlaps_actor(&body, radius) {
        let plant = if facet.cells.overlaps_ground(&body) {
            None
        } else {
            let mut hit = None;
            facet.cells.overlapping_plants(&body, radius, |id| {
                hit = Some(hit.map_or(id, |cur: PlantId| cur.min(id)));
            });
            hit
        };
        return WallProbe::Blocked { origin, at: body, ceiling: false, plant };
    }

    let mut cur = body;
    let mut rem = by.abs();
    let mut step_cap = WALL_SLAB_DEPTH;
    for _ in 0..16 {
        if rem == 0 {
            return WallProbe::Clear;
        }
        let hit = facet.cells.sweep_actor(&cur, radius, axis_enum, rem * sign);
        cur = cur.moved(axis_enum, hit.moved);
        rem -= hit.moved.abs();
        if rem == 0 {
            return WallProbe::Clear;
        }
        let Some(Face::Facet(grows)) = hit.met else {
            let plant = match hit.met {
                Some(Face::PlantSide(id, _)) => Some(id),
                _ => None,
            };
            return WallProbe::Blocked { origin, at: cur, ceiling: false, plant };
        };
        if !limit.holds(grows) {
            return WallProbe::Blocked { origin, at: cur, ceiling: false, plant: None };
        }
        // Climb a walkable natural slope step by step, matching `facets::step`'s climb rule.
        let step = rem.min(step_cap);
        let lift = limit.rise(step);
        let up = facet.cells.sweep_actor(&cur, radius, Axis::Y, lift);
        if up.moved == 0 {
            return WallProbe::Blocked { origin, at: cur, ceiling: true, plant: None };
        }
        #[allow(clippy::cast_possible_truncation)]
        let max_step = if up.moved < lift { ((i64::from(up.moved) << 16) / limit.tangent()) as i32 } else { step };
        if max_step == 0 {
            return WallProbe::Blocked { origin, at: cur, ceiling: true, plant: None };
        }
        let lifted = cur.moved(Axis::Y, up.moved);
        let along = facet.cells.sweep_actor(&lifted, radius, axis_enum, max_step * sign);
        if along.moved == 0 {
            let ceiling = up.moved < lift && matches!(along.met, Some(Face::Facet(g)) if limit.holds(g));
            let plant = if ceiling {
                None
            } else if let Some(Face::PlantSide(id, _)) = along.met {
                Some(id)
            } else {
                None
            };
            return WallProbe::Blocked { origin, at: cur, ceiling, plant };
        }
        let moved_box = lifted.moved(axis_enum, along.moved);
        let down = facet.cells.sweep_actor(&moved_box, radius, Axis::Y, -(up.moved + 2));
        let landed = moved_box.moved(Axis::Y, down.moved);
        let rose = landed.low[1] - cur.low[1];
        if rose <= limit.rise(along.moved) && down.met.is_none_or(|face| face_bears(limit, face)) {
            cur = landed;
            rem -= along.moved.abs();
            step_cap = WALL_SLAB_DEPTH;
        } else if step_cap > VOXEL / 32 {
            step_cap /= 2;
        } else {
            let plant = match down.met {
                Some(Face::PlantSide(id, _)) => Some(id),
                _ => None,
            };
            return WallProbe::Blocked { origin, at: cur, ceiling: false, plant };
        }
    }
    WallProbe::Blocked { origin, at: cur, ceiling: false, plant: None }
}

/// Calls `each` with the blocks of the ground that stops the body `at` within `depth` along `axis` below the greatest
/// walkable rise over that way. There what a walk climbs bears the body and is left out: each voxel's part of the
/// body's leading face is swept on its own, and what it meets says which it is.
fn each_stopping_low(
    cells: &mut facets::Cells,
    origin: [i32; 3],
    at: Aabb,
    (axis, sign, depth): (usize, i32, i32),
    ground: &Residency,
    each: &mut impl FnMut(VoxelPos),
) {
    let other = 2 - axis;
    let limit = cells.limit();
    let top = (at.low[1] + limit.rise(depth)).min(at.high[1] - 1);
    let mut band = at;
    band.high[1] = top;
    let mut ahead = band;
    if sign > 0 {
        ahead.high[axis] += depth;
    } else {
        ahead.low[axis] -= depth;
    }
    if cells.gather(ground, ChunkPos::new(origin[0], origin[1], origin[2]), &ahead).is_err() {
        return;
    }
    let axis_enum = if axis == 0 { Axis::X } else { Axis::Z };
    for vy in band.low[1].div_euclid(VOXEL)..=(top - 1).div_euclid(VOXEL) {
        for across in band.low[other].div_euclid(VOXEL)..=(band.high[other] - 1).div_euclid(VOXEL) {
            let mut face = band;
            face.low[1] = band.low[1].max(vy * VOXEL);
            face.high[1] = top.min((vy + 1) * VOXEL);
            face.low[other] = band.low[other].max(across * VOXEL);
            face.high[other] = band.high[other].min((across + 1) * VOXEL);
            let hit = cells.sweep(&face, axis_enum, depth * sign);
            if hit.met.is_none_or(|met| matches!(met, Face::Facet(grows) if limit.holds(grows))) {
                continue;
            }
            let reached = if sign > 0 { at.high[axis] + hit.moved } else { at.low[axis] + hit.moved - 1 };
            let mut voxel = [0, vy, 0];
            (voxel[axis], voxel[other]) = (reached.div_euclid(VOXEL), across);
            each(resolve_facet_voxel(ground, world_voxel(origin, voxel)));
        }
    }
}

/// Whether the part of the leading face of the body `at` over `across` comes onto a block's top within `depth` along
/// `axis`, no more than `step` over its feet, with room for the body to rise and stand there: the walk's step by height,
/// which takes the body up and does not stop it. Its rule by count, for a rise over `step`, is private to the walk and
/// not asked: what only that climbs is still offered.
fn steps_onto(
    cells: &mut facets::Cells,
    origin: [i32; 3],
    at: Aabb,
    (axis, sign, depth): (usize, i32, i32),
    across: (i32, i32),
    step: i32,
    ground: &Residency,
) -> bool {
    let (other, tall) = (2 - axis, at.high[1] - at.low[1]);
    let mut part = at;
    (part.low[other], part.high[other]) = across;
    (part.low[axis], part.high[axis]) =
        if sign > 0 { (at.high[axis], at.high[axis] + depth) } else { (at.low[axis] - depth, at.low[axis]) };
    (part.low[1], part.high[1]) = (at.low[1] + step, at.low[1] + step + 1);
    let mut bounds = at;
    bounds.low[axis] = bounds.low[axis].min(part.low[axis]);
    bounds.high[axis] = bounds.high[axis].max(part.high[axis]);
    bounds.high[1] += step;
    if cells.gather(ground, ChunkPos::new(origin[0], origin[1], origin[2]), &bounds).is_err()
        || cells.overlaps_box_with_plants(&part)
    {
        return false;
    }
    let down = cells.sweep_down_box_with_plants(&part, step);
    // A block's top bears the body. A cut's may not, under steeper ground, and the walk would then refuse the step.
    if !matches!(down.met, Some(Face::Cube(_))) {
        return false;
    }
    let floor = part.low[1] + down.moved;
    let (mut there, mut here) = (part, at);
    (there.low[1], there.high[1]) = (floor, floor + tall);
    (here.low[1], here.high[1]) = (floor, floor + tall);
    !cells.overlaps_box_with_plants(&there) && !cells.overlaps_box_with_plants(&here)
}

/// Calls `each` with the wall (or ceiling) blocks that stopped `probe` along `axis` in direction
/// `sign`, resolving unmarked natural slivers to their owner. The ground that stops the body is found
/// first, from the feet up, and its owner after, wherever that lies; what bears the body is left out, as is what stands
/// before a part of it that steps up there ([`steps_onto`]).
pub(super) fn wall_solids_from_probe(
    cells: &mut facets::Cells,
    probe: WallProbe,
    axis: usize,
    sign: i32,
    habitus: &MorkHabitus,
    ground: &Residency,
    mut each: impl FnMut(VoxelPos),
) {
    let WallProbe::Blocked { origin, at: cur, ceiling, plant } = probe else {
        return;
    };
    if plant.is_some() {
        return;
    }
    let world_feet_y = i64::from(origin[1]) * i64::from(CHUNK_UNITS) + i64::from(cur.low[1]);
    if ceiling {
        let region = Aabb {
            low: [cur.low[0], cur.high[1], cur.low[2]],
            high: [cur.high[0], cur.high[1] + VOXEL / 4, cur.high[2]],
        };
        each_overlapping_faceted(cells, origin, region, ground, false, |owner| {
            // A body under a voxel high can have its head in a sliver of the block under its feet, its floor.
            if (i64::from(owner.y) + 1) * i64::from(VOXEL) > world_feet_y {
                each(owner);
            }
        });
        return;
    }
    let mut slab = cur;
    if sign > 0 {
        slab.low[axis] = cur.high[axis];
        slab.high[axis] = cur.high[axis] + WALL_SLAB_DEPTH;
    } else {
        slab.low[axis] = cur.low[axis] - WALL_SLAB_DEPTH;
        slab.high[axis] = cur.low[axis];
    }
    // Above the greatest walkable rise whatever is there stops the body; below it, the face met says.
    slab.low[1] = (cur.low[1] + cells.limit().rise(WALL_SLAB_DEPTH)).min(cur.high[1] - 1);
    #[cfg(feature = "test-hooks")]
    crate::sim::siege_bench::hooks::count(&crate::sim::siege_bench::hooks::LOW_STOPS, 1);
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // a few metres at most
    let step = (habitus.step_height * METRE as f32).round() as i32;
    let other = 2 - axis;
    // Where nothing else is offered, what the body seems to step onto is all that can stop it: the walk may refuse the
    // step for what is not asked here, so all of it is offered.
    let mut offered = false;
    for leave_steps in [true, false] {
        for column in cur.low[other].div_euclid(VOXEL)..=(cur.high[other] - 1).div_euclid(VOXEL) {
            let across = (cur.low[other].max(column * VOXEL), cur.high[other].min((column + 1) * VOXEL));
            if leave_steps && steps_onto(cells, origin, cur, (axis, sign, WALL_SLAB_DEPTH), across, step, ground) {
                continue;
            }
            let (mut part, mut over) = (cur, slab);
            (part.low[other], part.high[other]) = across;
            (over.low[other], over.high[other]) = across;
            let mut offer = |at| {
                offered = true;
                each(at);
            };
            each_overlapping_faceted(cells, origin, over, ground, false, &mut offer);
            each_stopping_low(cells, origin, part, (axis, sign, WALL_SLAB_DEPTH), ground, &mut offer);
        }
        if offered {
            break;
        }
    }
}

/// What a full step left of a hunter that holds a target.
pub(super) struct Stepped<'a> {
    pub(super) habitus: &'a MorkHabitus,
    pub(super) hunt: HuntContent,
    /// The velocity the step tried: what its walk gives before any block is met (`movement::walking`).
    pub(super) tried: [f32; 3],
    /// Its state after the step.
    pub(super) after: ActorState,
    /// The axes on which the step got less than half the way it tried, as its places before and after say ([`short_of`]).
    pub(super) short: [bool; 3],
    /// What the step was asked for.
    pub(super) intent: MoveInput,
    /// Where it remembers its target.
    pub(super) place: MorkPosition,
    /// Whether that target is a player it holds a sight of.
    pub(super) in_sight: bool,
    /// Whether the sample starts anew on this tick (a new target or the start of a door step).
    pub(super) reset_sample: bool,
    /// Whether a block in its body held it where it was.
    pub(super) held: bool,
    /// Standing plant whose cylindrical side stopped a horizontal walk leg short on this tick.
    pub(super) blocked_plant: Option<PlantId>,
}

/// How far from its sample a hunter on facets has left the place it was in, whichever way it went.
const BOUNCE_M: f32 = 0.75;

/// How often a hunter on facets that is stuck jumps again.
const JUMP_AGAIN_S: f32 = 2.0;

impl Sim {
    /// Whether the hunter `handle` jumps on this tick where its way asks for it, on faceted ground. A stuck one does
    /// not: it would bounce off a face it cannot climb for good, and never stand at it. Once in [`JUMP_AGAIN_S`] of
    /// being stuck it does, so that one its pack held before a ledge is not stopped for good.
    pub(super) fn may_jump_again(&mut self, handle: ActorHandle, hunt: HuntContent, tick_hz: u32) -> bool {
        let stood = self.mobs.sample_mut(handle).stood(self.ran);
        stood < duration_ticks(hunt.stuck_s, tick_hz) || stood.is_multiple_of(duration_ticks(JUMP_AGAIN_S, tick_hz))
    }

    /// The state of the hunter `handle` after its step, its sample kept up with it: it has one only while it is
    /// trying to get on, so that it is stuck no sooner than `stuck_s` after it set off. One under or over its place
    /// but not at it is still trying, and is so only for as long as it is stuck. The sample also starts anew with a
    /// new target, when a step to a door begins, and on a change of tier (`walk_reduced_mobs`).
    pub(super) fn hunter_state(
        &mut self,
        handle: ActorHandle,
        stepped: &Stepped<'_>,
        tick_hz: u32,
    ) -> (MobState, Judged) {
        let faceted = self.store.worldgen().is_faceted();
        let sample = self.mobs.sample_mut(handle);
        if stepped.reset_sample {
            *sample = Sample::NONE;
        }
        let (after, stuck_m) = (&stepped.after, stepped.hunt.stuck_m);
        let stood = if !faceted {
            sample.stood_for(&after.position, self.ran, stuck_m)
        } else if after.grounded {
            let wish = wish_direction(stepped.intent);
            sample.stood_on_ground(&after.position, wish, self.ran, stuck_m, BOUNCE_M)
        } else {
            sample.flew();
            sample.stood(self.ran)
        };
        let stuck = stood >= duration_ticks(stepped.hunt.stuck_s, tick_hz);
        let ground = FacetGround::new(&self.residency, &self.store, self.plants.as_deref(), &self.plant_removals);
        let mut facet = FacetQuery { cells: &mut self.facet_cells, ground };
        let facet = faceted.then_some(&mut facet);
        let (state, judged) = state_of_with(stepped, stuck, &self.residency, facet);
        let trying = match state {
            MobState::Blocked | MobState::StuckUnobstructed | MobState::OnItsWay => true,
            MobState::UnderOrOver => !across(&stepped.after.position, &stepped.place, stepped.hunt.arrive_m),
            // A tick in the air says nothing about getting on, on facets.
            MobState::InAir => faceted,
            _ => false,
        };
        if !trying {
            *sample = Sample::NONE;
        }
        (state, judged)
    }

    /// Keeps what stands in the way of the hunter `handle`, where it is blocked and the tick is one on which the
    /// stages' log takes obstructions.
    pub(super) fn note_obstructions(
        &mut self,
        shared: &Shared,
        tick: u64,
        handle: ActorHandle,
        state: MobState,
        stepped: &Stepped<'_>,
        stops: Stops,
    ) {
        if state == MobState::Blocked
            && tick.is_multiple_of(OBSTRUCTIONS_EVERY)
            && let Some(recording) = self.laps.recording()
        {
            let body = stepped.after.position;
            let ground = FacetGround::new(&self.residency, &self.store, self.plants.as_deref(), &self.plant_removals);
            let mut facet = FacetQuery { cells: &mut self.facet_cells, ground };
            let facet = self.store.worldgen().is_faceted().then_some(&mut facet);
            obstructions(stepped, stops, &self.residency, facet, |voxel| {
                shared.stats.keep_obstruction(recording, Obstruction { tick, mob: handle, voxel, body });
            });
        }
    }

    /// Counts where the mob `handle` stands on this tick. `stepped` is its state where the full tier stepped it as
    /// a hunter.
    pub(super) fn count_state(&mut self, handle: ActorHandle, stepped: Option<MobState>) {
        let Some(mob) = self.mobs.get(handle) else { return };
        let state = if mob.target().is_none() {
            MobState::WithoutTarget
        } else if mob.tier != Tier::Full {
            MobState::Far
        } else {
            // One whose eye is out of the world takes no step, and keeps after its target.
            stepped.unwrap_or(MobState::OnItsWay)
        };
        self.states.count(state);
    }
}

/// Each axis a hunter is stopped on, x before z, as where its body would be a voxel on along it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stops([Option<(usize, MorkPosition)>; 2]);

impl Stops {
    pub(super) fn iter(self) -> impl Iterator<Item = (usize, MorkPosition)> {
        self.0.into_iter().flatten()
    }
}

/// What judging a hunter's state found before it, for its strike and the obstructions' log to go by.
#[derive(Clone, Copy, Debug)]
pub(super) struct Judged {
    pub(super) plant_ahead: PlantAhead,
    pub(super) stops: Stops,
}

#[cfg(test)]
impl Judged {
    /// What a test gets that asks for a strike without judging a state first: the axes the step halted on.
    pub(super) fn halted(stepped: &Stepped<'_>) -> Self {
        Self { plant_ahead: PlantAhead::Unchecked, stops: stopped_towards(stepped) }
    }
}

/// The first of the states that fits.
#[cfg(test)]
fn state_of(stepped: &Stepped<'_>, stuck: bool, ground: &Residency) -> MobState {
    state_of_with(stepped, stuck, ground, None).0
}

pub(super) fn state_of_with(
    stepped: &Stepped<'_>,
    stuck: bool,
    ground: &Residency,
    mut facet: Option<&mut FacetQuery<'_>>,
) -> (MobState, Judged) {
    let Stepped { habitus, hunt, after, place, in_sight, held, blocked_plant, .. } = *stepped;
    let mut stops = stopped_towards(stepped);
    let unchecked = Judged { plant_ahead: PlantAhead::Unchecked, stops };
    if !after.grounded {
        return (MobState::InAir, unchecked);
    }
    let faceted = facet.is_some();
    let obstructed_at_reach = at_reach(stepped).then(|| {
        blocked_plant
            .is_some_and(|id| facet.as_deref().is_some_and(|f| plant_lies_toward_place(id, stepped, &f.ground)))
            || in_line(habitus, &after, &place, ground, faceted).is_some()
            || facet.as_deref().is_some_and(|f| in_line_plant(habitus, &after, &place, &f.ground))
            || ahead(stepped, stops, ground, facet.as_deref_mut())
    });
    // Over an open way down it has not arrived: the question its walk asks.
    let open = over_an_open_way_down(habitus, hunt.arrive_m, &after.position, &place, ground, facet.as_deref_mut());
    // One a block in its body holds cannot move at all, and hits that block with no wait.
    if !open
        && at_under_or_over(habitus, hunt.arrive_m, &after.position, &place)
        && (held || obstructed_at_reach != Some(false))
    {
        return (MobState::UnderOrOver, unchecked);
    }
    if open && held {
        return (MobState::Blocked, unchecked);
    }
    if obstructed_at_reach == Some(false) {
        return (MobState::AtPlayer, unchecked);
    }
    if !open && !in_sight && across(&after.position, &place, hunt.arrive_m) {
        return (MobState::AtEmptyPlace, unchecked);
    }
    let mut plant_ahead = PlantAhead::Unchecked;
    let state = if !stuck {
        MobState::OnItsWay
    } else if held
        || blocked_plant.is_some()
        || obstructed_at_reach.unwrap_or_else(|| {
            ahead(stepped, stops, ground, facet.as_deref_mut()) || {
                let found = facet.as_deref_mut().and_then(|f| plant_ahead_toward_place(f, stepped));
                plant_ahead = PlantAhead::Known(found);
                found.is_some()
            }
        })
    {
        MobState::Blocked
    } else if near_under_or_over(habitus, &after.position, &place)
        && lies_between(habitus, &after.position, &place, ground, facet.as_deref_mut())
    {
        MobState::UnderOrOver
    } else if let Some(met) = facet.and_then(|f| slid_along(f, stepped)) {
        stops = met;
        MobState::Blocked
    } else {
        MobState::StuckUnobstructed
    };
    (state, Judged { plant_ahead, stops })
}

/// Calls `each` with what lies between a body of `habitus` at `at` and `place`: the blocks that body, set at the
/// place across, would meet in the first layer it cannot pass there. For a place below that is the layer it rests on,
/// and for one above the first from its head up, no higher than the place, of which the blocks within its reach of the
/// top of its head, and none where a lower block is over the middle of its head. Asked for a whole body where the
/// player stood, so that nothing is dug where the way is open, and that a pack goes on until a hole lets one through.
pub(super) fn between(
    habitus: &MorkHabitus,
    at: &MorkPosition,
    place: &MorkPosition,
    ground: &Residency,
    facet: Option<&mut FacetQuery<'_>>,
    mut each: impl FnMut([i32; 3]),
) {
    let [dx, dy, dz] = at.to(place);
    let Some(there) = at.moved([dx, 0.0, dz]) else { return };
    if let Some(facet) = facet {
        between_faceted(facet.cells, habitus, at, &there, dy, ground, each);
        return;
    }
    let held = Held(ground);
    if dy <= 0.0 {
        bearing_voxels(habitus, &there, &held, each);
        return;
    }
    let Some(crown) = at.moved([0.0, habitus.height - SKIN, 0.0]) else { return };
    let [x, top, z] = crown.voxel();
    let rise = habitus.reach.min(dy - habitus.height);
    overhead_voxels(habitus, &there, rise, &held, |voxel| {
        let [cx, cy, cz] = at.to(&MorkPosition::of_voxel_centre(voxel));
        let apart = [cx, cy - habitus.height, cz].map(|metres| (metres.abs() - VOXEL_METRES / 2.0).max(0.0));
        let in_reach = apart.map(|metres| metres * metres).iter().sum::<f32>() <= habitus.reach * habitus.reach;
        if in_reach && !(top + 1..voxel[1]).any(|y| held.solid([x, y, z])) {
            each(voxel);
        }
    });
}

fn is_ladder_run_top(ground: &Residency, at: VoxelPos) -> bool {
    let Some(facing) = ground.ladder([at.x, at.y, at.z]) else {
        return false;
    };
    ground.ladder([at.x, at.y.wrapping_add(1), at.z]) != Some(facing)
}

fn between_faceted_below(
    cells: &mut facets::Cells,
    origin: [i32; 3],
    body: Aabb,
    ground: &Residency,
    mut each: impl FnMut([i32; 3]),
) {
    let below_slab = Aabb {
        low: [body.low[0], body.low[1] - BEARING_PROBE, body.low[2]],
        high: [body.high[0], body.low[1], body.high[2]],
    };
    let mut any = false;
    each_overlapping_faceted(cells, origin, below_slab, ground, true, |v| {
        any = true;
        each([v.x, v.y, v.z]);
    });
    // Check ladder run tops right under the feet, matching `bearing_voxels`.
    let low = below_slab.low.map(|c| c.div_euclid(VOXEL));
    let high = below_slab.high.map(|c| (c - 1).div_euclid(VOXEL));
    for vy in low[1]..=high[1] {
        let top_y = (vy + 1) * VOXEL;
        if top_y < below_slab.low[1] || top_y > body.low[1] {
            continue;
        }
        for vz in low[2]..=high[2] {
            for vx in low[0]..=high[0] {
                let world_v = world_voxel(origin, [vx, vy, vz]);
                if ground.chunk_ground(world_v.chunk()).is_some() && is_ladder_run_top(ground, world_v) {
                    any = true;
                    each([world_v.x, world_v.y, world_v.z]);
                }
            }
        }
    }
    if !any {
        // A thin natural sliver sealing a dug tunnel can sit right at `body.low[1]..body.low[1] + BEARING_PROBE`.
        let at_feet_slab = Aabb {
            low: [body.low[0], body.low[1], body.low[2]],
            high: [body.high[0], body.low[1] + BEARING_PROBE, body.high[2]],
        };
        each_overlapping_faceted(cells, origin, at_feet_slab, ground, true, |v| {
            each([v.x, v.y, v.z]);
        });
    }
}

fn between_faceted_above(
    cells: &mut facets::Cells,
    habitus: &MorkHabitus,
    at: &MorkPosition,
    there: &MorkPosition,
    dy: f32,
    ground: &Residency,
    mut each: impl FnMut([i32; 3]),
) {
    let origin = there.chunk;
    let body = BodyBox::new(habitus.radius, habitus.height).at(feet_of(there));
    let rise = habitus.reach.min(dy - habitus.height);
    if rise <= 0.0 {
        return;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let rise_u = (rise * METRE as f32).round() as i32;
    if rise_u <= 0 {
        return;
    }
    let head_y = body.high[1];
    let search = Aabb { low: [body.low[0], head_y, body.low[2]], high: [body.high[0], head_y + rise_u, body.high[2]] };
    if cells.gather(ground, ChunkPos::new(origin[0], origin[1], origin[2]), &search).is_err() {
        return;
    }
    let low_x = search.low[0].div_euclid(VOXEL);
    let high_x = (search.high[0] - 1).div_euclid(VOXEL);
    let low_z = search.low[2].div_euclid(VOXEL);
    let high_z = (search.high[2] - 1).div_euclid(VOXEL);
    let low_y = search.low[1].div_euclid(VOXEL);
    let high_y = (search.high[1] - 1).div_euclid(VOXEL);
    let crown = at.moved([0.0, habitus.height, 0.0]);
    for vy in low_y..=high_y {
        let mut found_layer = false;
        for vz in low_z..=high_z {
            for vx in low_x..=high_x {
                let world_v = world_voxel(origin, [vx, vy, vz]);
                if ground.chunk_ground(world_v.chunk()).is_none() {
                    continue;
                }
                let clip = Aabb {
                    low: [search.low[0].max(vx * VOXEL), search.low[1].max(vy * VOXEL), search.low[2].max(vz * VOXEL)],
                    high: [
                        search.high[0].min((vx + 1) * VOXEL),
                        search.high[1].min((vy + 1) * VOXEL),
                        search.high[2].min((vz + 1) * VOXEL),
                    ],
                };
                if !cells.overlaps_ground(&clip) {
                    continue;
                }
                found_layer = true;
                let resolved = resolve_facet_voxel(ground, world_v);
                let voxel = [resolved.x, resolved.y, resolved.z];
                let [cx, cy, cz] = at.to(&MorkPosition::of_voxel_centre(voxel));
                let apart = [cx, cy - habitus.height, cz].map(|metres| (metres.abs() - VOXEL_METRES / 2.0).max(0.0));
                let in_reach = apart.map(|metres| metres * metres).iter().sum::<f32>() <= habitus.reach * habitus.reach;
                if !in_reach {
                    continue;
                }
                let gap = cy - VOXEL_METRES / 2.0 - habitus.height;
                let blocked_over_head = gap > 0.0
                    && crown.is_some_and(|from| match facets::ray::cast(&from, [0, i16::MAX, 0], gap, ground) {
                        facets::ray::Cast::Hit(hit) => resolve_facet_voxel(ground, hit.voxel) != resolved,
                        facets::ray::Cast::Miss | facets::ray::Cast::Unheld(_) => false,
                    });
                if !blocked_over_head {
                    each(voxel);
                }
            }
        }
        if found_layer {
            return;
        }
    }
}

fn between_faceted(
    cells: &mut facets::Cells,
    habitus: &MorkHabitus,
    at: &MorkPosition,
    there: &MorkPosition,
    dy: f32,
    ground: &Residency,
    each: impl FnMut([i32; 3]),
) {
    if dy <= 0.0 {
        let body = BodyBox::new(habitus.radius, habitus.height).at(feet_of(there));
        between_faceted_below(cells, there.chunk, body, ground, each);
    } else {
        between_faceted_above(cells, habitus, at, there, dy, ground, each);
    }
}

#[allow(clippy::cast_possible_truncation, reason = "chunk-local metre offsets fit i64")]
fn world_pos_units(position: &MorkPosition) -> [i64; 3] {
    let chunk_u = i64::from(CHUNK_UNITS);
    let metre_u = f64::from(METRE);
    [
        i64::from(position.chunk[0]) * chunk_u + (f64::from(position.offset[0]) * metre_u).round() as i64,
        i64::from(position.chunk[1]) * chunk_u + (f64::from(position.offset[1]) * metre_u).round() as i64,
        i64::from(position.chunk[2]) * chunk_u + (f64::from(position.offset[2]) * metre_u).round() as i64,
    ]
}

/// Calls `each` with every standing plant that lies under the hunter's feet (`dy <= 0`), overhead
/// within reach (`dy > 0`), or under the target's feet (rock or tree, within the hunter's reach,
/// defeating boulder and tree perches, `DESIGN-obstacles.md` H5/B2).
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, reason = "plant distances fit f64 and i32")]
pub(super) fn plants_between_faceted(
    facet: &mut FacetQuery<'_>,
    habitus: &MorkHabitus,
    at: &MorkPosition,
    place: &MorkPosition,
    mut each: impl FnMut(PlantId),
) {
    let Some(rules) = facet.ground.rules else {
        return;
    };
    let [dx, dy, dz] = at.to(place);
    let body_box = BodyBox::new(habitus.radius, habitus.height);
    if dy <= 0.0 {
        let Some(there) = at.moved([dx, 0.0, dz]) else { return };
        let origin = ChunkPos::new(there.chunk[0], there.chunk[1], there.chunk[2]);
        let body = body_box.at(feet_of(&there));
        let slab = Aabb {
            low: [body.low[0], body.low[1] - BEARING_PROBE, body.low[2]],
            high: [body.high[0], body.low[1], body.high[2]],
        };
        if facet.cells.gather(&facet.ground, origin, &slab).is_ok() {
            facet.cells.overlapping_plants(&slab, body_box.radius, each);
        }
        return;
    }

    // Target is above the hunter: check overhead plants in reach...
    if let Some(there) = at.moved([dx, 0.0, dz]) {
        let rise = habitus.reach.min(dy - habitus.height);
        if rise > 0.0 {
            let rise_u = (rise * METRE as f32).round() as i32;
            if rise_u > 0 {
                let origin = ChunkPos::new(there.chunk[0], there.chunk[1], there.chunk[2]);
                let body = body_box.at(feet_of(&there));
                let slab = Aabb {
                    low: [body.low[0], body.high[1], body.low[2]],
                    high: [body.high[0], body.high[1] + rise_u, body.high[2]],
                };
                if facet.cells.gather(&facet.ground, origin, &slab).is_ok() {
                    facet.cells.overlapping_plants(&slab, body_box.radius, &mut each);
                }
            }
        }
    }

    // ...and any plant supporting the target's feet (rock or tree) that the hunter can reach.
    let [at_x, at_y, at_z] = world_pos_units(at);
    let [place_x, place_y, place_z] = world_pos_units(place);
    let chunk_u = i64::from(CHUNK_UNITS);
    let search_r = i64::from(body_box.radius) + i64::from(R_PLANT_MAX);
    let cx0 = (place_x - search_r).div_euclid(chunk_u) as i32;
    let cx1 = (place_x + search_r).div_euclid(chunk_u) as i32;
    let cz0 = (place_z - search_r).div_euclid(chunk_u) as i32;
    let cz1 = (place_z + search_r).div_euclid(chunk_u) as i32;
    let inv_m = 1.0_f64 / f64::from(METRE);
    let reach = f64::from(habitus.reach);
    let head_y = at_y + i64::from(body_box.height);
    for cz in cz0..=cz1 {
        for cx in cx0..=cx1 {
            let col = ColumnPos::new(cx, cz);
            if !col.in_chunk_world() {
                continue;
            }
            let Some(col_plants) = FacetGroundTrait::plant_column(&facet.ground, col) else {
                continue;
            };
            for (id, plant) in col_plants.iter(col) {
                let kind = rules.kind(plant.kind);
                let centre = plant.centre_units();
                let radius = i64::from(kind.radius_units());
                let base_y = plant.base_y_units(kind);
                let top_y = plant.top_y_units(kind);
                if top_y < place_y - i64::from(BEARING_PROBE) || base_y > place_y {
                    continue;
                }
                let pdx = i128::from(place_x - centre[0]);
                let pdz = i128::from(place_z - centre[1]);
                let sum = i128::from(radius + i64::from(body_box.radius));
                if pdx * pdx + pdz * pdz > sum * sum {
                    continue;
                }
                let hdx = (at_x - centre[0]) as f64 * inv_m;
                let hdz = (at_z - centre[1]) as f64 * inv_m;
                let horiz = (hdx.hypot(hdz) - radius as f64 * inv_m).max(0.0);
                let vert = if top_y < at_y {
                    (at_y - top_y) as f64 * inv_m
                } else if base_y > head_y {
                    (base_y - head_y) as f64 * inv_m
                } else {
                    0.0
                };
                if horiz * horiz + vert * vert <= reach * reach {
                    each(id);
                }
            }
        }
    }
}

/// Whether a standing plant lies below the feet, overhead within reach, or supporting an elevated
/// target's feet between `at` and `place` on faceted ground.
fn plant_between_faceted(
    facet: &mut FacetQuery<'_>,
    habitus: &MorkHabitus,
    at: &MorkPosition,
    place: &MorkPosition,
) -> bool {
    let mut any = false;
    plants_between_faceted(facet, habitus, at, place, |_| any = true);
    any
}

/// Whether anything (block or standing plant) lies `between`.
fn lies_between(
    habitus: &MorkHabitus,
    at: &MorkPosition,
    place: &MorkPosition,
    ground: &Residency,
    mut facet: Option<&mut FacetQuery<'_>>,
) -> bool {
    let mut any = false;
    between(habitus, at, place, ground, facet.as_deref_mut(), |_| any = true);
    any || facet.is_some_and(|f| plant_between_faceted(f, habitus, at, place))
}

/// The held ground alone: what is not held stops an actor, and is no floor or ceiling to dig through.
struct Held<'a>(&'a Residency);

impl Solids for Held<'_> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        let [x, y, z] = voxel;
        self.0.voxel(VoxelPos::new(x, y, z)).is_some() && self.0.solid(voxel)
    }
}

impl Ladders for Held<'_> {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.0.ladder(voxel)
    }
}

/// Whether a body at `at` is within `arrive_m` of `place` across, as near as its kind walks to.
fn across(at: &MorkPosition, place: &MorkPosition, arrive_m: f32) -> bool {
    let [dx, _, dz] = at.to(place);
    dx * dx + dz * dz <= arrive_m * arrive_m
}

/// Whether a body of `habitus` at `at` is at `place` across (within `arrive_m`) and more than its step height below
/// or above it, so that walking takes it no nearer.
fn at_under_or_over(habitus: &MorkHabitus, arrive_m: f32, at: &MorkPosition, place: &MorkPosition) -> bool {
    across(at, place, arrive_m) && at.to(place)[1].abs() > habitus.step_height
}

/// Whether a body of `habitus` at `at` is within its reach of `place` across and more than its step height below or
/// above it: near enough to it that one its pack holds there is under or over it.
fn near_under_or_over(habitus: &MorkHabitus, at: &MorkPosition, place: &MorkPosition) -> bool {
    let [dx, dy, dz] = at.to(place);
    dy.abs() > habitus.step_height && dx * dx + dz * dz <= habitus.reach * habitus.reach
}

/// Whether a body at `at` is at `place` across (within `arrive_m`) and over it by more than its step height with
/// nothing between: the way down is open, and a hunter that stood here could be left on the rim of it for good
/// (slice/bashing, section 3).
fn over_an_open_way_down(
    habitus: &MorkHabitus,
    arrive_m: f32,
    at: &MorkPosition,
    place: &MorkPosition,
    ground: &Residency,
    facet: Option<&mut FacetQuery<'_>>,
) -> bool {
    at_under_or_over(habitus, arrive_m, at, place)
        && at.to(place)[1] < 0.0
        && !lies_between(habitus, at, place, ground, facet)
}

/// Width of the braking band centred on `reach`: the greater of kinematic stopping distance `v² / (2a)` and one
/// tick's stride `v * dt`, capped at `2 * reach` so `reach` stays at the band's midpoint and distance-only braking
/// beyond `reach` gives at least half input (a straight walk's horizontal cap can be smaller, down to `1` outside
/// `arrive_m`).
fn brake_distance(habitus: &MorkHabitus, dt: f32) -> f32 {
    let stride = habitus.walk_speed * dt;
    let band = if habitus.ground_acceleration > 0.0 {
        (habitus.walk_speed * habitus.walk_speed / (2.0 * habitus.ground_acceleration)).max(stride)
    } else {
        stride
    };
    band.min(2.0 * habitus.reach)
}

/// Forward input across the braking band centred on `reach`. Walking straight when not over an open way down passes
/// `Some(horiz)` so an elevated target cannot induce horizontal hopping beneath it; a route or a hunter over an open
/// way down passes `None`, so neither is held back by a tiny horizontal offset.
#[allow(clippy::cast_possible_truncation, reason = "share is in [0, 1], so share * FULL_INPUT fits i8")]
fn braking_forward(dist: f32, horiz: Option<f32>, habitus: &MorkHabitus, dt: f32) -> i8 {
    // Content holds `reach >= VOXEL_METRES` (`core/src/content/habitus.rs`), and `brake_distance <= 2 * reach`,
    // so `inner >= 0` always; any sub-ULP band yields `+inf` clamped to `1.0`.
    let half_brake = 0.5 * brake_distance(habitus, dt);
    let inner = habitus.reach - half_brake;
    let outer = habitus.reach + half_brake;
    let share = if dist <= inner || horiz == Some(0.0) {
        0.0
    } else {
        let excess = horiz.map_or(dist - inner, |h| (dist - inner).min(h));
        (excess / (outer - inner)).min(1.0)
    };
    (share * f32::from(FULL_INPUT)).round() as i8
}

/// The straight walk of a hunter in `state` to the `place` of a player in sight: ramps `forward` across the braking
/// band centred on `reach` so a hunter near its reach slows smoothly instead of stepping between full speed and rest.
/// Only a hunter under or over its target (within `arrive_m` across and past `step_height` vertically) with the way
/// closed stands for being there; over an open way down it keeps its facing when nearly aligned and walks off without
/// the horizontal braking cap holding it at the rim. Beyond `reach` and outside `arrive_m`, a straight hunter always
/// gets at least `1` forward input so a wide braking band cannot round its approach to rest before it arrives.
pub(super) fn straight_to_seen(
    habitus: &MorkHabitus,
    arrive_m: f32,
    dt: f32,
    state: &ActorState,
    place: &MorkPosition,
    ground: &Residency,
    facet: Option<&mut FacetQuery<'_>>,
) -> MoveInput {
    let at = &state.position;
    let [dx, dy, dz] = at.to(place);
    let horiz_sq = dx * dx + dz * dz;
    let yaw = if horiz_sq > 1e-8 { yaw_from_radians(dx.atan2(dz)) } else { state.yaw };
    let open = over_an_open_way_down(habitus, arrive_m, at, place, ground, facet);
    let forward = if at_under_or_over(habitus, arrive_m, at, place) && !open {
        0
    } else {
        let horiz = horiz_sq.sqrt();
        let dist = (horiz_sq + dy * dy).sqrt();
        let forward = braking_forward(dist, (!open).then_some(horiz), habitus, dt);
        if dist > habitus.reach && !across(at, place, arrive_m) { forward.max(1) } else { forward }
    };
    MoveInput { yaw, forward, ..MoveInput::default() }
}

/// Steers a hunter in `state` toward a seen player at `place`: within `reach` it takes no route, walking straight by
/// `straight_to_seen` (which slows over a braking band on both sides of `reach`, so it need not stand yet); beyond
/// `reach`, takes `route` when one exists and caps its `forward` by the distance-only braking share so a route away
/// from beneath an overhead target still leads on at pace; otherwise walks straight by `straight_to_seen`.
#[allow(clippy::too_many_arguments)]
pub(super) fn steer_seen(
    habitus: &MorkHabitus,
    arrive_m: f32,
    dt: f32,
    state: &ActorState,
    place: &MorkPosition,
    ground: &Residency,
    facet: Option<&mut FacetQuery<'_>>,
    route: impl FnOnce() -> Option<MoveInput>,
) -> MoveInput {
    let [dx, dy, dz] = state.position.to(place);
    let dist_sq = dx * dx + dy * dy + dz * dz;
    if dist_sq > habitus.reach * habitus.reach
        && let Some(via) = route()
    {
        let cap = braking_forward(dist_sq.sqrt(), None, habitus, dt);
        return MoveInput { forward: via.forward.min(cap), ..via };
    }
    straight_to_seen(habitus, arrive_m, dt, state, place, ground, facet)
}

/// The straight walk of a hunter in `state` to the `place` it remembers, where it arrives within `arrive_m`. Over an
/// open way down to it, it walks on to the place itself.
pub(super) fn straight_to_remembered(
    habitus: &MorkHabitus,
    arrive_m: f32,
    state: &ActorState,
    place: &MorkPosition,
    ground: &Residency,
    facet: Option<&mut FacetQuery<'_>>,
) -> MoveInput {
    let stop =
        if over_an_open_way_down(habitus, arrive_m, &state.position, place, ground, facet) { 0.0 } else { arrive_m };
    steer_towards(&state.position, place, stop, state.yaw)
}

/// Whether the hunter is within reach of the remembered place of a player in sight.
pub(super) fn at_reach(stepped: &Stepped<'_>) -> bool {
    let [dx, dy, dz] = stepped.after.position.to(&stepped.place);
    stepped.in_sight && dx * dx + dy * dy + dz * dz <= stepped.habitus.reach * stepped.habitus.reach
}

/// Ray from the middle of the body in `state` to the same height over `place`, in `facets::ray`
/// direction units and metres.
fn body_line_ray(
    habitus: &MorkHabitus,
    state: &ActorState,
    place: &MorkPosition,
) -> Option<(MorkPosition, [i16; 3], f32)> {
    let from = state.position.moved([0.0, habitus.height / 2.0, 0.0])?;
    let by = state.position.to(place);
    let dist = (by[0] * by[0] + by[1] * by[1] + by[2] * by[2]).sqrt();
    let (dir, reach) = if dist > 0.0 && dist.is_finite() {
        let max_abs = by[0].abs().max(by[1].abs()).max(by[2].abs());
        let scale = f32::from(i16::MAX) / max_abs;
        #[allow(clippy::cast_possible_truncation)]
        let dir = by.map(|c| (c * scale).round() as i16);
        (dir, dist)
    } else {
        ([1, 0, 0], 0.0)
    };
    Some((from, dir, reach))
}

/// The first solid block on the line from the middle of the body in `state` to the same height over `place`.
pub(super) fn in_line(
    habitus: &MorkHabitus,
    state: &ActorState,
    place: &MorkPosition,
    ground: &Residency,
    faceted: bool,
) -> Option<VoxelPos> {
    in_line_with_distance(habitus, state, place, ground, faceted).map(|(voxel, _)| voxel)
}

/// First solid block on the line from the middle of the body in `state` to the same height over
/// `place`, together with its distance along the line on faceted ground (`0.0` on plain voxels).
pub(super) fn in_line_with_distance(
    habitus: &MorkHabitus,
    state: &ActorState,
    place: &MorkPosition,
    ground: &Residency,
    faceted: bool,
) -> Option<(VoxelPos, f32)> {
    if faceted {
        let (from, dir, reach) = body_line_ray(habitus, state, place)?;
        return match facets::ray::cast(&from, dir, reach, ground) {
            facets::ray::Cast::Hit(hit) => Some((resolve_facet_voxel(ground, hit.voxel), hit.distance)),
            facets::ray::Cast::Unheld(at) => Some((at, reach)),
            facets::ray::Cast::Miss => None,
        };
    }
    #[allow(clippy::cast_precision_loss)] // a few voxels to a metre
    let per_metre = VOXELS_PER_METRE as f32;
    let [x, y, z] = state.position.offset;
    let from = [x, y + habitus.height / 2.0, z].map(|metres| metres * per_metre);
    let by = state.position.to(place);
    let to = std::array::from_fn(|axis| from[axis] + by[axis] * per_metre);
    let [x, y, z] = state.position.chunk;
    let mut first = None;
    line_of_sight_clear(ChunkPos::new(x, y, z), from, to, |voxel| {
        let solid = ground.solid([voxel.x, voxel.y, voxel.z]);
        if solid {
            first.get_or_insert(voxel);
        }
        solid
    });
    first.map(|voxel| (voxel, 0.0))
}

/// First standing plant hit on the line from the middle of the body in `state` to the same height
/// over `place`, with its distance along the line.
pub(super) fn in_line_plant_hit(
    habitus: &MorkHabitus,
    state: &ActorState,
    place: &MorkPosition,
    ground: &FacetGround<'_>,
) -> Option<(PlantId, f32)> {
    ground.rules?;
    let (from, dir, reach) = body_line_ray(habitus, state, place)?;
    match facets::ray::cast_plants(&from, dir, reach, ground) {
        facets::ray::PlantCast::Hit(hit) => Some((hit.id, hit.distance)),
        facets::ray::PlantCast::Miss | facets::ray::PlantCast::Unheld(_) => None,
    }
}

/// Whether a standing plant lies on the line from the middle of the body in `state` to the same
/// height over `place`.
pub(super) fn in_line_plant(
    habitus: &MorkHabitus,
    state: &ActorState,
    place: &MorkPosition,
    ground: &FacetGround<'_>,
) -> bool {
    in_line_plant_hit(habitus, state, place, ground).is_some()
}

/// Whether standing plant `id` is still present, within the hunter's reach, and lies in the
/// horizontal cone with cosine at least `min_cos` toward `stepped.place` (`dot > 0`).
#[allow(clippy::cast_precision_loss, reason = "chunk-local distances fit f64 cleanly")]
fn plant_toward_place(id: PlantId, stepped: &Stepped<'_>, ground: &FacetGround<'_>, min_cos: f64) -> bool {
    let Some(rules) = ground.rules else {
        return false;
    };
    let Some(col) = FacetGroundTrait::plant_column(ground, id.column) else {
        return false;
    };
    let Some((_, plant)) = col.iter(id.column).find(|&(found, _)| found == id) else {
        return false;
    };
    let kind = rules.kind(plant.kind);
    let [at_x, at_y, at_z] = world_pos_units(&stepped.after.position);
    let body_box = BodyBox::new(stepped.habitus.radius, stepped.habitus.height);
    let head_y = at_y + i64::from(body_box.height);
    let centre = plant.centre_units();
    let radius = i64::from(kind.radius_units());
    let base_y = plant.base_y_units(kind);
    let top_y = plant.top_y_units(kind);
    let inv_m = 1.0_f64 / f64::from(METRE);
    let px = (centre[0] - at_x) as f64 * inv_m;
    let pz = (centre[1] - at_z) as f64 * inv_m;
    let d_plant = px.hypot(pz);
    let horiz = (d_plant - radius as f64 * inv_m).max(0.0);
    let vert = if top_y < at_y {
        (at_y - top_y) as f64 * inv_m
    } else if base_y > head_y {
        (base_y - head_y) as f64 * inv_m
    } else {
        0.0
    };
    let reach = f64::from(stepped.habitus.reach);
    if horiz * horiz + vert * vert > reach * reach {
        return false;
    }
    let toward = stepped.after.position.to(&stepped.place);
    let (tx, tz) = (f64::from(toward[0]), f64::from(toward[2]));
    let d_place = tx.hypot(tz);
    if d_place <= 0.0 {
        return false;
    }
    if d_plant == 0.0 {
        return true;
    }
    let dot = px * tx + pz * tz;
    dot > 0.0 && dot >= min_cos * d_plant * d_place
}

/// Whether standing plant `id` is still present, within the hunter's reach, and lies within 60 deg
/// of the way toward `stepped.place` across (`DESIGN-obstacles.md`).
pub(super) fn plant_lies_toward_place(id: PlantId, stepped: &Stepped<'_>, ground: &FacetGround<'_>) -> bool {
    plant_toward_place(id, stepped, ground, 0.5)
}

/// Whether standing plant `id` is still present, within the hunter's reach, and lies forward of
/// `stepped.after` toward `stepped.place` at all (`dot > 0`): fallback when no block or 60 deg
/// plant target was found (e.g. a boulder beside a wall's end with a narrow gap).
pub(super) fn plant_lies_forward(id: PlantId, stepped: &Stepped<'_>, ground: &FacetGround<'_>) -> bool {
    plant_toward_place(id, stepped, ground, 0.0)
}

/// Checks the cached plant columns overlapping a 1-voxel horizontal probe box around the hunter
/// without deriving cold squares. Returns `false` only when every overlapping in-world column is
/// cached and holds no standing plant intersecting the probe box, preserving the exact answer.
fn any_plant_near_probe(stepped: &Stepped<'_>, ground: &FacetGround<'_>, limit: facets::Limit) -> bool {
    let Some(rules) = ground.rules else {
        return false;
    };
    let origin = stepped.after.position.chunk;
    let body = BodyBox::new(stepped.habitus.radius, stepped.habitus.height).at(feet_of(&stepped.after.position));
    let horiz_pad = VOXEL + WALL_SLAB_DEPTH;
    let max_lift = limit.rise(VOXEL) + VOXEL / 4;
    let bound_low = [
        i64::from(body.low[0]) - i64::from(horiz_pad),
        i64::from(body.low[1]) - i64::from(VOXEL / 4),
        i64::from(body.low[2]) - i64::from(horiz_pad),
    ];
    let bound_high = [
        i64::from(body.high[0]) + i64::from(horiz_pad),
        i64::from(body.high[1]) + i64::from(max_lift) + i64::from(VOXEL / 4),
        i64::from(body.high[2]) + i64::from(horiz_pad),
    ];
    let chunk_u = i64::from(CHUNK_UNITS);
    let r_max = i64::from(R_PLANT_MAX);
    let x_first = (bound_low[0] - r_max).div_euclid(chunk_u);
    let x_last = (bound_high[0] + r_max - 1).div_euclid(chunk_u);
    let z_first = (bound_low[2] - r_max).div_euclid(chunk_u);
    let z_last = (bound_high[2] + r_max - 1).div_euclid(chunk_u);
    let ox = i64::from(origin[0]) * chunk_u;
    let oy = i64::from(origin[1]) * chunk_u;
    let oz = i64::from(origin[2]) * chunk_u;
    for cz in z_first..=z_last {
        for cx in x_first..=x_last {
            let (Ok(x), Ok(z)) = (i32::try_from(cx), i32::try_from(cz)) else {
                return true;
            };
            let (Some(wx), Some(wz)) = (origin[0].checked_add(x), origin[2].checked_add(z)) else {
                return true;
            };
            let col = ColumnPos::new(wx, wz);
            if !col.in_chunk_world() {
                continue;
            }
            let Some(col_plants) = ground.cached_plant_column(col) else {
                return true;
            };
            for (_, plant) in col_plants.iter(col) {
                let kind = rules.kind(plant.kind);
                let radius64 = i64::from(kind.radius_units());
                let [px, pz] = plant.centre_units();
                let rx = px - ox;
                let rz = pz - oz;
                if rx + radius64 <= bound_low[0]
                    || rx - radius64 >= bound_high[0]
                    || rz + radius64 <= bound_low[2]
                    || rz - radius64 >= bound_high[2]
                {
                    continue;
                }
                let base_y64 = plant.base_y_units(kind) - oy;
                let top_y64 = plant.top_y_units(kind) - oy;
                if top_y64 > bound_low[1] && base_y64 < bound_high[1] {
                    return true;
                }
            }
        }
    }
    false
}

/// Probes up to one voxel toward `stepped.place` along its dominant horizontal axis (and secondary
/// axis when diagonal) for a standing plant in the hunter's way, so pack push that momentarily
/// breaks contact with a trunk ahead does not prevent landing a swing on it.
pub(super) fn plant_ahead_toward_place(facet: &mut FacetQuery<'_>, stepped: &Stepped<'_>) -> Option<PlantId> {
    if !any_plant_near_probe(stepped, &facet.ground, facet.cells.limit()) {
        return None;
    }
    let toward = stepped.after.position.to(&stepped.place);
    let (tx, tz) = (toward[0], toward[2]);
    let d_place = tx.hypot(tz);
    if d_place <= 0.0 {
        return None;
    }
    let primary = if tx.abs() >= tz.abs() { 0 } else { 2 };
    let secondary = 2 - primary;
    let axes = [primary, secondary];
    for (idx, axis) in axes.into_iter().enumerate() {
        if idx == 1 && toward[axis].abs() < 0.5 * d_place {
            continue;
        }
        let sign = if toward[axis] >= 0.0 { 1 } else { -1 };
        #[cfg(test)]
        PLANT_AHEAD_PROBES.with(|count| count.set(count.get() + 1));
        if let WallProbe::Blocked { plant: Some(id), .. } =
            probe_ahead_faceted(facet, stepped.habitus, &stepped.after.position, axis, sign * VOXEL)
            && plant_lies_toward_place(id, stepped, &facet.ground)
        {
            return Some(id);
        }
    }
    None
}

/// Calls `each` with every standing plant whose solid cylinder overlaps a body of `habitus` at
/// `there` on faceted ground.
pub(super) fn plants_in(
    habitus: &MorkHabitus,
    there: &MorkPosition,
    facet: &mut FacetQuery<'_>,
    each: impl FnMut(PlantId),
) {
    if facet.ground.rules.is_none() {
        return;
    }
    let body_box = BodyBox::new(habitus.radius, habitus.height);
    let body = body_box.at(feet_of(there));
    let origin = ChunkPos::new(there.chunk[0], there.chunk[1], there.chunk[2]);
    if facet.cells.gather(&facet.ground, origin, &body).is_ok() {
        facet.cells.overlapping_plants(&body, body_box.radius, each);
    }
}

/// The axes on which a step from `before` to `after` got less than half the way the velocity it `tried` would have
/// taken it in `step_s`. A walk turned along a face keeps its speed, so only the places say this.
pub(super) fn short_of(before: &MorkPosition, after: &MorkPosition, tried: [f32; 3], step_s: f32) -> [bool; 3] {
    let got = before.to(after);
    std::array::from_fn(|axis| got[axis] * tried[axis].signum() < 0.5 * tried[axis].abs() * step_s)
}

/// Each axis of the step's wish that `stops` the body, asked with the way of the wish along it.
fn towards_wish(stepped: &Stepped<'_>, mut stops: impl FnMut(usize, f32, &MorkPosition) -> bool) -> Stops {
    let [wish_x, wish_z] = wish_direction(stepped.intent);
    Stops([(0, wish_x), (2, wish_z)].map(|(axis, wish)| {
        let mut by = [0.0; 3];
        by[axis] = VOXEL_METRES.copysign(wish);
        let there = stepped.after.position.moved(by)?;
        stops(axis, wish, &there).then_some((axis, there))
    }))
}

/// What stops the body within a voxel along `axis`, the way `there` lies, on faceted ground.
pub(super) fn probe_towards(
    facet: &mut FacetQuery<'_>,
    stepped: &Stepped<'_>,
    axis: usize,
    there: &MorkPosition,
) -> (i32, WallProbe) {
    let sign = if stepped.after.position.to(there)[axis] >= 0.0 { 1 } else { -1 };
    (sign, probe_ahead_faceted(facet, stepped.habitus, &stepped.after.position, axis, sign * VOXEL))
}

/// Each axis the step was stopped on, and where the body would be a voxel on along it: one where the speed it tried
/// goes along its wish and it ended the tick with none. A body that slows from, or still moves at, a speed against
/// its wish has not been stopped on the way it wishes to go.
fn stopped_towards(stepped: &Stepped<'_>) -> Stops {
    towards_wish(stepped, |axis, wish, _| stepped.tried[axis] * wish > 0.0 && stepped.after.velocity[axis] == 0.0)
}

/// The axes of its wish along which the step fell short and ground or a plant stops a hunter on facets within a
/// voxel, halted or not, where there is one. A step turned along a face that stands across both its legs keeps its
/// speed on each, so a hunter that slides along a bank and gets nowhere is halted on neither: only one its sample
/// calls stuck is asked this way.
fn slid_along(facet: &mut FacetQuery<'_>, stepped: &Stepped<'_>) -> Option<Stops> {
    let met = towards_wish(stepped, |axis, wish, there| {
        wish != 0.0
            && stepped.short[axis]
            && matches!(probe_towards(facet, stepped, axis, there).1, WallProbe::Blocked { .. })
    });
    met.iter().next().is_some().then_some(met)
}

/// Whether the body would enter a solid block or standing plant within a voxel along an axis of `stops`.
fn ahead(stepped: &Stepped<'_>, stops: Stops, ground: &Residency, mut facet: Option<&mut FacetQuery<'_>>) -> bool {
    stops.iter().any(|(axis, there)| match facet.as_deref_mut() {
        Some(facet) => matches!(probe_towards(facet, stepped, axis, &there).1, WallProbe::Blocked { .. }),
        None => overlaps_solid(stepped.habitus, &there, ground),
    })
}

/// The ground, telling `each` of the solid blocks asked about and answering that there is none, so that a probe
/// goes on to all of them.
struct Noting<'a, F> {
    ground: &'a Residency,
    each: RefCell<F>,
}

/// Calls `each` with the solid blocks the body of `habitus` overlaps at `there`, a block perhaps more than once.
pub(super) fn solids_in(
    habitus: &MorkHabitus,
    there: &MorkPosition,
    ground: &Residency,
    facet: Option<&mut FacetQuery<'_>>,
    each: impl FnMut(VoxelPos),
) {
    if let Some(facet) = facet {
        let body = BodyBox::new(habitus.radius, habitus.height).at(feet_of(there));
        each_overlapping_faceted(facet.cells, there.chunk, body, ground, false, each);
        return;
    }
    overlaps_solid(habitus, there, &Noting { ground, each: RefCell::new(each) });
}

impl<F: FnMut(VoxelPos)> Solids for Noting<'_, F> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        if self.ground.solid(voxel) {
            let [x, y, z] = voxel;
            (self.each.borrow_mut())(VoxelPos::new(x, y, z));
        }
        false
    }
}

/// Calls `each` with the blocks of a hunter's obstruction, a block perhaps more than once.
fn obstructions(
    stepped: &Stepped<'_>,
    stops: Stops,
    ground: &Residency,
    mut facet: Option<&mut FacetQuery<'_>>,
    mut each: impl FnMut(VoxelPos),
) {
    let faceted = facet.is_some();
    if stepped.held {
        solids_in(stepped.habitus, &stepped.after.position, ground, facet.as_deref_mut(), &mut each);
    }
    for (axis, there) in stops.iter() {
        if let Some(facet) = facet.as_deref_mut() {
            let (sign, probe) = probe_towards(facet, stepped, axis, &there);
            wall_solids_from_probe(facet.cells, probe, axis, sign, stepped.habitus, ground, &mut each);
        } else {
            solids_in(stepped.habitus, &there, ground, None, &mut each);
        }
    }
    if at_reach(stepped)
        && let Some(voxel) = in_line(stepped.habitus, &stepped.after, &stepped.place, ground, faceted)
    {
        each(voxel);
    }
}
