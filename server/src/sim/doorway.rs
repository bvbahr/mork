//! The tracer's course (slice/flow, step 1c) over the content set that stages it, whose zombie is given the test
//! navigator's routes and memory: outside a generated building's door it sees a player in the room straight in from
//! the door, which its box fits through only on the doorway's middle line, so that going straight at the player
//! stalls it on the frame; navigation's route is what takes it through, and it is built from the zombie's first look
//! at the player, in a fraction of what it remembers them for.
//!
//! The course asks of the route what the flow criterion does: the player stays in sight, nothing written into what the
//! zombie remembers, until the route is adopted, and the zombie holds them as its target on every tick of it. That is
//! the course's staging and not the route's need (the cold start, below). Then they step aside, 3.5 m from where the
//! zombie last saw them, behind the wall's solid beside the door. A mob holds its sight until the player's next look,
//! so the navigator goes on for the ticks until then and loses them at it, remembering the place in the room, and sees
//! them again as it comes to the lane, before it is through. It arrives within its reach of the player, within 1.5 L /
//! walk speed + 2 s of that failing look, L being the shortest walkable route worked by hand: from where it stands at
//! the look, straight to the doorway's lane a body's half width out from the wall, along the lane, the only one its box
//! fits, and straight on to the player, less the reach.
//!
//! The player who is lost at the zombie's first look, before any route can exist, hides under the floor, and the
//! navigator reaches the place it remembers within the same bound, on ground with no graph built (the cold start).
//!
//! The steerer is the control the criterion names: the same knowledge of the target, and no route. What its senses
//! give its hunt each tick is replaced, before the hunt decides, by what the navigator's gave, so that the two differ
//! by the navigation entry alone: the player seen until the navigator's failing look, then the room's place with the
//! count of unseen ticks and the sight regained as the navigator had them. It goes straight, and stalls.
use mork_core::content::SharedContent;
use mork_core::world::coords::VOXEL_METRES;
use mork_core::world::worldgen::{Building, building_at};

use super::pursuit::NAVIGATOR;
use super::tests::*;
use super::*;
use crate::block::{test_options, test_shared};

const SET: &str = "demo-doorway";

const ZOMBIE: &str = "mork.bestiary:zombie_1";

/// The seconds the course's zombie remembers a player it lost.
const MEMORY_S: f32 = 5.0;

/// A column in the building's footprint, whichever the set's seed has there.
const INSIDE: [i32; 2] = [165, 20];

/// The voxel the sim keeps as where the player was last seen: the room's column in line with the door, 3 in.
const LAST_SEEN: [i32; 3] = [165, -67, 17];

/// The most ticks after the player gets out of sight that the navigator may take to lose sight of them.
const FIRST_UNSEEN_TICKS: u64 = 6;

/// The most ticks the player is kept in sight waiting for a route. The first route over the building's chunks is a
/// field stopped at the zombie, built on ground with no graph at the routing fixture's budget (the shipped set routes
/// nothing): this bound holds a first route on cold ground to that budget.
const SIGHT_TICKS: u64 = 600;

/// Where the player steps to, in voxels east of the column they were seen in: hidden by the wall beside the door
/// from a zombie stalled on the frame, or short of it on the doorway's lane, and for the few ticks it goes on before
/// its next look, in view of it once it is on its way through (it sees them again as it comes to the lane, before it
/// is through).
const ASIDE: i32 = 7;

/// The lane through the doorway a zombie's box fits, in metres either side of its middle line.
const LANE_HALF_WIDTH: f32 = 0.15;

/// A zombie's box's half width, in metres: the clearance its centre keeps from a face it goes along.
const BODY_HALF_WIDTH: f32 = 0.35;

/// How far under the room's floor, in voxels, a player hides who is not to be seen again, in the chunk they stood in.
const BELOW: i32 = 8;

/// When the player gets out of sight, and where to.
#[derive(Clone, Copy)]
enum Loses {
    /// Once the zombie has a route: aside, where the zombie finds them on its way in.
    OnceRouted,
    /// At the zombie's first look, before it can have a route: under the floor, where it does not find them, so
    /// that what it goes to is the place it remembers.
    AtFirstLook,
}

