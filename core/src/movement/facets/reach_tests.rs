//! That a step reads nothing past its kind's declared reach, and what a kind has to be to walk on facets.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "made-up starts and speeds"
)]

use std::cell::RefCell;

use super::patches::{CALM, ROUGH, Store, chunk_of};
use super::plants_tests::{KIND_TRUNK, make_plant, test_plant_rules};
use super::step::PARTS;
use super::tests::{Rng, ground_of, scale, seed};
use super::walk_tests::{LIMIT, World, kind, metres, player, position, tan};
use super::*;
use crate::actors::position::MorkPosition;
use crate::content::{MAX_BODY_METRES, MAX_SPEED_METRES, MorkClimbing, MorkFlight, MorkHabitus};
use crate::movement::{Action, ActorState, Ladders, MAX_PITCH, MorkMovementMode, MoveInput};
use crate::world::block::{Facing, MORK_SHAPE_LADDER_FIRST};
use crate::world::coords::VOXEL_METRES;
use crate::world::plants::{ColumnPlants, Plant, PlantRules};
use crate::world::{ChunkPos, ColumnPos, VoxelPos};

const KINDS: [&str; 4] = ["player", "gorehorn", "zombie_1", "bogling"];

/// Starts in the air or said to be on the ground, with a speed that a change of mode or a slide may bring along.
#[test]
fn the_step_reads_nothing_past_the_reach_of_a_speed_brought_along() {
    let mut r = Rng(seed(31));
    for patch in [&ROUGH, &CALM] {
        let ground = patch.store(true);
        let [x, y, z] = patch.origin.map(|c| c as f32 * VOXEL_METRES);
        for name in KINDS {
            let habitus = kind(name);
            walks_on_facets(name, &habitus, 30, LIMIT).expect("a kind of the base set walks on facets");
            let mut world = World::new(&ground, habitus, 30);
            let mut tried = 0;
            while tried < 60 * scale() {
                // Low over the ground, so that what is thrown meets it.
                let from = [
                    x + 8.0 + r.to(160) as f32 / 10.0,
                    y + r.to(patch.height * 10) as f32 / 10.0 * VOXEL_METRES,
                    z + 8.0 + r.to(160) as f32 / 10.0,
                ];
                let mut state = ActorState { position: position(from), ..ActorState::default() };
                if overlaps(&mut world.cells, &habitus, &state.position, &ground) {
                    continue;
                }
                tried += 1;
                // Past every mode's speed: up to 30 m/s along each level axis, and from a full fall to a climb.
                let across = |r: &mut Rng| (r.to(601) - 300) as f32 / 10.0;
                state.velocity = [across(&mut r), (r.to(601) - 500) as f32 / 10.0, across(&mut r)];
                state.grounded = r.to(2) == 0;
                for _ in 0..4 {
                    let input = MoveInput {
                        forward: 127,
                        yaw: r.to(65_536) as u16,
                        jump: r.to(4) == 0,
                        ..MoveInput::neutral()
                    };
                    state = world.step(&state, input);
                }
            }
        }
    }
}

/// Down a slope of 51 degrees, which bears nobody, across chunk edges, for as long as the ground lasts.
#[test]
fn a_fall_at_full_speed_for_many_ticks_reads_nothing_past_the_reach() {
    // The fastest fall the base player may be given at the base game's rate.
    let (mut lets, mut refuses) = (player().terminal_speed, 64.0);
    for _ in 0..20 {
        let middle = f32::midpoint(lets, refuses);
        let habitus = MorkHabitus { terminal_speed: middle, ..player() };
        match walks_on_facets("player", &habitus, 30, LIMIT) {
            Ok(_) => lets = middle,
            Err(_) => refuses = middle,
        }
    }
    let ground: Store = ground_of([-2, -2, -2], [4, 16, 4], |[x, y, _]| 200.0 - x * tan(51.0) - y);
    // And 64 m/s, the most content allows, at a rate that lets it through.
    for (terminal, hz) in [(lets, 30), (64.0, 60)] {
        let habitus = MorkHabitus { terminal_speed: terminal, ..player() };
        walks_on_facets("player", &habitus, hz, LIMIT).expect("let through");
        let mut world = World::new(&ground, habitus, hz);
        let start = ActorState {
            position: position([-12.0, 118.0, 0.0]),
            velocity: [terminal / 2.0, -terminal, 0.0],
            ..ActorState::default()
        };
        let mut state = start;
        // A second, which ends while the ground is still held.
        for tick in 0..hz {
            let next = world.step(&state, MoveInput::neutral());
            let fell = metres(&state)[1] - metres(&next)[1];
            assert!(
                !next.grounded && fell > 0.6 * terminal / hz as f32,
                "{terminal} m/s at {hz} Hz: tick {tick} fell {fell} m, to {:?}",
                metres(&next)
            );
            state = next;
        }
    }
}

