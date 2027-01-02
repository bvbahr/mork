//! The cases of the oracles of steps: `BODIES` bodies in a world, each followed for some ticks.

use std::cell::RefCell;

use mork_core::actors::position::MorkPosition;
use mork_core::content::MorkHabitus;
use mork_core::movement::facets::{
    Face, Limit, Mark, Reach, Replay, bears, feet_of, position_of, rests, stand, step_actor, step_jumping_actor,
};
use mork_core::movement::{Action, ActorState, MorkMovementMode, MoveInput};
use mork_core::world::ChunkPos;
use mork_core::world::coords::{EDGE, VOXEL_METRES};

use super::bodies;
use super::cells::Cells;
use super::world::World;
use super::{Aabb, Axis, BodyBox, METRE, VOXEL};
use crate::drawn::{Case, Rng, fold};

/// What an oracle asks.
pub const FALL: usize = 0;
pub const WALK: usize = 1;
pub const STEP: usize = 2;
pub const ZOMBIE: usize = 3;
pub const PLAYER: usize = 4;
pub const STAND: usize = 5;
/// Nothing drawn: steps recorded where they were made (`super::given`).
pub const GIVEN: usize = 6;
pub const STEEP: usize = 7;

const ASKS: usize = 64;
/// Ticks that one body is followed for.
const TICKS: usize = 16;
const CHUNK: i32 = EDGE as i32 * VOXEL;

/// The words of an answer: 1 where the sweeps ran out and there is none, or for a question what is answered; then the
/// state, the sweeps made, and the reads past what may be read.
pub const ANSWER: usize = 19;
type Answer = [i32; ANSWER];

pub struct Steps<const PIECE: usize> {
    pub(super) world: World,
    pub(super) habitus: MorkHabitus,
    pub(super) tick_hz: u32,
    pub(super) limit: u32,
    pub(super) reach: Reach,
    pub(super) asks: Vec<Ask>,
    pub(super) cells: RefCell<Cells>,
}

pub(super) struct Ask {
    pub(super) kind: u8,
    /// Of a replay, the sweeps it may make. Of a place to stand, the rows of voxels it is sought in: in the low half how
    /// many under the one that `state` is in, and in the high half how many from there up.
    pub(super) sweeps: u32,
    pub(super) state: ActorState,
    pub(super) input: MoveInput,
    pub(super) answer: Answer,
    pub(super) tags: u32,
}

/// What is asked: a step, one that jumps where that gets the body on, a replay's with no more than so many sweeps, whether
/// the body rests, whether it is borne in its mode, and where in its column a body can stand.
const ACTOR: u8 = 0;
const JUMPING: u8 = 1;
const REPLAY: u8 = 2;
const RESTS: u8 = 3;
const BORNE: u8 = 4;
const STANDS: u8 = 5;

/// The kinds of steps there are to be enough of, a bit each of `Ask::tags`.
const TAGS: [&str; 26] = [
    "a walk",
    "a jump",
    "a fall",
    "a climb on a ladder",
    "a step lying, or on the way there or back",
    "a walk along a wall",
    "a walk over a dug edge",
    "a walk through a gap no wider than the body needs",
    "a body across a chunk's border",
    "a flight",
    "a flight through the ground",
    "a step by a chunk that isn't held",
    "a landing",
    "a walk that rises",
    "a walk that goes down",
    "a body borne where it stands",
    "a body not borne",
    "a slide down a face",
    "a replay that ran out",
    "a ladder taken or let go",
    "a step that changes its chunk",
    "a walk that is stopped",
    "a step of over 100 sweeps",
    "a step that reaches the cap",
    "a column with a place to stand",
    "a column with none",
];
const BORDER: usize = 8;
const UNHELD: usize = 11;
const RESTED: usize = 15;
const NOT_BORNE: usize = 16;
const RAN_OUT: usize = 18;
const DEAR: usize = 22;
const CAPPED: usize = 23;
const STOOD: usize = 24;
const NOWHERE: usize = 25;

