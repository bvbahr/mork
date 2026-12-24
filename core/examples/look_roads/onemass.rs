//! The map layout's one-mass model of the seat (`map-layout-sketch`, proto/map-layout 415e706fcc, `ride`), as it was,
//! over the same baked ground and line as the car.

/// The seat's shake in g RMS of a sprung mass on four wheels along a line, from `line(s)` its place in metres.
pub fn ride(line: impl Fn(f64) -> [f64; 2], long: f64, speed: f64, mut ground: impl FnMut(f64, f64) -> f64) -> f64 {
    let (w, zeta) = (2.0 * std::f64::consts::PI * 1.4, 0.35);
    let dt = 1.0 / 240.0;
    let mut under = |s: f64| {
        let (p, q) = (line(s - 0.1), line(s + 0.1));
        let d = [(q[0] - p[0]) / 0.2, (q[1] - p[1]) / 0.2];
        let l = d[0].hypot(d[1]).max(1e-6);
        let (d, o) = ([d[0] / l, d[1] / l], line(s));
        let mut sum = 0.0;
        for along in [-1.4, 1.4] {
            for across in [-0.8, 0.8] {
                // The tyre bridges what lies within some 0.4 m.
                for part in [-0.2, 0.0, 0.2] {
                    sum += ground(
                        o[0] + d[0] * (along + part) - d[1] * across,
                        o[1] + d[1] * (along + part) + d[0] * across,
                    );
                }
            }
        }
        sum / 12.0
    };
    let mut y = under(0.0);
    let (mut v, mut before, mut sum, mut n) = (0.0, y, 0.0, 0.0);
    let mut s = 0.0;
    while s < long {
        let g = under(s);
        let gv = (g - before) / dt;
        before = g;
        let force = (w * w * (g - y) + 2.0 * zeta * w * (gv - v) + 9.81).max(0.0);
        let a = force - 9.81;
        v += a * dt;
        y += v * dt;
        if s > speed * 0.5 {
            sum += a * a;
            n += 1.0;
        }
        s += speed * dt;
    }
    (sum / n as f64).sqrt() / 9.81
}
