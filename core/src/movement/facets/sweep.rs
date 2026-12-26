//! Whether a box overlaps the ground, and how far it gets along an axis. A sweep asks of the space the box newly
//! enters what the overlap asks of the box. That space only grows with the way gone, so the first contact is exact at
//! any speed: a box that was clear before a sweep is clear after it, and never ends on the far side of a thing.

use super::cells::Piece;
use super::depth::{TETRAHEDRA, greatest, shares};
use super::{Aabb, Axis, Cells};

/// The face a sweep met.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// The side of a voxel marked whole: its place in voxels from the chunk the places are measured from.
    Cube([i32; 3]),
    /// The side of a voxel or cell with natural ground right behind it.
    Cut,
    /// A plane of the ground's depth, with how the depth grows along x, y and z, in depth a cell's edge.
    Facet([i32; 3]),
    /// The end of what was gathered, or a chunk that is not held. Nothing is known of what lies there.
    Unread,
}

/// The steepest facet that a sweep tells of ahead of steeper ones: the squared tangent of its slope, in 65536ths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit(u32);

impl Limit {
    /// Default walking slope limit (50 degrees: squared tangent `93_080` in 65536ths), shared by
    /// server stepping and client prediction.
    #[must_use]
    pub const fn walk() -> Self {
        Self(93_080)
    }

    /// None above `i32::MAX`: from there on, its product with the steepest gradient's square can be more than an `i64`
    /// holds.
    #[must_use]
    pub const fn new(squared_tangent: u32) -> Option<Self> {
        if squared_tangent <= i32::MAX.unsigned_abs() { Some(Self(squared_tangent)) } else { None }
    }

    /// Whether a facet whose depth grows by `[x, y, z]` faces up and is no steeper than the limit.
    #[must_use]
    pub fn holds(self, [x, y, z]: [i32; 3]) -> bool {
        let square = |c: i32| i64::from(c) * i64::from(c);
        y < 0 && (square(x) + square(z)) << 16 <= i64::from(self.0) * square(y)
    }

    /// The limit's tangent in 65536ths, rounded down.
    pub(super) fn tangent(self) -> i64 {
        i64::try_from((u64::from(self.0) << 16).isqrt()).expect("the root of 48 bits")
    }

