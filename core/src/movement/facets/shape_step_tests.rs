//! The step on roofs of slants and beside posts and panels: what bears the feet, what stops a body, and how it goes
//! over a roof and through a hole in it.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "made-up roofs a few metres wide"
)]

use super::patches::Store;
use super::step_tests::walk_checked;
use super::walk_tests::{World, ahead, lie, metres, player, position, under};
use super::*;
use crate::movement::{ActorState, MoveInput};
use crate::world::block::Facing;
use crate::world::coords::VOXEL_METRES;
use crate::world::shape::SolidShape;

/// Rows of slants from an eave to the ridge.
const ROWS: i32 = 8;
/// The voxel row of the lower eave, along z.
const EAVE: i32 = -8;
/// The voxel layer of the eaves, right over the ground.
const FLOOR: i32 = 4;
/// Half the roof's length along x.
const HALF: i32 = 8;
const NORTH: u16 = 0;
const SOUTH: u16 = 32_768;

const POS_Z: Facing = Facing::of_turns(0).expect("a quarter");
const POS_X: Facing = Facing::of_turns(1).expect("a quarter");
const NEG_Z: Facing = Facing::of_turns(2).expect("a quarter");

fn slant(uphill: Facing) -> Mark {
    Mark::Shaped(SolidShape::Slant(uphill))
}

/// Flat ground with the slants of a gable over it: up along z to the ridge at z = 0, and down again.
pub(super) fn roof() -> Store {
    let mut ground = under(|_, _| f64::from(FLOOR));
    for row in 0..ROWS {
        for x in -HALF..HALF {
            ground.set_mark([x, FLOOR + row, EAVE + row], Some(slant(POS_Z)));
            ground.set_mark([x, FLOOR + row, -EAVE - 1 - row], Some(slant(NEG_Z)));
        }
    }
    ground
}

/// The height in units of the gable's surface over the ground under a box of `radius` metres whose middle is at `z`.
fn on_roof(z: f32, radius: f32) -> i32 {
    let middle = (f64::from(z) * f64::from(METRE)).round() as i32;
    let radius = (radius * METRE as f32).round() as i32;
    let nearest = (middle.abs() - radius).max(0);
    (ROWS * VOXEL - nearest).max(0)
}

fn feet(state: &ActorState) -> i32 {
    (f64::from(metres(state)[1]) * f64::from(METRE)).round() as i32
}

/// What rounding a place to `f32` metres may hide.
const ROUNDED: i32 = 4;

#[test]
fn a_roof_is_walked_from_eave_to_ridge_and_down_on_its_surface_in_every_tick() {
    let (ground, body) = (roof(), player());
    for (hz, yaw, from) in [(30, NORTH, -5.0), (1000, NORTH, -5.0), (30, SOUTH, 5.0), (1000, SOUTH, 5.0)] {
        let start = lie(&ground, &body, [0.0, 7.0, from]);
        let mut world = World::new(&ground, body, hz);
        // As far as the ground is held.
        let states = world.run(start, ahead(yaw), 2.0);
        let mut highest = 0;
        for (tick, state) in states.iter().enumerate() {
            let height = feet(state) - FLOOR * VOXEL;
            highest = highest.max(height);
            assert!(state.grounded, "{hz} Hz, tick {tick}: {state:?}");
            let expected = on_roof(metres(state)[2], body.radius);
            assert!((height - expected).abs() <= ROUNDED, "{hz} Hz, tick {tick}: at {height}, the roof at {expected}");
        }
        assert_eq!(highest, ROWS * VOXEL, "{hz} Hz: over the ridge");
        let end = metres(states.last().expect("ticks"))[2];
        assert!(end * from < 0.0 && end.abs() > 4.5, "{hz} Hz: down the other side to {end}");
    }
}

#[test]
fn one_block_up_from_a_roof_is_stepped_and_two_are_not() {
    for (blocks, climbs) in [(1, true), (2, false)] {
        for hz in [30, 1000] {
            let mut ground = roof();
            let row = 3;
            for x in -HALF..HALF {
                for up in 0..blocks {
                    ground.set_mark([x, FLOOR + row + up, EAVE + row], Some(Mark::Whole));
                }
            }
            let start = lie(&ground, &player(), [0.0, 7.0, -5.0]);
            let mut world = World::new(&ground, player(), hz);
            let (end, spy) = walk_checked(&mut world, &ground, start, ahead(NORTH), 2 * hz as usize);
            let wall = (EAVE + row) as f32 * VOXEL_METRES;
            let past = metres(&end)[2] > wall;
            assert_eq!((past, !spy.stepped.is_empty()), (climbs, climbs), "{blocks} blocks at {hz} Hz: {end:?}");
            if !climbs {
                assert!((metres(&end)[2] + player().radius - wall).abs() < 1e-3, "stands at the wall: {end:?}");
            }
        }
    }
}

