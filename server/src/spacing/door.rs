//! The door a hunter that finds no routes steps to (D-RKBGQLEFAYO4LGIZ, D-DWQJH3EAM7R2VTTS). No route says that it
//! goes there, so it looks along the wall that stops it: at the mouth a push holds two bodies in balance, and one
//! alone stopped beside a door would stay at the wall. Once begun, a step holds on to its opening until the body is
//! through the wall, so perpendicular doors at a corner cannot turn a hunter back mid-door; once its leading edge is
//! past the wall's near face (`Span::inside_wall`), the step carries the unit world direction into the wall
//! (`Bound::lane`) so the pack's push returns, to part the bodies in the lane, without stopping it or sending it back
//! out. Each level direction remembers the farthest wall it stepped at and the opening it took there, so a hunter
//! steps to no door twice while its goal stays near. A wall with no opening, or a refused step, keeps any push.

use mork_core::actors::position::MorkPosition;
use mork_core::content::MorkHabitus;
use mork_core::movement::facets::{self, Aabb, Axis, BodyBox, Face, METRE, VOXEL};
use mork_core::movement::{
    ActorState, FULL_INPUT, MoveInput, SKIN, Solids, heading_sin_cos, overlaps_solid, wish_direction,
};
use mork_core::world::ChunkPos;
use mork_core::world::coords::{EDGE, VOXEL_METRES};

use crate::mobs::Across;

use super::{Bound, Spacing, quantised};

#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
const CHUNK_VOXELS: i32 = EDGE as i32;
/// Squared tangent of `Limit::walk()` (50 degrees) in 65536ths.
const WALK_SQ_TANGENT: i64 = 93_080;
/// Tangent of `Limit::walk()` in 65536ths, rounded down.
const WALK_TANGENT: i64 = (93_080_u64 << 16).isqrt().cast_signed();

/// What a step presses into its wall, in parts of `FULL_INPUT`: more than rounding a wish to whole parts of a facing
/// takes from any direction, so that no facing sends the walker off the wall.
const PRESS: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WallDoor {
    layer: i32,
    from: i32,
    width: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Held {
    axis: usize,
    step: i32,
    door: WallDoor,
    ticks_left: u16,
}

/// Per-mob memory of door stepping: the anchored goal, the farthest wall and opening taken in each level direction,
/// and the opening held on to, if any.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DoorStep {
    anchor: Option<Across>,
    walls: [Option<WallDoor>; 4],
    held: Option<Held>,
}

impl DoorStep {
    pub(crate) const NONE: Self = Self { anchor: None, walls: [None; 4], held: None };

    pub(crate) const fn is_holding(&self) -> bool {
        self.held.is_some()
    }

    fn slot(axis: usize, step: i32) -> usize {
        axis + usize::from(step < 0)
    }

    /// Allowed only past the farthest wall taken that way, or in that same wall strictly nearer the anchored goal in
    /// whole voxels (measured to the opening's column interval so mirrored layouts tie identically).
    fn allows(&self, axis: usize, step: i32, door: WallDoor) -> bool {
        let Some(prev) = self.walls[Self::slot(axis, step)] else { return true };
        let advance = if step > 0 { door.layer.wrapping_sub(prev.layer) } else { prev.layer.wrapping_sub(door.layer) };
        if advance != 0 {
            return advance > 0;
        }
        let Some(anchor) = self.anchor else { return true };
        let gap = |d: WallDoor| {
            let low = anchor.voxel_offset(2 - axis, d.from);
            low.max(-low.saturating_add(i32::from(d.width) - 1)).max(0)
        };
        gap(door) < gap(prev)
    }
}

/// Ground queries used by [`to_a_door`] and [`to_a_door_faceted`]; all door-selection and memory
/// rules stay shared.
trait DoorProbe {
    fn blocked_ahead(&mut self, habitus: &MorkHabitus, state: &ActorState, axis: usize, by_m: f32) -> bool;
    fn column_free(&mut self, habitus: &MorkHabitus, state: &ActorState, span: &Span, layer: i32, column: i32) -> bool;

