//! Walks in pairs, today's step beside the step as it stands, run by hand:
//! `MORK_PAIRS_SEEDS=1,7 cargo test -p mork-core --lib facets::pairs -- --ignored --nocapture`.
//!
//! - **Walks.** For each seed and each of the eight rows of ground and kind, 400: a random place of a patch's inner
//!   16 m, 90 ticks of standing under today's step, then a random heading asked forward. From that one state each step
//!   walks 120 ticks at 30 Hz, without a jump, and both are cut at the tick either first leaves the patch's inner 28 m,
//!   so both walk to one tick.
//! - **Way** is the distance made good along the heading asked.
//! - **A stop.** A mark is set where a walk begins and moved on to each tick that is 0.25 m further along than the
//!   mark. Where 21 ticks pass without the mark moving, the walk stops at the mark. The stop ends when the mark moves,
//!   after which another may begin. Every stop is counted.
//! - **It lasts** where the same step, carried on from the mark's state with the same input for 900 ticks, never gets
//!   0.25 m further along.
//! - **Stands for good where the other gets on:** a lasting stop of one step from whose state, whole, the other step
//!   with the same input gets 0.25 m further along within 900 ticks. Asked alike of both.
//! - **Beside a facet past the limit:** asked of the place where the step that stands is after those 900 ticks, with
//!   the box grown on every side by the shortest length its climb tries. The mark is up to 0.25 m short of where a
//!   body comes to stand, and a climb that tries nothing shorter may stop that far before what refuses it. A body that
//!   jumps against a bank may end in the air, clear of it: so the last steep facet, cube or cut that ended a leg of the
//!   way there counts as well.
//! - **Before a cube or a cut:** a sweep of that box by as much along x or z, to the side the heading leads, meets
//!   one. No body may climb it until the step up is built, so it excuses a stop as a steep facet does.
//! - **No heading leads away:** asked of every lasting stop, from where its step stands after the 900 ticks and not
//!   from the mark short of it: at none of 16 headings does that step get half a metre away
//!   within 30 ticks.
//! - **Shut in or held fast:** such a body is held fast where a box led out from it gets half a metre away, and shut
//!   in where none does. Two boxes are led, one smaller than the body by a grid step on every side and one of the
//!   body's own size, which stays on a rim that the smaller falls off. Each goes over a grid of 1/64 m,
//!   drops to the floor at every place, rises to the next by no more than the limit's slope allows, and is asked with
//!   the ground's overlap and not with the step, so that the step's own faults do not hide a way.
//! - **In doubt:** the box can miss a way, as it may drop into a slot that the body spans, and a body crosses a narrow
//!   lip within one part that the box may not rise over. So the other step is asked at the same 16 headings from where
//!   a body shut in ends, and an end that it gets away from is told as in doubt, counted by itself and looked at.

#![allow(clippy::cast_precision_loss, reason = "places on a patch a few tens of metres wide")]

use super::Mark;
use super::patches::{CALM, Patch, ROUGH, Store};
use super::reach::{PART, PROBE};
use super::tests::Rng;
use super::walk_tests::{LIMIT, kind, lie, player, position, touching, under};
use super::*;
use crate::actors::position::MorkPosition;
use crate::content::MorkHabitus;
use crate::movement::{ActorState, MoveInput};
use std::collections::BTreeSet;

const HZ: u32 = 30;
const WALKS: u32 = 400;
const SETTLE: usize = 90;
const TICKS: usize = 120;
const STOPPED: usize = 21;
const CARRIED: usize = 900;
const ON: f64 = 0.25;
const AWAY: f64 = 0.5;
/// The headings a body that stands for good is asked: every 4096th part of a turn's 65536, from the walk's own.
const HEADINGS: u16 = 16;
/// How far up and down of a body its box is led.
const LED: i32 = 3 * METRE;
/// Into how many of the shortest length a climb tries its first one goes, today's step and the step's.
const SHORTEST: [i64; 2] = [8, 8];

/// The shortest length a climb tries, today's step's at 0 and the step's at 1: a part of 1/16 m rise along the limit's
/// slope, as its first try, in as many. A climb may stop that far before what refuses it.
pub(super) fn shortest_try(step: usize) -> i32 {
    let first = (i64::from(PART) << 16) / LIMIT.tangent();
    i32::try_from(first / SHORTEST[step]).expect("under a part")
}