impl<const PIECE: usize> Case for Steps<PIECE> {
    const SEED: u64 = 0x7374_6570_7300 + PIECE as u64;
    const AT_ONCE: usize = 1;
    const ASKS: usize = ASKS;
    /// Five thousand of 200,000 steps.
    const RAREST: usize = if PIECE == STEP { 40 } else { 200 };

    fn drawn(r: &mut Rng, kind: usize) -> Self {
        // A time is taken of the ground alone, so no noise is drawn for what is there for its time.
        let kind = if matches!(PIECE, ZOMBIE | PLAYER) { kind % 2 } else { kind };
        let (habitus, tick_hz, limit) = match PIECE {
            ZOMBIE => (bodies::ZOMBIE, 30, 93_080),
            PLAYER => (bodies::PLAYER, 30, 93_080),
            _ if kind == 2 || (kind == 3 && r.to(2) == 0) => bodies::odd(r),
            _ => bodies::of_the_set(r),
        };
        let wide = 2 * BodyBox::new(habitus.radius, habitus.height).radius;
        let world = match PIECE {
            STEEP => World::steep(r),
            _ => World::drawn(r, kind, matches!(PIECE, STEP | STAND), (wide - 1) / VOXEL + 1),
        };
        let reach = bodies::reach(&habitus, tick_hz, limit).expect("a kind that walks on facets");
        let cells = RefCell::new(Cells::new(reach.limit()));
        let mut case = Self { world, habitus, tick_hz, limit, reach, asks: Vec::with_capacity(ASKS), cells };
        while case.asks.len() < ASKS {
            case.follow(r);
        }
        case
    }

    fn ground(&self) -> bool {
        self.world.timed
    }

    fn write(&self, out: &mut Vec<u8>) {
        let World { timed, low, size, chunks, ladders, .. } = &self.world;
        out.push((*timed).into());
        out.extend(low.iter().flat_map(|c| c.to_le_bytes()));
        out.extend(size);
        for chunk in chunks {
            super::scene::write_chunk(chunk.as_ref(), out);
        }
        out.extend((ladders.len() as u16).to_le_bytes());
        for (voxel, facing) in ladders {
            out.extend(voxel.iter().flat_map(|c| c.to_le_bytes()));
            out.push(facing.turns());
        }
        write_habitus(&self.habitus, out);
        out.extend(self.tick_hz.to_le_bytes());
        out.extend(self.limit.to_le_bytes());
        out.extend((self.asks.len() as u16).to_le_bytes());
        for ask in &self.asks {
            ask.write(out);
        }
    }

    fn answer(&self) -> u64 {
        fold(self.asks.iter().flat_map(|ask| ask.answer).map(i64::from))
    }

    fn timed(&self) -> u64 {
        let mut cells = self.cells.borrow_mut();
        self.asks.iter().fold(0, |sum, ask| {
            let answer = ask.made(&mut cells, &self.reach, &self.world);
            sum.wrapping_add((answer[4] ^ answer[5] ^ answer[6] ^ answer[17]) as u64)
        })
    }

    fn kinds(&self) -> Vec<(&'static str, usize)> {
        let of: &[usize] = match PIECE {
            FALL => &[2, BORDER, UNHELD, 12, RESTED, NOT_BORNE, 17],
            WALK => &[0, 1, 2, 5, 6, 7, BORDER, UNHELD, 12, 13, 14, 21],
            STEP => &[0, 1, 2, 3, 4, 5, 6, 7, BORDER],
            STAND => &[BORDER, UNHELD, RESTED, NOT_BORNE, STOOD, NOWHERE],
            STEEP => &[0, 1, 2, BORDER, 12, 13, 14, 17, 21],
            _ => &[0, 13, 14],
        };
        of.iter().map(|&tag| (TAGS[tag], self.count(tag))).collect()
    }

    fn rare(&self) -> Vec<(&'static str, usize)> {
        (0..TAGS.len()).map(|tag| (TAGS[tag], self.count(tag))).collect()
    }
}

impl<const PIECE: usize> Steps<PIECE> {
    pub fn count_of_all(&self) -> usize {
        self.asks.len()
    }

    pub fn sweeps_of_all(&self) -> i64 {
        self.asks.iter().map(|ask| i64::from(ask.answer[17])).sum()
    }

