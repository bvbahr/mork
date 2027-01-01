//! The meetings' hulls as Jolt shapes them: a box 5 cm smaller on every side than the car, with 5 cm of radius round
//! it. All of it is our own geometry.

use super::geom::{self, Kind, Quat, V, add, cross, dot, mul, norm, sub, unit};
use super::jolt_loads::CAR_HALF;

/// The radius round the box: Jolt's `cDefaultConvexRadius`, which the shim leaves to the engine.
pub(super) const ROUND: f64 = 0.05;
/// The half sides of the box inside the radius.
pub(super) const INNER: V = [CAR_HALF[0] - ROUND, CAR_HALF[1] - ROUND, CAR_HALF[2] - ROUND];

#[derive(Clone, Copy)]
pub(super) struct Hull {
    pub(super) at: V,
    pub(super) axes: [V; 3],
    /// The half sides of the box inside the radius.
    inner: V,
}

impl Hull {
    /// A car's.
    pub(super) fn of(at: V, turn: Quat) -> Self {
        Self { at, axes: geom::axes(turn), inner: INNER }
    }

    /// That of a box of half sides `half`, rounded as a car's is.
    pub(super) fn boxed(at: V, turn: Quat, half: V) -> Self {
        Self { at, axes: geom::axes(turn), inner: half.map(|h| h - ROUND) }
    }

    fn inner_reach(&self, n: V) -> f64 {
        (0..3).map(|k| self.inner[k] * dot(n, self.axes[k]).abs()).sum()
    }

    /// How far the hull reaches from its middle along `n`, of length one.
    pub(super) fn reach(&self, n: V) -> f64 {
        self.inner_reach(n) + ROUND
    }

    /// The way `n` told in the hull's own axes.
    pub(super) fn turned_in(&self, n: V) -> V {
        [0, 1, 2].map(|k| dot(n, self.axes[k]))
    }

    pub(super) fn local(&self, p: V) -> V {
        self.turned_in(sub(p, self.at))
    }

    pub(super) fn world(&self, p: V) -> V {
        (0..3).fold(self.at, |out, k| add(out, mul(self.axes[k], p[k])))
    }

    /// The place of the inner box nearest `p`.
    fn nearest(&self, p: V) -> V {
        let l = self.local(p);
        self.world([0, 1, 2].map(|k| l[k].clamp(-self.inner[k], self.inner[k])))
    }

    /// How far `p` is from the hull's surface, outwards; nothing inside the inner box.
    pub(super) fn distance(&self, p: V) -> f64 {
        (norm(sub(p, self.nearest(p))) - ROUND).max(0.0)
    }

    pub(super) fn holds(&self, p: V) -> bool {
        norm(sub(p, self.nearest(p))) < ROUND
    }

    /// The inner box's corners.
    pub(super) fn corners(&self) -> [V; 8] {
        std::array::from_fn(|i| {
            self.world([0, 1, 2].map(|k| if i >> k & 1 == 0 { -self.inner[k] } else { self.inner[k] }))
        })
    }

    fn edges(&self) -> impl Iterator<Item = [V; 2]> {
        let corners = self.corners();
        (0..8_usize)
            .flat_map(move |i| (0..3).filter(move |k| i >> k & 1 == 0).map(move |k| [corners[i], corners[i | 1 << k]]))
    }
}

/// Places on the inner box's surface, in the hull's own frame, at most `step` apart.
pub(super) fn surface(step: f64) -> Vec<V> {
    Kind::Hull.surface(ROUND, step)
}

/// The nearest places of two segments.
fn segments([p, p1]: [V; 2], [q, q1]: [V; 2]) -> [V; 2] {
    let (d1, d2, r) = (sub(p1, p), sub(q1, q), sub(p, q));
    let (a, e, f, c, b) = (dot(d1, d1), dot(d2, d2), dot(d2, r), dot(d1, r), dot(d1, d2));
    let across = a * e - b * b;
    let mut s = if across > 1e-12 { ((b * f - c * e) / across).clamp(0.0, 1.0) } else { 0.0 };
    let mut t = (b * s + f) / e;
    if t < 0.0 {
        t = 0.0;
        s = (-c / a).clamp(0.0, 1.0);
    } else if t > 1.0 {
        t = 1.0;
        s = ((b - c) / a).clamp(0.0, 1.0);
    }
    [add(p, mul(d1, s)), add(q, mul(d2, t))]
}

