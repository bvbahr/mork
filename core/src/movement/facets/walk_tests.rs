//! The step on grounds made by hand and on the two patches: what bears a body, walks, slides, jumps and falls.
//! Grounds are given in voxels, with the surface's height over x and z; the depths are at corners every four voxels, so
//! a surface that is linear between such lines is met exactly.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "made-up grounds and starts a few metres wide"
)]

use super::pairs::shortest_try;
use super::patches::{CALM, Patch, ROUGH, Store};
use super::tests::{Rng, ground_of, scale, seed};
use super::*;
use crate::actors::position::MorkPosition;
use crate::content::MorkHabitus;
use crate::content::tests_support::base_shared;
use crate::movement::{ActorState, MoveInput};
use crate::world::coords::VOXEL_METRES;

pub(super) const LIMIT: Limit = Limit::new(93_080).expect("50 degrees");
/// The rates the questions that ask no tick are held to.
const RATES: [u32; 5] = [10, 30, 60, 120, 1000];
const EAST: u16 = 16_384;
const WEST: u16 = 49_152;

pub(super) fn tan(degrees: f64) -> f64 {
    degrees.to_radians().tan()
}

pub(super) fn kind(name: &str) -> MorkHabitus {
    let kinds = &base_shared().actors.kinds;
    let kind = kinds.iter().find(|(id, _)| id.ends_with(name)).expect("a kind of the base set");
    kind.1.habitus
}

pub(super) fn player() -> MorkHabitus {
    kind("player")
}

/// A player whose walk takes `leg` metres a tick at 30 Hz from the first.
pub(super) fn striding(leg: f32) -> MorkHabitus {
    MorkHabitus { walk_speed: leg * 30.0, ground_acceleration: 1e5, air_acceleration: 1e5, ..player() }
}

/// Ground under the surface `height`, both in voxels, four chunks each way about the origin's.
pub(super) fn under(height: impl Fn(f64, f64) -> f64) -> Store {
    ground_of([-2; 3], [4; 3], |[x, y, z]| height(x, z) - y)
}

pub(super) fn position(metres: [f32; 3]) -> MorkPosition {
    MorkPosition::default().moved(metres).expect("a place")
}

pub(super) fn metres(state: &ActorState) -> [f32; 3] {
    MorkPosition::default().to(&state.position)
}

/// An actor let down from `from`, in metres, onto what is under it, as far as 6 m.
pub(super) fn lie(ground: &Store, habitus: &MorkHabitus, from: [f32; 3]) -> ActorState {
    let mut cells = Cells::new(LIMIT);
    let mut state = ActorState { position: position(from), ..ActorState::default() };
    let body = BodyBox::new(habitus.radius, habitus.height);
    let feet = from.map(|m| (f64::from(m) * f64::from(METRE)).round()).map(|u| u as i32);
    let mut bounds = body.at(feet);
    bounds.low[1] -= 6 * METRE;
    cells.gather(ground, crate::world::ChunkPos::new(0, 0, 0), &bounds).expect("a few cells");
    assert!(!cells.overlaps(&body.at(feet)), "a clear start at {from:?}");
    let fell = cells.sweep(&body.at(feet), Axis::Y, -6 * METRE);
    assert!(fell.met.is_some(), "something is under {from:?}");
    let down = fell.moved as f32 / METRE as f32;
    state.position = position([from[0], from[1] + down, from[2]]);
    state.grounded = true;
    state
}

pub(super) fn ahead(yaw: u16) -> MoveInput {
    MoveInput { forward: 127, yaw, ..MoveInput::neutral() }
}

fn still() -> MoveInput {
    MoveInput::neutral()
}

fn jumping() -> MoveInput {
    MoveInput { jump: true, ..MoveInput::neutral() }
}

pub(super) struct World<'a> {
    ground: &'a Store,
    pub habitus: MorkHabitus,
    hz: u32,
    limit: Limit,
    pub cells: Box<Cells>,
}

impl<'a> World<'a> {
    pub fn new(ground: &'a Store, habitus: MorkHabitus, hz: u32) -> Self {
        Self::limited(ground, habitus, hz, LIMIT)
    }

    pub fn limited(ground: &'a Store, habitus: MorkHabitus, hz: u32, limit: Limit) -> Self {
        Self { ground, habitus, hz, limit, cells: Box::new(Cells::new(limit)) }
    }

    pub fn step(&mut self, state: &ActorState, input: MoveInput) -> ActorState {
        self.watched(state, input, &mut ())
    }

    /// One tick, after which the box is clear of the ground.
    fn watched(&mut self, state: &ActorState, input: MoveInput, watch: &mut impl Watch) -> ActorState {
        let reach = Reach::of(&self.habitus, self.hz, self.limit);
        let next = step(&mut self.cells, &reach, state, input, self.ground, watch);
        assert_eq!(self.cells.outside(), 0, "read past the reach in a tick from {state:?}");
        assert!(
            !overlaps(&mut self.cells, &self.habitus, &next.position, self.ground),
            "in the ground after a tick from {state:?} to {next:?}"
        );
        // Nothing under the body and no speed upward: it goes along or down. In units, as a start put by hand is
        // rounded to them by the step.
        if !state.grounded && state.velocity[1] <= 0.0 {
            let rose = (state.position.to(&next.position)[1] * METRE as f32).round();
            assert!(rose <= 0.0, "a tick without footing rose {rose} units, from {state:?} to {next:?}");
        }
        next
    }

    /// The states of `seconds` of ticks under one input.
    pub(super) fn run(&mut self, mut state: ActorState, input: MoveInput, seconds: f32) -> Vec<ActorState> {
        let ticks = (seconds * self.hz as f32).round() as usize;
        (0..ticks)
            .map(|_| {
                state = self.step(&state, input);
                state
            })
            .collect()
    }

    pub fn promotes(&mut self, state: &ActorState) -> bool {
        let reach = Reach::of(&self.habitus, self.hz, self.limit);
        let borne = rests_on(&mut self.cells, &reach, &state.position, self.ground);
        assert_eq!(self.cells.outside(), 0, "read past the reach, asked about {state:?}");
        borne
    }
}