    fn count(&self, tag: usize) -> usize {
        self.asks.iter().filter(|ask| ask.tags >> tag & 1 != 0).count()
    }

    /// Follows one body for some ticks.
    fn follow(&mut self, r: &mut Rng) {
        let way = self.way(r);
        let mut state = self.start(r, &way);
        let mut input = MoveInput { yaw: state.yaw, ..way.input };
        for tick in 0..TICKS.min(ASKS - self.asks.len()) {
            if r.to(4) == 0 {
                input.yaw = input.yaw.wrapping_add(r.within(-3000, 3000) as u16);
            }
            input.jump = way.jumps && r.to(3) == 0;
            input.descend = way.descends && r.to(3) == 0;
            input.action = way.action(r, tick);
            if r.to(64) == 0 {
                (input.forward, input.strafe) = (r.within(-128, 127) as i8, r.within(-128, 127) as i8);
            }
            let sweeps = if way.kind == REPLAY { r.one(&[0, 1, 5, 20, 60, 5_200]) } else { 0 };
            // The keys are let go of for a tick.
            let input = if r.to(16) == 0 { MoveInput { forward: 0, strafe: 0, ..input } } else { input };
            let mut ask = Ask { kind: way.kind, sweeps, state, input, answer: [0; ANSWER], tags: 0 };
            if self.reach.step_chunks(&state.position).is_none() {
                // Nobody steps a body whose chunks have no numbers.
                break;
            }
            let (next, answer) = ask.asked(&mut Cells::new(self.reach.limit()), &self.reach, &self.world);
            if PIECE == STAND {
                self.question(BORNE, 0, state);
                let [x, z] = [0; 2].map(|_: i32| r.within(-6, 6) as f32 * VOXEL_METRES);
                let rows = r.one(&[0, 2, 8, 24]) | r.one(&[2, 6, 10, 24, 40]) << 16;
                // The world may end there.
                if let Some(position) = state.position.moved([x, 0.0, z]) {
                    self.question(STANDS, rows, ActorState { position, ..state });
                }
            } else {
                ask.answer = answer;
                ask.tags = self.tags(&ask, next.as_ref());
                self.asks.push(ask);
            }
            if PIECE == FALL {
                self.question(RESTS, 0, state);
            }
            let Some(next) = next else { break };
            if PIECE == FALL && next.grounded {
                break;
            }
            state = next;
        }
    }

    /// Asks something beside the steps of a body that is where `state` has it, where there is still room for it.
    fn question(&mut self, kind: u8, sweeps: u32, state: ActorState) {
        if self.asks.len() == ASKS {
            return;
        }
        let mut ask = Ask { kind, sweeps, state, input: MoveInput::neutral(), answer: [0; ANSWER], tags: 0 };
        ask.answer = ask.made(&mut Cells::new(self.reach.limit()), &self.reach, &self.world);
        ask.tags = self.tags(&ask, None);
        self.asks.push(ask);
    }

    fn way(&self, r: &mut Rng) -> Way {
        let yaw = if r.to(3) == 0 { r.one(&[0, 1, 2, 3]) << 14 } else { r.to(1 << 16) } as u16;
        let forward = r.one(&[127, 127, 127, 127, -127, 60, 0]);
        let strafe = r.one(&[0, 0, 0, 127, -127, 33]);
        let grabbing = r.to(2) == 0;
        let input =
            MoveInput { forward, strafe, yaw, pitch: r.within(-4000, 4000) as i16, grabbing, ..MoveInput::neutral() };
        let gap = !self.world.gaps.is_empty() && r.to(2) == 0;
        let near = if gap { Near::Gap } else { Near::Built };
        let way = Way { kind: ACTOR, mode: MorkMovementMode::Walk, input, jumps: false, descends: false, near };
        match PIECE {
            FALL => Way { input: MoveInput::neutral(), ..way },
            WALK | STEEP => Way { kind: r.one(&[ACTOR, ACTOR, JUMPING]), jumps: r.to(4) == 0, ..way },
            ZOMBIE => Way { kind: JUMPING, input: MoveInput { forward: 127, strafe: 0, ..input }, ..way },
            PLAYER => Way { jumps: r.to(8) == 0, ..way },
            _ => match r.to(26) {
                0..5 => Way { kind: r.one(&[ACTOR, JUMPING, REPLAY]), jumps: r.to(3) == 0, ..way },
                5..12 if !self.world.ladders.is_empty() => Way {
                    near: Near::Ladder,
                    kind: r.one(&[ACTOR, JUMPING]),
                    jumps: r.to(8) == 0,
                    input: MoveInput { forward: r.one(&[127, 127, -127, 0]), ..input },
                    ..way
                },
                12..14 => Way { mode: MorkMovementMode::Prone, jumps: r.to(4) == 0, ..way },
                14 => Way { mode: MorkMovementMode::Fly, jumps: true, descends: true, ..way },
                15 => Way { mode: MorkMovementMode::FlyThrough, jumps: true, descends: true, ..way },
                16..25 if !self.world.gaps.is_empty() => Way { near: Near::Gap, kind: r.one(&[ACTOR, JUMPING]), ..way },
                _ => Way { kind: REPLAY, ..way },
            },
        }
    }

