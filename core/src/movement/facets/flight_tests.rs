//! Flight and noclip (`FlyThrough`) on faceted ground: colliding against steep facets and sloping roofs without ever
//! overlapping, falling when flight is lost, noclip passing through ground with zero reads and clamping to the world's
//! heights, reach over mode changes, and least flight speeds.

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
use crate::actors::position::MorkPosition;
use crate::content::{MorkFlight, MorkHabitus, STEP_REACH_CHUNKS};
use crate::movement::{Action, ActorState, Ladders, MorkMovementMode, MoveInput};
use crate::world::ChunkPos;
use crate::world::block::{Facing, MORK_SHAPE_LADDER_FIRST};
use crate::world::coords::{MAX_Y, MIN_Y, VOXEL_METRES};

struct PlainWorld {
    ground: Store,
    ladders: Vec<([i32; 3], Facing)>,
}

impl PlainWorld {
    fn new(ground: Store) -> Self {
        Self { ground, ladders: Vec::new() }
    }
}

impl Ground for PlainWorld {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        self.ground.chunk(at)
    }
}

impl Ladders for PlainWorld {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.ladders.iter().find(|(at, _)| *at == voxel).map(|&(_, facing)| facing)
    }
}

struct RecordingWorld<'a> {
    inner: &'a PlainWorld,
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

fn facing(turns: u8) -> Facing {
    Facing::of_shape(MORK_SHAPE_LADDER_FIRST + turns).expect("ladder facing")
}

/// A flier pressed into a steep (60°) facet wall and under a sloping/flat roof never overlaps, never sets `grounded`,
/// stops on ladder run tops when descending, and falls to ground when flight is lost (or for a kind without flight).
#[test]
fn flier_against_steep_facet_and_under_roof_never_overlaps_and_falls_on_loss() {
    // Ground with a flat floor at y = 0, a 60° steep wall rising for x > 2 m, and a sloping roof coming down over x > 0.
    // Specifically: floor `y <= 0`, steep wall `y <= (x - 4) * tan(60°)` (in voxels), roof `y >= 10 - 0.4 * (x - 2)`.
    let steep = tan(60.0);
    let ground = ground_of([-1; 3], [2; 3], |[x, y, _]| (-y).max((x - 4.0) * steep - y).max(y - (10.0 - 0.4 * x)));
    let mut world = PlainWorld::new(ground);
    // Add a standalone ladder run in open air at [0, 2..=4, 4] (top at y = 2.5 m) to verify downward stop.
    for row in 2..=4 {
        world.ladders.push(([0, row, 4], facing(0)));
    }

    let habitus = player();
    let reach = walks_on_facets("player", &habitus, 30, LIMIT).expect("player");
    let mut cells = Box::new(Cells::new(LIMIT));

    let start =
        ActorState { position: position([0.5, 1.0, 0.5]), mode: MorkMovementMode::Fly, ..ActorState::default() };
    assert!(!overlaps_solid(&mut cells, &habitus, &start.position, &world));

    // Fly +x and upward straight into the 60° steep wall and the sloping roof: never overlaps, never grounded.
    let mut state = start;
    let mut script = Vec::new();
    let forward_up = MoveInput { forward: 127, yaw: 16_384, jump: true, ..MoveInput::neutral() };
    for _ in 0..45 {
        script.push(forward_up);
        state = step_actor(&mut cells, &reach, &state, forward_up, &world).state;
        assert_eq!(cells.outside(), 0);
        assert!(!state.grounded, "flier must never be grounded: {state:?}");
        assert!(!overlaps_solid(&mut cells, &habitus, &state.position, &world), "flier overlapped: {state:?}");
    }
    assert!(metres(&state)[0] > 1.2 && metres(&state)[1] > 1.5, "slid up along steep wall toward roof: {state:?}");

    // Now descend while flying back (-x) and then down onto the ladder run top at (0.25, 2.5, 2.25):
    let back_down = MoveInput { forward: 127, yaw: 49_152, descend: true, ..MoveInput::neutral() };
    for _ in 0..30 {
        script.push(back_down);
        state = step_actor(&mut cells, &reach, &state, back_down, &world).state;
        assert!(!state.grounded && !overlaps_solid(&mut cells, &habitus, &state.position, &world));
    }

    // Replay matches step_actor bit-for-bit across the entire flight.
    let replayed = replay_actor(&mut cells, &reach, &start, script, &world).expect("replay fits budget");
    assert_eq!(replayed, state, "replay matches flight");

    // Descending onto a ladder run top stops at y = 2.5 m without becoming grounded.
    let mut over_top =
        ActorState { position: position([0.25, 3.0, 2.25]), mode: MorkMovementMode::Fly, ..ActorState::default() };
    let sink = MoveInput { descend: true, ..MoveInput::neutral() };
    for _ in 0..30 {
        over_top = step_actor(&mut cells, &reach, &over_top, sink, &world).state;
        assert!(!over_top.grounded);
    }
    assert!((metres(&over_top)[1] - 2.5).abs() < 1e-4, "flier stopped on ladder top at 2.5 m: {over_top:?}");

    // Flier loses flight (`Fly -> Walk`): falls under gravity and lands grounded on the floor at y = 0.
    let mut falling = ActorState {
        position: position([0.5, 2.5, 0.5]),
        mode: MorkMovementMode::Walk,
        grounded: false,
        ..ActorState::default()
    };
    for _ in 0..40 {
        falling = step_actor(&mut cells, &reach, &falling, MoveInput::neutral(), &world).state;
        assert!(!overlaps_solid(&mut cells, &habitus, &falling.position, &world));
    }
    assert!(falling.grounded && metres(&falling)[1].abs() < 1e-3, "lost flight fell to ground: {falling:?}");

    // A kind with no flight part (`zombie_1`) in `Fly` falls as a walker even while holding jump.
    let zombie = kind("zombie_1");
    let z_reach = walks_on_facets("zombie_1", &zombie, 30, LIMIT).expect("zombie");
    let mut z_state =
        ActorState { position: position([0.5, 2.5, 0.5]), mode: MorkMovementMode::Fly, ..ActorState::default() };
    for _ in 0..40 {
        z_state =
            step_actor(&mut cells, &z_reach, &z_state, MoveInput { jump: true, ..MoveInput::neutral() }, &world).state;
        if z_state.grounded {
            break;
        }
    }
    assert!(z_state.grounded && metres(&z_state)[1].abs() < 1e-3, "non-flier in Fly falls to ground: {z_state:?}");
}