#[test]
fn a_walk_down_a_slope_is_on_the_ground_in_every_tick() {
    // Down toward x at 40 degrees, walked on the diagonal; then with a wall of cubes along x that stops the other leg.
    let slope = || under(|x, _| 24.0 - x * tan(40.0));
    let mut walled = slope();
    for x in -4..40 {
        for y in -16..40 {
            walled.set_mark([x, y, 20], Some(Mark::Whole));
        }
    }
    for (name, ground, hz) in [("open", slope(), 30), ("walled", walled, 30)] {
        let start = lie(&ground, &player(), [2.0, 12.0, 8.0]);
        let mut world = World::new(&ground, player(), hz);
        let states = world.run(start, ahead(EAST / 2), 1.0);
        for (tick, state) in states.iter().enumerate() {
            assert!(state.grounded, "{name}, tick {tick}: {state:?}");
        }
        let end = metres(states.last().expect("ticks"));
        assert!(end[0] > 4.0 && end[1] < metres(&start)[1] - 2.0, "{name}: walked down to {end:?}");
        if name == "walled" {
            assert!(end[2] < 10.0 - player().radius + 1e-3, "the wall stopped z: {end:?}");
        }
    }
}

#[test]
fn a_narrow_passage_is_walked_as_fast_as_open_ground() {
    let habitus = player();
    // A floor rising 45 degrees and a roof that leaves the box, which reaches down the slope by its width, 2 cm.
    let gap = f64::from(2.0 * habitus.radius + habitus.height + 0.02) / f64::from(VOXEL_METRES);
    // The depth along the height over the floor, straight between the corners it is kept at.
    let passage = ground_of([-2; 3], [4; 3], |[x, y, _]| {
        let over = y - x;
        if over <= 0.0 {
            -over
        } else if over <= 4.0 {
            (4.0 - gap) * over / 4.0
        } else {
            over - gap
        }
    });
    let open = under(|x, _| x);
    for (yaw, from) in [(EAST, 6.0), (WEST, 12.0)] {
        let mut gone = [0.0_f32; 2];
        for (ground, gone) in [&passage, &open].into_iter().zip(&mut gone) {
            // Just over where the uphill side of the box rests.
            let start = lie(ground, &habitus, [from, from + habitus.radius + 0.005, 4.0]);
            let mut world = World::new(ground, habitus, 30);
            let states = world.run(start, ahead(yaw), 1.0);
            *gone = (metres(states.last().expect("ticks"))[0] - from).abs();
        }
        assert!(gone[0] >= 0.9 * gone[1] && gone[1] > 3.0, "yaw {yaw}: {gone:?} in the passage and in the open");
    }
}

#[test]
fn a_slope_of_49_degrees_bears_at_every_rate_and_one_of_51_never() {
    let habitus = MorkHabitus { air_acceleration: 0.0, ..player() };
    for degrees in [49.0, 51.0] {
        let ground = under(|x, _| 8.0 + x * tan(degrees));
        let start = lie(&ground, &habitus, [6.0, 14.0, 4.0]);
        for hz in RATES {
            let mut world = World::new(&ground, habitus, hz);
            let states = world.run(start, still(), 0.5);
            assert_eq!(world.promotes(&start), degrees < 50.0, "{degrees} at {hz} Hz");
            for state in &states {
                assert_eq!(state.grounded, degrees < 50.0, "{degrees} at {hz} Hz: {state:?}");
            }
            let end = states.last().expect("ticks");
            let sunk = metres(&start)[1] - metres(end)[1];
            if degrees < 50.0 {
                assert_eq!(metres(end), metres(&start), "{degrees} at {hz} Hz");
            } else {
                // A slide with nothing to brake it: g sin² t² / 2, give or take a tick's fall at the speed it has.
                let sine = degrees.to_radians().sin() as f32;
                let fell = habitus.gravity * sine * sine * 0.5 * 0.5 / 2.0;
                let tick = habitus.gravity * sine * sine * 0.5 / hz as f32;
                assert!((sunk - fell).abs() <= fell / 100.0 + tick, "{hz} Hz: sunk {sunk}, a slide sinks {fell}");
            }
        }
    }
}

/// A place where two faces meet, what it is called, where an actor is let down and whether it is borne there.
struct Crease {
    name: String,
    ground: Store,
    from: [f32; 3],
    bears: bool,
}

/// Gullies, wedges and steep ground against a wall of cubes.
fn creases() -> Vec<Crease> {
    let mut out = Vec::new();
    // Along x, its line rising toward x, its middle at voxel 8.
    let gully = |line: f64, side: f64| under(move |x, z| 4.0 + x * tan(line) + (z - 8.0).abs() * tan(side));
    for side in [60.0, 75.0] {
        for line in [0.0, 5.0, 49.0, 51.0] {
            let name = format!("a gully down {line} with sides of {side}");
            out.push(Crease { name, ground: gully(line, side), from: [4.0, 0.0, 4.02], bears: line < 50.0 });
        }
    }
    // Falling into a wall whose side is at voxel 12, and running down along it.
    for line in [0.0, 51.0] {
        let mut ground = under(move |x, z| 16.0 + x * tan(line) - (z - 12.0) * tan(60.0));
        for x in -16..48 {
            for y in -32..64 {
                ground.set_mark([x, y, 12], Some(Mark::Whole));
            }
        }
        let name = format!("steep ground at a wall, down {line}");
        out.push(Crease { name, ground, from: [4.0, 0.0, 5.6], bears: line < 50.0 });
    }
    out
}

#[test]
fn a_body_is_borne_where_the_way_it_would_slide_is_no_steeper_than_the_limit() {
    let habitus = player();
    for Crease { name, ground, mut from, bears } in creases() {
        // From a little over what is under the place.
        from[1] = (8..80)
            .map(|quarter_metres| quarter_metres as f32 / 4.0)
            .find(|&y| {
                let mut cells = Cells::new(LIMIT);
                !overlaps(&mut cells, &habitus, &position([from[0], y, from[2]]), &ground)
            })
            .expect("open somewhere over it")
            + 0.3;
        for hz in RATES {
            let mut world = World::new(&ground, habitus, hz);
            let start = ActorState { position: position(from), ..ActorState::default() };
            // Thrown in as well, from higher up, so that a fall of metres is turned again and again in one tick.
            for down in [10.0, 50.0] {
                let high = start.position.moved([0.0, 2.0, 0.0]).expect("a place");
                world.run(ActorState { position: high, velocity: [3.0, -down, 1.0], ..start }, still(), 0.3);
            }
            let states = world.run(start, still(), 0.6);
            let end = *states.last().expect("ticks");
            let at = format!("{name} at {hz} Hz: {end:?}");
            assert_eq!(world.promotes(&end), bears, "promotion, {at}");
            let jumped = world.step(&end, jumping());
            if bears {
                assert!(end.grounded, "{at}");
                assert!(states[states.len() * 3 / 4..].iter().all(|s| s.position == end.position), "stands, {at}");
                assert!(metres(&jumped)[1] > metres(&end)[1], "a jump rises, {at}: {jumped:?}");
            } else {
                assert!(states.iter().all(|s| !s.grounded), "never borne, {at}");
                assert!(metres(&jumped)[1] < metres(&end)[1], "no jump, {at}: {jumped:?}");
            }
        }
    }
}