/// How deep the inner boxes are in one another along the axis that parts them most, of the fifteen of two boxes, and
/// that axis, from `a` to `b`. Positive: they are apart, by no more than their distance.
fn parted(a: &Hull, b: &Hull) -> (f64, V) {
    let between = sub(b.at, a.at);
    let mut best = (f64::MIN, [1.0, 0.0, 0.0]);
    let mut ask = |n: V| {
        let long = norm(n);
        if long < 1e-6 {
            return;
        }
        let n = mul(n, 1.0 / long);
        let along = dot(between, n);
        let gap = along.abs() - a.inner_reach(n) - b.inner_reach(n);
        if gap > best.0 {
            best = (gap, if along < 0.0 { mul(n, -1.0) } else { n });
        }
    };
    for k in 0..3 {
        ask(a.axes[k]);
        ask(b.axes[k]);
        for l in 0..3 {
            ask(cross(a.axes[k], b.axes[l]));
        }
    }
    best
}

/// The two hulls' distance, negative by how deep they are in one another, and the way from `a` to `b` in which they
/// are that far apart or that deep.
pub(super) fn between(a: &Hull, b: &Hull) -> (f64, V) {
    let (sat, n) = parted(a, b);
    if sat <= 0.0 {
        return (sat - 2.0 * ROUND, n);
    }
    // Apart, the nearest places of two boxes are a corner of one and a place of the other, or places of two edges.
    let mut best = (f64::MAX, n);
    let mut ask = |p: V, q: V| {
        let way = sub(q, p);
        let far = norm(way);
        if far < best.0 {
            best = (far, if far > 1e-9 { mul(way, 1.0 / far) } else { n });
        }
    };
    for p in a.corners() {
        ask(p, b.nearest(p));
    }
    for q in b.corners() {
        ask(a.nearest(q), q);
    }
    for one in a.edges() {
        for other in b.edges() {
            let [p, q] = segments(one, other);
            ask(p, q);
        }
    }
    (best.0 - 2.0 * ROUND, best.1)
}

/// The outline of a set of places in a plane.
fn outline(mut points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let turn = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut out: Vec<[f64; 2]> = Vec::new();
    for _ in 0..2 {
        let from = out.len();
        for &p in &points {
            while out.len() >= from + 2 && turn(out[out.len() - 2], out[out.len() - 1], p) <= 1e-12 {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
        points.reverse();
    }
    out
}

/// Whether the two hulls' shadows, cast along `n`, share any of the plane.
pub(super) fn shadows_overlap(hulls: &[Hull; 2], n: V) -> bool {
    let other = if n[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let u = unit(cross(n, other));
    let v = cross(n, u);
    let shadows = hulls.map(|h| outline(h.corners().map(|p| [dot(p, u), dot(p, v)]).to_vec()));
    let edges = |s: &[[f64; 2]]| (0..s.len()).map(|i| [s[i], s[(i + 1) % s.len()]]).collect::<Vec<_>>();
    // Two convex outlines apart have a side of one with the whole other outside it.
    let parts = |s: &[[f64; 2]], t: &[[f64; 2]]| {
        edges(s).iter().any(|&[a, b]| {
            let out = [b[1] - a[1], a[0] - b[0]];
            t.iter().all(|p| (p[0] - a[0]) * out[0] + (p[1] - a[1]) * out[1] > 0.0)
        })
    };
    if !parts(&shadows[0], &shadows[1]) && !parts(&shadows[1], &shadows[0]) {
        return true;
    }
    // Apart as outlines: the radius round them can still make them meet.
    let near = |s: &[[f64; 2]], t: &[[f64; 2]]| {
        s.iter().any(|p| {
            edges(t).iter().any(|&[a, b]| {
                let (e, d) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
                let t = ((d[0] * e[0] + d[1] * e[1]) / (e[0] * e[0] + e[1] * e[1])).clamp(0.0, 1.0);
                (d[0] - e[0] * t).hypot(d[1] - e[1] * t) < 2.0 * ROUND
            })
        })
    };
    near(&shadows[0], &shadows[1]) || near(&shadows[1], &shadows[0])
}
