//! The ladder's discontinuities, replayed from the snapshots the server encodes: each shows the player what the
//! shared step leaves it from the told state, the header's climb and the inputs sent, however the wire and the
//! replay cut the ticks.

use mork_core::movement::{Action, MoveInput};
use mork_core::protocol::HeldIntent;

use super::*;

/// The run's panel, in metres along z.
const PANEL: f32 = 4.5;
const FACING: Option<Facing> = Facing::of_shape(MORK_SHAPE_LADDER_FIRST);

/// A body on the floor `back` metres before the panel, as the wire tells it.
fn before(back: f32) -> ActorState {
    let position = MorkPosition { chunk: [0, 0, 0], offset: [4.25, 4.0, PANEL - back] };
    ActorState { position: told_position(&position), grounded: true, ..ActorState::default() }
}

/// A body held on the run with its feet `y` metres up, as the wire tells it: the mode, and the facing in the header.
fn held_at(scene: &Scene, y: f32) -> ActorState {
    let position = MorkPosition { chunk: [0, 0, 0], offset: [4.25, y, PANEL - scene.habitus.player().radius] };
    ActorState { position: told_position(&position), mode: MorkMovementMode::Climb, ..ActorState::default() }
}

fn climbing(header: ActorsHeader) -> ActorsHeader {
    ActorsHeader { ladder: FACING, ..header }
}

const UP: MoveInput = MoveInput { forward: 127, ..MoveInput::neutral() };
const DOWN: MoveInput = MoveInput { forward: -127, ..MoveInput::neutral() };

impl Scene {
    /// The pose shown for the word `header` with `told` and `inputs` sent for the ticks after it, one each, and the
    /// pose the step leaves from that word through those inputs.
    fn replays(&mut self, header: ActorsHeader, told: ActorState, inputs: &[MoveInput]) -> (ActorState, ActorState) {
        self.hears(header, told);
        let ticks = u64::try_from(inputs.len()).expect("few");
        for (seq, input) in (1..).zip(inputs) {
            self.walking.record(sent(seq, header.tick + u64::from(seq), *input));
        }
        assert_eq!(self.stamps(header.tick + ticks - 8), header.tick + ticks, "the schedule ends with the inputs");
        let shown = self.hears(header, told).pose;
        let from = ActorState {
            grab_pending: header.grab_pending,
            ladder: header.ladder.filter(|_| told.mode == MorkMovementMode::Climb),
            ..told
        };
        (shown, self.by_hand(from, inputs))
    }
}

/// A body held on the run off the grid the wire rounds to, in offset and in speed, as the server holds it, crosses the
/// wire as the server writes it and is replayed as the server steps it: to the bit, whatever the rounding of its
/// record would have made of the step.
#[test]
fn a_body_held_off_the_wires_grid_is_replayed_from_the_exact_state_the_header_carries() {
    let quantum = mork_core::protocol::OFFSET_QUANTUM_METRES;
    let mut rounded_differs = 0;
    for start in 0..60_u16 {
        let mut scene = Scene::new();
        let radius = scene.habitus.player().radius;
        let off = f32::from(start);
        let position = MorkPosition {
            chunk: [0, 0, 0],
            offset: [4.6 + off * 0.00071, 5.0 + off * 0.37 * quantum, PANEL - radius + 0.000_31],
        };
        let exact = ActorState {
            position,
            velocity: [0.003 * off, 1.9 + off * 0.0007, 0.0],
            mode: MorkMovementMode::Climb,
            ladder: FACING,
            ..ActorState::default()
        };
        let inputs = [UP, UP, UP, UP];
        let (shown, expected) = scene.replays(climbing(at(100, 0)), exact, &inputs);
        assert_eq!(shown, expected, "start {start}");
        assert_eq!(expected.mode, MorkMovementMode::Climb, "start {start}: it is climbing at the end, on the same run");
        // The same state with its position and its velocity as the record's grid tells them, and nothing else changed.
        let rounded = ActorState {
            position: told_position(&position),
            velocity: exact.velocity.map(|speed| (speed * 256.0).round() / 256.0),
            ..exact
        };
        assert_eq!((rounded.mode, rounded.ladder), (exact.mode, exact.ladder));
        rounded_differs += usize::from(scene.by_hand(rounded, &inputs) != expected);
    }
    assert!(rounded_differs > 0, "the sweep is one a rounded base would have failed");
}