#[test]
fn the_ground_counts_what_is_asked_past_what_may_be_read() {
    let ground: Store = ground_of([-1; 3], [1; 3], |_| -1.0);
    let mut cells = Cells::new(LIMIT);
    let body = Aabb { low: [METRE; 3], high: [METRE + VOXEL; 3] };
    let gathered = Aabb { low: [0; 3], high: [2 * CELL; 3] };
    cells.gather(&ground, crate::world::ChunkPos::new(0, 0, 0), &gathered).expect("eight cells");
    cells.confine(Aabb { low: body.low, high: body.high.map(|c| c + VOXEL) });
    assert_eq!(cells.sweep(&body, Axis::X, VOXEL).met, None);
    assert_eq!((cells.overlaps(&body), cells.outside()), (false, 0), "within");
    let past = cells.sweep(&body, Axis::X, VOXEL + 1);
    assert_eq!(past, Sweep { moved: VOXEL, met: Some(Face::Unread) }, "a sweep past it");
    assert_eq!(cells.outside(), 1);
    assert!(cells.overlaps(&body.moved(Axis::Y, -1)), "a box past it");
    assert_eq!(cells.outside(), 2);
    assert_eq!(cells.natural([4, 2, 2]), None, "a voxel past it");
    assert_eq!(cells.outside(), 3);
    assert!(cells.marked(&body.moved(Axis::X, VOXEL + 1)), "a mark check past it");
    assert_eq!(cells.outside(), 4);
}

#[test]
fn every_kind_of_the_base_set_may_walk_on_facets() {
    for name in KINDS {
        let reach = walks_on_facets(name, &kind(name), 30, LIMIT).unwrap_or_else(|why| panic!("{why}"));
        println!("{name}: cells {:?}, {:?}, ray {:?}", reach.cells, reach.most, reach.ray);
        assert!(reach.most_cells() <= MOST_CELLS);
        assert_eq!(reach.ray.is_some(), name == "player", "only the player climbs ladders");
        assert_eq!(reach.rungs.is_some(), name == "player", "only the player has ladder rung reach");
    }
}

#[test]
fn rungs_reach_is_populated_for_climbers_and_none_for_non_climbers() {
    let body = BodyBox::new(player().radius, player().height).at([METRE, METRE, METRE]);
    let climber = Reach::of(&player(), 30, LIMIT);
    let rungs = climber.rungs.expect("player climbs ladders");
    assert!(rungs.side[0] > 0 && rungs.side[1] > 0 && rungs.below > 0 && rungs.above > 0);
    let bounds = climber.rung_bounds(&body).expect("climber has rung_bounds");
    assert_eq!(bounds.low, [body.low[0] - rungs.side[0], body.low[1] - rungs.below, body.low[2] - rungs.side[1]]);
    assert_eq!(bounds.high, [body.high[0] + rungs.side[0], body.high[1] + rungs.above, body.high[2] + rungs.side[1]]);
    assert!(climber.ray_bounds(&body).is_some());

    let zombie = Reach::of(&kind("zombie_1"), 30, LIMIT);
    assert!(zombie.rungs.is_none());
    assert!(zombie.rung_bounds(&body).is_none());
    assert!(zombie.ray_bounds(&body).is_none());
}