    /// Where a body of `way` begins: on what it comes down on near what is built, over it in the air, at a ladder, or
    /// anywhere at all.
    fn start(&self, r: &mut Rng, way: &Way) -> ActorState {
        let chunk = self.world.low.map(|c| c + 1);
        let body = BodyBox::new(self.habitus.radius, self.habitus.height);
        let any = |r: &mut Rng, most: f32| most * r.within(-(1 << 22), 1 << 22) as f32 / (1 << 22) as f32;
        let mut state =
            ActorState { mode: way.mode, yaw: way.input.yaw, pitch: way.input.pitch, ..ActorState::default() };
        if way.near == Near::Ladder {
            let (voxel, facing) = self.world.ladders[r.to(self.world.ladders.len() as i32) as usize];
            let local: [i32; 3] = std::array::from_fn(|i| voxel[i].wrapping_sub(chunk[i].wrapping_mul(EDGE as i32)));
            let away = facing.opposite().offset();
            // Against the panel, where a climber is held, or some way off.
            let climbs = r.to(3) != 0;
            let off = body.radius - VOXEL / 2 + if climbs { r.one(&[0, 0, 1, 127]) } else { r.within(0, VOXEL) };
            let feet: [i32; 3] = std::array::from_fn(|i| {
                let middle = if i == 1 { r.to(VOXEL) } else { VOXEL / 2 + r.within(-VOXEL / 4, VOXEL / 4) };
                local[i] * VOXEL + if i != 1 && away[i] != 0 { VOXEL / 2 + away[i] * off } else { middle }
            });
            state.position = position_of(chunk, feet);
            state.yaw = facing.yaw().wrapping_add(r.within(-2000, 2000) as u16);
            state.grounded = !climbs && r.to(2) == 0;
            if climbs {
                (state.mode, state.ladder) = (MorkMovementMode::Climb, Some(facing));
            }
            return state;
        }
        let gap = (way.near == Near::Gap).then(|| self.world.gaps[r.to(self.world.gaps.len() as i32) as usize]);
        if let Some((_, axis, _)) = gap {
            // Across the wall, either way.
            let quarter = if axis == 0 { r.one(&[0, 2]) } else { r.one(&[1, 3]) };
            state.yaw = ((quarter << 14) + r.one(&[0, 0, 1, 200, -3000])) as u16;
        }
        let mut cells = Cells::new(Limit::LEVEL);
        let drop = r.one(&[4, 4, 7]) * METRE;
        for _ in 0..20 {
            let far = r.one(&[2, 4, 4, 7]) * VOXEL;
            let [x, y, z] = self.world.about.map(|c| c * VOXEL + VOXEL / 2);
            let mut feet = [x + r.within(-far, far), y + r.within(VOXEL, drop - METRE), z + r.within(-far, far)];
            if let Some((voxel, axis, wide)) = gap {
                let room = (wide * VOXEL / 2 - body.radius).max(VOXEL / 16);
                feet = voxel.map(|c| c * VOXEL + r.to(VOXEL / 4));
                feet[axis] = voxel[axis] * VOXEL + wide * VOXEL / 2 + r.within(-room, room);
                let before = body.radius + r.within(-2 * body.radius, METRE);
                // Before the wall as it looks at it.
                let ahead = matches!((state.yaw.wrapping_add(1 << 13)) >> 14, 0 | 1);
                feet[2 - axis] = voxel[2 - axis] * VOXEL + if ahead { -before } else { VOXEL + before };
            }
            let at = body.at(feet);
            let bounds = Aabb { low: at.moved(Axis::Y, -drop).low, ..at };
            state.position = position_of(chunk, feet);
            if cells.gather(&self.world, ChunkPos::new(chunk[0], chunk[1], chunk[2]), &bounds).is_err()
                || (cells.overlaps(&at) && r.to(16) != 0)
            {
                continue;
            }
            let down = cells.sweep(&at, Axis::Y, -drop);
            let over = match PIECE {
                FALL => r.one(&[0, 1, 2, METRE / 64, METRE / 8, METRE, 4 * METRE]),
                _ => r.one(&[0, 0, 0, 0, 0, 0, 1, METRE / 8, METRE]),
            };
            let fell = (down.moved + over).min(0);
            state.position = position_of(chunk, [feet[0], feet[1] + fell, feet[2]]);
            state.grounded = over == 0 && down.met.is_some();
            break;
        }
        if r.to(8) == 0 {
            // A place that isn't on the grid.
            let off = [0; 3].map(|_: i32| any(r, 1e-5));
            state.position = state.position.moved(off).expect("a hair");
        }
        let across = self.habitus.walk_speed;
        match r.to(4) {
            0 => state.velocity = [any(r, across), any(r, self.habitus.terminal_speed), any(r, across)],
            1 => state.velocity = [any(r, 2.0 * across), -any(r, 3.0).abs(), any(r, 2.0 * across)],
            2 => {
                // What a tick brakes or speeds up by, so that it may come to either zero.
                let by = r.one(&[self.habitus.ground_acceleration, self.habitus.air_acceleration]);
                let by = by * (1.0 / self.tick_hz as f32);
                state.velocity = [r.one(&[by, -by, 0.0, -0.0]), 0.0, r.one(&[by, -by, 0.0, -0.0])];
            }
            _ => {}
        }
        if PIECE == FALL {
            [state.velocity[0], state.velocity[2]] = [0.0, r.one(&[0.0, 0.0, -0.0])];
            state.grounded &= r.to(4) == 0;
        }
        state
    }

