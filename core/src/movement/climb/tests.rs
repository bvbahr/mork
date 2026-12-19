//! Climbing, in the one step: what takes hold of a ladder, how a body is held and moves along its run, and every way
//! it lets go.

use std::ops::RangeInclusive;

use super::super::tests::{DT, FLOOR_Y, Scene, floor, habitus, metres, standing_at};
use super::*;
use crate::actors::position::MorkPosition;
use crate::movement::{MAX_PITCH, overlaps_solid, step};
use crate::world::block::MORK_SHAPE_LADDER_FIRST;

mod replayed;
use replayed::{Course, Replayed, replayed};

/// The first row of voxels above the floor, whose top is at `FLOOR_Y`.
const BASE_ROW: i32 = 8;

/// A floor with the runs of ladder voxels, each with the facing it was made with.
pub(super) struct Rig {
    scene: Scene,
    ladders: Vec<([i32; 3], Facing)>,
}

impl Solids for Rig {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        self.scene.solid(voxel)
    }
}

impl Ladders for Rig {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.ladders.iter().find(|(at, _)| *at == voxel).map(|&(_, facing)| facing)
    }
}

fn facing(quarter_turns: u8) -> Facing {
    Facing::of_shape(MORK_SHAPE_LADDER_FIRST + quarter_turns).expect("a ladder facing")
}

/// The yaw that looks the way a ladder of `facing` faces, toward its wall.
fn yaw_of(facing_turns: u8) -> u16 {
    u16::from(facing_turns) * 16_384
}

/// Where voxel `layer` starts, in metres.
fn at(layer: i32) -> f32 {
    layer_start(layer)
}

impl Rig {
    /// A single-width run of `rows` in the voxel column `column` (x, z) facing `turns` quarter turns from +z, with
    /// the wall it is on behind it, four voxels deep and as high as the run: a roof that a climber can walk off onto.
    fn shaft(turns: u8, column: [i32; 2], rows: RangeInclusive<i32>) -> Self {
        let (axis, positive) = facing(turns).direction();
        let sign = if positive { 1 } else { -1 };
        let [x, z] = column;
        let mut scene = floor();
        // The wall's voxels: from the one behind the run, three deep away from it.
        let behind = if axis == Z { z + sign } else { x + sign };
        let depth = (behind.min(behind + 3 * sign), behind.max(behind + 3 * sign));
        let (mut low, mut high) = ([x - 4, BASE_ROW, z - 4], [x + 4, *rows.end(), z + 4]);
        (low[axis], high[axis]) = depth;
        let wall = (low, high);
        scene.solid.push(wall);
        let ladders = rows.map(|row| ([x, row, z], facing(turns))).collect();
        Self { scene, ladders }
    }

    /// The run with `rows` taken out of it.
    fn without(mut self, rows: &[i32]) -> Self {
        self.ladders.retain(|([_, row, _], _)| !rows.contains(row));
        self
    }
}

/// Metres a body is from the panel of the run in `column`, facing `turns`, standing at `back` away from it: its
/// middle, as the hold line is `radius` from it.
fn near(turns: u8, column: [i32; 2], back: f32) -> (f32, f32) {
    let (axis, positive) = facing(turns).direction();
    let (x, z) = (at(column[0]) + 0.25, at(column[1]) + 0.25);
    let panel = at(column[usize::from(axis == Z)] + i32::from(positive));
    let along = if positive { panel - back } else { panel + back };
    if axis == Z { (x, along) } else { (along, z) }
}

const COLUMN: [i32; 2] = [8, 8];

/// How far below level the eyes look to see a panel a body's own height under them, from close by.
const LOOKING_DOWN: i16 = 14_000;

const GRAB: fn(u16) -> MoveInput =
    |yaw| MoveInput { action: Action::Grab, grabbing: true, yaw, ..MoveInput::neutral() };

fn up(yaw: u16) -> MoveInput {
    MoveInput { forward: 127, yaw, ..MoveInput::neutral() }
}

fn down(yaw: u16) -> MoveInput {
    MoveInput { forward: -127, yaw, ..MoveInput::neutral() }
}

/// A body of the test player on the floor, `back` metres from the panel of the run in `COLUMN`.
fn stood_before(turns: u8, back: f32) -> ActorState {
    let (x, z) = near(turns, COLUMN, back);
    standing_at(x, z)
}

fn tick(rig: &Rig, state: ActorState, input: MoveInput) -> ActorState {
    step(&habitus(), DT, &state, input, rig)
}

fn ticks(rig: &Rig, mut state: ActorState, input: MoveInput, count: u32) -> ActorState {
    for _ in 0..count {
        state = tick(rig, state, input);
    }
    state
}

/// A body that took hold of the run with its first tick, standing `back` before it.
fn attached(rig: &Rig, turns: u8, back: f32) -> ActorState {
    let state = tick(rig, stood_before(turns, back), GRAB(yaw_of(turns)));
    assert_eq!(state.mode, MorkMovementMode::Climb, "it took hold");
    state
}

fn tall(turns: u8) -> Rig {
    Rig::shaft(turns, COLUMN, BASE_ROW..=BASE_ROW + 11)
}

#[test]
fn a_grab_looking_at_a_panel_within_reach_takes_hold_in_every_facing() {
    for turns in 0..4 {
        let rig = tall(turns);
        let state = tick(&rig, stood_before(turns, 0.5), GRAB(yaw_of(turns)));
        assert_eq!(state.mode, MorkMovementMode::Climb, "facing {turns}");
        assert_eq!(state.ladder, Some(facing(turns)));
        assert!(!state.grab_pending && !state.grounded);
    }
}

#[test]
fn a_grab_that_looks_away_or_grazes_a_side_or_is_too_far_finds_nothing_and_waits_for_a_ladder() {
    let rig = tall(0);
    let before = stood_before(0, 0.5);
    let turned = tick(&rig, before, GRAB(32_768));
    let grazing = tick(&rig, ActorState { position: moved(before, [0.3, 0.0, 0.0]), ..before }, GRAB(0));
    let far = tick(&rig, stood_before(0, 1.5), GRAB(0));
    let wide = tick(&rig, stood_before(0, 0.5), MoveInput { pitch: MAX_PITCH, ..GRAB(0) });
    for (what, state) in [("away", turned), ("the side", grazing), ("far", far), ("up at the sky", wide)] {
        assert_eq!(state.mode, MorkMovementMode::Walk, "{what}");
        assert!(state.grab_pending, "{what}: it waits");
    }
}

#[test]
fn a_ray_that_enters_and_leaves_a_panel_s_voxel_through_its_sides_crosses_no_panel() {
    // The voxel of `COLUMN` spans 4.0 to 4.5 m across and along. The ray goes from 3.7 m across and 3.9 m along to
    // 4.5 m across and 4.3 m along, in at its side face and out at the other, and meets the panel's plane only past
    // the voxel.
    let rig = tall(0);
    let yaw = 11_547;
    let state = tick(&rig, standing_at(3.7, 3.9), GRAB(yaw));
    assert!(state.mode == MorkMovementMode::Walk && state.grab_pending, "it crossed no panel");
}

