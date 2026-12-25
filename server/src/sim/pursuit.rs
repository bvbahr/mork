//! Pursuit by flow field (slice/flow, step 1b): what a mob of a navigating kind does with the place it
//! remembers its target at, and what navigation keeps of the world it was built over.
use mork_core::world::coords::VOXEL_METRES;

use super::tests::*;
use super::*;
use crate::block::test_block as block;
use crate::nav::{GRAPH_UNIT, edit_region};

pub(super) const NAVIGATOR: &str = "mork.test:navigator";
pub(super) const STEERER: &str = "mork.test:steerer";

/// Budgets, in work units a tick, that make a build last some ticks: a graph's edge test costs `GRAPH_UNIT`, so
/// each is the edge tests a tick it allows (about 300, 1500 and 150) times that.
const SLOW: u32 = 300 * GRAPH_UNIT;
const MEDIUM: u32 = 1500 * GRAPH_UNIT;
const SLOWER: u32 = 150 * GRAPH_UNIT;
/// A budget that builds a course's graphs well within what a mob remembers, which the content's does not.
pub(super) const QUICK: u32 = 2000 * GRAPH_UNIT;

/// The navigator's id in the routes' tables.
fn route_of(arena: &Arena, mob: ActorHandle) -> Option<u8> {
    arena.sim.navigation.as_ref().expect("navigation").route_of(usize::from(mob.id))
}

/// How far `mob` stands from `place`, across the floor.
fn distance_to(arena: &Arena, mob: ActorHandle, place: &MorkPosition) -> f32 {
    let d = arena.sim.actors.get(mob).expect("mob").state.position.to(place);
    d[0].hypot(d[2])
}

/// Makes `mob` remember `player` at the voxel `at` (offsets from the arena's centre, on the floor), as if it had
/// seen it there and lost sight.
fn remember(arena: &mut Arena, mob: ActorHandle, player: ActorHandle, at: [i32; 2]) -> MorkPosition {
    remember_at(arena, mob, player, [at[0], 1, at[1]])
}

/// The place standing on the floor of the voxel `at` from the arena's centre, `at[1]` over its floor.
pub(super) fn standing_voxel(arena: &Arena, at: [i32; 3]) -> MorkPosition {
    MorkPosition::of_voxel_centre([arena.centre.0 + at[0], arena.floor_y + at[1], arena.centre.1 + at[2]])
        .moved([0.0, 1e-3 - VOXEL_METRES / 2.0, 0.0])
        .expect("in world")
}

/// Makes `mob` remember `player` at the voxel `at` (from the arena's centre, `at[1]` over its floor).
pub(super) fn remember_at(arena: &mut Arena, mob: ActorHandle, player: ActorHandle, at: [i32; 3]) -> MorkPosition {
    let place = standing_voxel(arena, at);
    arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target =
        Some(Target { handle: player, last_seen: place, ticks_unseen: 0 });
    place
}

/// The voxel offset from the arena's centre of the chunk boundary nearest to it, which the wall is built on.
pub(super) fn boundary_offset(arena: &Arena) -> i32 {
    let (below, above) = (arena.centre.0.rem_euclid(16), 16 - arena.centre.0.rem_euclid(16));
    if below <= above { -below } else { above }
}

/// A wall two voxels thick and four high across the arena's floor, on either side of the chunk boundary at `at`
/// voxels from its centre, with a gap of the voxel columns `gap` in z, a doorway.
pub(super) fn wall_with_a_gap(arena: &mut Arena, at: i32, gap: std::ops::RangeInclusive<i32>) {
    let (cx, cz) = arena.centre;
    for dz in -16..=16 {
        if gap.contains(&dz) {
            continue;
        }
        for dx in at - 1..=at {
            for dy in 1..=4 {
                let _ =
                    arena.sim.edit(VoxelPos::new(cx + dx, arena.floor_y + dy, cz + dz), block("stone"), &arena.shared);
            }
        }
    }
}

/// Turns `mob` to face `place`, as sight needs of a kind that sees ahead only.
pub(super) fn face(arena: &mut Arena, mob: ActorHandle, place: &MorkPosition) {
    let state = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
    state.yaw = steer_towards(&state.position, place, 0.0, false, state.yaw).yaw;
}

/// Steps `arena` until `done`, which it must within `limit` ticks.
fn step_until(arena: &mut Arena, limit: u64, what: &str, done: impl Fn(&Arena) -> bool) {
    let start = arena.tick;
    while !done(arena) {
        assert!(arena.tick - start < limit, "{what} within {limit} ticks");
        arena.step_tick();
    }
}

/// The z of the wall's window of glass, which the mob sees the player through while it waits for a route: voxels
/// from the arena's centre, clear of every gap the courses cut.
const WINDOW_Z: std::ops::RangeInclusive<i32> = -2..=2;
/// The most ticks a mob is kept in sight waiting for its first route: the shipped budget takes some hundreds.
const STAGING_LIMIT: u64 = 700;
/// A 0.7 m body's half width, in voxels: the clearance the hand-measured route keeps from a jamb.
const HALF_WIDTH: f32 = 0.7;

/// What came of a wall course.
#[derive(Debug, PartialEq)]
struct WallCourse {
    /// The ticks the mob was kept in sight before the glass was closed, each with the player held and seen.
    staged: u64,
    /// The ticks, counted from the first unseen one, until it first came within reach of the player.
    arrived: Option<u64>,
    /// And until it sensed the player again.
    regained: Option<u64>,
    /// The bound on its arrival, in ticks: 1.5 L / walk speed + 2 s.
    bound: f32,
    /// The ticks it remembers its target for, which is how long the course runs.
    remembers: u64,
}

impl WallCourse {
    /// Whether the mob arrived within the bound and sensed the player again, both before it forgot them.
    fn arrived_in_time(&self) -> bool {
        let within = |tick: u64| f32::from(u16::try_from(tick).expect("a few ticks")) <= self.bound;
        self.arrived.is_some_and(|tick| within(tick) && tick < self.remembers)
            && self.regained.is_some_and(|tick| tick < self.remembers)
    }
}

