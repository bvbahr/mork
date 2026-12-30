//! The door a hunter that finds no routes steps to (D-RKBGQLEFAYO4LGIZ, D-DWQJH3EAM7R2VTTS). No route says that it
//! goes there, so it looks along the wall that stops it: at the mouth a push holds two bodies in balance, and one
//! alone stopped beside a door would stay at the wall. Once begun, a step holds on to its opening until the body is
//! through the wall, so perpendicular doors at a corner cannot turn a hunter back mid-door; once its leading edge is
//! past the wall's near face (`Span::inside_wall`), the step carries the unit world direction into the wall
//! (`Bound::lane`) so the pack's push returns, to part the bodies in the lane, without stopping it or sending it back
//! out. Each level direction remembers the farthest wall it stepped at and the opening it took there, so a hunter
//! steps to no door twice while its goal stays near. A wall with no opening, or a refused step, keeps any push. A look
//! along a wall is most of what a hunter costs that something stops, and nearly every one finds nothing, so a hunter
//! whose look led to no step looks again only on the `LOOK_EVERY`th tick it stands, or as soon as its goal moves far.

use mork_core::actors::position::MorkPosition;
use mork_core::content::MorkHabitus;
use mork_core::movement::facets::{self, Aabb, Axis, BodyBox, Face, METRE, VOXEL};
use mork_core::movement::{
    ActorState, FULL_INPUT, MorkMovementMode, MoveInput, SKIN, Solids, coasting, heading_sin_cos, overlaps_solid,
    wish_direction,
};
use mork_core::world::ChunkPos;
use mork_core::world::coords::{EDGE, VOXEL_METRES};

use crate::mobs::Across;

use super::{Bound, Spacing, quantised};

#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
const CHUNK_VOXELS: i32 = EDGE as i32;
/// What a step presses into its wall, in parts of `FULL_INPUT`: more than rounding a wish to whole parts of a facing
/// takes from any direction, so that no facing sends the walker off the wall.
const PRESS: f32 = 1.0;
/// Going to a place the way in is free from, a walker's input shrinks within this many ticks' way of it, so that it
/// comes to rest there and doesn't swing past.
const SLOWING: f32 = 3.0;
/// A hunter that looked for a door and steps to none looks again this many ticks later, those in the air not counted.
/// At the server's 30 ticks a second it finds a door it comes to at most two ticks later than if it looked on each,
/// within 0.2 m of its way.
pub(super) const LOOK_EVERY: u8 = 3;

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

/// What a look that led to no step leaves for the ticks till the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rest {
    /// The ticks still to pass without a look.
    ticks: u8,
    /// Where the goal was at the look.
    goal: Across,
    /// Whether the look found but openings that lie past the goal, so that the walker keeps its wish.
    before: bool,
}

/// Per-mob memory of door stepping: the anchored goal, the farthest wall and opening taken in each level direction,
/// the opening held on to, if any, and the rest from looking.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DoorStep {
    anchor: Option<Across>,
    walls: [Option<WallDoor>; 4],
    held: Option<Held>,
    rest: Option<Rest>,
}

impl DoorStep {
    pub(crate) const NONE: Self = Self { anchor: None, walls: [None; 4], held: None, rest: None };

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

// The boxes of faceted ground judged on this thread.
#[cfg(test)]
thread_local!(pub(super) static JUDGED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });

/// The place along the wall from which the way in through an opening is free.
#[derive(Clone, Copy, Debug)]
enum Turn {
    /// Where the body lines up with it.
    LinedUp,
    /// Only another place of the opening, this many voxels along.
    At(f32),
}

impl Turn {
    fn place(self, span: &Span, opening: &std::ops::Range<i32>) -> f32 {
        match self {
            Self::LinedUp => span.lined_up(opening),
            Self::At(place) => place,
        }
    }
}

/// An opening to take: the wall across the walker, the door, its `(layer, from, width)` from the walker, how far off it
/// is and where it is turned in from.
type Choice = (Span, WallDoor, [i32; 3], f32, Turn);

/// Ground queries used by [`to_a_door`] and [`to_a_door_faceted`]; all door-selection and memory
/// rules stay shared.
trait DoorProbe {
    fn blocked_ahead(&mut self, habitus: &MorkHabitus, state: &ActorState, axis: usize, by_m: f32) -> bool;
    /// As `blocked_ahead`, for a step already begun: a clear threshold the body climbs does not stop it.
    fn blocked_going_on(&mut self, habitus: &MorkHabitus, state: &ActorState, axis: usize, by_m: f32) -> bool {
        self.blocked_ahead(habitus, state, axis, by_m)
    }
    fn column_free(&mut self, habitus: &MorkHabitus, state: &ActorState, span: &Span, layer: i32, column: i32) -> bool;

