//! What a walk makes of a thing that stops it: it goes along the thing's level line, along the line two things share,
//! or stands still where they shut it in. Angles are in degrees from +x toward +z; a face's is the way up it.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "made-up grounds and starts a few metres wide"
)]

use super::patches::Store;
use super::plants_tests::{PlantedStore, make_plant};
use super::step_tests::fill_marks;
use super::tests::ground_of;
use super::walk_tests::{LIMIT, Lifts, ahead, holds_the_limit, kind, lie, metres, player, position, tan, under};
use super::*;
use crate::content::MorkHabitus;
use crate::movement::{ActorState, MoveInput};
use crate::world::ColumnPos;

const HZ: u32 = 30;
/// The voxels that a face rises over the floor before it, past what a body here gets to.
const HIGH: f64 = 40.0;
const TRUNK: u8 = 2;

/// How far a place lies toward `angle` from the origin.
fn toward(x: f64, z: f64, angle: f64) -> f64 {
    let (sin, cos) = angle.to_radians().sin_cos();
    x * cos + z * sin
}

fn yaw_of(angle: f64) -> u16 {
    ((90.0 - angle).rem_euclid(360.0) / 360.0 * 65_536.0).round() as u32 as u16
}

/// A level floor and faces that rise out of it along lines through the origin, each by the angle it rises toward and
/// how steep it is.
fn faces(all: &[(f64, f64)]) -> Store {
    under(|x, z| 4.0 + all.iter().map(|&(up, steep)| toward(x, z, up) * tan(steep)).fold(0.0, f64::max).min(HIGH))
}

/// A slope that goes on down before the origin and a face out of it, each by the angle it rises toward and how steep it
/// is.
fn face_beside(slope: (f64, f64), face: (f64, f64)) -> Store {
    under(|x, z| {
        4.0 + (toward(x, z, slope.0) * tan(slope.1)).max((toward(x, z, face.0) * tan(face.1)).clamp(0.0, HIGH))
    })
}

/// A body let down `metres` before the origin, seen toward `angle`.
fn before(ground: &Store, habitus: &MorkHabitus, metres: f64, angle: f64) -> ActorState {
    lie(ground, habitus, [toward(-metres, 0.0, angle) as f32, 3.0, toward(0.0, -metres, angle) as f32])
}

fn walked(ground: &impl Ground, habitus: &MorkHabitus, start: ActorState, input: MoveInput, ticks: usize) -> Walked {
    let reach = Reach::of(habitus, HZ, LIMIT);
    let mut cells = Cells::new(LIMIT);
    let (mut states, mut lifts) = (vec![start], Lifts::default());
    for _ in 0..ticks {
        states.push(step(&mut cells, &reach, states.last().expect("the start"), input, ground, &mut lifts));
        assert_eq!(cells.outside(), 0, "read past the reach");
    }
    Walked { states, lifts }
}

struct Walked {
    states: Vec<ActorState>,
    lifts: Lifts,
}

impl Walked {
    /// How far apart the body is at two ticks, seen from above, in metres.
    fn way(&self, from: usize, to: usize) -> f32 {
        let [a, b] = [from, to].map(|tick| metres(&self.states[tick]));
        (b[0] - a[0]).hypot(b[2] - a[2])
    }

    /// Whether it goes on: in the two seconds after the first, over a metre.
    fn goes_on(&self) -> bool {
        self.way(HZ as usize, 3 * HZ as usize) > 1.0
    }

    fn holds_the_limit(&self, ground: &Store, habitus: &MorkHabitus, said: &str) {
        holds_the_limit(ground, habitus, &self.states, &self.lifts.0, said);
        // A walk turned twice in a tick goes further than the tick takes it: held to where each tick ends as well.
        let mut over = 0.0_f64;
        for (tick, pair) in self.states.windows(2).enumerate() {
            let [x, y, z] = pair[0].position.to(&pair[1].position).map(f64::from);
            over = (over + y - tan(50.0) * (x.abs() + z.abs())).max(0.0);
            assert!(over <= 0.125, "{said} is {over} m over by tick {tick}");
        }
    }
}

