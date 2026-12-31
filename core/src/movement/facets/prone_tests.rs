//! The stance on both grounds: what each wish does, what a change and a fall do to each other, how a body that lies
//! moves, and what it can't do.

use super::climb_tests::{WorldWithLadders, facing};
use super::questions::stepping_mode as faceted_mode;
use super::step::step_actor;
use super::walk_tests::{LIMIT, player, position, tan, under};
use super::{Cells, Mark, Reach};
use crate::content::{MorkFlight, MorkHabitus, MorkLying, MorkProne};
use crate::movement::tests::Scene;
use crate::movement::{Action, ActorState, MorkMovementMode, MoveInput, SKIN, eye_height, prone, step, stepping_mode};

use MorkMovementMode::{Climb, Fly, FlyThrough, GettingUp, LyingDown, Prone, Walk};

const HZ: u32 = 30;
const DT: f32 = 1.0 / 30.0;
/// The floor's top, in metres and voxels.
const FLOOR: f32 = 4.0;
const FLOOR_VOXELS: i32 = 8;
const LYING: [MorkMovementMode; 3] = [LyingDown, Prone, GettingUp];
const LYING_EYE: f32 = 0.29;
const CRAWL: MorkProne = MorkProne { able: 1, speed: 0.8, acceleration: 10.0, down_s: 0.5, up_s: 1.0 };
/// The ticks of the two changes at `HZ`.
const DOWN: u8 = 15;
const UP: u8 = 30;

fn crawler() -> MorkHabitus {
    MorkHabitus { lying: MorkLying { able: 1, eye_height: LYING_EYE }, prone: CRAWL, ..player() }
}

/// One world on blocks or on facets, with the same things built in it.
#[allow(clippy::large_enum_variant)] // two to a test
enum World {
    Blocks(Scene),
    Facets(WorldWithLadders, Box<Cells>),
}

/// What is built on the floor: solid voxels from `.0` up to and with `.1`.
type Built = ([i32; 3], [i32; 3]);

/// Both grounds: a floor with its top at 4 m, `built` on it, and a ladder facing +z in the voxel column `ladder`.
fn worlds(built: &[Built], ladder: Option<[i32; 2]>) -> [World; 2] {
    let mut scene = Scene { solid: vec![([-64, -64, -64], [64, FLOOR_VOXELS - 1, 64])], ladders: Vec::new() };
    let mut facets = WorldWithLadders::new(under(|_, _| f64::from(FLOOR_VOXELS)));
    for &(low, high) in built {
        scene.solid.push((low, high));
        facets.set_cubes(low, high.map(|v| v + 1), Some(Mark::Whole));
    }
    if let Some([x, z]) = ladder {
        let rows = FLOOR_VOXELS..=FLOOR_VOXELS + 7;
        scene.ladders.extend(rows.clone().map(|y| [x, y, z]));
        facets.add_run(x, z, rows, facing(0));
    }
    [World::Blocks(scene), World::Facets(facets, Box::new(Cells::new(LIMIT)))]
}

impl World {
    fn name(&self) -> &'static str {
        match self {
            Self::Blocks(_) => "blocks",
            Self::Facets(..) => "facets",
        }
    }

    fn step(&mut self, habitus: &MorkHabitus, state: ActorState, input: MoveInput) -> ActorState {
        match self {
            Self::Blocks(scene) => step(habitus, DT, &state, input, scene),
            Self::Facets(ground, cells) => {
                step_actor(cells, &Reach::of(habitus, HZ, LIMIT), &state, input, ground).state
            }
        }
    }

    fn mode(&mut self, habitus: &MorkHabitus, state: &ActorState, asked: MorkMovementMode) -> MorkMovementMode {
        match self {
            Self::Blocks(scene) => stepping_mode(habitus, state, asked, scene),
            Self::Facets(ground, cells) => faceted_mode(cells, habitus, state, asked, ground),
        }
    }

    fn run(&mut self, habitus: &MorkHabitus, mut state: ActorState, input: MoveInput, ticks: u32) -> ActorState {
        for _ in 0..ticks {
            state = self.step(habitus, state, input);
        }
        state
    }
}

