//! Replanning (slice/flow, step 4a-i): an edit that closes the route a pursuer is on, mid-pursuit, is replanned,
//! at the content's own budget. The course is isolated, which is what its tick bound holds for: one body class,
//! residency stable, one followed slot, no build running and no goal wanted at the edit's tick, every graph a
//! rebuild can ask for built but the edited places', and no further edit until the rebuilt field is adopted.
//! Elsewhere no bound is promised (PLAN.md, 4a).
//!
//! The course, in voxel offsets from the arena's centre (x east, z south, the floor at y = 0), `at` being the
//! chunk face nearest the centre: a pen round the player, walls two thick and four high. Its west wall stands on
//! the face, x = at - 1 and at, and has two gaps two voxels wide, A at z = `A_Z` and `A_Z` + 1 on the pursuer's
//! line to the player, and B seven voxels along. Its other walls have no opening. The player stands inside, in
//! view through A, and does not move. The pursuer starts far enough west that its first route is adopted before it
//! is at A, walks towards A on it, and, when it is within `NEAR_M` of A's mouth, a block at body height is put in
//! A's west column, leaving its upper voxels open, so that the one way in is B. The pursuer may lose sight of the
//! player before it has the route round: until then it is asked only to hunt them still, where they are, seen or
//! remembered.
//!
//! The edit's region is laid whole, so that the work the rebuild may cost is counted before the course runs from
//! constants and the laying (the formula is in PLAN.md, 4a): the two chunks either side of the face, in the layer
//! of the floor and the one below, are stone to the floor, then air, but for the pen. Every held place of the
//! field's box is built beforehand (`Routes::warm_box`), the superset of what the rebuild can ask for.
use mork_core::world::block::AIR;
use mork_core::world::coords::VOXEL_METRES;

use super::hearing::{drive, placing_against};
use super::pursuit::{STEERER, boundary_offset, face, standing_voxel};
use super::staircase::{CLEARANCE, fill, metres};
use super::tests::*;
use super::*;
use crate::block::test_block as block;
use crate::nav::{GRAPH_UNIT, edit_region, reach_of};

/// The navigator that does not hear, so that the player's build noise cannot move its goal.
const DEAF: &str = "mork.test:deaf_navigator";

/// A's north column, in z. The edit's region spans a chunk in z only if the course keeps within one chunk from two
/// voxels north of A to two south (asserted), and the pen's walls span `A_Z - 5` to `A_Z + 13`, within the floor.
const A_Z: i32 = -6;
/// B's north column.
const B_Z: i32 = A_Z + 7;
/// Where the player stands, east of the face, and where the pursuer starts, west of it.
const PLAYER_X: i32 = 2;
const START_X: i32 = -13;
/// The wall's two columns are `at - 1` and `at`; the east wall's are these from `at`.
const EAST_WALL: [i32; 2] = [5, 6];
/// How near, in metres, to A's mouth the pursuer is when the edit is made.
const NEAR_M: f32 = 2.0;
/// The most ticks the pursuer takes to come near A.
const STAGING_LIMIT: u64 = 200;
/// The most cells a column of a place laid as the course lays it holds, and the work units a settled cell costs a
/// field build, one for each direction examined.
const CELLS_A_COLUMN: u64 = 2;
const FIELD_UNITS_A_CELL: u64 = 8;

/// Who makes the edit.
#[derive(Clone, Copy, Debug)]
enum By {
    /// The player places a block by its build input.
    Player,
    /// The desk's queue.
    Desk,
}

#[derive(Clone, Copy)]
struct Course {
    kind: &'static str,
    by: By,
    /// B closed before the course starts: the pen has no way in left once A is.
    sealed: bool,
}