/// What came of a course.
#[derive(Debug)]
struct Course {
    /// What its hunt was given by its senses each tick of the course, which is what its steering consumed.
    senses: Vec<Senses>,
    /// The target the zombie held after each tick of the course.
    targets: Vec<Option<Target>>,
    /// The tick the first route was adopted, if one was while the player was in sight.
    adopted: Option<u64>,
    /// Whether a route had been adopted by the look that failed.
    routed_at_loss: bool,
    /// The tick the player stepped out of sight.
    lost: u64,
    /// The ticks, counted from `lost`, until the zombie first did not sense the player: the look that failed.
    first_unseen: Option<u64>,
    /// The ticks, counted from the look that failed, until the zombie sensed the player again.
    regained: Option<u64>,
    /// The most ticks it went without sensing them.
    unseen_most: u64,
    /// The bound, in ticks from the look that failed, on its arrival: 1.5 L / walk speed + 2 s.
    bound: f32,
    /// The tick the zombie first stood in the doorway.
    crossed: Option<u64>,
    /// The ticks, counted from the look that failed, until it first came within reach of the player.
    arrived: Option<u64>,
    /// Where it last saw the player, as the sim kept it, on the first tick it did not sense them.
    remembered: Option<[i32; 3]>,
}

/// Gives the set's zombie, which walks straight, the navigator's routes, the test set's sizes of navigation, and a
/// memory of `MEMORY_S`. Clears its spacing so that navigation is the only difference between the arms (a spaced
/// hunter steps into a door beside it, with or without a route), and clears its bash: the course asks where going
/// straight stalls, and a hit on the frame would renew the memory of one of the two zombies compared.
fn routed(options: &mut crate::ServerOptions) {
    let folder = mork_test_support::content::compiled(SET);
    let mut actors = SharedContent::load(&folder).expect("the set loads").actors().clone();
    let navigation = test_shared().actors().kinds[NAVIGATOR].navigation;
    let zombie = actors.kinds.get_mut(ZOMBIE).expect("the set has the zombie");
    zombie.navigation = navigation;
    zombie.spacing = None;
    zombie.bash = None;
    zombie.hunt.as_mut().expect("it hunts").give_up_s = MEMORY_S;
    options.hunt_table = actors.hunt_table();
    let sized = test_options(|_| {}).content;
    options.content.capacity.nav_fields = sized.capacity.nav_fields;
    options.content.capacity.nav_field_box = sized.capacity.nav_field_box;
    options.content.world.nav_work_per_tick = sized.world.nav_work_per_tick;
}

fn building_of(arena: &Arena) -> Building {
    let (options, seed) = (&arena.shared.options, arena.shared.options.content.world.terrain_seed);
    building_at(&options.worldgen, seed, INSIDE[0], INSIDE[1]).expect("the set's seed puts a building there")
}

/// Where a player stands at the voxel `at`.
fn standing(at: [i32; 3]) -> MorkPosition {
    MorkPosition::of_voxel_centre(at).moved([0.0, 1e-3 - VOXEL_METRES / 2.0, 0.0]).expect("in world")
}

/// The length in metres of the shortest walkable route from `from` to `to`, worked by hand: the box's centre goes
/// straight to the lane's mouth, a body's half width out from the wall's near face, along the lane, which is
/// `2 * LANE_HALF_WIDTH` wide and as long as the wall is thick plus the two half widths, to its other mouth, and
/// straight to `to`, less `reach`. `door` is the voxel centre of the door's east column, so the lane's middle is half
/// a voxel west of it and the wall's faces are half a voxel (its half thickness) either side of the door's centre;
/// the route crosses each mouth's plane where the straight line between the two does, or at the lane's edge.
fn route_m(from: &MorkPosition, to: &MorkPosition, door: &MorkPosition, reach: f32) -> f32 {
    let [to_x, _, to_z] = from.to(to);
    let [door_x, _, door_z] = from.to(door);
    let middle = door_x - VOXEL_METRES / 2.0;
    let mouth =
        |plane_z: f32| [(to_x * plane_z / to_z).clamp(middle - LANE_HALF_WIDTH, middle + LANE_HALF_WIDTH), plane_z];
    let clearance = VOXEL_METRES / 2.0 + BODY_HALF_WIDTH;
    let way = [[0.0, 0.0], mouth((door_z - clearance).max(0.0)), mouth(door_z + clearance), [to_x, to_z]];
    let metres: f32 = way.windows(2).map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1])).sum();
    (metres - reach).max(0.0)
}

fn in_doorway(building: &Building, at: &MorkPosition) -> bool {
    let mid_x = i32::midpoint(building.min_x, building.max_x);
    let [x, y, z] = at.voxel();
    z == building.min_z && (mid_x - 1..=mid_x).contains(&x) && (building.base + 1..=building.base + 4).contains(&y)
}

/// What a control is told, in place of what it senses: the tick the navigator lost the player on, and the senses the
/// navigator's hunt was given each tick of the course.
struct Replay<'a> {
    lost: u64,
    senses: &'a [Senses],
}

