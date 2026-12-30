//! Bodies and obstacles in metres, and how far apart they are. All of it our own: the rules ask the engine nothing but
//! a body's pose and speed.

pub(super) type V = [f64; 3];

pub(super) fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub(super) fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(super) fn mul(a: V, s: f64) -> V {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub(super) fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(super) fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub(super) fn norm(a: V) -> f64 {
    dot(a, a).sqrt()
}
pub(super) fn unit(a: V) -> V {
    mul(a, 1.0 / norm(a))
}

/// A turn as `[x, y, z, w]`.
pub(super) type Quat = [f64; 4];

pub(super) const LEVEL: Quat = [0.0, 0.0, 0.0, 1.0];

/// The turn by `angle` about the unit `axis`.
pub(super) fn about(axis: V, angle: f64) -> Quat {
    let (sin, cos) = (angle / 2.0).sin_cos();
    [axis[0] * sin, axis[1] * sin, axis[2] * sin, cos]
}

/// The shortest turn that brings y onto the unit `to`.
pub(super) fn y_onto(to: V) -> Quat {
    let cos = to[1].clamp(-1.0, 1.0);
    let axis = [to[2], 0.0, -to[0]];
    if norm(axis) < 1e-9 {
        return if cos > 0.0 { LEVEL } else { about([1.0, 0.0, 0.0], std::f64::consts::PI) };
    }
    about(unit(axis), cos.acos())
}

/// The body's own axes in the world.
pub(super) fn axes(q: Quat) -> [V; 3] {
    let [x, y, z, w] = q;
    [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + z * w), 2.0 * (x * z - y * w)],
        [2.0 * (x * y - z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + x * w)],
        [2.0 * (x * z + y * w), 2.0 * (y * z - x * w), 1.0 - 2.0 * (x * x + y * y)],
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Crate,
    Hull,
    Wheel,
}

/// The wheel's radius and half its width; its axle is its own y.
pub(super) const WHEEL: [f64; 2] = [0.35, 0.125];

impl Kind {
    pub(super) const ALL: [Self; 3] = [Self::Crate, Self::Hull, Self::Wheel];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Crate => "crate",
            Self::Hull => "hull",
            Self::Wheel => "wheel",
        }
    }

    pub(super) fn mass(self) -> f64 {
        match self {
            Self::Crate => 40.0,
            Self::Hull => 1200.0,
            Self::Wheel => 20.0,
        }
    }

    /// Half the sides of a box, the body's own.
    pub(super) fn half(self) -> V {
        match self {
            Self::Crate => [0.25; 3],
            Self::Hull => [2.2, 0.6, 0.9],
            Self::Wheel => [WHEEL[0], WHEEL[1], WHEEL[0]],
        }
    }

    /// The farthest the body reaches from its middle the way of the unit `dir`, turned by `q`.
    pub(super) fn reach(self, q: Quat, dir: V) -> f64 {
        let a = axes(q);
        if self == Self::Wheel {
            let along = dot(dir, a[1]);
            return WHEEL[1] * along.abs() + WHEEL[0] * (1.0 - along * along).max(0.0).sqrt();
        }
        let half = self.half();
        (0..3).map(|k| half[k] * dot(dir, a[k]).abs()).sum()
    }

    /// The body's place nearest `p`.
    fn nearest(self, at: V, a: &[V; 3], p: V) -> V {
        let d = sub(p, at);
        let mut local = [dot(d, a[0]), dot(d, a[1]), dot(d, a[2])];
        if self == Self::Wheel {
            local[1] = local[1].clamp(-WHEEL[1], WHEEL[1]);
            let radial = local[0].hypot(local[2]);
            if radial > WHEEL[0] {
                local[0] *= WHEEL[0] / radial;
                local[2] *= WHEEL[0] / radial;
            }
        } else {
            let half = self.half();
            for k in 0..3 {
                local[k] = local[k].clamp(-half[k], half[k]);
            }
        }
        (0..3).fold(at, |out, k| add(out, mul(a[k], local[k])))
    }

    /// Places on the surface and edges of the body made `by` smaller on every side, at most `step` apart, in the
    /// body's own frame.
    pub(super) fn surface(self, by: f64, step: f64) -> Vec<V> {
        let mut out = Vec::new();
        let ticks = |half: f64| {
            let n = (2.0 * half / step).ceil().max(1.0) as usize;
            (0..=n).map(move |i| -half + 2.0 * half * i as f64 / n as f64)
        };
        if self == Self::Wheel {
            let (r, w) = (WHEEL[0] - by, WHEEL[1] - by);
            let ring = |out: &mut Vec<V>, radius: f64, y: f64| {
                let n = (std::f64::consts::TAU * radius / step).ceil().max(1.0) as usize;
                for i in 0..n {
                    let (sin, cos) = (std::f64::consts::TAU * i as f64 / n as f64).sin_cos();
                    out.push([radius * cos, y, radius * sin]);
                }
            };
            for y in ticks(w) {
                ring(&mut out, r, y);
            }
            let rings = (r / step).ceil() as usize;
            for i in 0..rings {
                for y in [-w, w] {
                    ring(&mut out, r * i as f64 / rings as f64, y);
                }
            }
            return out;
        }
        let half = self.half().map(|h| h - by);
        for axis in 0..3 {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            for side in [-half[axis], half[axis]] {
                for a in ticks(half[u]) {
                    for b in ticks(half[v]) {
                        let mut p = [0.0; 3];
                        (p[axis], p[u], p[v]) = (side, a, b);
                        out.push(p);
                    }
                }
            }
        }
        out
    }
}

