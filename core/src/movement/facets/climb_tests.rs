//! Climbing on faceted ground: seams between natural facets and cubes, two-voxel shafts with hatches, every way of
//! taking hold and letting go, the reach of ladders and the ladder ray, and the least climbing speeds.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "test coordinates and speeds"
)]

use std::cell::RefCell;

use super::patches::Store;
use super::tests::ground_of;
use super::walk_tests::{LIMIT, kind, metres, player, position, tan};
use super::*;
use crate::content::{MorkClimbing, MorkHabitus, STEP_REACH_CHUNKS};
use crate::movement::{Action, ActorState, Ladders, MAX_PITCH, MorkMovementMode, MoveInput};
use crate::world::ChunkPos;
use crate::world::block::{Facing, MORK_SHAPE_LADDER_FIRST};

/// A facet ground store paired with ladder voxels.
pub(super) struct WorldWithLadders {
    ground: Store,
    ladders: Vec<([i32; 3], Facing)>,
}

impl WorldWithLadders {
    pub(super) fn new(ground: Store) -> Self {
        Self { ground, ladders: Vec::new() }
    }

    pub(super) fn set_cubes(&mut self, low: [i32; 3], high: [i32; 3], mark: Option<Mark>) {
        for x in low[0]..high[0] {
            for y in low[1]..high[1] {
                for z in low[2]..high[2] {
                    self.ground.set_mark([x, y, z], mark);
                }
            }
        }
    }

    pub(super) fn add_run(&mut self, x: i32, z: i32, rows: std::ops::RangeInclusive<i32>, facing: Facing) {
        for y in rows {
            self.ladders.push(([x, y, z], facing));
        }
    }
}

impl Ground for WorldWithLadders {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        self.ground.chunk(at)
    }
}

impl Ladders for WorldWithLadders {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.ladders.iter().find(|(at, _)| *at == voxel).map(|&(_, facing)| facing)
    }
}

pub(super) fn facing(turns: u8) -> Facing {
    Facing::of_shape(MORK_SHAPE_LADDER_FIRST + turns).expect("ladder facing")
}

fn grab(yaw: u16, pitch: i16) -> MoveInput {
    MoveInput { action: Action::Grab, grabbing: true, yaw, pitch, ..MoveInput::neutral() }
}

fn climb_input(forward: i8, yaw: u16) -> MoveInput {
    MoveInput { forward, yaw, ..MoveInput::neutral() }
}

fn step_n(
    cells: &mut Cells,
    reach: &Reach,
    mut state: ActorState,
    input: MoveInput,
    world: &WorldWithLadders,
    ticks: u32,
) -> ActorState {
    for _ in 0..ticks {
        state = step_actor(cells, reach, &state, input, world).state;
        assert_eq!(cells.outside(), 0, "read outside reach at {state:?}");
        assert!(!overlaps_solid(cells, reach.habitus(), &state.position, world), "overlapped ground at {state:?}");
    }
    state
}

