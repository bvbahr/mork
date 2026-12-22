//! Whole-block staircases and the drop limit (slice/flow, step 2): a pursuer that last saw its target goes up a
//! staircase that turns away from it, and down one, to get where it saw them, and does not route off a drop past the
//! class's limit. Each course is the pursuit tests' Arena at the pursuit tests' quick budget, which isolates the
//! routing from the first route's latency (`sim::doorway` stages that), and each runs with `mork.test:navigator`
//! and with `mork.test:steerer`, which differ only in the navigation entry.
//!
//! The course, in voxel offsets from the arena's centre (x east, z south, the floor at y = 0, a column `n` high
//! filling y = 1 to n): a tower `height` blocks high over x -1 to 2 and z -2 to 1, with a parapet two blocks above
//! it on its west column; east of it a staircase two voxels wide, x 3 and 4, whose steps are one, two and three
//! blocks high at z 3, 2 and 1, so that it climbs north and turns west onto the tower; west of the tower a strip
//! of ground, then a wall two thick (x -6 and -5) and four high with a gap four wide at z 3 to 6, then the ground
//! place at x -9. Four blocks is a wall for `zombie_1` (D-4DJW22T654YXHX4K), and a drop of four past the 1.5 m
//! limit; three is a drop within it.
//!
//! Up, the pursuer starts on the strip and the player stands on the tower; down, the pursuer starts on the tower
//! and the player stands on the ground beyond the wall. The parapet stops steering straight west off the tower, so
//! that whatever takes a pursuer off it is a route.
//!
//! Sight is staged for real, as `sim::hearing`'s courses stage it, and nothing writes what the pursuer remembers:
//! the parapet's upper two blocks and a window in the wall are glass, so the pursuer sees the player and holds them
//! as its target until it has adopted its first route; the glass is then made stone, which the player stays behind,
//! and the pursuer's count of unseen ticks starts with the target still the player and the place still where it
//! saw them. It regains sight when it comes round to where the player is in view, which is what the course asks of a
//! route, and a pursuer that stalls never does. A course is timed from the first unseen tick.
use mork_core::movement::SKIN;
use mork_core::world::coords::VOXEL_METRES;

use super::pursuit::{NAVIGATOR, QUICK, STEERER, face, standing_voxel};
use super::tests::*;
use super::*;
use crate::block::test_block as block;

/// The wall's two columns of x, with a gap in z, and the window of glass in it that the pursuer sees through.
const WALL_X: [i32; 2] = [-6, -5];
const GAP_Z: std::ops::RangeInclusive<i32> = 3..=6;
const WINDOW_Z: std::ops::RangeInclusive<i32> = -2..=2;
/// The tower's columns, of x and of z.
const TOWER_X: std::ops::RangeInclusive<i32> = -1..=2;
const TOWER_Z: std::ops::RangeInclusive<i32> = -2..=1;
/// The staircase's two columns of x; its steps rise one block each from z = 3 (one block) to z = 1 (three), where
/// the tower's top is one block further up, to the west: it climbs north and turns west onto the tower.
const STAIR_X: [i32; 2] = [3, 4];
const STAIR_Z: [i32; 3] = [3, 2, 1];
/// Where the ground place is, west of the wall, and the place on the tower: east of the parapet's column by a
/// voxel, as a 0.7 m body at a voxel's centre overlaps the next voxel's column, and a body that starts inside a
/// solid is let walk out of it.
const GROUND: [i32; 2] = [-9, 0];
/// The ground place's x, as the routes' points have it.
const GROUND_X: f32 = -9.0;
const TOP: [i32; 2] = [1, 0];
/// The most ticks a pursuer is kept in sight waiting for its first route.
const STAGING_LIMIT: u64 = 60;
/// A 0.7 m body's half width, in voxels: the clearance the hand-measured routes keep from a corner.
pub(super) const CLEARANCE: f32 = 0.7;
/// The collider's hair's breadth, in voxels: a box's span ignores it at both ends, so it rests against a face
/// without touching the layer behind, and needs to reach past a face by it to touch the layer beyond.
const SKIN_VOXELS: f32 = SKIN / VOXEL_METRES;

