//! What a measured run of the predicted walk must show before its corrections mean anything (DESIGN, evidence
//! that distinguishes correction from travel). The counters in `MorkPredictionCounts` say how often a replay
//! differed from what was shown and by how far; this reads them by the phase of a scripted route, moving or
//! stationary, and judges whether the route exercised the prediction at all: a run that stood still, whose bases
//! never matched what was shown, or that never met the wall, the ledge, the jump or the release proves nothing
//! and is refused, never pooled with its idle time. It reads what the run's observers hand it and allocates
//! nothing; it belongs to the harness side of a run and nothing in a session calls it.

use std::ops::BitOr;

use super::MorkPredictionCounts;
use crate::actors::position::MorkPosition;
use crate::movement::{ActorState, MorkMovementMode, MoveInput, heading_sin_cos, wish_direction};

/// What the player's route is doing in a phase: moving through it, or holding still.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    Moving,
    Stationary,
}

/// What a route must be seen to do, each by the server's own states at successive ticks, whatever the replays did.
/// No part of the C API: the evidence is the tests', which the header's generator is told, seeing through the core.
///
/// cbindgen:ignore
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Manoeuvres(u8);

impl Manoeuvres {
    pub const NONE: Self = Self(0);
    /// Travel over ground, a metre or more.
    pub const TRAVEL: Self = Self(1);
    /// A changed yaw, and a changed direction of travel, while moving.
    pub const TURN: Self = Self(1 << 1);
    /// Driven on against a wall: moving, then stopped with the keys still held.
    pub const BLOCKED: Self = Self(1 << 2);
    /// A rise onto a ledge, grounded before and after, at a step of the server's.
    pub const LEDGE: Self = Self(1 << 3);
    /// A jump leaving the ground, walking: taking hold of a ladder is no takeoff.
    pub const TAKEOFF: Self = Self(1 << 4);
    /// A landing, walking, after a takeoff.
    pub const LANDING: Self = Self(1 << 5);
    /// The keys let go, applied, while moving, and then the player at rest on the ground.
    pub const RELEASE_TO_REST: Self = Self(1 << 6);
    /// A rise along a ladder, held in the climbing mode at both ticks.
    pub const CLIMB: Self = Self(1 << 7);
    /// Every one: what a route to be judged must show.
    pub const ALL: Self = Self(0xff);