#[test]
fn a_kind_that_cannot_walk_on_facets_is_refused_by_name() {
    let base = player();
    // Over one grid unit a tick, under the root of two that a diagonal asks for.
    let slow = 1.2 * 30.0 / METRE as f32;
    let flight = |speed, climb_speed| MorkFlight { speed, climb_speed, ..base.flight };
    let climbing = |speed, climb_speed| MorkClimbing { speed, climb_speed, ..base.climbing };
    let cases: [(MorkHabitus, u32, &str); 10] = [
        (MorkHabitus { walk_speed: slow, ..base }, 30, "walk_speed"),
        (MorkHabitus { flight: flight(slow, 6.0), ..base }, 30, "flight.speed"),
        (MorkHabitus { flight: flight(10.0, slow), ..base }, 30, "flight.climb_speed"),
        (MorkHabitus { fly_through: flight(slow, 12.0), ..base }, 30, "fly_through.speed"),
        (MorkHabitus { fly_through: flight(20.0, slow), ..base }, 30, "fly_through.climb_speed"),
        (MorkHabitus { climbing: climbing(slow, 2.0), ..base }, 30, "climbing.speed"),
        (MorkHabitus { climbing: climbing(1.5, slow), ..base }, 30, "climbing.climb_speed"),
        (MorkHabitus { gravity: 1e-4, ..base }, 30, "first fall"),
        (MorkHabitus { terminal_speed: 64.0, ..base }, 30, "cells it may gather"),
        (MorkHabitus { jump_speed: 20.5, ..base }, 1000, "chunk held around it"),
    ];
    for (habitus, hz, says) in cases {
        let why = walks_on_facets("mork.test:odd", &habitus, hz, LIMIT).expect_err(says);
        assert!(why.contains("mork.test:odd: ") && why.contains(says), "{says}: {why}");
    }
}

/// Whole cubes from `low` to under `high`, in voxels, set into `ground`.
fn cubes(ground: &mut Store, low: [i32; 3], high: [i32; 3]) {
    for x in low[0]..high[0] {
        for y in low[1]..high[1] {
            for z in low[2]..high[2] {
                ground.set_mark([x, y, z], Some(Mark::Whole));
            }
        }
    }
}

/// A saved mob can be on the ground with a speed upward.
#[test]
fn a_state_on_the_ground_brings_no_rise_to_read_past_its_room_with() {
    // A floor at 0.375 m on x <= 2 m, dropping under a two-block wall (level 2, top 1.0 m) at x >= 2 m so a walk
    // stops and must jump, and a roof at 3 m.
    let mut ground = ground_of([-1; 3], [1; 3], |[x, y, _]| if x <= 4.0 { 0.75 - y } else { -4.0 - y });
    cubes(&mut ground, [4, 0, -8], [8, 2, 8]);
    cubes(&mut ground, [-8, 6, -8], [8, 7, 8]);
    let habitus = kind("zombie_1");
    let reach = Reach::of(&habitus, 30, LIMIT);
    let mut cells = Box::new(Cells::new(LIMIT));
    let still = ActorState {
        position: position([2.0 - habitus.radius - 0.01, 0.375, 1.0]),
        grounded: true,
        ..ActorState::default()
    };
    let saved = ActorState { velocity: [0.0, 1.1, 0.0], ..still };
    let input = MoveInput { forward: 127, yaw: 16_384, ..MoveInput::neutral() };
    let asked = jump_clears(&mut cells, &reach, &saved, input, &ground, &mut ());
    assert!(asked, "the wall is jumped");
    let jumps = MoveInput { jump: true, ..input };
    let apart = step(&mut cells, &reach, &saved, jumps, &ground, &mut ());
    let shared = step_jumping(&mut cells, &reach, &saved, input, &ground, &mut ());
    assert_eq!(shared, apart);
    assert_eq!(
        step(&mut cells, &reach, &saved, input, &ground, &mut ()),
        step(&mut cells, &reach, &still, input, &ground, &mut ()),
        "without a jump"
    );
    assert_eq!(cells.outside(), 0, "read past the reach");
}