/// What the tower is made of and who is where.
#[derive(Clone, Copy)]
struct Course {
    kind: &'static str,
    /// The tower's height in blocks.
    height: i32,
    /// Whether the staircase is laid.
    stairs: bool,
    /// Up: the pursuer starts on the ground between the wall and the tower and the player is on the tower. Down:
    /// it starts on the tower and the player is on the ground beyond the wall.
    up: bool,
}

/// What came of a course.
#[derive(Debug)]
struct Outcome {
    /// The ticks the pursuer was kept in sight before the glass was closed.
    staged: u64,
    /// The tick, counted from the first unseen tick, the pursuer first came within its reach of the player's place.
    arrived: Option<u64>,
    /// And the tick, from the same, and the place in voxels it first saw the player again.
    regained: Option<(u64, [f32; 2])>,
    /// The most ticks the pursuer remembers its target for, which is how long a course runs.
    remembers: u64,
    /// The bound, in ticks, on the course's route: 1.5 L / walk speed + 2 s.
    bound: f32,
    /// The highest and the lowest the pursuer stood above the floor from the first unseen tick, in metres.
    highest: f32,
    lowest: f32,
    /// Where, in voxels, it first stood below the tower's top, which is how it left the tower.
    left_tower: Option<[f32; 2]>,
    /// Whether it stood on the staircase's steps.
    on_stairs: bool,
    /// Whether a field was built and adopted.
    routed: bool,
}

pub(super) fn fill(arena: &mut Arena, at: [i32; 2], blocks: std::ops::RangeInclusive<i32>, name: &str) {
    let (cx, cz) = arena.centre;
    for dy in blocks {
        let _ = arena.sim.edit(VoxelPos::new(cx + at[0], arena.floor_y + dy, cz + at[1]), block(name), &arena.shared);
    }
}

/// Lays the course, with the parapet's upper blocks and the wall's window of `glass`, or of stone once closed.
fn lay(arena: &mut Arena, course: Course) {
    for z in -16..=16 {
        if !GAP_Z.contains(&z) {
            for x in WALL_X {
                fill(arena, [x, z], 1..=4, "stone");
            }
        }
    }
    for x in TOWER_X {
        for z in TOWER_Z {
            fill(arena, [x, z], 1..=course.height, "stone");
        }
    }
    if course.stairs {
        for x in STAIR_X {
            for (height, z) in (1..).zip(STAIR_Z) {
                fill(arena, [x, z], 1..=height, "stone");
            }
        }
    }
    glaze(arena, course, "glass");
}

/// Sets the blocks the pursuer sees through to `name`.
fn glaze(arena: &mut Arena, course: Course, name: &str) {
    for z in TOWER_Z {
        fill(arena, [*TOWER_X.start(), z], course.height + 1..=course.height + 2, name);
    }
    // Eight blocks high, so that the pursuer does not see over it from the tower once it is stone.
    for z in WINDOW_Z {
        for x in WALL_X {
            fill(arena, [x, z], 1..=8, name);
        }
    }
}

/// Puts `actor` standing on the top of the column `at`, which is `height` blocks high.
fn stand_on(arena: &mut Arena, actor: ActorHandle, at: [i32; 2], height: i32) {
    let position = standing_voxel(arena, [at[0], height + 1, at[1]]);
    arena.sim.actors.get_mut(actor).expect("actor").state =
        ActorState { position, grounded: true, ..ActorState::default() };
}

/// The length of `way`, a polyline in voxels, in metres.
pub(super) fn metres(way: &[[f32; 2]]) -> f32 {
    way.windows(2).map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1])).sum::<f32>() * VOXEL_METRES
}

