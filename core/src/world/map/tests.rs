//! The map's own rules. The maps here are the tests' own, so that tuning content moves no pin.

use std::collections::BTreeSet;

mod courses;
mod line;
mod lone;
mod paired;
mod past;
mod roads;
mod tunnels;

use super::asked::{ORIGINS, PLACES, REGIONS, SETTLED, WINDOWS, centre_squares, region_of};
use super::links::REACH;
use super::*;
use crate::world::hash::{OFFSET_BASIS, fnv1a_step};
use crate::world::worldgen::WORLDGEN_VERSION;

/// Three kinds of place, the last one each region's centre, in five countries, with a start.
fn map() -> Map {
    let mut map = roaded();
    (map.roads, map.way) = (Vec::new(), None);
    let places = map.places.as_mut().expect("places");
    places.kinds.iter_mut().for_each(|kind| kind.asks = None);
    places.crossroads.asks = None;
    places.centre = Some(Centre { kind: 2, joined_by: None });
    map
}

/// The same map with roads of three kinds, each place asking for one.
pub(super) fn roaded() -> Map {
    costliest::plain()
}

#[test]
fn the_plain_map_is_the_base_content_s_as_loaded() {
    let plain = costliest::plain();
    let mut loaded = crate::content::tests_support::base_shared().map().expect("the base content has a map");
    // What `plain` says it leaves out.
    (loaded.lone, loaded.buildings, loaded.solid_blocks) = (None, plain.buildings.clone(), plain.solid_blocks);
    for (country, stand_in) in loaded.countries.iter_mut().zip(&plain.countries) {
        country.lone = Vec::new();
        (country.layers, country.place_layers) = (stand_in.layers, stand_in.place_layers);
    }
    loaded.places.iter_mut().flat_map(|places| &mut places.kinds).for_each(|kind| kind.buildings = None);
    for (road, stand_in) in loaded.roads.iter_mut().zip(&plain.roads) {
        road.surface = stand_in.surface;
    }
    assert_eq!(loaded, plain);
}

/// The last square before the world's end, 2^30 voxels out, to the east and to the north.
pub(super) const END: Square = [(1 << 30) / SQUARE - 1, 1 - (1 << 30) / SQUARE];

// --- The bounds on links, by branch and bound over where a link's two ends may lie in their squares. ---

/// Where the two ends may lie: the low corner of each one's box, x and z of the first then of the second.
type Ends = [i64; 4];

/// The boxes this narrow are not divided further: 6 m.
const FINE: i64 = 12;

/// Whether no link from a place of `a`'s box to one of `b`'s can stand, both `wide` voxels a side: some
/// third square has its place, wherever it lies in it, nearer to both ends than they are to each other.
fn ruled_out(squares: [Square; 2], ends: Ends, wide: i64) -> bool {
    let gap = |i: usize| (ends[i] - ends[i + 2]).abs() - wide;
    let shortest = gap(0).max(0).pow(2) + gap(1).max(0).pow(2);
    let [a, b] = squares;
    let third = Rect::spanning(a, b, 1);
    third.squares().filter(|t| !squares.contains(t)).any(|t| {
        [0, 2].into_iter().all(|end| {
            let farthest = |i: usize| {
                let (low, high) = (t[i] * SQUARE + MARGIN, (t[i] + 1) * SQUARE - MARGIN);
                (ends[end + i] - high).abs().max((ends[end + i] + wide - low).abs())
            };
            farthest(0).pow(2) + farthest(1).pow(2) < shortest
        })
    })
}

/// Whether some box of ends of the two squares passes `may`, divided until it is `FINE` or `found` says
/// that a placing in it is one.
fn some_placing(squares: [Square; 2], may: &impl Fn(Ends, i64) -> bool, found: &impl Fn(Ends) -> bool) -> bool {
    let [a, b] = squares;
    let low = |n: i64| n * SQUARE + MARGIN;
    let mut boxes = vec![([low(a[0]), low(a[1]), low(b[0]), low(b[1])], SQUARE - 2 * MARGIN)];
    while let Some((ends, wide)) = boxes.pop() {
        if ruled_out(squares, ends, wide) || !may(ends, wide) {
            continue;
        }
        if wide <= FINE || found(ends.map(|end| end + wide / 2)) {
            return true;
        }
        let half = wide / 2;
        for part in 0..16 {
            let ends = std::array::from_fn(|i| ends[i] + if part >> i & 1 == 1 { wide - half } else { 0 });
            boxes.push((ends, wide - half));
        }
    }
    false
}