/// What came of a course. Ticks are counted from the edit's tick.
#[derive(Debug)]
struct Outcome {
    /// The ticks of staging, before the edit.
    staged: u64,
    /// The work and tick ceilings of the adoption, from constants and the laying.
    ceiling_units: u64,
    ceiling_ticks: u64,
    /// The chunks of the box held and not built at the edit's tick, and the edited places.
    unbuilt: Vec<ChunkPos>,
    edited: Vec<ChunkPos>,
    /// The tick the rebuilt field was adopted, and what the replan took by then.
    adopted: Option<u64>,
    graph_units: u64,
    field_units: u64,
    columns_built: u64,
    /// The most columns the edit can make stale.
    marked_columns: u64,
    builds_completed: u64,
    routes_adopted: u64,
    routeless: u64,
    /// The route's cost at the cell beside A on the pursuer's side, before the edit and at adoption.
    cost_before: Option<u32>,
    cost_after: Option<u32>,
    /// The first tick the pursuer came within reach of the player, and the bound on it, in ticks.
    arrived: Option<u64>,
    bound: f32,
    /// Whether the pursuer stood in A's lane, and in B's.
    through_a: bool,
    through_b: bool,
    /// The ticks run after adoption, and the pursuits without a route in them; the cost at the pursuer's own
    /// cell at the end.
    after_adoption: u64,
    routeless_after: u64,
    cost_at_pursuer: Option<u32>,
}

fn voxels_f(voxels: i32) -> f32 {
    f32::from(i16::try_from(voxels).expect("a few voxels"))
}

fn ticks_f(ticks: u64) -> f32 {
    f32::from(u16::try_from(ticks).expect("a few ticks"))
}

/// Lays the pen, and the places the edit's region marks whole: stone up to the floor, then air, but for the walls.
fn lay(arena: &mut Arena, at: i32, sealed: bool) {
    let (cx, cz) = arena.centre;
    let (face_x, z_chunk) = ((cx + at) >> 4, (cz + A_Z) >> 4);
    for x in (face_x - 1) * 16..(face_x + 1) * 16 {
        for z in z_chunk * 16..z_chunk * 16 + 16 {
            for y in 48..=79 {
                let id = if y <= arena.floor_y { block("stone") } else { AIR };
                let _ = arena.sim.edit(VoxelPos::new(x, y, z), id, &arena.shared);
            }
        }
    }
    let opening = |z: i32| [A_Z, A_Z + 1].contains(&z) || (!sealed && [B_Z, B_Z + 1].contains(&z));
    for z in A_Z - 5..=A_Z + 13 {
        let along_wall = (A_Z - 5..=A_Z - 4).contains(&z) || (A_Z + 12..=A_Z + 13).contains(&z);
        for x in at - 1..=at + EAST_WALL[1] {
            let in_west = x <= at;
            let in_east = x >= at + EAST_WALL[0];
            if (in_west && !opening(z)) || in_east || along_wall {
                fill(arena, [x, z], 1..=4, "stone");
            }
        }
    }
}

/// The length in metres of the shortest walkable route of the pursuer at `from`, in voxels, through B to within
/// `reach` of the player's
/// place, worked by hand: its centre passes each corner a body's half width (`CLEARANCE`) clear of it. B's north
/// jamb ends at the corners (at - 1.5, `B_Z` - 0.5) on the west and (at + 0.5, `B_Z` - 0.5) on the east; a body that
/// centres on B's lane keeps within its two voxels' width, and the player's place is (at + `PLAYER_X`, `A_Z` + 0.5).
fn route(at: i32, from: [f32; 2], reach: f32) -> f32 {
    let at = voxels_f(at);
    let jamb = voxels_f(B_Z) - 0.5;
    let player = [at + voxels_f(PLAYER_X), voxels_f(A_Z) + 0.5];
    let way = [from, [at - 1.5 - CLEARANCE, jamb + CLEARANCE], [at + 0.5 + CLEARANCE, jamb + CLEARANCE], player];
    let last = way[2];
    let short_of_reach = (player[0] - last[0]).hypot(player[1] - last[1]) - reach / VOXEL_METRES;
    metres(&way[..3]) + short_of_reach * VOXEL_METRES
}

/// What adopting the rebuilt field is allowed to cost, from constants and the laying alone, and the places the
/// edit marks.
struct Ceilings {
    units: u64,
    marked: u64,
    ticks: u64,
    edited: Vec<ChunkPos>,
}

