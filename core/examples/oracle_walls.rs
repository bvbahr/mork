//! Where a walk goes along the walls it has met, as the Rust has it, for the port to Blood (`drawn::run` says how it is
//! called). A case is little-endian with nothing between: whether it is from the patches (u8), how many walls (u8),
//! three walls (3 × 2 × i32), the push (2 × i32), the share asked of it (2 × i32), how far the body has gone and the
//! most it may (3 × i32) and its speed (2 × f32).

use std::error::Error;

mod drawn;
#[allow(dead_code, reason = "a step asks more of it")]
#[path = "../src/movement/facets/walls.rs"]
mod walls;

use drawn::{Rng, facet, fold};
use walls::{Line, Walls};

const METRE: i32 = 1 << 20;
/// The side of the square in the circle whose radius is the widest body's and the widest plant's: 3.5 m by 1 / √2.
const FAR: i32 = METRE * 99 / 40;

mod sweep {
    pub use mork_core::movement::facets::Face;
}

/// What `walls.rs` takes from `step.rs`, word for word.
mod step {
    pub const WAYS: usize = 4;

    pub fn away(of: i128, by: i128) -> i128 {
        (of.abs() + by - 1) / by * of.signum()
    }

    pub fn narrow(value: i128) -> i32 {
        i32::try_from(value).expect("no more than the way it is a share of")
    }
}

struct Walk {
    ground: bool,
    count: u8,
    walls: [[i32; 2]; 3],
    push: [i32; 2],
    share: [i32; 2],
    gone: [i32; 2],
    most: i32,
    speed: [f32; 2],
}

fn wall(r: &mut Rng, kind: usize) -> [i32; 2] {
    match (kind, r.to(4)) {
        (0 | 1, 0) => r.one(&[[1, 0], [-1, 0], [0, 1], [0, -1]]),
        (0 | 1, _) => {
            let [x, _, z] = facet(r);
            [x, z]
        }
        (2, _) => [r.within(-3, 3), r.within(-3, 3)],
        // A plant's side is as far as its radius and a body's together.
        (_, 0) => [r.within(-FAR, FAR), r.within(-FAR, FAR)],
        _ => {
            let wide = 65_535 >> r.to(17);
            [r.within(-wide, wide), r.within(-wide, wide)]
        }
    }
}

impl drawn::Case for Walk {
    const SEED: u64 = 0x0077_616c_6c73;

    fn drawn(r: &mut Rng, kind: usize) -> Self {
        let ground = kind < 2;
        // A tick at up to 10 m/s, or as long a way as the port's numbers hold.
        let way = if ground { METRE / 3 } else { ((1 << 30) - 1) >> r.to(28) };
        let walls = std::array::from_fn(|_| {
            // What stands in the way of a walk has a side.
            std::iter::repeat_with(|| wall(r, kind)).find(|&wall| wall != [0; 2]).unwrap_or([1, 0])
        });
        let mut case = Self::among(r, ground, way, walls);
        match (kind, r.to(8)) {
            (2 | 3, 0) => {
                let times = r.within(1, 99);
                case.push = case.walls[0].map(|c| c * times);
            }
            (3, 1) => {
                while !case.tied() {
                    case = Self::nearly_parallel(r);
                }
            }
            _ => {}
        }
        case
    }

    fn ground(&self) -> bool {
        self.ground
    }

    fn write(&self, out: &mut Vec<u8>) {
        out.extend([u8::from(self.ground), self.count]);
        let parts = self.walls.iter().flatten().chain(&self.push).chain(&self.share).chain(&self.gone);
        for part in parts.chain([&self.most]) {
            out.extend(part.to_le_bytes());
        }
        out.extend(self.speed.iter().flat_map(|speed| speed.to_le_bytes()));
    }