#[test]
fn a_ray_that_starts_inside_the_ladder_voxel_crosses_its_panel_and_takes_hold() {
    let rig = tall(0);
    let (x, z) = near(0, COLUMN, 0.25);
    let state = tick(&rig, standing_at(x, z), GRAB(0));
    assert_eq!(state.mode, MorkMovementMode::Climb);
}

#[test]
fn a_pending_grab_takes_hold_when_a_ladder_comes_within_reach_and_ends_when_its_key_does() {
    let rig = tall(0);
    let press = GRAB(0);
    let key_down = MoveInput { action: Action::None, ..press };
    let mut state = tick(&rig, stood_before(0, 3.0), press);
    assert!(state.grab_pending);
    // Walking on while the key is held, then in reach: it takes hold with no new action.
    let walking = MoveInput { forward: 127, ..key_down };
    for _ in 0..60 {
        state = tick(&rig, state, walking);
        if state.mode == MorkMovementMode::Climb {
            break;
        }
    }
    assert_eq!(state.mode, MorkMovementMode::Climb, "the held key carried on");
    let released = tick(&rig, tick(&rig, stood_before(0, 3.0), press), MoveInput::neutral());
    assert!(!released.grab_pending, "the key let go");
    let near = ActorState { position: stood_before(0, 0.5).position, ..released };
    assert_eq!(tick(&rig, near, key_down).mode, MorkMovementMode::Walk, "so a later held key grabs nothing");
}

#[test]
fn a_grab_arrests_a_body_at_terminal_speed() {
    let rig = tall(0);
    let (x, z) = near(0, COLUMN, 0.4);
    let mut falling = standing_at(x, z);
    falling.position = falling.position.moved([0.0, 3.0, 0.0]).expect("a place");
    falling.grounded = false;
    let terminal = habitus().terminal_speed;
    for velocity in [[0.0, -terminal, 0.0], [0.0, 0.0, 30.0], [-9.0, -terminal / 2.0, 12.0]] {
        let state = tick(&rig, ActorState { velocity, ..falling }, GRAB(0));
        assert_eq!(state.mode, MorkMovementMode::Climb, "{velocity:?}");
        let [vx, vy, vz] = state.velocity;
        let part = habitus().climbing().copied().expect("a climber");
        assert!(vx.abs() <= part.speed + 1e-4 && vz.abs() <= part.speed + 1e-4 && vy.abs() <= part.climb_speed + 1e-4);
    }
}

#[test]
fn a_body_is_held_on_the_line_and_goes_up_and_down_at_the_content_speeds_whatever_the_camera_faces() {
    let rig = tall(0);
    let part = habitus().climbing().copied().expect("a climber");
    let mut state = attached(&rig, 0, 0.6);
    let mut top_speed: f32 = 0.0;
    for turned in [0, 20_000, 32_768, 50_000] {
        let before = metres(&state)[Y];
        for _ in 0..15 {
            state = tick(&rig, state, MoveInput { strafe: 90, ..up(turned) });
            top_speed = top_speed.max(state.velocity[Y]);
        }
        assert!(metres(&state)[Y] > before + 0.3, "forward climbs, facing {turned}");
        assert_eq!(state.mode, MorkMovementMode::Climb);
    }
    assert!(top_speed <= part.climb_speed + 1e-4 && top_speed > part.climb_speed - 0.05, "up at {top_speed}");
    let [x, _, z] = metres(&state);
    assert!((x - at(COLUMN[0]) - 0.25).abs() < 1e-3, "in the middle of the run across: {x}");
    assert!((z + habitus().radius - at(COLUMN[1] + 1)).abs() < 1e-3, "its wall-side face at the panel: {z}");
    let high = metres(&state)[Y];
    state = ticks(&rig, state, down(12_345), 20);
    assert!(metres(&state)[Y] < high - 0.5, "back descends, whatever the camera faces");
}

#[test]
fn climbing_up_to_the_top_ends_standing_on_it_and_walking_off_is_walking() {
    let rig = tall(0);
    let mut state = attached(&rig, 0, 0.6);
    let mut climbing_ticks = 0;
    while state.mode == MorkMovementMode::Climb {
        state = tick(&rig, state, up(0));
        climbing_ticks += 1;
        assert!(climbing_ticks < 600, "it reaches the top");
    }
    let roof = at(BASE_ROW + 12);
    assert!(
        state.grounded && state.ladder.is_none() && state.velocity.iter().all(|speed| speed.abs() < 1e-6),
        "standing: {state:?}"
    );
    assert!((metres(&state)[Y] - (roof + SKIN)).abs() < 1e-4, "on the run's top: {}", metres(&state)[Y]);
    // Then it walks on, over the roof, and stays up.
    let walked = ticks(&rig, state, up(0), 10);
    assert!(metres(&walked)[Z] > metres(&state)[Z] + 1.0 && walked.grounded);
    assert!((metres(&walked)[Y] - (roof + SKIN)).abs() < 1e-4);
}

#[test]
fn climbing_down_to_the_foot_ends_standing_on_the_floor() {
    let rig = tall(0);
    let mut state = attached(&rig, 0, 0.6);
    state = ticks(&rig, state, up(0), 40);
    while state.mode == MorkMovementMode::Climb {
        state = tick(&rig, state, down(0));
    }
    assert!(state.grounded && (metres(&state)[Y] - (FLOOR_Y + SKIN)).abs() < 1e-4, "{state:?}");
}

#[test]
fn a_press_and_a_jump_let_go_and_a_jump_pushes_away_from_the_wall() {
    for turns in 0..4 {
        let rig = tall(turns);
        let climbing = ticks(&rig, attached(&rig, turns, 0.6), up(yaw_of(turns)), 30);
        let dropped = tick(&rig, climbing, MoveInput { action: Action::LetGo, ..up(0) });
        assert_eq!(dropped.mode, MorkMovementMode::Walk);
        assert!(dropped.ladder.is_none() && !dropped.grab_pending);
        let hopped = tick(&rig, climbing, MoveInput { jump: true, ..up(0) });
        assert_eq!(hopped.mode, MorkMovementMode::Walk);
        let (axis, positive) = facing(turns).direction();
        let away = hopped.velocity[axis] * if positive { -1.0 } else { 1.0 };
        assert!((away - habitus().walk_speed).abs() < 1.0, "pushed off at {away} in facing {turns}");
        assert!(hopped.velocity[Y] > 0.0, "and up");
        assert!(away > 0.0 && metres(&hopped)[axis].is_finite());
    }
}