/// A ladder rising from natural sloped ground across a seam onto a cube wall and out onto a sloped/cubed roof at the
/// top: grabs through open facets, is blocked by a protruding facet in front of the panel, climbs across the seam,
/// steps off onto the roof, and distinguishes bearing vs steep ground on descent.
#[test]
fn climb_over_facet_to_cube_seam_and_out_at_top() {
    // Gentle 22° facet floor sloping up toward +z, meeting a cube wall at z = 10..13 (y = 2..10, top at y = 5.0 m).
    // At z = 8 (4.0 m) the natural surface is ~1.5 m (voxel y = 3); at z = 9 (4.5 m) it is ~1.7 m.
    let slope = tan(22.0);
    let ground = ground_of([-1; 3], [2; 3], |[_, y, z]| 3.0 + (z - 8.0) * slope - y);
    let mut world = WorldWithLadders::new(ground);
    // Clear the wall column from natural slivers and build solid cube wall at z = 10..=12, y = 2..=9 (top = 5.0 m).
    world.set_cubes([6, 2, 10], [11, 10, 13], Some(Mark::Whole));
    // Roof gently continues as cubes on z = 10..=11 and open air above y = 10.
    // Ladder on +z wall face at [8, 3..=9, 9] facing +z (panel at z = 5.0 m). Lower rungs sit right at the facet seam!
    world.add_run(8, 9, 3..=9, facing(0));

    let habitus = player();
    let reach = walks_on_facets("player", &habitus, 30, LIMIT).expect("player walks on facets");
    let mut cells = Box::new(Cells::new(LIMIT));

    // Stand on the natural facet slope in front of the ladder at x = 4.25, z = 4.2, let it settle onto the facet.
    let mut state = ActorState { position: position([4.25, 2.0, 4.2]), ..ActorState::default() };
    state = step_n(&mut cells, &reach, state, MoveInput::neutral(), &world, 25);
    assert!(state.grounded, "settled on gentle facet floor: {state:?}");
    assert!(metres(&state)[1] > 1.4 && metres(&state)[1] < 1.9, "on the facet slope: {:?}", metres(&state));

    // Take hold of the ladder while standing on the natural facet!
    let mut inputs = Vec::new();
    let g = grab(0, 0);
    inputs.push(g);
    let start = state;
    state = step_actor(&mut cells, &reach, &state, g, &world).state;
    assert_eq!(state.mode, MorkMovementMode::Climb, "took hold across facet seam: {state:?}");
    assert_eq!(state.ladder, Some(facing(0)));

    // Climb all the way past the facet-to-cube seam and out at the top (y = 5.0 m).
    let up = climb_input(127, 0);
    let mut climbed_ticks = 0;
    while state.mode == MorkMovementMode::Climb {
        inputs.push(up);
        state = step_actor(&mut cells, &reach, &state, up, &world).state;
        assert_eq!(cells.outside(), 0);
        assert!(!overlaps_solid(&mut cells, &habitus, &state.position, &world));
        climbed_ticks += 1;
        assert!(climbed_ticks < 200, "stuck climbing: {state:?}");
    }
    assert!(state.grounded && state.ladder.is_none(), "stood off at top: {state:?}");
    assert!((metres(&state)[1] - 5.0).abs() < 1e-4, "on the run top at 5.0 m: {:?}", metres(&state));

    // Replay of the exact same inputs matches bit-for-bit.
    let replayed = replay_actor(&mut cells, &reach, &start, inputs, &world).expect("replay fits budget");
    assert_eq!(replayed, state, "replay matches step_actor across facet-to-cube climb");

    // Walk forward off the ladder top onto the roof cubes, staying grounded at 5.0 m.
    let walked = step_n(&mut cells, &reach, state, up, &world, 10);
    assert!(walked.grounded && metres(&walked)[2] > 5.2 && (metres(&walked)[1] - 5.0).abs() < 1e-4, "{walked:?}");

    // Climb back down onto the gentle facet floor: ends grounded on the natural facet!
    let mut desc = ActorState {
        position: position([4.25, 3.0, 5.0 - habitus.radius]),
        mode: MorkMovementMode::Climb,
        ladder: Some(facing(0)),
        ..ActorState::default()
    };
    let down = climb_input(-127, 0);
    for _ in 0..120 {
        desc = step_actor(&mut cells, &reach, &desc, down, &world).state;
        assert!(!overlaps_solid(&mut cells, &habitus, &desc.position, &world));
        if desc.mode == MorkMovementMode::Walk {
            break;
        }
    }
    assert!(desc.mode == MorkMovementMode::Walk && desc.grounded, "stepped off onto gentle facet: {desc:?}");
    assert!(metres(&desc)[1] > 1.5 && metres(&desc)[1] < 2.0, "landed on facet slope: {:?}", metres(&desc));

    // A protruding facet in front of a ladder panel blocks the grab ray.
    // Steep facet cutting diagonally across z = 8.5..9.5 so at eye height it is solid in front of the panel at z = 5.0.
    let blocker = ground_of([-1; 3], [2; 3], |[_, _, z]| z - 8.5);
    let mut blocked_world = WorldWithLadders::new(blocker);
    blocked_world.add_run(8, 9, 3..=9, facing(0));
    let before = ActorState { position: position([4.25, 1.5, 3.9]), grounded: true, ..ActorState::default() };
    let tried = step_actor(&mut cells, &reach, &before, grab(0, 0), &blocked_world).state;
    assert_eq!(tried.mode, MorkMovementMode::Walk, "protruding facet blocks ladder grab ray: {tried:?}");
    assert!(tried.grab_pending);

    // Descending onto a steep (60°) unborne facet stops without falsely marking grounded.
    let steep = ground_of([-1; 3], [2; 3], |[x, y, _]| 4.0 + (x - 8.0) * tan(60.0) - y);
    let mut steep_world = WorldWithLadders::new(steep);
    steep_world.set_cubes([6, 0, 10], [11, 12, 12], Some(Mark::Whole));
    steep_world.add_run(8, 9, 2..=11, facing(0));
    let mut on_steep = ActorState {
        position: position([4.25, 4.0, 5.0 - habitus.radius]),
        mode: MorkMovementMode::Climb,
        ladder: Some(facing(0)),
        ..ActorState::default()
    };
    on_steep = step_n(&mut cells, &reach, on_steep, down, &steep_world, 80);
    assert!(
        on_steep.mode == MorkMovementMode::Climb && !on_steep.grounded,
        "steep unborne facet does not falsely ground a descending climber: {on_steep:?}"
    );
}

