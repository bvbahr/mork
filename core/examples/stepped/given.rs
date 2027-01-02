//! Steps that were recorded where the crate made them, as the ticks of a siege or those of its own tests, and read back
//! here, so that the Rust can be timed over them as the port is.

use std::cell::RefCell;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{MorkClimbing, MorkFlight, MorkHabitus, MorkLying, MorkProne};
use mork_core::movement::facets::{ChunkGround, Limit, Mark, NODES, Reach};
use mork_core::movement::{Action, ActorState, MorkMovementMode, MoveInput};
use mork_core::world::block::Facing;
use mork_core::world::coords::local_xyz;
use mork_core::world::plants::{ColumnPlants, Plant, PlantRules};
use mork_core::world::shape::SolidShape;

use super::cases::{ANSWER, Ask, GIVEN, Steps};
use super::cells::Cells;
use super::planted::{Planted, kind};
use super::world::World;

impl World {
    /// A box of chunks as somebody held them.
    pub fn held(
        low: [i32; 3],
        size: [u8; 3],
        chunks: Vec<Option<ChunkGround>>,
        ladders: Vec<([i32; 3], Facing)>,
        plants: Planted,
    ) -> Self {
        Self { timed: true, low, size, chunks, ladders, about: [0; 3], gaps: Vec::new(), plants }
    }

    fn read(from: &mut Bytes) -> Option<Self> {
        let _timed = from.u8()?;
        let low = from.each(Bytes::i32)?;
        let size = from.each(Bytes::u8)?;
        let count = size.iter().map(|&c| usize::from(c)).product();
        let chunks = (0..count).map(|_| Some(if from.flag()? { Some(from.chunk()?) } else { None }));
        let chunks = chunks.collect::<Option<_>>()?;
        let ladders = (0..from.u16()?).map(|_| Some((from.each(Bytes::i32)?, Facing::of_turns(from.u8()?)?)));
        let ladders = ladders.collect::<Option<_>>()?;
        Some(Self::held(low, size, chunks, ladders, from.plants()?))
    }
}

impl Steps<GIVEN> {
    /// None yet of a kind over `world`. It may be one that may not walk on facets, as the tests have some.
    pub fn over(world: World, habitus: MorkHabitus, tick_hz: u32, limit: u32) -> Option<Self> {
        let reach = Reach::of(&habitus, tick_hz, Limit::new(limit)?);
        let cells = RefCell::new(Cells::new(reach.limit()));
        Some(Self { world, habitus, tick_hz, limit, reach, asks: Vec::new(), cells })
    }

    /// What was recorded as a case. `None` where the bytes say what can't be.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let mut from = Bytes(bytes);
        let mut out = Self::over(World::read(&mut from)?, from.habitus()?, from.u32()?, from.u32()?)?;
        for _ in 0..from.u16()? {
            let mut ask = from.ask()?;
            let (next, answer) = ask.asked(&mut Cells::new(out.reach.limit()), &out.reach, &out.world);
            if answer != ask.answer {
                return None;
            }
            ask.tags = out.tags(&ask, next.as_ref());
            out.asks.push(ask);
        }
        from.0.is_empty().then_some(out)
    }

    /// Keeps no more than its step at `step` needs to come out as it did.
    pub fn cut_to(&mut self, step: usize) -> Option<()> {
        self.asks.truncate(step + 1);
        self.asks = vec![self.asks.pop().filter(|_| self.asks.len() == step)?];
        for n in 0..self.world.chunks.len() {
            let chunk = self.world.chunks[n].take();
            if !self.comes_out() {
                self.world.chunks[n] = chunk;
            }
        }
        let plants = std::mem::replace(&mut self.world.plants, Planted::none());
        if self.comes_out() {
            return Some(());
        }
        self.world.plants = plants;
        for n in 0..self.world.plants.columns.len() {
            let Some(held) = self.world.plants.columns[n] else { continue };
            for cell in 0..held.plants.len() {
                let fewer = self.world.plants.columns[n]?;
                self.world.plants.columns[n].as_mut()?.plants[cell] = None;
                if !self.comes_out() {
                    self.world.plants.columns[n] = Some(fewer);
                }
            }
        }
        Some(())
    }

    /// Whether the first step still has its answer.
    fn comes_out(&self) -> bool {
        self.asks[0].made(&mut Cells::new(self.reach.limit()), &self.reach, &self.world) == self.asks[0].answer
    }
}