#[test]
fn a_grab_takes_hold_or_waits_at_each_side_of_the_boundary_of_reach_and_face_as_the_step_does() {
    let (held, waiting) = (MorkMovementMode::Climb, MorkMovementMode::Walk);
    for (back, yaw, mode) in [(0.6, 0, held), (1.0, 0, held), (3.0, 0, waiting), (0.6, 32_768, waiting)] {
        let mut scene = Scene::new();
        let from = ActorState { yaw, ..before(back) };
        let grab = MoveInput { yaw, ..GRAB };
        let (shown, expected) = scene.replays(at(100, 0), from, &[grab, MoveInput { yaw, ..HELD }]);
        assert_eq!(shown, expected, "{back} m, facing {yaw}");
        assert_eq!(shown.mode, mode, "{back} m, facing {yaw}");
        assert_eq!(shown.grab_pending, mode == waiting, "it waits where it found nothing");
    }
}

#[test]
fn a_grab_held_on_with_its_key_going_stale_ends_its_wait_where_the_replay_goes_on_from_the_header() {
    let header = ActorsHeader {
        held: HeldIntent { grabbing: true, remaining_ticks: 2, ..HeldIntent::default() },
        grab_pending: true,
        ..at(100, 0)
    };
    let mut scene = Scene::new();
    scene.hears(at(100, 0), before(3.0));
    let (shown, expected) =
        scene.replays(header, before(3.0), &[HELD, HELD, MoveInput::neutral(), MoveInput::neutral()]);
    assert_eq!(shown, expected);
    assert!(!shown.grab_pending && shown.mode == MorkMovementMode::Walk, "the key let go, the wait with it");
}

#[test]
fn a_hold_then_a_tap_and_a_tap_then_a_hold_that_arrive_overdue_together_act_as_the_pilot_takes_them() {
    let from = before(0.6);
    // A hold that pushes on, to tell it from the key held on after a tap.
    let pushing = MoveInput { forward: 127, ..HELD };
    let shown_for = |inputs: &[MoveInput]| {
        let mut scene = Scene::new();
        scene.hears(at(100, 0), from);
        for (seq, input) in (1..).zip(inputs) {
            scene.walking.record(sent(seq, 99, *input));
        }
        scene.stamps(102 - 8);
        (scene.hears(at(100, 0), from).pose, scene)
    };
    // The hold is a plain input behind which the tap acts, so one tick takes both and the tap leaves the key held;
    // the tap that keeps its place leaves the hold behind it to the next tick.
    let (hold_then_tap, scene) = shown_for(&[pushing, GRAB]);
    assert_eq!(hold_then_tap, scene.by_hand(from, &[GRAB, HELD]));
    let (tap_then_hold, scene) = shown_for(&[GRAB, pushing]);
    assert_eq!(tap_then_hold, scene.by_hand(from, &[GRAB, pushing]));
    assert_ne!(hold_then_tap, tap_then_hold);
    assert_eq!(tap_then_hold.mode, MorkMovementMode::Climb);
}

#[test]
fn feet_on_a_chunk_the_client_does_not_hold_show_the_server_s_pose_and_the_replay_resumes_when_it_does() {
    let mut scene = Scene::new();
    let from = before(0.6);
    scene.hears(at(100, 0), from);
    scene.walking.record(sent(1, 101, GRAB));
    scene.stamps(93);
    scene.floor.unready = true;
    assert_eq!(scene.hears(at(100, 0), from).pose, from, "no pose is made over a floor not held");
    assert_eq!(scene.walking.prediction(None).counts.stalls, 1);
    scene.floor.unready = false;
    assert_eq!(scene.hears(at(100, 0), from).pose.mode, MorkMovementMode::Climb, "and the grab takes hold after it");
}