#[test]
fn a_body_halfway_up_a_slant_steps_onto_a_block_beside_it() {
    // Over a loft a slant bears the feet as a block with nothing under it does, also where they are between the planes.
    let row = 3;
    for (blocks, climbs) in [(1, true), (2, false)] {
        let mut ground = roof();
        for x in 3..HALF {
            for up in 0..blocks {
                ground.set_mark([x, FLOOR + row + up, EAVE + row], Some(Mark::Whole));
            }
        }
        let halfway = ((EAVE + row) as f32 + 0.5) * VOXEL_METRES;
        let start = lie(&ground, &player(), [0.6, 7.0, halfway - player().radius]);
        let floor = (FLOOR + row) * VOXEL;
        assert!((feet(&start) - floor - VOXEL / 2).abs() <= ROUNDED, "halfway up the slant: {start:?}");
        let mut world = World::new(&ground, player(), 30);
        let (end, spy) = walk_checked(&mut world, &ground, start, ahead(16_384), 20);
        assert_eq!(!spy.stepped.is_empty(), climbs, "{blocks} blocks: {end:?}");
        if climbs {
            assert!((feet(&end) - floor - VOXEL).abs() <= ROUNDED, "on the block: {end:?}");
        }
    }
}

#[test]
fn a_jump_under_a_roof_ends_at_its_bottom() {
    for uphill in Facing::all() {
        let mut ground = under(|_, _| f64::from(FLOOR));
        // The first layer a player stands under.
        let layer = FLOOR + (player().height / VOXEL_METRES).ceil() as i32;
        for x in -4..4 {
            for z in -4..4 {
                ground.set_mark([x, layer, z], Some(slant(uphill)));
            }
        }
        let start = lie(&ground, &player(), [0.0, FLOOR as f32 * VOXEL_METRES + 0.05, 0.0]);
        let mut world = World::new(&ground, player(), 1000);
        let states = world.run(start, MoveInput { jump: true, ..MoveInput::neutral() }, 0.3);
        let highest = states.iter().map(feet).max().expect("ticks");
        let tall = (player().height * METRE as f32).round() as i32;
        assert!((highest + tall - layer * VOXEL).abs() <= ROUNDED, "{uphill:?}: the head came to {}", highest + tall);
    }
}

#[test]
fn a_body_passes_a_post_and_a_panel_a_centimetre_away_and_is_stopped_a_centimetre_in() {
    let mut ground = under(|_, _| f64::from(FLOOR));
    // The solid's low side along x, in sixteenths of the voxel at x = 0.
    let shapes = [(SolidShape::Post, 5.0), (SolidShape::Panel(POS_X), 14.0)];
    for (shape, side) in shapes {
        let side = side / 16.0 * VOXEL_METRES - player().radius;
        for (gap, passes) in [(0.01, true), (-0.01, false)] {
            let from = [side - gap, 3.0, -1.5];
            let ends = [Some(Mark::Shaped(shape)), None].map(|mark| {
                for up in 0..5 {
                    ground.set_mark([0, FLOOR + up, 0], mark);
                }
                let start = lie(&ground, &player(), from);
                World::new(&ground, player(), 30).run(start, ahead(NORTH), 1.0)
            });
            let end = metres(ends[0].last().expect("ticks"));
            if passes {
                assert_eq!(ends[0], ends[1], "{shape:?}: as if nothing stood there");
                assert!(end[2] > 1.0, "{shape:?}: past it, {end:?}");
            } else {
                assert!(end[2] < 0.25, "{shape:?}: stopped, {end:?}");
            }
        }
    }
}

#[test]
fn a_body_beside_a_panel_or_a_post_is_not_on_it() {
    let shapes = [(SolidShape::Post, 5.0), (SolidShape::Panel(POS_X), 14.0)];
    for (shape, side) in shapes {
        let mut ground = under(|_, _| f64::from(FLOOR));
        ground.set_mark([0, FLOOR, 0], Some(Mark::Shaped(shape)));
        let side = side / 16.0 * VOXEL_METRES - player().radius;
        for (gap, layer) in [(0.01, FLOOR), (-0.01, FLOOR + 1)] {
            let start = ActorState { position: position([side - gap, 3.2, 0.25]), ..ActorState::default() };
            let states = World::new(&ground, player(), 30).run(start, MoveInput::neutral(), 1.0);
            let end = states.last().expect("ticks");
            assert!(end.grounded, "{shape:?}: {end:?}");
            assert!((feet(end) - layer * VOXEL).abs() <= ROUNDED, "{shape:?}, {gap} m beside it: {end:?}");
        }
    }
}