/// The length in metres of the shortest walkable route over the floor of a wall course, worked by hand: from
/// `from` straight to the player at `to`, both in voxels from the arena's centre, through the gap `gap` in the wall
/// two voxels thick whose near face is at x = `at` - 1.5 and far face at `at` + 0.5. A body of half width
/// `HALF_WIDTH` fits through it with its centre where z is from the gap's north jamb (the edge of the voxel before
/// the gap) plus the half width to its south jamb less it, and only while it is out from the faces by the half
/// width too: the route bends at the gap's two mouths, at x = `at` - 2.2 and `at` + 1.2, on the same side of the
/// straight line, then goes straight, less `reach`.
fn wall_route_m(from: [f32; 2], to: [f32; 2], at: i32, gap: &std::ops::RangeInclusive<i32>, reach: f32) -> f32 {
    let at = f32::from(i16::try_from(at).expect("a few voxels"));
    let (lo, hi) = (
        f32::from(i16::try_from(*gap.start()).expect("a few voxels")) - 0.5 + HALF_WIDTH,
        f32::from(i16::try_from(*gap.end()).expect("a few voxels")) + 0.5 - HALF_WIDTH,
    );
    let across = |x: f32| from[1] + (to[1] - from[1]) * (x - from[0]) / (to[0] - from[0]);
    let (near, far) = (at - 1.5 - HALF_WIDTH, at + 0.5 + HALF_WIDTH);
    let (near, far) = ([near, across(near).clamp(lo, hi)], [far, across(far).clamp(lo, hi)]);
    let way = [from, near, far, to];
    let voxels: f32 = way.windows(2).map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1])).sum();
    (voxels * VOXEL_METRES - reach).max(0.0)
}

/// A course: the player stands beyond a wall from the mob and in its sight through a window of glass in the wall,
/// where the mob holds them as its target until it is given its first heading, from the build under way, nothing written into what it
/// remembers; the glass is then made stone, which the player stays behind, and the mob's count of unseen ticks starts
/// with the place still where it saw them. It regains sight when it comes round the wall to where the player is, and
/// is timed from the first unseen tick. A `budget` of work a tick that is not the content's builds the graphs at once;
/// at the content's, the first route takes some hundreds of ticks, longer than the mob remembers, which is why it
/// is kept in sight. A mob with no route is kept in sight for `staging` ticks.
fn wall_course(
    kind: &str,
    gap: std::ops::RangeInclusive<i32>,
    budget: Option<u32>,
    staging: Option<u64>,
) -> WallCourse {
    let mut arena = match budget {
        Some(units) => Arena::open_with(|options| options.content.world.nav_work_per_tick = Some(units)),
        None => Arena::open(),
    };
    let at = boundary_offset(&arena);
    // Five voxels each side of the wall, in metres from the centre.
    let metres = |voxels: i32| f32::from(i16::try_from(voxels).expect("a few voxels")) * VOXEL_METRES;
    let player = arena.add_player(0, metres(at + 5), 0.0);
    arena.settle();
    wall_with_a_gap(&mut arena, at, gap.clone());
    window(&mut arena, at, "glass");
    let mob = arena.add_mob(kind, metres(at - 6), 0.0);
    let place = standing_voxel(&arena, [at + 5, 1, 0]);
    face(&mut arena, mob, &place);
    let here = arena.sim.actors.get(mob).expect("mob").state.position;
    assert_ne!(here.chunk, place.chunk, "the course crosses a chunk boundary");
    let habitus =
        *arena.shared.options.habitus_table.of(arena.sim.actors.get(mob).expect("mob").kind).expect("habitus");
    let remembers = arena.sim.mobs.get(mob).expect("mob").hunt.expect("it hunts").give_up_ticks;
    let hz = f32::from(u16::try_from(arena.shared.options.content.tick_hz).expect("a rate"));
    let target_of = |arena: &Arena| arena.sim.mobs.get(mob).expect("mob").target();

    // Until its first look at the player the mob has no sight of them.
    arena.run_until_look(player, Arena::step_tick);
    // In sight until the first route is adopted, or for as many ticks as the course's navigator took.
    let mut staged = 0;
    while staging.map_or(!arena.headed(mob), |ticks| staged < ticks) {
        assert!(staged < STAGING_LIMIT, "a heading is given within {STAGING_LIMIT} ticks");
        arena.step_tick();
        staged += 1;
        let held = target_of(&arena).expect("the mob sees the player");
        assert!(held.handle == player && arena.holds_sight(mob, player), "in sight at staging tick {staged}: {held:?}");
    }

    // The glass is closed: the player's next look is the first that fails, with the target still the player and the
    // place where it saw them. Until then the mob holds its sight; the course is timed from that look.
    window(&mut arena, at, "stone");
    arena.run_until_look(player, Arena::step_tick);
    arena.step_tick();
    let held = target_of(&arena).expect("it still has its target");
    assert_eq!((held.handle, held.ticks_unseen), (player, 1), "the first unseen tick: {held:?}");
    let seen_at = held.last_seen.to(&place);
    assert!(seen_at[0].hypot(seen_at[1]).hypot(seen_at[2]) < 0.3, "the place it saw them: {held:?}");
    let origin = standing_voxel(&arena, [0, 1, 0]);
    let voxels = |position: &MorkPosition| {
        let [x, _, z] = origin.to(position);
        [x / VOXEL_METRES, z / VOXEL_METRES]
    };
    let from = voxels(&arena.sim.actors.get(mob).expect("mob").state.position);
    let to = [f32::from(i16::try_from(at + 5).expect("a few voxels")), 0.0];
    let bound = (1.5 * wall_route_m(from, to, at, &gap, habitus.reach) / habitus.walk_speed + 2.0) * hz;

    let (mut arrived, mut regained) = (None, None);
    for tick in 1..remembers - 1 {
        arena.step_tick();
        if regained.is_none() && arena.saw_at(mob, player) {
            regained = Some(tick);
        }
        if arrived.is_none() && distance_to(&arena, mob, &place) <= habitus.reach {
            arrived = Some(tick);
        }
    }
    WallCourse { staged, arrived, regained, bound, remembers }
}