#[test]
fn a_press_lets_go_only_of_a_ladder_it_holds_and_ends_a_pending_grab() {
    let rig = tall(0);
    let waiting = tick(&rig, stood_before(0, 3.0), GRAB(0));
    assert!(waiting.grab_pending);
    let pressed = tick(&rig, waiting, MoveInput { action: Action::LetGo, grabbing: true, ..MoveInput::neutral() });
    assert!(!pressed.grab_pending && pressed.mode == MorkMovementMode::Walk);
}

#[test]
fn a_missing_rung_under_the_feet_lets_go_and_one_above_is_the_top_to_stand_on() {
    // A run with a rung missing: at row 12 the climber stands on the top of rung 11.
    let rig = tall(0).without(&[BASE_ROW + 4]);
    let mut state = attached(&rig, 0, 0.6);
    state = ticks(&rig, state, up(0), 5);
    let mut seen = Vec::new();
    for _ in 0..80 {
        state = tick(&rig, state, up(0));
        seen.push(state.mode);
        if state.mode != MorkMovementMode::Climb {
            break;
        }
    }
    assert_eq!(seen.last(), Some(&MorkMovementMode::Walk), "it does not climb through the gap");
    assert!(metres(&state)[Y] < at(BASE_ROW + 5) + 0.1, "stopped under the gap or on it: {}", metres(&state)[Y]);
}

#[test]
fn an_isolated_panel_is_a_run_of_one_and_holds_a_body_at_its_one_row() {
    let rig = Rig::shaft(0, COLUMN, BASE_ROW..=BASE_ROW);
    let (x, z) = near(0, COLUMN, 0.3);
    let state = tick(&rig, standing_at(x, z), MoveInput { pitch: -LOOKING_DOWN, ..GRAB(0) });
    assert_eq!(state.mode, MorkMovementMode::Climb, "it took hold");
    let still = ticks(&rig, state, MoveInput::neutral(), 30);
    assert_eq!(still.mode, MorkMovementMode::Climb, "held where it is");
    assert!((metres(&still)[Y] - (FLOOR_Y + SKIN)).abs() < 0.05);
}

#[test]
fn an_edit_at_the_feet_lets_go_of_a_body_that_has_nothing_to_hold() {
    let rig = tall(0);
    let state = ticks(&rig, attached(&rig, 0, 0.6), up(0), 30);
    let mut edited = tall(0);
    edited.ladders.clear();
    let fallen = tick(&edited, state, up(0));
    assert_eq!(fallen.mode, MorkMovementMode::Walk);
    assert!(fallen.ladder.is_none());
}

#[test]
fn a_run_across_a_chunk_edge_holds_as_one() {
    // The run's column is the last of chunk 0 in z: its panel is the chunk's far face.
    let column = [8, 15];
    let rig = Rig::shaft(0, column, BASE_ROW..=BASE_ROW + 11);
    let (x, z) = near(0, column, 0.6);
    let state = tick(&rig, standing_at(x, z), GRAB(0));
    assert_eq!(state.mode, MorkMovementMode::Climb);
    let climbed = ticks(&rig, state, up(0), 40);
    assert_eq!(climbed.mode, MorkMovementMode::Climb);
    assert!(metres(&climbed)[Y] > metres(&state)[Y] + 1.0);
}

#[test]
fn a_climb_crosses_a_chunk_boundary_in_height_as_one_run() {
    // The run's rows 8 to 19 span the voxel layer 16, which starts the next chunk up.
    let rig = tall(0);
    let mut state = attached(&rig, 0, 0.6);
    assert_eq!(state.position.chunk[Y], 0);
    for _ in 0..75 {
        state = tick(&rig, state, up(0));
        assert_eq!(state.mode, MorkMovementMode::Climb, "held across the boundary");
    }
    assert_eq!(state.position.chunk[Y], 1, "it is in the chunk above");
    let back = ticks(&rig, state, down(0), 40);
    assert_eq!((back.mode, back.position.chunk[Y]), (MorkMovementMode::Climb, 0), "and it comes back down");
}

#[test]
fn a_body_that_stands_on_a_runs_top_takes_hold_without_completing_and_climbs_down_later() {
    let rig = tall(0);
    // The run's top is the roof: stand on it, the feet a skin above the top row.
    let roof = at(BASE_ROW + 12);
    let (x, z) = near(0, COLUMN, 0.4);
    let on_top = ActorState {
        position: MorkPosition { chunk: [0; 3], offset: [x, 0.0, z] }.moved([0.0, roof + SKIN, 0.0]).expect("a place"),
        grounded: true,
        ..ActorState::default()
    };
    // Looking down at the rungs below: they are within the reach of the eyes' ray.
    let state = tick(&rig, on_top, MoveInput { pitch: -LOOKING_DOWN, ..GRAB(0) });
    assert_eq!(state.mode, MorkMovementMode::Climb, "it took hold of the run it stands on");
    let waiting = ticks(&rig, state, MoveInput::neutral(), 45);
    assert_eq!(waiting.mode, MorkMovementMode::Climb, "holding still does not complete the climb");
    let lowered = ticks(&rig, waiting, down(0), 20);
    assert!(metres(&lowered)[Y] < roof - 0.3 && lowered.mode == MorkMovementMode::Climb);
}

#[test]
fn a_run_with_nothing_beneath_its_bottom_holds_a_body_at_its_bottom() {
    // A run floating two voxels over the floor.
    let rig = Rig::shaft(0, COLUMN, BASE_ROW + 2..=BASE_ROW + 9);
    let (x, z) = near(0, COLUMN, 0.6);
    let start = ActorState {
        position: MorkPosition { chunk: [0; 3], offset: [x, 0.0, z] }
            .moved([0.0, at(BASE_ROW + 2) + SKIN, 0.0])
            .expect("a place"),
        ..ActorState::default()
    };
    let state = tick(&rig, start, GRAB(0));
    assert_eq!(state.mode, MorkMovementMode::Climb);
    let lowered = ticks(&rig, state, down(0), 60);
    assert_eq!(lowered.mode, MorkMovementMode::Climb, "it does not fall off the bottom");
    assert!((metres(&lowered)[Y] - (at(BASE_ROW + 2) + SKIN)).abs() < 1e-3);
}

#[test]
fn a_body_with_no_climbing_part_stays_walking() {
    let rig = tall(0);
    let walker = MorkHabitus { climbing: crate::content::MorkClimbing::default(), ..habitus() };
    let state = step(&walker, DT, &stood_before(0, 0.5), GRAB(0), &rig);
    assert_eq!(state.mode, MorkMovementMode::Walk);
    assert!(!state.grab_pending && state.ladder.is_none());
}

#[test]
fn a_mode_other_than_walking_takes_no_hold_and_keeps_no_pending_grab() {
    let rig = tall(0);
    let flier = ActorState { mode: MorkMovementMode::Fly, grab_pending: true, ..stood_before(0, 0.5) };
    let state = tick(&rig, flier, GRAB(0));
    assert_eq!(state.mode, MorkMovementMode::Fly);
    assert!(!state.grab_pending);
}