#[test]
fn a_body_falls_through_a_hole_of_two_by_two_and_not_through_one() {
    for (wide, falls) in [(1, false), (2, true)] {
        let mut ground = roof();
        // Rows high enough to stand under.
        for row in 5..5 + wide {
            for x in 0..wide {
                ground.set_mark([x, FLOOR + row, EAVE + row], None);
            }
        }
        let middle = |low: i32| (low as f32 + wide as f32 / 2.0) * VOXEL_METRES;
        let from = position([middle(0), 7.0, middle(EAVE + 5)]);
        let start = ActorState { position: from, ..ActorState::default() };
        for hz in [30, 1000] {
            let states = World::new(&ground, player(), hz).run(start, MoveInput::neutral(), 2.0);
            let end = states.last().expect("ticks");
            assert!(end.grounded, "{wide} wide at {hz} Hz: {end:?}");
            assert_eq!((feet(end) - FLOOR * VOXEL).abs() <= ROUNDED, falls, "{wide} wide at {hz} Hz: {end:?}");
        }
    }
}

/// What a floor's column may be made of.
fn makings() -> Vec<Option<Mark>> {
    let mut all = vec![None, Some(Mark::Whole)];
    all.extend(SolidShape::all().map(|shape| Some(Mark::Shaped(shape))));
    all
}

#[test]
fn a_step_up_is_the_same_from_every_floor_that_bears_the_feet() {
    let (mut bearing, mut near) = (0, 0);
    // A floor in the ground's top layer, and one a block over it.
    for layer in [FLOOR - 1, FLOOR] {
        for one in makings() {
            for other in makings() {
                for (blocks, climbs) in [(1, true), (2, false)] {
                    let mut ground = under(|_, _| f64::from(FLOOR));
                    // Rows of the two along the way, so that the feet are over both and between them.
                    for z in -4..2 {
                        for x in -4..4_i32 {
                            let mark = if x.rem_euclid(2) == 0 { one } else { other };
                            // On the ground a column of nothing is open: its floor is that of the column beside it.
                            ground.set_mark([x, layer, z], mark);
                        }
                    }
                    for x in -4..4 {
                        for up in 0..=(layer - FLOOR + 1 + blocks) {
                            ground.set_mark([x, FLOOR - 1 + up, 2], Some(Mark::Whole));
                        }
                    }
                    let top = (layer + 1) * VOXEL;
                    let start = lie(&ground, &player(), [0.1, 6.0, 1.0 - player().radius - 0.05]);
                    let at = format!("{one:?} and {other:?} in layer {layer}, {blocks} blocks up, from {start:?}");
                    // What stands on a slope's flank or on the ground beside open columns is not on this floor.
                    if (feet(&start) - top).abs() > ROUNDED {
                        near += 1;
                        continue;
                    }
                    bearing += 1;
                    let mut world = World::new(&ground, player(), 30);
                    let (end, spy) = walk_checked(&mut world, &ground, start, ahead(NORTH), 8);
                    assert_eq!(!spy.stepped.is_empty(), climbs, "{at}");
                    let rose = feet(&end) - top;
                    assert!((rose - if climbs { VOXEL } else { 0 }).abs() <= ROUNDED, "{at}: rose {rose}");
                }
            }
        }
    }
    assert!(bearing > 300 && near > 0, "{bearing} floors at the plane, {near} under it");
}

#[test]
fn a_shape_beside_the_feet_does_not_count_and_one_under_them_counts_as_a_cube() {
    // Flat up to z = 4 and steeply down from there, so that a block over the ground at z = 3 is one up, and one beside
    // it at z = 4 has nothing under it, which counts as two.
    let falling = || under(|_, z| f64::from(FLOOR) - (z - 4.0).max(0.0) * 1.5);
    let panel = SolidShape::Panel(POS_Z);
    // A post's bar begins behind the cube's edge, so one whose bar the feet will come onto is not met by the step.
    for (shape, low, gap, steps) in
        [(SolidShape::Post, 5.0, 0.01, true), (panel, 14.0, 0.01, true), (panel, 14.0, -0.01, false)]
    {
        let mut ground = falling();
        for x in 4..8 {
            ground.set_mark([x, FLOOR, 3], Some(Mark::Whole));
            ground.set_mark([x, FLOOR, 4], Some(Mark::Shaped(shape)));
        }
        let z = (4.0 + low / 16.0) * VOXEL_METRES - player().radius - gap;
        let start = lie(&ground, &player(), [1.5, 4.0, z]);
        let mut world = World::new(&ground, player(), 30);
        let (end, spy) = walk_checked(&mut world, &ground, start, ahead(16_384), 15);
        assert_eq!(!spy.stepped.is_empty(), steps, "{shape:?}, {gap} m beside it: {end:?}");
    }
}