#[test]
fn a_predicted_placement_over_the_rung_held_lets_go_of_it_where_the_server_s_word_is_a_hold() {
    let mut scene = Scene::new();
    // A run of two rungs, its top at the body's feet, against the wall behind it.
    scene.floor.run = 8..10;
    scene.floor.walled = true;
    let from = held_at(&scene, 5.001);
    let header = climbing(at(100, 0));
    scene.hears(header, from);
    let look = Look::along([0.0, -1.0, 0.16]).expect("a look");
    let aim = scene.walking.aim(&scene.habitus, look, &from.position, &scene.floor).expect("aims at the wall");
    assert_eq!(aim.before, Some(VoxelPos::new(8, 9, 8)), "the line leaves the top rung's voxel to meet the wall");
    let build = Build::Place { at: VoxelPos::new(8, 9, 8), block: scene.stone, look: aim.look };
    scene.walking.record(Sent { seq: 1, stamp: 101, input: MoveInput::neutral(), build: Some(build) });
    scene.stamps(93);
    let over = scene.hears(header, from).pose;
    assert_eq!(scene.walking.prediction(None).builds.judged_landed, 1, "the placement is a legal one");
    assert_eq!(over.mode, MorkMovementMode::Walk, "a body held on the rung it stands over lets go of it: {over:?}");
}

#[test]
fn a_capture_at_the_top_and_at_a_bottom_standing_on_nothing_takes_hold_from_the_heights_the_wire_encodes() {
    // Standing on the roof the run ends under, looking down at it.
    let mut scene = Scene::new();
    scene.floor.walled = true;
    let on_top = ActorState {
        position: told_position(&MorkPosition { chunk: [0, 0, 0], offset: [4.25, 8.0, PANEL - 0.4] }),
        grounded: true,
        pitch: -14_000,
        ..ActorState::default()
    };
    let down = MoveInput { pitch: -14_000, ..GRAB };
    let (shown, expected) = scene.replays(at(100, 0), on_top, &[down, MoveInput { pitch: -14_000, ..HELD }]);
    assert_eq!((shown, shown.mode), (expected, MorkMovementMode::Climb), "taken hold of from the top");

    // A run two voxels over the floor, its bottom over nothing.
    let mut floating = Scene::new();
    floating.floor.run = 10..16;
    let at_the_bottom = ActorState {
        position: told_position(&MorkPosition { chunk: [0, 0, 0], offset: [4.25, 5.0, PANEL - 0.6] }),
        ..ActorState::default()
    };
    let (shown, expected) = floating.replays(at(100, 0), at_the_bottom, &[GRAB, DOWN, DOWN, DOWN, DOWN]);
    assert_eq!((shown, shown.mode), (expected, MorkMovementMode::Climb), "and held at the bottom, not dropped");
}

#[test]
fn a_climb_that_reaches_a_top_completes_to_walking_in_the_replay_on_the_tick_the_step_does() {
    let mut scene = Scene::new();
    scene.floor.walled = true;
    let from = held_at(&scene, 7.4);
    let inputs = [UP; 12];
    let (shown, expected) = scene.replays(climbing(at(100, 0)), from, &inputs);
    assert_eq!(shown, expected);
    assert!(shown.mode == MorkMovementMode::Walk && shown.grounded, "walked off the top onto the roof: {shown:?}");
}

