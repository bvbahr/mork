//! The faceted walk on both patches, pinned across builds.

#![allow(clippy::cast_precision_loss, reason = "a patch's few voxels, in metres")]

use super::patches::{CALM, ROUGH, WIDTH};
use super::walk_tests::{kind, position};
use super::*;
use crate::movement::{ActorState, MoveInput};
use crate::world::coords::VOXEL_METRES;
use crate::world::hash::{OFFSET_BASIS, fnv1a_step};

/// One digest, FNV-1a over the little-endian bytes, of every field of the actor after each tick of walks and jumps
/// let down onto the strewn patches: what must come out the same on every host (D-276Z5EFVMZJ73CIW). A change that
/// moves it is reviewed against these walks; the figure is no platform's output.
#[test]
fn the_facet_step_is_pinned_across_builds() {
    let mut bytes: Vec<u8> = Vec::new();
    let mut walked = 0.0;
    let mut cells = Cells::new(Limit::FIFTY_DEGREES);
    for patch in [&ROUGH, &CALM] {
        let ground = patch.store(true);
        let [x, y, z] = patch.origin.map(|voxel| voxel as f32 * VOXEL_METRES);
        let half = WIDTH as f32 * VOXEL_METRES / 2.0;
        let over = y + patch.height as f32 * VOXEL_METRES;
        for (name, hz) in [("player", 30), ("zombie_1", 60)] {
            let habitus = kind(name);
            let reach = Reach::of(&habitus, hz, Limit::FIFTY_DEGREES);
            // A heading for each second, the first of them after the fall.
            for (nth, yaw) in [3_000_u16, 25_000, 47_000, 60_000].into_iter().enumerate() {
                let from = [x + half + 1.3 * nth as f32 - 2.0, over, z + half - 0.9 * nth as f32];
                let mut state = ActorState { position: position(from), ..ActorState::default() };
                for tick in 0..hz * 4 {
                    let walking = tick >= hz * 2;
                    let input = MoveInput {
                        forward: if walking { 127 } else { 0 },
                        yaw: yaw.wrapping_add(u16::try_from(tick / (hz / 2)).expect("a few") * 3_000),
                        jump: walking && tick % hz == 0,
                        ..MoveInput::neutral()
                    };
                    let next = step_jumping(&mut cells, &reach, &state, input, &ground, &mut ());
                    let [dx, _, dz] = state.position.to(&next.position);
                    walked += dx.hypot(dz);
                    state = next;
                    bytes.extend(state.position.chunk.into_iter().flat_map(i32::to_le_bytes));
                    let floats = state.position.offset.into_iter().chain(state.velocity);
                    bytes.extend(floats.flat_map(|float| float.to_bits().to_le_bytes()));
                    bytes.push(u8::from(state.grounded));
                }
            }
        }
    }
    assert!(walked > 40.0, "the walks go somewhere: {walked} m");
    let digest = bytes.into_iter().fold(OFFSET_BASIS, fnv1a_step);
    assert_eq!(digest, 4_331_550_345_354_513_511);
}