/// Today's step, or the step as it stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum By {
    Today,
    Step,
}

const BOTH: [By; 2] = [By::Today, By::Step];

/// What a body that no heading leads away from is told as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Told {
    ShutIn,
    InDoubt,
    HeldFast,
}

/// The last face a leg ended against that may stop a body for good: a facet past the limit, a cube or a cut.
#[derive(Default)]
struct Met(Option<Face>);

impl Watch for Met {
    fn ended(&mut self, face: Face) {
        let stops = match face {
            Face::Facet(grows) => !LIMIT.holds(grows),
            Face::Cube(_) | Face::Cut => true,
            _ => false,
        };
        if stops {
            self.0 = Some(face);
        }
    }
}

/// What a row of one seed, or of several, came to. Pairs are today's and the step's.
#[derive(Clone, Copy, Default)]
struct Row {
    walks: u32,
    apart: u32,
    way: [f64; 2],
    further: u32,
    behind: u32,
    held_up: [u32; 2],
    only_new: u32,
    stops: [u32; 2],
    lasting: [u32; 2],
    for_good: [u32; 2],
    walled: [u32; 2],
    not_beside: [u32; 2],
    shut_in: [u32; 2],
    in_doubt: [u32; 2],
    held_fast: [u32; 2],
}

impl Row {
    fn add(&mut self, other: &Self) {
        let both = |a: &mut [u32; 2], b: [u32; 2]| *a = [a[0] + b[0], a[1] + b[1]];
        self.walks += other.walks;
        self.apart += other.apart;
        self.way = [self.way[0] + other.way[0], self.way[1] + other.way[1]];
        self.further += other.further;
        self.behind += other.behind;
        both(&mut self.held_up, other.held_up);
        self.only_new += other.only_new;
        both(&mut self.stops, other.stops);
        both(&mut self.lasting, other.lasting);
        both(&mut self.for_good, other.for_good);
        both(&mut self.walled, other.walled);
        both(&mut self.not_beside, other.not_beside);
        both(&mut self.shut_in, other.shut_in);
        both(&mut self.in_doubt, other.in_doubt);
        both(&mut self.held_fast, other.held_fast);
    }

    fn said(&self) -> String {
        format!(
            "{} walks, {} apart; way {:.0} / {:.0} m, half a metre or more further {}, behind {}; held up {:?}, only \
             in the step's {}; stops {:?}, lasting {:?}; for good where the other gets on {:?}, of those before a cube \
             or cut alone {:?}, before neither that nor a steep facet {:?}; of every lasting stop no heading leads away \
             from, shut in {:?}, in doubt {:?}, held fast {:?}",
            self.walks,
            self.apart,
            self.way[0],
            self.way[1],
            self.further,
            self.behind,
            self.held_up,
            self.only_new,
            self.stops,
            self.lasting,
            self.for_good,
            self.walled,
            self.not_beside,
            self.shut_in,
            self.in_doubt,
            self.held_fast,
        )
    }
}

struct Course<'a> {
    ground: &'a Store,
    habitus: MorkHabitus,
    reach: Reach,
    cells: Box<Cells>,
    /// The low corner of the patch along x and z, in metres.
    patch: [f32; 2],
    /// Set by a test alone: neither step moves the body, as where both share a fault.
    refused: bool,
    /// Met on the way since it was last emptied.
    met: Met,
}

/// The way from `from` to `to` along the heading of `input`.
fn along(input: MoveInput, from: &ActorState, to: &ActorState) -> f64 {
    let turn = f64::from(input.yaw) / 65536.0 * std::f64::consts::TAU;
    let way = from.position.to(&to.position);
    f64::from(way[0]) * turn.sin() + f64::from(way[2]) * turn.cos()
}

/// The ticks of the marks at which a walk stops.
fn stops(input: MoveInput, walk: &[ActorState]) -> Vec<usize> {
    let mut out = Vec::new();
    let (mut mark, mut told) = (0, false);
    for t in 1..walk.len() {
        if along(input, &walk[mark], &walk[t]) >= ON {
            (mark, told) = (t, false);
        } else if t - mark >= STOPPED && !told {
            out.push(mark);
            told = true;
        }
    }
    out
}