    /// Whether, in the wall, a lined-up body's move is to be left without the push across it (`Bound::across`).
    fn holds_across(
        &mut self,
        _habitus: &MorkHabitus,
        _state: &ActorState,
        _span: &Span,
        _face: i32,
        _opening: std::ops::Range<i32>,
    ) -> bool {
        false
    }

    /// Whether `layer` leaves room for the body where it stands along the wall.
    fn room_ahead(&mut self, habitus: &MorkHabitus, state: &ActorState, span: &Span, layer: i32) -> bool {
        span.columns(span.within_along).all(|column| self.column_free(habitus, state, span, layer, column))
    }

    /// Whether the way in through the opening is free, and from which place along the wall.
    fn opening_free(
        &mut self,
        habitus: &MorkHabitus,
        state: &ActorState,
        span: &Span,
        face: i32,
        from: i32,
        width: i32,
    ) -> Option<Turn> {
        (0..span.fits)
            .all(|deeper| {
                (from..from + width)
                    .all(|column| self.column_free(habitus, state, span, face + span.step * deeper, column))
            })
            .then_some(Turn::LinedUp)
    }

    /// Whether the body can go along the wall at `face` to `opening`, as far as `_to` along it.
    fn way_free(
        &mut self,
        habitus: &MorkHabitus,
        state: &ActorState,
        span: &Span,
        face: i32,
        opening: std::ops::Range<i32>,
        _to: f32,
    ) -> bool {
        let columns = span.way_columns(&opening);
        span.way_layers(face)
            .all(|layer| columns.clone().all(|column| self.column_free(habitus, state, span, layer, column)))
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
    dt: f32,
    /// The push of the pack on the body, in world `x` and `z`.
    push: [f32; 2],
}

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn feet_of(position: &MorkPosition) -> [i32; 3] {
    position.offset.map(|metres| (metres * METRE as f32).round() as i32)
}

impl<G: facets::Ground> FacetDoorProbe<'_, G> {
    /// Whether the box `deep × across`, in grid units from the low corner of the body's voxel, fits a body of `habitus`
    /// at one common height within the walkable slope envelope (accepting flat thresholds up to
    /// `step_cap < VOXEL`, while refusing a one-block-high sill as on non-faceted ground).
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn rect_free(
        &mut self,
        habitus: &MorkHabitus,
        state: &ActorState,
        span: &Span,
        deep: std::ops::Range<i32>,
        across: std::ops::Range<i32>,
    ) -> bool {
        if deep.is_empty() || across.is_empty() {
            return true;
        }
        #[cfg(test)]
        JUDGED.set(JUDGED.get() + 1);
        let origin = state.position.chunk;
        let feet = feet_of(&state.position);
        let tall = BodyBox::new(habitus.radius, habitus.height).height;
        let (mut low, mut high) = ([0; 3], [0; 3]);
        for (axis, part) in [(span.axis, deep), (span.along, across)] {
            let corner = span.here[axis].wrapping_sub(origin[axis].wrapping_mul(CHUNK_VOXELS)) * VOXEL;
            (low[axis], high[axis]) = (corner + part.start, corner + part.end);
        }
        let ([low_x, _, low_z], [high_x, _, high_z]) = (low, high);

        let dx = i64::from((low_x - feet[0]).abs().max((high_x - feet[0]).abs()));
        let dz = i64::from((low_z - feet[2]).abs().max((high_z - feet[2]).abs()));
        let dist = i32::try_from((dx * dx + dz * dz).isqrt()).unwrap_or(i32::MAX);
        let limit = self.cells.limit();
        let step_cap = Self::step_cap(habitus);
        // Up and down as far as the slope goes over the way, and no less than a threshold the step climbs, which is one
        // however gentle the slope the world walks up.
        let max_rise = limit.rise(dist).min(3 * VOXEL).max(step_cap);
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
                Face::Facet(grows) => limit.holds(grows) && (allow_above_feet || floor_y <= feet_y),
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

impl<G: facets::Ground> FacetDoorProbe<'_, G> {
    /// Whether something stops the body within `by_m` along `axis`. It climbs walkable natural slopes, and where
    /// `threshold` also a cube or cut face that stands no more than a step, and less than a voxel, above the feet.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn stopped(
        &mut self,
        habitus: &MorkHabitus,
        state: &ActorState,
        (axis, by_m): (usize, f32),
        threshold: bool,
    ) -> bool {
        let sign = if by_m >= 0.0 { 1 } else { -1 };
        let by = ((by_m.abs() * METRE as f32).round() as i32).max(1) * sign;
        let origin = state.position.chunk;
        let body_box = BodyBox::new(habitus.radius, habitus.height);
        let radius = body_box.radius;
        let body = body_box.at(feet_of(&state.position));
        let step_cap = if threshold { Self::step_cap(habitus) } else { 0 };
        let limit = self.cells.limit();
        let lift = limit.rise(by).max(step_cap);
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
        match hit.met {
            Some(Face::Facet(grows)) if limit.holds(grows) => {}
            Some(Face::Cube(_) | Face::Cut) if threshold => {
                #[cfg(feature = "test-hooks")]
                crate::sim::siege_bench::hooks::count(&crate::sim::siege_bench::hooks::THRESHOLDS, 1);
            }
            _ => return true,
        }
        // Climb a walkable natural slope, or a threshold, over the short `touch` distance.
        let cur = body.moved(axis_enum, hit.moved);
        let rem = by - hit.moved;
        let need = limit.rise(rem).max(step_cap);
        // Over a threshold the head is asked where the climb starts and over all the way it goes: a lintel may leave
        // less than a whole step, and what is left may still clear a low threshold. A plant is asked round the middle
        // of the box it is asked for, so one over the rear shows only where the climb starts.
        let mut up = self.cells.sweep_actor(&cur, radius, Axis::Y, need);
        if threshold {
            let mut over = cur;
            if by > 0 {
                over.high[axis] += rem;
            } else {
                over.low[axis] += rem;
            }
            let ahead = self.cells.sweep_actor(&over, radius, Axis::Y, need);
            if ahead.moved < up.moved {
                up = ahead;
            }
        }
        if up.moved < need && !threshold {
            return true;
        }
        let lifted = cur.moved(Axis::Y, up.moved);
        let along = self.cells.sweep_actor(&lifted, radius, axis_enum, rem);
        if along.moved != rem {
            return true;
        }
        let moved_box = lifted.moved(axis_enum, rem);
        let down = self.cells.sweep_actor(&moved_box, radius, Axis::Y, -(up.moved + 2));
        let rose = moved_box.low[1] + down.moved - cur.low[1];
        let bears = down.met.is_none_or(|face| match face {
            Face::Cube(_) | Face::Cut | Face::PlantTop | Face::Unread => true,
            Face::Facet(g) => limit.holds(g),
            Face::PlantSide(_, _) => false,
        });
        !(rose <= need && bears)
    }

