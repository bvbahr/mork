//! What a straight hunter's ground does to it: one table of courses, run near a player and far from any, so that
//! the tier a hunter is in does not change where the ground takes it. Every course heads for a place the hunter
//! goes on knowing, of a target it does not see.
//!
//! Places are in metres from a voxel's corner near the arena's centre: x and z across, y up from the floor.

use mork_core::actors::position::MorkPosition;
use mork_core::content::KindContent;
use mork_core::world::block::{AIR, MorkBlockId};
use mork_core::world::coords::VOXEL_METRES;

use super::checks::fill;
use super::tests::{World, state, tier_of};
use crate::actors::ActorHandle;
use crate::block::{test_block as block, test_shared};
use crate::mobs::{Target, Tier, yaw_from_radians};
use crate::sim::pursuit::{NAVIGATOR, QUICK, STEERER};
use crate::sim::tests::{Arena, customize_kinds};

/// Seconds a course's hunter remembers its target, more than any course takes it.
const MEMORY_S: f32 = 60.0;
/// Ticks by which a course's hunter is where it ends.
const RUN: u32 = 450;
/// Metres the two tiers may end apart, and each from where its row says.
const WITHIN: f32 = 0.15;
/// The yaw steps within which a hunter faces a place, about a degree.
const FACES: u16 = 200;
/// A kind with a body and no mechanism, for a target that does nothing.
const QUARRY: &str = "mork.test:crawler";

#[derive(Clone, Copy, PartialEq)]
enum Reach {
    Near,
    Far,
}

/// Where a course ends.
#[derive(Clone, Copy)]
enum End {
    /// At the place it heads for.
    Arrives,
    /// At this place, short of the one it heads for.
    At([f32; 3]),
    /// At this place, having faced the one it heads for on every tick there and on the way.
    Presses([f32; 3]),
}

struct Course {
    name: &'static str,
    start: [f32; 3],
    goal: [f32; 3],
    lay: fn(&mut Arena),
    ends: End,
}

/// Fills the voxels of `[low, high)` with `id`, both on voxel faces.
fn lay(arena: &mut Arena, [x, y, z]: [[f32; 2]; 3], id: MorkBlockId) {
    #[allow(clippy::cast_possible_truncation)] // a few metres
    let faces = |of: f32| (of / VOXEL_METRES).round() as i32;
    let ends = |axis: [f32; 2]| [faces(axis[0]) + 1, faces(axis[1])];
    let ([x0, x1], [y0, y1], [z0, z1]) = (ends(x), ends(y), ends(z));
    fill(arena, [x0, y0, z0], [x1, y1, z1], id);
}

fn stone(arena: &mut Arena, span: [[f32; 2]; 3]) {
    lay(arena, span, block("stone"));
}

fn air(arena: &mut Arena, span: [[f32; 2]; 3]) {
    lay(arena, span, AIR);
}

fn ladder(arena: &mut Arena, span: [[f32; 2]; 3]) {
    lay(arena, span, test_shared().blocks().facing_id("mork.test:ladder", 0).expect("the test pack has a ladder"));
}

/// A wall four voxels high with its near face at x = 3, from z = -15 to `to`.
fn wall_to(arena: &mut Arena, to: f32) {
    stone(arena, [[3.0, 3.5], [0.0, 2.0], [-15.0, to]]);
}

fn closed_wall(arena: &mut Arena) {
    wall_to(arena, 10.0);
}

/// The closed wall with a door a metre wide, its middle at `z`.
fn door_at(arena: &mut Arena, z: f32) {
    closed_wall(arena);
    air(arena, [[3.0, 3.5], [0.0, 2.0], [z - 0.5, z + 0.5]]);
}

/// A platform three metres high whose edge is at x = 3.
fn platform(arena: &mut Arena) {
    stone(arena, [[-5.0, 3.0], [0.0, 3.0], [-10.0, 10.0]]);
    // The arena's own air ends a body's height short of one standing up here.
    air(arena, [[-4.0, 4.0], [4.0, 5.0], [-2.0, 2.0]]);
}