/// Walks a player for three seconds at `ground` from before the origin, and holds the walk to going on within the
/// limit.
fn goes_along(ground: &Store, [metres, from, push]: [f64; 3], said: &str) {
    let habitus = player();
    let start = before(ground, &habitus, metres, from);
    let walk = walked(ground, &habitus, start, ahead(yaw_of(push)), 3 * HZ as usize);
    assert!(walk.goes_on(), "{said}, pushed toward {push}: {} m", walk.way(HZ as usize, 3 * HZ as usize));
    walk.holds_the_limit(ground, &habitus, said);
}

#[test]
fn a_walk_into_one_steep_face_goes_along_it() {
    for (up, steep, push) in [(25.0, 52.0, 45.0), (15.0, 65.0, 60.0), (25.0, 53.0, 55.0), (45.0, 55.0, 75.0)] {
        goes_along(&faces(&[(up, steep)]), [2.0, up, push], &format!("a face of {steep} toward {up}"));
    }
}

#[test]
fn a_walk_between_two_steep_faces_goes_along_the_one_that_leaves_a_way() {
    // The last two are pushed so that a leg is stopped by a face that it leads away from.
    for (one, other, push) in [
        ((30.0, 55.0), (150.0, 55.0), 90.0),
        ((30.0, 65.0), (130.0, 52.0), 80.0),
        ((70.0, 65.0), (110.0, 52.0), 50.0),
        ((30.0, 65.0), (170.0, 52.0), 100.0),
        ((30.0, 65.0), (130.0, 52.0), 100.0),
    ] {
        let said = format!("faces {one:?} and {other:?}");
        goes_along(&faces(&[one, other]), [3.0, f64::midpoint(one.0, other.0), push], &said);
    }
}

#[test]
fn a_walk_goes_round_a_trunk_at_the_foot_of_a_steep_face() {
    let habitus = player();
    let (up, steep) = (30.0_f64, 52.0);
    for (aside, push) in [(0.0, 90.0_f64), (0.5, 90.0), (0.0, 70.0)] {
        let foot = toward(8.0, 8.0, up);
        let mut ground =
            PlantedStore::new(under(|x, z| 4.0 + ((toward(x, z, up) - foot) * tan(steep)).clamp(0.0, HIGH)));
        let (sin, cos) = up.to_radians().sin_cos();
        let trunk = [4.0 - 0.5 * cos - aside * sin, 4.0 - 0.5 * sin + aside * cos];
        ground.add_plant(ColumnPos::new(0, 0), 0, make_plant(trunk[0], trunk[1], 2.0, 0, TRUNK));
        let (sin, cos) = push.to_radians().sin_cos();
        let start = lie(&ground.store, &habitus, [(trunk[0] - 3.0 * cos) as f32, 3.0, (trunk[1] - 3.0 * sin) as f32]);
        let walk = walked(&ground, &habitus, start, ahead(yaw_of(push)), 3 * HZ as usize);
        assert!(walk.goes_on(), "a trunk {aside} m aside, pushed toward {push}: {:?}", metres(&walk.states[90]));
    }
}

#[test]
fn a_body_lying_against_a_trunk_on_a_steep_slope_walks_off_it() {
    // Both at once are the way: a leg by itself is stopped by the trunk or by the slope, whichever goes first.
    let habitus = player();
    for (steep, up, push) in [(51.0, 40.0, 100.0), (52.0, 40.0, 100.0), (54.0, 30.0, 70.0)] {
        let foot = toward(8.0, 8.0, up);
        let mut ground = PlantedStore::new(under(|x, z| 8.0 + (toward(x, z, up) - foot) * tan(steep)));
        ground.add_plant(ColumnPos::new(0, 0), 0, make_plant(4.0, 4.0, 4.0, 0, TRUNK));
        let (sin, cos) = (up + 30.0_f64).to_radians().sin_cos();
        let start = lie(&ground.store, &habitus, [(4.0 + cos) as f32, 9.0, (4.0 + sin) as f32]);
        let lying = walked(&ground, &habitus, start, MoveInput::neutral(), 2 * HZ as usize);
        assert_eq!(lying.states[59], lying.states[60], "it lies still");
        let walk = walked(&ground, &habitus, lying.states[60], ahead(yaw_of(push)), 3 * HZ as usize);
        assert!(walk.goes_on(), "a slope of {steep}, pushed toward {push}: {:?}", metres(&walk.states[90]));
    }
}