/// Whether a link between the two squares' places can be longer than `length` voxels.
fn can_pass(squares: [Square; 2], length: i64) -> bool {
    let longer = |ends: Ends, wide: i64| {
        let far = |i: usize| (ends[i] - ends[i + 2]).abs() + wide;
        far(0).pow(2) + far(1).pow(2) > length * length
    };
    some_placing(squares, &longer, &|_| false)
}

/// Whether the octagon of a link between the two squares' places can touch square (0, 0).
fn touches_within(ends: Ends, by: i64) -> bool {
    let corners = octagon([ends[0], ends[1]], [ends[2], ends[3]], [0, 0]);
    meets(&corners, [-by * Q; 2], [(SQUARE + by) * Q; 2])
}

/// Whether the octagon of a link between the two squares' places can touch square (0, 0).
fn can_shape(squares: [Square; 2]) -> bool {
    // Every corner moves by at most 3.28 times a box's half side (shortest link 640 voxels, peak
    // transition at 896 voxels), plus under 0.3 voxels from rounding and any skipped < Q peak side.
    let near = |ends: Ends, wide: i64| {
        let half = wide - wide / 2;
        touches_within(ends.map(|end| end + wide / 2), 5 * half + 1)
    };
    let witness = |ends: Ends| !ruled_out(squares, ends, 0) && touches_within(ends, 0);
    some_placing(squares, &near, &witness)
}

/// A closed axis-aligned box of spots in voxels.
#[derive(Clone, Copy)]
struct Box2 {
    lo: [i64; 2],
    hi: [i64; 2],
}

impl Box2 {
    fn from_square(s: Square) -> Self {
        Self { lo: s.map(|n| n * SQUARE + MARGIN), hi: s.map(|n| (n + 1) * SQUARE - MARGIN) }
    }

    fn center(self) -> [i64; 2] {
        [0, 1].map(|i| self.lo[i] + (self.hi[i] - self.lo[i]) / 2)
    }

    fn max_span(self) -> i64 {
        (self.hi[0] - self.lo[0]).max(self.hi[1] - self.lo[1])
    }

    fn min_d2(a: Self, b: Self) -> i64 {
        let dx = (a.lo[0] - b.hi[0]).max(b.lo[0] - a.hi[0]).max(0);
        let dz = (a.lo[1] - b.hi[1]).max(b.lo[1] - a.hi[1]).max(0);
        dx * dx + dz * dz
    }

    fn max_d2(a: Self, b: Self) -> i64 {
        let dx = (a.hi[0] - b.lo[0]).abs().max((b.hi[0] - a.lo[0]).abs());
        let dz = (a.hi[1] - b.lo[1]).abs().max((b.hi[1] - a.lo[1]).abs());
        dx * dx + dz * dz
    }

    fn corners(self) -> [[i64; 2]; 4] {
        [[self.lo[0], self.lo[1]], [self.lo[0], self.hi[1]], [self.hi[0], self.lo[1]], [self.hi[0], self.hi[1]]]
    }

    fn split_longest(self) -> [Self; 2] {
        if self.hi[0] - self.lo[0] >= self.hi[1] - self.lo[1] {
            let m = self.lo[0] + (self.hi[0] - self.lo[0]) / 2;
            [Self { lo: self.lo, hi: [m, self.hi[1]] }, Self { lo: [m, self.lo[1]], hi: self.hi }]
        } else {
            let m = self.lo[1] + (self.hi[1] - self.lo[1]) / 2;
            [Self { lo: self.lo, hi: [self.hi[0], m] }, Self { lo: [self.lo[0], m], hi: self.hi }]
        }
    }
}

/// Whether `t` is a third square checked by `links::partners` from both ends of `(a, b)`.
fn in_reach(a: Square, b: Square, t: Square) -> bool {
    t != a && t != b && Rect::around(a, REACH).holds(t) && Rect::around(b, REACH).holds(t)
}

/// Exact maximum of `(x - z)^2 - (x - y)^2` over `x in a`, `y in b`, `z in c`. For fixed `x`,
/// maximizing over `z` picks an endpoint and minimizing over `y` clamps `x` to `b`; the resulting
/// piecewise linear/convex function of `x` attains its maximum at `a`'s endpoints or `b`'s interior endpoints.
fn max_diff_1d([a0, a1]: [i64; 2], [b0, b1]: [i64; 2], [c0, c1]: [i64; 2]) -> i64 {
    let mut best = i64::MIN;
    for x in [a0, a1] {
        best = best.max((x - c0).pow(2).max((x - c1).pow(2)) - (x - x.clamp(b0, b1)).pow(2));
    }
    for y in [b0, b1] {
        if y > a0 && y < a1 {
            best = best.max((y - c0).pow(2).max((y - c1).pow(2)));
        }
    }
    best
}