    pub(super) fn squared_tangent(self) -> i64 {
        i64::from(self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sweep {
    /// How far the box gets, with the sign of what was asked.
    pub moved: i32,
    /// What stopped it short of what was asked.
    pub met: Option<Face>,
}

/// The nearest contact found so far.
struct Nearest {
    distance: i32,
    met: Option<(u8, Face)>,
}

impl Nearest {
    /// Of faces met at one distance, the first of these is told: a cube, a cut, a facet within the limit, a steeper
    /// one that faces up, any other.
    fn take(&mut self, limit: Limit, distance: i32, face: Face) {
        let rank = match face {
            Face::Cube(_) => 5,
            Face::Cut => 4,
            Face::Facet(grows) if limit.holds(grows) => 3,
            Face::Facet([_, y, _]) if y < 0 => 2,
            Face::Facet(_) => 1,
            Face::Unread => 0,
        };
        if distance < self.distance || (distance == self.distance && self.met.is_none_or(|(other, _)| rank > other)) {
            *self = Self { distance, met: Some((rank, face)) };
        }
    }
}

/// How often the contact is sought along tangents before it is sought by halves.
const TANGENTS: usize = 5;

impl Cells {
    /// Whether the box shares volume with what is solid, or reaches past what may be read.
    #[must_use]
    pub fn overlaps(&self, body: &Aabb) -> bool {
        let within = self.within;
        if (0..3).any(|i| body.low[i] < within.low[i] || body.high[i] > within.high[i]) {
            self.outside.set(self.outside.get().saturating_add(1));
            return true;
        }
        let mut any = false;
        self.each_piece(body, |piece| match piece {
            Piece::Block { .. } => any = true,
            Piece::Field { shape, clip, asks, .. } => {
                any = any
                    || (0..TETRAHEDRA)
                        .filter(|t| asks >> t & 1 != 0)
                        .any(|t| Tetrahedron { t, low_depth: shape.low_depth, grows: shape.grows[t] }.fills(&clip));
            }
        });
        any
    }

    /// Which of `regions`, a bit each, the ground shares volume with, told by one walk over the cells they lie in.
    /// One that reaches past what may be read is told as filled.
    #[must_use]
    pub(super) fn filled(&self, regions: &[Aabb; 3]) -> u32 {
        self.sweeps.set(self.sweeps.get().saturating_add(1));
        let around = Aabb {
            low: std::array::from_fn(|i| regions.iter().map(|r| r.low[i]).min().unwrap_or(0)),
            high: std::array::from_fn(|i| regions.iter().map(|r| r.high[i]).max().unwrap_or(0)),
        };
        if (0..3).any(|i| around.low[i] < self.within.low[i] || around.high[i] > self.within.high[i]) {
            return 0b111;
        }
        let part = |of: &Aabb, region: &Aabb, base: [i32; 3]| {
            let part = Aabb {
                low: std::array::from_fn(|i| of.low[i].max(region.low[i] - base[i])),
                high: std::array::from_fn(|i| of.high[i].min(region.high[i] - base[i])),
            };
            (0..3).all(|i| part.low[i] < part.high[i]).then_some(part)
        };
        let mut filled = 0;
        self.each_piece(&around, |piece| {
            for (bit, region) in regions.iter().enumerate() {
                if filled >> bit & 1 != 0 {
                    continue;
                }
                let any = match piece {
                    Piece::Block { low, high, .. } => part(&Aabb { low, high }, region, [0; 3]).is_some(),
                    Piece::Field { base, shape, clip, asks, .. } => part(&clip, region, base).is_some_and(|part| {
                        (0..TETRAHEDRA)
                            .filter(|t| asks >> t & 1 != 0)
                            .any(|t| Tetrahedron { t, low_depth: shape.low_depth, grows: shape.grows[t] }.fills(&part))
                    }),
                };
                filled |= u32::from(any) << bit;
            }
        });
        filled
    }

    /// How far the box gets along `axis`, at most `by`, and what stops it. Only what the box newly enters counts, so a
    /// box that starts inside the ground can leave it and cannot go deeper.
    #[must_use]
    pub fn sweep(&self, body: &Aabb, axis: Axis, by: i32) -> Sweep {
        let a = axis as usize;
        let (up, want) = (by > 0, by.saturating_abs());
        let mut nearest = Nearest { distance: want, met: None };
        if want == 0 {
            return Sweep { moved: 0, met: None };
        }
        self.sweeps.set(self.sweeps.get().saturating_add(1));
        // How far the box gets before what it enters may not be read.
        let within = self.within;
        let face = if up { body.high[a] } else { body.low[a] };
        let across = (0..3).all(|i| i == a || (body.low[i] >= within.low[i] && body.high[i] <= within.high[i]));
        let room = if !across || face < within.low[a] || face > within.high[a] {
            0
        } else if up {
            within.high[a] - face
        } else {
            face - within.low[a]
        };
        if room < want {
            self.outside.set(self.outside.get().saturating_add(1));
            nearest.take(self.limit, room, Face::Unread);
        }
        let length = want.min(room);
        let mut slab = *body;
        if up {
            (slab.low[a], slab.high[a]) = (face, face + length);
        } else {
            (slab.low[a], slab.high[a]) = (face - length, face);
        }
        self.each_piece(&slab, |piece| match piece {
            Piece::Block { low, high, face: met } => {
                let distance = if up { low[a] - face } else { face - high[a] }.max(0);
                if distance < want {
                    nearest.take(self.limit, distance, met);
                }
            }
            Piece::Field { base, shape, clip, of, asks } => {
                // The face of the box that leads, from the cell's low corner.
                let way = Way { axis: a, up, leads: face - base[a], length };
                for t in 0..TETRAHEDRA {
                    if asks >> t & 1 == 0 {
                        continue;
                    }
                    let tetrahedron = Tetrahedron { t, low_depth: shape.low_depth, grows: shape.grows[t] };
                    if tetrahedron.fills(&clip) {
                        way.contact(&tetrahedron, &clip, &of, self.limit, &mut nearest);
                    }
                }
            }
        });
        let moved = if up { nearest.distance } else { -nearest.distance };
        Sweep { moved, met: nearest.met.map(|(_, face)| face) }
    }
}

/// The ground's plane in one tetrahedron of a cell.
struct Tetrahedron {
    t: usize,
    low_depth: i32,
    grows: [i32; 3],
}

impl Tetrahedron {
    /// Whether the ground shares volume with the box, which lies in the cell.
    #[inline]
    fn fills(&self, clip: &Aabb) -> bool {
        greatest(self.low_depth, self.grows, self.t, clip, None).is_some_and(|g| g.depth > 0)
    }
}

/// A sweep as one cell sees it: the axis, the side, the leading face of the box from the cell's low corner and the way
/// that is asked.
struct Way {
    axis: usize,
    up: bool,
    leads: i32,
    length: i32,
}

impl Way {
    /// Where the box, going this way, first meets what the tetrahedron fills of `clip`, the part of the whole way's
    /// slab within `of`, which it does fill. Nothing is taken of a tetrahedron that is only touched there.
    #[inline]
    fn contact(&self, ground: &Tetrahedron, clip: &Aabb, of: &Aabb, limit: Limit, nearest: &mut Nearest) {
        let Self { axis: a, up, leads, length } = *self;
        // The part of the slab that the box has entered when it has gone `gone`.
        let entered = |gone: i32| {
            let mut part = *clip;
            if up {
                part.high[a] = part.high[a].min(leads + gone);
            } else {
                part.low[a] = part.low[a].max(leads - gone);
            }
            part
        };
        let reaches = |gone: i32| {
            let part = entered(gone);
            part.high[a] > part.low[a] && ground.fills(&part)
        };
        // What is met later than the nearest so far is none of the body's business.
        let far = length.min(nearest.distance.saturating_add(1));
        if far < length && !reaches(far) {
            return;
        }
        let (mut clear, mut hit) = (0, far);
        // More than half the contacts a walk finds are with what the body rests on, or moves up, which one place says.
        if reaches(1) {
            hit = 1;
        } else {
            // The greatest depth is concave in the way gone, so its tangents lead to where it passes nothing from
            // below. What they find is proved by the two places beside it; the halves are for where they fail.
            let mut gone = far;
            for _ in 0..TANGENTS {
                let part = entered(gone);
                let found = greatest(ground.low_depth, ground.grows, ground.t, &part, Some((a, up)));
                let Some(found) = found else { break };
                if found.growth == 0 {
                    break;
                }
                let next = i64::from(gone) + (-found.depth).div_euclid(found.growth);
                #[allow(clippy::cast_possible_truncation, reason = "clamped to an i32")]
                let next = next.clamp(0, i64::from(far)) as i32;
                if next == gone {
                    break;
                }
                gone = next;
            }
            if gone < hit && !reaches(gone) {
                clear = gone;
                if reaches(gone + 1) {
                    hit = gone + 1;
                }
            }
        }
        while hit - clear > 1 {
            let middle = clear + (hit - clear) / 2;
            if reaches(middle) {
                hit = middle;
            } else {
                clear = middle;
            }
        }
        // A tetrahedron that what the box has entered only touches has no say in the face: the depth is one across what
        // two share, so another, which the box does enter, meets at the same distance.
        if !shares(ground.t, &entered(hit)) {
            return;
        }
        // Met in the side that the voxel or the cell ends in, with ground right behind it, it is a cut face, whatever
        // plane lies further in.
        let side = if up { of.low[a] } else { of.high[a] };
        let cut = (if up { leads + clear } else { leads - clear }) == side && {
            let mut at_side = *clip;
            (at_side.low[a], at_side.high[a]) = (side, side);
            ground.fills(&at_side)
        };
        nearest.take(limit, clear, if cut { Face::Cut } else { Face::Facet(ground.grows) });
    }
}