#[test]
fn a_body_shut_in_stands_still_in_place_and_velocity() {
    let habitus = player();
    for (all, metres, from, push) in [
        (&[(25.0, 53.0)][..], 2.0, 25.0, 5.0),
        (&[(70.0, 52.0), (130.0, 60.0)], 3.0, 100.0, 120.0),
        (&[(70.0, 52.0), (150.0, 60.0)], 3.0, 110.0, 110.0),
        (&[(50.0, 52.0), (130.0, 60.0)], 3.0, 90.0, 90.0),
    ] {
        let ground = faces(all);
        let start = before(&ground, &habitus, metres, from);
        let walk = walked(&ground, &habitus, start, ahead(yaw_of(push)), 4 * HZ as usize);
        let last = &walk.states[3 * HZ as usize..];
        assert!(last.iter().all(|state| *state == last[0]), "faces {all:?}, pushed toward {push}: {last:?}");
        walk.holds_the_limit(&ground, &habitus, "a body shut in");
    }
}

#[test]
fn no_walk_along_a_steep_face_climbs_it() {
    // A wall of 55 degrees out of a level floor and out of slopes that bear, pushed at from every side.
    let habitus = player();
    for slope in [0.0, 30.0, 45.0] {
        for up in [10.0, 45.0, 70.0] {
            let ground = face_beside((up + 100.0, slope), (up, 55.0));
            let start = before(&ground, &habitus, 1.0, up);
            for turn in [-75.0, -45.0, -20.0, 0.0, 20.0, 45.0, 75.0] {
                let walk = walked(&ground, &habitus, start, ahead(yaw_of(up + turn)), 2 * HZ as usize);
                let said = format!("a walk toward {} at a wall toward {up} over a slope of {slope}", up + turn);
                walk.holds_the_limit(&ground, &habitus, &said);
                // The facets of the cells that the wall's foot runs through lie between it and the floor, and bear.
                let foot = 2.0 * std::f64::consts::SQRT_2;
                if slope == 0.0 {
                    let into = walk.states.iter().map(|state| {
                        let [x, _, z] = metres(state);
                        toward(f64::from(x), f64::from(z), up)
                    });
                    let most = into.fold(f64::MIN, f64::max);
                    assert!(most < foot, "{said} got {most} m into it");
                }
            }
        }
    }
}

#[test]
fn a_walk_taken_off_its_slope_by_one_leg_is_tried_with_both_at_once() {
    // One leg at a time comes loose from the slope against the wall beside it and gets nowhere.
    for (slope, face, push) in [
        ((30.0, 30.0), (150.0, 55.0), 110.0),
        ((10.0, 30.0), (160.0, 55.0), 105.0),
        ((50.0, 30.0), (140.0, 55.0), 115.0),
    ] {
        let ground = face_beside(slope, face);
        let from = f64::midpoint(slope.0, face.0);
        goes_along(&ground, [3.0, from, push], &format!("a slope {slope:?} beside a face {face:?}"));
    }
}

#[test]
fn a_walk_along_a_steep_face_is_not_ended_by_a_facet_that_leans_out_a_hair() {
    for steep in [51.0, 52.0, 53.0, 55.0] {
        let ground = faces(&[(15.0, steep)]);
        let habitus = player();
        let start = before(&ground, &habitus, 2.0, 15.0);
        let walk = walked(&ground, &habitus, start, ahead(yaw_of(90.0)), 3 * HZ as usize);
        assert!(walk.way(HZ as usize, 3 * HZ as usize) > 5.0, "{steep}: {:?}", metres(&walk.states[90]));
    }
}