/// `FlyThrough` passes through solid facets and cubes with zero ground or ladder reads, clamps cleanly to
/// `MIN_Y..MAX_Y` (zeroing vertical velocity on clamp), and falls back to walking for kinds without `fly_through`.
#[test]
fn noclip_passes_through_facets_reads_no_cells_and_clamps_world_height() {
    // Everywhere solid ground!
    let ground = ground_of([-1; 3], [2; 3], |_| 10.0);
    let inner = PlainWorld::new(ground);
    let rec = RecordingWorld { inner: &inner, chunks: RefCell::new(Vec::new()), ladders: RefCell::new(Vec::new()) };

    let habitus = player();
    let reach = walks_on_facets("player", &habitus, 30, LIMIT).expect("player");
    let mut cells = Box::new(Cells::new(LIMIT));

    let mut state =
        ActorState { position: position([1.0, 1.0, 1.0]), mode: MorkMovementMode::FlyThrough, ..ActorState::default() };
    let forward = MoveInput { forward: 127, yaw: 16_384, ..MoveInput::neutral() };
    for _ in 0..10 {
        state = step_actor(&mut cells, &reach, &state, forward, &rec).state;
        assert!(!state.grounded);
    }
    assert!(metres(&state)[0] > 2.0, "passed straight through solid ground: {state:?}");
    assert!(rec.chunks.borrow().is_empty() && rec.ladders.borrow().is_empty(), "noclip reads zero chunks/ladders");

    // Clamp at MAX_Y - height and zero velocity[1].
    let top_y = f64::from(MAX_Y) * f64::from(VOXEL_METRES) - f64::from(habitus.height);
    let near_top = ActorState {
        position: MorkPosition::at_metres([1.0, top_y - 0.05, 1.0]).expect("near top"),
        velocity: [0.0, 10.0, 0.0],
        mode: MorkMovementMode::FlyThrough,
        ..ActorState::default()
    };
    let at_top =
        step_actor(&mut cells, &reach, &near_top, MoveInput { jump: true, ..MoveInput::neutral() }, &rec).state;
    assert_eq!(at_top.velocity[1], 0.0, "zeroed vy at MAX_Y: {at_top:?}");
    let clamped_top = MorkPosition::default().to(&at_top.position)[1];
    assert!((f64::from(clamped_top) - top_y).abs() < 1e-4, "clamped to MAX_Y - height: {clamped_top} vs {top_y}");

    // Clamp at MIN_Y and zero velocity[1].
    let bottom_y = f64::from(MIN_Y) * f64::from(VOXEL_METRES);
    let near_bottom = ActorState {
        position: MorkPosition::at_metres([1.0, bottom_y + 0.05, 1.0]).expect("near bottom"),
        velocity: [0.0, -10.0, 0.0],
        mode: MorkMovementMode::FlyThrough,
        ..ActorState::default()
    };
    let at_bottom =
        step_actor(&mut cells, &reach, &near_bottom, MoveInput { descend: true, ..MoveInput::neutral() }, &rec).state;
    assert_eq!(at_bottom.velocity[1], 0.0, "zeroed vy at MIN_Y: {at_bottom:?}");
    let clamped_bottom = MorkPosition::default().to(&at_bottom.position)[1];
    assert!((f64::from(clamped_bottom) - bottom_y).abs() < 1e-4, "clamped to MIN_Y: {clamped_bottom} vs {bottom_y}");
    assert!(rec.chunks.borrow().is_empty(), "clamping reads no chunks");

    // A kind with no fly_through part (`zombie_1`) in `FlyThrough` walks and falls instead of passing through.
    let zombie = kind("zombie_1");
    let z_reach = walks_on_facets("zombie_1", &zombie, 30, LIMIT).expect("zombie");
    let open = PlainWorld::new(ground_of([-1; 3], [2; 3], |[_, y, _]| -y));
    let mut z =
        ActorState { position: position([1.0, 2.0, 1.0]), mode: MorkMovementMode::FlyThrough, ..ActorState::default() };
    for _ in 0..35 {
        z = step_actor(&mut cells, &z_reach, &z, MoveInput::neutral(), &open).state;
    }
    assert!(z.grounded && metres(&z)[1].abs() < 1e-3, "non-noclip kind falls to ground: {z:?}");
}