    fn kinds(&self) -> Vec<(&'static str, usize)> {
        let line = self.line();
        let of = [
            ("straight on", line.is_some_and(|line| line.way == self.push)),
            ("along a wall", line.is_some_and(|line| line.way != self.push)),
            ("shut in", line.is_none()),
            ("head-on", Line::along(self.push, self.walls[0]).is_none()),
            ("as long along another wall", self.tied()),
            ("along a plant's side", Line::along(self.push, self.walls[0]).is_some() && self.by_a_plant()),
            ("cut short", line.is_some_and(|line| line.within(self.gone, self.most) != line)),
            ("with no speed left", line.is_some_and(|line| line.held(self.speed).iter().all(|&speed| speed == 0.0))),
        ];
        of.map(|(name, is)| (name, is.into())).to_vec()
    }

    fn answer(&self) -> u64 {
        let lines = [Line::along(self.push, self.walls[0]), self.line()];
        fold(lines.into_iter().flat_map(|line| line.map_or([0; 9], |line| self.told(line))))
    }
}

/// How far `way` leads into `wall`.
fn into(way: [i32; 2], wall: [i32; 2]) -> i64 {
    (0..2).map(|i| i64::from(way[i]) * i64::from(wall[i])).sum()
}

impl Walk {
    fn among(r: &mut Rng, ground: bool, way: i32, walls: [[i32; 2]; 3]) -> Self {
        let by = 1 + r.to(if ground { way } else { i32::MAX });
        // Now and then none along an axis, which leaves a zero with a sign.
        #[allow(clippy::cast_precision_loss, reason = "any speed will do")]
        let speed = [0; 2].map(|_: i32| (r.within(-10 * METRE, 10 * METRE) * r.to(4).min(1)) as f32 / METRE as f32);
        Self {
            ground,
            count: r.one(&[1, 2, 3]),
            walls,
            push: [0; 2].map(|_: i32| r.within(-way, way)),
            share: [r.within(0, by), by],
            gone: [0; 2].map(|_: i32| r.within(-way, way)),
            most: r.within(0, way),
            speed,
        }
    }

    /// The push is so short that its ways along the walls are often cut to the same whole units.
    fn nearly_parallel(r: &mut Rng) -> Self {
        let wide = 300 << r.to(6);
        let wall = [r.within(wide, 2 * wide) * r.one(&[1, -1]), r.within(1, wide) * r.one(&[1, -1])];
        let walls = [wall, wall.map(|c| c + r.within(-2, 2)), wall.map(|c| c + r.within(-2, 2))];
        Self::among(r, false, wide, walls)
    }

    /// Whether the line that is kept is as long as another, which would go elsewhere by a share of it.
    fn tied(&self) -> bool {
        let Some(kept) = self.line() else { return false };
        let met = &self.walls[..self.count.into()];
        let long = |way: [i32; 2]| way.map(|c| i64::from(c) * i64::from(c)).iter().sum::<i64>();
        met.iter().filter(|&&wall| into(self.push, wall) > 0).any(|&wall| {
            Line::along(self.push, wall).is_some_and(|line| {
                let clear = met.iter().all(|&wall| into(line.way, wall) <= 0);
                clear && long(line.way) == long(kept.way) && self.told(line) != self.told(kept)
            })
        })
    }

    /// Whether the first wall is further than a facet's depth grows, by a push whose line takes more than 64 bits.
    fn by_a_plant(&self) -> bool {
        let [x, z] = self.walls[0];
        let along = i128::from(into(self.push, [-z, x]));
        [x, z].iter().any(|&c| (i128::from(c) * along).abs() > i64::MAX.into())
    }

    fn line(&self) -> Option<Line> {
        let mut walls = Walls::default();
        for &wall in &self.walls[..self.count.into()] {
            walls.add(wall);
        }
        walls.line(self.push)
    }

    fn told(&self, line: Line) -> [i64; 9] {
        let share = line.share(line.way, self.share[0], self.share[1]);
        let within = line.within(self.gone, self.most).way;
        let [held_x, held_z] = line.held(self.speed).map(|speed| i64::from(speed.to_bits()));
        let [way, share, within] = [line.way, share, within].map(|way| way.map(i64::from));
        // Counted from one, so that a line differs from none.
        let first = 1 + i64::from(line.first == 1);
        [first, way[0], way[1], share[0], share[1], within[0], within[1], held_x, held_z]
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    drawn::run::<Walk>()
}