#[test]
fn climbing_is_the_same_step_again_and_again() {
    let rig = tall(0);
    let script = || ticks(&rig, tick(&rig, stood_before(0, 0.5), GRAB(0)), up(7), 70);
    assert_eq!(script(), script());
}

/// A body held on the hold line of the run in `COLUMN` facing +z, its feet at `y` metres.
fn held_at(y: f32) -> ActorState {
    let x = at(COLUMN[0]) + 0.25;
    let z = at(COLUMN[1] + 1) - habitus().radius;
    ActorState {
        position: MorkPosition::at_metres([x.into(), y.into(), z.into()]).expect("a place"),
        mode: MorkMovementMode::Climb,
        ladder: Some(facing(0)),
        ..ActorState::default()
    }
}

#[test]
fn a_body_that_takes_hold_from_the_edge_of_its_reach_near_the_top_is_pulled_to_the_run_before_it_stands() {
    // The feet a hair under the roof's top, in the top rung's row, and the box clear of the rung's footprint.
    let rig = tall(0);
    let roof = at(BASE_ROW + 12);
    let panel = at(COLUMN[1] + 1);
    let back = habitus().radius + 0.2 + 0.5 + 0.1;
    let (x, z) = (at(COLUMN[0]) + 0.25, panel - back);
    let falling = ActorState {
        position: MorkPosition::at_metres([x.into(), (roof - 0.03).into(), z.into()]).expect("a place"),
        ..ActorState::default()
    };
    let mut state = tick(&rig, falling, MoveInput { pitch: -11_800, ..GRAB(0) });
    assert_eq!(state.mode, MorkMovementMode::Climb, "it took hold at the edge of its reach");
    let line = panel - habitus().radius;
    let mut stood = None;
    for tick_count in 0..200 {
        state = tick(&rig, state, up(0));
        if state.mode == MorkMovementMode::Walk {
            stood = Some(tick_count);
            break;
        }
        assert!(!state.grounded, "never grounded while it still climbs");
    }
    assert!(stood.is_some_and(|ticks| ticks > 5), "it was held, and pulled, before it stood: {stood:?}");
    // It stands only where the run's top bears it: its wall-side face is over the top's footprint.
    assert!(state.grounded && metres(&state)[Z] + habitus().radius > panel - 0.5, "over the top: {:?}", metres(&state));
    assert!(metres(&state)[Z] < line, "short of the line, where the rest of it is still to come");
    assert!((metres(&state)[Y] - (roof + SKIN)).abs() < 1e-3);
}

#[test]
fn the_climb_ends_on_the_tick_a_replay_from_the_snapshot_ends_it_whichever_side_of_the_threshold() {
    // Where the top's limit is: a skin over the roof. The feet are swept through it in tenths of a snapshot's
    // quantum; the server steps its own state and a replay the snapshot's, which tells that state exactly.
    let rig = tall(0);
    let limit = at(BASE_ROW + 12) + SKIN;
    let quantum = OFFSET_QUANTUM_METRES;
    let (mut ended, mut climbed) = (0, 0);
    for tenth in -40..=10_i16 {
        let y = limit + f32::from(tenth) * quantum / 10.0;
        let server = tick(&rig, held_at(y), up(0));
        let replay = replayed(&rig, held_at(y), up(0));
        assert_eq!(
            (server.mode, server.grounded),
            (replay.mode, replay.grounded),
            "feet {tenth} tenths of a quantum from the limit"
        );
        if server.mode == MorkMovementMode::Walk {
            ended += 1;
        } else {
            climbed += 1;
        }
    }
    assert!(ended > 0 && climbed > 0, "both sides of the threshold were taken: {ended} ended, {climbed} climbed");
}

/// The top ends the climb within the float's error of its limit and no more: a body short of it by a fraction of a
/// quantum, as a snapshot's rounding would put it, climbs on.
#[test]
fn the_climb_ends_at_the_top_only_within_the_float_error_of_its_limit() {
    let rig = tall(0);
    let limit = at(BASE_ROW + 12) + SKIN;
    let ends = |short: f32| tick(&rig, held_at(limit - short), up(0)).mode == MorkMovementMode::Walk;
    assert!(ends(0.0) && ends(FLOAT_ERROR_METRES / 2.0), "at the limit, and within the float's error of it");
    assert!(!ends(OFFSET_QUANTUM_METRES / 2.0), "half a quantum short is short, whatever the wire's grid is");
}

/// The run below the feet is read only where they rest a skin above its face, to the float's error for a body whose
/// state is exact, and to half a quantum for an onlooker's, which is rounded.
#[test]
fn the_rung_below_the_feet_is_read_only_within_the_slack_of_a_skin_above_its_face() {
    let mut rig = Rig { scene: floor(), ladders: Vec::new() };
    let rung = [COLUMN[0], BASE_ROW - 1, COLUMN[1]];
    rig.ladders.push((rung, facing(0)));
    let habitus = habitus();
    let collider = Collider::of(&habitus, [0; 3], &rig);
    let (x, z) = near(0, COLUMN, 0.3);
    let reach = habitus.climbing().expect("climbs").reach;
    let grip = |above: f32, slack: f32| collider.grip([x, FLOOR_Y + above, z], reach, facing(0), slack).is_some();
    let beyond_float = SKIN + FLOAT_ERROR_METRES * 2.0;
    assert!(grip(SKIN, FLOAT_ERROR_METRES) && grip(SKIN + FLOAT_ERROR_METRES / 2.0, FLOAT_ERROR_METRES));
    assert!(!grip(beyond_float, FLOAT_ERROR_METRES), "a body above its resting skin is not on the rung below");
    assert!(grip(beyond_float, TOLD_ROUNDING_METRES), "and the onlooker's told one, within the rounding, is");
    assert!(!grip(SKIN + OFFSET_QUANTUM_METRES, TOLD_ROUNDING_METRES), "though only within it");
}

#[test]
fn a_climb_from_below_ends_on_the_tick_a_replay_from_each_tick_s_snapshot_ends_it() {
    let rig = tall(0);
    let mut state = attached(&rig, 0, 0.6);
    for _ in 0..200 {
        let server = tick(&rig, state, up(0));
        let replay = replayed(&rig, state, up(0));
        assert_eq!((server.mode, server.grounded), (replay.mode, replay.grounded), "from {:?}", metres(&state));
        state = server;
        if state.mode != MorkMovementMode::Climb {
            break;
        }
    }
    assert_eq!(state.mode, MorkMovementMode::Walk);
}

/// Two runs of one facing, a voxel apart across, both on the wall.
fn two_runs() -> Rig {
    let mut rig = Rig::shaft(0, COLUMN, BASE_ROW..=BASE_ROW + 11);
    rig.ladders.extend((BASE_ROW..=BASE_ROW + 11).map(|row| ([COLUMN[0] + 2, row, COLUMN[1]], facing(0))));
    rig
}