#[test]
fn a_gully_between_steep_sides_is_walked_up_where_its_line_is_within_the_limit() {
    let habitus = player();
    for line in [5.0, 49.0, 51.0] {
        let ground = under(|x, z| 4.0 + x * tan(line) + (z - 8.0).abs() * tan(60.0));
        // On the line's own height, plus what the box's width takes of the sides.
        let start = lie(&ground, &habitus, [3.0, (2.0 + 3.0 * tan(line) + 1.0) as f32, 4.0]);
        let mut world = World::new(&ground, habitus, 30);
        let states = world.run(start, ahead(EAST), 0.6);
        let gone = metres(states.last().expect("ticks"))[0] - 3.0;
        if line < 50.0 {
            assert!(gone > 2.0, "up {line}: {gone} m");
            assert!(states.iter().all(|s| s.grounded), "up {line}: {states:?}");
        } else {
            assert!(gone < 0.1, "up {line}: {gone} m");
        }
    }
}

#[test]
fn a_body_that_stands_on_two_things_is_borne_by_what_its_feet_meet() {
    let habitus = player();
    // A ridge along x at voxel 8 whose sides are too steep, under one side of the box.
    let ridge = under(|_, z| 16.0 - (z - 8.0).abs() * tan(60.0));
    // Steep ground with a cube in it under one corner.
    let mut cube = under(|x, _| 8.0 - (x - 8.0) * tan(60.0));
    for z in 7..9 {
        cube.set_mark([7, 9, z], Some(Mark::Whole));
    }
    // Level ground and a steep face beside it.
    let flat_and_steep = under(|x, _| 8.0 - (x - 8.0).max(0.0) * tan(60.0));
    for (name, ground, from) in [
        ("a ridge", &ridge, [4.0, 9.0, 4.2]),
        ("a cube", &cube, [4.2, 6.0, 4.0]),
        ("level and steep", &flat_and_steep, [4.2, 5.0, 4.0]),
    ] {
        let start = lie(ground, &habitus, from);
        let mut world = World::new(ground, habitus, 30);
        assert!(world.promotes(&start), "{name}");
        for state in world.run(start, still(), 0.5) {
            assert!(state.grounded && state.position == start.position, "{name}: {state:?}");
        }
    }
}

#[test]
fn a_slope_of_49_degrees_is_walked_up_on_eight_headings_and_one_of_51_is_not() {
    let habitus = player();
    for degrees in [49.0, 51.0] {
        for heading in 0..8_u16 {
            let yaw = heading * (EAST / 2);
            let (sin, cos) = crate::movement::heading_sin_cos(yaw);
            let (sin, cos) = (f64::from(sin), f64::from(cos));
            let ground = under(|x, z| 8.0 + ((x - 8.0) * sin + (z - 8.0) * cos) * tan(degrees));
            let start = lie(&ground, &habitus, [4.0, 7.0, 4.0]);
            let mut world = World::new(&ground, habitus, 30);
            let states = world.run(start, ahead(yaw), 0.5);
            let rose = metres(states.last().expect("ticks"))[1] - metres(&start)[1];
            if degrees < 50.0 {
                assert!(rose > 1.5 && states.iter().all(|s| s.grounded), "{degrees} at {yaw}: rose {rose}");
            } else {
                assert!(rose <= 0.0, "{degrees} at {yaw}: rose {rose}");
            }
        }
    }
}

/// Every part that rose, from where to where, in units.
#[derive(Default)]
struct Lifts(Vec<([i32; 3], [i32; 3])>);

impl Watch for Lifts {
    fn lifted(&mut self, from: [i32; 3], to: [i32; 3]) {
        self.0.push((from, to));
    }
}

/// The highest the body's feet rest at over the place, from a chunk at the origin.
fn rest_height(cells: &mut Cells, ground: &Store, body: BodyBox, [x, from, z]: [i32; 3]) -> i32 {
    let at = body.at([x, from, z]);
    let mut bounds = at;
    bounds.low[1] -= 2 * METRE;
    cells.gather(ground, crate::world::ChunkPos::new(0, 0, 0), &bounds).expect("a few cells");
    from + cells.sweep(&at, Axis::Y, -2 * METRE).moved
}

/// Holds a walk, by its states, to both bounds of the limit: the height gained over the whole of it, whatever gained
/// it, and no stretch of what was climbed by more than an eighth of a metre over it. Stretches are of the ground
/// itself, read along every part that rose.
fn holds_the_limit(
    ground: &Store,
    habitus: &MorkHabitus,
    states: &[ActorState],
    lifts: &[([i32; 3], [i32; 3])],
    said: &str,
) {
    let body = BodyBox::new(habitus.radius, habitus.height);
    let mut cells = Cells::new(LIMIT);
    let slope = tan(50.0);
    let (mut gained, mut way) = (0.0, 0.0);
    for pair in states.windows(2) {
        let by = pair[0].position.to(&pair[1].position).map(|m| (f64::from(m) * f64::from(METRE)).round());
        gained += by[1].max(0.0);
        way += by[0].abs() + by[2].abs();
    }
    // A unit for each part that rose, for the rounding of its two ends.
    let slack = lifts.iter().filter(|(from, to)| to[1] > from[1]).count() as f64;
    assert!(gained <= slope * way + slack, "{said} gained {gained} over a way of {way}");
    // The most a stretch that ends here is over the limit, carried on from the parts before.
    let mut over = 0.0_f64;
    for &(from, to) in lifts {
        let along = [to[0] - from[0], to[2] - from[2]];
        let length = f64::from(along[0].abs() + along[1].abs());
        // As high as the part was lifted, where the way along it was clear.
        let top = from[1] + (length * slope) as i32 + 2;
        let mut last = from[1];
        for i in 1..=8 {
            let place = [from[0] + along[0] * i / 8, top, from[2] + along[1] * i / 8];
            // A walker does not go down into what a part passes over.
            let floor = from[1].min(to[1]);
            let height = if i == 8 { to[1] } else { rest_height(&mut cells, ground, body, place).max(floor) };
            over = (over + f64::from(height - last) - slope * length / 8.0).max(0.0);
            assert!(over <= f64::from(METRE) / 8.0, "a stretch of {said} is {over} units over, at {from:?} to {to:?}");
            last = height;
        }
    }
}