/// A ledge `high` metres high from x = 3 on, under a ceiling `under` metres over the floor.
fn ledge_under(arena: &mut Arena, high: f32, under: Option<f32>) {
    stone(arena, [[3.0, 12.0], [0.0, high], [-10.0, 10.0]]);
    if let Some(under) = under {
        stone(arena, [[-4.0, 12.0], [under, under + 0.5], [-6.0, 6.0]]);
    }
}

const fn course(name: &'static str, goal: [f32; 2], lay: fn(&mut Arena), ends: End) -> Course {
    Course { name, start: [0.0; 3], goal: [goal[0], 0.0, goal[1]], lay, ends }
}

const fn at(x: f32, z: f32) -> End {
    End::At([x, 0.0, z])
}

/// The door that is not on the hunter's way.
const PASSED_BY: Course = course("door not on its way", [6.0, 2.0], |arena| door_at(arena, -2.0), at(2.65, 2.0));

const COURSES: &[Course] = &[
    course("closed wall at a slant", [6.0, 4.0], closed_wall, End::Presses([2.65, 0.0, 4.0])),
    course("closed wall head on", [6.0, 0.0], closed_wall, End::Presses([2.65, 0.0, 0.0])),
    course("wall that ends", [6.0, 4.0], |arena| wall_to(arena, 2.5), End::Arrives),
    course("wall that ends, goal behind it", [6.0, 0.0], |arena| wall_to(arena, 2.5), at(2.65, 0.0)),
    course(
        "inner corner",
        [6.0, 4.0],
        |arena| {
            closed_wall(arena);
            stone(arena, [[-5.0, 3.0], [0.0, 2.0], [2.0, 2.5]]);
        },
        at(2.65, 1.65),
    ),
    course("door", [6.0, 2.5], |arena| door_at(arena, 2.0), End::Arrives),
    // The body fits with its centre from z = 1.85: the last of the way there is walked a sliver a tick.
    course("door, goal just past its clearance", [6.0, 1.851], |arena| door_at(arena, 2.0), End::Arrives),
    Course {
        name: "door from beside, goal far to the side",
        start: [2.5, 0.0, 0.0],
        goal: [4.5, 0.0, 6.0],
        lay: |arena| door_at(arena, 2.0),
        ends: End::Arrives,
    },
    PASSED_BY,
    course(
        "slit",
        [6.0, 2.5],
        |arena| {
            closed_wall(arena);
            air(arena, [[3.0, 3.5], [0.0, 2.0], [2.0, 2.5]]);
        },
        at(2.65, 2.5),
    ),
    course(
        "ladder free in its way",
        [6.0, 0.0],
        |arena| ladder(arena, [[3.0, 3.5], [0.0, 2.0], [-0.5, 0.5]]),
        End::Arrives,
    ),
    course(
        "ladder on the closed wall",
        [6.0, 0.0],
        |arena| {
            closed_wall(arena);
            ladder(arena, [[2.5, 3.0], [0.0, 2.0], [-0.5, 0.5]]);
        },
        at(2.65, 0.0),
    ),
    Course {
        name: "off an edge above a ladder's top",
        start: [0.0, 3.0, 0.0],
        goal: [6.0, 0.0, 0.0],
        lay: |arena| {
            platform(arena);
            ladder(arena, [[3.0, 3.5], [0.0, 2.0], [-1.0, 1.0]]);
        },
        ends: End::Arrives,
    },
    Course {
        name: "ledge of one block",
        start: [0.0; 3],
        goal: [6.0, 0.5, 0.0],
        lay: |arena| ledge_under(arena, 0.5, Some(2.5)),
        ends: End::Arrives,
    },
    course(
        "ledge of one block with too little room",
        [6.0, 0.0],
        |arena| ledge_under(arena, 0.5, Some(2.0)),
        at(2.65, 0.0),
    ),
    Course {
        name: "corner of a one-block ledge",
        start: [0.0; 3],
        goal: [6.0, 0.5, 6.0],
        lay: |arena| stone(arena, [[3.0, 12.0], [0.0, 0.5], [3.0, 12.0]]),
        ends: End::Arrives,
    },
    course("ledge of two blocks", [6.0, 0.0], |arena| ledge_under(arena, 1.0, None), at(2.65, 0.0)),
    Course {
        name: "edge with a three metre drop",
        start: [0.0, 3.0, 0.0],
        goal: [6.0, 0.0, 0.0],
        lay: platform,
        ends: End::Arrives,
    },
    course(
        "pit",
        [8.0, 0.0],
        |arena| {
            stone(arena, [[-3.0, 12.0], [-1.5, -0.5], [-5.0, 5.0]]);
            air(arena, [[3.0, 5.0], [-1.0, 0.0], [-5.0, 5.0]]);
        },
        End::At([4.65, -1.0, 0.0]),
    ),
];