#[test]
fn a_grab_takes_hold_of_the_run_it_looks_at_and_never_of_the_other_one_beside_it() {
    let rig = two_runs();
    let (left, right) = (at(COLUMN[0]) + 0.25, at(COLUMN[0] + 2) + 0.25);
    let z = at(COLUMN[1] + 1) - 0.3 - 0.3;
    // Nearer the right run, looking across at the left one: nothing is taken, and the body is not pulled to the
    // right one either.
    let toward_left = 56_926;
    let refused = tick(&rig, standing_at(left + 0.65, z), GRAB(toward_left));
    assert!(refused.mode == MorkMovementMode::Walk && refused.grab_pending, "it waits");
    // At the left run, looking at it, it takes hold of it and is pulled there, whatever is beside it.
    let mut state = tick(&rig, standing_at(left + 0.2, z), GRAB(0));
    assert_eq!(state.mode, MorkMovementMode::Climb);
    state = ticks(&rig, state, up(0), 40);
    assert!((metres(&state)[X] - left).abs() < 1e-3, "pulled onto the left run: {}", metres(&state)[X]);
    let mut state = tick(&rig, standing_at(right - 0.2, z), GRAB(0));
    state = ticks(&rig, state, up(0), 40);
    assert!((metres(&state)[X] - right).abs() < 1e-3, "and the right one when that is the one looked at");
}

#[test]
fn a_climber_whose_run_is_edited_away_lets_go_and_is_not_pulled_onto_the_run_beside_it() {
    let rig = two_runs();
    let (left, z) = (at(COLUMN[0]) + 0.25, at(COLUMN[1] + 1) - 0.3 - 0.3);
    let climbing = ticks(&rig, tick(&rig, standing_at(left + 0.2, z), GRAB(0)), up(0), 40);
    assert_eq!(climbing.mode, MorkMovementMode::Climb);
    let mut edited = two_runs();
    edited.ladders.retain(|([x, _, _], _)| *x != COLUMN[0]);
    let after = tick(&edited, climbing, up(0));
    assert_eq!(after.mode, MorkMovementMode::Walk, "it lets go");
    assert!((metres(&after)[X] - metres(&climbing)[X]).abs() < 1e-3, "and stays where it was");
    let hopped = tick(&edited, climbing, MoveInput { jump: true, ..up(0) });
    assert!(hopped.mode == MorkMovementMode::Walk && hopped.velocity[Y] <= 0.0, "nor does a jump take its neighbour's");
    // One row of the held run removed under it is a smaller edit: the run is still the one it holds.
    let notched = Rig::shaft(0, COLUMN, BASE_ROW..=BASE_ROW + 11);
    let still = tick(&notched, climbing, up(0));
    assert_eq!(still.mode, MorkMovementMode::Climb);
}

#[test]
fn a_climber_edited_off_its_run_during_the_pull_lets_go_unless_it_moves_toward_another_run_s_line() {
    let rig = two_runs();
    let (left, right, z) = (at(COLUMN[0]) + 0.25, at(COLUMN[0] + 2) + 0.25, at(COLUMN[1] + 1) - 0.6);
    // Between the runs and nearer the left one, looking at it: it takes hold, and is pulled toward the left.
    let pulled = tick(&rig, tick(&rig, standing_at(left + 0.35, z), GRAB(61_400)), up(0));
    assert_eq!(pulled.mode, MorkMovementMode::Climb);
    assert!(pulled.velocity[X] < 0.0, "toward the left run: {:?}", pulled.velocity);
    let mut edited = two_runs();
    edited.ladders.retain(|([x, _, _], _)| *x != COLUMN[0]);
    let after = tick(&edited, pulled, up(0));
    assert_eq!(after.mode, MorkMovementMode::Walk, "it does not turn to the right run, which is the other way");
    assert!(after.velocity[X] <= 0.0 && metres(&after)[X] < right);
    // The same pull, in the world as it was, goes on.
    assert_eq!(tick(&rig, pulled, up(0)).mode, MorkMovementMode::Climb);
}

#[test]
fn a_run_that_changes_width_along_its_length_holds_a_climber_centred_on_it_through_the_change() {
    // Three rungs wide at the foot, one wide above; and one wide at the foot, two wide above.
    for (below, above) in [(1..=3, 1..=1), (1..=1, 0..=1)] {
        let mut rig = Rig::shaft(0, COLUMN, BASE_ROW..=BASE_ROW + 11);
        rig.ladders.clear();
        for (rows, across) in [(BASE_ROW..=BASE_ROW + 5, below), (BASE_ROW + 6..=BASE_ROW + 11, above)] {
            for row in rows {
                rig.ladders
                    .extend(across.clone().map(|beside: i32| ([COLUMN[0] + beside - 1, row, COLUMN[1]], facing(0))));
            }
        }
        let mut state = attached(&rig, 0, 0.6);
        let mut rows_seen = std::collections::BTreeSet::new();
        for _ in 0..75 {
            state = tick(&rig, state, up(0));
            assert_eq!(state.mode, MorkMovementMode::Climb, "held at {:?}", metres(&state));
            rows_seen.insert(floor_layer(metres(&state)[Y]));
        }
        assert!(rows_seen.contains(&(BASE_ROW + 7)), "it went on past the change: {rows_seen:?}");
    }
}

#[test]
fn a_climber_that_reaches_the_roof_with_forward_and_jump_held_walks_off_and_does_not_hop_back_down_the_shaft() {
    let rig = tall(0);
    let limit = at(BASE_ROW + 12) + SKIN;
    let mut state = attached(&rig, 0, 0.6);
    while metres(&state)[Y] < limit - 1e-4 {
        state = tick(&rig, state, up(0));
        assert_eq!(state.mode, MorkMovementMode::Climb);
    }
    let walked = tick(&rig, state, MoveInput { jump: true, ..up(0) });
    assert!(walked.mode == MorkMovementMode::Walk && walked.grounded, "standing on the roof: {walked:?}");
    assert!(
        walked.velocity[Y].abs() < 1e-6 && walked.velocity[Z].abs() < 1e-6,
        "with no impulse: {:?}",
        walked.velocity
    );
    // Held on, the jump is the ground's: a hop over the roof, which comes down on it.
    let on = ticks(&rig, walked, MoveInput { jump: true, ..MoveInput::neutral() }, 60);
    assert!(on.grounded && (metres(&on)[Y] - (at(BASE_ROW + 12) + SKIN)).abs() < 1e-3, "{:?}", metres(&on));
}