/// The wall's window: the columns at the wall's two voxels in x, in z `WINDOW_Z`, four high, made of `name`.
fn window(arena: &mut Arena, at: i32, name: &str) {
    let (cx, cz) = arena.centre;
    for dz in WINDOW_Z {
        for dx in at - 1..=at {
            for dy in 1..=4 {
                let _ = arena.sim.edit(VoxelPos::new(cx + dx, arena.floor_y + dy, cz + dz), block(name), &arena.shared);
            }
        }
    }
}

/// A wall course for a navigator through `gap` that arrives within its bound and sees the player again, and for a
/// steerer, kept in sight as long as the navigator was, that stalls at the wall and never does.
fn navigator_arrives_and_steerer_stalls(gap: std::ops::RangeInclusive<i32>, budget: Option<u32>) {
    let navigator = wall_course(NAVIGATOR, gap.clone(), budget, None);
    assert!(
        navigator.arrived_in_time(),
        "the navigator arrives within its bound and sees the player again: {navigator:?}"
    );
    let steerer = wall_course(STEERER, gap, budget, Some(navigator.staged));
    assert_eq!(steerer.staged, navigator.staged, "the control saw the player as long as the navigator did");
    assert_eq!((steerer.arrived, steerer.regained), (None, None), "the steerer stalls at the wall: {steerer:?}");
}

#[test]
fn a_navigator_goes_round_a_wall_to_a_player_it_lost_sight_of_and_a_steerer_does_not() {
    navigator_arrives_and_steerer_stalls(3..=5, Some(QUICK));
}

#[test]
fn a_navigator_goes_through_a_doorway_two_voxels_wide_and_a_steerer_does_not() {
    // The generated buildings' doors are two voxels wide, which zombie_1's 0.7 m box passes only on the lane
    // down the middle that its corner anchors make.
    navigator_arrives_and_steerer_stalls(4..=5, Some(QUICK));
}

#[test]
fn a_navigator_goes_through_a_doorway_at_the_shipped_budget_and_a_steerer_does_not() {
    // The shipped budget, which builds the graphs over a course in some hundreds of ticks.
    navigator_arrives_and_steerer_stalls(4..=5, None);
}

#[test]
fn the_same_course_takes_the_same_ticks() {
    for gap in [3..=5, 4..=5] {
        let first = wall_course(NAVIGATOR, gap.clone(), Some(QUICK), None);
        assert!(first.arrived_in_time(), "the navigator arrives through a gap of {gap:?}: {first:?}");
        assert_eq!(first, wall_course(NAVIGATOR, gap.clone(), Some(QUICK), None), "the same ticks through {gap:?}");
    }
}

/// The hunt's walk to the place it last saw its target, which it stands at until it forgets, for any kind of
/// pursuer; and what a navigator's routes do through it.
fn walks_to_last_seen_stands_and_forgets(kind: &str) {
    let mut arena = Arena::open();
    // Outside reach (1.5 m) and well within what the kind walks in `give_up_s`.
    let p0 = arena.add_player(0, 2.5, 0.0);
    arena.settle();
    let mob = arena.add_mob(kind, 0.0, 0.0);
    let ahead = arena.sim.actors.get(p0).expect("p0").state.position;
    face(&mut arena, mob, &ahead);
    arena.step_to_look(p0);
    let target = arena.sim.mobs.get(mob).expect("mob").target().expect("seen");
    assert_eq!(target.handle, p0);
    let last_seen = target.last_seen;

    // The loss comes with the mob separated from the last seen place by more than its reach, so that the walk
    // after it is a walk: the live night hunt, whose pace is the host's, leaves that proof to here.
    let at_loss = arena.sim.actors.get(mob).expect("mob").state.position;
    let separation = distance_to(&arena, mob, &last_seen);
    assert!(separation >= 1.4, "separated from the last seen place at the loss ({separation:.2} m)");
    // 15 m away is inside the 16 m the sim holds and outside the 12 m the mob sees.
    arena.sim.actors.get_mut(p0).expect("p0").state = arena.standing_past_the_floor_at(15.0, 0.0);
    let give_up = arena.sim.mobs.get(mob).expect("mob").hunt.expect("it hunts").give_up_ticks;
    // The first look that fails is where it starts to count.
    arena.step_to_look(p0);
    assert_eq!(arena.sim.mobs.get(mob).expect("mob").target().expect("remembered").ticks_unseen, 1);
    let kind_number = arena.sim.actors.get(mob).expect("mob").kind;
    let arrive_m = arena.shared.options.hunt_table.of(kind_number).expect("it hunts").arrive_m;
    let mut arrived = None;
    for unseen in 2..give_up {
        arena.step_tick();
        assert!(arena.sim.mobs.get(mob).expect("mob").target().is_some(), "remembers at unseen tick {unseen}");
        if distance_to(&arena, mob, &last_seen) <= arrive_m {
            arrived = Some(unseen);
            break;
        }
    }
    let arrived = arrived.expect("arrived at the last seen place before it forgot");
    let walked = at_loss.to(&arena.sim.actors.get(mob).expect("mob").state.position);
    let walked = walked[0].hypot(walked[2]);
    assert!(
        walked >= separation - arrive_m - 0.05,
        "walked {walked:.2} m from the loss to the last seen place, {separation:.2} m away"
    );
    assert!(arrived + 10 < give_up, "arrived at unseen tick {arrived}, leaving room to stand before {give_up}");
    let mut remaining = (give_up - 1) - arrived;
    while remaining > 0 && arena.sim.actors.get(mob).expect("mob").state.velocity.iter().any(|v| v.abs() > 0.0) {
        arena.step_tick();
        remaining -= 1;
    }
    assert!(remaining >= 5, "came to rest with {remaining} remembering ticks left");
    let stood = arena.sim.actors.get(mob).expect("mob").state.position;
    for _ in 0..remaining {
        arena.step_tick();
        assert!(arena.sim.mobs.get(mob).expect("mob").target().is_some(), "remembers while standing");
        let moved = stood.to(&arena.sim.actors.get(mob).expect("mob").state.position);
        assert_eq!(moved, [0.0, 0.0, 0.0], "moved while standing at the last seen place");
    }
    arena.step_tick();
    assert!(arena.sim.mobs.get(mob).expect("mob").target().is_none(), "forgot within a tick of give_up_s");
    // A tick on, the pursuer is no one's follower and its slot is free.
    arena.step_tick();
    let nav = arena.stats().nav;
    assert_eq!(nav.slots_in_use, 0, "the forgotten goal's slot is released");
    if kind == NAVIGATOR {
        assert!(nav.builds_completed >= 1 && nav.routes_adopted >= 1, "the navigator followed a field: {nav:?}");
        assert!(nav.slots_released >= 1);
    } else {
        assert_eq!(nav.builds_started, 0, "a steerer asks for no field");
    }
}