/// At a fast rate and a slow fall, the look under a promoted body is longer than anything its ticks do.
#[test]
fn a_kind_let_through_is_promoted_within_its_reach() {
    let habitus = MorkHabitus { step_height: 0.0, terminal_speed: 1.0, ..kind("zombie_1") };
    let reach = walks_on_facets("mork.test:slow_faller", &habitus, 1000, LIMIT).expect("let through");
    let ground: Store = ground_of([-1; 3], [1; 3], |[_, y, _]| -y);
    let mut cells = Box::new(Cells::new(LIMIT));
    assert!(rests_on(&mut cells, &reach, &position([1.0, 0.0, 1.0]), &ground));
    assert!(!rests_on(&mut cells, &reach, &position([1.0, 0.5, 1.0]), &ground));
    assert_eq!(cells.outside(), 0, "read past the reach");
}

/// A wall two voxels high (1.0 m) with a ceiling over it at 3.0 m: a 1.9 m body clears the wall at 1.0 m (head at
/// 2.9 m) while its jump apex (1.2 m, head at 3.1 m) hits the ceiling.
#[test]
fn a_jump_is_asked_from_each_layer_up_to_its_apex() {
    let mut ground = ground_of([-1; 3], [1; 3], |[_, y, _]| -y);
    cubes(&mut ground, [4, 0, -8], [8, 2, 8]);
    cubes(&mut ground, [4, 6, -8], [8, 7, 8]);
    let habitus = MorkHabitus { height: 1.9, jump_speed: 8.0, gravity: 24.0, ..player() };
    let reach = Reach::of(&habitus, 30, LIMIT);
    let mut cells = Box::new(Cells::new(LIMIT));
    let state = ActorState {
        position: position([2.0 - habitus.radius - 0.01, 0.0, 1.0]),
        grounded: true,
        ..ActorState::default()
    };
    let input = MoveInput { forward: 127, yaw: 16_384, ..MoveInput::neutral() };
    assert!(jump_clears(&mut cells, &reach, &state, input, &ground, &mut ()));
    let jumped = step_jumping(&mut cells, &reach, &state, input, &ground, &mut ());
    assert!(!jumped.grounded && jumped.velocity[1] > 0.0, "{jumped:?}");
    assert_eq!(cells.outside(), 0, "read past the reach");
}

/// The sweeps a jump's question made, and the faces that ended a leg.
#[derive(Default)]
struct Asked {
    jump: u32,
    ended: u32,
    rose: usize,
}

impl Watch for Asked {
    fn lifted(&mut self, from: [i32; 3], to: [i32; 3]) {
        self.rose += usize::from(to[1] > from[1]);
    }

    fn swept(&mut self, why: Purpose, _: &Aabb, _: Axis, _: i32, _: Sweep) {
        self.jump += u32::from(why == Purpose::Jump);
    }

    fn ended(&mut self, _: Face) {
        self.ended += 1;
    }
}

