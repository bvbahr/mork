//! A road as a line, for whoever travels it: where its middle runs, how high it lies and how long it is, from
//! the list of a square at either of its ends.

use super::noise::isqrt;
use super::road::LinkRoad;
use super::{List, Q, SQUARE, Spot, Square};

/// How much of a stage is taken as straight, in the units of a road's `t`: a sixteenth, which is 2 m and
/// lies a hundredth of a voxel off the tightest bend.
const PIECE: i64 = 256;

/// The middle of one road, from its place in the lower square to the one in the other. All that is told of it is
/// the same from the list of either.
#[derive(Clone, Copy, Debug)]
pub struct RoadLine<'a> {
    road: &'a LinkRoad,
    /// The low corner of the list's square, in world voxels.
    corner: Spot,
}

/// A point of a road's middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoadPoint {
    /// Where in the world, in `Q`ths of a voxel.
    pub at: [i64; 2],
    /// How high the road was laid there, in `Q`ths. The ground a body stands on may lie apart from it, where a
    /// place or another road shapes it too.
    pub height: i64,
    /// How far along the road from its first place, over the map, in `Q`ths.
    pub along: i64,
    /// Whether it lies in a tunnel.
    pub bored: bool,
}

impl List {
    /// The road between the places of `a` and `b`, of which one is this square, whichever is named first; `None`
    /// where the two aren't joined, and where they are but no road runs over the link: neither place asks for one,
    /// or no kind of road holds its limits on that land.
    pub fn road_line(&self, a: Square, b: Square) -> Option<RoadLine<'_>> {
        debug_assert!([a, b].contains(&self.square), "a square's list has the whole of its own place's roads only");
        let ends = |road: &&LinkRoad| {
            let [from, to] = road.ends.map(|end| end.map(i64::from));
            [from, to] == [a, b] || [from, to] == [b, a]
        };
        let road = self.roads[..self.road_count].iter().find(ends)?;
        Some(RoadLine { road, corner: self.square.map(|n| n * SQUARE) })
    }
}

impl<'a> RoadLine<'a> {
    /// The squares of its two places, in the order that it runs.
    pub fn ends(&self) -> [Square; 2] {
        self.road.ends.map(|end| end.map(i64::from))
    }

    /// Its kind, by its index in `Map::roads`.
    pub fn kind(&self) -> usize {
        usize::from(self.road.kind)
    }

    pub const fn main(&self) -> bool {
        self.road.main
    }

    /// How long it is over the map, bends included, in `Q`ths of a voxel: `along` of its last point.
    pub fn length(&self) -> i64 {
        self.pieces().map(|(_, long)| long).sum()
    }

    /// Its middle every `step` voxels from its first place on, and at its end, which may lie nearer to the point
    /// before it.
    pub fn points(self, step: i64) -> impl Iterator<Item = RoadPoint> + 'a {
        assert!((1..=SQUARE).contains(&step), "a road is walked forwards, in steps of a square at most");
        let mut pieces = self.pieces();
        let mut piece = pieces.next();
        let (mut walked, mut next) = (0, 0);
        std::iter::from_fn(move || {
            while let Some((t, long)) = piece {
                if next < walked + long {
                    let point = self.point(t + (next - walked) * PIECE / long, next);
                    next += step * Q;
                    return Some(point);
                }
                walked += long;
                piece = pieces.next();
                if piece.is_none() {
                    return Some(self.point(self.road.whole(), walked));
                }
            }
            None
        })
    }

    /// The straight pieces it is measured by: the `t` each begins at, and its length.
    fn pieces(self) -> impl Iterator<Item = (i64, i64)> + 'a {
        let road = self.road;
        let mut from = road.point(0);
        (0..road.whole()).step_by(PIECE as usize).map(move |t| {
            let to = road.point(t + PIECE);
            let [dx, dz] = [to[0] - from[0], to[1] - from[1]];
            from = to;
            (t, isqrt(dx * dx + dz * dz))
        })
    }

    fn point(&self, t: i64, along: i64) -> RoadPoint {
        let at = self.road.point(t);
        RoadPoint {
            at: [0, 1].map(|i| self.corner[i] * Q + at[i]),
            height: self.road.height_at(t),
            along,
            bored: self.road.within(t) >= 0,
        }
    }
}