fn standing(x: f32, z: f32) -> ActorState {
    ActorState { position: position([x, FLOOR + SKIN, z]), grounded: true, ..ActorState::default() }
}

fn in_mode(state: ActorState, mode: MorkMovementMode) -> ActorState {
    let changing = if mode.changes() { 5 } else { 0 };
    ActorState { mode, changing, ..state }
}

fn metres(state: &ActorState) -> [f32; 3] {
    position([0.0; 3]).to(&state.position)
}

fn wish(action: Action) -> MoveInput {
    MoveInput { action, ..MoveInput::neutral() }
}

fn forward() -> MoveInput {
    MoveInput { forward: 127, ..MoveInput::neutral() }
}

fn speed(state: &ActorState) -> f32 {
    state.velocity[0].hypot(state.velocity[2])
}

/// The mode and the ticks left.
fn stance_of(state: &ActorState) -> (MorkMovementMode, u8) {
    (state.mode, state.changing)
}

#[test]
fn each_change_counts_down_to_its_end_and_a_second_wish_turns_nothing_round() {
    let habitus = crawler();
    for mut world in worlds(&[], None) {
        let ground = world.name();
        let mut state = world.step(&habitus, standing(4.0, 4.0), wish(Action::LieDown));
        assert_eq!(stance_of(&state), (LyingDown, DOWN - 1), "{ground}: the wish, then a tick counted");
        state = world.step(&habitus, state, wish(Action::LieDown));
        assert_eq!(stance_of(&state), (LyingDown, DOWN - 2), "{ground}: said twice, it goes on");
        state = world.run(&habitus, state, MoveInput::neutral(), u32::from(DOWN) - 2);
        assert_eq!(stance_of(&state), (Prone, 0), "{ground}: at none the mode changes");
        state = world.step(&habitus, state, wish(Action::LieDown));
        assert_eq!(stance_of(&state), (Prone, 0), "{ground}");
        state = world.step(&habitus, state, wish(Action::GetUp));
        assert_eq!(stance_of(&state), (GettingUp, UP - 1), "{ground}");
        state = world.step(&habitus, state, wish(Action::GetUp));
        assert_eq!(stance_of(&state), (GettingUp, UP - 2), "{ground}");
        state = world.run(&habitus, state, MoveInput::neutral(), u32::from(UP) - 2);
        assert_eq!(stance_of(&state), (Walk, 0), "{ground}");
        state = world.step(&habitus, state, wish(Action::GetUp));
        assert_eq!(stance_of(&state), (Walk, 0), "{ground}: nothing to get up from");
    }
}

#[test]
fn lying_down_is_refused_off_the_ground_and_gives_up_a_waiting_grab() {
    let habitus = crawler();
    let waiting = ActorState { grab_pending: true, ..standing(4.0, 4.0) };
    let air = ActorState { grounded: false, ..waiting };
    let ladder = ActorState { mode: Climb, ladder: Some(facing(0)), grounded: false, ..waiting };
    let flying = |mode| ActorState { mode, grounded: false, ..waiting };
    for before in [air, ladder, flying(Fly), flying(FlyThrough)] {
        let (after, _) = prone::stance(&habitus, HZ, &before, wish(Action::LieDown));
        assert_eq!(stance_of(&after), (before.mode, 0), "{before:?}");
        assert!(!after.grab_pending, "{before:?}");
    }
    let rising_in_the_air = ActorState { grounded: false, ..in_mode(standing(4.0, 4.0), GettingUp) };
    let (after, _) = prone::stance(&habitus, HZ, &rising_in_the_air, wish(Action::LieDown));
    assert_eq!(stance_of(&after), (GettingUp, 4), "a getting up in the air is not turned round");
}

#[test]
fn in_the_three_modes_every_other_action_comes_out_as_it_went_in_and_no_jump() {
    let habitus = crawler();
    for mode in LYING {
        let state = in_mode(standing(4.0, 4.0), mode);
        for action in [Action::None, Action::Grab, Action::LetGo] {
            let input = MoveInput { jump: true, grabbing: true, ..wish(action) };
            let (_, out) = prone::stance(&habitus, HZ, &state, input);
            assert_eq!(out, MoveInput { jump: false, ..input }, "{mode:?}");
        }
        for action in [Action::LieDown, Action::GetUp] {
            let (_, out) = prone::stance(&habitus, HZ, &state, wish(action));
            assert_eq!(out.action, Action::None, "{mode:?} takes {action:?}");
        }
    }
}