#[test]
fn a_climber_pressing_back_over_a_ledge_stands_on_it_and_does_not_hang_there_in_climb() {
    // A ledge in front of the run, four rows above the floor, under a climber who is held higher on it.
    let mut rig = tall(0);
    rig.scene.solid.push(([COLUMN[0] - 1, BASE_ROW + 4, COLUMN[1] - 1], [COLUMN[0] + 1, BASE_ROW + 4, COLUMN[1] - 1]));
    let mut state = held_at(at(BASE_ROW + 8) + SKIN);
    for _ in 0..90 {
        state = tick(&rig, state, down(0));
        if state.mode == MorkMovementMode::Walk {
            break;
        }
    }
    assert!(state.mode == MorkMovementMode::Walk && state.grounded, "{state:?}");
    assert!((metres(&state)[Y] - (at(BASE_ROW + 5) + SKIN)).abs() < 1e-3, "on the ledge: {}", metres(&state)[Y]);
}

#[test]
fn a_jump_from_a_ladder_that_is_gone_is_a_plain_let_go_in_the_step_and_in_a_replay_of_it() {
    let rig = tall(0);
    let mut gone = tall(0);
    gone.ladders.clear();
    let climbing = ticks(&rig, attached(&rig, 0, 0.6), up(0), 20);
    let jump = MoveInput { jump: true, ..up(0) };
    let hop = tick(&rig, climbing, jump);
    let dropped = tick(&gone, climbing, jump);
    assert!(hop.velocity[Y] > 0.0 && hop.velocity[Z] < 0.0, "the ladder gives its impulse: {:?}", hop.velocity);
    assert_eq!(dropped.mode, MorkMovementMode::Walk);
    assert!(
        dropped.velocity[Y] <= 0.0 && dropped.velocity[Z] == 0.0,
        "the gone one gives none: {:?}",
        dropped.velocity
    );
    assert_eq!(replayed(&gone, climbing, jump).mode, MorkMovementMode::Walk, "from the snapshot too");
}

/// The state with its position moved by `by`.
fn moved(state: ActorState, by: [f32; 3]) -> MorkPosition {
    state.position.moved(by).expect("a place")
}

/// The base set's generated world in the columns of one building, and ground flat at the level of its floor around it.
struct Generated {
    table: crate::world::block::MorkBlockTable,
    worldgen: crate::world::worldgen::MorkWorldgen,
    seed: u64,
    building: crate::world::worldgen::Building,
}

impl Solids for Generated {
    fn solid(&self, [x, y, z]: [i32; 3]) -> bool {
        if self.building.contains_column(x, z) {
            let at = crate::world::coords::VoxelPos::new(x, y, z);
            self.table.solid(crate::world::worldgen::block_at(&self.worldgen, self.seed, at))
        } else {
            y <= self.building.base
        }
    }
}

impl Ladders for Generated {
    fn ladder(&self, [x, y, z]: [i32; 3]) -> Option<Facing> {
        if !self.building.contains_column(x, z) {
            return None;
        }
        let at = crate::world::coords::VoxelPos::new(x, y, z);
        self.table.ladder(crate::world::worldgen::block_at(&self.worldgen, self.seed, at))
    }
}

impl Generated {
    /// The first building with `storeys` storeys that the base set's plots have.
    fn with_storeys(storeys: i32) -> Self {
        use crate::content::tests_support::{base_blocks, base_shared};
        let worldgen = base_shared().worldgen();
        let (seed, building) = (1..200)
            .flat_map(|seed| (-2..2).flat_map(move |pz| (-2..2).map(move |px| (seed, px, pz))))
            .find_map(|(seed, px, pz)| {
                crate::world::worldgen::plot_building(&worldgen, seed, px, pz)
                    .filter(|b| b.storeys == storeys)
                    .map(|b| (seed, b))
            })
            .expect("some seed has such a building");
        Self { table: base_blocks(), worldgen, seed, building }
    }

    /// The y of the top face of floor `k`, the ground slab being 0.
    fn floor_top(&self, floor: i32) -> f32 {
        at(self.building.base + floor * self.worldgen.shape.storey + 1)
    }
}

/// Which floor a hop lands on, if it lands: a body holding the run `feet` metres above the top of floor `floor`
/// jumps with forward held toward `yaw`, and the floor whose top it first stands on is told.
fn hop(world: &Generated, floor: i32, feet: f32, yaw: u16) -> Option<i32> {
    let habitus = crate::content::tests_support::base_habitus();
    let b = world.building;
    let x = f32::midpoint(at(b.max_x - 3), at(b.max_x - 1));
    let z = at(b.max_z - 1) - habitus.radius;
    let position =
        MorkPosition::at_metres([x.into(), (world.floor_top(floor) + feet + SKIN).into(), z.into()]).expect("a place");
    let mut state =
        ActorState { position, mode: MorkMovementMode::Climb, ladder: Some(facing(0)), ..ActorState::default() };
    let mut input = MoveInput { jump: true, forward: 127, yaw, ..MoveInput::neutral() };
    for _ in 0..120 {
        state = step(&habitus, DT, &state, input, world);
        input.jump = false;
        if state.grounded {
            let y = MorkPosition::default().to(&state.position)[Y];
            return (0..=b.storeys).find(|&f| (y - (world.floor_top(f) + SKIN)).abs() < 1e-3);
        }
    }
    None
}

/// The ways a body hops with forward held, by where the yaw looks: toward the wall (+z) and the building's +x side
/// or along that side, and toward -z, away from the wall, and -x. The window measured differs between the two groups.
const LOOKING_TOWARD_PLUS: [u16; 3] = [0, 8_192, 16_384];
const LOOKING_TOWARD_MINUS: [u16; 3] = [32_768, 40_960, 49_152];

/// Whether a hop from `feet` metres over the top of `floor` lands on it.
fn lands(world: &Generated, floor: i32, feet: f32, yaw: u16) -> bool {
    hop(world, floor, feet, yaw) == Some(floor)
}

/// The window of a hop onto an intermediate floor, as the shared collider proves it in a generated building. The
/// samples bracket its ends and do not find them: looking toward +z or +x the hop lands from 0.43 m under the floor's
/// surface through 1.22 m over it, and misses at 0.50 m under and 1.29 m over; looking toward -z or -x it lands from
/// 1.18 m under through 2.77 m over, and misses at 1.25 m under and 2.84 m over. Below the window the hop falls back
/// down the shaft. Why the ends lie where they do is not established here.
#[test]
fn a_hop_off_a_run_lands_on_an_intermediate_floor_from_within_a_window_about_its_surface() {
    let world = Generated::with_storeys(3);
    // The yaws, and the heights over the surface that land and miss at each end of the window.
    let windows =
        [(LOOKING_TOWARD_PLUS, (-0.43, -0.50), (1.22, 1.29)), (LOOKING_TOWARD_MINUS, (-1.18, -1.25), (2.77, 2.84))];
    for floor in [1, 2] {
        for (yaws, (lands_from, misses_under), (lands_to, misses_over)) in windows {
            for yaw in yaws {
                let inside = |feet: f32| lands(&world, floor, feet, yaw);
                for feet in [lands_from, 0.0, lands_to] {
                    assert!(inside(feet), "floor {floor}, yaw {yaw}: from {feet} m it lands");
                }
                for feet in [misses_under, misses_over] {
                    assert!(!inside(feet), "floor {floor}, yaw {yaw}: from {feet} m it does not land on it");
                }
            }
        }
    }
}

