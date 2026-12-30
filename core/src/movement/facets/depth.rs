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
pub(super) fn axes(t: usize) -> [usize; 3] {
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

/// The tetrahedron that holds a place, the first of them where a place is on the border of several.
#[inline]
fn holding([x, y, z]: [i32; 3]) -> usize {
    /// By which of `x >= y`, `y >= z` and `x >= z` are so, a bit each. No place has 3 or 4.
    const BY_ORDER: [u8; 8] = [5, 2, 4, 0, 0, 1, 3, 0];
    usize::from(BY_ORDER[usize::from(x >= y) | usize::from(y >= z) << 1 | usize::from(x >= z) << 2])
}

/// The depth, times `CELL`, at a place of the cell.
#[inline]
pub(super) fn at(cell: &[i32; 8], place: [i32; 3]) -> i64 {
    let t = holding(place);
    let grows = gradient(cell, t);
    (0..3).fold(i64::from(cell[0]) * i64::from(CELL), |sum, i| sum + i64::from(grows[i]) * i64::from(place[i]))
}

/// The depth, times `CELL`, at `place` within a cell of `shape`.
#[inline]
pub(super) fn of(shape: &Shape, place: [i32; 3]) -> i64 {
    let t = holding(place);
    let grows = shape.grows[t];
    (0..3).fold(i64::from(shape.low_depth) * i64::from(CELL), |sum, i| sum + i64::from(grows[i]) * i64::from(place[i]))
}

/// The tetrahedra that `clip` has a place in, a bit each.
#[inline]
pub(super) fn meeting(clip: &Aabb) -> u32 {
    let reaches = |from: usize, to: usize| u32::from(clip.high[from] >= clip.low[to]);
    (0..TETRAHEDRA).fold(0, |meets, t| {
        let [a, b, c] = axes(t);
        meets | (reaches(a, b) & reaches(a, c) & reaches(b, c)) << t
    })
}

/// Whether tetrahedron `t` shares a volume with `clip`, and does not only touch it: its sides are not empty, and in each
/// pair of axes the one further on in the order can be over the other, which together leaves room for all three.
#[inline]
pub(super) fn shares(t: usize, clip: &Aabb) -> bool {
    let [a, b, c] = axes(t);
    let over = |from: usize, to: usize| clip.high[from] > clip.low[to];
    (0..3).all(|i| over(i, i)) && over(a, b) && over(a, c) && over(b, c)
}

/// A mixed cell's ground as every question of it needs it. A step asks the same cells many times, so it is made once,
/// where they are gathered.
#[derive(Clone, Copy, Default)]
pub(super) struct Shape {
    /// The depth at the cell's low corner.
    pub low_depth: i32,
    pub holds: u32,
    pub grows: [[i32; 3]; 6],
}

impl Shape {
    #[inline]
    pub(super) fn of(nodes: &[i16; 8]) -> Self {
        let cell = nodes.map(i32::from);
        let mut out = Self { low_depth: cell[0], holds: 0, grows: [[0; 3]; 6] };
        for t in 0..TETRAHEDRA {
            out.holds |= u32::from(corners(&cell, t).iter().any(|&d| d > 0)) << t;
            out.grows[t] = gradient(&cell, t);
        }
        out
    }
}

/// The tetrahedra in which the ground shares volume with `clip`, a bit each. In no other does it share any with a part
/// of `clip`.
pub(super) fn filled(shape: &Shape, clip: &Aabb) -> u32 {
    let asks = meeting(clip) & shape.holds;
    (0..TETRAHEDRA).fold(0, |filled, t| {
        let fills =
            asks >> t & 1 != 0 && greatest(shape.low_depth, shape.grows[t], t, clip, None).is_some_and(|g| g.depth > 0);
        filled | u32::from(fills) << t
    })
}

/// Neighbours in the tetrahedron's order that have to take one value, since each alone would take one out of order.
#[derive(Clone, Copy)]
struct Group {
    weight: i64,
    low: i32,
    high: i32,
}

impl Group {
    #[inline]
    fn best(self) -> i32 {
        if self.weight > 0 { self.high } else { self.low }
    }

    /// With the next in order, whose bounds are no higher.
    #[inline]
    fn pooled(self, next: Self) -> Self {
        Self { weight: self.weight + next.weight, low: self.low, high: next.high }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Greatest {
    /// The depth, times `CELL`.
    pub depth: i64,
    /// How fast it grows as the moving side of the box moves out. Where two bounds coincide it may count the other's
    /// too: it only proposes a place to look.
    pub growth: i64,
}

/// The greatest depth on the part of `clip` (within one cell, from the cell's low corner) that tetrahedron `t` holds,
/// or none where they do not meet. `low_depth` is the depth at the cell's low corner and `gradient` the tetrahedron's.
/// `moving` names a side of the box, an axis and whether its high side, whose effect on the depth is asked too.
#[allow(clippy::inline_always, reason = "a sweep is a twelfth slower where the compiler keeps this apart")]
#[inline(always)]
pub(super) fn greatest(
    low_depth: i32,
    gradient: [i32; 3],
    t: usize,
    clip: &Aabb,
    moving: Option<(usize, bool)>,
) -> Option<Greatest> {
    let [a, b, c] = axes(t);
    // Each coordinate's bounds, tightened by the order: none is over the one before it, nor under the one after.
    let high_a = clip.high[a];
    let high_b = clip.high[b].min(high_a);
    let high_c = clip.high[c].min(high_b);
    let low_c = clip.low[c];
    let low_b = clip.low[b].max(low_c);
    let low_a = clip.low[a].max(low_b);
    if low_a > high_a || low_b > high_b || low_c > high_c {
        return None;
    }
    let group = |i: usize, low, high| Group { weight: i64::from(gradient[i]), low, high };
    let (first, second, third) = (group(a, low_a, high_a), group(b, low_b, high_b), group(c, low_c, high_c));

    let edge = moving.map(|(axis, up)| (if up { clip.high[axis] } else { clip.low[axis] }, up));
    let mut out = Greatest { depth: i64::from(low_depth) * i64::from(CELL), growth: 0 };
    let mut add = |group: Group| {
        let best = group.best();
        out.depth += group.weight * i64::from(best);
        if edge.is_some_and(|(at, up)| best == at && (group.weight > 0) == up) {
            out.growth += group.weight.abs();
        }
    };
    if first.best() >= second.best() {
        if second.best() >= third.best() {
            add(first);
            add(second);
            add(third);
        } else {
            let rest = second.pooled(third);
            if first.best() >= rest.best() {
                add(first);
                add(rest);
            } else {
                add(first.pooled(rest));
            }
        }
    } else {
        let start = first.pooled(second);
        if start.best() >= third.best() {
            add(start);
            add(third);
        } else {
            add(start.pooled(third));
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

    /// The tetrahedron told by a place's order is the first whose own order the place is in, on borders of several too.
    #[test]
    fn a_place_is_held_by_the_first_tetrahedron_that_has_it() {
        for place in (0..5 * 5 * 5).map(|n| [n % 5, n / 5 % 5, n / 25]) {
            let has = |t: &usize| axes(*t).map(|axis| place[axis]).is_sorted_by(|further, less| further >= less);
            assert_eq!(Some(holding(place)), (0..TETRAHEDRA).find(has), "{place:?}");
        }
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
