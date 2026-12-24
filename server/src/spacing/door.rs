//! The door a hunter that finds no routes gives way at (D-RKBGQLEFAYO4LGIZ). No route says that it goes there, so it
//! looks along the wall that stops it: two bodies pushed apart across a lane, or a pack behind one, would otherwise
//! hold it at the mouth. A wall with no opening keeps the push.

use mork_core::content::MorkHabitus;
use mork_core::movement::{ActorState, MoveInput, Solids, overlaps_solid, wish_direction};
use mork_core::world::coords::VOXEL_METRES;

/// How far off, in metres, an opening in the wall a hunter is stopped at is still a door it is at.
const OPENING_REACH_M: f32 = 1.0;

/// Whether the walker in `state` is stopped along an axis it wishes to go, by a wall that has, within reach along it,
/// an opening one lane wide that the body fits: room for one body and not for two abreast.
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
            && towards(habitus.radius + VOXEL_METRES)
                .is_some_and(|wall| opening(habitus, state, wall.voxel()[axis], [axis, along], solids))
    })
}

/// Whether the layer `wall` of voxels across `axis` has such an opening, at the walker's height and within reach of
/// it along `along`.
fn opening(
    habitus: &MorkHabitus,
    state: &ActorState,
    wall: i32,
    [axis, along]: [usize; 2],
    solids: &impl Solids,
) -> bool {
    #[allow(clippy::cast_possible_truncation)] // a few voxels of a body or of the reach
    let voxels = |metres: f32| (metres / VOXEL_METRES).ceil() as i32;
    let here = state.position.voxel();
    let open = |across: i32| {
        (0..voxels(habitus.height)).all(|up| {
            let mut voxel = [0, here[1] + up, 0];
            (voxel[axis], voxel[along]) = (wall, across);
            !solids.solid(voxel)
        })
    };
    // The body's middle along the wall, in voxels from the low face of the voxel it is in.
    let middle = (state.position.offset[along] / VOXEL_METRES).fract();
    let (fits, two_abreast) = (voxels(2.0 * habitus.radius), voxels(4.0 * habitus.radius));
    (fits..two_abreast).any(|width| {
        let reach = voxels(OPENING_REACH_M);
        (-reach - width..=reach + 1).any(|from| {
            #[allow(clippy::cast_precision_loss)] // a few voxels
            let off = (from as f32 - middle).max(middle - (from + width) as f32) * VOXEL_METRES;
            let first = here[along] + from;
            off <= OPENING_REACH_M && !open(first - 1) && !open(first + width) && (first..first + width).all(open)
        })
    })
}