    /// The highest threshold a door is taken over: a step, and less than a voxel.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn step_cap(habitus: &MorkHabitus) -> i32 {
        ((habitus.step_height * METRE as f32).round() as i32).min(VOXEL - 1)
    }
}

impl<G: facets::Ground> DoorProbe for FacetDoorProbe<'_, G> {
    fn blocked_ahead(&mut self, habitus: &MorkHabitus, state: &ActorState, axis: usize, by_m: f32) -> bool {
        self.stopped(habitus, state, (axis, by_m), false)
    }

    fn blocked_going_on(&mut self, habitus: &MorkHabitus, state: &ActorState, axis: usize, by_m: f32) -> bool {
        self.stopped(habitus, state, (axis, by_m), true)
    }

    fn column_free(&mut self, habitus: &MorkHabitus, state: &ActorState, span: &Span, layer: i32, column: i32) -> bool {
        self.rect_free(habitus, state, span, whole(layer..layer + 1), whole(column..column + 1))
    }

    fn room_ahead(&mut self, habitus: &MorkHabitus, state: &ActorState, span: &Span, layer: i32) -> bool {
        let radius = BodyBox::new(habitus.radius, habitus.height).radius;
        let across = body_at(in_units(span.within_along), radius);
        self.rect_free(habitus, state, span, whole(layer..layer + 1), across)
    }

    fn opening_free(
        &mut self,
        habitus: &MorkHabitus,
        state: &ActorState,
        span: &Span,
        face: i32,
        from: i32,
        width: i32,
    ) -> Option<Turn> {
        let dt = self.dt;
        let mut free = |place: f32| self.way_in_free(habitus, state, span, face, in_units(place));
        let opening = from..from + width;
        let first = span.lined_up(&opening);
        let [low, high] = span.places(&opening);
        // In the wall and between these jambs a body can only go on, so the very place it stands at is judged.
        let inside = span.inside_wall(face) && (first - span.within_along).abs() <= 2.0 * SKIN / VOXEL_METRES;
        let stands = if inside { span.within_along } else { first };
        if free(stands) {
            if inside {
                return Some(Turn::LinedUp);
            }
            // Turning in, it is carried on along the wall while the walk takes its sideways speed from it, so the way
            // is to be free from there too. Till then it is not lined up: it stays before the wall and brakes.
            let carry = coasting(habitus, dt, state.grounded, state.velocity[span.along]) / VOXEL_METRES;
            let to = (span.within_along + carry).clamp(low, high);
            return Some(if to.to_bits() == first.to_bits() || free(to) { Turn::LinedUp } else { Turn::At(first) });
        }
        let [far, near] = if first - low < high - first { [high, low] } else { [low, high] };
        // Over a gully it is the middle that is freest.
        let places = [first, f32::midpoint(low, high), far, near];
        places.into_iter().find(|&place| place.to_bits() != stands.to_bits() && free(place)).map(Turn::At)
    }

    /// Only a body that the push would take towards a jamb it can't be at is kept from it: on level ground it can be at
    /// either.
    fn holds_across(
        &mut self,
        habitus: &MorkHabitus,
        state: &ActorState,
        span: &Span,
        face: i32,
        opening: std::ops::Range<i32>,
    ) -> bool {
        let push = self.push[span.along / 2];
        if push == 0.0 {
            return false;
        }
        let radius = BodyBox::new(habitus.radius, habitus.height).radius;
        let jamb = if push > 0.0 { opening.end * VOXEL - radius } else { opening.start * VOXEL + radius };
        !self.way_in_free(habitus, state, span, face, jamb)
    }

    /// The voxels the body comes into change only where one of its edges crosses a border, so what it sweeps while
    /// they stay the same, on its way to where it lines up with the opening, is judged at one height.
    fn way_free(
        &mut self,
        habitus: &MorkHabitus,
        state: &ActorState,
        span: &Span,
        _face: i32,
        _opening: std::ops::Range<i32>,
        to: f32,
    ) -> bool {
        #[cfg(feature = "test-hooks")]
        crate::sim::siege_bench::hooks::count(&crate::sim::siege_bench::hooks::WAYS_JUDGED, 1);
        // All of the body, a part past the near face too: where the face is a slope and no sheer wall, what stops it
        // along the way may stand there.
        let radius = BodyBox::new(habitus.radius, habitus.height).radius;
        let deep = body_at(in_units(span.within_axis), radius);
        let (here, there) = (in_units(span.within_along), in_units(to));
        filled(here.min(there)..=here.max(there), radius)
            .all(|across| self.rect_free(habitus, state, span, deep.clone(), across))
    }
}