#[test]
fn a_navigator_walks_to_the_last_seen_place_stands_and_forgets_after_give_up() {
    walks_to_last_seen_stands_and_forgets(NAVIGATOR);
}

#[test]
fn a_steerer_walks_to_the_last_seen_place_stands_and_forgets_after_give_up() {
    walks_to_last_seen_stands_and_forgets(STEERER);
}

/// An arena with a player held out of sight at 15 m, where the mobs added are told what they remember.
fn out_of_sight(change: impl FnOnce(&mut crate::ServerOptions)) -> (Arena, ActorHandle) {
    let mut arena = Arena::open_with(change);
    let player = arena.add_player(0, 15.0, 0.0);
    // Ground under the player, who stands past the floor's edge: a pursuer is routed only while it is stepped, and
    // a player who falls takes the sim's reach down with them.
    let (cx, cz) = arena.centre;
    for [dx, dz] in (-2..=2).flat_map(|dx| (-2..=2).map(move |dz| [dx, dz])) {
        let under = VoxelPos::new(cx + 30 + dx, arena.floor_y, cz + dz);
        let _ = arena.sim.edit(under, block("stone"), &arena.shared);
    }
    arena.settle();
    (arena, player)
}

#[test]
fn pursuers_that_lost_sight_at_the_same_cell_follow_one_field_and_at_different_cells_two() {
    let (mut arena, player) = out_of_sight(|_| {});
    let (a, b) = (arena.add_mob(NAVIGATOR, -4.0, 0.0), arena.add_mob(NAVIGATOR, -4.0, 2.0));
    remember(&mut arena, a, player, [-12, 6]);
    remember(&mut arena, b, player, [-12, 6]);
    step_until(&mut arena, 200, "both are given a route", |arena| {
        route_of(arena, a).is_some() && route_of(arena, b).is_some()
    });
    let (ra, rb) = (route_of(&arena, a), route_of(&arena, b));
    assert_eq!(ra, rb, "one field");
    assert_eq!(arena.stats().nav.builds_started, 1);
    assert_eq!(arena.stats().nav.slots_in_use, 1);

    remember(&mut arena, b, player, [-10, 4]);
    step_until(&mut arena, 200, "the second is given a route of its own", |arena| {
        route_of(arena, b).is_some() && route_of(arena, b) != route_of(arena, a)
    });
    let (ra, rb) = (route_of(&arena, a), route_of(&arena, b));
    assert!(ra.is_some() && rb.is_some() && ra != rb, "two fields: {ra:?} {rb:?}");
    assert_eq!(arena.stats().nav.slots_in_use, 2);
}

#[test]
fn a_pursuer_that_perceives_a_built_goal_follows_its_slot_with_no_build_and_one_in_a_build_joins_its_cohort() {
    // A budget that makes a build last ticks, so a second pursuer can come while one runs.
    let (mut arena, player) = out_of_sight(|options| options.content.world.nav_work_per_tick = Some(SLOW));
    let first = arena.add_mob(NAVIGATOR, -4.0, 0.0);
    remember(&mut arena, first, player, [-12, 6]);
    arena.step_tick();
    let joiner = arena.add_mob(NAVIGATOR, -4.0, 2.0);
    remember(&mut arena, joiner, player, [-12, 6]);
    arena.step_tick();
    assert_eq!(arena.stats().nav.builds_completed, 0, "the build is still running when the joiner comes");
    while arena.stats().nav.builds_completed == 0 {
        assert!(arena.tick < 400, "the build completes");
        arena.step_tick();
    }
    arena.step_tick();
    let nav = arena.stats().nav;
    assert_eq!(nav.builds_started, 1, "one build for the two: {nav:?}");
    assert_eq!(nav.routes_adopted, 2, "both adopt the completed build: {nav:?}");
    assert!(route_of(&arena, first).is_some() && route_of(&arena, first) == route_of(&arena, joiner));

    // One more perceives the goal now complete: it follows the slot in the next navigation phase, no build.
    let late = arena.add_mob(NAVIGATOR, -4.0, -2.0);
    remember(&mut arena, late, player, [-12, 6]);
    arena.step_tick();
    let nav = arena.stats().nav;
    assert_eq!(nav.builds_started, 1);
    assert_eq!(nav.routes_shared, 1, "{nav:?}");
    assert_eq!(route_of(&arena, late), route_of(&arena, first));
}