impl Course<'_> {
    fn step(&mut self, by: By, state: &ActorState, input: MoveInput) -> ActorState {
        if self.refused {
            return *state;
        }
        let (cells, reach, ground, met) = (&mut self.cells, &self.reach, self.ground, &mut self.met);
        match by {
            By::Today => today::step(cells, reach, state, input, ground, met),
            By::Step => step(cells, reach, state, input, ground, met),
        }
    }

    fn inside(&self, state: &ActorState) -> bool {
        let at = MorkPosition::default().to(&state.position);
        [at[0], at[2]].into_iter().zip(self.patch).all(|(c, low)| (low + 2.0..low + 30.0).contains(&c))
    }

    /// The states from `from` on: `ticks` of them, or up to the first that has left the patch's inner part.
    fn walk(&mut self, by: By, from: &ActorState, input: MoveInput, ticks: usize) -> Vec<ActorState> {
        let mut out = vec![*from];
        let mut state = *from;
        for _ in 0..ticks {
            state = self.step(by, &state, input);
            out.push(state);
            if !self.inside(&state) {
                break;
            }
        }
        out
    }

    /// Where the step stands after [`CARRIED`] ticks from `from`, and none where it got on.
    fn stays(&mut self, by: By, from: &ActorState, input: MoveInput) -> Option<ActorState> {
        let mut state = *from;
        for _ in 0..CARRIED {
            state = self.step(by, &state, input);
            if along(input, from, &state) >= ON {
                return None;
            }
        }
        Some(state)
    }

    fn gets_away(&mut self, by: By, from: &ActorState, input: MoveInput, turned: u16) -> bool {
        let input = MoveInput { yaw: input.yaw.wrapping_add(turned), ..input };
        let mut state = *from;
        (0..HZ).any(|_| {
            state = self.step(by, &state, input);
            let way = from.position.to(&state.position);
            f64::from(way[0]).hypot(f64::from(way[2])) >= AWAY
        })
    }

    /// Whether any of the headings leads away from `from`, straight back asked first.
    fn led_away(&mut self, by: By, from: &ActorState, input: MoveInput) -> bool {
        let apart = u16::MAX / HEADINGS + 1;
        (0..HEADINGS).any(|n| self.gets_away(by, from, input, 32_768_u16.wrapping_add(n * apart)))
    }

    /// What a body that no heading leads away from `end` is told as, and none where one does.
    fn told(&mut self, by: By, end: &ActorState, input: MoveInput) -> Option<Told> {
        if self.led_away(by, end, input) {
            return None;
        }
        let other = BOTH[usize::from(by == By::Today)];
        Some(if self.box_gets_out(end) {
            Told::HeldFast
        } else if self.led_away(other, end, input) {
            Told::InDoubt
        } else {
            Told::ShutIn
        })
    }

    /// Whether a box led out from where the body is gets half a metre away: one a grid step smaller than the body, or
    /// one of the body's own size.
    fn box_gets_out(&mut self, from: &ActorState) -> bool {
        let body = BodyBox::new(self.habitus.radius, self.habitus.height);
        let small = BodyBox { radius: body.radius - PROBE, height: body.height - 2 * PROBE };
        [small, body].into_iter().any(|led| self.leads_out(led, from))
    }

    #[allow(clippy::cast_possible_truncation, reason = "within a chunk")]
    fn leads_out(&mut self, led: BodyBox, from: &ActorState) -> bool {
        let feet = from.position.offset.map(|m| (f64::from(m) * f64::from(METRE)).round() as i32);
        let body = BodyBox::new(self.habitus.radius, self.habitus.height);
        let [x, y, z] = from.position.chunk;
        let away = METRE / 2;
        let mut bounds = body.at(feet);
        let side = away + 2 * PROBE;
        bounds.low = [bounds.low[0] - side, bounds.low[1] - LED, bounds.low[2] - side];
        bounds.high = [bounds.high[0] + side, bounds.high[1] + LED, bounds.high[2] + side];
        let origin = crate::world::ChunkPos::new(x, y, z);
        self.cells.gather(self.ground, origin, &bounds).expect("a few cells");
        // The floor under the box at `at`, and none where it is below what was gathered.
        let floor = |cells: &Cells, at: [i32; 3]| {
            let fallen = cells.sweep(&led.at(at), Axis::Y, bounds.low[1] - at[1]);
            (at[1] + fallen.moved > bounds.low[1]).then_some(at[1] + fallen.moved)
        };
        let rise = i32::try_from((i64::from(PROBE) * LIMIT.tangent()) >> 16).expect("under two steps");
        let nodes = i64::from(away / PROBE);
        let Some(start) = floor(&self.cells, feet) else { return true };
        // Floors within a few units of one another are one place.
        let mut seen = BTreeSet::from([(0, 0, start >> 4)]);
        let mut open = vec![(0, 0, start)];
        while let Some((i, k, y)) = open.pop() {
            for (i, k) in [(i + 1, k), (i - 1, k), (i, k + 1), (i, k - 1)] {
                for lift in [rise, rise * 3 / 4, rise / 2, rise / 4, 0] {
                    let at = [feet[0] + i * PROBE, y + lift, feet[2] + k * PROBE];
                    if self.cells.overlaps(&led.at(at)) {
                        continue;
                    }
                    if i64::from(i).pow(2) + i64::from(k).pow(2) >= nodes * nodes {
                        return true;
                    }
                    if let Some(down) = floor(&self.cells, at)
                        && seen.insert((i, k, down >> 4))
                    {
                        open.push((i, k, down));
                    }
                }
            }
        }
        false
    }

    /// One walk from `from`, which has come to stand, both ways.
    fn pair(&mut self, from: &ActorState, input: MoveInput, row: &mut Row, name: &str) {
        let walks = BOTH.map(|by| self.walk(by, from, input, TICKS));
        let last = walks[0].len().min(walks[1].len()) - 1;
        let apart = (1..=last).find(|&t| walks[0][t] != walks[1][t]);
        let way = [0, 1].map(|v| along(input, from, &walks[v][last]));
        let marks = [0, 1].map(|v| stops(input, &walks[v][..=last]));
        row.walks += 1;
        row.apart += u32::from(apart.is_some());
        row.way = [row.way[0] + way[0], row.way[1] + way[1]];
        row.further += u32::from(way[1] >= way[0] + AWAY);
        row.behind += u32::from(way[1] <= way[0] - AWAY);
        row.only_new += u32::from(marks[0].is_empty() && !marks[1].is_empty());
        for (v, by) in BOTH.into_iter().enumerate() {
            row.held_up[v] += u32::from(!marks[v].is_empty());
            row.stops[v] += u32::try_from(marks[v].len()).expect("a few stops");
            // A stop the walk itself got on from does not last: only its last can.
            let Some(&mark) = marks[v].last() else { continue };
            let there = walks[v][mark];
            self.met = Met::default();
            let Some(end) = self.stays(by, &there, input) else { continue };
            let met = self.met.0;
            row.lasting[v] += 1;
            let other = BOTH[1 - v];
            let for_good = self.stays(other, &there, input).is_none();
            let whose = if by == By::Today { "today's" } else { "the step's" };
            if let Some(told) = self.told(by, &end, input) {
                row.held_fast[v] += u32::from(told == Told::HeldFast);
                row.in_doubt[v] += u32::from(told == Told::InDoubt);
                row.shut_in[v] += u32::from(told == Told::ShutIn);
                println!(
                    "  {}, {whose}: {name}: from {:?} {:?} yaw {} to {:?} {:?}; for good where the other gets on \
                     {for_good}",
                    match told {
                        Told::HeldFast => "held fast",
                        Told::InDoubt => "in doubt",
                        Told::ShutIn => "shut in",
                    },
                    there.position.chunk,
                    there.position.offset,
                    input.yaw,
                    end.position.chunk,
                    end.position.offset,
                );
            }
            if !for_good {
                continue;
            }
            row.for_good[v] += 1;
            let near = shortest_try(v);
            let beside = touching(&mut self.cells, self.ground, &self.habitus, &end, near)
                .into_iter()
                .any(|grows| !LIMIT.holds(grows))
                || matches!(met, Some(Face::Facet(_)));
            let walled = self.walled(&end, input, near) || matches!(met, Some(Face::Cube(_) | Face::Cut));
            row.walled[v] += u32::from(walled && !beside);
            row.not_beside[v] += u32::from(!(beside || walled));
            println!(
                "  for good, {whose}: {name}: {:?} {:?} grounded {} yaw {}; parted at tick {apart:?}, stopped at \
                 {mark}; beside a steep facet {beside}, a cube or cut {walled}, last met {met:?}, ends {:?} {:?}",
                there.position.chunk,
                there.position.offset,
                there.grounded,
                input.yaw,
                end.position.chunk,
                end.position.offset,
            );
        }
    }
}