/// Up a gully under a roof with a millimetre and a half to spare, a leg's parts do not make its way.
#[test]
fn a_leg_that_ran_out_of_parts_is_nothing_to_jump_over() {
    // The floor `x + |z − 2|` m and the roof `x + 4` m, in voxels.
    let ground: Store = ground_of([-1; 3], [2; 3], |[x, y, z]| (x + (z - 4.0).abs() - y).max(y - (x + 8.0)));
    let height = 3.25 - 1573.0 / METRE as f32;
    let habitus = MorkHabitus { radius: 0.25, height, walk_speed: 9.0, ground_acceleration: 1e5, ..kind("zombie_1") };
    let reach = Reach::of(&habitus, 30, LIMIT);
    let mut cells = Box::new(Cells::new(LIMIT));
    // Lift the tick's sweep cap, which otherwise comes before the leg's 64 parts.
    cells.set_cap(u32::MAX);
    let state = ActorState {
        position: position([1.0, 1.50001, 2.0]),
        velocity: [habitus.walk_speed, 0.0, 0.0],
        grounded: true,
        ..ActorState::default()
    };
    let input = MoveInput { forward: 127, yaw: 16_384, ..MoveInput::neutral() };
    let mut asked = Asked::default();
    let next = step_jumping(&mut cells, &reach, &state, input, &ground, &mut asked);
    let gone = metres(&next)[0] - 1.0;
    assert_eq!(asked.rose, PARTS, "the leg rises in as many parts as it may, counted as they are kept");
    assert!(gone > 0.05 && gone < habitus.walk_speed / 30.0 - 0.01, "they run out on the way: {gone}");
    assert_eq!((asked.ended, asked.jump), (0, 0), "nothing stopped it, and no jump is asked about");
}

/// The sweeps a step made.
#[derive(Default)]
struct Sweeps(u32);

impl Watch for Sweeps {
    fn swept(&mut self, _: Purpose, _: &Aabb, _: Axis, _: i32, _: Sweep) {
        self.0 += 1;
    }
}

/// Hunters roam both patches, asking for a jump as a pursuer does: the step that answers out of its own walk ends
/// where the question and then the step do, and sweeps less.
#[test]
fn the_shared_walk_answers_a_jump_as_asking_and_walking_apart_do() {
    let mut r = Rng(seed(32));
    let (mut jumped, mut walked, mut shared, mut apart) = (0, 0, Sweeps::default(), Sweeps::default());
    for patch in [&ROUGH, &CALM] {
        let ground = patch.store(true);
        let [x, y, z] = patch.origin.map(|c| c as f32 * VOXEL_METRES);
        for name in ["zombie_1", "gorehorn"] {
            let habitus = kind(name);
            let reach = Reach::of(&habitus, 30, LIMIT);
            let mut cells = Box::new(Cells::new(LIMIT));
            let mut tried = 0;
            while tried < 12 * scale() {
                let from = [
                    x + 8.0 + r.to(160) as f32 / 10.0,
                    y + patch.height as f32 * VOXEL_METRES,
                    z + 8.0 + r.to(160) as f32 / 10.0,
                ];
                let mut state = ActorState { position: position(from), ..ActorState::default() };
                if overlaps(&mut cells, &habitus, &state.position, &ground) {
                    continue;
                }
                tried += 1;
                let mut yaw = 0;
                for tick in 0..120 {
                    if tick % 40 == 0 {
                        yaw = r.to(65_536) as u16;
                    }
                    // Turned back at the patch's sides.
                    let [px, _, pz] = metres(&state);
                    if !(x + 4.0..x + 28.0).contains(&px) || !(z + 4.0..z + 28.0).contains(&pz) {
                        break;
                    }
                    let input = MoveInput { forward: 127, yaw, ..MoveInput::neutral() };
                    let asked = jump_clears(&mut cells, &reach, &state, input, &ground, &mut apart);
                    let jumps = MoveInput { jump: asked, ..input };
                    let next = step(&mut cells, &reach, &state, jumps, &ground, &mut apart);
                    let both = step_jumping(&mut cells, &reach, &state, input, &ground, &mut shared);
                    assert_eq!(both, next, "{name}, tick {tick} from {state:?}, asked {asked}");
                    assert_eq!(cells.outside(), 0, "{name}: read past the reach from {state:?}");
                    assert!(!overlaps(&mut cells, &habitus, &next.position, &ground), "{name}: in the ground {next:?}");
                    jumped += u32::from(asked);
                    walked += u32::from(!asked);
                    state = next;
                }
            }
        }
    }
    println!("{jumped} jumps in {} ticks; sweeps: shared {}, apart {}", jumped + walked, shared.0, apart.0);
    assert!(jumped > 0 && walked > 0, "both answers are met");
    assert!(shared.0 < apart.0, "{} sweeps against {}", shared.0, apart.0);
}