/// Whether every point in `c` lies strictly closer to every point in `a` than every point in `b` does.
fn always_closer(a: Box2, b: Box2, c: Box2) -> bool {
    max_diff_1d([a.lo[0], a.hi[0]], [b.lo[0], b.hi[0]], [c.lo[0], c.hi[0]])
        + max_diff_1d([a.lo[1], a.hi[1]], [b.lo[1], b.hi[1]], [c.lo[1], c.hi[1]])
        < 0
}

/// Whether every placing in `pt` strictly rules out every placing of link `(a, b)` in `(pa, pb)`.
fn always_ruled(a: Square, b: Square, t: Square, pa: Box2, pb: Box2, pt: Box2) -> bool {
    in_reach(a, b, t) && always_closer(pa, pb, pt) && always_closer(pb, pa, pt)
}

fn orient(p: [i64; 2], q: [i64; 2], r: [i64; 2]) -> i64 {
    (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
}

/// Whether segments `pq` and `rs` strictly cross for every `(p, q, r, s)` in their boxes.
/// `orient` is multiaffine in its three points, so its extrema on a product of boxes lie at corners.
/// Two crossing links cannot both stand: some interior angle of their convex quad is at least 90°,
/// so that corner strictly dominates the opposite diagonal (and lies within `REACH` since `MAX_LINK < 4736`).
fn always_cross(p: Box2, q: Box2, r: Box2, s: Box2) -> bool {
    if !segments_cross(p.center(), q.center(), r.center(), s.center()) {
        return false;
    }
    let sign = |a: Box2, b: Box2, c: Box2| {
        let (mut pos, mut neg) = (true, true);
        for pa in a.corners() {
            for pb in b.corners() {
                for pc in c.corners() {
                    let o = orient(pa, pb, pc);
                    if o <= 0 {
                        pos = false;
                    }
                    if o >= 0 {
                        neg = false;
                    }
                    if !pos && !neg {
                        return 0;
                    }
                }
            }
        }
        if pos { 1 } else { -1 }
    };
    let s1 = sign(p, q, r);
    if s1 == 0 || sign(p, q, s) != -s1 {
        return false;
    }
    let s3 = sign(r, s, p);
    s3 != 0 && sign(r, s, q) == -s3
}

/// Whether segments `pq` and `rs` strictly cross (point case of `always_cross`).
fn segments_cross(p: [i64; 2], q: [i64; 2], r: [i64; 2], s: [i64; 2]) -> bool {
    let o1 = orient(p, q, r).signum();
    let o2 = orient(p, q, s).signum();
    let o3 = orient(r, s, p).signum();
    let o4 = orient(r, s, q).signum();
    o1 != 0 && o1 == -o2 && o3 != 0 && o3 == -o4
}

/// The three kinds of exclusion the link-count certificate uses; leaving any out loosens the bound past 12.
#[derive(Clone, Copy)]
struct Exclusions {
    no_triangles: bool,
    crossing: bool,
    endpoint_dominance: bool,
}

impl Exclusions {
    const ALL: Self = Self { no_triangles: true, crossing: true, endpoint_dominance: true };
}

/// Whether no placing of `a, b, c, d` (all distinct) allows both links to stand.
/// Any budget cutoff or small box left open returns `false` (counts as possible).
fn prove_disjoint([a, b]: [Square; 2], [c, d]: [Square; 2], ex: Exclusions) -> bool {
    let mut stack = vec![[Box2::from_square(a), Box2::from_square(b), Box2::from_square(c), Box2::from_square(d)]];
    let mut steps = 0usize;
    while let Some(bs) = stack.pop() {
        steps += 1;
        if steps > 4000 {
            return false;
        }
        let [pa, pb, pc, pd] = bs;
        if ex.endpoint_dominance
            && (always_ruled(a, b, c, pa, pb, pc)
                || always_ruled(a, b, d, pa, pb, pd)
                || always_ruled(c, d, a, pc, pd, pa)
                || always_ruled(c, d, b, pc, pd, pb))
        {
            continue;
        }
        if ex.crossing && always_cross(pa, pb, pc, pd) {
            continue;
        }
        // If the box centers survive every rule, no refinement around them can ever prove incompatibility.
        let cs = bs.map(Box2::center);
        let [qa, qb, qc, qd] = cs.map(|p| Box2 { lo: p, hi: p });
        if !(ex.endpoint_dominance
            && (always_ruled(a, b, c, qa, qb, qc)
                || always_ruled(a, b, d, qa, qb, qd)
                || always_ruled(c, d, a, qc, qd, qa)
                || always_ruled(c, d, b, qc, qd, qb)))
            && !(ex.crossing && segments_cross(cs[0], cs[1], cs[2], cs[3]))
        {
            return false;
        }
        let (bi, span) = bs.iter().enumerate().map(|(i, b)| (i, b.max_span())).max_by_key(|&(_, s)| s).expect("four");
        if span <= 16 {
            return false;
        }
        for half in bs[bi].split_longest() {
            let mut next = bs;
            next[bi] = half;
            stack.push(next);
        }
    }
    true
}

/// Whether no placing of `u, v, w` allows both links `(u, v)` and `(u, w)` to stand.
fn prove_adjacent(u: Square, v: Square, w: Square, ex: Exclusions) -> bool {
    let mut stack = vec![[Box2::from_square(u), Box2::from_square(v), Box2::from_square(w)]];
    let mut steps = 0usize;
    while let Some(bs) = stack.pop() {
        steps += 1;
        if steps > 4000 {
            return false;
        }
        let [pu, pv, pw] = bs;
        // If |v - w| < min(|u - v|, |u - w|), the shorter of (u, v) and (u, w) in `order` rules out the other.
        if ex.endpoint_dominance
            && (always_ruled(u, v, w, pu, pv, pw)
                || always_ruled(u, w, v, pu, pw, pv)
                || (in_reach(u, v, w)
                    && in_reach(u, w, v)
                    && Box2::max_d2(pv, pw) < Box2::min_d2(pu, pv).min(Box2::min_d2(pu, pw))))
        {
            continue;
        }
        let cs = bs.map(Box2::center);
        let [qu, qv, qw] = cs.map(|p| Box2 { lo: p, hi: p });
        if !(ex.endpoint_dominance
            && (always_ruled(u, v, w, qu, qv, qw)
                || always_ruled(u, w, v, qu, qw, qv)
                || (in_reach(u, v, w)
                    && in_reach(u, w, v)
                    && Box2::max_d2(qv, qw) < Box2::min_d2(qu, qv).min(Box2::min_d2(qu, qw)))))
        {
            return false;
        }
        let (bi, span) = bs.iter().enumerate().map(|(i, b)| (i, b.max_span())).max_by_key(|&(_, s)| s).expect("three");
        if span <= 16 {
            return false;
        }
        for half in bs[bi].split_longest() {
            let mut next = bs;
            next[bi] = half;
            stack.push(next);
        }
    }
    true
}

struct LinkSearch<'a> {
    order: &'a [usize],
    edges: &'a [[usize; 2]],
    conflict: &'a [u64],
    at_vert: &'a [u64],
    edge_of: &'a [Vec<Option<usize>>],
    no_triangles: bool,
    best: usize,
}