/// A ladder inside a two-voxel-wide shaft (1.0 m × 1.0 m, player is 0.6 m wide) with a hatch opening in the roof:
/// taking hold, climbing up and through the hatch, stepping off, standing on the run top, grabbing from the top to
/// climb down, jumping off sideways inside the shaft, letting go, and non-climber refusal.
#[test]
fn ladder_in_two_voxel_shaft_with_hatch_and_all_exits() {
    // Solid floor at y <= 3 (top 2.0 m).
    let ground = ground_of([-1; 3], [2; 3], |[_, y, _]| 4.0 - y);
    let mut world = WorldWithLadders::new(ground);
    // Shaft interior: x in 8..=9 (4.0..5.0 m), z in 8..=9 (4.0..5.0 m), y in 4..=11 (2.0..6.0 m).
    // Solid walls all around the 2×2 shaft up to y = 11 (roof surface at y = 6.0 m).
    world.set_cubes([6, 4, 6], [12, 12, 8], Some(Mark::Whole)); // -z wall (z = 6..7)
    world.set_cubes([6, 4, 10], [12, 12, 12], Some(Mark::Whole)); // +z wall (z = 10..11)
    world.set_cubes([6, 4, 8], [8, 12, 10], Some(Mark::Whole)); // -x wall (x = 6..7)
    world.set_cubes([10, 4, 8], [12, 12, 10], Some(Mark::Whole)); // +x wall (x = 10..11)
    // Ladder on +z wall of the 2-wide shaft (x = 8..=9, z = 9, y = 4..=11), flush with roof at y = 6.0 m.
    world.add_run(8, 9, 4..=11, facing(0));
    world.add_run(9, 9, 4..=11, facing(0));

    let habitus = player();
    let reach = walks_on_facets("player", &habitus, 30, LIMIT).expect("player");
    let mut cells = Box::new(Cells::new(LIMIT));

    // Inside the 2-voxel shaft on the floor at (4.45, 2.0, 4.45).
    let floor_start = ActorState { position: position([4.45, 2.0, 4.45]), grounded: true, ..ActorState::default() };
    assert!(!overlaps_solid(&mut cells, &habitus, &floor_start.position, &world));

    // A non-climbing kind (zombie_1) never takes hold.
    let zombie = kind("zombie_1");
    let z_reach = walks_on_facets("zombie_1", &zombie, 30, LIMIT).expect("zombie");
    let z_tried = step_actor(&mut cells, &z_reach, &floor_start, grab(0, 0), &world).state;
    assert_eq!(z_tried.mode, MorkMovementMode::Walk);
    assert!(z_tried.ladder.is_none() && !z_tried.grab_pending);

    // Player grabs inside the 2-wide shaft and climbs up through the hatch onto the roof.
    let mut state = step_actor(&mut cells, &reach, &floor_start, grab(0, 0), &world).state;
    assert_eq!(state.mode, MorkMovementMode::Climb, "grabbed in 2-voxel shaft");
    let up = climb_input(127, 0);
    for _ in 0..160 {
        state = step_actor(&mut cells, &reach, &state, up, &world).state;
        assert_eq!(cells.outside(), 0);
        assert!(!overlaps_solid(&mut cells, &habitus, &state.position, &world));
        if state.mode == MorkMovementMode::Walk {
            break;
        }
    }
    assert!(state.mode == MorkMovementMode::Walk && state.grounded, "exited hatch grounded: {state:?}");
    assert!((metres(&state)[1] - 6.0).abs() < 1e-4, "at roof height 6.0 m: {:?}", metres(&state));
    // Standing on the run's top over the open shaft: `rests` agrees and a neutral tick keeps it there!
    assert!(rests(&mut cells, &reach, &state.position, &world), "run top bears the body");
    let stayed = step_actor(&mut cells, &reach, &state, MoveInput::neutral(), &world).state;
    assert_eq!(stayed.position, state.position, "stands still on run top over shaft");
    assert!(stayed.grounded);

    // Walk forward out of the hatch onto the +z roof deck.
    let on_roof = step_n(&mut cells, &reach, stayed, up, &world, 10);
    assert!(on_roof.grounded && metres(&on_roof)[2] > 5.2 && (metres(&on_roof)[1] - 6.0).abs() < 1e-4);

    // Back on the run top over the open hatch: look down into the shaft, grab, and descend back to the floor.
    let on_top = ActorState { position: position([4.5, 6.0, 4.65]), grounded: true, ..ActorState::default() };
    assert!(rests(&mut cells, &reach, &on_top.position, &world));
    let held_top = step_actor(&mut cells, &reach, &on_top, grab(0, -14_500), &world).state;
    assert_eq!(held_top.mode, MorkMovementMode::Climb, "grabbed from hatch top looking down: {held_top:?}");
    let down = climb_input(-127, 0);
    let mut descended = held_top;
    for _ in 0..160 {
        descended = step_actor(&mut cells, &reach, &descended, down, &world).state;
        assert!(!overlaps_solid(&mut cells, &habitus, &descended.position, &world));
        if descended.mode == MorkMovementMode::Walk {
            break;
        }
    }
    assert!(descended.mode == MorkMovementMode::Walk && descended.grounded, "landed on shaft floor: {descended:?}");
    assert!((metres(&descended)[1] - 2.0).abs() < 1e-4, "back at 2.0 m: {:?}", metres(&descended));

    // Mid-shaft: jump off pushes away from the +z wall (-z), and LetGo drops straight down.
    let mid = ActorState {
        position: position([4.5, 4.0, 5.0 - habitus.radius]),
        mode: MorkMovementMode::Climb,
        ladder: Some(facing(0)),
        ..ActorState::default()
    };
    let hopped = step_actor(&mut cells, &reach, &mid, MoveInput { jump: true, ..MoveInput::neutral() }, &world).state;
    assert_eq!(hopped.mode, MorkMovementMode::Walk);
    assert!(hopped.velocity[1] > 0.0 && hopped.velocity[2] < 0.0, "pushed up and away from +z wall: {hopped:?}");
    assert!(!overlaps_solid(&mut cells, &habitus, &hopped.position, &world));

    let released =
        step_actor(&mut cells, &reach, &mid, MoveInput { action: Action::LetGo, ..MoveInput::neutral() }, &world).state;
    assert_eq!(released.mode, MorkMovementMode::Walk);
    assert!(released.ladder.is_none() && !released.grounded);
    let landed = step_n(&mut cells, &reach, released, MoveInput::neutral(), &world, 45);
    assert!(landed.grounded && (metres(&landed)[1] - 2.0).abs() < 1e-4, "fell to shaft floor: {landed:?}");
}