/// The place `[x, y, z]` of a course.
fn place(arena: &Arena, [x, y, z]: [f32; 3]) -> MorkPosition {
    let corner = VOXEL_METRES / 2.0;
    arena.standing_at(x + corner, z + corner).position.moved([0.0, y, 0.0]).expect("in the world")
}

/// What a run of a course came to.
struct Ran {
    /// Where the hunter is at its end, as a place of the course.
    end: [f32; 3],
    /// The highest it was.
    highest: f32,
    /// The first tick it ended facing elsewhere than the place it heads for, as seen from where it began it.
    turned: Option<u32>,
    /// The kind's arrival distance.
    arrive_m: f32,
    /// Metres the kind walks in one tick.
    step_m: f32,
    /// Braking coast in metres from full walk speed at `ground_acceleration`.
    brake_m: f32,
}

/// Runs `course` with a hunter of `kind` (overriding `hunt.arrive_m` when `Some`), near a player or far from any.
fn run(course: &Course, kind: &'static str, reach: Reach, arrive_m: Option<f32>) -> Ran {
    let mut arena = Arena::open_with(|options| {
        options.content.world.nav_work_per_tick = Some(QUICK);
        customize_kinds(
            options,
            [(kind, |kind: &mut KindContent| {
                let hunt = kind.hunt.as_mut().expect("it hunts");
                hunt.give_up_s = MEMORY_S;
                if let Some(arrive_m) = arrive_m {
                    hunt.arrive_m = arrive_m;
                }
                // So that the player who keeps it near is never seen.
                kind.sight.as_mut().expect("it sees").range_m = 0.1;
            })],
        );
    });
    (course.lay)(&mut arena);
    if reach == Reach::Near {
        arena.add_player(0, -4.0, -6.0);
        arena.settle();
    }
    let quarry = arena.add_mob(QUARRY, -5.0, -5.0);
    let mob = arena.add_mob(kind, 0.0, 0.0);
    let start = place(&arena, course.start);
    arena.sim.actors.get_mut(mob).expect("mob").state.position = start;
    if reach == Reach::Near {
        for _ in 0..20 {
            arena.step_tick();
        }
    }
    let last_seen = place(&arena, course.goal);
    let target = Target { handle: quarry, last_seen, ticks_unseen: 0 };
    arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target = Some(target);
    let origin = place(&arena, [0.0; 3]);
    let (mut highest, mut turned) = (f32::MIN, None);
    for tick in 0..RUN {
        let [x, _, z] = state(&arena, mob).position.to(&last_seen);
        arena.step_tick();
        let off = state(&arena, mob).yaw.wrapping_sub(yaw_from_radians(x.atan2(z))).cast_signed().unsigned_abs();
        turned = turned.or((off >= FACES).then_some(tick));
        let full = tier_of(&arena, mob) == Tier::Full;
        assert_eq!(full, reach == Reach::Near, "{}: tick {tick}, its tier", course.name);
        assert!(!inside(&arena, mob), "{}: tick {tick}, in a voxel at {:?}", course.name, state(&arena, mob).position);
        highest = highest.max(origin.to(&state(&arena, mob).position)[1]);
    }
    let held = arena.sim.mobs.get(mob).expect("mob").target();
    assert_eq!(held.map(|held| held.last_seen), Some(last_seen), "{}: it goes on knowing its place", course.name);
    let kind_number = arena.sim.actors.get(mob).expect("mob").kind;
    let habitus = arena.shared.options.habitus_table.of(kind_number).expect("a kind");
    let arrive_m = arena.shared.options.hunt_table.of(kind_number).expect("it hunts").arrive_m;
    let step_m = habitus.walk_speed * arena.sim.step_seconds;
    let brake_m = (habitus.walk_speed * habitus.walk_speed) / (2.0 * habitus.ground_acceleration);
    Ran { end: origin.to(&state(&arena, mob).position), highest, turned, arrive_m, step_m, brake_m }
}

