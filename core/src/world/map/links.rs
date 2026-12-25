//! Which places are joined, and where a link's road counts.
//!
//! Two places are joined when no third comes before their link in both of the other sides of the
//! triangle. Links are ordered by length, then by the farther of their two squares, then by the nearer
//! one, so no two are equal and no triangle stays. Whatever rules a link out goes round it by earlier
//! ones, and no chain of ever earlier links goes on for ever, so every place stays joined.

use super::{MAX_NEAR_LINKS, Q, SQUARE, Spot, Square};

/// The squares, from a place's own, whose places it can be joined to: one off, one and one, or two and
/// one. Farther than that no link is possible, wherever the places lie in their squares.
pub const PARTNERS: [Square; 16] = [
    [-2, -1],
    [-2, 1],
    [-1, -2],
    [-1, -1],
    [-1, 0],
    [-1, 1],
    [-1, 2],
    [0, -1],
    [0, 1],
    [1, -2],
    [1, -1],
    [1, 0],
    [1, 1],
    [1, 2],
    [2, -1],
    [2, 1],
];

/// The squares each way, from a place's own, whose places can rule one of its links out.
pub(super) const REACH: i64 = 2;

/// The order among squares: farther from square (0, 0) is later.
fn code(square: Square) -> (i64, Square) {
    (square[0] * square[0] + square[1] * square[1], square)
}

/// Where the link between two places stands in the order: its length squared, then its farther square,
/// then its nearer one.
fn order(a: (Square, Spot), b: (Square, Spot)) -> (i64, (i64, Square), (i64, Square)) {
    let [dx, dz] = [a.1[0] - b.1[0], a.1[1] - b.1[1]];
    let (one, two) = (code(a.0), code(b.0));
    (dx * dx + dz * dz, one.max(two), one.min(two))
}

/// The squares one place is joined to, a bit for each of `PARTNERS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Links(pub(super) u16);

impl Links {
    /// The joined squares of the place of `from`.
    pub fn of(self, from: Square) -> impl Iterator<Item = Square> {
        PARTNERS
            .iter()
            .enumerate()
            .filter(move |&(i, _)| self.0 >> i & 1 != 0)
            .map(move |(_, off)| [from[0] + off[0], from[1] + off[1]])
    }

    pub fn joins(self, from: Square, to: Square) -> bool {
        self.of(from).any(|q| q == to)
    }
}

/// The links of the place of `square`, from where the places around it lie. Both ends find the same: what
/// rules a link out is judged by the link's own order, which does not depend on who asks. Each third place
/// held against a link is added to `tried`.
pub fn partners(square: Square, spot: impl FnMut(Square) -> Spot, tried: &mut u32) -> Links {
    partners_mode::<true>(square, spot, tried)
}

pub(super) fn partners_mode<const COUNT: bool>(
    square: Square,
    mut spot: impl FnMut(Square) -> Spot,
    tried: &mut u32,
) -> Links {
    let own = (square, spot(square));
    let offsets = || {
        let along = -REACH..=REACH;
        along.clone().flat_map(move |z| along.clone().map(move |x| [x, z])).filter(|&off| off != [0, 0])
    };
    let at = |off: Square| [square[0] + off[0], square[1] + off[1]];
    // Where each place around lies from this one; its square follows from its position here.
    let mut around = [[0_i32; 2]; (2 * REACH as usize + 1).pow(2) - 1];
    for (slot, off) in around.iter_mut().zip(offsets()) {
        let there = spot(at(off));
        *slot = [0, 1].map(|i| i32::try_from(there[i] - own.1[i]).expect("a place around lies near"));
    }
    let held = |off: Square, by: [i32; 2]| (at(off), [own.1[0] + i64::from(by[0]), own.1[1] + i64::from(by[1])]);
    let mut links = 0;
    for (i, &off) in PARTNERS.iter().enumerate() {
        let mut held_round = offsets().zip(around.iter().copied());
        let (to, there) = held_round.find(|&(other, _)| other == off).expect("a partner lies within reach");
        let partner = held(to, there);
        let link = order(own, partner);
        let ruled_out = offsets().zip(around.iter().copied()).any(|(other, by)| {
            if COUNT {
                *tried += 1;
            }
            let third = held(other, by);
            other != off && order(own, third) < link && order(third, partner) < link
        });
        links |= u16::from(!ruled_out) << i;
    }
    Links(links)
}