    /// What kinds of steps this one is.
    pub(super) fn tags(&self, ask: &Ask, next: Option<&ActorState>) -> u32 {
        let mut tags = [false; TAGS.len()];
        let (state, answer) = (&ask.state, &ask.answer);
        let body = BodyBox::new(self.habitus.radius, self.habitus.height).at(feet_of(&state.position));
        tags[BORDER] = [0, 2].iter().any(|&i| body.low[i] < 0 || body.high[i] > CHUNK);
        // Within a metre of the body.
        let chunks: [_; 3] = std::array::from_fn(|i| {
            let of = |unit: i32| state.position.chunk[i].saturating_add(unit.div_euclid(CHUNK));
            of(body.low[i] - METRE)..=of(body.high[i] + METRE)
        });
        let [xs, ys, zs] = &chunks;
        tags[UNHELD] = xs.clone().any(|x| ys.clone().any(|y| zs.clone().any(|z| !self.world.holds([x, y, z]))));
        tags[DEAR] = answer[17] > 100;
        tags[CAPPED] = answer[17] >= 384;
        if matches!(ask.kind, RESTS | BORNE | STANDS) {
            let (yes, no) = if ask.kind == STANDS { (STOOD, NOWHERE) } else { (RESTED, NOT_BORNE) };
            (tags[yes], tags[no]) = (answer[0] == 1, answer[0] == 0);
            return bits(&tags);
        }
        let Some(next) = next else {
            tags[RAN_OUT] = true;
            return bits(&tags);
        };
        let [dx, dy, dz] = state.position.to(&next.position).map(|m| (m * METRE as f32) as i32);
        let on_foot = state.mode == MorkMovementMode::Walk && next.mode == MorkMovementMode::Walk;
        let moved = dx.abs().max(dz.abs()) > METRE / 1024;
        let walks = on_foot && state.grounded && !(ask.input.forward == 0 && ask.input.strafe == 0);
        let of_mode = |mode: MorkMovementMode| state.mode == mode && next.mode == mode;
        tags[0] = walks && moved;
        tags[1] = on_foot && ((state.grounded && next.velocity[1] > 0.0) || (!state.grounded && dy > 0));
        tags[2] = on_foot && !state.grounded && dy < 0;
        tags[3] = of_mode(MorkMovementMode::Climb);
        tags[4] = state.mode.lies() && next.mode.lies();
        (tags[9], tags[10]) = (of_mode(MorkMovementMode::Fly), of_mode(MorkMovementMode::FlyThrough));
        tags[12] = on_foot && !state.grounded && next.grounded;
        (tags[13], tags[14]) = (walks && moved && next.grounded && dy > 0, walks && moved && next.grounded && dy < 0);
        tags[17] = on_foot && !next.grounded && dy < 0 && moved && ask.input.forward == 0;
        tags[19] = state.ladder != next.ladder;
        tags[20] = state.position.chunk != next.position.chunk;
        tags[21] = walks && !moved;
        if walks && moved {
            let mut cells = Cells::new(Limit::LEVEL);
            let [x, y, z] = body.low;
            let [far_x, far_y, far_z] = body.high;
            let bounds = Aabb { low: [x - VOXEL, y, z - VOXEL], high: [far_x + VOXEL, far_y, far_z + VOXEL] };
            let [cx, cy, cz] = state.position.chunk;
            if cells.gather(&self.world, ChunkPos::new(cx, cy, cz), &bounds).is_ok() {
                let beside = |axis: Axis, by: i32| {
                    let found = cells.sweep(&body, axis, by);
                    matches!(found.met, Some(Face::Cube(_) | Face::Cut)).then_some(found.moved.abs())
                };
                for (axis, other) in [(Axis::X, dz), (Axis::Z, dx)] {
                    let (near, far) = (beside(axis, -VOXEL), beside(axis, VOXEL));
                    let gone = other.abs() > METRE / 1024;
                    tags[5] |= gone && [near, far].into_iter().flatten().any(|off| off < VOXEL / 32);
                    tags[7] |= gone && near.zip(far).is_some_and(|(near, far)| near + far < VOXEL);
                }
            }
            // Places are told from the world's middle there, and the body's from its own chunk.
            let from: [i32; 3] = std::array::from_fn(|i| {
                state.position.chunk[i].wrapping_sub(self.world.low[i].wrapping_add(1)) * EDGE as i32
            });
            let voxel = |unit: i32, i: usize| unit.div_euclid(VOXEL) + from[i];
            tags[6] = (voxel(x - 1, 0)..=voxel(far_x, 0)).any(|vx| {
                (voxel(z - 1, 2)..=voxel(far_z, 2))
                    .any(|vz| self.world.mark([vx, voxel(y - 1, 1), vz]) == Some(Mark::Nothing))
            });
        }
        bits(&tags)
    }
}