impl Course<'_> {
    /// Asked after `touching`, which gathers for it.
    #[allow(clippy::cast_possible_truncation, reason = "within a chunk")]
    fn walled(&self, state: &ActorState, input: MoveInput, near: i32) -> bool {
        let feet = state.position.offset.map(|m| (f64::from(m) * f64::from(METRE)).round() as i32);
        let body = BodyBox::new(self.habitus.radius, self.habitus.height).at(feet);
        let turn = f64::from(input.yaw) / 65536.0 * std::f64::consts::TAU;
        [(Axis::X, turn.sin()), (Axis::Z, turn.cos())].into_iter().any(|(axis, way)| {
            let by = if way < 0.0 { -near } else { near };
            matches!(self.cells.sweep(&body, axis, by).met, Some(Face::Cube(_) | Face::Cut))
        })
    }
}

/// The eight rows of one seed.
fn rows(seed: u64) -> Vec<(String, Row)> {
    let mut r = Rng(seed * 0x9e37_79b9 + 5);
    let mut out = Vec::new();
    let patches: [(&Patch, bool); 4] = [(&ROUGH, false), (&ROUGH, true), (&CALM, false), (&CALM, true)];
    for (patch, strewn) in patches {
        let ground = patch.store(strewn);
        let [x, y, z] = patch.origin.map(|c| c as f32 * 0.5);
        for (who, habitus) in [("player", player()), ("zombie_1", kind("zombie_1"))] {
            let mut course = Course {
                ground: &ground,
                habitus,
                reach: Reach::of(&habitus, HZ, LIMIT),
                cells: Box::new(Cells::new(LIMIT)),
                patch: [x, z],
                refused: false,
                met: Met::default(),
            };
            let name = format!("{}{} {who}", patch.name, if strewn { " strewn" } else { "" });
            let mut row = Row::default();
            for _ in 0..WALKS {
                let from = [
                    x + 8.0 + r.to(160) as f32 / 10.0,
                    y + patch.height as f32 * 0.5,
                    z + 8.0 + r.to(160) as f32 / 10.0,
                ];
                let mut state = ActorState { position: position(from), ..ActorState::default() };
                if overlaps(&mut course.cells, &habitus, &state.position, &ground) {
                    continue;
                }
                for _ in 0..SETTLE {
                    state = course.step(By::Today, &state, MoveInput::neutral());
                }
                let input = MoveInput {
                    forward: 127,
                    yaw: u16::try_from(r.to(65_536)).expect("under a turn"),
                    ..MoveInput::neutral()
                };
                course.pair(&state, input, &mut row, &format!("seed {seed}, {name}"));
            }
            out.push((name, row));
        }
    }
    out
}