    fn span_free(
        &mut self,
        habitus: &MorkHabitus,
        state: &ActorState,
        span: &Span,
        layer: i32,
        mut columns: std::ops::Range<i32>,
    ) -> bool {
        columns.all(|column| self.column_free(habitus, state, span, layer, column))
    }

    fn opening_free(
        &mut self,
        habitus: &MorkHabitus,
        state: &ActorState,
        span: &Span,
        face: i32,
        from: i32,
        width: i32,
    ) -> bool {
        (0..span.fits).all(|deeper| {
            (from..from + width).all(|column| self.column_free(habitus, state, span, face + span.step * deeper, column))
        })
    }

    fn way_layer_free(
        &mut self,
        habitus: &MorkHabitus,
        state: &ActorState,
        span: &Span,
        layer: i32,
        mut columns: std::ops::Range<i32>,
    ) -> bool {
        columns.all(|column| self.column_free(habitus, state, span, layer, column))
    }
}

struct VoxelDoorProbe<'a, S>(&'a S);

impl<S: Solids> DoorProbe for VoxelDoorProbe<'_, S> {
    fn blocked_ahead(&mut self, habitus: &MorkHabitus, state: &ActorState, axis: usize, by_m: f32) -> bool {
        let mut by = [0.0; 3];
        by[axis] = by_m;
        state.position.moved(by).is_some_and(|there| overlaps_solid(habitus, &there, self.0))
    }

    fn column_free(
        &mut self,
        _habitus: &MorkHabitus,
        _state: &ActorState,
        span: &Span,
        layer: i32,
        column: i32,
    ) -> bool {
        span.rows.clone().all(|up| {
            let mut voxel = [0, span.here[1] + up, 0];
            (voxel[span.axis], voxel[span.along]) =
                (span.here[span.axis].wrapping_add(layer), span.here[span.along].wrapping_add(column));
            !self.0.solid(voxel)
        })
    }
}

struct FacetDoorProbe<'a, G> {
    cells: &'a mut facets::Cells,
    ground: &'a G,
}

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn feet_of(position: &MorkPosition) -> [i32; 3] {
    position.offset.map(|metres| (metres * METRE as f32).round() as i32)
}

fn limit_holds([x, y, z]: [i32; 3]) -> bool {
    let sq = |c: i32| i64::from(c) * i64::from(c);
    y < 0 && (sq(x) + sq(z)) << 16 <= WALK_SQ_TANGENT * sq(y)
}

#[allow(clippy::cast_possible_truncation)]
fn slope_rise(dist: i32) -> i32 {
    ((i64::from(dist.abs()) * WALK_TANGENT) >> 16) as i32 + 2
}

