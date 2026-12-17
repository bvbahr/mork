//! The tracer's course (slice/flow, step 1c) over the content set that stages it: a zombie outside a generated
//! building's door sees a player in the room straight in from the door, which its box fits through only on the
//! doorway's middle line, so that going straight at the player stalls it on the frame; navigation's route is what
//! takes it through, and it is built while the player is in sight, as the first route over a building's chunks
//! takes longer than a zombie remembers. The player then steps out of sight, and the zombie goes to where it last
//! saw them.
use mork_core::world::coords::VOXEL_METRES;
use mork_core::world::worldgen::{Building, building_at};

use super::tests::*;
use super::*;

const SET: &str = "demo-doorway";

/// A column in the building's footprint, whichever the set's seed has there.
const INSIDE: [i32; 2] = [165, 20];

/// The most ticks the player is kept in sight waiting for a route: the first route over the building's chunks is
/// adopted a little after two hundred ticks at the shipped budget.
const SIGHT_TICKS: u64 = 600;

/// The ticks a zombie on the frame takes to come within reach of the room's place once it has a route, worked by
/// hand: the place is four voxels (two metres) on from where it stalls, and half a metre of lane to the doorway's
/// middle line makes the way two and a half; its reach is 1.5 m, so a metre is walked, at 3 m/s a chase (ten
/// ticks at thirty to the second). A second is allowed.
const ARRIVAL_TICKS: u64 = 30;

/// What came of a course.
#[derive(Debug)]
struct Course {
    /// The tick the first route was adopted, if one was.
    adopted: Option<u64>,
    /// The tick the player stepped out of sight.
    lost: u64,
    /// The tick the zombie first stood in the doorway.
    crossed: Option<u64>,
    /// The tick it first came within reach of where it last saw the player.
    arrived: Option<u64>,
    /// Where it last saw the player, as the sim kept it, when the course ended.
    remembered: Option<[i32; 3]>,
    /// The ticks it had gone without sensing the player when the course ended.
    unseen: Option<u64>,
}

fn building_of(arena: &Arena) -> Building {
    let (options, seed) = (&arena.shared.options, arena.shared.options.content.world.terrain_seed);
    building_at(&options.worldgen, seed, INSIDE[0], INSIDE[1]).expect("the set's seed puts a building there")
}

/// Where a player stands at the voxel `at`.
fn standing(at: [i32; 3]) -> MorkPosition {
    MorkPosition::of_voxel_centre(at).moved([0.0, 1e-3 - VOXEL_METRES / 2.0, 0.0]).expect("in world")
}

fn in_doorway(building: &Building, at: &MorkPosition) -> bool {
    let mid_x = i32::midpoint(building.min_x, building.max_x);
    let [x, y, z] = at.voxel();
    z == building.min_z && (mid_x - 1..=mid_x).contains(&x) && (building.base + 1..=building.base + 4).contains(&y)
}

/// The course with the zombie of the set, which `navigates` or goes straight at what it senses: the player in
/// sight in the room until `sight` ticks have passed, or, with none given, until the zombie has a route; then out
/// of sight, for as long as the zombie remembers.
fn course(navigates: bool, sight: Option<u64>) -> Course {
    let mut arena = Arena::generated(SET);
    let building = building_of(&arena);
    let mid_x = i32::midpoint(building.min_x, building.max_x);
    let floor = building.base + 1;
    let player = arena.join(0);
    arena.settle();
    if !navigates {
        arena.sim.navigation = None;
    }
    let player_kind = arena.shared.options.habitus_table.player_kind();
    let mob = arena
        .sim
        .actors
        .iter()
        .find(|(_, actor)| actor.kind != player_kind)
        .map(|(handle, _)| handle)
        .expect("the set places a zombie");
    let reach = {
        let kind = arena.sim.actors.get(mob).expect("mob").kind;
        arena.shared.options.habitus_table.of(kind).expect("habitus").reach
    };
    let remembered = arena.sim.mobs.get(mob).expect("mob").give_up_ticks;

    // In the room straight in from the door, in the zombie's sight.
    let seen_at = [mid_x, floor, building.min_z + 3];
    let place = standing(seen_at);
    let home = arena.sim.actors.get(player).expect("player").state.position;
    arena.sim.actors.get_mut(player).expect("player").state.position = place;

    let mut crossed = None;
    let mut adopted = None;
    let started = arena.tick;
    loop {
        arena.step_tick();
        let here = arena.sim.actors.get(mob).expect("mob").state.position;
        if crossed.is_none() && in_doorway(&building, &here) {
            crossed = Some(arena.tick - started);
        }
        if adopted.is_none() && arena.stats().nav.routes_adopted > 0 {
            adopted = Some(arena.tick - started);
        }
        let waited = arena.tick - started;
        if sight.map_or(adopted.is_some() || waited >= SIGHT_TICKS, |ticks| waited >= ticks) {
            break;
        }
    }
    let lost = arena.tick - started;

    // Out of sight: back where the player joined, behind and to the side of a zombie that faces the room.
    arena.sim.actors.get_mut(player).expect("player").state.position = home;
    let mut arrived = None;
    for _ in 1..remembered {
        arena.step_tick();
        let here = arena.sim.actors.get(mob).expect("mob").state.position;
        if crossed.is_none() && in_doorway(&building, &here) {
            crossed = Some(arena.tick - started);
        }
        let d = here.to(&place);
        if arrived.is_none() && d[0].hypot(d[2]) <= reach {
            arrived = Some(arena.tick - started);
        }
    }
    let target = arena.sim.mobs.get(mob).expect("mob").target;
    Course {
        adopted,
        lost,
        crossed,
        arrived,
        remembered: target.map(|target| target.last_seen.voxel()),
        unseen: target.map(|target| target.ticks_unseen),
    }
}

#[test]
fn a_zombie_stalled_on_the_doorway_frame_goes_through_it_on_its_route_to_where_it_last_saw_a_player() {
    let navigator = course(true, None);
    let adopted = navigator.adopted.expect("a route is adopted while the player is in sight");
    assert!(navigator.crossed.is_some_and(|tick| tick > adopted), "it crosses on its route, not before: {navigator:?}");
    assert!(
        navigator.arrived.is_some_and(|tick| tick <= adopted + ARRIVAL_TICKS),
        "it comes within reach of the place within {ARRIVAL_TICKS} ticks of the route: {navigator:?}"
    );
    assert_eq!(navigator.remembered, Some([165, -67, 17]), "the sim kept where it last saw the player");
    assert!(navigator.unseen.is_some_and(|ticks| ticks > 0), "and the player was out of its sight: {navigator:?}");

    // Straight at the player it stalls on the frame for as long as the navigator saw them, and after.
    let steerer = course(false, Some(navigator.lost));
    assert!(steerer.crossed.is_none() && steerer.arrived.is_none(), "going straight at it, it stalls: {steerer:?}");
    assert!(steerer.unseen.is_some_and(|ticks| ticks > 0), "though the player was out of its sight: {steerer:?}");
}