#[test]
fn a_walk_turned_from_wall_to_wall_climbs_no_faster_than_the_limit() {
    // The foot of a tunnel's upright side, which the ground's corners make of faces of 47, 74 and 77 degrees: turned
    // from one of the two steep ones to the other, a body would rise 5 cm a tick for 2 cm of way.
    let habitus = kind("bogling");
    let ground = ground_of([-2; 3], [4; 3], |[x, y, z]| {
        let floor = 15.4 - 0.061 * (x + 4.0) - 0.0576 * (z - 4.0) - y;
        floor.max(13.9 + 2.738 * x - 2.908 * z)
    });
    for (z, push) in [(6.5, -55.0), (6.75, -60.0), (6.75, -65.0), (7.0, -60.0), (7.25, -65.0)] {
        let start = lie(&ground, &habitus, [0.5, 8.0, z]);
        let walk = walked(&ground, &habitus, start, ahead(yaw_of(push)), 2 * HZ as usize);
        walk.holds_the_limit(&ground, &habitus, &format!("a walk from {z} toward {push}"));
    }
}

#[test]
fn a_body_in_the_air_goes_along_a_wall_and_so_does_its_speed() {
    let habitus = player();
    // An upright wall toward 30 degrees, by itself and with a second one that shuts the body in.
    for (walls, shut) in [(&[30.0][..], false), (&[30.0, 120.0], true)] {
        let ground =
            ground_of([-2; 3], [2; 3], |[x, y, z]| walls.iter().map(|&up| toward(x, z, up)).fold(4.0 - y, f64::max));
        let (sin, cos) = 75.0_f32.to_radians().sin_cos();
        let start = ActorState {
            position: position([-1.5 * cos, 8.0, -1.5 * sin]),
            velocity: [6.0 * cos, 0.0, 6.0 * sin],
            grounded: false,
            ..ActorState::default()
        };
        let ticks = HZ as usize / 2;
        let fall = walked(&ground, &habitus, start, ahead(yaw_of(75.0)), ticks);
        let end = &fall.states[ticks];
        assert!(!end.grounded, "it still falls");
        let [x, z] = [0, 2].map(|i| f64::from(end.velocity[i]));
        let (on, into) = (toward(x, z, 120.0), toward(x, z, 30.0));
        if shut {
            let way = fall.way(ticks - 5, ticks);
            assert!(x == 0.0 && z == 0.0 && way == 0.0, "shut in, it goes {way} m at {x} and {z} m/s");
        } else {
            assert!(on > 2.0 && into.abs() < 0.01, "along {on} m/s and into it {into} m/s");
            let way = fall.way(ticks / 2, ticks);
            assert!(way > 0.5, "{way} m along it");
        }
    }
}

#[test]
fn a_jump_out_of_a_corner_is_not_taken_back_by_the_walk_before_it() {
    // On foot the cubes on one side and the trunk ahead shut the body in. The first tick of the jump over the cubes gets
    // it no further, with a cube over the trunk's side at its head.
    let habitus = player();
    let mut ground = under(|_, _| 4.0);
    fill_marks(&mut ground, [3, 4, 0], [5, 6, 4], Some(Mark::Whole));
    fill_marks(&mut ground, [1, 8, 4], [3, 9, 5], Some(Mark::Whole));
    let mut ground = PlantedStore::new(ground);
    let (x, z) = (1.5 - f64::from(habitus.radius), 2.0 - f64::from(habitus.radius));
    // A body meets a trunk as a round one: a centimetre from this one, that far off at a slope of three to four.
    let far = f64::from(habitus.radius) + 0.51;
    ground.add_plant(ColumnPos::new(0, 0), 0, make_plant(x - 0.6 * far, z + 0.8 * far, 2.0, 0, TRUNK));
    let start = ActorState { position: position([x as f32, 2.0, z as f32]), grounded: true, ..ActorState::default() };
    let reach = Reach::of(&habitus, HZ, LIMIT);
    let mut cells = Cells::new(LIMIT);
    let input = ahead(yaw_of(45.0));
    let jumped = step(&mut cells, &reach, &start, MoveInput { jump: true, ..input }, &ground, &mut ());
    assert!(!jumped.grounded && jumped.velocity[1] > 0.0, "{jumped:?}");
    assert!(jump_clears(&mut cells, &reach, &start, input, &ground, &mut ()), "the cubes are jumped");
    assert_eq!(step_jumping(&mut cells, &reach, &start, input, &ground, &mut ()), jumped);
    assert_eq!(step_jumping_actor(&mut cells, &reach, &start, input, &ground).state, jumped);
}