impl<G: facets::Ground> FacetDoorProbe<'_, G> {
    /// Whether every column across `layers × columns` fits a body of `habitus` together at one
    /// common height within the walkable slope envelope (accepting flat thresholds up to
    /// `step_cap < VOXEL`, while refusing a one-block-high sill as on non-faceted ground).
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn rect_free(
        &mut self,
        habitus: &MorkHabitus,
        state: &ActorState,
        span: &Span,
        layers: std::ops::Range<i32>,
        columns: std::ops::Range<i32>,
    ) -> bool {
        if layers.is_empty() || columns.is_empty() {
            return true;
        }
        let origin = state.position.chunk;
        let feet = feet_of(&state.position);
        let tall = BodyBox::new(habitus.radius, habitus.height).height;
        let mut world_low = [span.here[0], 0, span.here[2]];
        let mut world_high = [span.here[0], 0, span.here[2]];
        world_low[span.axis] = span.here[span.axis].wrapping_add(layers.start);
        world_high[span.axis] = span.here[span.axis].wrapping_add(layers.end);
        world_low[span.along] = span.here[span.along].wrapping_add(columns.start);
        world_high[span.along] = span.here[span.along].wrapping_add(columns.end);
        let low_x = world_low[0].wrapping_sub(origin[0].wrapping_mul(CHUNK_VOXELS)) * VOXEL;
        let high_x = world_high[0].wrapping_sub(origin[0].wrapping_mul(CHUNK_VOXELS)) * VOXEL;
        let low_z = world_low[2].wrapping_sub(origin[2].wrapping_mul(CHUNK_VOXELS)) * VOXEL;
        let high_z = world_high[2].wrapping_sub(origin[2].wrapping_mul(CHUNK_VOXELS)) * VOXEL;

        let dx = i64::from((low_x - feet[0]).abs().max((high_x - feet[0]).abs()));
        let dz = i64::from((low_z - feet[2]).abs().max((high_z - feet[2]).abs()));
        let dist = i32::try_from((dx * dx + dz * dz).isqrt()).unwrap_or(i32::MAX);
        let max_rise = slope_rise(dist).min(3 * VOXEL);
        let max_drop = max_rise;
        let feet_y = feet[1];

        let bounds = Aabb {
            low: [low_x, feet_y - max_drop - VOXEL / 4, low_z],
            high: [high_x, feet_y + max_rise + tall + VOXEL / 4, high_z],
        };
        if self.cells.gather(self.ground, ChunkPos::new(origin[0], origin[1], origin[2]), &bounds).is_err() {
            return false;
        }
        let box_at = |y: i32| Aabb { low: [low_x, y, low_z], high: [high_x, y + tall, high_z] };
        if !self.cells.overlaps_box_with_plants(&box_at(feet_y)) {
            return true;
        }

        let step_cap = ((habitus.step_height * METRE as f32).round() as i32).min(VOXEL - 1);
        let slab_at = |y: i32| Aabb { low: [low_x, y, low_z], high: [high_x, y + 1, high_z] };
        let try_from = |cells: &facets::Cells, probe_y: i32, allow_above_feet: bool| -> bool {
            let slab = slab_at(probe_y);
            if cells.overlaps_box_with_plants(&slab) {
                return false;
            }
            let drop = (probe_y - (feet_y - max_drop)).max(1);
            let down = cells.sweep_down_box_with_plants(&slab, drop);
            let Some(face) = down.met else {
                return false;
            };
            let floor_y = probe_y + down.moved;
            let walkable = match face {
                Face::Facet(grows) => limit_holds(grows) && (allow_above_feet || floor_y <= feet_y),
                Face::Cube(_) | Face::Cut | Face::PlantTop => {
                    floor_y <= feet_y + if allow_above_feet { step_cap } else { 0 }
                }
                Face::PlantSide(_, _) | Face::Unread => false,
            };
            walkable && !cells.overlaps_box_with_plants(&box_at(floor_y))
        };

        // Try descending from the uphill walkable envelope first, then below a low lintel if the
        // rise envelope reaches body height, then from feet level (for a downhill doorway under a
        // lintel whose bottom sits below `feet_y + max_rise`).
        try_from(self.cells, feet_y + max_rise, true)
            || (max_rise >= tall && try_from(self.cells, feet_y + tall - 1, true))
            || try_from(self.cells, feet_y, false)
    }
}