    /// What `required` asks that these do not show.
    #[must_use]
    pub fn missing(self, required: Self) -> Self {
        Self(required.0 & !self.0)
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for Manoeuvres {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Metres a second under which the player is at rest, and over which it is moving.
const REST_SPEED: f32 = 0.05;
pub const MOVING_SPEED: f32 = 0.5;
/// How far the route must travel to have travelled, in metres.
const TRAVEL_METRES: f64 = 1.0;
/// The least rise between two ticks, grounded at both, that is a step up a ledge, in metres.
const LEDGE_RISE_METRES: f32 = 0.2;
/// The cosine of the least turn of the direction of travel (and of yaw) that is a change of it (about 5 degrees).
const DIRECTION_CHANGE_COS: f32 = 0.996;
/// The least horizontal wish component along an axis for wall contact on that axis to count as blocked advance.
const WISH_AXIS_MIN: f32 = 0.2;

/// What the server said of the player at one tick: the state after it and the keys it goes on with.
#[derive(Clone, Copy, Debug)]
struct Told {
    state: ActorState,
    intent: MoveInput,
}

/// Horizontal speed of `velocity` (x and z components), in metres per second.
pub fn horizontal_speed_of(velocity: [f32; 3]) -> f32 {
    (velocity[0] * velocity[0] + velocity[2] * velocity[2]).sqrt()
}

fn horizontal_speed(state: &ActorState) -> f32 {
    horizontal_speed_of(state.velocity)
}

fn drives(intent: MoveInput) -> bool {
    intent.forward != 0 || intent.strafe != 0
}

/// The heading and horizontal velocity direction at the start of a continuous moving stretch, so a turn requires
/// both yaw and direction of travel to rotate within the same stretch.
#[derive(Clone, Copy, Debug)]
struct Stretch {
    yaw: u16,
    direction: [f32; 2],
}

/// A manoeuvre seen half through, which its other half completes: a landing follows a takeoff, a rest follows a
/// release without resuming drive in between.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Halves(u8);

impl Halves {
    const AIRBORNE: u8 = 1;
    const RELEASED: u8 = 1 << 1;

    fn has(self, half: u8) -> bool {
        self.0 & half != 0
    }

    fn set(&mut self, half: u8) {
        self.0 |= half;
    }

    fn clear(&mut self, half: u8) {
        self.0 &= !half;
    }
}

/// Reads the server's states of the player at successive ticks for the path it walked and the manoeuvres it made.
#[derive(Clone, Copy, Debug, Default)]
pub struct Observer {
    last: Option<Told>,
    /// The whole run's path, and the part of it since a phase took its own.
    walked_metres: f64,
    phase_metres: f64,
    seen: Manoeuvres,
    stretch: Option<Stretch>,
    halves: Halves,
}

impl Observer {
    pub const fn new() -> Self {
        Self {
            last: None,
            walked_metres: 0.0,
            phase_metres: 0.0,
            seen: Manoeuvres::NONE,
            stretch: None,
            halves: Halves(0),
        }
    }

    /// The server's state of the player after one more tick, and the keys it goes on with.
    pub fn observe(&mut self, state: ActorState, intent: MoveInput) {
        let now = Told { state, intent };
        if let Some(before) = self.last {
            let metres = path_between(&before.state.position, &state.position);
            self.walked_metres += metres;
            self.phase_metres += metres;
            self.read(&before, &now);
        }
        self.last = Some(now);
    }

    fn read(&mut self, before: &Told, now: &Told) {
        let (was, is) = (&before.state, &now.state);
        let (speed_was, speed) = (horizontal_speed(was), horizontal_speed(is));
        if self.walked_metres >= TRAVEL_METRES {
            self.seen = self.seen | Manoeuvres::TRAVEL;
        }
        if speed <= MOVING_SPEED {
            self.stretch = None;
        } else {
            let dir = [is.velocity[0] / speed, is.velocity[2] / speed];
            let start = *self.stretch.get_or_insert_with(|| {
                if speed_was > MOVING_SPEED {
                    Stretch { yaw: was.yaw, direction: [was.velocity[0] / speed_was, was.velocity[2] / speed_was] }
                } else {
                    Stretch { yaw: is.yaw, direction: dir }
                }
            });
            let (s0, c0) = heading_sin_cos(start.yaw);
            let (s1, c1) = heading_sin_cos(is.yaw);
            let yaw_along = s0 * s1 + c0 * c1;
            let vel_along = start.direction[0] * dir[0] + start.direction[1] * dir[1];
            if yaw_along < DIRECTION_CHANGE_COS && vel_along < DIRECTION_CHANGE_COS {
                self.seen = self.seen | Manoeuvres::TURN;
            }
        }
        if is.grounded && drives(now.intent) {
            let wish = wish_direction(now.intent);
            let stopped_along = |axis: usize, along: f32| {
                let moving = was.velocity[axis] * along.signum();
                along.abs() >= WISH_AXIS_MIN && moving > MOVING_SPEED && is.velocity[axis].abs() < REST_SPEED
            };
            if stopped_along(0, wish[0]) || stopped_along(2, wish[1]) {
                self.seen = self.seen | Manoeuvres::BLOCKED;
            }
        }
        if was.grounded && is.grounded && was.position.to(&is.position)[1] >= LEDGE_RISE_METRES {
            self.seen = self.seen | Manoeuvres::LEDGE;
        }
        let walking = was.mode == MorkMovementMode::Walk && is.mode == MorkMovementMode::Walk;
        if walking && was.grounded && !is.grounded && is.velocity[1] > 0.0 {
            self.seen = self.seen | Manoeuvres::TAKEOFF;
            self.halves.set(Halves::AIRBORNE);
        }
        if was.mode == MorkMovementMode::Climb
            && is.mode == MorkMovementMode::Climb
            && was.position.to(&is.position)[1] > 0.0
        {
            self.seen = self.seen | Manoeuvres::CLIMB;
        }
        if walking && self.halves.has(Halves::AIRBORNE) && !was.grounded && is.grounded {
            self.seen = self.seen | Manoeuvres::LANDING;
            self.halves.clear(Halves::AIRBORNE);
        }
        if drives(now.intent) {
            self.halves.clear(Halves::RELEASED);
        } else if speed_was > MOVING_SPEED {
            self.halves.set(Halves::RELEASED);
        }
        if self.halves.has(Halves::RELEASED) && !drives(now.intent) && is.grounded && speed < REST_SPEED {
            self.seen = self.seen | Manoeuvres::RELEASE_TO_REST;
            self.halves.clear(Halves::RELEASED);
        }
    }

    /// The path walked since the last call, in metres: a phase's.
    pub fn take_path(&mut self) -> f64 {
        std::mem::take(&mut self.phase_metres)
    }

    /// Every manoeuvre seen so far in the run.
    pub fn manoeuvres(&self) -> Manoeuvres {
        self.seen
    }
}

/// How far apart two positions are along the ground and up, in metres.
pub fn path_between(from: &MorkPosition, to: &MorkPosition) -> f64 {
    let [x, y, z] = from.to(to).map(f64::from);
    (x * x + y * y + z * z).sqrt()
}

/// One phase of the scripted route: what the player did in it and what the predictions came to while it did.
#[derive(Clone, Copy, Debug)]
pub struct Phase {
    pub name: &'static str,
    pub pace: Pace,
    /// How many server ticks the phase took.
    pub ticks: u64,
    /// The path the server's own states walked in it, in metres.
    pub path_metres: f64,
    /// What was counted within it (`MorkPredictionCounts::since`).
    pub counts: MorkPredictionCounts,
}

/// What a phase's corrections came to, as the run reports it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Statistics {
    /// Bases chosen for replay, those compared with what was shown, and comparable/eligible coverage.
    pub eligible: u64,
    pub comparable: u64,
    pub coverage: f64,
    /// Compared replays that differed in position, those whose difference the wire shows, and those whose
    /// position matched while velocity, ground or mode differed.
    pub corrections: u64,
    pub corrections_on_wire: u64,
    pub state_corrections: u64,
    /// Corrections for each comparable base, and for each second of the phase.
    pub per_comparable: f64,
    pub per_second: f64,
    /// The mean nonzero distance, in metres.
    pub mean_metres: f64,
    /// The upper bound of the farthest bin held, and of the bins holding half and 95 in 100, in offset quanta.
    pub worst_bin_quanta: u64,
    pub p50_quanta: u64,
    pub p95_quanta: u64,
}

impl Phase {
    /// The phase's statistics on a server ticking at `tick_hz`.
    pub fn statistics(&self, tick_hz: u32) -> Statistics {
        let counts = &self.counts;
        #[allow(clippy::cast_precision_loss)] // counts of a run, far below f64's exact integers
        let ratio = |part: u64, whole: f64| if whole > 0.0 { part as f64 / whole } else { 0.0 };
        #[allow(clippy::cast_precision_loss)]
        let seconds = self.ticks as f64 / f64::from(tick_hz.max(1));
        let worst_bin = counts.distances.iter().rposition(|&count| count > 0);
        #[allow(clippy::cast_precision_loss)]
        let eligible = counts.eligible as f64;
        #[allow(clippy::cast_precision_loss)]
        let comparable = counts.comparable as f64;
        #[allow(clippy::cast_precision_loss)]
        let corrections = counts.corrections as f64;
        Statistics {
            eligible: counts.eligible,
            comparable: counts.comparable,
            coverage: ratio(counts.comparable, eligible),
            corrections: counts.corrections,
            corrections_on_wire: counts.corrections_on_wire,
            state_corrections: counts.state_corrections,
            per_comparable: ratio(counts.corrections, comparable),
            per_second: ratio(counts.corrections, seconds),
            mean_metres: if corrections > 0.0 { counts.distance_sum / corrections } else { 0.0 },
            worst_bin_quanta: worst_bin.map_or(0, |bin| 1 << bin),
            p50_quanta: counts.distance_percentile_quanta(50),
            p95_quanta: counts.distance_percentile_quanta(95),
        }
    }
}

/// What a run must show to be judged at all.
#[derive(Clone, Copy, Debug)]
pub struct Requirements {
    /// The fewest compared bases a moving phase must have: below it its matches are isolated, and the phase is
    /// run again longer, not generalised from.
    pub min_comparable: u64,
    /// The least path a moving phase must have walked, in metres.
    pub min_path_metres: f64,
    /// The manoeuvres the whole route must have made.
    pub manoeuvres: Manoeuvres,
}

/// Why a run is refused: it proves nothing about the prediction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    /// No phase of the route moved.
    Idle,
    /// A moving phase (by its index) whose player did not walk the path asked of it.
    Stationary { phase: usize },
    /// A moving phase with no base chosen for replay, or none compared with what was shown.
    Unmatched { phase: usize },
    /// A moving phase with fewer compared bases than asked: coverage too sparse to judge.
    Sparse { phase: usize },
    /// The route did not make every manoeuvre asked of it.
    Incomplete { missing: Manoeuvres },
}

/// A judged run's totals, the moving phases pooled apart from the stationary ones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Totals {
    pub moving: Statistics,
    pub moving_counts: MorkPredictionCounts,
    pub moving_ticks: u64,
    pub moving_path_metres: f64,
    pub stationary: Statistics,
    pub stationary_counts: MorkPredictionCounts,
    pub stationary_ticks: u64,
}