/// Nothing is read outside the declared reach across mode changes (`Walk <-> Fly <-> FlyThrough <-> Climb`), and
/// `flight` and `fly_through` speeds at `least_speed(1000)` move on every axis and diagonal while 1 unit/tick is refused.
#[test]
fn reach_over_mode_changes_and_least_flight_speeds() {
    let base = player();
    let reach = walks_on_facets("player", &base, 30, LIMIT).expect("player");
    let mut world = PlainWorld::new(ground_of([-2; 3], [3; 3], |[x, y, z]| 1.0 + 0.3 * x - 0.2 * z - y));
    world.ladders.push(([0, 1, 1], facing(0)));
    world.ladders.push(([0, 2, 1], facing(0)));
    world.ladders.push(([0, 3, 1], facing(0)));

    let mut cells = Box::new(Cells::new(LIMIT));
    let fast_velocities = [[20.0, 12.0, -20.0], [-25.0, -50.0, 25.0], [30.0, 20.0, 30.0], [0.0, -60.0, 0.0]];
    for chunk in [[0, 0, 0], [-1, -1, -1]] {
        for velocity in fast_velocities {
            let pos = MorkPosition { chunk, offset: [0.25, 3.0, 0.2] };
            let transitions = [
                (MorkMovementMode::FlyThrough, MorkMovementMode::Fly),
                (MorkMovementMode::Fly, MorkMovementMode::Walk),
                (MorkMovementMode::Walk, MorkMovementMode::Fly),
                (MorkMovementMode::Fly, MorkMovementMode::Climb),
                (MorkMovementMode::Climb, MorkMovementMode::Fly),
            ];
            for (from_mode, to_mode) in transitions {
                let rec = RecordingWorld {
                    inner: &world,
                    chunks: RefCell::new(Vec::new()),
                    ladders: RefCell::new(Vec::new()),
                };
                let state = ActorState {
                    position: pos,
                    velocity,
                    mode: from_mode,
                    ladder: (from_mode == MorkMovementMode::Climb).then(|| facing(0)),
                    ..ActorState::default()
                };
                let after = step_actor(
                    &mut cells,
                    &reach,
                    &state,
                    MoveInput { forward: 127, jump: true, ..MoveInput::neutral() },
                    &rec,
                )
                .state;
                let switched = ActorState {
                    mode: to_mode,
                    ladder: (to_mode == MorkMovementMode::Climb).then(|| facing(0)),
                    ..after
                };
                let _ = step_actor(
                    &mut cells,
                    &reach,
                    &switched,
                    MoveInput {
                        forward: 127,
                        descend: true,
                        action: Action::Grab,
                        grabbing: true,
                        ..MoveInput::neutral()
                    },
                    &rec,
                );
                assert_eq!(cells.outside(), 0, "mode change {from_mode:?}->{to_mode:?} read outside reach");
                for ch in rec.chunks.borrow().iter() {
                    let base_chunk = switched.position.chunk;
                    for (a, c) in [ch.x, ch.y, ch.z].into_iter().enumerate() {
                        assert!(
                            (c - chunk[a]).abs() <= STEP_REACH_CHUNKS || (c - base_chunk[a]).abs() <= STEP_REACH_CHUNKS,
                            "chunk {ch:?} past held on {from_mode:?}->{to_mode:?}"
                        );
                    }
                }
            }
        }
    }

    // Least speeds for flight and fly_through at 1,000 Hz (DESIGN.md section 12 step 5 row 2).
    let hz = 1000;
    let least = least_speed(hz);
    let one_unit = hz as f32 / METRE as f32;
    let slow_flight = MorkFlight { speed: one_unit, climb_speed: least, ..base.flight };
    assert!(walks_on_facets("slow_fly", &MorkHabitus { flight: slow_flight, ..base }, hz, LIMIT).is_err());
    let slow_climb = MorkFlight { speed: least, climb_speed: one_unit, ..base.flight };
    assert!(walks_on_facets("slow_fly_up", &MorkHabitus { flight: slow_climb, ..base }, hz, LIMIT).is_err());
    let slow_nc = MorkFlight { speed: one_unit, climb_speed: least, ..base.fly_through };
    assert!(walks_on_facets("slow_noclip", &MorkHabitus { fly_through: slow_nc, ..base }, hz, LIMIT).is_err());

    let least_flight = MorkFlight { able: 1, speed: least, climb_speed: least, acceleration: 1000.0 };
    let slow_kind = MorkHabitus { flight: least_flight, fly_through: least_flight, ..base };
    let slow_reach = walks_on_facets("least_flier", &slow_kind, hz, LIMIT).expect("least_speed flight accepted");
    let open = PlainWorld::new(ground_of([-1; 3], [2; 3], |[_, y, _]| -10.0 - y));

    for mode in [MorkMovementMode::Fly, MorkMovementMode::FlyThrough] {
        // 45° diagonal (yaw = 8192 = 45°): each axis gets 0.707 of least_speed, which is >= 1 unit/tick!
        let mut s = ActorState { position: position([1.0, 2.0, 1.0]), mode, ..ActorState::default() };
        let diag_up = MoveInput { forward: 127, yaw: 8_192, jump: true, ..MoveInput::neutral() };
        let start_m = metres(&s);
        for _ in 0..10 {
            s = step_actor(&mut cells, &slow_reach, &s, diag_up, &open).state;
        }
        let end_m = metres(&s);
        assert!(end_m[0] > start_m[0] && end_m[2] > start_m[2], "{mode:?} diagonal stalled: {start_m:?} -> {end_m:?}");
        assert!(end_m[1] > start_m[1], "{mode:?} upward stalled: {start_m:?} -> {end_m:?}");
    }
}