#[test]
fn a_jump_and_a_grab_do_nothing_in_the_three_modes() {
    let habitus = crawler();
    let jump = MoveInput { jump: true, ..MoveInput::neutral() };
    let grab = MoveInput { action: Action::Grab, grabbing: true, ..MoveInput::neutral() };
    let wall: Built = ([4, FLOOR_VOXELS, 9], [12, FLOOR_VOXELS + 7, 12]);
    for mut world in worlds(&[wall], Some([8, 8])) {
        let ground = world.name();
        let before_it = standing(4.25, 4.1);
        assert_eq!(world.step(&habitus, before_it, grab).mode, Climb, "{ground}: the ladder is in reach");
        assert!(!world.step(&habitus, before_it, jump).grounded, "{ground}: and a standing one jumps");
        for mode in LYING {
            let lying = in_mode(before_it, mode);
            let jumped = world.step(&habitus, lying, jump);
            assert!(jumped.grounded && metres(&jumped)[1] < FLOOR + 0.01, "{ground} {mode:?}: {jumped:?}");
            let grabbed = world.step(&habitus, lying, grab);
            assert!(grabbed.mode.lies() && grabbed.ladder.is_none(), "{ground} {mode:?}: {grabbed:?}");
        }
    }
}

#[test]
fn a_fall_leaves_the_mode_and_a_change_runs_on_through_it() {
    let habitus = crawler();
    for mut world in worlds(&[], None) {
        let ground = world.name();
        let mut state = ActorState { position: position([4.0, FLOOR + 3.0, 4.0]), ..ActorState::default() };
        state = ActorState { mode: LyingDown, changing: DOWN, ..state };
        let mut modes = Vec::new();
        for _ in 0..40 {
            state = world.step(&habitus, state, MoveInput::neutral());
            modes.push(state.mode);
        }
        assert!(state.grounded, "{ground}: it came down: {state:?}");
        assert!(modes[..14].iter().all(|&mode| mode == LyingDown), "{ground}: {modes:?}");
        assert!(modes[14..].iter().all(|&mode| mode == Prone), "{ground}: {modes:?}");
    }
}

#[test]
fn on_ground_too_steep_to_bear_it_one_stays_lying_as_it_slides() {
    let habitus = crawler();
    let steep = under(|_, z| f64::from(FLOOR_VOXELS) + (z - 8.0) * tan(62.0));
    let mut world = World::Facets(WorldWithLadders::new(steep), Box::new(Cells::new(LIMIT)));
    let start = ActorState { position: position([4.0, 7.0, 5.0]), mode: Prone, ..ActorState::default() };
    let mut state = start;
    for _ in 0..30 {
        state = world.step(&habitus, state, MoveInput::neutral());
        assert_eq!(state.mode, Prone, "{state:?}");
    }
    assert!(metres(&state)[1] < metres(&start)[1] - 0.5, "it slid: {state:?}");
}

#[test]
fn a_flight_asked_for_is_flown_at_once_from_each_of_the_three_and_walking_keeps_them() {
    let part = MorkFlight { able: 1, speed: 8.0, climb_speed: 4.0, acceleration: 20.0 };
    let habitus = MorkHabitus { flight: part, fly_through: part, ..crawler() };
    for mut world in worlds(&[], None) {
        let ground = world.name();
        for mode in LYING {
            let lying = in_mode(standing(4.0, 4.0), mode);
            assert_eq!(world.mode(&habitus, &lying, Walk), mode, "{ground}: movement entered it");
            for asked in [Fly, FlyThrough] {
                assert_eq!(world.mode(&habitus, &lying, asked), asked, "{ground} {mode:?}");
                let state = world.step(&habitus, ActorState { mode: asked, ..lying }, MoveInput::neutral());
                assert_eq!(stance_of(&state), (asked, 0), "{ground} {mode:?}");
            }
        }
    }
}

#[test]
fn a_placement_stands_up_whoever_lies() {
    for mode in LYING {
        let placed = in_mode(standing(4.0, 4.0), mode).unattached();
        assert_eq!(stance_of(&placed), (Walk, 0), "{mode:?}");
    }
}