impl<G: facets::Ground> FacetDoorProbe<'_, G> {
    /// One walk from a place along the wall, its middle at `across`, to where the body is through: before the wall,
    /// across its near face and in. On ground that slopes along the wall it is freer at one end of the places than at
    /// the other. What bars it stands at its far end, so that end is judged first.
    fn way_in_free(&mut self, habitus: &MorkHabitus, state: &ActorState, span: &Span, face: i32, across: i32) -> bool {
        let radius = BodyBox::new(habitus.radius, habitus.height).radius;
        let (start, end) = span.way_through(face).into_inner();
        let (start, end) = (in_units(start), in_units(end));
        let mut free = |deep| self.rect_free(habitus, state, span, deep, body_at(across, radius));
        if span.step > 0 {
            filled(-end..=-start, radius).all(|deep| free(-deep.end..-deep.start))
        } else {
            filled(start..=end, radius).all(free)
        }
    }
}

/// What a body of `radius` sweeps along one axis while its middle goes over `middle`, all in grid units: a stretch for
/// each set of voxels it comes into at once, in order: from the first place its middle has with that set less the
/// radius, to the last plus the radius.
pub(super) fn filled(middle: std::ops::RangeInclusive<i32>, radius: i32) -> impl Iterator<Item = std::ops::Range<i32>> {
    let (from, to) = middle.into_inner();
    let mut set = (from - radius).div_euclid(VOXEL)..(from + radius + VOXEL - 1).div_euclid(VOXEL);
    let mut next_from = Some(from);
    std::iter::from_fn(move || {
        loop {
            let first = next_from?;
            // Where the middle stands when the leading edge enters the next voxel, and when the trailing edge leaves
            // one.
            let (enters, leaves) = (set.end * VOXEL - radius, (set.start + 1) * VOXEL + radius);
            let next = enters.min(leaves);
            next_from = (next < to).then_some(next);
            if next_from.is_some() {
                set = set.start + i32::from(leaves <= next)..set.end + i32::from(enters <= next);
                // A set it starts on the border of is left at once.
                if next <= first {
                    continue;
                }
            }
            return Some(first - radius..next.min(to).max(first) + radius);
        }
    })
}