/// The ceilings of an edit of `edit_at`: each column the edit marks costs its rebuild, at most
/// `(1 + cells * 8) * GRAPH_UNIT` units (a column laid solid has no cell, one of the floor's layer at most
/// `CELLS_A_COLUMN`), and the field's rebuild at most `FIELD_UNITS_A_CELL` for each cell of the box.
fn ceilings(arena: &Arena, edit_at: VoxelPos) -> Ceilings {
    let routes = arena.sim.navigation.as_ref().expect("navigation");
    let (low, high) = edit_region(routes.body(0), [edit_at.x, edit_at.y, edit_at.z]);
    // The edit is in the west column of the chunk face.
    let (face_x, floor_layer, z_chunk) = ((edit_at.x + 1) >> 4, arena.floor_y >> 4, edit_at.z >> 4);
    let edited: Vec<ChunkPos> = [face_x - 1, face_x]
        .into_iter()
        .flat_map(|x| [floor_layer - 1, floor_layer].map(|y| ChunkPos::new(x, y, z_chunk)))
        .collect();
    assert_eq!(
        (low, high),
        (ChunkPos::new(face_x - 1, floor_layer - 1, z_chunk), ChunkPos::new(face_x, floor_layer, z_chunk)),
        "the edit's region is two chunks across the face, two layers, one in z"
    );
    // The marked columns are a square round the edit, in each of the two layers of chunks: one in the floor's layer
    // costs its scan and its cells' edges, the solid one under it its scan alone.
    let (from, to) = reach_of(routes.body(0), [edit_at.x, edit_at.y, edit_at.z], [edit_at.x, edit_at.y, edit_at.z]);
    let square = u64::try_from((to[0] - from[0] + 1) * (to[2] - from[2] + 1)).expect("a count");
    let graphs = square * ((1 + CELLS_A_COLUMN * 8) + 1) * u64::from(GRAPH_UNIT);
    let content = &arena.shared.options.content;
    let box_places: u64 = content.capacity.nav_field_box.expect("a box").iter().map(|&side| u64::from(side)).product();
    let cells_per_place = u64::try_from(routes.body(0).cells_per_place()).expect("a count");
    let units = graphs + FIELD_UNITS_A_CELL * box_places * cells_per_place;
    let budget = u64::from(content.world.nav_work_per_tick.expect("a budget"));
    Ceilings { units, marked: 2 * square, ticks: units.div_ceil(budget), edited }
}

/// Makes the edit, who makes it, in one tick, and checks that it landed in that tick.
fn edit(arena: &mut Arena, by: By, player: ActorHandle, at: VoxelPos) {
    match by {
        By::Player => {
            let against = VoxelPos::new(at.x, at.y, at.z - 1);
            drive(arena, 0, 0, 0, Some(placing_against(arena, player, against, at, "stone")));
            arena.step_tick();
        }
        By::Desk => {
            let request = Request::Edit { at, block: block("stone"), mode: PLAYER_WORK };
            let ids = arena.shared.desk.enqueue_batch_for_test(&[request]);
            arena.step_tick();
            let replies = arena.shared.desk.take_replies_for_test(&ids);
            assert!(matches!(replies[..], [Reply::Edit(Ok(Some(_)))]), "the desk changed the voxel: {replies:?}");
        }
    }
    let landed = arena.sim.residency.voxel(at).map(mork_core::world::voxel::Voxel::block);
    assert_eq!(landed, Some(block("stone")), "the edit landed on this tick");
}

/// Where `mob` stands, in voxels across the floor from the arena's centre.
fn floor_voxels(arena: &Arena, mob: ActorHandle) -> [f32; 2] {
    let [x, _, z] = standing_voxel(arena, [0, 1, 0]).to(&arena.sim.actors.get(mob).expect("mob").state.position);
    [x / VOXEL_METRES, z / VOXEL_METRES]
}

/// Whether `player` is the target `mob` holds, seen at their last look.
fn in_sight(arena: &Arena, mob: ActorHandle, player: ActorHandle) -> bool {
    arena.sim.mobs.get(mob).expect("mob").target().is_some_and(|held| held.handle == player)
        && arena.holds_sight(mob, player)
}