#[test]
fn a_hop_at_the_top_of_the_roof_run_walks_off_onto_the_roof_whichever_way_it_looks() {
    let world = Generated::with_storeys(3);
    let roof = world.building.storeys;
    for yaw in LOOKING_TOWARD_PLUS.into_iter().chain(LOOKING_TOWARD_MINUS) {
        assert_eq!(hop(&world, roof, 0.0, yaw), Some(roof), "yaw {yaw}: forward and jump held at the top");
    }
}

#[test]
fn a_descent_at_a_hatch_whose_box_overlaps_the_slab_by_a_centimetre_stands_where_the_support_was_judged() {
    let world = Generated::with_storeys(3);
    let habitus = crate::content::tests_support::base_habitus();
    let b = world.building;
    // The box's edge a centimetre over the slab beside the shaft, its middle well out in the shaft.
    let x = at(b.max_x - 3) + habitus.radius - 0.01;
    let z = at(b.max_z - 1) - habitus.radius;
    let feet = world.floor_top(1) + SKIN;
    let position = MorkPosition::at_metres([x.into(), feet.into(), z.into()]).expect("a place");
    let state =
        ActorState { position, mode: MorkMovementMode::Climb, ladder: Some(facing(0)), ..ActorState::default() };
    let down = MoveInput { forward: -127, ..MoveInput::neutral() };
    let stood = step(&habitus, DT, &state, down, &world);
    assert!(stood.mode == MorkMovementMode::Walk && stood.grounded, "{stood:?}");
    assert_eq!(metres(&stood)[X], metres(&state)[X], "where it was judged to be borne, and not pulled off the slab");
}

#[test]
fn a_hop_from_under_a_floor_s_window_falls_back_down_the_shaft() {
    let world = Generated::with_storeys(3);
    for yaw in LOOKING_TOWARD_PLUS {
        let below = hop(&world, 2, -0.7, yaw);
        assert!(below.is_some_and(|floor| floor < 2), "yaw {yaw}: it lands below the floor it hopped at: {below:?}");
    }
}

#[test]
fn a_hop_from_a_little_under_the_roof_lands_on_it_and_from_well_under_it_does_not() {
    let world = Generated::with_storeys(3);
    let roof = world.building.storeys;
    for yaw in [0, 16_384, 32_768, 49_152] {
        for feet in [-1.2, -1.1, -0.8, -0.4, -0.1] {
            assert!(lands(&world, roof, feet, yaw), "yaw {yaw}: from {feet} m under the roof");
        }
        for feet in [-1.3, -1.5, -2.0] {
            assert!(!lands(&world, roof, feet, yaw), "yaw {yaw}: from {feet} m under the roof it falls short");
        }
    }
}

/// An onlooker reads the ladder a climber holds from the voxels about it (`movement::ladder_seen`): where runs of two
/// facings meet at a corner within its reach, the one facing nearer the way it looks; with no run in its reach, or
/// while it does not climb, none.
#[test]
fn an_onlooker_sees_a_climber_at_a_corner_on_the_run_it_looks_nearer_to() {
    let rows = BASE_ROW..=BASE_ROW + 11;
    let mut rig = tall(0);
    let side = facing(1);
    rig.ladders.extend(rows.clone().map(|row| ([COLUMN[0] + 1, row, COLUMN[1]], side)));
    let held = held_at(at(BASE_ROW + 4));
    let seen = |rig: &Rig, state: &ActorState| crate::movement::ladder_seen(&habitus(), state, rig);
    let quarter = yaw_of(1);
    for (yaw, expected) in [
        (0, facing(0)),
        (quarter / 2 - 1, facing(0)),
        (quarter / 2 + 1, side),
        (quarter, side),
        (yaw_of(2) - 1, side),
        (yaw_of(3), facing(0)),
        (u16::MAX, facing(0)),
    ] {
        assert_eq!(seen(&rig, &ActorState { yaw, ..held }), Some(expected), "looking at yaw {yaw}");
    }
    assert_eq!(seen(&tall(0), &ActorState { yaw: quarter, ..held }), Some(facing(0)), "one run is the one held");
    let bare = tall(0).without(&rows.collect::<Vec<_>>());
    assert_eq!(seen(&bare, &held), None, "no run in reach");
    assert_eq!(seen(&rig, &ActorState { mode: MorkMovementMode::Walk, ..held }), None, "not climbing");
    let walker = MorkHabitus { climbing: crate::content::MorkClimbing::default(), ..habitus() };
    assert_eq!(crate::movement::ladder_seen(&walker, &held, &rig), None, "a body that cannot climb");
}

/// A run four voxels wide about `COLUMN`, a body held on it off its middle line, climbing: the pull to the line
/// arrives on a tick that depends on the position to a fraction of a quantum, which the replay has too, as the
/// snapshot tells the body's exact offset.
#[test]
fn a_climber_pulled_to_the_line_agrees_with_a_replay_from_each_tick_s_snapshot_whatever_its_start() {
    let mut rig = Rig::shaft(0, COLUMN, BASE_ROW..=BASE_ROW + 11);
    rig.ladders.clear();
    for row in BASE_ROW..=BASE_ROW + 11 {
        rig.ladders.extend((-1..3).map(|beside| ([COLUMN[0] + beside, row, COLUMN[1]], facing(0))));
    }
    let world = Replayed::of(&rig);
    for start in 0..400_u16 {
        let mut state = held_at(FLOOR_Y + 0.5);
        let [_, y, z] = metres(&state);
        let x = at(COLUMN[0]) + 0.6 + f32::from(start) * 0.00031;
        state.position = MorkPosition::at_metres([x.into(), y.into(), z.into()]).expect("a place");
        let disagreed = Course::begin(habitus(), state).through(&world, &[up(0); 60]);
        assert_eq!(disagreed, None, "start {start}");
    }
}

/// A small deterministic stream of numbers, so that the starts and scripts of a sweep are the same on every host.
struct Dice(u32);

impl Dice {
    fn below(&mut self, count: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) % count
    }

    fn metres(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * f32::from(u16::try_from(self.below(1000)).expect("a thousandth")) / 1000.0
    }
}

/// What a script of the sweep holds for a stretch of ticks: the climb's every input and the ways it ends, looking at
/// the run's panel as a grab needs.
fn script_input(dice: &mut Dice, turns: u8) -> MoveInput {
    let yaw = yaw_of(turns);
    match dice.below(9) {
        0..=2 => up(yaw),
        3..=5 => down(yaw),
        6 => MoveInput { jump: true, ..up(yaw) },
        7 => MoveInput { action: Action::LetGo, ..up(yaw) },
        _ => MoveInput { grabbing: true, ..GRAB(yaw) },
    }
}

