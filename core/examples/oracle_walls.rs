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

    fn answer(&self) -> u64 {
        let mut walls = Walls::default();
        for &wall in &self.walls[..self.count.into()] {
            walls.add(wall);
        }
        let lines = [Line::along(self.push, self.walls[0]), walls.line(self.push)];
        fold(lines.into_iter().flat_map(|line| line.map_or([0; 9], |line| self.told(line))))
    }
}

impl Walk {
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
