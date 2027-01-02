//! Where a fall goes along the faces it has met, as the Rust has it, for the port to Blood (`drawn::run` says how it is
//! called). A case is little-endian with nothing between: whether it is from the patches (u8), how many faces (u8),
//! three faces (3 × 3 × i32), what is left of the fall, a quarter of the body's height and the squared tangent of the
//! steepest ground that bears (3 × i32).

use std::error::Error;

mod drawn;
#[path = "../src/movement/facets/slide.rs"]
mod slide;

use drawn::{Rng, facet, fold};
use slide::Faces;

const METRE: i32 = 1 << 20;
/// The side of the square in the circle whose radius is the widest body's and the widest plant's: 3.5 m by 1 / √2.
const FAR: i32 = METRE * 99 / 40;

/// `away`, `narrow`, `slid`, `Walker::gentle` and the least step of `Piece::cut`, word for word, as `step.rs` keeps them
/// to itself. The oracle of whole steps holds the port against those.
mod step {
    fn away(of: i128, by: i128) -> i128 {
        (of.abs() + by - 1) / by * of.signum()
    }

    fn narrow(value: i128) -> i32 {
        i32::try_from(value).expect("no more than the way it is a share of")
    }

    pub fn slid(way: [i64; 3], left: i32) -> (i32, [i32; 2]) {
        let square: i128 = way.iter().map(|&c| i128::from(c) * i128::from(c)).sum();
        let down = i128::from(-way[1]);
        let drop = narrow(i128::from(left) * down * down / square);
        (drop, [0, 2].map(|i| narrow(away(i128::from(left) * down * i128::from(way[i]), square))))
    }

    pub fn gentle(way: [i64; 3], squared_tangent: i64) -> bool {
        let [x, y, z] = way.map(i128::from);
        (y * y) << 16 <= i128::from(squared_tangent) * (x * x + z * z)
    }

    pub fn least(way: [i64; 3], left: i32, quarter: i32) -> (i32, i32) {
        let square: i128 = way.iter().map(|&c| i128::from(c) * i128::from(c)).sum();
        let down = i128::from(-way[1]);
        let side = way[0].abs().max(way[2].abs());
        let drop = if side == 0 { 1 } else { i32::try_from((-way[1]) / side).unwrap_or(i32::MAX) }
            .clamp(1, left.min(quarter).max(1));
        let down_sq = down * down;
        let len = narrow(((i128::from(drop) * square + down_sq - 1) / down_sq).min(i128::from(left)));
        (len, drop)
    }
}

struct Fall {
    ground: bool,
    count: u8,
    faces: [[i32; 3]; 3],
    left: i32,
    quarter: i32,
    squared_tangent: i32,
}

impl drawn::Case for Fall {
    const SEED: u64 = 0x0073_6c69_6465;

    fn drawn(r: &mut Rng, kind: usize) -> Self {
        let ground = kind < 2;
        // Falls as a body makes them: the question of what bears it, and a tick at up to 45 m/s.
        let mut left = if r.to(2) == 0 { METRE / 64 - r.to(3) } else { 1 + r.to(METRE * 3 / 2) };
        let mut squared_tangent = 93_080;
        // Small faces, which are often at right angles or beside each other, and all that there are.
        let wide = [0, 0, 3, 65_535][kind] >> if kind == 3 { r.to(17) } else { 0 };
        // So near to upright that a fall for a unit aside is held to a quarter of the lowest body's height.
        let upright = kind == 3 && r.to(4) == 0;
        let planted = kind == 3 && !upright && r.to(3) == 0;
        let faces = std::array::from_fn(|i| match (ground, r.to(4)) {
            (true, 0) if i > 0 => r.one(&[[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]]),
            (true, _) => facet(r).map(|c| -c),
            (false, _) if upright => [r.within(-65_535, 65_535), r.within(1, 2), r.within(-65_535, 65_535)],
            // A plant's side, as far as its radius and the widest body's together: a square within that circle.
            (false, 0 | 1) if planted => [r.within(-FAR, FAR), 0, r.within(-FAR, FAR)],
            (false, _) if planted => [0; 3].map(|_: i32| r.within(-65_535, 65_535)),
            (false, _) => [0; 3].map(|_: i32| r.within(-wide, wide)),
        });
        if !ground {
            left = r.to(i32::MAX) >> r.to(31);
            squared_tangent = r.one(&[0, 65_536, 93_080, 275_497]);
        }
        // Of bodies from the lowest to the highest that content may have, 0.1 to 4 m.
        let mut quarter = METRE * r.one(&[1, 5, 10, 15, 20, 40]) / 40;
        if upright {
            (left, quarter) = (METRE / 64 + r.to(METRE), METRE / 40);
        }
        if planted {
            // No body that is let walk falls further in a tick.
            left = left.min(8 * METRE);
        }
        Self { ground, count: r.one(&[1, 2, 3]), faces, left, quarter, squared_tangent }
    }

    fn ground(&self) -> bool {
        self.ground
    }

    fn write(&self, out: &mut Vec<u8>) {
        out.extend([u8::from(self.ground), self.count]);
        for part in self.faces.iter().flatten().chain([&self.left, &self.quarter, &self.squared_tangent]) {
            out.extend(part.to_le_bytes());
        }
    }

    fn kinds(&self) -> Vec<(&'static str, usize)> {
        let way = self.way();
        let plumb = way == Some([0, -1, 0]);
        let along_one = self.faces.iter().any(|face| {
            let [x, y, z] = face.map(i64::from);
            !plumb && way == Some([y * x, -(x * x + z * z), y * z])
        });
        let gentle = way.map(|way| step::gentle(way, self.squared_tangent.into()));
        let (len, least) = way.map_or((0, 0), |way| step::least(way, self.left, self.quarter));
        let of = [
            ("stopped", way.is_none()),
            ("straight down", plumb),
            ("along one face", along_one),
            ("along the line of two", way.is_some() && !plumb && !along_one),
            ("along the line of a plant", way.is_some_and(|way| way.iter().any(|c| c.abs() > 1 << 34))),
            ("gentle", gentle == Some(true)),
            ("steep", !plumb && gentle == Some(false)),
            ("a low body's", self.quarter <= METRE / 40),
            ("held to a quarter of its height", least == self.quarter),
            ("too short for its least piece", way.is_some() && len == self.left),
        ];
        of.map(|(name, is)| (name, is.into())).to_vec()
    }

    fn answer(&self) -> u64 {
        let Some(way) = self.way() else { return 0 };
        let (drop, across) = step::slid(way, self.left);
        let (len, least) = step::least(way, self.left, self.quarter);
        let gentle = step::gentle(way, self.squared_tangent.into());
        fold(way.into_iter().chain([drop, across[0], across[1], len, least, i32::from(gentle)].map(i64::from)))
    }
}

impl Fall {
    fn way(&self) -> Option<[i64; 3]> {
        let mut faces = Faces::default();
        for &face in &self.faces[..self.count.into()] {
            faces.add(face);
        }
        faces.way()
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    drawn::run::<Fall>()
}
