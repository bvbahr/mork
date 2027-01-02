//! What the depth says of a box in one cell. Most of it only steers a sweep to where it looks, so a fault there need not
//! show in how far the sweep gets. A case is whether it is from the patches (u8), the depths at the cell's corners
//! (8 × i16), the box from the cell's low corner (6 × i32), and the side of it that moves: its axis (u8) and whether it
//! is the high one (u8).

use super::depth::{Shape, TETRAHEDRA, filled, greatest, meeting, shares};
use super::scene::write_box;
use super::{Aabb, CELL, VOXEL};
use crate::drawn::{self, Case, Rng, fold};

pub struct Depths {
    ground: bool,
    nodes: [i16; 8],
    clip: Aabb,
    side: (usize, bool),
}

/// The depths at the corners of a cell that the patches' surface runs through.
fn cell(r: &mut Rng) -> [i16; 8] {
    loop {
        let nodes = r.one(&drawn::PATCHES);
        let low = [drawn::ALONG, drawn::layers(nodes), drawn::ALONG].map(|corners| r.to(corners as i32 - 1) as usize);
        let cell: [i16; 8] =
            std::array::from_fn(|k| drawn::depth(nodes, std::array::from_fn(|i| low[i] + (k >> i & 1))));
        if cell.iter().any(|&d| d > 0) && cell.iter().any(|&d| d <= 0) {
            return cell;
        }
    }
}

impl Case for Depths {
    const SEED: u64 = 0x6465_7074_6873;

    fn drawn(r: &mut Rng, kind: usize) -> Self {
        let ground = kind < 2;
        let most = r.one(&[1, 2, 300, i16::MAX]);
        // Now and then of one sign, which eight depths seldom come to have.
        let (low, high) = match r.to(8) {
            0 => (-most, 0),
            1 => (1, most),
            _ => (-most, most),
        };
        let nodes = if ground { cell(r) } else { [0; 8].map(|_: i16| r.within(low.into(), high.into()) as i16) };
        let mut clip = Aabb { low: [0; 3], high: [0; 3] };
        // Of few places, so that many of a box's sides lie at one.
        let part = r.one(&[1, VOXEL / 2, VOXEL]);
        for i in 0..3 {
            let [a, b] = [0; 2].map(|_: i32| r.to(CELL / part + 1) * part);
            // On ground a sweep asks of no empty box.
            (clip.low[i], clip.high[i]) = if ground && a == b { (0, CELL) } else { (a.min(b), a.max(b)) };
        }
        Self { ground, nodes, clip, side: (r.to(3) as usize, r.to(2) == 0) }
    }

    fn ground(&self) -> bool {
        self.ground
    }

    fn write(&self, out: &mut Vec<u8>) {
        out.push(self.ground.into());
        out.extend(self.nodes.iter().flat_map(|depth| depth.to_le_bytes()));
        write_box(&self.clip, out);
        let (axis, up) = self.side;
        out.extend([axis as u8, up.into()]);
    }

    fn kinds(&self) -> Vec<(&'static str, usize)> {
        let shape = Shape::of(&self.nodes);
        let filled = filled(&shape, &self.clip) != 0;
        let moving = (0..TETRAHEDRA).filter_map(|t| {
            greatest(shape.low_depth, shape.grows[t], t, &self.clip, Some(self.side)).map(|g| g.growth.signum())
        });
        let moving: Vec<i64> = moving.collect();
        let of = [
            ("no ground", shape.holds == 0),
            ("ground all over", self.nodes.iter().all(|&depth| depth > 0)),
            ("a box of no volume", (0..TETRAHEDRA).all(|t| !shares(t, &self.clip))),
            ("a box in the ground", filled),
            ("a box out of it, in a cell with some", shape.holds != 0 && !filled),
            ("a side toward the ground", moving.contains(&1)),
            ("a side that comes no nearer", moving.contains(&0)),
        ];
        of.map(|(name, is)| (name, is.into())).to_vec()
    }

    fn answer(&self) -> u64 {
        let shape = Shape::of(&self.nodes);
        let of = [shape.holds, meeting(&self.clip), filled(&shape, &self.clip)].map(i64::from);
        fold(of.into_iter().chain((0..TETRAHEDRA).flat_map(|t| {
            let found = |side| greatest(shape.low_depth, shape.grows[t], t, &self.clip, side);
            let (still, moving) = (found(None), found(Some(self.side)));
            [
                shares(t, &self.clip).into(),
                still.map_or(i64::MIN, |g| g.depth),
                moving.map_or(i64::MIN, |g| g.depth),
                moving.map_or(-1, |g| g.growth),
            ]
        })))
    }
}