/// What a case strikes.
#[derive(Clone, Copy, Debug)]
pub(super) enum Obstacle {
    /// A box along the axes.
    Block { low: V, high: V },
    /// An upright cylinder.
    Trunk { centre: [f64; 2], radius: f64, low: f64, high: f64 },
    /// The solid of a slant: in the voxel from `low`, of edge `edge`, where the height is under the way uphill, which is
    /// axis `axis`, towards its higher end if `up`.
    Wedge { low: V, edge: f64, axis: usize, up: bool },
}

impl Obstacle {
    /// Its middle, and it made `by` smaller on every side.
    pub(super) fn core(&self, by: f64) -> (V, Self) {
        match *self {
            Self::Block { low, high } => (
                [0, 1, 2].map(|k| f64::midpoint(low[k], high[k])),
                Self::Block { low: low.map(|c| c + by), high: high.map(|c| c - by) },
            ),
            Self::Trunk { centre, radius, low, high } => (
                [centre[0], f64::midpoint(low, high), centre[1]],
                Self::Trunk { centre, radius: radius - by, low: low + by, high: high - by },
            ),
            Self::Wedge { low, edge, axis, up } => {
                // The sloped side is `by` off too: its corners go in by more along the way uphill.
                let mut inner = low.map(|c| c + by);
                if up {
                    inner[axis] = low[axis] + by * (1.0 + std::f64::consts::SQRT_2);
                }
                let less = by * (2.0 + std::f64::consts::SQRT_2);
                (low.map(|c| c + edge / 2.0), Self::Wedge { low: inner, edge: edge - less, axis, up })
            }
        }
    }

    /// The obstacle's place nearest `p`.
    fn nearest(&self, p: V) -> V {
        match *self {
            Self::Block { low, high } => [0, 1, 2].map(|k| p[k].clamp(low[k], high[k])),
            Self::Trunk { centre, radius, low, high } => {
                let (x, z) = (p[0] - centre[0], p[2] - centre[1]);
                let out = x.hypot(z);
                let s = if out > radius { radius / out } else { 1.0 };
                [centre[0] + x * s, p[1].clamp(low, high), centre[1] + z * s]
            }
            Self::Wedge { low, edge, axis, up } => {
                let u = p[axis] - low[axis];
                let (u, y) = in_wedge(if up { u } else { edge - u }, p[1] - low[1], edge);
                let cross = 2 - axis;
                let mut out = p;
                out[axis] = low[axis] + if up { u } else { edge - u };
                out[1] = low[1] + y;
                out[cross] = p[cross].clamp(low[cross], low[cross] + edge);
                out
            }
        }
    }
}

/// The place of the triangle `(0, 0)`, `(edge, 0)`, `(edge, edge)` nearest `(u, y)`.
fn in_wedge(u: f64, y: f64, edge: f64) -> (f64, f64) {
    if y >= 0.0 && u <= edge && y <= u {
        return (u, y);
    }
    let corners = [(0.0, 0.0), (edge, 0.0), (edge, edge)];
    let on = |(a, b): (f64, f64), (c, d): (f64, f64)| {
        let (e, f) = (c - a, d - b);
        let t = (((u - a) * e + (y - b) * f) / (e * e + f * f)).clamp(0.0, 1.0);
        (a + t * e, b + t * f)
    };
    let sides = (0..3).map(|k| on(corners[k], corners[(k + 1) % 3]));
    let far = |(a, b): (f64, f64)| (a - u).hypot(b - y);
    sides.min_by(|&a, &b| far(a).total_cmp(&far(b))).expect("three sides")
}

/// How far the body is from the obstacle, by walking between the two nearest places, both being convex.
pub(super) fn gap(kind: Kind, at: V, q: Quat, obstacle: &Obstacle) -> f64 {
    let a = axes(q);
    let mut on_body = at;
    let mut last = f64::MAX;
    for _ in 0..2000 {
        let on_obstacle = obstacle.nearest(on_body);
        on_body = kind.nearest(at, &a, on_obstacle);
        let apart = norm(sub(on_body, on_obstacle));
        if last - apart < 1e-9 {
            return apart;
        }
        last = apart;
    }
    last
}