/// A player before the ladder with a grab pending and one outstanding that carries a grab, which `leaves` then
/// puts elsewhere, as the client does on its own: the replay, taken well past the old grab's tick from the new
/// word, is the body standing as told, the grab never acting.
fn after_a_pending_grab_and_an_outstanding_one(leaves: impl FnOnce(&mut Scene)) {
    let waiting = ActorsHeader {
        grab_pending: true,
        held: HeldIntent { grabbing: true, remaining_ticks: 8, ..HeldIntent::default() },
        ..at(100, 0)
    };
    let from = before(0.6);
    let mut scene = Scene::new();
    scene.hears(waiting, from);
    scene.walking.record(sent(1, 101, GRAB));
    scene.stamps(95);
    assert_eq!(scene.hears(waiting, from).pose.mode, MorkMovementMode::Climb, "the old grab acts where it was sent");
    leaves(&mut scene);
    scene.hears(at(200, 0), from);
    let horizon = scene.stamps(205);
    let ticks = usize::try_from(horizon - 200).expect("a few ticks");
    assert!(ticks > 3, "the replay goes well past the old grab's tick: {ticks}");
    let shown = scene.hears(at(200, 0), from).pose;
    assert_eq!(shown, scene.by_hand(from, &vec![MoveInput::neutral(); ticks]), "the body stands as it is told");
    assert_eq!((shown.mode, shown.grab_pending), (MorkMovementMode::Walk, false));
}

#[test]
fn a_relocation_leaves_nothing_of_a_pending_grab_the_hold_or_what_was_sent_to_the_replay() {
    // The client's own answer to a placement: nothing but `restart`.
    after_a_pending_grab_and_an_outstanding_one(|scene| scene.walking.restart());
}

#[test]
fn a_rejoin_after_a_pending_grab_leaves_nothing_of_it_to_the_replay() {
    after_a_pending_grab_and_an_outstanding_one(|scene| {
        scene.walking.end_session();
        scene.walking.begin_session(8);
        scene.walking.begin_world(8, &MorkBlockTable::default());
        scene.walking.hear_kind(scene.kind);
    });
}

#[test]
fn a_pending_grab_whose_key_expires_attaches_nothing_when_the_hold_resumes_with_no_new_action() {
    // Out of reach, so that the wait is the grab's. No input refreshes or releases the key: it runs out by itself.
    let waiting = ActorsHeader {
        grab_pending: true,
        held: HeldIntent { grabbing: true, remaining_ticks: 1, ..HeldIntent::default() },
        ..at(100, 0)
    };
    let from = before(1.6);
    let pushing = MoveInput { forward: 127, ..HELD };
    let mut scene = Scene::new();
    scene.hears(waiting, from);
    scene.stamps(103 - 8);
    let expired = scene.hears(waiting, from).pose;
    assert_eq!(expired, scene.by_hand(from_pending(from), &[HELD, MoveInput::neutral(), MoveInput::neutral()]));
    assert!(!expired.grab_pending, "the key ran out and the wait with it");

    // The hold comes back at tick 104 with no action in it.
    scene.walking.record(sent(1, 104, pushing));
    scene.walking.record(sent(2, 105, pushing));
    scene.stamps(105 - 8);
    let resumed = scene.hears(waiting, from).pose;
    let inputs = [HELD, MoveInput::neutral(), MoveInput::neutral(), pushing, pushing];
    assert_eq!(resumed, scene.by_hand(from_pending(from), &inputs));
    assert!(
        resumed.mode == MorkMovementMode::Walk && !resumed.grab_pending,
        "a key held again is no grab: {resumed:?}"
    );
}

/// `from` waiting on a grab, as the header tells it.
fn from_pending(from: ActorState) -> ActorState {
    ActorState { grab_pending: true, ..from }
}

#[test]
fn a_grab_then_a_let_go_and_a_let_go_then_a_grab_that_arrive_overdue_each_act_once_and_in_order() {
    const LET_GO: MoveInput = MoveInput { action: Action::LetGo, ..MoveInput::neutral() };
    let from = before(0.6);
    let shown_for = |inputs: &[MoveInput]| {
        let mut scene = Scene::new();
        scene.hears(at(100, 0), from);
        for (seq, input) in (1..).zip(inputs) {
            scene.walking.record(sent(seq, 99, *input));
        }
        scene.stamps(102 - 8);
        (scene.hears(at(100, 0), from).pose, scene)
    };
    let (grabbed_and_left, scene) = shown_for(&[GRAB, LET_GO]);
    assert_eq!(grabbed_and_left, scene.by_hand(from, &[GRAB, LET_GO]));
    assert_eq!(grabbed_and_left.mode, MorkMovementMode::Walk, "the let-go came after the grab");
    let (left_and_grabbed, scene) = shown_for(&[LET_GO, GRAB]);
    assert_eq!(left_and_grabbed, scene.by_hand(from, &[LET_GO, GRAB]));
    assert_eq!(left_and_grabbed.mode, MorkMovementMode::Climb, "the grab came after the let-go");
}