impl LinkSearch<'_> {
    fn dfs(&mut self, idx: usize, chosen: u64, avail: u64, count: usize) {
        if count > self.best {
            self.best = count;
        }
        if count + avail.count_ones() as usize <= self.best {
            return;
        }
        let mut k = idx;
        while k < self.order.len() && (avail & (1u64 << self.order[k])) == 0 {
            k += 1;
        }
        if k == self.order.len() {
            return;
        }
        let e = self.order[k];
        let bit = 1u64 << e;
        let rest = avail & !bit;
        let [u, v] = self.edges[e];
        let mut next_avail = rest & !self.conflict[e];
        if self.no_triangles {
            for (x, y) in [(u, v), (v, u)] {
                let mut adj = chosen & self.at_vert[x];
                while adj != 0 {
                    let ce = adj.trailing_zeros() as usize;
                    adj &= adj - 1;
                    let o = if self.edges[ce][0] == x { self.edges[ce][1] } else { self.edges[ce][0] };
                    if let Some(fe) = self.edge_of[y][o] {
                        next_avail &= !(1u64 << fe);
                    }
                }
            }
        }
        self.dfs(k + 1, chosen | bit, next_avail, count + 1);
        self.dfs(k + 1, chosen, rest, count);
    }
}

/// Exact maximum number of mutually compatible shaping links under `ex`.
fn max_near_links_with(pairs: &[[Square; 2]], ex: Exclusions) -> usize {
    assert!(pairs.len() <= 64);
    let mut verts: Vec<Square> = Vec::new();
    for &p in pairs {
        for s in p {
            if !verts.contains(&s) {
                verts.push(s);
            }
        }
    }
    let edges: Vec<[usize; 2]> = pairs
        .iter()
        .map(|&p| {
            [verts.iter().position(|&x| x == p[0]).expect("v0"), verts.iter().position(|&x| x == p[1]).expect("v1")]
        })
        .collect();
    let mut conflict = vec![0u64; pairs.len()];
    for i in 0..pairs.len() {
        for j in (i + 1)..pairs.len() {
            let (p1, p2) = (pairs[i], pairs[j]);
            let shared = [
                (p1[0] == p2[0]).then_some((p1[0], p1[1], p2[1])),
                (p1[0] == p2[1]).then_some((p1[0], p1[1], p2[0])),
                (p1[1] == p2[0]).then_some((p1[1], p1[0], p2[1])),
                (p1[1] == p2[1]).then_some((p1[1], p1[0], p2[0])),
            ]
            .into_iter()
            .flatten()
            .next();
            let ruled =
                if let Some((u, v, w)) = shared { prove_adjacent(u, v, w, ex) } else { prove_disjoint(p1, p2, ex) };
            if ruled {
                conflict[i] |= 1u64 << j;
                conflict[j] |= 1u64 << i;
            }
        }
    }

    let nv = verts.len();
    let mut at_vert = vec![0u64; nv];
    let mut edge_of = vec![vec![None; nv]; nv];
    for (i, &[u, v]) in edges.iter().enumerate() {
        at_vert[u] |= 1u64 << i;
        at_vert[v] |= 1u64 << i;
        edge_of[u][v] = Some(i);
        edge_of[v][u] = Some(i);
    }
    // Branch on the most constrained edges first so the upper bound prunes quickly.
    let mut order: Vec<usize> = (0..pairs.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(conflict[i].count_ones()));

    let mut search = LinkSearch {
        order: &order,
        edges: &edges,
        conflict: &conflict,
        at_vert: &at_vert,
        edge_of: &edge_of,
        no_triangles: ex.no_triangles,
        best: 0,
    };
    let all = if pairs.len() == 64 { u64::MAX } else { (1u64 << pairs.len()) - 1 };
    search.dfs(0, 0, all, 0);
    search.best
}