/// The shortest walkable route of `course` from `from`, where the pursuer stands, to the player's place: the points
/// its body's centre passes, each a clearance of a body's half width (`CLEARANCE`, 0.7 voxel) from the corner it
/// goes round. Worked by hand from the layout, not read from navigation.
///
/// Corners, in voxels: the tower's south-west one (-1.5, 1.5), its south-east one (2.5, 1.5), the parapet's
/// south-east one (-0.5, 1.5), the staircase's foot at (2.5, 3.5) and the wall's gap, whose jambs are the corners
/// (-4.5, 2.5) and (-6.5, 2.5) of the north one and (-4.5, 6.5), (-6.5, 6.5) of the south one. A box overlaps a
/// corner's block while its centre is within the clearance of it on both axes, so each point is that far from its
/// corner on each.
fn route(course: Course, from: [f32; 2]) -> Vec<[f32; 2]> {
    let c = CLEARANCE;
    let mut way = vec![from];
    match (course.up, course.height <= 3) {
        // Round the tower's south-west corner to the staircase's foot, up its three steps, and turn west onto the
        // tower to the place.
        (true, _) => {
            way.extend([[-1.5 - c, 1.5 + c], [2.5 - c, 3.0 + c], [2.5 + c, 3.0], [2.5 + c, 1.0 - c], [1.0, 0.0]]);
        }
        // Round the parapet's south-east corner to the tower's south edge, off it, then to the gap and through it
        // by the clearance of its north jamb's corners.
        (false, true) => {
            way.extend([[-0.5 + c, 1.5 + c], [-4.5 + c, 2.5 + c], [-6.5 - c, 2.5 + c], [GROUND_X, 0.0]]);
        }
        // Off the tower's south edge onto the staircase's second step, which is two blocks down and so within the
        // drop limit of the ground beside it (the tower's own foot is four, past it): a clearance south of the
        // tower (resting against its face is clear, as a corner's clearance is), and as far west as the box still
        // reaches the step's column, which `standing_on_a_tread` counts as being on its tread: its east edge the
        // collider's skin past the step's west face at x = 2.5, the least that grounds it. Then west to the gap and
        // through it by the clearance of its north jamb's corners.
        (false, false) => {
            way.extend([[2.5 - c + SKIN_VOXELS, 1.5 + c], [-4.5 + c, 2.5 + c], [-6.5 - c, 2.5 + c], [GROUND_X, 0.0]]);
        }
    }
    way
}

/// Whether a body at `at` voxels from the arena's centre, `y` metres above its floor, stands on a tread of the
/// staircase: grounded, with its feet at the top of a step whose column its box (0.7 voxel either side of the
/// centre) reaches the column's layers, which the collider's skin makes a hair more than touching. An airborne pass through the staircase's footprint is not standing on it, and no other block of
/// the course has a step's height under a body that covers a step's column.
fn standing_on_a_tread(at: [f32; 2], y: f32, grounded: bool) -> bool {
    let covers = |column: i32, centre: f32| {
        (centre - f32::from(i16::try_from(column).expect("a column"))).abs() <= 0.5 + CLEARANCE - SKIN_VOXELS
    };
    let at_a_top = (1..).zip(STAIR_Z).any(|(blocks, step_z)| {
        let top = f32::from(i16::try_from(blocks).expect("a few blocks")) * VOXEL_METRES;
        STAIR_X.iter().any(|&step_x| covers(step_x, at[0])) && covers(step_z, at[1]) && (y - top).abs() < 0.05
    });
    grounded && at_a_top
}