/// Judges a run's phases and the manoeuvres it made: its totals, or why it proves nothing.
pub fn judge(
    phases: &[Phase],
    manoeuvres: Manoeuvres,
    requirements: &Requirements,
    tick_hz: u32,
) -> Result<Totals, Rejection> {
    let moving = |phase: &&Phase| phase.pace == Pace::Moving;
    if !phases.iter().any(|phase| moving(&phase)) {
        return Err(Rejection::Idle);
    }
    for (index, phase) in phases.iter().enumerate().filter(|(_, phase)| moving(phase)) {
        if phase.path_metres < requirements.min_path_metres {
            return Err(Rejection::Stationary { phase: index });
        }
        if phase.counts.eligible == 0 || phase.counts.comparable == 0 {
            return Err(Rejection::Unmatched { phase: index });
        }
        if phase.counts.comparable < requirements.min_comparable {
            return Err(Rejection::Sparse { phase: index });
        }
    }
    let missing = manoeuvres.missing(requirements.manoeuvres);
    if !missing.is_empty() {
        return Err(Rejection::Incomplete { missing });
    }
    let pooled = |pace| {
        let mut pooled =
            Phase { name: "pooled", pace, ticks: 0, path_metres: 0.0, counts: MorkPredictionCounts::default() };
        for phase in phases.iter().filter(|phase| phase.pace == pace) {
            pooled.ticks += phase.ticks;
            pooled.path_metres += phase.path_metres;
            pooled.counts = pool(&pooled.counts, &phase.counts);
        }
        pooled
    };
    let (moving, stationary) = (pooled(Pace::Moving), pooled(Pace::Stationary));
    Ok(Totals {
        moving: moving.statistics(tick_hz),
        moving_counts: moving.counts,
        moving_ticks: moving.ticks,
        moving_path_metres: moving.path_metres,
        stationary: stationary.statistics(tick_hz),
        stationary_counts: stationary.counts,
        stationary_ticks: stationary.ticks,
    })
}