/// Ground whose corners stand at heights of their own, up to 10 voxels apart.
fn rough(salt: u64) -> Store {
    under(move |x, z| {
        let mut own = Rng(salt ^ ((x as i64 as u64) << 32 ^ (z as i64 as u64 & 0xffff_ffff)) | 1);
        own.next();
        8.0 + f64::from(own.to(80)) / 8.0
    })
}

#[test]
fn a_turn_takes_no_more_sideways_than_the_fall_has_left_to_give() {
    // A walk off a long random run: it comes down on slopes that turn it further each time than the last.
    let ground = rough(268_303_237_061_422);
    let habitus = striding(0.17);
    let mut world = World::new(&ground, habitus, 30);
    let mut state = lie(&ground, &habitus, [9.9, 9.0, 7.5]);
    for _ in 0..8 {
        state = world.watched(&state, ahead(1795), &mut ());
    }
}

#[test]
fn a_turn_given_up_costs_no_way_sideways() {
    // A walk off a long random run: it comes off what bears it, and in the ninth tick's fall a turn that would rise
    // is given up before one that is taken.
    let ground = rough(600_601_674_173);
    let habitus = striding(1.0);
    let mut world = World::new(&ground, habitus, 30);
    let mut state = lie(&ground, &habitus, [3.1, 9.0, 5.6]);
    for _ in 0..8 {
        state = world.watched(&state, ahead(1914), &mut ());
    }
    let next = world.watched(&state, ahead(1914), &mut ());
    let [x, _, z] = [0, 1, 2].map(|i| metres(&next)[i] - metres(&state)[i]);
    assert!(x.hypot(z) > 0.02, "went {} m, from {state:?} to {next:?}", x.hypot(z));
}

#[test]
fn a_fast_walk_into_steep_ground_is_not_thrown_up_it() {
    // A walk off a long random run: it comes off what bears it at speed and against a face that leans back.
    let ground = rough(9_650_409_399_571);
    let habitus = striding(1.0);
    let mut world = World::new(&ground, habitus, 30);
    let (mut states, mut lifts) = (vec![lie(&ground, &habitus, [9.2, 9.0, 9.3])], Lifts::default());
    for _ in 0..8 {
        let state = world.watched(states.last().expect("the start"), ahead(23_498), &mut lifts);
        states.push(state);
    }
    holds_the_limit(&ground, &habitus, &states, &lifts.0, "the fast walk");
    assert!(states.iter().all(|s| s.velocity[1] <= 0.0), "{states:?}");
}

#[test]
fn a_walk_over_steep_broken_ground_climbs_no_faster_than_the_limit() {
    let seed = seed(5);
    let mut r = Rng(seed);
    let mut lifts_seen = 0;
    // The review's cell, whose corners stand at 0, 3, 1.5 and 3 m, once and after itself; and ground of random heights.
    let patch = |x: f64, z: f64| {
        let (i, j) = ((x / 4.0).floor() as i64 & 1, (z / 4.0).floor() as i64 & 1);
        [[0.0, 6.0], [3.0, 6.0]][usize::try_from(j).expect("a bit")][usize::try_from(i).expect("a bit")]
    };
    let mut grounds = vec![under(|x, z| 8.0 + patch(x, z))];
    for _ in 0..3 * scale() {
        grounds.push(rough(r.next()));
    }
    for (n, ground) in grounds.iter().enumerate() {
        for leg in [0.17, 1.0] {
            let habitus = striding(leg);
            let mut world = World::new(ground, habitus, 30);
            for walk in 0..12 {
                let from = [3.0 + r.to(80) as f32 / 10.0, 9.0, 3.0 + r.to(80) as f32 / 10.0];
                if overlaps(&mut world.cells, &habitus, &position(from), ground) {
                    continue;
                }
                let start = lie(ground, &habitus, from);
                let yaw = r.to(65_536) as u16;
                let (mut states, mut lifts) = (vec![start], Lifts::default());
                for _ in 0..8 {
                    let state = world.watched(states.last().expect("the start"), ahead(yaw), &mut lifts);
                    states.push(state);
                    let [x, _, z] = metres(&state);
                    if !(0.0..16.0).contains(&x) || !(0.0..16.0).contains(&z) {
                        break;
                    }
                }
                holds_the_limit(ground, &habitus, &states, &lifts.0, &format!("walk {walk} of {leg} m on ground {n}"));
                lifts_seen += lifts.0.len();
            }
        }
    }
    println!("seed {seed}: {lifts_seen} lifts");
    assert!(lifts_seen > 200, "{lifts_seen}");
}

/// The facets of the ground within `within` units of the box, by how they grow.
pub(super) fn touching(
    cells: &mut Cells,
    ground: &Store,
    habitus: &MorkHabitus,
    state: &ActorState,
    within: i32,
) -> Vec<[i32; 3]> {
    within_sides(cells, ground, habitus, state, [[within; 3]; 2])
}

/// The facets of the ground within reach of the box, by how they grow: so many units past its low and its high side
/// of each axis.
fn within_sides(
    cells: &mut Cells,
    ground: &Store,
    habitus: &MorkHabitus,
    state: &ActorState,
    [low, high]: [[i32; 3]; 2],
) -> Vec<[i32; 3]> {
    // In the position's own chunk, as metres from the world's origin lose units.
    let feet = state.position.offset.map(|m| (f64::from(m) * f64::from(METRE)).round() as i32);
    let mut body = BodyBox::new(habitus.radius, habitus.height).at(feet);
    for i in 0..3 {
        body.low[i] -= low[i];
        body.high[i] += high[i];
    }
    let [x, y, z] = state.position.chunk;
    cells.gather(ground, crate::world::ChunkPos::new(x, y, z), &body).expect("a few cells");
    let mut out = Vec::new();
    cells.each_piece(&body, |piece| {
        if let super::cells::Piece::Field { shape, clip, asks, .. } = piece {
            for t in 0..super::depth::TETRAHEDRA {
                let filled = super::depth::greatest(shape.low_depth, shape.grows[t], t, &clip, None);
                if asks >> t & 1 != 0 && filled.is_some_and(|g| g.depth > 0) {
                    out.push(shape.grows[t]);
                }
            }
        }
    });
    out
}