fn bits(tags: &[bool]) -> u32 {
    tags.iter().enumerate().map(|(n, &is)| u32::from(is) << n).sum()
}

/// What a body begins near.
#[derive(Clone, Copy, PartialEq)]
enum Near {
    Built,
    Ladder,
    Gap,
}

/// What a body sets out to do.
struct Way {
    kind: u8,
    mode: MorkMovementMode,
    input: MoveInput,
    jumps: bool,
    descends: bool,
    near: Near,
}

impl Way {
    fn action(&self, r: &mut Rng, tick: usize) -> Action {
        if self.near == Near::Ladder && (tick == 0 || r.to(8) == 0) {
            return if r.to(8) == 0 { Action::LetGo } else { Action::Grab };
        }
        if self.mode == MorkMovementMode::Prone && r.to(8) == 0 {
            return r.one(&[Action::GetUp, Action::LieDown]);
        }
        Action::None
    }
}

impl Ask {
    pub(super) fn made(&self, cells: &mut Cells, reach: &Reach, world: &World) -> Answer {
        self.asked(cells, reach, world).1
    }

    pub(super) fn asked(&self, cells: &mut Cells, reach: &Reach, world: &World) -> (Option<ActorState>, Answer) {
        let Self { kind, sweeps, state, input, .. } = self;
        let outside = cells.outside();
        let next = match *kind {
            ACTOR => Some(step_actor(cells, reach, state, *input, world).state),
            JUMPING => Some(step_jumping_actor(cells, reach, state, *input, world).state),
            REPLAY => Replay::with_budget(cells, *sweeps).step_actor(reach, state, *input, world),
            STANDS => {
                let [x, y, z] = state.position.voxel();
                let (under, over) = ((sweeps & 0xffff) as i32, (sweeps >> 16) as i32);
                stand(cells, reach, x, z, y - under..y + over, world)
            }
            _ => None,
        };
        let mut answer = [0; ANSWER];
        answer[0] = match *kind {
            RESTS => rests(cells, reach, &state.position, world),
            BORNE => bears(cells, reach, state, world),
            STANDS => next.is_some(),
            _ => next.is_none(),
        }
        .into();
        if let Some(next) = &next {
            let MorkPosition { chunk, offset } = next.position;
            for i in 0..3 {
                (answer[1 + i], answer[4 + i]) = (chunk[i], offset[i].to_bits().cast_signed());
                answer[7 + i] = next.velocity[i].to_bits().cast_signed();
            }
            answer[10] = next.grounded.into();
            (answer[11], answer[12]) = (next.yaw.into(), next.pitch.into());
            (answer[13], answer[14]) = (next.mode as i32, next.changing.into());
            (answer[15], answer[16]) =
                (next.grab_pending.into(), next.ladder.map_or(0, |facing| 1 + i32::from(facing.turns())));
        }
        (answer[17], answer[18]) = (cells.sweeps() as i32, (cells.outside() - outside) as i32);
        (next, answer)
    }