#[test]
fn a_moving_player_is_followed_by_adopting_each_completed_build_and_with_one_slot_by_replacement() {
    for fields in [None, Some(1)] {
        let (mut arena, player) = out_of_sight(|options| {
            options.content.world.nav_work_per_tick = Some(MEDIUM);
            if let Some(fields) = fields {
                options.content.capacity.nav_fields = Some(fields);
            }
        });
        // The player runs from the centre to 7 m past it at 2 m/s, in sight of a mob that walks at 3 m/s
        // from 8 m behind it, so that the goal it follows moves a cell every few ticks.
        let mob = arena.add_mob(NAVIGATOR, -8.0, 0.0);
        let player_at = |arena: &mut Arena, tick: u64| {
            let x = 2.0 * f32::from(u16::try_from(tick).expect("a few ticks")) / 30.0;
            arena.sim.actors.get_mut(player).expect("player").state = arena.standing_at(x.min(7.0), 0.0);
        };
        player_at(&mut arena, 0);
        let ahead = arena.sim.actors.get(player).expect("player").state.position;
        face(&mut arena, mob, &ahead);
        let gap =
            |arena: &Arena| distance_to(arena, mob, &arena.sim.actors.get(player).expect("player").state.position);
        let at_start = gap(&arena);
        let run = 108;
        // The gap at each tick a build was adopted.
        let mut adoptions = Vec::new();
        for tick in 1..=run {
            let before = arena.stats().nav;
            player_at(&mut arena, tick);
            arena.step_tick();
            let after = arena.stats().nav;
            // One pursuer, so each build completed is adopted in the tick it completes.
            assert_eq!(
                after.routes_adopted - before.routes_adopted,
                after.builds_completed - before.builds_completed,
                "a completed build is adopted at once (tick {tick}, fields {fields:?})"
            );
            if after.routes_adopted > before.routes_adopted {
                adoptions.push(gap(&arena));
            }
            if after.builds_completed >= 1 {
                assert!(
                    route_of(&arena, mob).is_some(),
                    "never without a route once given one (tick {tick}, fields {fields:?})"
                );
            }
        }
        assert!(adoptions.len() >= 3, "adopts as the goal moves: {adoptions:?}");
        for pair in adoptions.windows(2).filter(|pair| pair[0] > 3.0) {
            assert!(pair[1] < pair[0], "the mob closes on the player between adoptions: {adoptions:?}");
        }
        let nav = arena.stats().nav;
        assert!(nav.builds_completed >= 3, "builds keep completing as the goal moves: {nav:?}");
        assert!(
            nav.routes_adopted + 1 >= nav.builds_completed,
            "each completed build is adopted (the last may be placed as the run ends): {nav:?}"
        );
        assert!(nav.routes_adopted >= run / 60, "adopts at least once in 2 s: {nav:?}");
        assert!(gap(&arena) + 1.0 < at_start, "the mob gains on the player: {at_start} m to {} m", gap(&arena));
    }
}

#[test]
fn a_slot_made_dirty_by_an_edit_is_rebuilt_in_the_build_slab_and_its_follower_keeps_a_route() {
    let (mut arena, player) = out_of_sight(|options| options.content.capacity.nav_fields = Some(1));
    let mob = arena.add_mob(NAVIGATOR, -4.0, 0.0);
    remember(&mut arena, mob, player, [-12, 6]);
    while route_of(&arena, mob).is_none() {
        assert!(arena.tick < 200, "a route is given");
        arena.step_tick();
    }
    assert_eq!(arena.stats().nav.builds_completed, 1);
    // A voxel on the floor in the field's box, away from the mob.
    let (cx, cz) = arena.centre;
    let _ = arena.sim.edit(VoxelPos::new(cx - 14, arena.floor_y + 1, cz + 4), block("stone"), &arena.shared);
    let before = route_of(&arena, mob);
    for _ in 0..40 {
        arena.step_tick();
        assert_eq!(route_of(&arena, mob), before, "the follower keeps its route throughout");
    }
    let nav = arena.stats().nav;
    assert_eq!(nav.builds_started, 2, "{nav:?}");
    assert_eq!(nav.builds_completed, 2, "the slot replaced itself: {nav:?}");
    assert_eq!(nav.slots_released, 0);
}

#[test]
fn an_edit_during_a_build_restarts_it() {
    let (mut arena, player) = out_of_sight(|options| options.content.world.nav_work_per_tick = Some(SLOW));
    let mob = arena.add_mob(NAVIGATOR, -4.0, 0.0);
    remember(&mut arena, mob, player, [-12, 6]);
    for _ in 0..3 {
        arena.step_tick();
    }
    let nav = arena.stats().nav;
    assert_eq!((nav.builds_started, nav.builds_completed), (1, 0), "a build is running: {nav:?}");
    let (cx, cz) = arena.centre;
    let _ = arena.sim.edit(VoxelPos::new(cx - 14, arena.floor_y + 1, cz + 4), block("stone"), &arena.shared);
    arena.step_tick();
    assert_eq!(arena.stats().nav.builds_restarted, 1);
    while route_of(&arena, mob).is_none() {
        assert!(arena.tick < 600, "the restarted build completes");
        arena.step_tick();
    }
    assert_eq!(arena.stats().nav.builds_completed, 1);
}

/// The slots of two pursuers' routes, at one tick.
type RoutePair = (Option<u8>, Option<u8>);

/// What two pursuers wanting different goals through one slot are given, tick by tick.
fn one_slot_trace() -> (Vec<RoutePair>, crate::stats::NavStats) {
    let (mut arena, player) = out_of_sight(|options| options.content.capacity.nav_fields = Some(1));
    let (a, b) = (arena.add_mob(NAVIGATOR, -4.0, 0.0), arena.add_mob(NAVIGATOR, -4.0, 2.0));
    remember(&mut arena, a, player, [-12, 6]);
    remember(&mut arena, b, player, [-10, -6]);
    let trace = (0..120)
        .map(|_| {
            arena.step_tick();
            (route_of(&arena, a), route_of(&arena, b))
        })
        .collect();
    (trace, arena.stats().nav)
}

#[test]
fn with_one_slot_each_completion_takes_it_the_other_is_released_and_each_is_given_a_route_in_turn() {
    let (trace, nav) = one_slot_trace();
    assert!(trace.iter().any(|route| route.0.is_some()), "the first is given a route");
    assert!(trace.iter().any(|route| route.1.is_some()), "the second is given a route");
    assert!(trace.iter().all(|route| !(route.0.is_some() && route.1.is_some())), "one slot serves one at a time");
    // Who holds the slot, each time it changes hands.
    let mut owners = Vec::new();
    for route in &trace {
        let owner = match route {
            (Some(_), None) => 0,
            (None, Some(_)) => 1,
            _ => continue,
        };
        if owners.last() != Some(&owner) {
            owners.push(owner);
        }
    }
    assert!(owners.len() >= 4, "each takes the slot more than once, alternating: {owners:?}");
    assert!(owners.windows(2).all(|pair| pair[0] != pair[1]));
    let handovers = u32::try_from(owners.len() - 1).expect("a few");
    assert_eq!(
        u32::try_from(nav.routes_released_by_saturation).expect("a few"),
        handovers,
        "each hand-over released the holder: {nav:?}"
    );
    assert_eq!(one_slot_trace().0, trace, "the same ticks on two runs");
}