/// The pairs of squares whose link can shape square (0, 0), the lower one first.
fn shaping_pairs() -> Vec<[Square; 2]> {
    let mut pairs = Vec::new();
    for a in Rect::around([0, 0], 3).squares() {
        for b in Rect::around(a, REACH).squares().filter(|&b| b > a && Rect::around([0, 0], 3).holds(b)) {
            if can_shape([a, b]) {
                pairs.push([a, b]);
            }
        }
    }
    pairs
}

/// The most of each thing one square asks: places drawn, places whose links are asked, places settled,
/// main roads' windows and regions whose centre is chosen. Each square it counts as drawn has its slot in
/// the tables, and each pair's lower end is among the squares whose links are looked at.
fn most_asked(pairs: &[[Square; 2]]) -> [usize; 5] {
    let mut most = [0; 5];
    let mut asked = Asked::new();
    for square in Rect::around([1, 1], 2).squares().filter(|s| region_of(*s) == [0, 0]) {
        let pairs: Vec<_> = pairs.iter().map(|pair| pair.map(|s| [s[0] + square[0], s[1] + square[1]])).collect();
        let origin_rect = Rect::link_origins(square);
        assert!(pairs.iter().all(|pair| origin_rect.holds(pair[0])), "a link of {square:?} is not looked for");
        let ends: BTreeSet<Square> = pairs.iter().flatten().copied().collect();
        let mut origins: BTreeSet<Square> = Rect::link_origins(square).squares().chain(ends.clone()).collect();
        let mut settled: BTreeSet<Square> = Rect::neighbours(square).squares().chain(ends.clone()).collect();
        for &[a, b] in &pairs {
            origins.extend(Rect::bore_origins(a, b).squares());
            settled.extend(Rect::bore_places(a, b).squares());
        }
        // A road leaves a place by the main roads through it, so every link at an end is asked about.
        let windows: BTreeSet<_> = ends
            .iter()
            .flat_map(|&end| PARTNERS.iter().map(move |off| [end, [end[0] + off[0], end[1] + off[1]]]))
            .flat_map(|[a, b]| windows_holding(a, b).map(|(region, axis)| (region, axis == Axis::East)))
            .collect();
        let inside: BTreeSet<Square> = windows
            .iter()
            .flat_map(|&(region, east)| window(region, if east { Axis::East } else { Axis::South }).squares())
            .collect();
        origins.extend(&inside);
        let near: BTreeSet<Square> = settled.iter().flat_map(|&s| Rect::neighbours(s).squares()).collect();
        let regions: BTreeSet<Square> = near.iter().chain(&inside).map(|&s| region_of(s)).collect();
        let mut drawn: BTreeSet<Square> =
            origins.iter().flat_map(|&s| Rect::around(s, REACH).squares()).chain(near).collect();
        drawn.extend(regions.iter().flat_map(|&region| centre_squares(region).squares()));
        asked.start(square);
        for &s in &drawn {
            // Panics for a square outside the tables.
            asked.cell(s);
        }
        let here = [drawn.len(), origins.len(), settled.len(), windows.len(), regions.len()];
        most = std::array::from_fn(|i| most[i].max(here[i]));
    }
    most
}

