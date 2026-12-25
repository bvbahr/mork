//! The door a hunter that finds no routes steps to (D-RKBGQLEFAYO4LGIZ). No route says that it goes there, so it looks
//! along the wall that stops it: two bodies pushed apart across a lane, or a pack behind one, would otherwise hold it
//! at the mouth, and one alone stopped beside a door would stay at the wall. One whose goal is past the wall goes
//! sideways into the opening, for one that goes on wishing at its goal has less and less sideways wish as it nears the
//! door's line. A wall with no opening keeps any push.

use mork_core::content::MorkHabitus;
use mork_core::movement::{
    ActorState, FULL_INPUT, MoveInput, SKIN, Solids, heading_sin_cos, overlaps_solid, wish_direction,
};
use mork_core::world::coords::VOXEL_METRES;

use super::quantised;

/// How far off, in metres, an opening in the wall a hunter is stopped at is still a door it is at.
const OPENING_REACH_M: f32 = 1.0;

/// What a step presses into its wall, in parts of `FULL_INPUT`: more than rounding a wish to whole parts of a facing
/// takes from any direction, so that no facing sends the walker off the wall.
const PRESS: f32 = 1.0;

/// The move of the walker in `state` at a door, facing as `wish` has it: `None` unless it touches, across an axis it
/// wishes to go, a wall that has, within reach along it, an opening one lane wide that the body fits: room for one
/// body and not for two abreast, as deep as the body is long, and with a free way to it along the wall. One whose
/// `goal`, an offset from it in metres along x and z, lies past that wall's face steps along the wall at full pace to
/// the nearest such opening; of two as near, that in the wall across x, and the one at the lower coordinate. No step
/// goes against the walker's wish along the wall while it stands in a passage one lane wide along that wall, with
/// something in its way across from the wall too: between two openings at right angles that share a corner it would go
/// to and fro for ever. So in a corridor 1 m wide a hunter does not step on to a side door when its player, beyond the
/// wall, is a little behind it. Any other goes by its `wish`, so that one sliding along a wall to a goal on its own
/// side is not turned back to a door it has passed. Along one wall a step turns the wish and moves no goal across the
/// face, so it does not undo itself.
///
/// It touches a wall it would be in if it went on by two `SKIN`s and what a step presses into its wall in a tick of
/// `dt` seconds: a step rests a body it stops a skin off the face, the test for what is in a body's way leaves out a
/// skin of the body, and the tick's press covers one that a step's own press is about to bring to rest there.
///
/// At most 1,260 voxels are read for a body of 0.7 m across and 1.8 m high: on each of two axes 45 for what stops it,
/// 30 for the wall's face, 30 for the sides and through of each of 6 openings, 360 for the ways to them, and 15 across
/// the lane when a step against the wish is found. That is a body in 3 columns on both axes; one in 2 on either has a
/// seventh opening in reach there, and reads less in all.
pub(crate) fn to_a_door(
    habitus: &MorkHabitus,
    dt: f32,
    state: &ActorState,
    wish: MoveInput,
    goal: [f32; 2],
    solids: &impl Solids,
) -> Option<MoveInput> {
    let full = f32::from(FULL_INPUT);
    let touch = 2.0 * SKIN + PRESS / full * habitus.walk_speed * dt;
    let [wish_x, wish_z] = wish_direction(wish);
    let mut at_door = false;
    let mut nearest: Option<(f32, [f32; 2])> = None;
    for (axis, along, toward, along_wish) in [(0, 2, wish_x, wish_z), (2, 0, wish_z, wish_x)] {
        if toward == 0.0 {
            continue;
        }
        let mut by = [0.0; 3];
        by[axis] = touch.copysign(toward);
        if !state.position.moved(by).is_some_and(|there| overlaps_solid(habitus, &there, solids)) {
            continue;
        }
        let span = Span::of(habitus, state, [axis, along]);
        let step = if toward > 0.0 { 1 } else { -1 };
        let Some(Opening { layer, face, off, side }) = span.opening(toward > 0.0, step, solids) else {
            continue;
        };
        at_door = true;
        if (goal[axis / 2] - face) * toward > 0.0
            && nearest.is_none_or(|(least, _)| off < least)
            && !(side * along_wish < 0.0 && span.in_passage(layer, step, solids))
        {
            let mut way = [0.0; 2];
            way[along / 2] = side * full;
            way[axis / 2] = PRESS.copysign(toward);
            nearest = Some((off, way));
        }
    }
    let Some((_, [x, z])) = nearest else { return at_door.then_some(wish) };
    let (sin, cos) = heading_sin_cos(wish.yaw);
    Some(MoveInput { forward: quantised(x * sin + z * cos), strafe: quantised(x * cos - z * sin), ..wish })
}