#[test]
fn a_stall_over_a_neutral_input_and_over_a_pending_grab_is_told_apart_from_quiet_ticks() {
    let forward = MoveInput { forward: 127, ..MoveInput::neutral() };
    // The server's pilot holds forward for ticks to come; the input it stalled over let go of it.
    let walking_on =
        ActorsHeader { held: HeldIntent { forward: 127, remaining_ticks: 8, ..HeldIntent::default() }, ..at(100, 0) };
    let from = before(3.0);
    let shown_for = |header: ActorsHeader, from: ActorState, inputs: &[(u64, MoveInput)], ticks: u64| {
        let mut scene = Scene::new();
        scene.hears(header, from);
        for (seq, (stamp, input)) in (1..).zip(inputs) {
            scene.walking.record(sent(seq, *stamp, *input));
        }
        scene.stamps(100 + ticks - 8);
        (scene.hears(header, from).pose, scene)
    };
    let quiet = shown_for(walking_on, from, &[], 3);
    let stalled = shown_for(ActorsHeader { stalled_seq: 1, ..walking_on }, from, &[(100, MoveInput::neutral())], 3);
    assert_eq!(quiet.0, quiet.1.by_hand(from, &[forward; 3]));
    assert_eq!(stalled.0, stalled.1.by_hand(from, &[MoveInput::neutral(); 3]), "the folded neutral input applies");
    assert_ne!(quiet.0, stalled.0);

    // A pending grab whose key would go stale after one tick: the stalled grab's key level refreshes it.
    let pending = ActorsHeader {
        grab_pending: true,
        held: HeldIntent { grabbing: true, remaining_ticks: 1, ..HeldIntent::default() },
        ..at(100, 0)
    };
    let waiting = ActorState { grab_pending: true, ..from };
    let quiet = shown_for(pending, from, &[], 3);
    assert_eq!(quiet.0, quiet.1.by_hand(waiting, &[HELD, MoveInput::neutral(), MoveInput::neutral()]));
    assert!(!quiet.0.grab_pending, "quiet ticks let the wait go stale");
    let stalled = shown_for(ActorsHeader { stalled_seq: 1, ..pending }, from, &[(100, GRAB)], 3);
    assert_eq!(stalled.0, stalled.1.by_hand(waiting, &[HELD; 3]));
    assert!(stalled.0.grab_pending, "the stripped grab's key keeps the wait: {:?}", stalled.0);
}

#[test]
fn a_descent_from_the_top_after_a_wait_goes_down_the_run_as_the_step_does() {
    let mut scene = Scene::new();
    scene.floor.walled = true;
    let on_top = ActorState {
        position: told_position(&MorkPosition { chunk: [0, 0, 0], offset: [4.25, 8.0, PANEL - 0.4] }),
        grounded: true,
        pitch: -14_000,
        ..ActorState::default()
    };
    let looking = |input: MoveInput| MoveInput { pitch: -14_000, ..input };
    let mut inputs = vec![looking(GRAB)];
    inputs.extend([looking(MoveInput::neutral()); 10]);
    inputs.extend([looking(DOWN); 10]);
    let (shown, expected) = scene.replays(at(100, 0), on_top, &inputs);
    assert_eq!(shown, expected);
    assert_eq!(shown.mode, MorkMovementMode::Climb, "held through the wait and the descent");
    assert!(shown.position.offset[1] < 8.0 - 0.3, "it went down the run: {:?}", shown.position);
}