#[test]
fn a_goal_outside_the_held_places_gives_no_route_and_no_stall() {
    let (mut arena, player) = out_of_sight(|_| {});
    let (lost, found) = (arena.add_mob(NAVIGATOR, -4.0, 0.0), arena.add_mob(NAVIGATOR, -4.0, 2.0));
    remember(&mut arena, lost, player, [-12, 6]);
    // A place a world away from anything held.
    let far = MorkPosition::of_voxel_centre([arena.centre.0 + 4000, arena.floor_y + 1, arena.centre.1]);
    arena.sim.mobs.get_mut(lost).expect("mob").hunt.as_mut().expect("it hunts").target =
        Some(Target { handle: player, last_seen: far, ticks_unseen: 0 });
    remember(&mut arena, found, player, [-12, 6]);
    step_until(&mut arena, 200, "the other pursuer is given its route", |arena| route_of(arena, found).is_some());
    assert_eq!(route_of(&arena, lost), None);
    assert_eq!(arena.stats().nav.builds_started, 1);
}

#[test]
fn a_place_reused_for_another_chunk_drops_its_graphs() {
    let (mut arena, player) = out_of_sight(|_| {});
    let mob = arena.add_mob(NAVIGATOR, -4.0, 0.0);
    remember(&mut arena, mob, player, [-12, 6]);
    while route_of(&arena, mob).is_none() {
        assert!(arena.tick < 200, "a route is given");
        arena.step_tick();
    }
    let routes = arena.sim.navigation.as_ref().expect("navigation");
    let held = routes.graphs_held(&arena.sim.residency);
    assert!(held > 0 && routes.graphs_agree_with(&arena.sim.residency));
    // The player goes where the places held are given to other chunks.
    let far = MorkPosition::of_voxel_centre([arena.centre.0 + 640, arena.floor_y + 1, arena.centre.1]);
    arena.sim.actors.get_mut(player).expect("player").state.position = far;
    for _ in 0..40 {
        arena.step_tick();
        let routes = arena.sim.navigation.as_ref().expect("navigation");
        assert!(routes.graphs_agree_with(&arena.sim.residency), "no graph reads a chunk its place has left");
    }
}

#[test]
fn an_edit_above_a_chunk_boundary_reaches_the_cells_standing_below_it() {
    let arena = Arena::open();
    let class = arena.sim.navigation.as_ref().expect("navigation").body(0);
    // The first layer of the chunk above: the body's head reaches up into it from the layers below.
    let (low, high) = edit_region(class, [3, 80, 3]);
    assert_eq!((low.y, high.y), (4, 5), "the chunk below is read, whose cells stand under the edit");
    let (low, _) = edit_region(class, [0, 80, 0]);
    assert_eq!((low.x, low.z), (-1, -1), "across a corner too");
}

/// The voxel offset from the arena's centre, along an axis of `centre`, that is the middle of a chunk's edge, so
/// that an edit there reaches no chunk beside its own.
fn mid_chunk_offset(centre: i32) -> i32 {
    (-14..=14).find(|offset| (centre + offset).rem_euclid(16) == 8).expect("a chunk's middle within the floor")
}

#[test]
fn an_edit_above_a_built_cell_on_the_layer_under_a_chunk_boundary_rebuilds_its_column_and_its_field() {
    let (mut arena, player) = out_of_sight(|options| options.content.capacity.nav_fields = Some(1));
    // A platform whose top is the last layer under the boundary: the cell on it stands in the chunk below the
    // edited voxel, which is the first layer of the chunk above.
    let (cx, cz) = arena.centre;
    let (dx, dz) = (mid_chunk_offset(cx), mid_chunk_offset(cz));
    let top = 64 + 15 - 1;
    assert_eq!((top + 1) % 16, 15, "the platform's cell rests on the chunk's last layer");
    for x in dx - 1..=dx + 1 {
        for z in dz - 1..=dz + 1 {
            for y in 65..=top {
                let _ = arena.sim.edit(VoxelPos::new(cx + x, y, cz + z), block("stone"), &arena.shared);
            }
        }
    }
    let mob = arena.add_mob(NAVIGATOR, -4.0, 0.0);
    // The platform is laid where the mob stands, so that its field is searched whole, for a follower off the graph.
    // The mob is made the full tier's: one with a block in its body is the reduced tier's, which is not routed.
    arena.sim.mobs.get_mut(mob).expect("mob").tier = crate::mobs::Tier::Full;
    remember(&mut arena, mob, player, [-12, 6]);
    step_until(&mut arena, 200, "a route is given", |arena| route_of(arena, mob).is_some());
    arena.step_tick();
    let before = arena.stats().nav;
    let routes = arena.sim.navigation.as_ref().expect("navigation");
    assert!(routes.graphs_held(&arena.sim.residency) >= 2, "the layers either side of the boundary have graphs");
    // The platform's middle cell, in the chunk under the boundary: the last layer of it.
    let below = ChunkPos::new((cx + dx) >> 4, top >> 4, (cz + dz) >> 4);
    let column = usize::try_from(((cz + dz) & 15) * 16 + ((cx + dx) & 15)).expect("a column");
    let rests_on_the_last_layer = |arena: &Arena| {
        let routes = arena.sim.navigation.as_ref().expect("navigation");
        let cells = routes.cells_of(&arena.sim.residency, 0, below, column)?;
        Some(cells.iter().any(|cell| cell.rest == 15))
    };
    assert_eq!(rests_on_the_last_layer(&arena), Some(true), "the platform's cell is built");

    let _ = arena.sim.edit(VoxelPos::new(cx + dx, top + 2, cz + dz), block("stone"), &arena.shared);
    // The voxel over the platform takes the cell's clearance, so the column in the chunk under it is not read as it
    // was: it is stale until something asks for it, and then as the world is.
    for _ in 0..40 {
        assert_ne!(rests_on_the_last_layer(&arena), Some(true), "the column under the boundary is as the world is");
        arena.step_tick();
        let routes = arena.sim.navigation.as_ref().expect("navigation");
        assert!(routes.graphs_agree_with(&arena.sim.residency));
    }
    let nav = arena.stats().nav;
    assert!(nav.columns_built > before.columns_built, "{nav:?}");
    assert_eq!(nav.builds_started - before.builds_started, 1, "the field over them is rebuilt: {nav:?}");
    assert_eq!(nav.builds_completed - before.builds_completed, 1, "{nav:?}");
}