impl<G: facets::Ground> DoorProbe for FacetDoorProbe<'_, G> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn blocked_ahead(&mut self, habitus: &MorkHabitus, state: &ActorState, axis: usize, by_m: f32) -> bool {
        let sign = if by_m >= 0.0 { 1 } else { -1 };
        let by = ((by_m.abs() * METRE as f32).round() as i32).max(1) * sign;
        let origin = state.position.chunk;
        let body_box = BodyBox::new(habitus.radius, habitus.height);
        let radius = body_box.radius;
        let body = body_box.at(feet_of(&state.position));
        let lift = slope_rise(by);
        let mut bounds = body;
        if by > 0 {
            bounds.high[axis] += by;
        } else {
            bounds.low[axis] += by;
        }
        bounds.low[1] -= VOXEL / 4;
        bounds.high[1] += lift + VOXEL / 4;
        if self.cells.gather(self.ground, ChunkPos::new(origin[0], origin[1], origin[2]), &bounds).is_err()
            || self.cells.overlaps_actor(&body, radius)
        {
            return true;
        }
        let axis_enum = if axis == 0 { Axis::X } else { Axis::Z };
        let hit = self.cells.sweep_actor(&body, radius, axis_enum, by);
        if hit.moved == by {
            return false;
        }
        let Some(Face::Facet(grows)) = hit.met else {
            return true;
        };
        if !limit_holds(grows) {
            return true;
        }
        // Climb a walkable natural slope over the short `touch` distance.
        let cur = body.moved(axis_enum, hit.moved);
        let rem = by - hit.moved;
        let need = slope_rise(rem);
        let up = self.cells.sweep_actor(&cur, radius, Axis::Y, need);
        if up.moved < need {
            return true;
        }
        let lifted = cur.moved(Axis::Y, need);
        let along = self.cells.sweep_actor(&lifted, radius, axis_enum, rem);
        if along.moved != rem {
            return true;
        }
        let moved_box = lifted.moved(axis_enum, rem);
        let down = self.cells.sweep_actor(&moved_box, radius, Axis::Y, -(need + 2));
        let rose = moved_box.low[1] + down.moved - cur.low[1];
        let bears = down.met.is_none_or(|face| match face {
            Face::Cube(_) | Face::Cut | Face::PlantTop | Face::Unread => true,
            Face::Facet(g) => limit_holds(g),
            Face::PlantSide(_, _) => false,
        });
        !(rose <= need && bears)
    }

    fn column_free(&mut self, habitus: &MorkHabitus, state: &ActorState, span: &Span, layer: i32, column: i32) -> bool {
        self.rect_free(habitus, state, span, layer..layer + 1, column..column + 1)
    }

    fn span_free(
        &mut self,
        habitus: &MorkHabitus,
        state: &ActorState,
        span: &Span,
        layer: i32,
        columns: std::ops::Range<i32>,
    ) -> bool {
        self.rect_free(habitus, state, span, layer..layer + 1, columns)
    }

    fn opening_free(
        &mut self,
        habitus: &MorkHabitus,
        state: &ActorState,
        span: &Span,
        face: i32,
        from: i32,
        width: i32,
    ) -> bool {
        let layers = if span.step > 0 { face..face + span.fits } else { face + 1 - span.fits..face + 1 };
        self.rect_free(habitus, state, span, layers, from..from + width)
    }

    fn way_layer_free(
        &mut self,
        habitus: &MorkHabitus,
        state: &ActorState,
        span: &Span,
        layer: i32,
        columns: std::ops::Range<i32>,
    ) -> bool {
        let len = columns.end.saturating_sub(columns.start);
        if len <= span.fits {
            self.rect_free(habitus, state, span, layer..layer + 1, columns)
        } else {
            (columns.start..=columns.end - span.fits)
                .all(|start| self.rect_free(habitus, state, span, layer..layer + 1, start..start + span.fits))
        }
    }
}

/// The bound move of the walker in `state` at a door, facing as `wish` has it, updating `memory`. `Bound::lane` holds
/// the unit world direction into the wall once the leading edge is past the wall's near face (`Span::inside_wall`), so
/// `moved` joins the pack's push back along the lane while the hold, memory and end stay as they are; a near-side slide
/// along the wall always has `lane: None`.
///
/// At most 1,230 voxels are read for a search by a body of 0.7 m across and 1.8 m high (5 rows) at `MAX_DOOR_REACH_M`
/// (1.0 m): on each of two axes 45 for what stops it, 30 for the wall's face, 30 for the sides and through of each of
/// 6 openings, and 360 for the ways to them. A hunter that holds on reads at most 120: 30 for the opening and 90 for
/// the way along the wall (three layers by six columns by five rows), dropping before any read once past reach by a
/// voxel or behind the pre-wall layer.
pub(crate) fn to_a_door(
    habitus: &MorkHabitus,
    spacing: &Spacing,
    dt: f32,
    state: &ActorState,
    wish_goal: (MoveInput, &MorkPosition),
    memory: &mut DoorStep,
    solids: &impl Solids,
) -> Option<Bound> {
    to_a_door_with(habitus, spacing, dt, state, wish_goal, memory, &mut VoxelDoorProbe(solids))
}