/// A player's body of `radius` let down at `from`, where it comes to lie, and the walk asked of it.
fn let_down(ground: &Store, radius: f32, from: [f32; 3]) -> (Course<'_>, ActorState, MoveInput) {
    let mut habitus = player();
    habitus.radius = radius;
    let course = Course {
        ground,
        habitus,
        reach: Reach::of(&habitus, HZ, LIMIT),
        cells: Box::new(Cells::new(LIMIT)),
        patch: [0.0; 2],
        refused: false,
        met: Met::default(),
    };
    let state = lie(ground, &habitus, from);
    (course, state, MoveInput { forward: 127, ..MoveInput::neutral() })
}

/// Whether a heading leads that body away by the step, and whether a box gets out.
fn asked(ground: &Store, radius: f32, from: [f32; 3]) -> (bool, bool) {
    let (mut course, state, input) = let_down(ground, radius, from);
    (course.led_away(By::Step, &state, input), course.box_gets_out(&state))
}

/// Cubes to 4 m, but where `open` says otherwise of a voxel.
fn cubes(open: impl Fn([i32; 3]) -> bool) -> Store {
    let mut ground = under(|_, _| -100.0);
    for y in 4..12 {
        for z in 0..24 {
            for x in 0..24 {
                if !open([x, y, z]) {
                    ground.set_mark([x, y, z], Some(Mark::Whole));
                }
            }
        }
    }
    ground
}