/// Recording wrapper that records every chunk and ladder voxel read during a step.
struct RecordingWorld<'a> {
    inner: &'a WorldWithLadders,
    chunks: RefCell<Vec<ChunkPos>>,
    ladders: RefCell<Vec<[i32; 3]>>,
}

impl Ground for RecordingWorld<'_> {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        self.chunks.borrow_mut().push(at);
        self.inner.chunk(at)
    }
}

impl Ladders for RecordingWorld<'_> {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.ladders.borrow_mut().push(voxel);
        self.inner.ladder(voxel)
    }
}

/// Nothing is read outside the declared reach (and held chunks) on ladders and by the ladder's ray, and
/// `walks_on_facets` refuses a kind whose ladder ray or climbing reach reaches past the held chunks.
#[test]
fn reach_on_ladders_and_ladder_ray() {
    let base = player();
    // Ray left out of the reach: a kind with a long reach or high eye + reach must be refused by name.
    for (label, habitus) in [
        ("sideways ray", MorkHabitus { reach: 8.5, ..base }),
        ("upward ray", MorkHabitus { eye_height: 1.6, reach: 6.5, ..base }),
        ("climbing reach", MorkHabitus { climbing: MorkClimbing { reach: 8.0, ..base.climbing }, ..base }),
    ] {
        let why = walks_on_facets("mork.test:far_climber", &habitus, 30, LIMIT).expect_err(label);
        assert!(why.contains("mork.test:far_climber: ") && why.contains("chunk held around it"), "{label}: {why}");
    }

    // Climber whose ray reaches right up to the 8 m held-chunk edge (eye 1.6 + reach 6.4 == 8.0 m).
    let climber = MorkHabitus { reach: 6.4, eye_height: 1.6, ..base };
    let reach = walks_on_facets("player", &climber, 30, LIMIT).expect("exact 8 m ray fits held chunks");
    let ray = reach.ray.expect("climber has a ray");

    // Wide open world across chunk 0 and negative chunks so every direction exercises full-length rays.
    let ground = ground_of([-2; 3], [3; 3], |[_, y, _]| -32.0 - y);
    let mut inner = WorldWithLadders::new(ground);
    // Add ladder runs across both positive and negative chunk boundaries.
    inner.add_run(0, 1, -2..=18, facing(0));
    inner.add_run(-1, 0, -18..=2, facing(0));

    let mut cells = Box::new(Cells::new(LIMIT));
    let quarter = 1_u16 << 14;
    let look_dirs = [
        (0, 0),
        (quarter, 0),
        (2 * quarter, 0),
        (3 * quarter, 0),
        (quarter / 2, 0),
        (0, MAX_PITCH),
        (0, -MAX_PITCH),
        (quarter, MAX_PITCH / 2),
        (3 * quarter, -MAX_PITCH / 2),
    ];

    for chunk in [[0, 0, 0], [-1, -1, -1]] {
        for offset in [[0.0, 0.0, 0.0], [7.999, 7.999, 7.999], [0.25, 0.0, 0.2]] {
            let pos = crate::actors::position::MorkPosition { chunk, offset };
            let state = ActorState { position: pos, velocity: [20.0, -30.0, -20.0], ..ActorState::default() };
            for (yaw, pitch) in look_dirs {
                let rec = RecordingWorld {
                    inner: &inner,
                    chunks: RefCell::new(Vec::new()),
                    ladders: RefCell::new(Vec::new()),
                };
                let _ = step_actor(&mut cells, &reach, &state, grab(yaw, pitch), &rec);
                assert_eq!(cells.outside(), 0, "grab read outside reach at {pos:?} yaw={yaw} pitch={pitch}");
                for ch in rec.chunks.borrow().iter() {
                    for (a, c) in [ch.x, ch.y, ch.z].into_iter().enumerate() {
                        assert!(
                            (c - chunk[a]).abs() <= STEP_REACH_CHUNKS,
                            "chunk {ch:?} outside ±{STEP_REACH_CHUNKS} of {chunk:?} at {pos:?} yaw={yaw} pitch={pitch}"
                        );
                    }
                }
                for v in rec.ladders.borrow().iter() {
                    for a in 0..3 {
                        let vc = v[a].div_euclid(16);
                        assert!(
                            (vc - chunk[a]).abs() <= STEP_REACH_CHUNKS,
                            "ladder voxel {v:?} (chunk {vc}) outside ±{STEP_REACH_CHUNKS} of {chunk:?}"
                        );
                    }
                }
            }
            // Also exercise climbing up, down, and jumping while carrying out-of-range velocity across chunk edges.
            let climbing = ActorState {
                position: pos,
                velocity: [25.0, -30.0, 25.0],
                mode: MorkMovementMode::Climb,
                ladder: Some(facing(0)),
                ..ActorState::default()
            };
            for input in [
                climb_input(127, 0),
                climb_input(-127, 0),
                MoveInput { jump: true, forward: 127, ..MoveInput::neutral() },
            ] {
                let rec = RecordingWorld {
                    inner: &inner,
                    chunks: RefCell::new(Vec::new()),
                    ladders: RefCell::new(Vec::new()),
                };
                let _ = step_actor(&mut cells, &reach, &climbing, input, &rec);
                assert_eq!(cells.outside(), 0, "climb read outside reach at {pos:?} input={input:?}");
                for ch in rec.chunks.borrow().iter() {
                    for (a, c) in [ch.x, ch.y, ch.z].into_iter().enumerate() {
                        assert!((c - chunk[a]).abs() <= STEP_REACH_CHUNKS, "climb chunk {ch:?} past held");
                    }
                }
            }
        }
    }
    assert!(ray.sideways >= (6.4 * METRE as f32) as i32);
}