/// The corners, in 256ths of a voxel from `origin`, of the octagon round the straight line from `a` to
/// `b` that holds all a road of their link may shape. Along the line and across it, in voxels, they are
/// (-128, ±80) and (448, ±384), and the same from the other end; a link under 896 long has its peak in the
/// middle, on the same slant.
pub fn octagon(a: Spot, b: Spot, origin: Spot) -> [[i64; 2]; 8] {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = ((d[0] * d[0] + d[1] * d[1]) * Q * Q).isqrt();
    let k = (448 * Q).min(len / 2);
    let wide = 80 * Q + (k + 128 * Q) * (384 - 80) / (448 + 128);
    let from = [(a[0] - origin[0]) * Q, (a[1] - origin[1]) * Q];
    let at = |along: i64, across: i64| {
        [from[0] + (d[0] * Q * along - d[1] * Q * across) / len, from[1] + (d[1] * Q * along + d[0] * Q * across) / len]
    };
    let (end, side) = (128 * Q, 80 * Q);
    [
        at(-end, side),
        at(k, wide),
        at(len - k, wide),
        at(len + end, side),
        at(len + end, -side),
        at(len - k, -wide),
        at(k, -wide),
        at(-end, -side),
    ]
}

/// Whether the octagon and the closed box from `low` to `high` have a point in common. Both are convex, so
/// they have none where a side of either has the other wholly beyond it. A side of the octagon shorter than
/// a voxel is passed over, which can only let a box in and never keeps one out.
pub fn meets(octagon: &[[i64; 2]; 8], low: [i64; 2], high: [i64; 2]) -> bool {
    let beyond_the_box = (0..2)
        .any(|i| octagon.iter().all(|corner| corner[i] > high[i]) || octagon.iter().all(|corner| corner[i] < low[i]));
    let corners = [low, [low[0], high[1]], [high[0], low[1]], high];
    !beyond_the_box
        && (0..octagon.len()).all(|j| {
            let (a, b) = (octagon[j], octagon[(j + 1) % octagon.len()]);
            let side = [b[0] - a[0], b[1] - a[1]];
            // The corners run one way round, so the octagon lies on the same hand of every side. Rounding
            // each corner by under a 256th on each axis turns a side of a voxel or more by under a degree,
            // where the octagon turns by 27 degrees or more at every corner, so such a side keeps its hand.
            // A shorter one, at a link's peak, may not.
            side[0] * side[0] + side[1] * side[1] < Q * Q
                || corners.iter().any(|c| side[0] * (c[1] - a[1]) - side[1] * (c[0] - a[0]) <= 0)
        })
}

/// Whether the octagon of the link from `a` to `b` touches the square.
pub fn touches(a: Spot, b: Spot, square: Square) -> bool {
    let corners = octagon(a, b, [square[0] * SQUARE, square[1] * SQUARE]);
    meets(&corners, [0, 0], [SQUARE * Q, SQUARE * Q])
}

/// The links whose road may shape one square, each once, its lower square's end first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NearLinks {
    links: [[Square; 2]; MAX_NEAR_LINKS],
    len: usize,
}

impl NearLinks {
    pub(super) const NONE: Self = Self { links: [[[0; 2]; 2]; MAX_NEAR_LINKS], len: 0 };

    pub(super) fn push(&mut self, ends: [Square; 2]) {
        self.links[self.len] = ends;
        self.len += 1;
    }

    pub fn as_slice(&self) -> &[[Square; 2]] {
        &self.links[..self.len]
    }
}