fn inside(arena: &Arena, mob: ActorHandle) -> bool {
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    let habitus = arena.shared.options.habitus_table.of(kind).expect("a kind");
    let world = World(&arena.sim.store, &arena.shared.options.blocks);
    mork_core::movement::overlaps_solid(habitus, &state(arena, mob).position, &world)
}

fn apart(from: [f32; 3], to: [f32; 3]) -> f32 {
    from.iter().zip(to).map(|(from, to)| (from - to).powi(2)).sum::<f32>().sqrt()
}

/// Why `ran` did not end as its course says, if it did not.
fn wrong(course: &Course, ran: &Ran) -> Option<String> {
    let ended = match course.ends {
        End::At(place) => apart(ran.end, place) <= WITHIN,
        End::Presses(place) => apart(ran.end, place) <= WITHIN && ran.turned.is_none(),
        End::Arrives => {
            let [x, y, z] = std::array::from_fn(|axis| ran.end[axis] - course.goal[axis]);
            x.hypot(z) <= ran.arrive_m && y.abs() <= WITHIN
        }
    };
    let climbed = ran.highest > course.start[1].max(course.goal[1]) + 0.05;
    (!ended || climbed)
        .then(|| format!("ended at {:?}, highest {}, turned away at {:?}", ran.end, ran.highest, ran.turned))
}

#[test]
fn every_course_ends_as_its_row_says_near_a_player_and_far_from_any() {
    let mut failed = Vec::new();
    for course in COURSES {
        let [near, far] = [Reach::Near, Reach::Far].map(|reach| run(course, STEERER, reach, None));
        eprintln!("{}: near {:?}, far {:?}", course.name, near.end, far.end);
        for (tier, ran) in [("near", &near), ("far", &far)] {
            failed.extend(wrong(course, ran).map(|why| format!("{}, {tier}: {why}", course.name)));
        }
        if apart(near.end, far.end) > WITHIN {
            failed.push(format!("{}: the tiers are {} apart", course.name, apart(near.end, far.end)));
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn a_hunter_stops_at_its_kinds_arrive_m_near_a_player_and_far_from_any() {
    let arrive_m = 0.8;
    let clear = course("open ground", [6.25, 0.0], |_| {}, End::Arrives);
    let [near, far] = [Reach::Near, Reach::Far].map(|reach| run(&clear, STEERER, reach, Some(arrive_m)));
    for (tier, ran, brake) in [("near", &near, near.brake_m), ("far", &far, 0.0)] {
        assert_eq!(wrong(&clear, ran), None, "{tier}");
        let across = (ran.end[0] - clear.goal[0]).hypot(ran.end[2] - clear.goal[2]);
        // The reduced tier stops the tick it comes within `arrive_m`; the full tier drops input then and coasts by at
        // most its braking distance.
        let floor = arrive_m - ran.step_m - brake;
        assert!(
            across <= arrive_m && across > floor,
            "{tier}: ended {across} m from goal across, expected ({floor}, {arrive_m}]"
        );
    }
    assert!(apart(near.end, far.end) <= WITHIN, "the tiers are {} apart", apart(near.end, far.end));
}

/// The control of the course whose door is not on the way: the door lets a body through.
#[test]
fn a_hunter_that_finds_routes_goes_round_to_the_door_that_is_not_on_its_way() {
    let course = Course { ends: End::Arrives, ..PASSED_BY };
    let ran = run(&course, NAVIGATOR, Reach::Near, None);
    assert_eq!(wrong(&course, &ran), None);
}
