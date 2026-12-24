//! The door a hunter that finds no routes gives way at (D-RKBGQLEFAYO4LGIZ). No route says that it goes there, so it
//! looks along the wall that stops it: two bodies pushed apart across a lane, or a pack behind one, would otherwise
//! hold it at the mouth. A wall with no opening keeps the push.

use mork_core::content::MorkHabitus;
use mork_core::movement::{ActorState, MoveInput, Solids, overlaps_solid, wish_direction};
use mork_core::world::coords::VOXEL_METRES;

/// How far off, in metres, an opening in the wall a hunter is stopped at is still a door it is at.
const OPENING_REACH_M: f32 = 1.0;

/// Whether the walker in `state` is stopped along an axis it wishes to go, by a wall that has, within reach along it,
/// an opening one lane wide that the body fits: room for one body and not for two abreast, as deep as the body is
/// long, and with a free way to it along the wall. At most 1,230 voxels are read for a body of 0.7 m across and
/// 1.8 m high: on each of two axes 45 for what stops it, 30 for the wall's face, 30 for the sides and through of
/// each of 6 openings and 360 for the ways to them. That is a body in 3 columns on both axes; one in 2 on either has
/// a seventh opening in reach there, and reads less in all.
pub(crate) fn at_a_door(habitus: &MorkHabitus, state: &ActorState, wish: MoveInput, solids: &impl Solids) -> bool {
    let [wish_x, wish_z] = wish_direction(wish);
    [(0, 2, wish_x), (2, 0, wish_z)].into_iter().any(|(axis, along, wish)| {
        if wish == 0.0 || state.velocity[axis] != 0.0 {
            return false;
        }
        let towards = |metres: f32| {
            let mut by = [0.0; 3];
            by[axis] = metres.copysign(wish);
            state.position.moved(by)
        };
        towards(VOXEL_METRES).is_some_and(|there| overlaps_solid(habitus, &there, solids))
            && opening(habitus, state, wish > 0.0, [axis, along], solids)
    })
}

/// Whether the wall ahead of the walker across `axis`, up it where `up_axis`, has such an opening within reach of it
/// along `along`.
#[allow(clippy::cast_possible_truncation)] // a few voxels of a body or of the reach
fn opening(
    habitus: &MorkHabitus,
    state: &ActorState,
    up_axis: bool,
    [axis, along]: [usize; 2],
    solids: &impl Solids,
) -> bool {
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
    let Some(face) = [lead, lead + step].into_iter().find(|&layer| !spans(along).all(|column| free(layer, column)))
    else {
        return false;
    };
    let (body, middle) = (spans(along), within(along));
    let (fits, two_abreast) = (voxels(2.0 * habitus.radius), voxels(4.0 * habitus.radius));
    (fits..two_abreast).any(|width| {
        let reach = voxels(OPENING_REACH_M);
        (-reach - width..=reach + 1).any(|from| {
            #[allow(clippy::cast_precision_loss)] // a few voxels
            let off = (from as f32 - middle).max(middle - (from + width) as f32) * VOXEL_METRES;
            let opening = from..from + width;
            off <= OPENING_REACH_M
                && !free(face, from - 1)
                && !free(face, from + width)
                && (0..fits).all(|deeper| opening.clone().all(|column| free(face + step * deeper, column)))
                && spans(axis).filter(|&layer| (face - layer) * step > 0).all(|layer| {
                    (body.start.min(opening.start)..body.end.max(opening.end)).all(|column| free(layer, column))
                })
        })
    })
}