/// An opening in a wall ahead, in metres as the walker sees it.
struct Opening {
    /// The wall's layer, in voxels from the walker's own along its axis.
    layer: i32,
    /// The offset across the wall from the walker to the wall's near face.
    face: f32,
    /// How far the walker's middle is outside the opening.
    off: f32,
    /// Which way along the wall the opening's middle lies, as a sign.
    side: f32,
}

/// The walker's span and clearance on `[axis, along]` in voxel coordinates about `here`.
struct Span {
    here: [i32; 3],
    axis: usize,
    along: usize,
    within_axis: f32,
    within_along: f32,
    radius: f32,
    rows: std::ops::Range<i32>,
    fits: i32,
    two_abreast: i32,
}

impl Span {
    #[allow(clippy::cast_possible_truncation)] // a few voxels of a body
    fn of(habitus: &MorkHabitus, state: &ActorState, [axis, along]: [usize; 2]) -> Self {
        let voxels = |metres: f32| (metres / VOXEL_METRES).ceil() as i32;
        // The walker's middle on an axis, or its feet, in voxels from the low face of the voxel they are in.
        let within = |index: usize| (state.position.offset[index] / VOXEL_METRES).fract();
        Self {
            here: state.position.voxel(),
            axis,
            along,
            within_axis: within(axis),
            within_along: within(along),
            radius: habitus.radius / VOXEL_METRES,
            rows: 0..(within(1) + habitus.height / VOXEL_METRES).ceil() as i32,
            fits: voxels(2.0 * habitus.radius),
            two_abreast: voxels(4.0 * habitus.radius),
        }
    }

    /// The voxels the body overlaps on a level axis, counted from the one its position is in.
    #[allow(clippy::cast_possible_truncation)] // a few voxels of a body
    fn columns(&self, within: f32) -> std::ops::Range<i32> {
        (within - self.radius).floor() as i32..(within + self.radius).ceil() as i32
    }

    /// Whether `column` along the wall of `layer` across it is free for all the body's height.
    fn free(&self, layer: i32, column: i32, solids: &impl Solids) -> bool {
        self.rows.clone().all(|up| {
            let mut voxel = [0, self.here[1] + up, 0];
            (voxel[self.axis], voxel[self.along]) = (self.here[self.axis] + layer, self.here[self.along] + column);
            !solids.solid(voxel)
        })
    }

    /// Whether something stands in the body's way across from `face` (into which `step` points), with less room
    /// between the two than two abreast need.
    fn in_passage(&self, face: i32, step: i32, solids: &impl Solids) -> bool {
        (self.fits..self.two_abreast).any(|room| {
            !self.columns(self.within_along).all(|column| self.free(face - step * (room + 1), column, solids))
        })
    }

    /// The nearest such opening within reach along `along` in the wall ahead of the walker across `axis`, up it where
    /// `up_axis`.
    #[allow(clippy::cast_possible_truncation)] // a few voxels of a body or of the reach
    fn opening(&self, up_axis: bool, step: i32, solids: &impl Solids) -> Option<Opening> {
        let reach = (OPENING_REACH_M / VOXEL_METRES).ceil() as i32;
        // The wall's face: the first layer at the body's leading edge or past it with something in the body's way.
        let lead = (self.within_axis + if up_axis { self.radius } else { -self.radius }).floor() as i32;
        let face = [lead, lead + step]
            .into_iter()
            .find(|&layer| !self.columns(self.within_along).all(|column| self.free(layer, column, solids)))?;
        let (body, middle) = (self.columns(self.within_along), self.within_along);
        let mut nearest: Option<(f32, f32)> = None;
        // By place and then by width, so that of two as near the lower is the one found first.
        for from in -reach - self.two_abreast..=reach + 1 {
            for width in (self.fits..self.two_abreast).filter(|width| from >= -reach - width) {
                #[allow(clippy::cast_precision_loss)] // a few voxels
                let (low, high) = (from as f32, (from + width) as f32);
                let off = (low - middle).max(middle - high) * VOXEL_METRES;
                let opening = from..from + width;
                if off <= OPENING_REACH_M
                    && nearest.is_none_or(|(least, _)| off < least)
                    && !self.free(face, from - 1, solids)
                    && !self.free(face, from + width, solids)
                    && (0..self.fits)
                        .all(|deeper| opening.clone().all(|column| self.free(face + step * deeper, column, solids)))
                    && self.columns(self.within_axis).filter(|&layer| (face - layer) * step > 0).all(|layer| {
                        (body.start.min(opening.start)..body.end.max(opening.end))
                            .all(|column| self.free(layer, column, solids))
                    })
                {
                    nearest = Some((off, (f32::midpoint(low, high) - middle).signum()));
                }
            }
        }
        #[allow(clippy::cast_precision_loss)] // a few voxels
        let metres = ((face + i32::from(!up_axis)) as f32 - self.within_axis) * VOXEL_METRES;
        nearest.map(|(off, side)| Opening { layer: face, face: metres, off, side })
    }
}
