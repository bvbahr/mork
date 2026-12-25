//! The door a hunter that finds no routes steps to (D-RKBGQLEFAYO4LGIZ). No route says that it goes there, so it looks
//! along the wall that stops it: two bodies pushed apart across a lane, or a pack behind one, would otherwise hold it
//! at the mouth. One the wall holds goes sideways into the opening, for one that goes on wishing at its goal has less
//! and less sideways wish as it nears the door's line. A wall with no opening keeps the push.

use mork_core::content::MorkHabitus;
use mork_core::movement::{ActorState, FULL_INPUT, MoveInput, Solids, heading_sin_cos, overlaps_solid, wish_direction};
use mork_core::world::coords::VOXEL_METRES;

use super::quantised;

/// How far off, in metres, an opening in the wall a hunter is stopped at is still a door it is at.
const OPENING_REACH_M: f32 = 1.0;

/// What a step presses into its wall, in parts of `FULL_INPUT`: more than rounding a wish to whole parts of a facing
/// takes from any direction, so that no facing sends the walker off the wall.
const PRESS: f32 = 1.0;

/// The move of the walker in `state` at a door, facing as `wish` has it: `None` unless it is stopped along an axis it
/// wishes to go, by a wall that has, within reach along it, an opening one lane wide that the body fits: room for one
/// body and not for two abreast, as deep as the body is long, and with a free way to it along the wall. One whose wish
/// across that wall is at least its wish along it is held by the wall, and steps along it at full pace to the nearest
/// such opening; of two as near, that in the wall across x, and the one at the lower coordinate, which the first step
/// makes the nearer. Any other goes by its `wish`, so that one sliding along a wall is not turned back to a door it
/// has passed.
///
/// A walker no faster into its wall than twice what a step presses is taken as stopped, so that one a step's press is
/// still taking up to the wall goes on. A held walker clear of its wall is faster than that a tick after it sets off
/// or turns about, whether of itself or out of a push that held it.
///
/// At most 1,230 voxels are read for a body of 0.7 m across and 1.8 m high: on each of two axes 45 for what stops
/// it, 30 for the wall's face, 30 for the sides and through of each of 6 openings and 360 for the ways to them. That
/// is a body in 3 columns on both axes; one in 2 on either has a seventh opening in reach there, and reads less in
/// all.
pub(crate) fn to_a_door(
    habitus: &MorkHabitus,
    state: &ActorState,
    wish: MoveInput,
    solids: &impl Solids,
) -> Option<MoveInput> {
    let full = f32::from(FULL_INPUT);
    let pressed = 2.0 * PRESS / full * habitus.walk_speed;
    let [wish_x, wish_z] = wish_direction(wish);
    let mut at_door = false;
    let mut nearest: Option<(f32, [f32; 2])> = None;
    for (axis, along, toward, beside) in [(0, 2, wish_x, wish_z), (2, 0, wish_z, wish_x)] {
        if toward == 0.0 || !(0.0..=pressed).contains(&(state.velocity[axis] * toward.signum())) {
            continue;
        }
        let mut by = [0.0; 3];
        by[axis] = VOXEL_METRES.copysign(toward);
        if !state.position.moved(by).is_some_and(|there| overlaps_solid(habitus, &there, solids)) {
            continue;
        }
        let Some((off, side)) = opening(habitus, state, toward > 0.0, [axis, along], solids) else { continue };
        at_door = true;
        // The wall holds one whose wish it takes the larger part of; any other slides along it by its wish.
        if toward.abs() >= beside.abs() && nearest.is_none_or(|(least, _)| off < least) {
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

/// The nearest such opening within reach along `along` in the wall ahead of the walker across `axis`, up it where
/// `up_axis`: how far the walker's middle is outside it, in metres, and which way along the wall its middle lies.
#[allow(clippy::cast_possible_truncation)] // a few voxels of a body or of the reach
fn opening(
    habitus: &MorkHabitus,
    state: &ActorState,
    up_axis: bool,
    [axis, along]: [usize; 2],
    solids: &impl Solids,
) -> Option<(f32, f32)> {
    let voxels = |metres: f32| (metres / VOXEL_METRES).ceil() as i32;
    let here = state.position.voxel();
    // The walker's middle on an axis, or its feet, in voxels from the low face of the voxel they are in.
    let within = |axis: usize| (state.position.offset[axis] / VOXEL_METRES).fract();
    let radius = habitus.radius / VOXEL_METRES;
    // The voxels the body overlaps on a level axis, and in height, counted from the one its position is in.
    let spans = |axis: usize| (within(axis) - radius).floor() as i32..(within(axis) + radius).ceil() as i32;
    let rows = 0..(within(1) + habitus.height / VOXEL_METRES).ceil() as i32;
    // Whether the column `column` along the wall of the layer `layer` across it is free for all the body's height.
    let free = |layer: i32, column: i32| {
        rows.clone().all(|up| {
            let mut voxel = [0, here[1] + up, 0];
            (voxel[axis], voxel[along]) = (here[axis] + layer, here[along] + column);
            !solids.solid(voxel)
        })
    };
    let step = if up_axis { 1 } else { -1 };
    // The wall's face: the first layer at the body's leading edge or past it with something in the body's way.
    let lead = (within(axis) + if up_axis { radius } else { -radius }).floor() as i32;
    let face = [lead, lead + step].into_iter().find(|&layer| !spans(along).all(|column| free(layer, column)))?;
    let (body, middle) = (spans(along), within(along));
    let (fits, two_abreast) = (voxels(2.0 * habitus.radius), voxels(4.0 * habitus.radius));
    let reach = voxels(OPENING_REACH_M);
    let mut nearest: Option<(f32, f32)> = None;
    // By place and then by width, so that of two as near the lower is the one found first.
    for from in -reach - two_abreast..=reach + 1 {
        for width in (fits..two_abreast).filter(|width| from >= -reach - width) {
            #[allow(clippy::cast_precision_loss)] // a few voxels
            let (low, high) = (from as f32, (from + width) as f32);
            let off = (low - middle).max(middle - high) * VOXEL_METRES;
            let opening = from..from + width;
            if off <= OPENING_REACH_M
                && nearest.is_none_or(|(least, _)| off < least)
                && !free(face, from - 1)
                && !free(face, from + width)
                && (0..fits).all(|deeper| opening.clone().all(|column| free(face + step * deeper, column)))
                && spans(axis).filter(|&layer| (face - layer) * step > 0).all(|layer| {
                    (body.start.min(opening.start)..body.end.max(opening.end)).all(|column| free(layer, column))
                })
            {
                nearest = Some((off, (f32::midpoint(low, high) - middle).signum()));
            }
        }
    }
    nearest
}