/// What a body of `radius` fills along one axis with its middle at `middle`, all in grid units.
fn body_at(middle: i32, radius: i32) -> std::ops::Range<i32> {
    middle - radius..middle + radius
}

/// Whole voxels in grid units.
fn whole(voxels: std::ops::Range<i32>) -> std::ops::Range<i32> {
    voxels.start * VOXEL..voxels.end * VOXEL
}

/// A place in voxels in grid units, to the nearest one: of where the body stands, the unit `feet_of` puts it on, so that
/// with `BodyBox`'s radius about it what is judged is the very box the walk moves, with no skin, which the walk does
/// not grant.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // a few voxels
fn in_units(voxels: f32) -> i32 {
    (voxels * VOXEL as f32).round() as i32
}

/// The bound move of the walker in `state` at a door, facing as `wish` has it, updating `memory`. `Bound::lane` holds
/// the unit world direction into the wall once the leading edge is past the wall's near face (`Span::inside_wall`), so
/// `moved` joins the pack's push back along the lane while the hold, memory and end stay as they are; a near-side slide
/// along the wall always has `lane: None`.
///
/// At most 1,230 voxels are read for a search by a body of 0.7 m across and 1.8 m high (5 rows) at `MAX_DOOR_REACH_M`
/// (1.0 m): on each of two axes 45 for what stops it, 30 for the wall's face, 30 for the sides and through of each of 6
/// openings, and 360 for the ways to them. (Of a seventh, there where its middle is right on a voxel's border, the
/// sides and through are read too, but of openings that overlap or touch only one can be open, so fewer ways are.) A
/// hunter that holds on reads at most 120: 30 for the opening and 90 for the way along the wall (three layers by six
/// columns by five rows), dropping before any read once past reach by a voxel or behind the pre-wall layer. On faceted
/// ground boxes of ground are judged instead, one for each set of voxels the body comes into at once on a way: for each
/// opening two for its sides, at most six from each of up to four places along it to through, and at most nine on the
/// way along the wall, eleven for a hunter that holds on and has been pushed to the limit of its hold; so before the
/// wall a hunter that holds on has at most 37 judged, and a search 35 for each opening it asks. In the wall the place
/// it stands at is one more along the way: 43 held (18 met in the tests) and 41 a search, and under a push across up to
/// six more, for the way in by the jamb.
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