/// At 1,000 Hz, a kind at `least_speed(1000)` climbs and pulls onto the hold line every tick, while one at 1 unit/tick
/// (below `least_speed`) is refused by `walks_on_facets`.
#[test]
fn climbing_moves_at_least_speed() {
    let hz = 1000;
    let least = least_speed(hz);
    let one_unit_a_tick = hz as f32 / METRE as f32;
    let base = player();
    let too_slow =
        MorkHabitus { climbing: MorkClimbing { speed: one_unit_a_tick, climb_speed: least, ..base.climbing }, ..base };
    assert!(walks_on_facets("slow_pull", &too_slow, hz, LIMIT).is_err());
    let too_slow_up =
        MorkHabitus { climbing: MorkClimbing { speed: least, climb_speed: one_unit_a_tick, ..base.climbing }, ..base };
    assert!(walks_on_facets("slow_climb", &too_slow_up, hz, LIMIT).is_err());

    let habitus = MorkHabitus {
        climbing: MorkClimbing { speed: least, climb_speed: least, acceleration: 1000.0, ..base.climbing },
        ..base
    };
    let reach = walks_on_facets("least_climber", &habitus, hz, LIMIT).expect("least_speed accepted at 1000 Hz");
    let ground = ground_of([-1; 3], [2; 3], |[_, y, _]| 4.0 - y);
    let mut world = WorldWithLadders::new(ground);
    world.set_cubes([6, 4, 10], [11, 14, 12], Some(Mark::Whole));
    world.add_run(8, 9, 4..=13, facing(0));

    let mut cells = Box::new(Cells::new(LIMIT));
    // Stand slightly off the hold line in x and z, grab, and verify both pull and upward climb advance.
    let start =
        ActorState { position: position([4.25 - 0.01, 2.5, 5.0 - habitus.radius - 0.01]), ..ActorState::default() };
    let mut state = step_actor(&mut cells, &reach, &start, grab(0, 0), &world).state;
    assert_eq!(state.mode, MorkMovementMode::Climb);
    let before = metres(&state);
    for _ in 0..20 {
        state = step_actor(&mut cells, &reach, &state, climb_input(127, 0), &world).state;
        assert_eq!(state.mode, MorkMovementMode::Climb);
    }
    let after = metres(&state);
    assert!(after[0] > before[0], "pulled toward x centre at least_speed: {before:?} -> {after:?}");
    assert!(after[2] > before[2], "pulled toward hold line at least_speed: {before:?} -> {after:?}");
    assert!(after[1] > before[1], "climbed upward at least_speed: {before:?} -> {after:?}");
    let high = after[1];
    for _ in 0..20 {
        state = step_actor(&mut cells, &reach, &state, climb_input(-127, 0), &world).state;
        assert_eq!(state.mode, MorkMovementMode::Climb);
    }
    assert!(metres(&state)[1] < high, "climbed downward at least_speed: {high} -> {}", metres(&state)[1]);
}