#[test]
fn links_and_what_a_square_asks_for_keep_their_bounds() {
    // 1882 m is the longest link, and only squares one off, one and one, and two and one have partners.
    // One offset of each shape answers for the eight turns and mirrorings of it.
    let mut joinable = BTreeSet::new();
    for x in 1..=3 {
        for z in 0..=x {
            let squares = [[0, 0], [x, z]];
            if can_pass(squares, 0) {
                joinable.insert([x, z]);
            }
            assert!(!can_pass(squares, MAX_LINK), "a link {:?} over 1882 m", [x, z]);
        }
    }
    let partners: Vec<Square> = Rect::around([0, 0], 3)
        .squares()
        .filter(|&[x, z]| joinable.contains(&[x.abs().max(z.abs()), x.abs().min(z.abs())]))
        .collect();
    assert_eq!(partners.iter().copied().collect::<BTreeSet<_>>(), BTreeSet::from(PARTNERS));
    // What rules a link out is no farther from either end than the link is long, so it lies within reach.
    const { assert!(MAX_LINK < REACH * SQUARE + 2 * MARGIN) };

    let pairs = shaping_pairs();
    assert_eq!(pairs.len(), 44);
    let max_links = max_near_links_with(&pairs, Exclusions::ALL);
    assert_eq!(max_links, MAX_NEAR_LINKS);
    // Each kind of exclusion is load-bearing: leaving any one out loosens the proven bound past 12.
    assert_eq!(max_near_links_with(&pairs, Exclusions { no_triangles: false, ..Exclusions::ALL }), 16);
    assert_eq!(max_near_links_with(&pairs, Exclusions { crossing: false, ..Exclusions::ALL }), 16);
    assert_eq!(max_near_links_with(&pairs, Exclusions { endpoint_dominance: false, ..Exclusions::ALL }), 36);

    assert_eq!(most_asked(&pairs), [PLACES, ORIGINS, SETTLED, WINDOWS, REGIONS]);
}

// --- The octagon. ---

#[test]
fn the_octagon_holds_all_of_its_link_s_corridor() {
    // A link so short that its two peaks, rounded one by one, are a few 256ths apart and in the wrong
    // order. It reaches square (0, 1), past which every other side of it lies.
    assert!(touches([1679, 1710], [2574, 1717], [0, 1]), "a side of the peak keeps a square out");
    // A long level link, so near the edge of square (0, 0) that its half width of 384 just reaches the
    // next square, and one voxel farther off.
    let (a, b) = ([1000, 1664], [3000, 1664]);
    let corners =
        [[872, 1744], [1448, 2048], [2552, 2048], [3128, 1744], [3128, 1584], [2552, 1280], [1448, 1280], [872, 1584]];
    assert_eq!(octagon(a, b, [0, 0]), corners.map(|corner| corner.map(|n| n * Q)));
    assert!(touches(a, b, [0, 1]), "384 voxels beside the link");
    assert!(!touches([1000, 1663], [3000, 1663], [0, 1]), "385 voxels beside the link");
}

// --- Ties. ---

/// Places put by hand, many of them equally far apart, by where each lies in its square.
type Grid = fn(Square) -> Spot;

const GRIDS: [(&str, Grid); 5] = [
    ("staggered by columns", |s| [1024, if s[0] & 1 == 1 { 512 } else { 1536 }]),
    ("staggered by rows", |s| [if s[1] & 1 == 1 { 512 } else { 1536 }, 1024]),
    ("all in the middle", |_| [1024, 1024]),
    ("drawn on 3 by 3 points", |s| {
        let h = noise::draw(7, 1, s);
        [320 + (h % 3) as i64 * 703, 320 + ((h >> 32) % 3) as i64 * 703]
    }),
    ("drawn on 2 by 2 points", |s| {
        let h = noise::draw(9, 1, s);
        [320 + (h % 2) as i64 * 1407, 320 + ((h >> 32) % 2) as i64 * 1407]
    }),
];