/// The course with the zombie of the set: the player in sight in the room until they get out of it as `loses` says,
/// for as long as the zombie remembers. A `replay` makes the zombie a control, which goes straight: it
/// navigates by no route, and what its senses gave, before it decides what to do, is replaced by what the navigator's
/// gave, tick by tick, so that its seen and unseen branches, its hearing and its giving up run on the navigator's
/// knowledge. The player stays in sight for as long as the navigator had them, and steps aside on the same tick.
#[allow(clippy::too_many_lines)] // one course, told from its start to its end
fn course(loses: Loses, replay: Option<&Replay>) -> Course {
    let mut arena = Arena::generated_with(SET, routed);
    let building = building_of(&arena);
    let mid_x = i32::midpoint(building.min_x, building.max_x);
    let floor = building.base + 1;
    let player = arena.join(0);
    arena.settle();
    if replay.is_some() {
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
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    let (reach, walk_speed) = {
        let habitus = arena.shared.options.habitus_table.of(kind).expect("habitus");
        (habitus.reach, habitus.walk_speed)
    };
    let hz = f32::from(u16::try_from(arena.shared.options.content.tick_hz).expect("a rate"));
    let remembered = arena.sim.mobs.get(mob).expect("mob").hunt.expect("it hunts").give_up_ticks;
    arena.sim.watch_senses(mob, replay.map(|told| told.senses.to_vec()));
    let mut targets = Vec::new();
    // After each tick, the target it holds.
    let mut keep = |arena: &Arena| targets.push(arena.sim.mobs.get(mob).expect("mob").target());

    // In the room straight in from the door, in the zombie's sight.
    let seen_at = [mid_x, floor, building.min_z + 3];
    let place = standing(seen_at);
    arena.sim.actors.get_mut(player).expect("player").state.position = place;

    let mut crossed = None;
    let mut adopted = None;
    // Until its first look at the player the zombie has no sight of them.
    arena.run_until_look(player, |arena| {
        arena.step_tick();
        keep(arena);
    });
    let started = arena.tick;
    loop {
        arena.step_tick();
        keep(&arena);
        let held = arena.sim.mobs.get(mob).expect("mob").target().expect("the zombie senses the player");
        // The senses are what the hunt was given, which for a control are the navigator's.
        let sighted = arena.sim.senses_given().last().is_some_and(|senses| senses.seen.is_some());
        assert!(held.handle == player && sighted, "in sight at tick {}: {held:?}", arena.tick - started);
        let here = arena.sim.actors.get(mob).expect("mob").state.position;
        if crossed.is_none() && in_doorway(&building, &here) {
            crossed = Some(arena.tick - started);
        }
        if adopted.is_none() && arena.stats().nav.routes_adopted > 0 {
            adopted = Some(arena.tick - started);
        }
        let waited = arena.tick - started;
        let enough = match loses {
            Loses::OnceRouted => adopted.is_some() || waited >= SIGHT_TICKS,
            Loses::AtFirstLook => true,
        };
        if replay.as_ref().map_or(enough, |told| waited >= told.lost) {
            break;
        }
    }
    let lost = arena.tick - started;

    // Out of sight, and where the zombie then has to go: to the player it finds again, or to where it saw them.
    let (hidden, goal) = match loses {
        Loses::OnceRouted => {
            let aside = standing([mid_x + ASIDE, floor, building.min_z + 3]);
            (aside, aside)
        }
        Loses::AtFirstLook => (standing([mid_x, floor - BELOW, building.min_z + 3]), place),
    };
    arena.sim.actors.get_mut(player).expect("player").state.position = hidden;
    // The zombie holds its sight until the look that fails, which is where losing it is counted from: `first_unseen`
    // in ticks from the move, and the arrival and the sight regained in ticks from that look.
    let mut waited = 0;
    loop {
        arena.step_tick();
        keep(&arena);
        waited += 1;
        let here = arena.sim.actors.get(mob).expect("mob").state.position;
        if crossed.is_none() && in_doorway(&building, &here) {
            crossed = Some(arena.tick - started);
        }
        if arena.sim.mobs.get(mob).expect("mob").target().is_none_or(|target| target.ticks_unseen > 0) {
            break;
        }
        assert!(waited < remembered, "its sight of the player is cut");
    }
    // The first tick the zombie does not sense the player, with the target still the player and the place where it saw
    // them.
    let held = arena.sim.mobs.get(mob).expect("mob").target().expect("it still has its target");
    assert_eq!((held.handle, held.ticks_unseen), (player, 1), "the first unseen tick: {held:?}");
    let (first_unseen, remembered_at_loss) = (Some(waited), Some(held.last_seen.voxel()));
    let routed_at_loss = arena.stats().nav.routes_adopted > 0;
    let here = arena.sim.actors.get(mob).expect("mob").state.position;
    let door = standing([mid_x, floor, building.min_z]);
    let bound = (1.5 * route_m(&here, &goal, &door, reach) / walk_speed + 2.0) * hz;
    let (mut arrived, mut regained, mut unseen_most) = (None, None, 1);
    for tick in 1..remembered - 1 {
        arena.step_tick();
        keep(&arena);
        let here = arena.sim.actors.get(mob).expect("mob").state.position;
        if crossed.is_none() && in_doorway(&building, &here) {
            crossed = Some(arena.tick - started);
        }
        let unseen = arena.sim.mobs.get(mob).expect("mob").target().map(|target| target.ticks_unseen);
        let fresh = arena.sim.senses_given().last().is_some_and(|senses| senses.seen.is_some_and(|sight| sight.fresh));
        if regained.is_none() && fresh {
            regained = Some(tick);
        }
        unseen_most = unseen_most.max(unseen.unwrap_or(0));
        let d = here.to(&goal);
        if arrived.is_none() && d[0].hypot(d[2]) <= reach {
            arrived = Some(tick);
        }
    }
    Course {
        senses: arena.sim.senses_given().to_vec(),
        targets,
        adopted,
        routed_at_loss,
        lost,
        first_unseen,
        regained,
        unseen_most,
        bound,
        crossed,
        arrived,
        remembered: remembered_at_loss,
    }
}

#[test]
fn a_zombie_stalled_on_the_doorway_frame_goes_through_it_to_a_player_it_lost_sight_of_beside_the_door() {
    let navigator = course(Loses::OnceRouted, None);
    let adopted = navigator.adopted.expect("a route is adopted while the player is in sight");
    let tick = |ticks: u64| f32::from(u16::try_from(ticks).expect("a few ticks"));
    assert!(navigator.unseen_most > 0, "the player was out of its sight: {navigator:?}");
    assert!(
        navigator.crossed.is_some_and(|crossed| crossed > adopted),
        "it crosses on its route, not before: {navigator:?}"
    );
    assert!(
        navigator.arrived.is_some_and(|ticks| tick(ticks) <= navigator.bound),
        "it comes within reach of the player within the bound of the look that failed: {navigator:?}"
    );
    assert!(navigator.regained.is_some(), "and it sees them again on arriving: {navigator:?}");

    // Straight at what it is told, which is what the navigator holds on every tick, it stalls on the frame for as
    // long as the navigator saw the player, and after. The navigator, whose sight the wall cuts at its next look, remembers the
    // place in the room.
    assert!(
        navigator.first_unseen.is_some_and(|tick| tick <= FIRST_UNSEEN_TICKS),
        "lost at its first look once the wall hides them: {navigator:?}"
    );
    assert_eq!(navigator.remembered, Some(LAST_SEEN), "where it last saw the player: {navigator:?}");
    let replay = Replay { lost: navigator.lost, senses: &navigator.senses };
    let steerer = course(Loses::OnceRouted, Some(&replay));
    assert_eq!(steerer.senses, navigator.senses, "the steerer's hunt is given the navigator's senses on every tick");
    assert_eq!(steerer.targets, navigator.targets, "and so holds the navigator's target on every tick");
    assert_eq!(steerer.remembered, navigator.remembered, "and remembers the same place: {steerer:?}");
    assert!(steerer.crossed.is_none() && steerer.arrived.is_none(), "going straight at it, it stalls: {steerer:?}");
    assert!(
        steerer.unseen_most > 0 && steerer.regained.is_some(),
        "told of the same sight lost and regained: {steerer:?}"
    );
}

#[test]
fn a_zombie_that_loses_its_player_before_it_has_a_route_reaches_the_place_it_remembers() {
    let navigator = course(Loses::AtFirstLook, None);
    assert!(!navigator.routed_at_loss, "it loses them before it ever had a route: {navigator:?}");
    assert_eq!(navigator.remembered, Some(LAST_SEEN), "where it last saw the player: {navigator:?}");
    assert!(navigator.regained.is_none(), "and it does not see them again: {navigator:?}");
    let tick = |ticks: u64| f32::from(u16::try_from(ticks).expect("a few ticks"));
    assert!(
        navigator.arrived.is_some_and(|ticks| tick(ticks) <= navigator.bound),
        "it comes within reach of that place within the bound of the look that failed: {navigator:?}"
    );

    let replay = Replay { lost: navigator.lost, senses: &navigator.senses };
    let steerer = course(Loses::AtFirstLook, Some(&replay));
    assert_eq!(steerer.senses, navigator.senses, "the steerer's hunt is given the navigator's senses on every tick");
    assert_eq!(steerer.targets, navigator.targets, "and so holds the navigator's target on every tick");
    assert!(steerer.crossed.is_none() && steerer.arrived.is_none(), "going straight there, it stalls: {steerer:?}");
}