/// Staging by real sight: steps until `mob`, which sees `player` through A, is within `NEAR_M` of A's mouth. How
/// many ticks that took.
fn approach(arena: &mut Arena, at: i32, mob: ActorHandle, player: ActorHandle) -> u64 {
    let mouth = [voxels_f(at) - 1.5, voxels_f(A_Z) + 0.5];
    // Until its first look at the player the mob has no sight of them.
    arena.run_until_look(player, Arena::step_tick);
    let mut staged = 0;
    loop {
        arena.step_tick();
        staged += 1;
        assert!(staged < STAGING_LIMIT && in_sight(arena, mob, player), "the pursuer sees the player, tick {staged}");
        let [x, z] = floor_voxels(arena, mob);
        if (x - mouth[0]).hypot(z - mouth[1]) * VOXEL_METRES <= NEAR_M {
            return staged;
        }
    }
}

/// The conditions the tick bound holds under, at the edit's tick: `mob` follows a route to the player's cell, no
/// build runs, no goal waits, one slot is followed and every held place of the box has its graph.
fn assert_isolated(arena: &Arena, mob: ActorHandle, place: &MorkPosition, before: &crate::stats::NavStats) {
    let routes = arena.sim.navigation.as_ref().expect("navigation");
    let goal = routes.route_goal_of(usize::from(mob.id)).expect("the pursuer has adopted its route");
    let [vx, vy, vz] = place.voxel();
    assert_eq!(
        (goal.chunk, usize::from(goal.column), i32::from(goal.rest)),
        (
            ChunkPos::new(vx >> 4, vy >> 4, vz >> 4),
            usize::try_from((vz & 15) * 16 + (vx & 15)).expect("column"),
            vy & 15
        ),
        "its route's goal is the player's cell"
    );
    assert_eq!((before.builds_started, before.wanted_goals, before.slots_in_use), (before.builds_completed, 0, 1));
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    assert!(routes.unbuilt_in_box(&arena.sim.residency, kind, place).is_empty(), "the box is built");
}

/// Whether a body at (`x`, `z`) voxels stands in A's lane through the wall, and in B's.
fn in_lanes(at: i32, [x, z]: [f32; 2]) -> (bool, bool) {
    let along_wall = (voxels_f(at) - 1.5..=voxels_f(at) + 0.5).contains(&x);
    let within = |lane: i32| along_wall && (z - (voxels_f(lane) + 0.5)).abs() <= 1.0;
    (within(A_Z), within(B_Z))
}

/// The bound on arrival, in ticks from the edit's tick: 1.5 L / `walk_speed` + 2 s, L the hand-measured length of
/// `route` from where `mob` stands, in metres. As a unit check on L, the way through B is at least twice the way
/// through A.
fn bound_ticks(arena: &Arena, mob: ActorHandle, at: i32, place: &MorkPosition) -> f32 {
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    let habitus = arena.shared.options.habitus_table.of(kind).expect("habitus");
    let length = route(at, floor_voxels(arena, mob), habitus.reach);
    let direct = arena.sim.actors.get(mob).expect("mob").state.position.to(place);
    assert!(
        length > 2.0 * (direct[0].hypot(direct[2]) - habitus.reach),
        "the route is {length} m against {direct:?} direct"
    );
    let hz = f32::from(u16::try_from(arena.shared.options.content.tick_hz).expect("a rate"));
    (1.5 * length / habitus.walk_speed + 2.0) * hz
}