fn joined(grid: Grid, square: Square) -> Links {
    let spot = |s: Square| {
        let at = grid(s);
        [s[0] * SQUARE + at[0], s[1] * SQUARE + at[1]]
    };
    partners(square, spot, &mut 0)
}

#[test]
fn equal_links_are_told_apart_alike_from_both_ends() {
    const SIDE: i64 = 20;
    // A and B are as far apart as A and C, B and C nearer. A search that looks only at the places before
    // a link's far end by distance and square misses one of equal length, and then one end keeps a link
    // that the other drops. By the link's own order both drop it: A-B for C, and A-C for the place of
    // square (0, 0).
    let (a, b, c) = ([0, -1], [1, -1], [1, 0]);
    let columns = GRIDS[0].1;
    for (one, two, stands) in [(a, b, false), (a, c, false), (b, c, true)] {
        let both = (joined(columns, one).joins(one, two), joined(columns, two).joins(two, one));
        assert_eq!(both, (stands, stands), "{one:?} and {two:?}");
    }
    for (name, grid) in GRIDS {
        for middle in [[0, 0], [100_000, -70_000]] {
            let patch = Rect::around(middle, SIDE);
            for square in patch.squares() {
                let links = joined(grid, square);
                assert!(links.of(square).count() <= 5, "{name} {square:?}: two links at 60 degrees or less");
                for other in links.of(square) {
                    let back = joined(grid, other);
                    assert!(back.joins(other, square), "{name}: {square:?} names {other:?} and not back");
                    let third = links.of(square).find(|&third| back.joins(other, third));
                    assert_eq!(third, None, "{name}: {square:?}, {other:?} and it make a triangle");
                }
            }
            // Far from the start the way between two places may leave any patch.
            if middle != [0, 0] {
                continue;
            }
            let mut seen = BTreeSet::from([middle]);
            let mut todo = vec![middle];
            while let Some(square) = todo.pop() {
                for other in joined(grid, square).of(square) {
                    if patch.holds(other) && seen.insert(other) {
                        todo.push(other);
                    }
                }
            }
            let apart = Rect::around(middle, SIDE / 2).squares().filter(|s| !seen.contains(s)).count();
            assert_eq!(apart, 0, "{name}: places the start does not reach");
        }
    }
}

// --- The same everywhere. ---

/// Everything a square's map holds so far.
type Held = (NearLinks, Vec<Place>, Option<Square>);

fn held(survey: &mut Survey, square: Square) -> Held {
    let mut near = NearLinks::NONE;
    survey.near_links(&mut near);
    let places = Rect::neighbours(square).squares().map(|s| survey.place(s)).collect();
    (near, places, survey.centre(region_of(square)))
}

#[test]
fn the_same_places_whichever_is_asked_for_first() {
    let map = map();
    let mut asked = Asked::new();
    for square in [[0, 0], [-7, 12], END] {
        let squares: Vec<Square> = Rect::around(square, 2).squares().collect();
        let mut forward = Survey::new(&map, 5, square, &mut asked).expect("places");
        let first: Vec<_> = squares.iter().map(|&s| forward.place(s)).collect();
        let whole = held(&mut forward, square);
        // The tables are another square's now.
        let mut backward = Survey::new(&map, 5, square, &mut asked).expect("places");
        assert_eq!(held(&mut backward, square), whole, "links first, round {square:?}");
        let mut second: Vec<_> = squares.iter().rev().map(|&s| backward.place(s)).collect();
        second.reverse();
        assert_eq!(second, first, "places last to first, round {square:?}");
        for (&s, &place) in squares.iter().zip(&first) {
            let mut alone = Survey::new(&map, 5, s, &mut asked).expect("places");
            assert_eq!(alone.place(s), place, "{s:?} asked for alone");
        }
    }
}

