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
use mork_core::movement::{
    ActorState, FULL_INPUT, MoveInput, SKIN, Solids, heading_sin_cos, overlaps_solid, wish_direction,
};
use mork_core::world::coords::VOXEL_METRES;

use crate::mobs::Across;

use super::{Bound, Spacing, quantised};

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

fn blocked_ahead(habitus: &MorkHabitus, state: &ActorState, axis: usize, by_m: f32, solids: &impl Solids) -> bool {
    let mut by = [0.0; 3];
    by[axis] = by_m;
    state.position.moved(by).is_some_and(|there| overlaps_solid(habitus, &there, solids))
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
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
pub(crate) fn to_a_door(
    habitus: &MorkHabitus,
    spacing: &Spacing,
    dt: f32,
    state: &ActorState,
    (wish, goal_pos): (MoveInput, &MorkPosition),
    memory: &mut DoorStep,
    solids: &impl Solids,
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
        let out = continue_step(habitus, (touch, spacing.door_reach_m), state, (wish, wish_dir), goal, held, solids)?;
        held.ticks_left -= 1;
        memory.held = Some(held);
        return Some(out);
    }

    let (mut near_side, mut refused) = (false, false);
    let mut nearest: Option<(Span, WallDoor, [i32; 3], f32)> = None;
    for (axis, toward) in [(0, wish_dir[0]), (2, wish_dir[1])] {
        if toward == 0.0 || !blocked_ahead(habitus, state, axis, touch.copysign(toward), solids) {
            continue;
        }
        let step = if toward > 0.0 { 1 } else { -1 };
        let span = Span::of(habitus, state, axis, step);
        let Some((rel_wall, rel_from, width, off)) = span.opening(spacing.door_reach_m, solids) else { continue };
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
    solids: &impl Solids,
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

    let ok = span.opening_open(rel_wall, rel_from, width, solids)
        && if span.inside_wall(rel_wall) || span.aligned(rel_from, width) {
            !blocked_ahead(habitus, state, span.axis, touch * step_f, solids)
        } else {
            span.way_free(rel_wall, rel_from..rel_from + width, solids)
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

    fn free(&self, layer: i32, column: i32, solids: &impl Solids) -> bool {
        self.rows.clone().all(|up| {
            let mut voxel = [0, self.here[1] + up, 0];
            (voxel[self.axis], voxel[self.along]) =
                (self.here[self.axis].wrapping_add(layer), self.here[self.along].wrapping_add(column));
            !solids.solid(voxel)
        })
    }

    fn opening_open(&self, face: i32, from: i32, width: i32, solids: &impl Solids) -> bool {
        !self.free(face, from - 1, solids)
            && !self.free(face, from + width, solids)
            && (0..self.fits)
                .all(|deeper| (from..from + width).all(|column| self.free(face + self.step * deeper, column, solids)))
    }

    fn way_free(&self, face: i32, opening: std::ops::Range<i32>, solids: &impl Solids) -> bool {
        let body = self.columns(self.within_along);
        self.columns(self.within_axis).filter(|&layer| (face - layer) * self.step > 0).all(|layer| {
            (body.start.min(opening.start)..body.end.max(opening.end)).all(|column| self.free(layer, column, solids))
        })
    }

    /// Nearest opening within `reach_m` along `along` in the wall ahead across `axis` as `(layer, from, width, off_m)`.
    fn opening(&self, reach_m: f32, solids: &impl Solids) -> Option<(i32, i32, i32, f32)> {
        let reach = (reach_m / VOXEL_METRES).ceil() as i32;
        let lead = self.lead();
        let face = [lead, lead + self.step]
            .into_iter()
            .find(|&layer| !self.columns(self.within_along).all(|column| self.free(layer, column, solids)))?;
        let mut nearest: Option<(i32, i32, i32, f32)> = None;
        // By place and then by width, so that of two as near the lower is the one found first.
        for from in -reach - self.two_abreast..=reach + 1 {
            for width in (self.fits..self.two_abreast).filter(|width| from >= -reach - width) {
                let off = self.off_metres(from, width);
                if off <= reach_m
                    && nearest.is_none_or(|(_, _, _, least)| off < least)
                    && self.opening_open(face, from, width, solids)
                    && self.way_free(face, from..from + width, solids)
                {
                    nearest = Some((face, from, width, off));
                }
            }
        }
        nearest
    }
}