fn run(course: Course, staging: Option<u64>) -> Outcome {
    let mut arena = Arena::open_with(|options| options.content.world.nav_work_per_tick = Some(QUICK));
    let metres_of = |voxels: i32| f32::from(i16::try_from(voxels).expect("a few voxels")) * VOXEL_METRES;
    let (place_at, place_height) = if course.up { (TOP, course.height) } else { (GROUND, 0) };
    let player = arena.add_player(0, metres_of(place_at[0]), metres_of(place_at[1]));
    arena.settle();
    lay(&mut arena, course);
    stand_on(&mut arena, player, place_at, place_height);
    let (start_at, start_height) = if course.up { ([-3, 0], 0) } else { (TOP, course.height) };
    let mob = arena.add_mob(course.kind, metres_of(start_at[0]), metres_of(start_at[1]));
    stand_on(&mut arena, mob, start_at, start_height);
    let place = standing_voxel(&arena, [place_at[0], place_height + 1, place_at[1]]);
    face(&mut arena, mob, &place);

    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    let habitus = *arena.shared.options.habitus_table.of(kind).expect("habitus");
    let remembers = arena.sim.mobs.get(mob).expect("mob").give_up_ticks;
    let hz = f32::from(u16::try_from(arena.shared.options.content.tick_hz).expect("a rate"));
    let origin = standing_voxel(&arena, [0, 1, 0]);
    let voxels = |at: &MorkPosition| {
        let [x, y, z] = origin.to(at);
        ([x / VOXEL_METRES, z / VOXEL_METRES], y)
    };
    let target_of = |arena: &Arena| arena.sim.mobs.get(mob).expect("mob").target;
    let position = |arena: &Arena| arena.sim.actors.get(mob).expect("mob").state.position;

    // Until its first look at the player the mob has no sight of them.
    while !arena.looks_next(player) {
        arena.step_tick();
    }
    // In sight, until the first route is adopted, or for as many ticks as the course's navigator took.
    let mut staged = 0;
    while staging.map_or(staged == 0 || arena.stats().nav.routes_adopted == 0, |ticks| staged < ticks) {
        assert!(staged < STAGING_LIMIT, "the first route is adopted within {STAGING_LIMIT} ticks");
        arena.step_tick();
        staged += 1;
        let held = target_of(&arena).expect("the pursuer sees the player");
        assert!(held.handle == player && arena.holds_sight(mob, player), "in sight at staging tick {staged}: {held:?}");
    }

    // The glass is closed: the first tick it does not see the player begins its count, with the target still the
    // player and the place where it saw them.
    glaze(&mut arena, course, "stone");
    while target_of(&arena).is_some_and(|held| held.ticks_unseen == 0) {
        assert!(arena.tick < 400, "the pursuer's sight is cut");
        arena.step_tick();
    }
    let held = target_of(&arena).expect("it still has its target");
    assert_eq!((held.handle, held.ticks_unseen), (player, 1), "the first unseen tick: {held:?}");
    let seen_at = held.last_seen.to(&place);
    assert!(seen_at[0].hypot(seen_at[1]).hypot(seen_at[2]) < 0.3, "the place it saw them: {held:?}");
    let (from, _) = voxels(&position(&arena));
    let bound = (1.5 * metres(&route(course, from)) / habitus.walk_speed + 2.0) * hz;

    let top = f32::from(i16::try_from(course.height).expect("a few blocks")) * VOXEL_METRES;
    let (mut arrived, mut regained, mut left_tower) = (None, None, None);
    let (mut highest, mut lowest, mut on_stairs) = (0.0_f32, f32::MAX, false);
    for tick in 1..remembers - 1 {
        arena.step_tick();
        let ([x, z], y) = voxels(&position(&arena));
        (highest, lowest) = (highest.max(y), lowest.min(y));
        on_stairs |=
            course.stairs && standing_on_a_tread([x, z], y, arena.sim.actors.get(mob).expect("mob").state.grounded);
        if left_tower.is_none() && y < top - 0.1 && course.height > 0 && start_height > 0 {
            left_tower = Some([x, z]);
        }
        if regained.is_none() && arena.saw_at(mob, player) {
            regained = Some((tick, [x, z]));
        }
        let to_place = position(&arena).to(&place);
        if arrived.is_none() && to_place[0].hypot(to_place[1]).hypot(to_place[2]) <= habitus.reach {
            arrived = Some(tick);
        }
    }
    let nav = arena.stats().nav;
    let routed = nav.builds_completed >= 1 && nav.routes_adopted >= 1;
    Outcome { staged, arrived, regained, remembers, bound, highest, lowest, left_tower, on_stairs, routed }
}

/// The course's arrival within its bound and before the pursuer forgets, as the criterion has it, and its sight
/// regained before then.
fn arrives_in_time(outcome: &Outcome) -> bool {
    let within =
        |tick: u64| f32::from(u16::try_from(tick).expect("a few ticks")) <= outcome.bound && tick < outcome.remembers;
    outcome.arrived.is_some_and(within) && outcome.regained.is_some_and(|(tick, _)| tick < outcome.remembers)
}