/// A world of one chunk's ground everywhere, with a ladder in every voxel or none, that notes the chunks and the
/// ladder voxels a step asks it for.
struct Noting {
    ground: ChunkGround,
    ladders: Option<Facing>,
    chunks: RefCell<Vec<ChunkPos>>,
    rules: PlantRules,
    /// A trunk standing beside the body, in its column.
    plant: Option<(ColumnPos, Plant)>,
    columns: RefCell<Vec<ColumnPos>>,
}

impl Ground for Noting {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        self.chunks.borrow_mut().push(at);
        Some(&self.ground)
    }

    fn plant_rules(&self) -> Option<&PlantRules> {
        Some(&self.rules)
    }

    fn plant_column(&self, at: ColumnPos) -> Option<ColumnPlants> {
        self.columns.borrow_mut().push(at);
        let mut column = ColumnPlants::EMPTY;
        column.plants[0] = self.plant.filter(|&(of, _)| of == at).map(|(_, plant)| plant);
        Some(column)
    }
}

impl Ladders for Noting {
    fn ladder(&self, [x, y, z]: [i32; 3]) -> Option<Facing> {
        self.chunks.borrow_mut().push(VoxelPos::new(x, y, z).chunk());
        self.ladders
    }
}

/// Where in its chunk a body starts along each axis: at the faces, and just to either side of where the look for a
/// ladder, 5 m long, first leaves the chunk.
const PLACES_M: [f32; 6] = [0.01, 2.99, 3.01, 4.99, 5.01, 7.99];

const MODES: [MorkMovementMode; 4] =
    [MorkMovementMode::Walk, MorkMovementMode::Fly, MorkMovementMode::FlyThrough, MorkMovementMode::Climb];

/// A trunk half a metre east of `position`, its foot at the feet, and the column it stands in.
fn trunk_beside(position: &MorkPosition) -> (ColumnPos, Plant) {
    let [x, y, z] = [0, 1, 2].map(|i| f64::from(position.chunk[i]) * 8.0 + f64::from(position.offset[i]));
    let plant = make_plant(x + 0.9, z, y, 0, KIND_TRUNK);
    let [cx, cz] = [x + 0.9, z].map(|m| (m / 8.0).floor() as i32);
    (ColumnPos::new(cx, cz), plant)
}

/// The states and inputs that take a player's step through every way it moves.
fn ways_of_moving() -> Vec<(ActorState, MoveInput, Option<Facing>)> {
    let fast = [20.0, 20.0, 20.0];
    let walking = ActorState { grounded: true, velocity: [5.0, 0.0, 5.0], ..ActorState::default() };
    let in_air = ActorState { velocity: fast.map(|v: f32| -v), ..ActorState::default() };
    let flying = ActorState { mode: MorkMovementMode::Fly, velocity: fast, ..ActorState::default() };
    let through = ActorState { mode: MorkMovementMode::FlyThrough, ..flying };
    let facing = Facing::of_shape(MORK_SHAPE_LADDER_FIRST).expect("a ladder's facing");
    let climbing = ActorState { mode: MorkMovementMode::Climb, ladder: Some(facing), ..ActorState::default() };
    let go = |yaw: u16, pitch: i16| MoveInput { forward: 127, yaw, pitch, ..MoveInput::neutral() };
    let mut ways = Vec::new();
    for (yaw, pitch) in [(0, 0), (16_384, 0), (32_768, 0), (49_152, 0), (8_192, MAX_PITCH), (40_960, -MAX_PITCH)] {
        let jumping = MoveInput { jump: true, ..go(yaw, pitch) };
        let grabbing = MoveInput { action: Action::Grab, grabbing: true, ..go(yaw, pitch) };
        for state in [walking, in_air, flying, through] {
            ways.push((state, jumping, None));
        }
        // A grab that meets no ladder looks as far as the arm goes; one among ladders takes hold.
        ways.push((walking, grabbing, None));
        ways.push((walking, grabbing, Some(facing)));
        ways.push((climbing, go(yaw, pitch), Some(facing)));
        ways.push((climbing, jumping, Some(facing)));
    }
    ways
}