#[allow(clippy::too_many_lines, reason = "one course, told from its start to its end")]
fn run(course: Course) -> Outcome {
    let mut arena = Arena::open();
    let at = boundary_offset(&arena);
    let (cx, cz) = arena.centre;
    assert!(at + START_X >= -15 && at + EAST_WALL[1] <= 14, "the course is on the laid floor: face at {at}");
    assert!(
        (A_Z - 5 >= -14) && (A_Z + 13 <= 14) && (cz + A_Z - 2) >> 4 == (cz + A_Z + 3) >> 4,
        "the pen is on the floor, and the edit's region is a chunk across in z"
    );
    let lane = (voxels_f(A_Z) + 0.5) * VOXEL_METRES;
    let player = arena.add_player(0, voxels_f(at + PLAYER_X) * VOXEL_METRES, lane);
    arena.settle();
    lay(&mut arena, at, course.sealed);
    let mob = arena.add_mob(course.kind, voxels_f(at + START_X) * VOXEL_METRES, lane);
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    let place = arena.sim.actors.get(player).expect("player").state.position;
    face(&mut arena, mob, &place);
    let id = usize::from(mob.id);
    let navigates = arena.sim.navigation.as_ref().is_some_and(|routes| routes.navigates(kind));
    if navigates {
        let built = arena.sim.navigation.as_mut().expect("navigation").warm_box(&arena.sim.residency, kind, &place);
        assert!(built > 0, "a box of places was warmed");
    }

    let edit_at = VoxelPos::new(cx + at - 1, arena.floor_y + 2, cz + A_Z);
    let ceilings = ceilings(&arena, edit_at);
    let give_up = arena.sim.mobs.get(mob).expect("mob").hunt.expect("it hunts").give_up_ticks;
    let reach = arena.shared.options.habitus_table.of(kind).expect("habitus").reach;

    let position = |arena: &Arena| arena.sim.actors.get(mob).expect("mob").state.position;
    let beside_a = standing_voxel(&arena, [at - 2, 1, A_Z]);
    let cost_at = |arena: &Arena, position: &MorkPosition| {
        arena.sim.navigation.as_ref().and_then(|routes| routes.cost_at(id, position, &arena.sim.residency))
    };

    let staged = approach(&mut arena, at, mob, player);
    let before = arena.stats().nav;
    let cost_before = cost_at(&arena, &beside_a);
    if navigates {
        assert_isolated(&arena, mob, &place, &before);
    }

    edit(&mut arena, course.by, player, edit_at);
    let unbuilt = if navigates {
        let mut unbuilt =
            arena.sim.navigation.as_ref().expect("navigation").unbuilt_in_box(&arena.sim.residency, kind, &place);
        unbuilt.sort_by_key(|chunk| (chunk.x, chunk.y, chunk.z));
        unbuilt
    } else {
        Vec::new()
    };
    let bound = bound_ticks(&arena, mob, at, &place);

    let (mut adopted, mut arrived, mut through_a, mut through_b) = (None, None, false, false);
    let mut at_adoption = before;
    let mut cost_after = None;
    let mut end = before;
    let mut tick = 0;
    while ticks_f(tick) < bound + ticks_f(give_up) {
        tick += 1;
        arena.step_tick();
        end = arena.stats().nav;
        // Until the route takes it round, which may be past the look that finds the wall between them, what the
        // rebuild is for stays the player's place: where the player is, seen or remembered. A sealed pen's wall
        // never takes them out of its sight.
        let held = arena.sim.mobs.get(mob).expect("mob").target();
        assert!(
            adopted.is_some() || held.is_some_and(|held| held.handle == player && held.last_seen == place),
            "it still hunts the player where they are, tick {tick}: {held:?}"
        );
        assert!(!course.sealed || in_sight(&arena, mob, player), "the player stays in sight, tick {tick}");
        if adopted.is_none() && end.routes_adopted > before.routes_adopted {
            (adopted, at_adoption, cost_after) = (Some(tick), end, cost_at(&arena, &beside_a));
        }
        if course.sealed && adopted.is_some() {
            let here = cost_at(&arena, &position(&arena));
            // None where the column it stands in is stale yet, which it asks for.
            assert!(
                here.is_none_or(|cost| cost == crate::nav::UNREACHED),
                "no way in from where it stands, tick {tick}"
            );
        }
        let (in_a, in_b) = in_lanes(at, floor_voxels(&arena, mob));
        (through_a, through_b) = (through_a || in_a, through_b || in_b);
        let to_player = position(&arena).to(&place);
        if arrived.is_none() && to_player[0].hypot(to_player[1]).hypot(to_player[2]) <= reach {
            arrived = Some(tick);
        }
        if arrived.is_some() && (adopted.is_some() || !navigates) {
            break;
        }
    }
    Outcome {
        staged,
        ceiling_units: ceilings.units,
        ceiling_ticks: ceilings.ticks,
        unbuilt,
        edited: ceilings.edited,
        adopted,
        graph_units: at_adoption.graph_units - before.graph_units,
        field_units: (at_adoption.work_units - before.work_units) - (at_adoption.graph_units - before.graph_units),
        columns_built: at_adoption.columns_built - before.columns_built,
        marked_columns: ceilings.marked,
        builds_completed: at_adoption.builds_completed - before.builds_completed,
        routes_adopted: at_adoption.routes_adopted - before.routes_adopted,
        routeless: at_adoption.pursuits_without_route - before.pursuits_without_route,
        cost_before,
        cost_after,
        arrived,
        bound,
        through_a,
        through_b,
        after_adoption: adopted.map_or(0, |at| tick - at),
        routeless_after: end.pursuits_without_route - at_adoption.pursuits_without_route,
        cost_at_pursuer: cost_at(&arena, &position(&arena)),
    }
}