    fn write(&self, out: &mut Vec<u8>) {
        let Self { kind, sweeps, state, input, answer, .. } = self;
        out.push(*kind);
        out.extend(sweeps.to_le_bytes());
        out.extend(state.position.chunk.iter().flat_map(|c| c.to_le_bytes()));
        out.extend(state.position.offset.iter().chain(&state.velocity).flat_map(|c| c.to_le_bytes()));
        out.push(state.grounded.into());
        out.extend(state.yaw.to_le_bytes());
        out.extend(state.pitch.to_le_bytes());
        out.extend([state.mode as u8, state.changing, state.grab_pending.into()]);
        out.push(state.ladder.map_or(0, |facing| 1 + facing.turns()));
        out.extend([input.forward.cast_unsigned(), input.strafe.cast_unsigned()]);
        out.extend(input.yaw.to_le_bytes());
        out.extend(input.pitch.to_le_bytes());
        out.extend([input.jump.into(), input.descend.into(), input.action as u8, input.grabbing.into()]);
        out.extend(answer.iter().flat_map(|word| word.to_le_bytes()));
    }
}

fn write_habitus(of: &MorkHabitus, out: &mut Vec<u8>) {
    let floats = |out: &mut Vec<u8>, of: &[f32]| out.extend(of.iter().flat_map(|c| c.to_le_bytes()));
    let MorkHabitus { flight, fly_through, climbing, lying, prone, .. } = of;
    floats(
        out,
        &[
            of.walk_speed,
            of.ground_acceleration,
            of.air_acceleration,
            of.gravity,
            of.jump_speed,
            of.terminal_speed,
            of.step_height,
            of.radius,
            of.height,
            of.eye_height,
            of.reach,
        ],
    );
    for part in [flight, fly_through] {
        out.push(part.able);
        floats(out, &[part.speed, part.climb_speed, part.acceleration]);
    }
    out.push(climbing.able);
    floats(out, &[climbing.speed, climbing.climb_speed, climbing.acceleration, climbing.reach]);
    out.push(lying.able);
    floats(out, &[lying.eye_height]);
    out.push(prone.able);
    floats(out, &[prone.speed, prone.acceleration, prone.down_s, prone.up_s]);
}