/// What of a recording is still to be read.
struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (first, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(*first)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take().map(u8::from_le_bytes)
    }

    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn i32(&mut self) -> Option<i32> {
        self.take().map(i32::from_le_bytes)
    }

    fn f32(&mut self) -> Option<f32> {
        self.take().map(f32::from_le_bytes)
    }

    fn flag(&mut self) -> Option<bool> {
        Some(self.u8()? != 0)
    }

    fn each<T: Copy + Default, const N: usize>(&mut self, one: fn(&mut Self) -> Option<T>) -> Option<[T; N]> {
        let mut out = [T::default(); N];
        for of in &mut out {
            *of = one(self)?;
        }
        Some(out)
    }

    fn chunk(&mut self) -> Option<ChunkGround> {
        let mut out = ChunkGround::new(self.each::<i16, NODES>(|from| from.take().map(i16::from_le_bytes))?);
        for _ in 0..self.u16()? {
            let (x, y, z) = local_xyz(self.u16()?.into());
            let mark = match self.u8()? {
                1 => Mark::Nothing,
                2 => Mark::Whole,
                code => Mark::Shaped(SolidShape::of_code(code.checked_sub(2)?)?),
            };
            out.set_mark([x, y, z], Some(mark));
        }
        Some(out)
    }

    fn plants(&mut self) -> Option<Planted> {
        let kinds = (0..self.u8()?).map(|_| Some(kind(self.i32()?, self.i32()?, self.flag()?)));
        let kinds = kinds.collect::<Option<Vec<_>>>()?;
        if kinds.is_empty() {
            return Some(Planted::none());
        }
        let (low, size) = (self.each(Self::i32)?, self.each(Self::u8)?);
        let mut columns = Vec::new();
        for _ in 0..usize::from(size[0]) * usize::from(size[1]) {
            let mut column = self.flag()?.then_some(ColumnPlants::EMPTY);
            for plant in column.iter_mut().flat_map(|column| &mut column.plants) {
                if self.flag()? {
                    let [x, z, height, steep] = self.each(|from| from.take().map(i64::from_le_bytes))?;
                    let kind = self.u8().filter(|&kind| usize::from(kind) < kinds.len())?;
                    *plant = Some(Plant { at: [x, z], height, steep, kind, large: false, look: 0 });
                }
            }
            columns.push(column);
        }
        Some(Planted { rules: Some(PlantRules { kinds, countries: Vec::new() }), low, size, columns })
    }

    fn flight(&mut self) -> Option<MorkFlight> {
        let able = self.u8()?;
        let [speed, climb_speed, acceleration] = self.each(Self::f32)?;
        Some(MorkFlight { able, speed, climb_speed, acceleration })
    }

    fn habitus(&mut self) -> Option<MorkHabitus> {
        let [walk_speed, ground_acceleration, air_acceleration, gravity, jump_speed, terminal_speed] =
            self.each(Self::f32)?;
        let [step_height, radius, height, eye_height, reach] = self.each(Self::f32)?;
        let (flight, fly_through) = (self.flight()?, self.flight()?);
        let climbing = MorkClimbing {
            able: self.u8()?,
            speed: self.f32()?,
            climb_speed: self.f32()?,
            acceleration: self.f32()?,
            reach: self.f32()?,
        };
        let lying = MorkLying { able: self.u8()?, eye_height: self.f32()? };
        let able = self.u8()?;
        let [speed, acceleration, down_s, up_s] = self.each(Self::f32)?;
        let prone = MorkProne { able, speed, acceleration, down_s, up_s };
        Some(MorkHabitus {
            walk_speed,
            ground_acceleration,
            air_acceleration,
            gravity,
            jump_speed,
            terminal_speed,
            step_height,
            radius,
            height,
            eye_height,
            reach,
            flight,
            fly_through,
            climbing,
            lying,
            prone,
        })
    }

    fn ask(&mut self) -> Option<Ask> {
        let (kind, sweeps) = (self.u8()?, self.u32()?);
        let state = ActorState {
            position: MorkPosition { chunk: self.each(Self::i32)?, offset: self.each(Self::f32)? },
            velocity: self.each(Self::f32)?,
            grounded: self.flag()?,
            yaw: self.u16()?,
            pitch: self.take().map(i16::from_le_bytes)?,
            mode: *MorkMovementMode::all().get(usize::from(self.u8()?))?,
            changing: self.u8()?,
            grab_pending: self.flag()?,
            ladder: match self.u8()? {
                0 => None,
                held => Some(Facing::of_turns(held - 1)?),
            },
        };
        let input = MoveInput {
            forward: self.u8()?.cast_signed(),
            strafe: self.u8()?.cast_signed(),
            yaw: self.u16()?,
            pitch: self.take().map(i16::from_le_bytes)?,
            jump: self.flag()?,
            descend: self.flag()?,
            action: match self.u8()? {
                0 => Action::None,
                1 => Action::Grab,
                2 => Action::LetGo,
                3 => Action::LieDown,
                4 => Action::GetUp,
                _ => return None,
            },
            grabbing: self.flag()?,
        };
        Some(Ask { kind, sweeps, state, input, answer: self.each::<i32, ANSWER>(Self::i32)?, tags: 0 })
    }
}