#[test]
fn a_navigator_climbs_a_staircase_that_turns_away_to_a_place_on_the_tower_and_a_steerer_does_not() {
    let course = Course { kind: NAVIGATOR, height: 4, stairs: true, up: true };
    let navigator = run(course, None);
    assert!(arrives_in_time(&navigator), "the navigator arrives and sees the player again: {navigator:?}");
    assert!(navigator.on_stairs && navigator.highest > 1.9, "by the staircase, up to the tower: {navigator:?}");

    let steerer = run(Course { kind: STEERER, ..course }, Some(navigator.staged));
    assert_eq!((steerer.arrived, steerer.regained), (None, None), "the steerer stalls at the tower: {steerer:?}");
    assert!(steerer.highest < 0.1, "never up the tower: {steerer:?}");

    // Without the staircase there is nothing to climb: the navigator, given its route, still does not get up.
    let bare = run(Course { stairs: false, ..course }, Some(navigator.staged));
    assert_eq!((bare.arrived, bare.regained), (None, None), "no staircase, no way up: {bare:?}");
    assert!(bare.routed && bare.highest < 0.1, "though it was routed: {bare:?}");
    let again = run(course, None);
    assert_eq!((again.arrived, again.regained), (navigator.arrived, navigator.regained), "the same ticks twice");
}

#[test]
fn a_navigator_goes_down_a_staircase_that_turns_away_where_a_steerer_stalls_on_the_tower() {
    let course = Course { kind: NAVIGATOR, height: 4, stairs: true, up: false };
    let navigator = run(course, None);
    assert!(arrives_in_time(&navigator), "the navigator arrives and sees the player again: {navigator:?}");
    // It left the tower into the staircase's footprint (its steps, x 2.5 to 4.5 and z 0.5 to 3.5), not by another
    // edge, and went on down its steps. A step two blocks down is within the drop limit, so the top step is not the
    // only way on to it.
    let [x, z] = navigator.left_tower.expect("it came down");
    assert!(
        navigator.on_stairs && (2.4..4.6).contains(&x) && (0.4..3.6).contains(&z),
        "by the staircase: {navigator:?}"
    );

    let steerer = run(Course { kind: STEERER, ..course }, Some(navigator.staged));
    assert_eq!((steerer.arrived, steerer.regained), (None, None), "the steerer stalls on the tower: {steerer:?}");
    assert!(steerer.left_tower.is_none() && steerer.lowest > 1.9, "at the parapet: {steerer:?}");
    let again = run(course, None);
    assert_eq!((again.arrived, again.regained), (navigator.arrived, navigator.regained), "the same ticks twice");
}

#[test]
fn a_navigator_routes_off_a_drop_within_its_limit_and_not_past_it() {
    // Three blocks is the content's 1.5 m: the drop is routed, so the way through the gap is the short one, with
    // no staircase laid.
    let within = Course { kind: NAVIGATOR, height: 3, stairs: false, up: false };
    let navigator = run(within, None);
    assert!(arrives_in_time(&navigator), "the navigator drops and arrives: {navigator:?}");
    let [x, z] = navigator.left_tower.expect("it came down");
    assert!(!navigator.on_stairs && x < 2.4 && z > 1.9, "off the tower's south edge: {navigator:?}");
    let steerer = run(Course { kind: STEERER, ..within }, Some(navigator.staged));
    assert_eq!((steerer.arrived, steerer.regained), (None, None), "the steerer stalls at the parapet: {steerer:?}");

    // Four blocks is past it: with no staircase the navigator, whose field was built and adopted while it hunted,
    // has no way off the tower, and stands on it the whole time it remembers, as the steerer does.
    let past = run(Course { height: 4, ..within }, Some(navigator.staged));
    assert!(past.routed, "a field was built and adopted: {past:?}");
    assert_eq!((past.arrived, past.regained), (None, None), "no route off a drop past the limit: {past:?}");
    assert!(past.left_tower.is_none() && past.lowest > 1.9, "it never left the tower: {past:?}");
}
