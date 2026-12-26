//! Grounds made to catch a cheaper step: each is one on which a choice that saves sweeps changes what a body does,
//! and each is asked turned to all four sides.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::manual_midpoint,
    reason = "made-up grounds and starts a few metres wide"
)]

use super::patches::{ROUGH, Store};
use super::step::Walker;
use super::tests::{Rng, ground_of, scale, seed};
use super::walk_tests::{World, ahead, kind, lie, metres, player, position, striding, tan, under};
use super::*;
use crate::content::MorkHabitus;
use crate::movement::{ActorState, MoveInput};

const SIDES: [u16; 4] = [0, 1, 2, 3];
/// The four sides, and each of them mirrored.
pub(super) const FORMS: [u16; 8] = [0, 1, 2, 3, 4, 5, 6, 7];

/// A place or a direction along x and z in the form `form` of eight: turned by its quarters, and from four on
/// mirrored in x after.
pub(super) fn turned([x, z]: [f64; 2], form: u16) -> [f64; 2] {
    let [x, z] = (0..form % 4).fold([x, z], |[x, z], _| [-z, x]);
    [if form < 4 { x } else { -x }, z]
}

/// The place that `turned` takes to `at`.
pub(super) fn unturned([x, z]: [f64; 2], form: u16) -> [f64; 2] {
    let at = [if form < 4 { x } else { -x }, z];
    (0..(4 - form % 4) % 4).fold(at, |[x, z], _| [-z, x])
}

/// The yaw that leads where east leads, in `form`.
fn east(form: u16) -> u16 {
    let [x, z] = turned([1.0, 0.0], form);
    (x.atan2(z) / std::f64::consts::TAU * 65536.0).rem_euclid(65536.0).round() as u16
}

/// Feet at `[x, z]` in `form`, at the height `y`, in metres.
pub(super) fn feet([x, z]: [f32; 2], y: f32, form: u16) -> [f32; 3] {
    let [x, z] = turned([f64::from(x), f64::from(z)], form);
    [x as f32, y, z as f32]
}

