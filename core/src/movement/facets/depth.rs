//! The ground's depth within a cell. A cell's six tetrahedra each run from its low corner to its high one along the
//! three axes in an order of their own, and hold the places whose coordinates fall in that order. So the greatest depth
//! of a box within one lies at coordinates that are bounds of the box, and is found without searching or rounding.

use super::{Aabb, CELL};

/// The axis along which each tetrahedron's first edge runs from the cell's low corner, and its second.
const FIRST: [usize; 6] = [0, 0, 2, 1, 1, 2];
const NEXT: [usize; 6] = [1, 2, 0, 0, 2, 1];

pub(super) const TETRAHEDRA: usize = 6;

/// A tetrahedron's axes, from the one its places lie furthest along to the one they lie least along.
#[inline]
fn axes(t: usize) -> [usize; 3] {
    [FIRST[t], NEXT[t], 3 - FIRST[t] - NEXT[t]]
}

/// The depths at the four corners of tetrahedron `t`, of a cell's eight: bit 0 of a corner's number is x, bit 1 y,
/// bit 2 z.
#[inline]
pub(super) fn corners(cell: &[i32; 8], t: usize) -> [i32; 4] {
    [cell[0], cell[1 << FIRST[t]], cell[(1 << FIRST[t]) | (1 << NEXT[t])], cell[7]]
}

/// How the depth grows along x, y and z in tetrahedron `t`, in depth a cell's edge.
#[inline]
pub(super) fn gradient(cell: &[i32; 8], t: usize) -> [i32; 3] {
    let [n0, n1, n2, n3] = corners(cell, t);
    let mut out = [0; 3];
    let [a, b, c] = axes(t);
    (out[a], out[b], out[c]) = (n1 - n0, n2 - n1, n3 - n2);
    out
}

/// The depth, times `CELL`, at a place of the cell.
pub(super) fn at(cell: &[i32; 8], place: [i32; 3]) -> i64 {
    let t = (0..TETRAHEDRA)
        .find(|&t| {
            let [a, b, c] = axes(t);
            place[a] >= place[b] && place[b] >= place[c]
        })
        .expect("every place is in one of the tetrahedra");
    let grows = gradient(cell, t);
    (0..3).fold(i64::from(cell[0]) * i64::from(CELL), |sum, i| sum + i64::from(grows[i]) * i64::from(place[i]))
}

/// A bound of one of the three coordinates, and whether it is the one that moves.
#[derive(Clone, Copy)]
struct Bound {
    at: i32,
    moves: bool,
}

/// Neighbours in the tetrahedron's order that have to take one value, since each alone would take one out of order.
#[derive(Clone, Copy)]
struct Group {
    weight: i64,
    low: Bound,
    high: Bound,
}

impl Group {
    fn best(self) -> Bound {
        if self.weight > 0 { self.high } else { self.low }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Greatest {
    /// The depth, times `CELL`.
    pub depth: i64,
    /// How fast it grows as the moving side of the box moves out.
    pub growth: i64,
}

/// The greatest depth on the part of `clip` (within one cell, from the cell's low corner) that tetrahedron `t` holds,
/// or none where they do not meet. `low_depth` is the depth at the cell's low corner and `gradient` the tetrahedron's.
/// `moving` names a side of the box, an axis and whether its high side, whose effect on the depth is asked too.
#[inline]
pub(super) fn greatest(
    low_depth: i32,
    gradient: [i32; 3],
    t: usize,
    clip: &Aabb,
    moving: Option<(usize, bool)>,
) -> Option<Greatest> {
    let axes = axes(t);
    let low = axes.map(|i| clip.low[i]);
    let high = axes.map(|i| clip.high[i]);
    if high[0] < low[1] || high[0] < low[2] || high[1] < low[2] {
        return None;
    }
    let none = Bound { at: 0, moves: false };
    let mut groups = [Group { weight: 0, low: none, high: none }; 3];
    let mut n = 0;
    for i in 0..3 {
        let moves = |up: bool| moving == Some((axes[i], up));
        groups[n] = Group {
            weight: i64::from(gradient[axes[i]]),
            low: Bound { at: low[i], moves: moves(false) },
            high: Bound { at: high[i], moves: moves(true) },
        };
        n += 1;
        while n > 1 && groups[n - 2].best().at < groups[n - 1].best().at {
            n -= 1;
            let next = groups[n];
            let group = &mut groups[n - 1];
            group.weight += next.weight;
            if next.low.at >= group.low.at {
                group.low = next.low;
            }
            if next.high.at < group.high.at {
                group.high = next.high;
            }
        }
    }
    let mut out = Greatest { depth: i64::from(low_depth) * i64::from(CELL), growth: 0 };
    for group in &groups[..n] {
        let best = group.best();
        out.depth += group.weight * i64::from(best.at);
        if best.moves {
            out.growth += group.weight.abs();
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::super::tests::Rng;
    use super::*;

    /// The depth at a place by the field's own words: walk from the low corner towards the high one along the axes in
    /// the order of the place's coordinates, the greatest first. It shares no table with what it checks.
    fn brute_depth(cell: &[i32; 8], p: [i32; 3]) -> i64 {
        let mut order = [0, 1, 2];
        order.sort_by_key(|&i| std::cmp::Reverse(p[i]));
        let mut corner = 0;
        let mut depth = i64::from(cell[0]) * i64::from(CELL);
        for i in order {
            let next = corner | 1 << i;
            depth += i64::from(cell[next] - cell[corner]) * i64::from(p[i]);
            corner = next;
        }
        depth
    }

    /// The linear pieces of a box's part of a cell have their corners where every coordinate is one of the box's six
    /// bounds, so the greatest of the depth over those places is the greatest over the box.
    #[test]
    fn the_greatest_depth_is_that_of_a_search_over_every_corner() {
        let cases = 100_000 * super::super::tests::scale();
        let mut r = Rng(super::super::tests::seed(7));
        for case in 0..cases {
            let cell = [0; 8].map(|_| r.to(2001) - 1000);
            let mut clip = Aabb { low: [0; 3], high: [0; 3] };
            for i in 0..3 {
                let (a, b) = (r.to(9) * (CELL / 8), r.to(9) * (CELL / 8));
                (clip.low[i], clip.high[i]) = (a.min(b), a.max(b));
            }
            let bounds: [i32; 6] = std::array::from_fn(|i| if i < 3 { clip.low[i] } else { clip.high[i - 3] });
            let mut brute = i64::MIN;
            for x in bounds {
                for y in bounds {
                    for z in bounds {
                        let p = [x, y, z];
                        if (0..3).all(|i| clip.low[i] <= p[i] && p[i] <= clip.high[i]) {
                            brute = brute.max(brute_depth(&cell, p));
                        }
                    }
                }
            }
            let found = (0..TETRAHEDRA)
                .filter_map(|t| greatest(cell[0], gradient(&cell, t), t, &clip, None))
                .map(|g| g.depth)
                .max();
            assert_eq!(found, Some(brute), "case {case}: {cell:?} on {clip:?}");
        }
    }
}