/// The facets a body that stands where it was asked to walk toward `yaw` may stand for.
fn standing_at(
    cells: &mut Cells,
    ground: &Store,
    habitus: &MorkHabitus,
    state: &ActorState,
    yaw: u16,
) -> Vec<[i32; 3]> {
    // Touching on every side. A climb that stops short of what refuses it does so only toward what it was asked into.
    let turn = f64::from(yaw) / 65_536.0 * std::f64::consts::TAU;
    let mut sides = [[2; 3]; 2];
    for (axis, way) in [(0, turn.sin()), (2, turn.cos())] {
        // A heading along one axis asks for none of the other, though the sine of half a turn is not quite 0.
        if way.abs() > 1e-9 {
            sides[usize::from(way > 0.0)][axis] = shortest_try(1);
        }
    }
    within_sides(cells, ground, habitus, state, sides)
}

#[test]
fn a_steep_face_behind_a_body_is_no_reason_for_it_to_stand() {
    // Ground that rises at 20 degrees toward x, and behind x = 4 m at 60 the other way. The body lies on the gentle side
    // with the steep face 5 mm behind its box.
    let ground = under(|x, _| 8.0 + if x < 8.0 { (8.0 - x) * tan(60.0) } else { (x - 8.0) * tan(20.0) });
    let habitus = player();
    let state = lie(&ground, &habitus, [4.2, 5.0, 8.0]);
    let mut cells = Cells::new(LIMIT);
    let steep = |yaw: u16, cells: &mut Cells| {
        standing_at(cells, &ground, &habitus, &state, yaw).iter().any(|&g| !LIMIT.holds(g))
    };
    assert!(steep(49_152, &mut cells), "asked into the steep face: {state:?}");
    assert!(!steep(16_384, &mut cells), "asked up the gentle rise: {state:?}");
}

/// What ended the legs of a tick.
#[derive(Default)]
struct Ends(Vec<[i32; 3]>);

impl Watch for Ends {
    fn ended(&mut self, face: Face) {
        if let Face::Facet(grows) = face {
            self.0.push(grows);
        }
    }
}

/// A tick of a walk that made no way.
struct Slow {
    state: ActorState,
    /// The facets it may stand for where it was, and those that ended its legs.
    facets: Vec<[i32; 3]>,
    /// The tick came down onto what bears it. It has no walk of its own: it goes by what the fall before left of the
    /// speed, which the faces it fell along may have taken, so nothing need have met it.
    lands: bool,
}

/// Starts straight walks of 4 s over an untouched patch without a jump, and says of each that stood for 0.7 s every
/// tick of that time. The starts are in the patch's middle, far enough from its sides for the walk.
fn held_up(patch: &Patch, habitus: MorkHabitus, walks: i32, r: &mut Rng) -> Vec<Vec<Slow>> {
    let ground = patch.store(false);
    let [x, y, z] = patch.origin.map(|c| c as f32 * VOXEL_METRES);
    let mut world = World::new(&ground, habitus, 30);
    let mut out = Vec::new();
    let mut started = 0;
    while started < walks {
        let from = [
            x + 8.0 + r.to(160) as f32 / 10.0,
            y + patch.height as f32 * VOXEL_METRES,
            z + 8.0 + r.to(160) as f32 / 10.0,
        ];
        let mut state = ActorState { position: position(from), ..ActorState::default() };
        if overlaps(&mut world.cells, &habitus, &state.position, &ground) {
            continue;
        }
        for _ in 0..90 {
            state = world.step(&state, still());
        }
        if !state.grounded {
            continue;
        }
        started += 1;
        let yaw = r.to(65_536) as u16;
        let mut slow = Vec::new();
        for _ in 0..90 {
            let mut ends = Ends::default();
            let next = world.watched(&state, ahead(yaw), &mut ends);
            let [dx, _, dz] = state.position.to(&next.position);
            let [px, _, pz] = metres(&next);
            let lands = !state.grounded && next.grounded;
            state = next;
            if dx.hypot(dz) < habitus.walk_speed / 300.0 {
                let mut facets = standing_at(&mut world.cells, &ground, &habitus, &state, yaw);
                facets.extend(ends.0);
                slow.push(Slow { state, facets, lands });
            } else {
                slow.clear();
            }
            if slow.len() == 21 {
                out.push(std::mem::take(&mut slow));
                break;
            }
            if !(x + 2.0..x + 30.0).contains(&px) || !(z + 2.0..z + 30.0).contains(&pz) {
                break;
            }
        }
    }
    out
}

#[test]
fn a_walk_into_a_steep_side_from_a_slope_goes_along_the_side() {
    // Places off long random runs: on a slope within the limit, walking at a slant into a side past it. The parts of
    // a climb get shorter before the side until one is a crawl, cut short by the side itself or given up for it, and
    // the side is then what stands there. Each place: its chunk, the feet, the heading and the side as it grows.
    let ground = CALM.store(false);
    let places = [
        (player(), [9, -2, 28], [3.952_028_3, 3.640_879_6, 4.542_688_4], 65_451, [-895.0, 1199.0]),
        (kind("zombie_1"), [9, -2, 28], [2.407_135, 2.045_192_7, 2.606_329], 64_796, [-895.0, 865.0]),
    ];
    for (habitus, chunk, offset, yaw, [x, z]) in places {
        let wished = crate::movement::wanted_velocity(habitus.walk_speed, ahead(yaw));
        let start = ActorState {
            position: MorkPosition { chunk, offset },
            velocity: [wished[0], 0.0, wished[1]],
            grounded: true,
            ..ActorState::default()
        };
        let end = *World::new(&ground, habitus, 30).run(start, ahead(yaw), 0.5).last().expect("ticks");
        let [dx, _, dz] = start.position.to(&end.position);
        // The walk's share along the side, of which half is asked.
        let along = (wished[0] * z - wished[1] * x).abs() / f32::hypot(x, z);
        assert!(dx.hypot(dz) > along * 0.5 / 2.0, "{dx} and {dz} of {along} m a second: {end:?}");
    }
}