/// The counts of two phases together: every counter and histogram bin adds, and each high-water takes the larger.
fn pool(a: &MorkPredictionCounts, b: &MorkPredictionCounts) -> MorkPredictionCounts {
    MorkPredictionCounts {
        eligible: a.eligible.saturating_add(b.eligible),
        seeds: a.seeds.saturating_add(b.seeds),
        resets: a.resets.saturating_add(b.resets),
        comparable: a.comparable.saturating_add(b.comparable),
        corrections: a.corrections.saturating_add(b.corrections),
        corrections_on_wire: a.corrections_on_wire.saturating_add(b.corrections_on_wire),
        state_corrections: a.state_corrections.saturating_add(b.state_corrections),
        unmatched_unshown: a.unmatched_unshown.saturating_add(b.unmatched_unshown),
        unmatched_overtaken: a.unmatched_overtaken.saturating_add(b.unmatched_overtaken),
        stalls: a.stalls.saturating_add(b.stalls),
        fallbacks_entered: a.fallbacks_entered.saturating_add(b.fallbacks_entered),
        fallbacks_exited: a.fallbacks_exited.saturating_add(b.fallbacks_exited),
        fallback_jumps: a.fallback_jumps.saturating_add(b.fallback_jumps),
        ring_overflows: a.ring_overflows.saturating_add(b.ring_overflows),
        holes: a.holes.saturating_add(b.holes),
        fenced: a.fenced.saturating_add(b.fenced),
        too_far: a.too_far.saturating_add(b.too_far),
        refusals: a.refusals.saturating_add(b.refusals),
        steps: a.steps.saturating_add(b.steps),
        steps_high_water: a.steps_high_water.max(b.steps_high_water),
        distance_max: a.distance_max.max(b.distance_max),
        distance_sum: a.distance_sum + b.distance_sum,
        distances: std::array::from_fn(|bin| a.distances[bin].saturating_add(b.distances[bin])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::tests_support::test_habitus;
    use crate::movement::{Action, Ladders, Solids, step};
    use crate::world::block::{Facing, MORK_SHAPE_LADDER_FIRST};

    const DT: f32 = 1.0 / 30.0;
    const HZ: u32 = 30;

    /// A floor with its top at 4 m, a ledge of a voxel across z from 7 m to 8.5 m, and a wall across z at 12 m, with
    /// a ladder two wide against it, up to the wall's top.
    struct Course;

    impl Solids for Course {
        fn solid(&self, [x, y, z]: [i32; 3]) -> bool {
            let _ = x;
            y < 8 || (y == 8 && (14..=16).contains(&z)) || (y <= 12 && z == 24)
        }
    }

    impl Ladders for Course {
        fn ladder(&self, [x, y, z]: [i32; 3]) -> Option<Facing> {
            let against_the_wall = (8..=9).contains(&x) && (8..=12).contains(&y) && z == 23;
            against_the_wall.then(|| Facing::of_shape(MORK_SHAPE_LADDER_FIRST)).flatten()
        }
    }

    const AHEAD: MoveInput = MoveInput { forward: 127, ..MoveInput::neutral() };
    const EAST: MoveInput = MoveInput { yaw: 16_384, ..AHEAD };
    const WEST: MoveInput = MoveInput { yaw: 49_152, ..AHEAD };
    const JUMP: MoveInput = MoveInput { jump: true, ..AHEAD };
    const LET_GO: MoveInput = MoveInput { forward: 0, ..AHEAD };
    const GRAB: MoveInput = MoveInput { forward: 0, action: Action::Grab, grabbing: true, ..AHEAD };
    const CLIMBING: MoveInput = MoveInput { grabbing: true, ..AHEAD };
    const DESCENDING: MoveInput = MoveInput { forward: -127, grabbing: true, ..AHEAD };

    /// The server's states of a player walking `stretches` of `(keys, ticks)` from the floor at the origin,
    /// read as a run reads them.
    fn walked(stretches: &[(MoveInput, u32)]) -> Observer {
        let habitus = test_habitus();
        let position = MorkPosition { chunk: [0, 0, 0], offset: [4.0, 4.001, 0.5] };
        let mut state = ActorState { position, grounded: true, ..ActorState::default() };
        let mut observer = Observer::new();
        observer.observe(state, LET_GO);
        for &(input, ticks) in stretches {
            for _ in 0..ticks {
                state = step(&habitus, DT, &state, input, &Course);
                observer.observe(state, input);
            }
        }
        observer
    }

    type Route<'a> = &'a [(MoveInput, u32)];

    /// The whole route: a stop from a run, a turn of the way and of the yaw and back, a jump and its landing, up the
    /// ledge and off its end, on into the wall, and up the ladder against it.
    const ROUTE: Route = &[
        (AHEAD, 10),
        (LET_GO, 10),
        (JUMP, 3),
        (AHEAD, 22),
        (EAST, 10),
        (WEST, 10),
        (AHEAD, 60),
        (GRAB, 1),
        (CLIMBING, 90),
        (LET_GO, 10),
    ];

    #[test]
    fn a_route_that_travels_turns_climbs_jumps_meets_the_wall_and_stops_is_seen_to_have_done_all_of_it() {
        let seen = walked(ROUTE).manoeuvres();
        assert_eq!(seen.missing(Manoeuvres::ALL), Manoeuvres::NONE, "{seen:?}");
    }

    /// Each manoeuvre is read from what the server's states did, so a route that never made it never shows it.
    /// Taking a phase's path leaves the run's travel as it was: the route's first phase does not unsee a metre.
    #[test]
    fn a_phase_takes_its_path_and_the_runs_travel_stays() {
        let mut observer = Observer::new();
        let at = |z: f32| ActorState {
            position: MorkPosition { chunk: [0, 0, 0], offset: [4.0, 4.0, z] },
            grounded: true,
            ..ActorState::default()
        };
        observer.observe(at(0.0), AHEAD);
        observer.observe(at(0.7), AHEAD);
        assert!((observer.take_path() - 0.7).abs() < 1e-6);
        assert!(!observer.manoeuvres().contains(Manoeuvres::TRAVEL), "0.7 m is not a travel");
        observer.observe(at(1.4), AHEAD);
        assert!((observer.take_path() - 0.7).abs() < 1e-6);
        assert!(observer.manoeuvres().contains(Manoeuvres::TRAVEL), "1.4 m in two phases is a travel");
    }

    #[test]
    fn a_route_is_not_seen_to_make_a_manoeuvre_it_did_not() {
        let cases: [(&str, Route, Manoeuvres); 5] = [
            ("standing", &[(LET_GO, 60)], Manoeuvres::ALL),
            (
                "a straight run and a stop",
                &[(AHEAD, 20), (LET_GO, 30)],
                Manoeuvres::TURN
                    | Manoeuvres::BLOCKED
                    | Manoeuvres::LEDGE
                    | Manoeuvres::TAKEOFF
                    | Manoeuvres::LANDING
                    | Manoeuvres::CLIMB,
            ),
            (
                "a turn with no stop",
                &[(AHEAD, 10), (EAST, 20), (AHEAD, 10)],
                Manoeuvres::BLOCKED
                    | Manoeuvres::TAKEOFF
                    | Manoeuvres::LANDING
                    | Manoeuvres::RELEASE_TO_REST
                    | Manoeuvres::CLIMB,
            ),
            (
                "a jump, and a run with no turn",
                &[(AHEAD, 5), (JUMP, 3), (AHEAD, 25)],
                Manoeuvres::TURN | Manoeuvres::BLOCKED | Manoeuvres::CLIMB,
            ),
            ("the whole route but the stop", &ROUTE[2..ROUTE.len() - 1], Manoeuvres::RELEASE_TO_REST),
        ];
        for (name, route, absent) in cases {
            let seen = walked(route).manoeuvres();
            assert_eq!(seen.missing(absent), absent, "{name} was seen to make some of {absent:?}: {seen:?}");
        }
    }

    /// A climb is read from the server's states in the climbing mode that rise, and nothing else is read from them as
    /// a jump: taking hold of the ladder, rising along it and stepping off its top show no takeoff and no landing, and
    /// a hold that goes down shows no climb.
    #[test]
    fn a_climb_is_seen_from_rising_climb_states_and_is_neither_a_takeoff_nor_a_landing_nor_made_by_a_hold_that_falls() {
        let up = walked(&[(AHEAD, 60), (GRAB, 1), (CLIMBING, 90), (LET_GO, 10)]).manoeuvres();
        assert!(up.contains(Manoeuvres::CLIMB), "up the ladder: {up:?}");
        assert_eq!(
            up.missing(Manoeuvres::TAKEOFF | Manoeuvres::LANDING),
            Manoeuvres::TAKEOFF | Manoeuvres::LANDING,
            "no jump in it: {up:?}"
        );
        let jumped = walked(&[(AHEAD, 5), (JUMP, 3), (AHEAD, 25)]).manoeuvres();
        assert!(!jumped.contains(Manoeuvres::CLIMB), "a jump is no climb: {jumped:?}");
        let descended = walked(&[(AHEAD, 60), (GRAB, 1), (DESCENDING, 30)]).manoeuvres();
        assert!(!descended.contains(Manoeuvres::CLIMB), "a hold that does not rise: {descended:?}");
    }

    /// The counts of a phase that compared `comparable` bases and corrected `corrections` of them by `quanta`.
    fn counts(eligible: u64, comparable: u64, corrections: u64, bin: usize) -> MorkPredictionCounts {
        let mut counts = MorkPredictionCounts::default();
        (counts.eligible, counts.comparable, counts.corrections) = (eligible, comparable, corrections);
        counts.distances[bin] = u32::try_from(corrections).expect("few");
        counts.distance_sum = f64::from(u32::try_from(corrections).expect("few")) * 0.001;
        counts
    }

    #[allow(clippy::large_types_passed_by_value, reason = "a test's literal, made for the one call")]
    fn phase(pace: Pace, ticks: u64, path_metres: f64, counts: MorkPredictionCounts) -> Phase {
        Phase { name: "phase", pace, ticks, path_metres, counts }
    }

    const ASKED: Requirements = Requirements { min_comparable: 20, min_path_metres: 2.0, manoeuvres: Manoeuvres::ALL };

    fn moving(comparable: u64) -> Phase {
        phase(Pace::Moving, 90, 6.0, counts(comparable + 2, comparable, comparable / 2, 2))
    }

    #[test]
    fn angled_wall_contact_is_blocked_and_interrupted_release_or_unrelated_strafe_and_yaw_are_not_false_positives() {
        // Approaching the z = 12 m wall at 45 degrees slides laterally (speed > 3 m/s) while collapsing z speed.
        let diagonal = MoveInput { yaw: 8_192, ..AHEAD };
        let angled = walked(&[(diagonal, 120)]);
        assert!(angled.manoeuvres().contains(Manoeuvres::BLOCKED), "angled wall contact: {:?}", angled.manoeuvres());
        assert!(!angled.manoeuvres().contains(Manoeuvres::TURN), "wall slide without yaw change is no turn");

        // A 1-tick release while moving, then driving straight into the wall until stopped, then releasing while
        // already stopped: the interrupted release must not carry over to record RELEASE_TO_REST.
        let interrupted = walked(&[(AHEAD, 15), (LET_GO, 1), (AHEAD, 80), (LET_GO, 10)]);
        assert!(interrupted.manoeuvres().contains(Manoeuvres::BLOCKED), "stopped on the wall");
        assert!(
            !interrupted.manoeuvres().contains(Manoeuvres::RELEASE_TO_REST),
            "interrupted release carried across drive: {:?}",
            interrupted.manoeuvres()
        );

        // Strafing (veering without turning yaw), stopping, then walking with a 1-step yaw nudge: no TURN.
        let strafe = MoveInput { forward: 0, strafe: 127, ..AHEAD };
        let nudge = MoveInput { yaw: 1, ..AHEAD };
        let strafe_nudge = MoveInput { yaw: 1, ..strafe };
        let unrelated = walked(&[(AHEAD, 10), (strafe, 10), (LET_GO, 20), (AHEAD, 10), (nudge, 10)]);
        assert!(
            !unrelated.manoeuvres().contains(Manoeuvres::TURN),
            "unrelated strafe and yaw nudge: {:?}",
            unrelated.manoeuvres()
        );
        let across_stop = walked(&[(AHEAD, 10), (LET_GO, 20), (strafe, 10), (strafe_nudge, 10)]);
        assert!(
            !across_stop.manoeuvres().contains(Manoeuvres::TURN),
            "direction carried across stop: {:?}",
            across_stop.manoeuvres()
        );
    }

    #[test]
    fn a_run_that_walked_matched_and_made_every_manoeuvre_is_judged_and_its_idle_time_is_pooled_apart() {
        let mut first = moving(60);
        first.counts.state_corrections = 2;
        first.counts.unmatched_overtaken = 1;
        first.counts.stalls = 3;
        first.counts.fenced = 4;
        first.counts.fallbacks_entered = 1;
        first.counts.fallbacks_exited = 1;
        first.counts.fallback_jumps = 2;
        first.counts.distance_max = 0.05;
        first.counts.steps_high_water = 12;
        let mut second = moving(40);
        second.counts.state_corrections = 3;
        second.counts.unmatched_unshown = 2;
        second.counts.stalls = 1;
        second.counts.fallbacks_entered = 2;
        second.counts.distance_max = 0.12;
        second.counts.steps_high_water = 7;
        let mut idle = phase(Pace::Stationary, 300, 0.0, counts(300, 300, 0, 0));
        idle.counts.stalls = 9;
        let totals = judge(&[first, idle, second], Manoeuvres::ALL, &ASKED, HZ).expect("a run to judge");
        assert_eq!((totals.moving_ticks, totals.stationary_ticks), (180, 300));
        // Half of each phase's comparable bases were corrected, none of the idle ones: pooled by pace, the idle
        // time does not dilute the moving figures.
        assert_eq!((totals.moving.comparable, totals.moving.corrections), (100, 50));
        assert!((totals.moving.per_comparable - 0.5).abs() < 1e-9, "{:?}", totals.moving);
        assert!((totals.moving.coverage - (100.0 / 104.0)).abs() < 1e-9, "{:?}", totals.moving);
        assert_eq!(totals.moving.state_corrections, 5);
        assert_eq!(
            (
                totals.moving_counts.unmatched_overtaken,
                totals.moving_counts.unmatched_unshown,
                totals.moving_counts.stalls,
                totals.moving_counts.fenced,
                totals.moving_counts.fallbacks_entered,
                totals.moving_counts.fallbacks_exited,
                totals.moving_counts.fallback_jumps,
                totals.moving_counts.steps_high_water,
            ),
            (1, 2, 4, 4, 3, 1, 2, 12)
        );
        assert!((totals.moving_counts.distance_max - 0.12).abs() < 1e-6);
        assert_eq!((totals.stationary.comparable, totals.stationary.corrections), (300, 0));
        assert_eq!(totals.stationary.per_comparable, 0.0);
        assert_eq!(totals.stationary_counts.stalls, 9, "stationary counts kept apart from moving");
    }

    #[test]
    fn a_run_that_stood_still_never_matched_was_too_sparse_or_lacks_a_manoeuvre_is_refused() {
        let all = Manoeuvres::ALL;
        let idle = phase(Pace::Stationary, 300, 0.0, counts(300, 300, 0, 0));
        assert_eq!(judge(&[idle], all, &ASKED, HZ).unwrap_err(), Rejection::Idle);
        assert_eq!(judge(&[], all, &ASKED, HZ).unwrap_err(), Rejection::Idle);

        let stood = phase(Pace::Moving, 90, 0.5, counts(80, 80, 1, 2));
        assert_eq!(judge(&[moving(60), stood], all, &ASKED, HZ).unwrap_err(), Rejection::Stationary { phase: 1 });

        let unseen = phase(Pace::Moving, 90, 6.0, counts(0, 0, 0, 0));
        assert_eq!(judge(&[unseen, moving(60)], all, &ASKED, HZ).unwrap_err(), Rejection::Unmatched { phase: 0 });
        let unshown = phase(Pace::Moving, 90, 6.0, counts(80, 0, 0, 0));
        assert_eq!(judge(&[moving(60), unshown], all, &ASKED, HZ).unwrap_err(), Rejection::Unmatched { phase: 1 });

        assert_eq!(judge(&[moving(5)], all, &ASKED, HZ).unwrap_err(), Rejection::Sparse { phase: 0 });

        let lacking = Manoeuvres::TRAVEL | Manoeuvres::TURN;
        assert_eq!(
            judge(&[moving(60)], lacking, &ASKED, HZ).unwrap_err(),
            Rejection::Incomplete { missing: lacking.missing(Manoeuvres::ALL) }
        );
    }

    #[test]
    fn a_phase_reads_its_rates_its_mean_and_its_quantiles_from_the_histogram() {
        let mut counts = MorkPredictionCounts {
            eligible: 125,
            comparable: 100,
            corrections: 40,
            corrections_on_wire: 10,
            state_corrections: 7,
            distance_sum: 0.04,
            ..MorkPredictionCounts::default()
        };
        // Thirty corrections within one quantum, nine within four and one within 1024.
        (counts.distances[0], counts.distances[2], counts.distances[10]) = (30, 9, 1);
        let statistics = phase(Pace::Moving, 60, 3.0, counts).statistics(HZ);
        assert_eq!((statistics.corrections, statistics.corrections_on_wire, statistics.state_corrections), (40, 10, 7));
        assert!((statistics.coverage - 0.8).abs() < 1e-9, "{}", statistics.coverage);
        assert!((statistics.per_comparable - 0.4).abs() < 1e-9 && (statistics.per_second - 20.0).abs() < 1e-9);
        assert!((statistics.mean_metres - 0.001).abs() < 1e-9);
        assert_eq!((statistics.p50_quanta, statistics.p95_quanta, statistics.worst_bin_quanta), (1, 4, 1024));
    }

    #[test]
    fn what_was_counted_since_an_earlier_copy_is_the_difference_of_each_count_and_bin() {
        let mut earlier = counts(10, 8, 3, 1);
        earlier.distance_max = 0.25;
        let mut now = counts(25, 20, 9, 1);
        now.distances[4] = 2;
        now.steps_high_water = 7;
        now.distance_max = 0.25;
        let since = now.since(&earlier);
        assert_eq!((since.eligible, since.comparable, since.corrections), (15, 12, 6));
        assert_eq!((since.distances[1], since.distances[4]), (6, 2));
        assert!((since.distance_sum - 0.006).abs() < 1e-9, "{}", since.distance_sum);
        assert_eq!(since.steps_high_water, 7, "a high-water is the most so far");
        assert!((since.distance_max - 0.25).abs() < 1e-6);
        // A window with no new corrections never leaks an earlier warm-up distance_max.
        let mut quiet = earlier;
        quiet.eligible += 10;
        quiet.comparable += 10;
        assert_eq!(quiet.since(&earlier).distance_max, 0.0, "no correction in the window");
        assert_eq!(earlier.since(&now).eligible, 0, "a count that went down is no count");
    }
}