/// Marks whole the voxels of `ground` at the height `y` whose middles are at `[x, z]` in `form`.
pub(super) fn block(ground: &mut Store, [x, z]: [i32; 2], y: i32, form: u16) {
    let [x, z] = turned([f64::from(x) + 0.5, f64::from(z) + 0.5], form);
    ground.set_mark([x.floor() as i32, y, z.floor() as i32], Some(Mark::Whole));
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

/// How far a body that starts `before` m before a strip at x = 0 gets its front, walking at it for two seconds.
fn crossed(ground: &Store, habitus: MorkHabitus, before: f32, form: u16) -> f64 {
    let mut state = lie(ground, &habitus, feet([-before - habitus.radius, 1.0], 1.0, form));
    let mut world = World::new(ground, habitus, 30);
    let front = |state: &ActorState| {
        let [x, _, z] = metres(state);
        unturned([f64::from(x), f64::from(z)], form)[0] + f64::from(habitus.radius)
    };
    for _ in 0..60 {
        state = world.step(&state, ahead(east(form)));
        if front(&state) > 1.5 {
            break;
        }
    }
    front(&state)
}

/// The one landing within both bounds of a climb lies just inside the strip.
#[test]
fn a_steep_strip_that_is_landed_on_just_inside_is_crossed() {
    // A half turn bends the planes otherwise, as a cell's tetrahedra share one diagonal.
    for quarters in SIDES {
        let ground = strip(quarters);
        for (speed, before) in [3.0, 5.0].into_iter().flat_map(|s| [0.0085, 0.020, 0.033].map(|b| (s, b))) {
            let habitus = MorkHabitus { walk_speed: speed, ground_acceleration: 150.0, ..player() };
            // On the planes as a half turn bends them, no climb lands from the nearest start, today's neither.
            if quarters >= 2 && before < 0.01 {
                continue;
            }
            let front = crossed(&ground, habitus, before, quarters);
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

/// The first of DESIGN.md's section 5: a wall that only a raised head meets does not hold a fall in the air.
#[test]
fn a_fall_is_not_held_by_what_only_a_raised_head_meets() {
    let mut fell = 0;
    for form in FORMS {
        let mut ground = under(|x, z| {
            let [x, z] = unturned([x, z], form);
            3.0 - x - z + 2.0 * (x - z).abs()
        });
        for x in -8..16 {
            for y in 4..12 {
                for z in 3..5 {
                    block(&mut ground, [x, z], y, form);
                }
            }
        }
        for (hz, gravity) in [(10, 18.75), (30, 24.0)] {
            for gap in [0.03125, 0.005, 0.009] {
                let habitus = MorkHabitus { radius: 0.25, height: 2.0 - gap, gravity, ..player() };
                let start = ActorState { position: position(feet([1.25, 1.25], 0.0, form)), ..ActorState::default() };
                let mut world = World::new(&ground, habitus, hz);
                // The mirrored forms bend the planes otherwise, and some of them leave no room to start in.
                if overlaps(&mut world.cells, &habitus, &start.position, &ground) {
                    continue;
                }
                fell += 1;
                let states = world.run(start, MoveInput::neutral(), 1.0);
                let end = states.last().expect("ticks");
                assert!(end.grounded || metres(end)[1] < -0.1, "form {form}, {hz} Hz, gap {gap}: hangs at {end:?}");
            }
        }
    }
    println!("{fell} of 48 starts fell");
    assert!(fell >= 24, "{fell}");
}

/// The second: a block over the way of a climb stops it where the head comes to it, not before.
#[test]
fn a_walk_goes_on_under_what_only_a_raised_head_meets() {
    for form in FORMS {
        let mut ground = under(|x, z| {
            let [x, z] = unturned([x, z], form);
            0.5 * (x + z) - 2.0
        });
        for x in 3..5 {
            for z in -4..8 {
                block(&mut ground, [x, z], 4, form);
            }
        }
        let habitus = MorkHabitus { height: 1.695_312_5, radius: 0.25, ..striding(0.1) };
        let edge = 1.5 - 1.0 / 2048.0;
        let on = 0.5 * (edge + 1.0) - 1.0 + 1e-5;
        let at = feet([edge - 0.25, 0.75], on, form);
        let start = ActorState { position: position(at), grounded: true, ..ActorState::default() };
        let end = World::new(&ground, habitus, 30).step(&start, ahead(east(form)));
        let went = start.position.to(&end.position);
        let [x, z] = turned([1.0, 0.0], form);
        let along = f64::from(went[0]) * x + f64::from(went[2]) * z;
        assert!(along >= 0.099, "form {form}: {along} of 0.1 m");
    }
}

/// A strip of 54 degrees, 4 cm wide, with gentle ground before and after it, is walked over.
#[test]
fn a_narrow_steep_strip_is_crossed() {
    for form in [0, 1] {
        let ground = ground_of([-2; 3], [2; 3], |[x, y, z]| {
            let [x, _] = unturned([x, z], form);
            let (x, y) = ((x / 4.0) as i32, (y / 4.0) as i32);
            let d = match (x, y) {
                (0, -1) => 243.0,
                (0, 0) => -7.0,
                (1, 0) => 343.0,
                (1, 1) => -13657.0,
                (-1, -1) => 118.0,
                (x, y) if x <= 0 => {
                    243.0 + 125.0 * f64::from(x) - 250.0 * f64::from(y + 1) - if y > 0 { 5000.0 } else { 0.0 }
                }
                (x, y) => 343.0 + 350.0 * f64::from(x - 1) - 14000.0 * f64::from(y),
            };
            d / 256.0
        });
        for speed in [3.0, 5.0] {
            for before in [0.0101, 0.020, 0.033, 0.3, 0.5, 0.77] {
                let habitus = MorkHabitus { walk_speed: speed, ground_acceleration: 150.0, ..player() };
                let front = crossed(&ground, habitus, before, form);
                assert!(front > 1.0, "form {form}, from {before} m at {speed} m/s: held at {front}");
            }
        }
    }
}

/// A roof that comes down before the floor does lets no body through that does not fit between.
#[test]
fn a_passage_that_narrows_first_is_not_passed() {
    for form in [0, 1] {
        let ground = ground_of([-2; 3], [2; 3], |[x, y, z]| {
            let [x, _] = unturned([x, z], form);
            // Corners up to 2 m have the floor's depth and those from 4 m the roof's, so that neither bends the other.
            if y <= 4.0 { (1.0 - x.max(0.0)) - y } else { y - (9.0 - 0.5 * x) }
        });
        let habitus = MorkHabitus { radius: 0.25, height: 3.755 - 4.0 / METRE as f32, ..striding(0.0525) };
        let at = feet([0.24, 1.0], 0.500_002, form);
        let state = ActorState { position: position(at), grounded: true, ..ActorState::default() };
        let mut world = World::new(&ground, habitus, 30);
        assert!(!overlaps(&mut world.cells, &habitus, &state.position, &ground));
        let end = *world.run(state, ahead(east(form)), 0.5).last().expect("ticks");
        let [x, _, z] = metres(&end);
        let back = unturned([f64::from(x), f64::from(z)], form)[0] - 0.25;
        assert!(back <= -0.0095, "form {form}: through to {back}");
    }
}

/// A block over a body's back holds it until the body has climbed out from under it, not only where a part ends.
#[test]
fn a_climb_does_not_pass_under_a_lintel_too_low_for_it() {
    for form in SIDES {
        let mut ground = under(|x, z| 0.5 * unturned([x, z], form)[0]);
        for z in -4..8 {
            block(&mut ground, [-1, z], 4, form);
        }
        let habitus = MorkHabitus { radius: 0.25, height: 2.0 - 0.245 - 0.001, ..striding(0.0525) };
        let at = feet([0.24, 0.75], 0.245_002, form);
        let state = ActorState { position: position(at), grounded: true, ..ActorState::default() };
        let mut world = World::new(&ground, habitus, 30);
        assert!(!overlaps(&mut world.cells, &habitus, &state.position, &ground));
        let end = *world.run(state, ahead(east(form)), 0.5).last().expect("ticks");
        let [x, _, z] = metres(&end);
        let low = unturned([f64::from(x), f64::from(z)], form)[0] - 0.25;
        assert!(low <= 0.0, "form {form}: through to {low}");
    }
}

/// A leg into the side of a gentle gully does not end the leg along it.
#[test]
fn a_diagonal_walk_goes_up_a_gully() {
    for form in SIDES {
        let ground = under(|x, z| {
            let [x, z] = unturned([x, z], form);
            2.0 * x.abs() + 0.5 * z
        });
        for (speed, side) in [(3.0, 1.0), (3.0, -1.0), (5.0, 1.0), (5.0, -1.0)] {
            let habitus = MorkHabitus { walk_speed: speed, ground_acceleration: 150.0, ..player() };
            let state = lie(&ground, &habitus, feet([0.0, 1.0], 4.0, form));
            let mut world = World::new(&ground, habitus, 30);
            // Half ahead and half into one side.
            let [x, z] = turned([side, 1.0], form);
            let yaw = (x.atan2(z) / std::f64::consts::TAU * 65536.0).rem_euclid(65536.0) as u16;
            let end = *world.run(state, ahead(yaw), 1.0).last().expect("ticks");
            let [x, _, z] = metres(&end);
            let went = unturned([f64::from(x), f64::from(z)], form)[1] - 1.0;
            assert!(went >= f64::from(speed) * 0.5, "form {form}, {side} at {speed} m/s: {went} m up the line");
        }
    }
}

/// A body of 0.4 m slides in a fall as one of 1.8 m does; one of 0.11 m takes shorter pieces bounded by a quarter of
/// its height, staying within 64 units where no corner parts them and matching footing on creases.
#[test]
fn a_fall_slides_a_low_body_as_it_slides_a_tall_one() {
    for (k, f) in [
        (|x: f64, _: f64| 2.0 * x) as fn(f64, f64) -> f64,
        |x, z| 2.0 * x + (z - 1.0).abs(),
        |x, z| 2.0 * x + 1.5 * (z - 2.0),
        |x, z| x + z + 1.5 * (x - z).abs() - 2.0,
        |x, z| 3.0 * x.abs() + 2.0 * z,
        |x, z| 1.5 * x + 2.5 * (z - 2.0).abs(),
    ]
    .into_iter()
    .enumerate()
    {
        let ground = under(f);
        for (hz, x, z) in [(10, 1.0, 1.0), (10, 0.5, 2.7), (30, 1.3, 1.7), (30, 0.5, 1.0)] {
            let state = ActorState { position: position([x, 6.0, z]), ..ActorState::default() };
            let slid = |height| {
                let habitus = MorkHabitus { radius: 0.25, height, ..player() };
                let mut world = World::new(&ground, habitus, hz);
                if overlaps(&mut world.cells, &habitus, &state.position, &ground) {
                    return Vec::new();
                }
                world.run(state, MoveInput::neutral(), 0.7)
            };
            let tall = slid(1.8);
            for height in [0.11, 0.4] {
                let low = slid(height);
                if low.is_empty() || tall.is_empty() {
                    continue;
                }
                let places =
                    |states: &[ActorState]| states.iter().map(|s| (s.position, s.grounded)).collect::<Vec<_>>();
                let case = format!("ground {k}, {hz} Hz, from {x} {z}: {height} m high");
                if height >= 0.4 {
                    assert_eq!(places(&low), places(&tall), "{case}");
                } else {
                    assert_eq!(low.len(), tall.len(), "{case}");
                    for (a, b) in low.iter().zip(&tall) {
                        assert_eq!(a.grounded, b.grounded, "{case}");
                        // On creases (3 and 4) shorter pieces pass a corner elsewhere; elsewhere they stay within 64.
                        if k != 3 && k != 4 {
                            let apart = a
                                .position
                                .to(&b.position)
                                .map(|m| (m.abs() * METRE as f32).round() as i32)
                                .into_iter()
                                .max()
                                .expect("three axes");
                            assert!(apart <= 64, "{case}: apart by {apart} units");
                        }
                    }
                }
            }
        }
    }
}

/// Under a roof that comes down, a walk goes as far as there is room, not only as far as a whole lift allows.
#[test]
fn a_walk_under_a_roof_that_comes_down_goes_as_far_as_there_is_room() {
    for form in SIDES {
        let ground = ground_of([-2; 3], [2; 3], |[x, y, z]| {
            let [x, _] = unturned([x, z], form);
            // Corners up to 2 m have the floor's depth and those from 4 m the roof's, so that neither bends the other.
            if y <= 4.0 { 0.5 * x - y } else { y - (10.04 - 0.5 * x) }
        });
        let habitus = MorkHabitus { radius: 0.25, height: 5.0, ..striding(0.0525) };
        let at = feet([-0.25, 1.0], 0.000_002, form);
        let state = ActorState { position: position(at), grounded: true, ..ActorState::default() };
        let mut world = World::new(&ground, habitus, 30);
        if overlaps(&mut world.cells, &habitus, &state.position, &ground) {
            continue;
        }
        let end = *world.run(state, ahead(east(form)), 0.5).last().expect("ticks");
        let [x, _, z] = metres(&end);
        let gone = unturned([f64::from(x), f64::from(z)], form)[0] + 0.25;
        // The roof's depths are stored in 256ths, which leaves 21.5 mm.
        assert!((0.01..=0.0215).contains(&gone), "form {form}: went {gone} of the room there is");
    }
}

/// In a corner of the rough patch a roof leaves less than a crawl's room, and the crawl is what gets a body out.
#[test]
fn a_walk_gets_out_from_under_a_roof_by_a_crawl() {
    let ground = ROUGH.store(false);
    let mut at = position([0.0; 3]);
    (at.chunk, at.offset) = ([3, -2, 24], [7.032_861_7, 6.729_162, 7.248_062]);
    let velocity = [-0.703_765_8, 0.0, 4.950_223_4];
    let state = ActorState { position: at, velocity, yaw: 64_063, grounded: true, ..ActorState::default() };
    let mut world = World::new(&ground, player(), 30);
    let end = *world.run(state, ahead(state.yaw), 2.0).last().expect("ticks");
    let way = state.position.to(&end.position);
    assert!(f64::from(way[0]).hypot(f64::from(way[2])) > 1.0, "stands after {way:?}");
}

/// Bodies roam under low roofs and hanging blocks. Every tick is clear of the ground and rises only with footing,
/// which `World` asks, and left alone every body comes to stand.
#[test]
fn bodies_under_low_roofs_and_hanging_blocks_stay_clear_and_none_hangs() {
    let mut r = Rng(seed(77));
    let mut walked = 0;
    for _ in 0..12 * scale() {
        let salt = r.next();
        // In voxels: a floor within a voxel and a half of zero, and over it a roof four to eight voxels up.
        let at = |x: f64, z: f64, k: u64| {
            let n = salt ^ (k << 56) ^ ((x as i64 as u64) << 20) ^ (z as i64 as u64);
            (n.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 54) as f64 / 1024.0
        };
        let mut ground = ground_of([-2; 3], [2; 3], |[x, y, z]| {
            let floor = 3.0 * at(x, z, 1) - 1.5;
            (floor - y).max(y - (floor + 4.0 + 4.0 * at(x, z, 2)))
        });
        for _ in 0..120 {
            let [x, y, z] = [r.to(24), r.to(4), r.to(24)];
            ground.set_mark([x - 12, y + 3, z - 12], Some(Mark::Whole));
        }
        for habitus in [player(), kind("zombie_1")] {
            let mut world = World::new(&ground, habitus, 30);
            for _ in 0..12 {
                let from = [r.to(100) as f32 / 10.0 - 5.0, 0.8, r.to(100) as f32 / 10.0 - 5.0];
                let mut state = ActorState { position: position(from), ..ActorState::default() };
                if overlaps(&mut world.cells, &habitus, &state.position, &ground) {
                    continue;
                }
                state = *world.run(state, MoveInput::neutral(), 1.0).last().expect("ticks");
                for _ in 0..4 {
                    let yaw = r.to(65_536) as u16;
                    state = *world.run(state, ahead(yaw), 0.5).last().expect("ticks");
                }
                state = *world.run(state, MoveInput::neutral(), 2.0).last().expect("ticks");
                assert!(state.grounded, "salt {salt}: hangs at {state:?}");
                walked += 1;
            }
        }
    }
    // Most starts are inside a roof or a block.
    assert!(walked >= 40 * scale(), "{walked}");
}

/// What the look alone says of a body standing at `state`, over ground that the question has gathered.
fn looked(world: &mut World, state: &ActorState) -> Option<bool> {
    world.promotes(state);
    let feet = state.position.offset.map(|m| (m * METRE as f32) as i32);
    let body = BodyBox::new(world.habitus.radius, world.habitus.height).at(feet);
    Walker::new(&world.cells, &mut (), body).look()
}

/// The look holds one face: in a gully the other side is in the way of the first turn, and the fall is asked.
#[test]
fn a_look_into_a_second_side_of_a_gully_asks_the_fall() {
    let ground = under(|x, z| 4.0 + x * tan(5.0) + (z - 8.0).abs() * tan(60.0));
    let habitus = MorkHabitus { radius: 0.25, ..player() };
    let state = lie(&ground, &habitus, [4.0, 6.0, 4.0]);
    let mut world = World::new(&ground, habitus, 30);
    assert_eq!(looked(&mut world, &state), None);
    assert!(world.promotes(&state), "a gully down 5 degrees is ground");
    // One side of it alone is a slide, which the look says by itself.
    let side = under(|_, z| (8.0 - z) * tan(60.0));
    let state = lie(&side, &habitus, [4.0, 6.0, 3.0]);
    assert_eq!(looked(&mut World::new(&side, habitus, 30), &state), Some(false));
}

/// Nothing near a body counts, only what it would run into as it slides: beside a ridge it slides off its own side.
#[test]
fn a_body_beside_a_ridge_is_not_borne() {
    for gap in [0.0005, 0.003, 0.007, 0.015] {
        for form in SIDES {
            let ground = under(|x, z| 8.0 - 2.0 * (unturned([x, z], form)[0] - 4.0).abs());
            // The uphill side is at the ridge or short of it by `gap`.
            let at = feet([2.0 - 0.25 - gap, 1.0], 4.0 - 2.0 * gap + 0.000_001, form);
            let state = ActorState { position: position(at), ..ActorState::default() };
            let habitus = MorkHabitus { radius: 0.25, ..player() };
            let mut world = World::new(&ground, habitus, 30);
            assert!(!overlaps(&mut world.cells, &habitus, &state.position, &ground), "{form} {gap}");
            assert!(!world.promotes(&state), "{form}: borne {gap} m beside the ridge");
        }
        // Along the diagonal, with a corner of the box toward it.
        for side in [1.0, -1.0] {
            let ground = under(|x, z| 8.0 - 2.0 * (x - z).abs());
            let [x, z] = [3.0 + side * (0.25 + gap), 3.0 - side * 0.25];
            let at = [x, 4.0 - 4.0 * gap + 0.000_002, z];
            let state = ActorState { position: position(at), ..ActorState::default() };
            let mut world = World::new(&ground, MorkHabitus { radius: 0.25, ..player() }, 30);
            assert!(!world.promotes(&state), "diagonal {side}: borne {gap} m beside the ridge");
        }
    }
}

/// A body bears two units over its ground as on it, at a chunk's border, a cell's and between.
#[test]
fn a_body_two_units_over_a_slope_is_asked_as_one_on_it() {
    // 48 and 51 degrees, as depths hold them exactly.
    for (slope, holds) in [(1.125, true), (1.25, false)] {
        for edge in [0.0, 1.0, 2.0] {
            let ground = under(move |x, _| slope * x);
            for units in 0..4 {
                let habitus = MorkHabitus { radius: 0.25, ..player() };
                let y = slope as f32 * edge + units as f32 / METRE as f32;
                let state = ActorState { position: position([edge - 0.25, y, 1.0]), ..ActorState::default() };
                let mut world = World::new(&ground, habitus, 30);
                assert!(!overlaps(&mut world.cells, &habitus, &state.position, &ground), "{slope} {edge} {units}");
                assert_eq!(world.promotes(&state), holds && units <= 2, "{slope}, edge at {edge}, {units} units over");
            }
        }
    }
}

/// A fall turned in pieces asks the full height all along the way: here two cubes in a gully, under a roof that
/// leaves 1.5 m over each, with 0.5 m between them, which stops a body 0.625 m wide with or without the roof.
#[test]
fn a_turned_fall_does_not_pass_where_the_body_is_too_tall() {
    let habitus = MorkHabitus { radius: 0.3125, height: 1.75, ..player() };
    // Where the box first meets both cubes, along x and z.
    let met = 1.1875;
    let mut asked = 0;
    for form in FORMS {
        for (roofed, cubes) in [(true, true), (false, true), (true, false)] {
            let mut ground = under(|x, z| {
                let [x, z] = unturned([x, z], form);
                2.5 - x - z + 2.0 * (x - z).abs()
            });
            for x in -8..16 {
                for z in -8..16 {
                    for y in 4..8 {
                        if roofed {
                            block(&mut ground, [x, z], y, form);
                        }
                    }
                }
            }
            if cubes {
                block(&mut ground, [3, 1], 0, form);
                block(&mut ground, [1, 3], 0, form);
            }
            let mut world = World::new(&ground, habitus, 10);
            let fast = 10.0 * 1.125 - habitus.gravity / 10.0;
            let start = ActorState {
                position: position(feet([1.125, 1.125], 0.25, form)),
                velocity: [0.0, -fast, 0.0],
                ..ActorState::default()
            };
            let case = format!("form {form}, roof {roofed}, cubes {cubes}");
            // The mirrored forms bend the planes otherwise, and some of them leave no room to start in.
            if overlaps(&mut world.cells, &habitus, &start.position, &ground) {
                continue;
            }
            asked += 1;
            let states = world.run(start, MoveInput::neutral(), 1.0);
            let on = |state: &ActorState| {
                let [x, _, z] = metres(state);
                let [x, z] = unturned([f64::from(x), f64::from(z)], form);
                x.midpoint(z)
            };
            let first = on(&states[0]);
            let end = states.last().expect("ticks");
            if cubes {
                assert!(states.iter().all(|state| on(state) <= met + 1e-3), "{case}: passed to {end:?}");
                // It comes down to what stands there, and there it is borne or still on its way down.
                assert!(first > met - 0.02, "{case}: held short of the cubes, at {first}");
                assert!(end.grounded || metres(end)[1] < metres(&states[0])[1], "{case}: hangs at {end:?}");
            } else {
                assert!(first > met + 0.25, "{case}: fell to {first} only, {:?}", states[0]);
            }
        }
    }
    println!("{asked} of 24 starts");
    assert!(asked >= 12, "{asked}");
}

/// No limit is too low to walk into a slope at.
#[test]
fn a_walk_into_a_slope_at_the_smallest_limits_does_not_climb_it() {
    let ground = under(|x, _| ((x - 8.0) * tan(30.0)).max(0.0));
    let habitus = player();
    for limit in [0, 1, 2] {
        let limit = Limit::new(limit).expect("a limit");
        let start = ActorState { position: position([3.0, 0.0, 2.0]), grounded: true, ..ActorState::default() };
        let mut world = World::limited(&ground, habitus, 30, limit);
        let end = *world.run(start, ahead(16_384), 1.0).last().expect("ticks");
        let [x, y, _] = metres(&end);
        assert!(x > 3.0 && y < 0.05, "{limit:?}: to {end:?}");
    }
}

/// Over flat ground a fall of the look's length ends a unit or two down, which is support only where a slope at the
/// limit sinks a body as far: from a limit of 5 for one unit and of 9 for two.
#[test]
fn a_body_over_flat_ground_is_borne_as_far_as_the_limit_sinks() {
    let ground = under(|_, _| 0.0);
    let habitus = MorkHabitus { radius: 0.25, ..player() };
    for (limit, gaps) in [(0, 0), (1, 0), (4, 0), (5, 1), (8, 1), (9, 2), (93_080, 2)] {
        for units in 0..4 {
            let y = units as f32 / METRE as f32;
            let state = ActorState { position: position([1.0, y, 1.0]), ..ActorState::default() };
            let mut world = World::limited(&ground, habitus, 30, Limit::new(limit).expect("a limit"));
            assert_eq!(world.promotes(&state), units <= gaps, "limit {limit}, {units} units over");
        }
    }
}

/// A roof that does not come down along the way is not turned along, from the first part on: a leg goes on along the
/// level line of the floor, out from under it.
#[test]
fn a_walk_under_a_level_roof_turns_along_the_floor() {
    let mut ground = under(|x, z| 0.5 * (x + z));
    for x in -8..24 {
        for z in -8..24 {
            ground.set_mark([x, 12, z], Some(Mark::Whole));
        }
    }
    // The uphill corner is on the floor and the head at the roof.
    let habitus = MorkHabitus { radius: 0.25, height: 1.75, ..player() };
    let start = ActorState { position: position([4.0, 4.25, 4.0]), grounded: true, ..ActorState::default() };
    let mut world = World::new(&ground, habitus, 30);
    assert!(!overlaps(&mut world.cells, &habitus, &start.position, &ground));
    let end = *world.run(start, ahead(16_384), 1.0).last().expect("ticks");
    let [x, _, z] = start.position.to(&end.position);
    assert!(x > 0.5 && z < -0.5, "went {x} and {z}: {end:?}");
}
