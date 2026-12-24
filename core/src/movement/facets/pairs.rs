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
//!   body comes to stand, and a climb that tries nothing shorter may stop that far before what refuses it.
//! - **Before a cube or a cut:** a sweep of that box by as much along x or z, to the side the heading leads, meets
//!   one. No body may climb it until the step up is built, so it excuses a stop as a steep facet does.
//! - **Held fast:** from where it stands after the 900 ticks, and not from the mark short of it, that step does not
//!   get half a metre away within 30 ticks asked straight back, or does not asked to either side.

#![allow(clippy::cast_precision_loss, reason = "places on a patch a few tens of metres wide")]

use super::patches::{CALM, Patch, ROUGH, Store};
use super::reach::PART;
use super::tests::Rng;
use super::walk_tests::{LIMIT, kind, player, position, touching};
use super::*;
use crate::actors::position::MorkPosition;
use crate::content::MorkHabitus;
use crate::movement::{ActorState, MoveInput};

const HZ: u32 = 30;
const WALKS: u32 = 400;
const SETTLE: usize = 90;
const TICKS: usize = 120;
const STOPPED: usize = 21;
const CARRIED: usize = 900;
const ON: f64 = 0.25;
const AWAY: f64 = 0.5;
/// Into how many of the shortest length a climb tries its first one goes, today's step and the step's.
const SHORTEST: [i64; 2] = [8, 8];

/// Today's step, or the step as it stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum By {
    Today,
    Step,
}

const BOTH: [By; 2] = [By::Today, By::Step];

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
    fast: [u32; 2],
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
        both(&mut self.fast, other.fast);
    }

    fn said(&self) -> String {
        format!(
            "{} walks, {} apart; way {:.0} / {:.0} m, half a metre or more further {}, behind {}; held up {:?}, only \
             in the step's {}; stops {:?}, lasting {:?}; for good where the other gets on {:?}, of those before a cube \
             or cut alone {:?}, before neither that nor a steep facet {:?}, held fast {:?}",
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
            self.fast,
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
        let step = match by {
            By::Today => today::step,
            By::Step => step,
        };
        step(&mut self.cells, &self.reach, state, input, self.ground, &mut ())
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
            let Some(end) = self.stays(by, &there, input) else { continue };
            row.lasting[v] += 1;
            let other = BOTH[1 - v];
            if self.stays(other, &there, input).is_some() {
                continue;
            }
            row.for_good[v] += 1;
            // A part of 1/16 m rise along the limit's slope, as a climb's first try.
            let first = (i64::from(PART) << 16) / LIMIT.tangent();
            let near = i32::try_from(first / SHORTEST[v]).expect("under a part");
            let beside = touching(&mut self.cells, self.ground, &self.habitus, &end, near)
                .into_iter()
                .any(|grows| !LIMIT.holds(grows));
            let walled = self.walled(&end, input, near);
            row.walled[v] += u32::from(walled && !beside);
            row.not_beside[v] += u32::from(!(beside || walled));
            let back = self.gets_away(by, &end, input, 32_768);
            let aside = [16_384, 49_152].into_iter().any(|turn| self.gets_away(by, &end, input, turn));
            row.fast[v] += u32::from(!(back && aside));
            println!(
                "  for good, {}: {name}: {:?} {:?} grounded {} yaw {}; parted at tick {apart:?}, stopped at {mark}; \
                 beside a steep facet {beside}, a cube or cut {walled}, away back {back}, aside {aside} from {:?} {:?}",
                if by == By::Today { "today's" } else { "the step's" },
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