/// What a climb of the sweep went through, by the transitions of the state's mode that a replay has to repeat.
#[derive(Default, Debug)]
struct Transitions {
    grabs: u32,
    regrabs: u32,
    tops: u32,
    descents_ended: u32,
    releases: u32,
    jumps: u32,
}

/// Where the body of the sweep stands or hangs, `back` from the panel of the run and `across` along it from the
/// column's middle.
fn sweep_place(turns: u8, back: f32, across: f32) -> (f32, f32) {
    let (x, z) = near(turns, COLUMN, back);
    if facing(turns).direction().0 == Z { (x + across, z) } else { (x, z + across) }
}

/// The world and the start of the sweep's climb of `seed`: its facing, a run of some width with ledges beside it and
/// a ceiling over it, and a body about to take hold or held at some height, and the dice for its script.
fn sweep_climb(seed: u32) -> (Rig, u8, Dice, ActorState) {
    let mut dice = Dice(seed.wrapping_mul(2_654_435_761));
    let turns = u8::try_from(dice.below(4)).expect("a quarter turn");
    let (axis, _) = facing(turns).direction();
    let beside = |at: i32| if axis == Z { [COLUMN[0] + at, COLUMN[1]] } else { [COLUMN[0], COLUMN[1] + at] };
    let mut rig = Rig::shaft(turns, COLUMN, BASE_ROW..=BASE_ROW + 11);
    let width = if dice.below(2) == 0 { 0..2 } else { -1..3 };
    rig.ladders.clear();
    for row in BASE_ROW..=BASE_ROW + 11 {
        rig.ladders.extend(width.clone().map(|at| {
            let [x, z] = beside(at);
            ([x, row, z], facing(turns))
        }));
    }
    // Ledges at the run's side, at the climber's own depth, where a pull or a fall along the run may meet them.
    for _ in 0..dice.below(4) {
        let [x, z] = beside(if dice.below(2) == 0 { width.start - 1 } else { width.end });
        let row = BASE_ROW + i32::try_from(dice.below(12)).expect("a row");
        rig.scene.solid.push(([x, row, z], [x, row, z]));
    }
    // A ceiling over the run, as low as a body's head reaches while it climbs, where a told box may overlap on
    // the axis a move is not along.
    if dice.below(2) == 0 {
        let row = BASE_ROW + i32::try_from(dice.below(12)).expect("a row");
        let [x0, z0] = beside(width.start - 1);
        let [x1, z1] = beside(width.end);
        rig.scene.solid.push(([x0.min(x1), row + 3, z0.min(z1)], [x0.max(x1), row + 3, z0.max(z1)]));
    }
    let state = if dice.below(2) == 0 {
        let (x, z) = sweep_place(turns, dice.metres(0.4, 0.9), dice.metres(-0.5, 1.0));
        standing_at(x, z)
    } else {
        let (x, z) = sweep_place(turns, habitus().radius, dice.metres(-0.2, 1.2));
        let mut held = held_at(FLOOR_Y + dice.metres(0.0, 5.5));
        let y = f64::from(metres(&held)[Y]);
        held.position = MorkPosition::at_metres([x.into(), y, z.into()]).expect("a place");
        held.ladder = Some(facing(turns));
        held
    };
    (rig, turns, dice, state)
}

/// The whole climb, from a grab or from a hold at some height, over scripts of rising, descending, resting, jumping
/// and letting go and taking hold again, in every facing, on a run of two voxels' width and of four, with ledges
/// beside it, and a ceiling over it: the server's step and what the client's predictor shows, which replays from the
/// exact state the snapshot of the tick before tells, must come to the same state, to the bit, on every tick that is a
/// climb's.
#[test]
fn a_climb_is_shown_as_the_server_stepped_it_whatever_its_start_and_script() {
    let mut failures = Vec::new();
    let mut seen = Transitions::default();
    for seed in 0..800_u32 {
        let (rig, turns, mut dice, state) = sweep_climb(seed);
        let world = Replayed::of(&rig);
        let mut course = Course::begin(habitus(), state);
        let mut input = GRAB(yaw_of(turns));
        let mut ended = false;
        for tick_of in 0..400_u32 {
            if tick_of > 0 && tick_of % 12 == 0 {
                input = script_input(&mut dice, turns);
            }
            let state = course.server;
            let (server, replay) = course.next(&world, input);
            let held = [state.mode, server.mode, replay.mode].contains(&MorkMovementMode::Climb);
            // A body that walks on its own is stepped from where it is, which a replay of it is not: not a climb's.
            if held && server != replay {
                failures.push(format!(
                    "seed {seed} tick {tick_of} facing {turns} from {:?} {:?} v {:?} with {input:?}:\n  server {server:?}\n  replay {replay:?}",
                    state.mode,
                    metres(&state),
                    state.velocity
                ));
                break;
            }
            match (state.mode, server.mode) {
                (MorkMovementMode::Walk, MorkMovementMode::Climb) => {
                    seen.grabs += 1;
                    seen.regrabs += u32::from(ended);
                }
                (MorkMovementMode::Climb, MorkMovementMode::Walk) => {
                    ended = true;
                    match (input.action, input.jump, input.forward.signum()) {
                        (Action::LetGo, _, _) => seen.releases += 1,
                        (_, true, _) if server.velocity[Y] > 0.0 => seen.jumps += 1,
                        (_, _, 1) if server.grounded => seen.tops += 1,
                        (_, _, -1) if server.grounded => seen.descents_ended += 1,
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
    assert!(failures.is_empty(), "{} of 800 climbs disagree:\n{}", failures.len(), failures.join("\n"));
    let Transitions { grabs, regrabs, tops, descents_ended, releases, jumps } = seen;
    for (name, count) in [
        ("grabs", grabs),
        ("re-grabs", regrabs),
        ("tops", tops),
        ("descents ended", descents_ended),
        ("releases", releases),
        ("jumps", jumps),
    ] {
        assert!(count >= 20, "the sweep went through {count} {name}, of 20 at least: {seen:?}");
    }
}

/// A climber descending beside a ledge, pulled sideways onto the face of the ledge's collision on a tick that its
/// descent is stopped by: where the pull took it is where the ledge is judged, and the replay from the exact state
/// comes to the server's side of it.
#[test]
fn a_pull_that_carries_a_descent_onto_a_ledge_s_face_lands_the_replay_where_the_server_did() {
    let mut rig = tall(0);
    rig.scene.solid.push(([COLUMN[0] + 1, BASE_ROW + 2, COLUMN[1]], [COLUMN[0] + 1, BASE_ROW + 2, COLUMN[1]]));
    let mut state = held_at(5.53);
    let [_, y, z] = metres(&state);
    state.position = MorkPosition::at_metres([4.15098, y.into(), z.into()]).expect("a place");
    state.velocity = [1.5, -2.0, 0.0];
    let server = tick(&rig, state, down(0));
    let replay = replayed(&rig, state, down(0));
    assert_eq!(server, replay, "the descent stops on the ledge in both");
}