#[test]
fn a_crawl_cut_short_by_a_side_is_ended_by_the_side() {
    // Off a long random run: into the corner of two sides, up a slope within the limit, where a part of the climb is a
    // crawl because a side stops it short, and the part is kept.
    let habitus = player();
    let start = ActorState {
        position: MorkPosition { chunk: [8, -2, 27], offset: [7.971_292_5, 1.636_515_6, 1.947_487_8] },
        velocity: [-4.786_229_6, 0.0, -1.446_376_6],
        grounded: true,
        ..ActorState::default()
    };
    let ground = CALM.store(false);
    let mut ends = Ends::default();
    World::new(&ground, habitus, 30).watched(&start, ahead(46_091), &mut ends);
    // One stop a leg: of x, of z and of what was left along the side. The first is the side that cut x's climb
    // short, and not the slope it was climbing.
    assert_eq!(ends.0.len(), 3, "ended by {:?}", ends.0);
    assert!(!LIMIT.holds(ends.0[0]), "ended by {:?}", ends.0);
}

#[test]
fn a_walk_goes_up_a_slope_steeper_than_the_facet_before_it() {
    // Places off long random runs on calm ground, within the limit all round, where a climb held to the slope of the
    // facet it met would stand. The suite's random walks come to none.
    let habitus = player();
    let ground = CALM.store(false);
    for (chunk, offset, yaw) in [
        ([9, -2, 28], [0.183_178_9, 6.881_157, 5.949_278], 50_343),
        ([8, -1, 27], [3.171_478_3, 4.871_355, 7.998_54], 50_509),
    ] {
        let wished = crate::movement::wanted_velocity(habitus.walk_speed, ahead(yaw));
        let start = ActorState {
            position: MorkPosition { chunk, offset },
            velocity: [wished[0], 0.0, wished[1]],
            grounded: true,
            ..ActorState::default()
        };
        let end = *World::new(&ground, habitus, 30).run(start, ahead(yaw), 0.5).last().expect("ticks");
        let [dx, _, dz] = start.position.to(&end.position);
        assert!(dx.hypot(dz) > habitus.walk_speed * 0.5 / 2.0, "{dx} and {dz} in half a second: {end:?}");
    }
}

#[test]
fn a_walk_on_calm_ground_stops_only_at_a_facet_past_the_limit() {
    let seed = seed(3);
    let mut r = Rng(seed);
    let walks = 40 * scale();
    for (name, habitus) in [("player", player()), ("zombie_1", kind("zombie_1"))] {
        let held = held_up(&CALM, habitus, walks, &mut r);
        println!("seed {seed}: {name} held up in {} of {walks}", held.len());
        for (tick, Slow { state, facets, lands }) in held.iter().flat_map(|walk| walk.iter().enumerate()) {
            if *lands {
                continue;
            }
            let steep = |&g: &[i32; 3]| !LIMIT.holds(g);
            assert!(facets.iter().any(steep), "{name} stands at {state:?}, slow tick {tick}, with only {facets:?}");
        }
    }
}

#[test]
fn a_body_pressed_on_steep_ground_turned_from_the_axes_goes_along_it() {
    let habitus = player();
    // A level floor of cubes and, out of it, ground that rises at 60 degrees toward a heading 30 degrees off x.
    let up: (f64, f64) = (30.0_f64.to_radians().cos(), 30.0_f64.to_radians().sin());
    let mut ground = under(|x, z| 8.0 + ((x - 10.0) * up.0 + (z - 10.0) * up.1) * tan(60.0));
    for x in -8..24 {
        for z in -8..24 {
            ground.set_mark([x, 7, z], Some(Mark::Whole));
        }
    }
    // Pressed into the face, at several angles to it from both sides of the way up.
    for turn in [45.0_f64, -45.0, 10.0, -10.0, 20.0, -20.0] {
        let heading = (90.0 - 30.0 + turn) / 360.0 * 65_536.0;
        let yaw = heading as u16;
        let start = lie(&ground, &habitus, [4.0, 6.0, 4.0]);
        let mut world = World::new(&ground, habitus, 30);
        let states = world.run(start, ahead(yaw), 1.0);
        let [from, to] = [states[14], states[29]].map(|s| metres(&s));
        let (dx, dz) = (f64::from(to[0] - from[0]), f64::from(to[2] - from[2]));
        let along = (dz * up.0 - dx * up.1).abs();
        // Half a second, in which the walk's share along the face is its sine.
        let share = 2.5 * turn.to_radians().sin().abs();
        assert!(along > 0.9 * share, "turned {turn}: {along} m along, from {from:?} to {to:?}");
    }
}

#[test]
fn a_fall_onto_steep_ground_slides_to_its_foot_and_stands() {
    let habitus = player();
    let ground = under(|x, _| 8.0 + (x - 8.0).max(0.0) * tan(60.0));
    let mut world = World::new(&ground, habitus, 30);
    let start = ActorState { position: position([6.0, 9.0, 4.0]), ..ActorState::default() };
    let states = world.run(start, still(), 2.0);
    let end = states.last().expect("ticks");
    let [x, y, _] = metres(end);
    assert!(end.grounded && x <= 4.0 + habitus.radius + 0.05 && (y - 4.0).abs() < 0.05, "{end:?}");
}

#[test]
fn a_fall_into_a_gully_against_a_wall_never_gains_height() {
    // Two slopes whose shared line runs down to the far corner, where a wall of cubes stands across one axis: the
    // fall's two axes are stopped at different times.
    let habitus = MorkHabitus { radius: 0.25, ..player() };
    let dt = crate::movement::step_seconds(30);
    for (mirrored, swapped) in [(false, false), (false, true), (true, false), (true, true)] {
        // The case in the frame of the first: metres x and z, and back.
        let turned = move |x: f64, z: f64| {
            let (x, z) = if swapped { (z, x) } else { (x, z) };
            if mirrored { (2.5 - x, 2.5 - z) } else { (x, z) }
        };
        let mut ground = under(|x, z| {
            let (x, z) = turned(x / 2.0, z / 2.0);
            2.0 * (1.5 - x - z + 2.0 * (x - z).abs())
        });
        let wall = if mirrored { 1 } else { 3 };
        for along in -8..24 {
            for y in 0..16 {
                let voxel = if swapped { [wall, y, along] } else { [along, y, wall] };
                ground.set_mark(voxel, Some(Mark::Whole));
            }
        }
        let start = ActorState {
            position: position([1.25, 0.125, 1.25]),
            velocity: [0.0, -48.75 + habitus.gravity * dt, 0.0],
            ..ActorState::default()
        };
        let end = World::new(&ground, habitus, 30).step(&start, still());
        let y = metres(&end)[1];
        assert!((-0.001..=0.001).contains(&y), "mirrored {mirrored}, swapped {swapped}: ends at {y} m, {end:?}");
    }
}

