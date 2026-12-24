//! Grounds made to catch a cheaper step: each is one on which a choice that saves sweeps changes what a body does,
//! and each is asked turned to all four sides.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "made-up grounds and starts a few metres wide"
)]

use super::patches::Store;
use super::tests::ground_of;
use super::walk_tests::{World, ahead, lie, metres, player, position, under};
use super::*;
use crate::content::MorkHabitus;
use crate::movement::ActorState;

const EAST: u16 = 16_384;
const SIDES: [u16; 4] = [0, 1, 2, 3];

/// A place or a direction along x and z, turned by `quarters`.
fn turned([x, z]: [f64; 2], quarters: u16) -> [f64; 2] {
    (0..quarters).fold([x, z], |[x, z], _| [-z, x])
}

/// The place that `turned` takes to `at`.
fn unturned(at: [f64; 2], quarters: u16) -> [f64; 2] {
    turned(at, (4 - quarters) % 4)
}

/// The yaw that leads where east leads, turned by `quarters`.
fn east(quarters: u16) -> u16 {
    EAST.wrapping_sub(quarters.wrapping_mul(EAST))
}

/// Feet at `[x, z]` turned by `quarters`, at the height `y`, in metres.
fn feet([x, z]: [f32; 2], y: f32, quarters: u16) -> [f32; 3] {
    let [x, z] = turned([f64::from(x), f64::from(z)], quarters);
    [x as f32, y, z as f32]
}

/// Ground of 27 degrees up to x = 0, then a strip of 56 degrees that rises to level with y = 0 in 44 mm, then gentle.
fn strip(quarters: u16) -> Store {
    // In 256ths of a voxel at the corners, by cell: the three planes.
    ground_of([-2; 3], [2; 3], move |[x, y, z]| {
        let [x, _] = unturned([x, z], quarters);
        let (x, y) = ((x / 4.0).floor(), (y / 4.0).floor());
        let d = if x <= 0.0 {
            -33.0 + 500.0 * x - 1000.0 * y - if y > 0.0 { 5000.0 } else { 0.0 }
        } else if y <= 0.0 {
            -33.0 + 1500.0 * x - 1000.0 * y
        } else {
            -33.0 + 1500.0 * x - 30_000.0 * y
        };
        d / 256.0
    })
}

/// The one landing within both bounds of a climb lies just inside the strip.
#[test]
fn a_steep_strip_that_is_landed_on_just_inside_is_crossed() {
    // A half turn bends the planes otherwise, as a cell's tetrahedra share one diagonal.
    for quarters in [0, 1] {
        let ground = strip(quarters);
        for (speed, before) in [3.0, 5.0].into_iter().flat_map(|s| [0.0085, 0.020, 0.033].map(|b| (s, b))) {
            let habitus = MorkHabitus { walk_speed: speed, ground_acceleration: 150.0, ..player() };
            let mut state = lie(&ground, &habitus, feet([-before - habitus.radius, 1.0], 1.0, quarters));
            let mut world = World::new(&ground, habitus, 30);
            let front = |state: &ActorState| {
                let [x, _, z] = metres(state);
                unturned([f64::from(x), f64::from(z)], quarters)[0] + f64::from(habitus.radius)
            };
            for _ in 0..60 {
                state = world.step(&state, ahead(east(quarters)));
                if front(&state) > 1.5 {
                    break;
                }
            }
            let front = front(&state);
            assert!(front > 1.0, "{quarters}: from {before} m before the strip at {speed} m/s, held at {front}");
        }
    }
}

/// A body on ground of 63 degrees slides down and sideways toward a wall. It meets the wall with some of its way down
/// spent: past what a slope at the limit sinks, it is not borne, and short of it, it is.
#[test]
fn a_wall_beside_a_body_on_a_steep_slope_bears_it_only_where_it_is_met_at_once() {
    // The wall's face is a chunk's border, or lies 2 m on, within a chunk.
    for (quarters, wall) in SIDES.into_iter().flat_map(|q| [(q, 0), (q, 2)]) {
        for (gap, bears) in [(0.004, true), (0.006, false)] {
            let mut ground = under(|x, z| 2.0 * (unturned([x, z], quarters)[0] - f64::from(wall) * 2.0));
            for z in -4..12 {
                let [x, z] = turned([f64::from(wall) * 2.0 - 0.5, f64::from(z) + 0.5], quarters);
                ground.set_mark([x.floor() as i32, 2, z.floor() as i32], Some(Mark::Whole));
            }
            let habitus = MorkHabitus { radius: 0.25, air_acceleration: 0.0, ..player() };
            // A unit over where its uphill side rests.
            let at = feet([wall as f32 + gap + 0.25, 1.0], 2.0 * (gap + 0.5) + 0.000_001, quarters);
            let state = ActorState { position: position(at), ..ActorState::default() };
            let mut world = World::new(&ground, habitus, 30);
            let case = format!("turned {quarters}, wall at {wall}, gap {gap}");
            assert!(!overlaps(&mut world.cells, &habitus, &state.position, &ground), "{case}");
            // The step's tick takes the body into the corner, so the question where it is now is promotion's.
            assert_eq!(world.promotes(&state), bears, "{case}");
        }
    }
}