#[test]
fn a_runner_that_lies_down_slows_by_the_crawls_acceleration_and_never_at_once() {
    let habitus = crawler();
    for mut world in worlds(&[], None) {
        let ground = world.name();
        let mut state = world.run(&habitus, standing(4.0, -6.0), forward(), 30);
        let run = speed(&state);
        assert!(run > 3.0, "{ground}: running at {run}");
        let mut input = MoveInput { action: Action::LieDown, ..forward() };
        for tick in 0..30 {
            let next = world.step(&habitus, state, input);
            #[allow(clippy::cast_precision_loss)] // 30 ticks
            let braked = run - (tick + 1) as f32 * CRAWL.acceleration * DT;
            let expected = braked.max(CRAWL.speed);
            assert!(
                (speed(&next) - expected).abs() < 1e-3,
                "{ground}, tick {tick}: {} m/s, not {expected}",
                speed(&next)
            );
            (state, input) = (next, forward());
        }
    }
}

#[test]
fn a_change_turned_back_on_any_tick_never_moves_the_eyes_by_more_than_a_ticks_share() {
    let habitus = crawler();
    let drop = habitus.eye_height - LYING_EYE;
    let eyes = |state: &ActorState| eye_height(&habitus, state, HZ);
    let ways = [
        (standing(4.0, 4.0), Action::LieDown, DOWN, Action::GetUp, UP),
        (in_mode(standing(4.0, 4.0), Prone), Action::GetUp, UP, Action::LieDown, DOWN),
    ];
    for mut world in worlds(&[], None) {
        let ground = world.name();
        for (start, first, ticks, back, back_ticks) in ways {
            for turned_at in 1..ticks {
                let mut state = start;
                let mut input = wish(first);
                let mut share = drop / f32::from(ticks);
                for tick in 0..2 * UP {
                    if tick == turned_at {
                        (input, share) = (wish(back), drop / f32::from(back_ticks));
                    }
                    let next = world.step(&habitus, state, input);
                    let moved = (eyes(&next) - eyes(&state)).abs();
                    let case = format!("{ground} {first:?} turned at {turned_at}, tick {tick}");
                    assert!(moved <= share + 1e-5, "{case}: the eyes moved {moved}, a tick's share is {share}");
                    (state, input) = (next, MoveInput::neutral());
                }
                assert_eq!(state.mode, if back == Action::GetUp { Walk } else { Prone }, "{ground} {turned_at}");
            }
        }
    }
    assert!((eyes(&in_mode(standing(4.0, 4.0), Prone)) - LYING_EYE).abs() < 1e-6);
}

/// A change may take one tick more than is ever told of it, as the step counts one off in the tick that begins it.
#[test]
fn a_change_of_128_ticks_has_127_left_after_the_tick_that_begins_it_also_turned_back_at_once() {
    #[allow(clippy::cast_precision_loss)]
    let seconds = 128.0 / HZ as f32;
    let habitus = MorkHabitus { prone: MorkProne { down_s: seconds, up_s: seconds, ..CRAWL }, ..crawler() };
    assert_eq!(habitus.validate_against_tick(HZ), Ok(()));
    let share = (habitus.eye_height - LYING_EYE) / 128.0;
    let ways = [(Walk, Action::LieDown, LyingDown, Action::GetUp), (Prone, Action::GetUp, GettingUp, Action::LieDown)];
    for mut world in worlds(&[], None) {
        let ground = world.name();
        for (from, first, mode, back) in ways {
            let start = in_mode(standing(4.0, 4.0), from);
            let begun = world.step(&habitus, start, wish(first));
            assert_eq!(stance_of(&begun), (mode, 127), "{ground}");
            let moved = (eye_height(&habitus, &begun, HZ) - eye_height(&habitus, &start, HZ)).abs();
            assert!((moved - share).abs() < 1e-5, "{ground} {mode:?}: the eyes moved {moved}, one share is {share}");
            let turned = world.step(&habitus, begun, wish(back));
            assert_eq!(stance_of(&turned), (from, 0), "{ground}: one tick there, one tick back");
        }
    }
}