#[test]
fn removing_and_restoring_the_landing_of_a_maximum_drop_rebuilds_its_source_s_column_across_a_chunk_layer() {
    let (mut arena, player) = out_of_sight(|_| {});
    // A pillar to layer 81 and another beside it to layer 78, three blocks lower and the last under the chunk
    // layer's boundary (layer 80): the source of the drop stands on the one, in the chunk layer over the landing's.
    let (cx, cz) = arena.centre;
    let (mid_x, mid_z) = (mid_chunk_offset(cx), mid_chunk_offset(cz));
    let columns = |from: i32, to: i32| (from..=to).flat_map(move |x| (mid_z - 1..=mid_z + 1).map(move |z| (x, z)));
    let set = |arena: &mut Arena, x: i32, y: i32, z: i32, with: &str| {
        let block = if with.is_empty() { mork_core::world::block::AIR } else { block(with) };
        let _ = arena.sim.edit(VoxelPos::new(cx + x, y, cz + z), block, &arena.shared);
    };
    for (x, z) in columns(mid_x - 7, mid_x + 2) {
        for y in 82..=87 {
            set(&mut arena, x, y, z, "");
        }
        for y in 65..=if x < mid_x { 81 } else { 78 } {
            set(&mut arena, x, y, z, "stone");
        }
    }
    let mob = arena.add_mob(NAVIGATOR, 0.0, 0.0);
    arena.sim.actors.get_mut(mob).expect("mob").state.position = standing_voxel(&arena, [mid_x - 7, 18, mid_z]);
    remember_at(&mut arena, mob, player, [mid_x + 1, 15, mid_z]);
    step_until(&mut arena, 200, "a route is given", |arena| route_of(arena, mob).is_some());

    // The source of the drop: the overhanging cell of the high pillar's last column, resting on layer 82, the
    // third of its chunk layer, with an edge to the landing's cell, on layer 79, the last of the one under.
    let source_chunk = ChunkPos::new((cx + mid_x) >> 4, 82 >> 4, (cz + mid_z) >> 4);
    let source_column = usize::try_from(((cz + mid_z) & 15) * 16 + ((cx + mid_x) & 15)).expect("a column");
    let drops_to_the_landing = |arena: &Arena| {
        let routes = arena.sim.navigation.as_ref().expect("navigation");
        let cells = routes.cells_of(&arena.sim.residency, 0, source_chunk, source_column)?;
        Some(cells.iter().any(|cell| cell.rest == 2 && (0..8).any(|at| cell.target(at) == Some((-1, 15)))))
    };
    assert_eq!(drops_to_the_landing(&arena), Some(true), "the box steps off the high pillar down its full limit");

    // Taking the landing's top layer away leaves a drop of four, past the limit; putting it back restores the
    // three. Each makes stale the source's column, in the chunk layer over the landing's, which is built again.
    for (with, edge) in [("", false), ("stone", true)] {
        let before = arena.stats().nav;
        for (x, z) in columns(mid_x, mid_x + 2) {
            set(&mut arena, x, 78, z, with);
        }
        arena.step_tick();
        step_until(&mut arena, 20, "the source's column is built again", |arena| drops_to_the_landing(arena).is_some());
        assert_eq!(drops_to_the_landing(&arena), Some(edge), "the source's edge follows the landing");
        step_until(&mut arena, 200, "a field is built over the new columns", |arena| {
            builds_finished(&arena.stats().nav) > builds_finished(&before)
        });
    }
    step_until(&mut arena, 200, "the pursuer has a route over the restored landing", |arena| {
        route_of(arena, mob).is_some()
    });
}

/// The builds a snapshot of the counters has seen end, whether they found a goal or not.
fn builds_finished(nav: &crate::stats::NavStats) -> u64 {
    nav.builds_completed + nav.builds_without_goal
}

/// A mob that hunts `player` and wants a route to the voxel at `at`, with the build slowed to take several ticks.
fn pursuing(arena: &mut Arena, player: ActorHandle, kind: &str, at: [i32; 2], dz: f32) -> ActorHandle {
    let mob = arena.add_mob(kind, -4.0, dz);
    remember(arena, mob, player, at);
    mob
}

#[test]
fn a_mob_that_turns_to_another_target_leaves_the_build_for_the_first_and_is_given_the_second_s() {
    let (mut arena, first) = out_of_sight(|options| options.content.world.nav_work_per_tick = Some(SLOW));
    let second = arena.add_player(1, 15.0, 4.0);
    let mob = pursuing(&mut arena, first, NAVIGATOR, [-12, 6], 0.0);
    for _ in 0..3 {
        arena.step_tick();
    }
    let nav = arena.stats().nav;
    assert_eq!((nav.builds_started, nav.builds_completed), (1, 0), "the first's build is running: {nav:?}");
    // It turns to the second, remembered elsewhere.
    remember(&mut arena, mob, second, [-10, -6]);
    step_until(&mut arena, 600, "the second's place is built", |arena| route_of(arena, mob).is_some());
    let nav = arena.stats().nav;
    assert_eq!(nav.builds_discarded, 1, "the first's build had nobody to take it: {nav:?}");
    assert_eq!((nav.builds_started, nav.builds_completed, nav.routes_adopted), (2, 1, 1), "{nav:?}");
    let routes = arena.sim.navigation.as_ref().expect("navigation");
    assert_eq!(routes.route_goal_of(usize::from(mob.id)), routes.goal_of(usize::from(mob.id)), "the second's field");
}

#[test]
fn a_mob_that_turns_to_another_target_drops_the_route_it_had() {
    let (mut arena, first) = out_of_sight(|_| {});
    let second = arena.add_player(1, 15.0, 4.0);
    let mob = pursuing(&mut arena, first, NAVIGATOR, [-12, 6], 0.0);
    step_until(&mut arena, 200, "a route is given", |arena| route_of(arena, mob).is_some());
    // The second is remembered at the same cell: its goal has that field, so the field is followed and kept.
    let built = arena.stats().nav.builds_started;
    remember(&mut arena, mob, second, [-12, 6]);
    arena.step_tick();
    assert!(route_of(&arena, mob).is_some(), "the field of its goal");
    let nav = arena.stats().nav;
    assert_eq!((nav.slots_released, nav.builds_started), (0, built), "nothing let go or built again: {nav:?}");
    // The first is remembered elsewhere.
    remember(&mut arena, mob, first, [-10, -6]);
    arena.step_tick();
    assert_eq!(route_of(&arena, mob), None, "the route is dropped with the target");
    assert_eq!(arena.stats().nav.slots_released, 1, "and the field nobody follows with it");
}