/// A digest of the maps of the squares round `middle`: their near links, places, centres and countries,
/// their lists, the ground along their roads and on a grid, with the depth at and over each, and their lone
/// buildings.
fn digest(middle: Square) -> u64 {
    let map = lone::lonely();
    let mut asked = Asked::new();
    let (mut builder, mut list) = (Box::new(Builder::new()), List::new());
    let mut numbers = Vec::new();
    for square in Rect::around(middle, 1).squares() {
        let mut survey = Survey::new(&map, 5, square, &mut asked).expect("places");
        let (near, places, centre) = held(&mut survey, square);
        numbers.extend(near.as_slice().iter().flatten().flatten().copied());
        for place in places {
            numbers.extend(place.at);
            numbers.extend([place.height, place.settled, place.kind.map_or(-1, |kind| kind as i64)]);
            numbers.push(survey.spacing(place.square));
            let [x, z] = place.at;
            numbers.extend(map.climate(5, x, z));
            numbers.push(map.land(5, x + 100, z - 100));
        }
        numbers.extend(centre.expect("the map has centres"));

        builder.build(&map, 5, square, &mut list);
        let corner = square.map(|n| n * SQUARE);
        let mut nodes: Vec<[i64; 2]> =
            (0..=4).flat_map(|i| (0..=4).map(move |k| [i * SQUARE / 4, k * SQUARE / 4])).collect();
        for road in &list.roads[..list.road_count] {
            numbers
                .extend(road.ends.into_iter().chain([road.start, road.axis.map(i32::from)]).flatten().map(i64::from));
            numbers.extend([road.len, road.stages.into(), road.kind.into(), road.main.into()].map(i64::from));
            numbers.extend(road.side.map(i64::from));
            numbers.extend(road.height.map(i64::from));
            numbers.extend(road.bores.into_iter().flatten().chain([road.bored.into()]).map(i64::from));
            let on_it = (0..=road.whole()).step_by(2048).map(|t| roads::middle(road, t).map(|at| at / Q));
            nodes.extend(on_it.filter(|at| at.iter().all(|at| (0..=SQUARE).contains(at))));
        }
        for place in &list.places[..list.place_count] {
            numbers.extend(place.at.into_iter().chain([place.height]).map(i64::from));
            numbers.extend([i64::from(place.level_radius), place.crossroads.into()]);
        }
        for [x, z] in nodes {
            let foot = list.foot(&map, 5, corner[0] + x, corner[1] + z);
            numbers.push(foot.ground);
            // Where a tunnel is, its room lies in the levels just under the ground over it.
            let top = foot.ground.div_euclid(NODE * Q) * NODE;
            numbers.extend((1..=24).map(|down| foot.depth(top - down * NODE)));
        }
        for building in &list.lone[..list.lone_count] {
            numbers.extend(building.at.map(i64::from).into_iter().chain([building.floor.into()]));
            numbers.extend([i64::from(building.kind), i64::from(building.door), i64::from(building.variant)]);
        }
    }
    numbers.iter().flat_map(|n| n.to_le_bytes()).fold(OFFSET_BASIS, fnv1a_step)
}

/// On every platform and build (D-276Z5EFVMZJ73CIW): near the start, at the world's end, where a
/// position squared would not fit, and where roads run through hills.
#[test]
fn the_map_is_pinned_across_builds() {
    let pins = (WORLDGEN_VERSION, digest([0, 0]), digest([END[0] - 1, END[1] + 1]), digest([34, 29]));
    // The version on one line with the pins, so that new pins do not go in without a new number.
    assert_eq!(pins, (9, 0x53ab_db27_04cb_11e5, 0x49cb_cb1d_e6ee_a7ef, 0x727a_29d6_d0f8_b405));
}

#[test]
fn read_only_plant_queries_match_list_and_country_state() {
    let map = costliest::Content::PLAIN.map();
    let (mut builder, mut list) = (Box::new(Builder::new()), Box::new(List::new()));
    builder.build(&map, 5, [34, 29], &mut list);
    assert_eq!(list.square(), [34, 29]);

    let own = list.own_place().expect("plain map has places");
    assert!(list.yields_spot(&map, 5, own.at.map(|c| c * Q), 8 * Q, 24 * Q), "place centre yields");
    if let Some(lone) = list.lone_buildings(&map, 5).next() {
        assert!(list.yields_spot(&map, 5, lone.at.map(|c| c * Q), 8 * Q, 24 * Q), "lone corner yields");
    }

    let (shares, whole, _) = map.shares(5, 34 * SQUARE, 29 * SQUARE);
    assert!(whole > 0);
    assert_eq!(shares[..map.countries.len()].iter().sum::<i64>(), whole);
    assert!(shares[map.countries.len()..].iter().all(|&s| s == 0));
    let nearest = map.nearest_country(5, 34 * SQUARE, 29 * SQUARE);
    assert!(nearest < map.countries.len());
    assert_eq!(shares[nearest], *shares[..map.countries.len()].iter().max().expect("non-empty"));
    assert!((0..=65280).contains(&value_noise(5, 902, 100, -200, 8)));
}