/// A replan that landed: the ceilings held, the stale field is gone, and the pursuer came round by B.
fn assert_replanned(outcome: &Outcome, how: &str) {
    println!("{how}: {outcome:#?}");
    let adopted = outcome.adopted.unwrap_or_else(|| panic!("{how}: the rebuilt field was adopted: {outcome:?}"));
    assert!(adopted <= outcome.ceiling_ticks, "{how}: adopted within the ceiling: {outcome:?}");
    assert!(outcome.routeless <= adopted, "{how}: at most a route-less tick of each tick: {outcome:?}");
    assert!(
        outcome.graph_units + outcome.field_units <= outcome.ceiling_units,
        "{how}: within the work ceiling: {outcome:?}"
    );
    let outside = outcome.unbuilt.iter().find(|chunk| !outcome.edited.contains(chunk));
    assert_eq!(outside, None, "{how}: only places the edit marks lacked a column at the edit: {outcome:?}");
    assert_eq!((outcome.builds_completed, outcome.routes_adopted), (1, 1), "{how}: one rebuild: {outcome:?}");
    assert!(
        (1..=outcome.marked_columns).contains(&outcome.columns_built),
        "{how}: only columns the edit marks are built: {outcome:?}"
    );
    let (before, after) = (outcome.cost_before.expect("a cost"), outcome.cost_after.expect("a cost"));
    assert!(after > before, "{how}: the stale field is gone: {before} then {after}");
    let arrived = outcome.arrived.unwrap_or_else(|| panic!("{how}: the pursuer arrived: {outcome:?}"));
    assert!(ticks_f(arrived) <= outcome.bound, "{how}: arrived within the bound: {outcome:?}");
    assert!(outcome.through_b && !outcome.through_a, "{how}: it came by B, never A: {outcome:?}");
}

#[test]
fn a_pursuer_is_replanned_round_a_gap_an_edit_closes_and_arrives_within_the_bound() {
    let player = run(Course { kind: DEAF, by: By::Player, sealed: false });
    assert_replanned(&player, "a player's build");
    let desk = run(Course { kind: DEAF, by: By::Desk, sealed: false });
    assert_replanned(&desk, "the desk's edit");
    for (by, first) in [(By::Player, &player), (By::Desk, &desk)] {
        let again = run(Course { kind: DEAF, by, sealed: false });
        assert_eq!(
            (again.staged, again.adopted, again.arrived, again.graph_units, again.field_units),
            (first.staged, first.adopted, first.arrived, first.graph_units, first.field_units),
            "{by:?}: the same ticks twice"
        );
    }
}

#[test]
fn a_steerer_is_not_replanned_and_stalls_at_the_edit() {
    let steerer = run(Course { kind: STEERER, by: By::Player, sealed: false });
    assert_eq!(steerer.arrived, None, "a steerer does not reach the player: {steerer:?}");
    assert!(!steerer.through_a && !steerer.through_b, "and does not pass the wall: {steerer:?}");
}

#[test]
fn a_pursuer_whose_player_the_edit_seals_in_is_replanned_to_no_route_and_never_arrives() {
    let sealed = run(Course { kind: DEAF, by: By::Player, sealed: true });
    println!("sealed: {sealed:#?}");
    let adopted = sealed.adopted.expect("the rebuild is adopted");
    assert!(adopted <= sealed.ceiling_ticks, "adopted within the ceiling: {sealed:?}");
    assert_eq!(sealed.cost_at_pursuer, Some(crate::nav::UNREACHED), "no way from where it stands: {sealed:?}");
    assert_eq!(sealed.routeless_after, sealed.after_adoption, "every tick it hunts is a pursuit without a route");
    assert_eq!(sealed.arrived, None, "it never arrives, nor within give_up_s after the bound: {sealed:?}");
    assert!(!sealed.through_a && !sealed.through_b, "and passes no gap: {sealed:?}");
}