#[test]
fn a_fall_beside_a_wall_gets_down_along_it() {
    // Ground at 60 degrees that falls toward x and z alike, and a wall of cubes across z.
    let each = tan(60.0) / 2.0_f64.sqrt();
    let mut ground = under(|x, z| 24.0 - (x + z - 12.0) * each);
    for x in -16..48 {
        for y in -32..64 {
            ground.set_mark([x, y, 12], Some(Mark::Whole));
        }
    }
    let habitus = player();
    let mut world = World::new(&ground, habitus, 30);
    let start = ActorState { position: position([2.0, 14.0, 6.0 - habitus.radius]), ..ActorState::default() };
    let states = world.run(start, still(), 1.5);
    let landed = states.iter().position(|s| s.velocity[0] > 0.5).expect("it reaches the ground and slides");
    for pair in states[landed..].windows(2) {
        let [from, to] = [metres(&pair[0]), metres(&pair[1])];
        assert!(to[0] > from[0] && to[1] < from[1], "along the wall and down: {from:?} to {to:?}");
    }
    let end = metres(states.last().expect("ticks"));
    assert!(end[1] < metres(&states[landed])[1] - 2.0, "{end:?}");
}

#[test]
fn a_walk_does_not_get_onto_a_steep_piece_that_follows_an_easy_one() {
    // Every four voxels along x the ground rises by turns at 45 and 55 degrees.
    let height = |x: f64| {
        let pieces = (x / 4.0).floor();
        (0..pieces.max(0.0) as u32).fold(0.0, |sum, i| sum + 4.0 * tan([45.0, 55.0][i as usize % 2]))
            + (x - 4.0 * pieces) * tan([45.0, 55.0][(pieces as i64).rem_euclid(2) as usize])
    };
    let ground = under(|x, _| height(x));
    let habitus = player();
    let foot = 2.0;
    let mut world = World::new(&ground, habitus, 30);
    // From below, at a walk and in legs of a metre from several places, so that a leg lies on both pieces in every
    // share. A part may end a part's width up the steep one.
    for n in 0..8_u8 {
        let start = lie(&ground, &habitus, [0.4 + 0.15 * f32::from(n), 3.5, 4.0]);
        let habitus = if n % 2 == 0 { habitus } else { striding(1.0) };
        let mut world = World::new(&ground, habitus, 30);
        for state in world.run(start, ahead(EAST), 0.6) {
            assert!(state.grounded && metres(&state)[0] + habitus.radius < foot + 0.07, "{n}: {state:?}");
        }
    }
    // Let down onto the steep piece, it slides off it and stands on the easy one under it.
    let from = ActorState { position: position([3.0, 6.0, 4.0]), ..ActorState::default() };
    let end = *world.run(from, still(), 2.0).last().expect("ticks");
    assert!(end.grounded && metres(&end)[0] + habitus.radius < foot + 0.05, "{end:?}");
}

#[test]
fn a_steep_strip_narrower_than_a_part_is_crossed_within_the_limit() {
    // Level ground, then from 6 m 2 cm at 60 degrees, less way than a part takes (5 cm), then a gentle rise. In voxels:
    // the columns of corners up to 12 and from 16 each say their own height, and the one saying it far the more
    // strongly pushes the strip between them against the other.
    let (rise, gentle, wide) = (0.04 * tan(60.0), 0.1, 0.04);
    let (low, top) = (8.0 - rise, 8.0 + gentle);
    let steeper = gentle * wide / (rise * (4.0 - wide));
    let ground =
        ground_of([-2; 3], [4; 3], |[x, y, _]| if x <= 12.0 { 32.0 * steeper * (low - y) } else { 32.0 * (top - y) });
    let habitus = player();
    let height = |x: f32| metres(&lie(&ground, &habitus, [x - habitus.radius, 6.0, 4.0]))[1];
    for (x, expected) in [(5.0, low), (6.0, low), (6.02, 8.0), (8.0, top), (9.0, top)] {
        // A depth is held in 256ths of a voxel, and so weak a column loses some millimetres by it.
        assert!((f64::from(height(x)) - expected / 2.0).abs() < 0.005, "the ground at {x} m: {}", height(x));
    }
    let mut world = World::new(&ground, habitus, 30);
    let (mut states, mut lifts) = (vec![lie(&ground, &habitus, [5.0, 5.0, 4.0])], Lifts::default());
    for _ in 0..30 {
        let state = world.watched(states.last().expect("the start"), ahead(EAST), &mut lifts);
        states.push(state);
    }
    let end = states.last().expect("ticks");
    assert!(end.grounded && metres(end)[0] > 8.0, "{end:?}");
    holds_the_limit(&ground, &habitus, &states, &lifts.0, "the strip");
}

#[test]
fn a_walk_off_an_edge_is_on_it_until_the_last_corner_leaves() {
    let habitus = player();
    // Cubes to x = 4 m, their tops at 2 m, over level ground at the origin's height.
    let mut ground = under(|_, _| 0.0);
    for x in 0..8 {
        for z in 4..12 {
            ground.set_mark([x, 3, z], Some(Mark::Whole));
        }
    }
    let start = lie(&ground, &habitus, [2.0, 2.5, 4.0]);
    let mut world = World::new(&ground, habitus, 30);
    let mut state = start;
    let mut left = false;
    for _ in 0..30 {
        state = world.step(&state, ahead(EAST));
        let on = metres(&state)[0] - habitus.radius < 4.0;
        assert_eq!(state.grounded, on && !left, "{state:?}");
        left |= !on;
        if left {
            break;
        }
    }
    assert!(left, "walked off: {state:?}");
    // A leg of a metre off it ends in the air.
    let mut world = World::new(&ground, striding(1.0), 30);
    let near = lie(&ground, &habitus, [3.8, 2.5, 4.0]);
    let next = world.step(&near, ahead(EAST));
    assert!(!next.grounded && metres(&next)[1] > 1.9, "{next:?}");
}