/// Faceted-ground counterpart of [`to_a_door`]: keeps every door-choice and memory rule identical
/// while probing walls and doorway columns against `facets`'s `(Cells, Ground)`.
pub(crate) fn to_a_door_faceted<G: facets::Ground>(
    habitus: &MorkHabitus,
    spacing: &Spacing,
    dt: f32,
    state: &ActorState,
    wish_goal: (MoveInput, &MorkPosition),
    memory: &mut DoorStep,
    (cells, ground): (&mut facets::Cells, &G),
) -> Option<Bound> {
    to_a_door_with(habitus, spacing, dt, state, wish_goal, memory, &mut FacetDoorProbe { cells, ground })
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
fn to_a_door_with(
    habitus: &MorkHabitus,
    spacing: &Spacing,
    dt: f32,
    state: &ActorState,
    (wish, goal_pos): (MoveInput, &MorkPosition),
    memory: &mut DoorStep,
    probe: &mut impl DoorProbe,
) -> Option<Bound> {
    let goal_across = Across::of(goal_pos);
    let again = spacing.door_again_m;
    if memory.anchor.is_some_and(|anchor| anchor.distance_sq(goal_across) >= again * again) {
        (memory.anchor, memory.walls) = (None, [None; 4]);
    }
    let wish_dir = wish_direction(wish);
    if wish_dir == [0.0, 0.0] {
        memory.held = None;
        return None;
    }
    let [gx, _, gz] = state.position.to(goal_pos);
    let goal = [gx, gz];
    let touch = 2.0 * SKIN + PRESS / f32::from(FULL_INPUT) * habitus.walk_speed * dt;
    if let Some(mut held) = memory.held.take() {
        let out = continue_step(habitus, (touch, spacing.door_reach_m), state, (wish, wish_dir), goal, held, probe)?;
        held.ticks_left -= 1;
        memory.held = Some(held);
        return Some(out);
    }

    let (mut near_side, mut refused) = (false, false);
    let mut nearest: Option<(Span, WallDoor, [i32; 3], f32)> = None;
    for (axis, toward) in [(0, wish_dir[0]), (2, wish_dir[1])] {
        if toward == 0.0 || !probe.blocked_ahead(habitus, state, axis, touch.copysign(toward)) {
            continue;
        }
        let step = if toward > 0.0 { 1 } else { -1 };
        let span = Span::of(habitus, state, axis, step);
        let Some((rel_wall, rel_from, width, off)) = span.opening(habitus, state, spacing.door_reach_m, probe) else {
            continue;
        };
        if (goal[axis / 2] - span.face_metres(rel_wall)) * toward <= 0.0 {
            near_side = true;
            continue;
        }
        let door = WallDoor {
            layer: span.here[axis].wrapping_add(rel_wall),
            from: span.here[span.along].wrapping_add(rel_from),
            width: u8::try_from(width).expect("an opening width fits in a byte"),
        };
        if !memory.allows(axis, step, door) {
            refused = true;
            continue;
        }
        if nearest.as_ref().is_none_or(|(_, _, _, least)| off < *least) {
            nearest = Some((span, door, [rel_wall, rel_from, width], off));
        }
    }

    let Some((span, door, rel, off)) = nearest else {
        return (!refused && near_side).then_some(Bound { input: wish, lane: None });
    };
    let way_m = off.max(0.0) + span.fits as f32 * VOXEL_METRES + 3.0 * habitus.radius;
    let budget = (4.0 * way_m / (habitus.walk_speed * dt)).ceil().clamp(1.0, f32::from(u16::MAX)) as u16;
    memory.anchor.get_or_insert(goal_across);
    memory.walls[DoorStep::slot(span.axis, span.step)] = Some(door);
    memory.held = Some(Held { axis: span.axis, step: span.step, door, ticks_left: budget.saturating_sub(1) });
    Some(span.step_move(rel, wish, wish_dir))
}

#[allow(clippy::cast_precision_loss)] // a few voxels
fn continue_step(
    habitus: &MorkHabitus,
    (touch, reach_m): (f32, f32),
    state: &ActorState,
    (wish, wish_dir): (MoveInput, [f32; 2]),
    goal: [f32; 2],
    held: Held,
    probe: &mut impl DoorProbe,
) -> Option<Bound> {
    if held.ticks_left == 0 {
        return None;
    }
    let span = Span::of(habitus, state, held.axis, held.step);
    let rel_wall = held.door.layer.wrapping_sub(span.here[span.axis]);
    let rel_from = held.door.from.wrapping_sub(span.here[span.along]);
    let width = i32::from(held.door.width);
    let step_f = span.step as f32;

    let cleared = if span.step > 0 {
        span.within_axis - span.radius >= (rel_wall + span.fits) as f32
    } else {
        span.within_axis + span.radius <= (rel_wall + 1 - span.fits) as f32
    };
    let lead = span.lead();
    let depth = if span.step > 0 { lead.wrapping_sub(rel_wall) } else { rel_wall.wrapping_sub(lead) };
    if (goal[span.axis / 2] - span.face_metres(rel_wall)) * step_f <= 0.0
        || cleared
        || span.off_metres(rel_from, width) > reach_m + VOXEL_METRES
        || depth < -1
    {
        return None;
    }

    let ok = span.opening_open(habitus, state, rel_wall, rel_from, width, probe)
        && if span.inside_wall(rel_wall) || span.aligned(rel_from, width) {
            !probe.blocked_ahead(habitus, state, span.axis, touch * step_f)
        } else {
            span.way_free(habitus, state, rel_wall, rel_from..rel_from + width, probe)
        };
    ok.then(|| span.step_move([rel_wall, rel_from, width], wish, wish_dir))
}

/// The walker's span and clearance on `[axis, along]` in voxel coordinates about `here`, stepping along `step`.
struct Span {
    here: [i32; 3],
    axis: usize,
    along: usize,
    step: i32,
    within_axis: f32,
    within_along: f32,
    radius: f32,
    rows: std::ops::Range<i32>,
    fits: i32,
    two_abreast: i32,
}

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // a few voxels of a body or of the reach
impl Span {
    fn of(habitus: &MorkHabitus, state: &ActorState, axis: usize, step: i32) -> Self {
        let along = 2 - axis;
        let voxels = |metres: f32| (metres / VOXEL_METRES).ceil() as i32;
        let within = |index: usize| (state.position.offset[index] / VOXEL_METRES).fract();
        Self {
            here: state.position.voxel(),
            axis,
            along,
            step,
            within_axis: within(axis),
            within_along: within(along),
            radius: habitus.radius / VOXEL_METRES,
            rows: 0..(within(1) + habitus.height / VOXEL_METRES).ceil() as i32,
            fits: voxels(2.0 * habitus.radius),
            two_abreast: voxels(4.0 * habitus.radius),
        }
    }

    fn lead(&self) -> i32 {
        (self.within_axis + if self.step > 0 { self.radius } else { -self.radius }).floor() as i32
    }

    fn face_metres(&self, rel_wall: i32) -> f32 {
        ((rel_wall + i32::from(self.step < 0)) as f32 - self.within_axis) * VOXEL_METRES
    }

    fn off_metres(&self, rel_from: i32, width: i32) -> f32 {
        let low = rel_from as f32;
        (low - self.within_along).max(self.within_along - (low + width as f32)) * VOXEL_METRES
    }

    /// Whether the leading edge is past the wall's near face by more than `2 * SKIN` (a body pressed against the wall
    /// can rest up to `SKIN` into it because collision leaves out `SKIN`).
    fn inside_wall(&self, rel_wall: i32) -> bool {
        let margin = 2.0 * SKIN / VOXEL_METRES;
        if self.step > 0 {
            self.within_axis + self.radius > rel_wall as f32 + margin
        } else {
            self.within_axis - self.radius < (rel_wall + 1) as f32 - margin
        }
    }

    /// Fits inside `from..from + width` with a skin to spare on each side, or in a tighter opening within a skin of
    /// its middle.
    fn aligned(&self, from: i32, width: i32) -> bool {
        let (low, high) = (from as f32, (from + width) as f32);
        let skin = SKIN / VOXEL_METRES;
        let need = self.radius + skin;
        if high - low >= 2.0 * need {
            self.within_along >= low + need && self.within_along <= high - need
        } else {
            (self.within_along - f32::midpoint(low, high)).abs() < skin
        }
    }

    fn step_move(&self, [rel_wall, rel_from, width]: [i32; 3], wish: MoveInput, wish_dir: [f32; 2]) -> Bound {
        let step_f = self.step as f32;
        let lane = self.inside_wall(rel_wall).then(|| {
            let mut dir = [0.0; 2];
            dir[self.axis / 2] = step_f;
            dir
        });
        if lane.is_some() && wish_dir[self.axis / 2] * step_f >= 0.5 {
            return Bound { input: wish, lane };
        }
        let full = f32::from(FULL_INPUT);
        let mut way = [0.0; 2];
        if lane.is_some() || self.aligned(rel_from, width) {
            way[self.axis / 2] = step_f * full;
        } else {
            let mid = f32::midpoint(rel_from as f32, (rel_from + width) as f32);
            way[self.along / 2] = (mid - self.within_along).signum() * full;
            way[self.axis / 2] = PRESS * step_f;
        }
        let (sin, cos) = heading_sin_cos(wish.yaw);
        let input = MoveInput {
            forward: quantised((way[0] * sin + way[1] * cos).clamp(-full, full)),
            strafe: quantised((way[0] * cos - way[1] * sin).clamp(-full, full)),
            ..wish
        };
        Bound { input, lane }
    }

    fn columns(&self, within: f32) -> std::ops::Range<i32> {
        (within - self.radius).floor() as i32..(within + self.radius).ceil() as i32
    }

    fn free(
        &self,
        habitus: &MorkHabitus,
        state: &ActorState,
        layer: i32,
        column: i32,
        probe: &mut impl DoorProbe,
    ) -> bool {
        probe.column_free(habitus, state, self, layer, column)
    }

    fn opening_open(
        &self,
        habitus: &MorkHabitus,
        state: &ActorState,
        face: i32,
        from: i32,
        width: i32,
        probe: &mut impl DoorProbe,
    ) -> bool {
        !self.free(habitus, state, face, from - 1, probe)
            && !self.free(habitus, state, face, from + width, probe)
            && probe.opening_free(habitus, state, self, face, from, width)
    }

    fn way_free(
        &self,
        habitus: &MorkHabitus,
        state: &ActorState,
        face: i32,
        opening: std::ops::Range<i32>,
        probe: &mut impl DoorProbe,
    ) -> bool {
        let body = self.columns(self.within_along);
        let columns = body.start.min(opening.start)..body.end.max(opening.end);
        self.columns(self.within_axis)
            .filter(|&layer| (face - layer) * self.step > 0)
            .all(|layer| probe.way_layer_free(habitus, state, self, layer, columns.clone()))
    }

    /// Nearest opening within `reach_m` along `along` in the wall ahead across `axis` as `(layer, from, width, off_m)`.
    fn opening(
        &self,
        habitus: &MorkHabitus,
        state: &ActorState,
        reach_m: f32,
        probe: &mut impl DoorProbe,
    ) -> Option<(i32, i32, i32, f32)> {
        let reach = (reach_m / VOXEL_METRES).ceil() as i32;
        let lead = self.lead();
        let face = [lead, lead + self.step]
            .into_iter()
            .find(|&layer| !probe.span_free(habitus, state, self, layer, self.columns(self.within_along)))?;
        let mut nearest: Option<(i32, i32, i32, f32)> = None;
        // By place and then by width, so that of two as near the lower is the one found first.
        for from in -reach - self.two_abreast..=reach + 1 {
            for width in (self.fits..self.two_abreast).filter(|width| from >= -reach - width) {
                let off = self.off_metres(from, width);
                if off <= reach_m
                    && nearest.is_none_or(|(_, _, _, least)| off < least)
                    && self.opening_open(habitus, state, face, from, width, probe)
                    && self.way_free(habitus, state, face, from..from + width, probe)
                {
                    nearest = Some((face, from, width, off));
                }
            }
        }
        nearest
    }
}