/// What the server waits for before it steps a player, and a client before it guesses the step, holds every read of
/// the step, walking, climbing and flying, and each of its six sides is read by some start, so it is no wider than
/// the chunks a step goes to.
#[test]
fn a_players_step_reads_nothing_outside_the_chunks_waited_for() {
    let habitus = player();
    let reach = Reach::of(&habitus, 30, LIMIT);
    let mut cells = Cells::new(LIMIT);
    let air = chunk_of(ChunkPos::new(0, 0, 0), |_| -256);
    let mut world = Noting {
        ground: air,
        ladders: None,
        chunks: RefCell::new(Vec::new()),
        rules: test_plant_rules(),
        plant: None,
        columns: RefCell::new(Vec::new()),
    };
    let mut met = [false; 6];
    for (state, input, ladders) in ways_of_moving() {
        world.ladders = ladders;
        for chunk in [[0, 0, 0], [-3, -2, -1]] {
            for place in PLACES_M {
                let position = MorkPosition { chunk, offset: [place; 3] };
                let (low, high) = reach.step_chunks(&position).expect("in the world");
                let start = ActorState { position, ..state };
                world.plant = Some(trunk_beside(&position));
                // Asking for another mode may look about the body, as leaving fly-through does.
                for asked in MODES {
                    let mode = stepping_mode(&mut cells, &habitus, &start, asked, &world);
                    let _ = step_actor(&mut cells, &reach, &ActorState { mode, ..start }, input, &world);
                }
                let (low, high) = ([low.x, low.y, low.z], [high.x, high.y, high.z]);
                for read in world.columns.borrow_mut().drain(..) {
                    assert!(
                        (low[0]..=high[0]).contains(&read.x) && (low[2]..=high[2]).contains(&read.z),
                        "a step from {position:?} as {state:?} with {input:?} read column {read:?}, outside \
                         {low:?} to {high:?}"
                    );
                }
                for read in world.chunks.borrow_mut().drain(..) {
                    let read = [read.x, read.y, read.z];
                    for axis in 0..3 {
                        assert!(
                            (low[axis]..=high[axis]).contains(&read[axis]),
                            "a step from {position:?} as {state:?} with {input:?} read chunk {read:?}, outside \
                             {low:?} to {high:?}"
                        );
                        met[2 * axis] |= read[axis] == low[axis] && low[axis] < chunk[axis];
                        met[2 * axis + 1] |= read[axis] == high[axis] && high[axis] > chunk[axis];
                    }
                }
            }
        }
    }
    assert_eq!(met, [true; 6], "no start read the far chunk on each side");
}

/// The reach of the content's greatest body on the steepest slope a world may name: a kind that moves gently walks
/// there, and one as fast as content allows, at a tick a second, is refused by its name, with no sum past an `i32`.
#[test]
fn the_greatest_body_is_walked_or_refused_by_name_on_the_steepest_slope() {
    let steepest = Limit::new(Limit::MOST_SQUARED_TANGENT).expect("the steepest");
    let body = MorkHabitus { radius: MAX_BODY_METRES / 2.0, height: MAX_BODY_METRES, step_height: 0.5, ..player() };
    let gentle = MorkHabitus { walk_speed: 0.5, terminal_speed: 4.0, jump_speed: 0.0, step_height: 0.0, ..body };
    walks_on_facets("mork.test:giant", &gentle, 30, steepest).expect("walks");
    let fast = MorkHabitus {
        walk_speed: MAX_SPEED_METRES,
        terminal_speed: MAX_SPEED_METRES,
        jump_speed: MAX_SPEED_METRES,
        ..body
    };
    let why = walks_on_facets("mork.test:comet", &fast, 1, steepest).expect_err("reaches too far");
    assert!(why.starts_with("mork.test:comet: its step reaches more than"), "{why}");
}