#[test]
fn a_gap_is_passed_exactly_when_the_box_fits() {
    // Two walls of cubes a voxel apart, and a body two units narrower than that or two wider.
    let mut ground = under(|_, _| 8.0);
    for x in [7, 9] {
        for y in 8..12 {
            ground.set_mark([x, y, 12], Some(Mark::Whole));
        }
    }
    for (units, passes) in [(VOXEL / 2 - 1, true), (VOXEL / 2 + 1, false)] {
        let radius = units as f32 / METRE as f32;
        let habitus = MorkHabitus { radius, ..player() };
        assert_eq!(BodyBox::new(radius, habitus.height).radius, units);
        let start = lie(&ground, &habitus, [4.25, 4.5, 5.0]);
        let mut world = World::new(&ground, habitus, 30);
        let end = *world.run(start, ahead(0), 0.5).last().expect("ticks");
        assert_eq!(metres(&end)[2] > 6.6, passes, "{units}: {end:?}");
    }
}

#[test]
fn a_walk_at_the_least_speed_moves_at_the_fastest_tick() {
    let hz = crate::content::MAX_TICK_HZ;
    let habitus = MorkHabitus { walk_speed: least_speed(hz), ..player() };
    let ground = under(|_, _| 8.0);
    let start = lie(&ground, &habitus, [4.0, 4.5, 4.0]);
    let mut world = World::new(&ground, habitus, hz);
    for yaw in [0, EAST / 2, EAST, 3 * (EAST / 2), 5_000] {
        let end = *world.run(start, ahead(yaw), 0.05).last().expect("ticks");
        let [dx, _, dz] = start.position.to(&end.position);
        assert!(dx.hypot(dz) >= 40.0 / METRE as f32, "at yaw {yaw}: {dx} and {dz}");
    }
}

/// Bodies on a patch with random walks and jumps: never in the ground after a tick, and at the end none is where a
/// walk with jumps takes it nowhere.
fn roam(patch: &Patch, strewn: bool, habitus: MorkHabitus, bodies: i32, ticks: i32, r: &mut Rng) -> [i32; 2] {
    let ground = patch.store(strewn);
    let [x, y, z] = patch.origin.map(|c| c as f32 * VOXEL_METRES);
    let mut world = World::new(&ground, habitus, 30);
    let mut tried = [0; 2];
    while tried[0] < bodies {
        let from = [
            x + 8.0 + r.to(160) as f32 / 10.0,
            y + patch.height as f32 * VOXEL_METRES,
            z + 8.0 + r.to(160) as f32 / 10.0,
        ];
        let mut state = ActorState { position: position(from), ..ActorState::default() };
        if overlaps(&mut world.cells, &habitus, &state.position, &ground) {
            continue;
        }
        tried[0] += 1;
        let inside = |s: &ActorState| {
            let [px, _, pz] = metres(s);
            (x + 2.0..x + 30.0).contains(&px) && (z + 2.0..z + 30.0).contains(&pz)
        };
        let mut yaw = 0;
        for tick in 0..ticks {
            if tick % 20 == 0 {
                yaw = r.to(65_536) as u16;
            }
            let input = MoveInput { jump: r.to(20) == 0, ..ahead(yaw) };
            let next = world.step(&state, input);
            if !inside(&next) {
                break;
            }
            state = next;
        }
        // Eight headings, jumping: a body that none takes half a metre away is stuck.
        let away = (0..8_u16).any(|heading| {
            let mut probe = state;
            (0..30).any(|_| {
                probe = world.step(&probe, MoveInput { jump: true, ..ahead(heading * (EAST / 2)) });
                let [dx, _, dz] = state.position.to(&probe.position);
                dx.hypot(dz) > 0.5
            })
        });
        // On strewn ground a pit may hold a body; untouched ground holds none.
        tried[1] += i32::from(!away);
        assert!(away || strewn, "stuck on untouched {} at {state:?}", patch.name);
    }
    tried
}

#[test]
fn roaming_bodies_stay_clear_of_the_ground_and_none_sticks_on_untouched_ground() {
    let seed = seed(19);
    let mut r = Rng(seed);
    for patch in [ROUGH, CALM] {
        for strewn in [false, true] {
            for (name, habitus) in [("player", player()), ("zombie_1", kind("zombie_1"))] {
                let [bodies, stuck] = roam(&patch, strewn, habitus, 3 * scale(), 90, &mut r);
                if scale() > 1 {
                    println!("seed {seed}: {name} on {} strewn {strewn}: {stuck} of {bodies} stuck", patch.name);
                }
            }
        }
    }
}

/// The step's own sweep counter agrees with what a watch counts on every tick, looks included.
#[test]
fn the_step_counter_agrees_with_the_watch() {
    #[derive(Default)]
    struct Seen {
        sweeps: u32,
        looks: u32,
    }
    impl Watch for Seen {
        fn swept(&mut self, _: Purpose, _: &Aabb, _: Axis, _: i32, _: Sweep) {
            self.sweeps += 1;
        }
        fn looked(&mut self) {
            self.looks += 1;
        }
    }
    let mut r = Rng(seed(31));
    let mut total_looks = 0;
    for patch in [ROUGH, CALM] {
        for strewn in [false, true] {
            let ground = patch.store(strewn);
            let [x, y, z] = patch.origin.map(|c| c as f32 * VOXEL_METRES);
            for (hunts, habitus) in [(false, player()), (true, kind("zombie_1"))] {
                let reach = Reach::of(&habitus, 30, LIMIT);
                let mut cells = Cells::new(LIMIT);
                let mut started = 0;
                while started < 2 * scale() {
                    let from = [
                        x + 8.0 + r.to(160) as f32 / 10.0,
                        y + patch.height as f32 * VOXEL_METRES,
                        z + 8.0 + r.to(160) as f32 / 10.0,
                    ];
                    let mut state = ActorState { position: position(from), ..ActorState::default() };
                    if overlaps(&mut cells, &habitus, &state.position, &ground) {
                        continue;
                    }
                    started += 1;
                    let yaw = r.to(65_536) as u16;
                    for _ in 0..60 {
                        let mut seen = Seen::default();
                        let input = ahead(yaw);
                        state = if hunts {
                            step_jumping(&mut cells, &reach, &state, input, &ground, &mut seen)
                        } else {
                            step(&mut cells, &reach, &state, input, &ground, &mut seen)
                        };
                        assert_eq!(
                            cells.sweeps(),
                            seen.sweeps,
                            "counter ({}) != watch ({}) on {} strewn {strewn}",
                            cells.sweeps(),
                            seen.sweeps,
                            patch.name
                        );
                        total_looks += seen.looks;
                    }
                }
            }
        }
    }
    assert!(total_looks > 0, "expected looks to be exercised");
}