#[test]
fn an_edit_that_ends_a_build_ends_its_cohort_and_no_member_takes_the_field_of_another() {
    let (mut arena, player) = out_of_sight(|options| {
        options.content.world.nav_work_per_tick = Some(SLOW);
        options.content.capacity.nav_fields = Some(2);
    });
    let a = pursuing(&mut arena, player, NAVIGATOR, [-12, 6], 0.0);
    for _ in 0..2 {
        arena.step_tick();
    }
    assert_eq!(arena.stats().nav.builds_started, 1);
    // `a` is in the cohort of the build for the cell it remembered; it now remembers another, and a second mob
    // waits for a third.
    let b = pursuing(&mut arena, player, NAVIGATOR, [-6, -8], 2.0);
    remember(&mut arena, a, player, [-10, 10]);
    arena.step_tick();
    let nav = arena.stats().nav;
    assert_eq!((nav.builds_completed, nav.wanted_goals), (0, 2), "the build runs, two goals wait: {nav:?}");
    // The cell the build is for stops being one.
    let (cx, cz) = arena.centre;
    for y in 1..=3 {
        let _ = arena.sim.edit(VoxelPos::new(cx - 12, arena.floor_y + y, cz + 6), block("stone"), &arena.shared);
    }
    step_until(&mut arena, 100, "the build ends without a goal", |arena| arena.stats().nav.builds_without_goal == 1);
    step_until(&mut arena, 3000, "both are given a route", |arena| {
        route_of(arena, a).is_some() && route_of(arena, b).is_some()
    });
    let routes = arena.sim.navigation.as_ref().expect("navigation");
    for mob in [a, b] {
        let id = usize::from(mob.id);
        assert_eq!(routes.route_goal_of(id), routes.goal_of(id), "{mob:?} follows the field of its own goal");
    }
    assert_ne!(route_of(&arena, a), route_of(&arena, b), "two fields, for two goals");
}

#[test]
fn goals_that_all_change_at_once_near_the_table_s_capacity_are_all_wanted_and_all_built() {
    // Eight actors: the player and five mobs, each wanting a goal of its own, with a build in progress. The
    // four goals that wait and the five they move to are more than the table holds if the old stay until the
    // new are in.
    let (mut arena, player) = out_of_sight(|options| {
        options.content.capacity.actors = 8;
        options.content.capacity.players = 2;
        options.content.capacity.nav_fields = Some(5);
        options.content.world.nav_work_per_tick = Some(SLOWER);
    });
    let places = [[-12, 6], [-12, -6], [-10, 10], [-8, -10], [-6, 8]];
    let moved = [[-11, 8], [-11, -8], [-9, 12], [-7, -12], [-5, 10]];
    let mobs: Vec<ActorHandle> = places
        .iter()
        .zip([-6.0, -3.0, 0.0, 3.0, 6.0])
        .map(|(&at, dz)| pursuing(&mut arena, player, NAVIGATOR, at, dz))
        .collect();
    for _ in 0..2 {
        arena.step_tick();
    }
    let nav = arena.stats().nav;
    assert_eq!((nav.builds_started, nav.wanted_goals), (1, 4), "one is built, four wait: {nav:?}");
    // Every goal moves in the one tick: the four that waited are replaced by four, and the builder's by one.
    for (&mob, &at) in mobs.iter().zip(&moved) {
        remember(&mut arena, mob, player, at);
    }
    arena.step_tick();
    let nav = arena.stats().nav;
    assert_eq!(nav.builds_completed, 0, "the build is still running: {nav:?}");
    assert_eq!(nav.wanted_goals, 5, "every new goal is wanted, though the old ones filled the table: {nav:?}");
    // The builder's mob stays for the field of the goal it left, a route to an older place, and its own goal's turn
    // may come after all the others'.
    step_until(&mut arena, 6000, "all five follow the fields of their goals", |arena| {
        let routes = arena.sim.navigation.as_ref().expect("navigation");
        mobs.iter().all(|&mob| {
            let id = usize::from(mob.id);
            route_of(arena, mob).is_some() && routes.route_goal_of(id) == routes.goal_of(id)
        })
    });
}

#[test]
fn a_dirty_sole_slot_is_rebuilt_for_its_follower_before_the_goal_it_moved_to_which_is_built_after() {
    let (mut arena, player) = out_of_sight(|options| options.content.capacity.nav_fields = Some(1));
    let mob = pursuing(&mut arena, player, NAVIGATOR, [-12, 6], 0.0);
    step_until(&mut arena, 200, "a route is given", |arena| route_of(arena, mob).is_some());
    let id = usize::from(mob.id);
    let old_goal = arena.sim.navigation.as_ref().expect("navigation").goal_of(id);
    let (cx, cz) = arena.centre;
    let _ = arena.sim.edit(VoxelPos::new(cx - 14, arena.floor_y + 1, cz + 4), block("stone"), &arena.shared);
    remember(&mut arena, mob, player, [-10, -6]);
    step_until(&mut arena, 600, "the rebuild completes", |arena| arena.stats().nav.builds_completed == 2);
    let routes = arena.sim.navigation.as_ref().expect("navigation");
    assert_eq!(routes.route_goal_of(id), old_goal, "the rebuild came first, for the goal the slot held");
    assert_eq!(arena.stats().nav.routes_adopted, 2, "the follower adopted it");
    step_until(&mut arena, 600, "the goal it moved to is built", |arena| arena.stats().nav.builds_completed == 3);
    let routes = arena.sim.navigation.as_ref().expect("navigation");
    assert_eq!(routes.route_goal_of(id), routes.goal_of(id), "then its new goal's, in the one slot");
    assert!(route_of(&arena, mob).is_some());
}