#[test]
fn a_body_in_a_pit_is_shut_in() {
    // A hole two voxels by two and two deep.
    let ground = cubes(|[x, y, z]| y >= 8 || (y >= 6 && (10..12).contains(&x) && (10..12).contains(&z)));
    assert_eq!(asked(&ground, player().radius, [5.5, 3.5, 5.5]), (false, false));
}

#[test]
fn a_body_beside_a_way_only_a_smaller_box_takes_is_told_from_one_shut_in() {
    // A walled room three voxels wide with a door two voxels wide, and a body a 64th of a metre wider than the door.
    let ground = cubes(|[x, y, z]| {
        let room = (9..12).contains(&x) && (9..12).contains(&z);
        let door = (9..11).contains(&x) && (12..16).contains(&z);
        y >= 12 || (y >= 8 && (room || door))
    });
    assert_eq!(asked(&ground, 0.5 + 1.0 / 128.0, [5.25, 4.5, 5.25]), (false, true));
}

#[test]
fn a_body_on_the_rim_of_a_pit_it_spans_is_held_fast_where_both_steps_refuse() {
    // A pit a voxel square, and a body a centimetre wider than it, which only the smaller box falls into.
    let ground = cubes(|[x, y, z]| y >= 8 || (y >= 6 && x == 10 && z == 10));
    let (mut course, state, input) = let_down(&ground, 0.255, [5.25, 4.5, 5.25]);
    assert!((state.position.offset[1] - 4.0).abs() < 0.01, "on the rim: {state:?}");
    course.refused = true;
    assert_eq!(course.told(By::Step, &state, input), Some(Told::HeldFast));
}

#[test]
fn a_body_on_open_ground_is_led_away_and_so_is_its_box() {
    let ground = cubes(|[_, y, _]| y >= 8);
    assert_eq!(asked(&ground, player().radius, [5.5, 4.5, 5.5]), (true, true));
}

#[test]
#[ignore = "run by hand, with its seeds"]
fn pairs() {
    #[allow(clippy::disallowed_methods, reason = "a run by hand")]
    let seeds = std::env::var("MORK_PAIRS_SEEDS").expect("the seeds to walk, as 1,7,11");
    let seeds: Vec<u64> = seeds.split(',').map(|s| s.parse().expect("a seed")).collect();
    // Two at a time: the host is shared.
    let by_seed: Vec<Vec<(String, Row)>> = seeds
        .chunks(2)
        .flat_map(|two| {
            std::thread::scope(|scope| {
                let runs: Vec<_> = two.iter().map(|&seed| scope.spawn(move || rows(seed))).collect();
                runs.into_iter().map(|run| run.join().expect("a seed's walks")).collect::<Vec<_>>()
            })
        })
        .collect();
    let mut sums: Vec<(String, Row)> = by_seed[0].clone();
    for rows in &by_seed[1..] {
        for (sum, (_, row)) in sums.iter_mut().zip(rows) {
            sum.1.add(row);
        }
    }
    let mut all = Row::default();
    let mut kinds = [Row::default(); 2];
    for (n, (name, row)) in sums.iter().enumerate() {
        println!("{name}: {}", row.said());
        all.add(row);
        kinds[n % 2].add(row);
    }
    println!("player: {}", kinds[0].said());
    println!("zombie_1: {}", kinds[1].said());
    println!("in all: {}", all.said());
}