/// Faceted-ground counterpart of [`to_a_door`]: probes walls and doorway columns against `facets`'s
/// `(Cells, Ground)`, and keeps its door-choice and memory rules but for when a door is looked for. Here only a
/// walker that stands looks for one: one in the air would judge the way from a height it is about to lose. A door
/// already held is held on to off the ground as on it.
pub(crate) fn to_a_door_faceted<G: facets::Ground>(
    habitus: &MorkHabitus,
    spacing: &Spacing,
    dt: f32,
    state: &ActorState,
    wish_goal: (MoveInput, &MorkPosition),
    memory: &mut DoorStep,
    (cells, ground, push): (&mut facets::Cells, &G, [f32; 2]),
) -> Option<Bound> {
    if state.mode == MorkMovementMode::Walk && !state.grounded && !memory.is_holding() {
        return None;
    }
    to_a_door_with(habitus, spacing, dt, state, wish_goal, memory, &mut FacetDoorProbe { cells, ground, dt, push })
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
    let moved_far = |from: Across| from.distance_sq(goal_across) >= again * again;
    if memory.anchor.is_some_and(moved_far) {
        (memory.anchor, memory.walls, memory.rest) = (None, [None; 4], None);
    }
    let wish_dir = wish_direction(wish);
    if wish_dir == [0.0, 0.0] {
        (memory.held, memory.rest) = (None, None);
        return None;
    }
    let [gx, _, gz] = state.position.to(goal_pos);
    let goal = [gx, gz];
    let touch = 2.0 * SKIN + PRESS / f32::from(FULL_INPUT) * habitus.walk_speed * dt;
    if let Some(mut held) = memory.held.take() {
        let paces = (touch, spacing.door_reach_m, habitus.walk_speed * dt);
        let out = continue_step(habitus, paces, state, (wish, wish_dir), goal, held, probe)?;
        held.ticks_left -= 1;
        memory.held = Some(held);
        return Some(out);
    }

    if let Some(rest) = memory.rest.take().filter(|rest| rest.ticks > 0 && !moved_far(rest.goal)) {
        memory.rest = Some(Rest { ticks: rest.ticks - 1, ..rest });
        return rest.before.then_some(Bound::before(wish));
    }

    let (mut looked, mut near_side, mut refused) = (false, false, false);
    let mut nearest: Option<Choice> = None;
    for (axis, toward) in [(0, wish_dir[0]), (2, wish_dir[1])] {
        if toward == 0.0 || !probe.blocked_ahead(habitus, state, axis, touch.copysign(toward)) {
            continue;
        }
        looked = true;
        let step = if toward > 0.0 { 1 } else { -1 };
        let span = Span::of(habitus, state, axis, step);
        let Some((rel_wall, rel_from, width, off, turn)) = span.opening(habitus, state, spacing.door_reach_m, probe)
        else {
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
        if nearest.as_ref().is_none_or(|(_, _, _, least, _)| off < *least) {
            nearest = Some((span, door, [rel_wall, rel_from, width], off, turn));
        }
    }

    let Some((span, door, rel, off, turn)) = nearest else {
        // One that nothing stops has asked little, and looks as soon as something does.
        let before = !refused && near_side;
        memory.rest = looked.then_some(Rest { ticks: LOOK_EVERY - 1, goal: goal_across, before });
        return before.then_some(Bound::before(wish));
    };
    let way_m = off.max(0.0) + span.fits as f32 * VOXEL_METRES + 3.0 * habitus.radius;
    let budget = (4.0 * way_m / (habitus.walk_speed * dt)).ceil().clamp(1.0, f32::from(u16::MAX)) as u16;
    memory.anchor.get_or_insert(goal_across);
    memory.walls[DoorStep::slot(span.axis, span.step)] = Some(door);
    memory.held = Some(Held { axis: span.axis, step: span.step, door, ticks_left: budget.saturating_sub(1) });
    Some(bound_move(habitus, state, &span, rel, (turn, habitus.walk_speed * dt), (wish, wish_dir), probe))
}

/// `Span::step_move`, and for a lined-up body whether the pack's push across is left out of it.
fn bound_move(
    habitus: &MorkHabitus,
    state: &ActorState,
    span: &Span,
    rel: [i32; 3],
    (turn, pace): (Turn, f32),
    (wish, wish_dir): (MoveInput, [f32; 2]),
    probe: &mut impl DoorProbe,
) -> Bound {
    let mut by = span.step_move(rel, (turn, pace), wish, wish_dir);
    let [rel_wall, rel_from, width] = rel;
    if matches!(turn, Turn::LinedUp)
        && let Some(lane) = by.lane
        && probe.holds_across(habitus, state, span, rel_wall, rel_from..rel_from + width)
    {
        by.across = Some(crate::spacing::across_of(wish_direction(by.input), lane));
    }
    by
}

#[allow(clippy::cast_precision_loss)] // a few voxels
fn continue_step(
    habitus: &MorkHabitus,
    (touch, reach_m, pace): (f32, f32, f32),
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

    let turn = span.opening_open(habitus, state, rel_wall, rel_from, width, probe)?;
    // In the wall too it goes to another place of the opening, where the way is free from there and along to it.
    let ok = if matches!(turn, Turn::LinedUp) && (span.inside_wall(rel_wall) || span.aligned(rel_from, width)) {
        !probe.blocked_going_on(habitus, state, span.axis, touch * step_f)
    } else {
        let opening = rel_from..rel_from + width;
        let to = turn.place(&span, &opening);
        probe.way_free(habitus, state, &span, rel_wall, opening, to)
    };
    ok.then(|| bound_move(habitus, state, &span, [rel_wall, rel_from, width], (turn, pace), (wish, wish_dir), probe))
}

/// The move of a body in the wall that goes `off` voxels along to its place, a tick's way at full speed being `pace`
/// metres: the arithmetic of `Span::step_move` alone.
#[cfg(test)]
pub(super) fn going_along(axis: usize, step: i32, off: f32, pace: f32, wish: MoveInput) -> Bound {
    // At the near face of the wall in layer 0, with its front past it.
    let (within_axis, radius) = (0.5, 0.7);
    let span = Span {
        here: [0; 3],
        axis,
        along: 2 - axis,
        step,
        within_axis,
        within_along: 0.0,
        radius,
        rows: 0..4,
        fits: 2,
        two_abreast: 3,
    };
    span.step_move([0, 0, 2], (Turn::At(off), pace), wish, [0.0; 2])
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

    /// The move at the opening. `turn` is the place along the wall the way in is free from, where that isn't where the
    /// body lines up: it goes there, slower the nearer, a tick's way at full speed being `pace` metres.
    fn step_move(
        &self,
        [rel_wall, rel_from, width]: [i32; 3],
        (turn, pace): (Turn, f32),
        wish: MoveInput,
        wish_dir: [f32; 2],
    ) -> Bound {
        let step_f = self.step as f32;
        let lane = self.inside_wall(rel_wall).then(|| {
            let mut dir = [0.0; 2];
            dir[self.axis / 2] = step_f;
            dir
        });
        let lined_up = matches!(turn, Turn::LinedUp);
        if lined_up && lane.is_some() && wish_dir[self.axis / 2] * step_f >= 0.5 {
            return Bound { input: wish, lane, across: None };
        }
        let full = f32::from(FULL_INPUT);
        let mut way = [0.0; 2];
        // In the lane a body that goes to its place has its part across as it is here, not yet rounded.
        let mut across = None;
        if lined_up && (lane.is_some() || self.aligned(rel_from, width)) {
            way[self.axis / 2] = step_f * full;
        } else {
            let (off, share, press) = match turn {
                Turn::LinedUp => {
                    (f32::midpoint(rel_from as f32, (rel_from + width) as f32) - self.within_along, 1.0, PRESS)
                }
                // Going to another place, a body before the wall stays there: it presses while its front is short of
                // the face by more than two ticks of the press, and else backs off by as much. In the wall it only
                // presses, never back out. A whole part either way outweighs what the one rounding to any facing takes,
                // at most 0.71 of a part: the one below, or in the lane under a push the one in `joined_in_lane`, which
                // takes the part across from `Bound::across` and not from the input.
                Turn::At(at) => {
                    let off = at - self.within_along;
                    let gap = self.face_metres(rel_wall) * step_f - self.radius * VOXEL_METRES;
                    let press = if lane.is_some() || gap > 2.0 * PRESS / full * pace { PRESS } else { -PRESS };
                    // Never less than one part, so that rounding ends no approach short of the place.
                    let share = (off.abs() * VOXEL_METRES / (SLOWING * pace)).clamp(1.0 / full, 1.0);
                    (off, share, press)
                }
            };
            way[self.along / 2] = off.signum() * share * full;
            way[self.axis / 2] = press * step_f;
            if matches!(turn, Turn::At(_)) {
                across = lane.map(|lane| crate::spacing::across_of(way, lane) / full);
            }
        }
        let (sin, cos) = heading_sin_cos(wish.yaw);
        let input = MoveInput {
            forward: quantised((way[0] * sin + way[1] * cos).clamp(-full, full)),
            strafe: quantised((way[0] * cos - way[1] * sin).clamp(-full, full)),
            ..wish
        };
        Bound { input, lane, across }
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
    ) -> Option<Turn> {
        // The way in first: along a wall with no opening it is what fails, and at its first box.
        let turn = probe.opening_free(habitus, state, self, face, from, width)?;
        let barred =
            !self.free(habitus, state, face, from - 1, probe) && !self.free(habitus, state, face, from + width, probe);
        barred.then_some(turn)
    }

    /// The columns from the body to the far side of `opening`.
    fn way_columns(&self, opening: &std::ops::Range<i32>) -> std::ops::Range<i32> {
        let body = self.columns(self.within_along);
        body.start.min(opening.start)..body.end.max(opening.end)
    }

    /// The layers before the wall at `face` that the body fills.
    fn way_layers(&self, face: i32) -> std::ops::Range<i32> {
        let body = self.columns(self.within_axis);
        if self.step > 0 { body.start..body.end.min(face) } else { body.start.max(face + 1)..body.end }
    }

    /// Where the body's middle goes across the wall at `face`, from here to `fits` voxels past its near face with the
    /// leading edge, low end first.
    fn way_through(&self, face: i32) -> std::ops::RangeInclusive<f32> {
        let near = (face + i32::from(self.step < 0)) as f32;
        let through = near + self.step as f32 * (self.fits as f32 - self.radius);
        if self.step > 0 {
            self.within_axis..=self.within_axis.max(through)
        } else {
            self.within_axis.min(through)..=self.within_axis
        }
    }

    /// The ends of where `aligned` has the body's middle along the wall at `opening`, one place in a tight one.
    fn places(&self, opening: &std::ops::Range<i32>) -> [f32; 2] {
        let (low, high) = (opening.start as f32, opening.end as f32);
        let need = self.radius + SKIN / VOXEL_METRES;
        if high - low >= 2.0 * need { [low + need, high - need] } else { [f32::midpoint(low, high); 2] }
    }

    /// Where along the wall the body's middle is once it has gone to `opening` as far as `aligned` asks.
    fn lined_up(&self, opening: &std::ops::Range<i32>) -> f32 {
        let [low, high] = self.places(opening);
        self.within_along.clamp(low, high)
    }

    /// Nearest opening within `reach_m` along `along` in the wall ahead across `axis` as `(layer, from, width, off_m)`.
    fn opening(
        &self,
        habitus: &MorkHabitus,
        state: &ActorState,
        reach_m: f32,
        probe: &mut impl DoorProbe,
    ) -> Option<(i32, i32, i32, f32, Turn)> {
        let reach = (reach_m / VOXEL_METRES).ceil() as i32;
        let lead = self.lead();
        let face =
            [lead, lead + self.step].into_iter().find(|&layer| !probe.room_ahead(habitus, state, self, layer))?;
        let mut nearest: Option<(i32, i32, i32, f32, Turn)> = None;
        // By place and then by width, so that of two as near the lower is the one found first.
        for from in -reach - self.two_abreast..=reach + 1 {
            for width in (self.fits..self.two_abreast).filter(|width| from >= -reach - width) {
                let off = self.off_metres(from, width);
                if off <= reach_m
                    && nearest.is_none_or(|(_, _, _, least, _)| off < least)
                    && let Some(turn) = self.opening_open(habitus, state, face, from, width, probe)
                {
                    let opening = from..from + width;
                    let to = turn.place(self, &opening);
                    if probe.way_free(habitus, state, self, face, opening, to) {
                        nearest = Some((face, from, width, off, turn));
                    }
                }
            }
        }
        nearest
    }
}

#[cfg(test)]
mod tests {
    use mork_core::content::MAX_BODY_METRES;
    use mork_core::movement::facets::{Cells, Limit};

    use super::super::tests::{FacetGrid, body};
    use super::*;

    #[test]
    fn a_door_is_looked_for_over_the_ground_the_world_walks_up() {
        // Ground rising at 40 degrees along +x, 4.0 m up at x = 4.0 m.
        let grid = FacetGrid::from_depth(|wx, wy, _| {
            let depth = 8 * 256 + (wx - 8) * 215 - wy * 256;
            i16::try_from(depth.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).expect("clamped")
        });
        let habitus = body();
        let feet = 4.0 + habitus.radius * 0.84 + 0.01;
        let position = MorkPosition { chunk: [0, 0, 0], offset: [4.0, feet, 4.0] };
        let state = ActorState { position, grounded: true, ..ActorState::default() };
        let thirty = Limit::new(21_846).expect("30 degrees, squared tangent");
        for (limit, walked) in [(Limit::FIFTY_DEGREES, true), (thirty, false)] {
            let mut cells = Cells::new(limit);
            let mut probe = FacetDoorProbe { cells: &mut cells, ground: &grid, dt: 1.0 / 30.0, push: [0.0; 2] };
            assert_eq!(!probe.blocked_ahead(&habitus, &state, 0, 0.1), walked, "{limit:?}: the way on");
            let span = Span::of(&habitus, &state, 0, 1);
            assert_eq!(probe.column_free(&habitus, &state, &span, 1, 0), walked, "{limit:?}: the column ahead");
        }
    }

    /// On the steepest slope a world may name, the search for a door fits its cells for the content's greatest box.
    #[test]
    fn the_greatest_box_looks_for_a_door_on_the_steepest_slope() {
        let grid = FacetGrid::from_depth(|_, wy, _| i16::try_from((8 - wy) * 256).unwrap_or(i16::MIN));
        let habitus = MorkHabitus { radius: MAX_BODY_METRES / 2.0, height: MAX_BODY_METRES, ..body() };
        let mut cells = Cells::new(Limit::new(Limit::MOST_SQUARED_TANGENT).expect("the steepest"));
        let mut probe = FacetDoorProbe { cells: &mut cells, ground: &grid, dt: 1.0, push: [0.0; 2] };
        // A sixteenth of a metre at a time over a cell along the ground.
        for i in 0..32_u8 {
            let by = f32::from(i) / 16.0;
            let position = MorkPosition { chunk: [0, 0, 0], offset: [4.0 + by, 4.0, 4.0 + by] };
            let state = ActorState { position, grounded: true, ..ActorState::default() };
            assert!(!probe.blocked_ahead(&habitus, &state, 0, VOXEL_METRES), "the way on at {by}");
            assert!(!probe.blocked_going_on(&habitus, &state, 0, VOXEL_METRES), "going on at {by}");
            let span = Span::of(&habitus, &state, 0, 1);
            assert!(probe.room_ahead(&habitus, &state, &span, 12), "the layer ahead at {by}");
            let to = span.within_along + 8.0;
            assert!(probe.way_free(&habitus, &state, &span, 12, 0..1, to), "the way along at {by}");
        }
    }
}