#[test]
fn a_kind_that_can_lie_and_not_crawl_stays_where_it_is_and_does_not_get_up() {
    let habitus = MorkHabitus { prone: MorkProne::default(), ..crawler() };
    for mut world in worlds(&[], None) {
        let ground = world.name();
        // A tick first, which sets the body down on the ground as it rests on it.
        let start = world.step(&habitus, in_mode(standing(4.0, 4.0), Prone), MoveInput::neutral());
        let state = world.run(&habitus, start, forward(), 30);
        assert_eq!((state.mode, metres(&state)), (Prone, metres(&start)), "{ground}");
        let state = world.step(&habitus, state, wish(Action::GetUp));
        assert_eq!(state.mode, Prone, "{ground}");
    }
}

#[test]
fn a_kind_with_no_body_lying_walks_whatever_it_was_set_to() {
    let habitus = player();
    for mode in LYING {
        let (state, _) = prone::stance(&habitus, HZ, &in_mode(standing(4.0, 4.0), mode), wish(Action::LieDown));
        assert_eq!(stance_of(&state), (Walk, 0), "{mode:?}");
    }
}

#[test]
fn a_crawl_steps_up_a_voxel_and_is_stopped_where_it_could_not_stand() {
    let habitus = crawler();
    let ledge: Built = ([0, FLOOR_VOXELS, 10], [16, FLOOR_VOXELS, 20]);
    for mut world in worlds(&[ledge], None) {
        let ground = world.name();
        let state = world.run(&habitus, in_mode(standing(4.0, 4.0), Prone), forward(), 90);
        assert!(metres(&state)[1] > FLOOR + 0.49, "{ground}: up the step: {state:?}");
        assert_eq!(state.mode, Prone, "{ground}");
    }
    // A gap of 1 m under a ceiling: room enough for a body lying, but not for one standing.
    let ceiling: Built = ([0, FLOOR_VOXELS + 2, 10], [16, FLOOR_VOXELS + 8, 20]);
    for mut world in worlds(&[ceiling], None) {
        let ground = world.name();
        let state = world.run(&habitus, in_mode(standing(4.0, 4.0), Prone), forward(), 90);
        assert!(metres(&state)[2] < 5.0 - habitus.radius + 0.01, "{ground}: stopped before it: {state:?}");
        assert!(metres(&state)[2] > 4.5, "{ground}: having crawled up to it: {state:?}");
    }
}

/// The sweeps each tick of an upright script makes: up a ledge, over a wall, off a drop, idle, and into a wall too high.
fn upright_sweeps(habitus: &MorkHabitus) -> Vec<u32> {
    let mut ground = WorldWithLadders::new(under(|_, _| 8.0));
    // Across the way along +z: a ledge of a voxel, a wall of two to jump, and one past the reach of a jump.
    for (low, high) in [([0, 8, 8], [24, 9, 14]), ([0, 8, 18], [24, 10, 19]), ([0, 8, 28], [24, 16, 29])] {
        ground.set_cubes(low, high, Some(Mark::Whole));
    }
    let mut cells = Cells::new(LIMIT);
    let reach = Reach::of(habitus, HZ, LIMIT);
    let mut state = ActorState { position: position([6.0, 4.0 + SKIN, 2.0]), grounded: true, ..ActorState::default() };
    let mut sweeps = Vec::new();
    for tick in 0..150 {
        let forward = if (90..100).contains(&tick) { 0 } else { 127 };
        let jump = (40..70).contains(&tick) || tick > 120;
        let input = MoveInput { forward, jump, ..MoveInput::neutral() };
        state = step_actor(&mut cells, &reach, &state, input, &ground).state;
        sweeps.push(cells.sweeps());
    }
    sweeps
}

/// The counts of that script as they were before there was a stance: an upright body's step makes no sweep more, also
/// one whose kind can lie down.
#[test]
fn a_step_of_the_upright_makes_the_sweeps_it_made_before() {
    #[rustfmt::skip]
    const BEFORE: [u32; 150] = [
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 7, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 6, 3, 3, 3, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3,
        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
    ];
    for habitus in [player(), crawler()] {
        assert_eq!(upright_sweeps(&habitus), BEFORE);
    }
}
