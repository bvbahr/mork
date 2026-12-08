//! Rotation arithmetic, written to round exactly as skelly-assets' JavaScript does (mobgen `core/math.ts`,
//! `site/clipFrames.mjs`): the same operations in the same order, so results agree to the last bits
//! wherever the platform's `sin`, `cos`, `acos` and friends agree.

use std::f64::consts::PI;

pub type Vec3 = [f64; 3];
/// Row-major 3x3.
pub type Mat3 = [f64; 9];
/// A quaternion as x, y, z, w.
pub type Quat = [f64; 4];

pub const IDENTITY: Mat3 = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
pub const IDENTITY_Q: Quat = [0.0, 0.0, 0.0, 1.0];

/// `Math.max(lo, Math.min(hi, x))`.
pub fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
    lo.max(hi.min(x))
}

fn rad(deg: f64) -> f64 {
    deg * PI / 180.0
}

pub fn mul_mm(a: &Mat3, b: &Mat3) -> Mat3 {
    let mut out = [0.0; 9];
    for i in 0..3 {
        for j in 0..3 {
            out[i * 3 + j] = a[i * 3] * b[j] + a[i * 3 + 1] * b[3 + j] + a[i * 3 + 2] * b[6 + j];
        }
    }
    out
}

/// `m * v`, as site/kinematics.mjs's `mulMV`.
pub fn mul_mv(m: &Mat3, v: &Vec3) -> Vec3 {
    [
        m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
        m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
        m[6] * v[0] + m[7] * v[1] + m[8] * v[2],
    ]
}

pub fn transpose(m: &Mat3) -> Mat3 {
    [m[0], m[3], m[6], m[1], m[4], m[7], m[2], m[5], m[8]]
}

/// Rotation about x by `deg` degrees.
pub fn rot_x(deg: f64) -> Mat3 {
    let (s, c) = (rad(deg).sin(), rad(deg).cos());
    [1.0, 0.0, 0.0, 0.0, c, -s, 0.0, s, c]
}

pub fn rot_y(deg: f64) -> Mat3 {
    let (s, c) = (rad(deg).sin(), rad(deg).cos());
    [c, 0.0, s, 0.0, 1.0, 0.0, -s, 0.0, c]
}

pub fn rot_z(deg: f64) -> Mat3 {
    let (s, c) = (rad(deg).sin(), rad(deg).cos());
    [c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0]
}

/// Rotation about an axis (Rodrigues); the axis need not be a unit vector.
pub fn rot_axis(axis: Vec3, deg: f64) -> Mat3 {
    let len = axis[0].hypot(axis[1]).hypot(axis[2]);
    // JavaScript's `Math.hypot(x, y, z)` and this agree to an ulp or two; the length only scales the axis.
    let (x, y, z) = (axis[0] * (1.0 / len), axis[1] * (1.0 / len), axis[2] * (1.0 / len));
    let t = rad(deg);
    let (s, c) = (t.sin(), t.cos());
    let k = 1.0 - c;
    [
        x * x * k + c,
        x * y * k - z * s,
        x * z * k + y * s,
        y * x * k + z * s,
        y * y * k + c,
        y * z * k - x * s,
        z * x * k - y * s,
        z * y * k + x * s,
        z * z * k + c,
    ]
}

/// The turn `z`, then `y`, then `x` degrees compose as `rotZ * rotY * rotX`.
pub fn euler_to_mat(x: f64, y: f64, z: f64) -> Mat3 {
    mul_mm(&mul_mm(&rot_z(z), &rot_y(y)), &rot_x(x))
}

pub fn quat_to_mat(q: &Quat) -> Mat3 {
    let [x, y, z, w] = *q;
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, xy, xz) = (x * x2, x * y2, x * z2);
    let (yy, yz, zz) = (y * y2, y * z2, z * z2);
    let (wx, wy, wz) = (w * x2, w * y2, w * z2);
    [1.0 - (yy + zz), xy - wz, xz + wy, xy + wz, 1.0 - (xx + zz), yz - wx, xz - wy, yz + wx, 1.0 - (xx + yy)]
}

/// Shepperd's method, as mobgen's `mat3ToQuat`.
pub fn mat_to_quat(m: &Mat3) -> Quat {
    let [m00, m01, m02, m10, m11, m12, m20, m21, m22] = *m;
    let trace = m00 + m11 + m22;
    if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        return [(m21 - m12) / s, (m02 - m20) / s, (m10 - m01) / s, s / 4.0];
    }
    if m00 > m11 && m00 > m22 {
        let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
        return [s / 4.0, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s];
    }
    if m11 > m22 {
        let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
        return [(m01 + m10) / s, s / 4.0, (m12 + m21) / s, (m02 - m20) / s];
    }
    let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
    [(m02 + m20) / s, (m12 + m21) / s, s / 4.0, (m10 - m01) / s]
}

/// The shorter arc from `a` to `b`, `weight` of the way; nearly parallel quaternions are lerped and normalised.
pub fn slerp(a: &Quat, b: &Quat, weight: f64) -> Quat {
    let [mut bx, mut by, mut bz, mut bw] = *b;
    let mut cos = a[0] * bx + a[1] * by + a[2] * bz + a[3] * bw;
    if cos < 0.0 {
        cos = -cos;
        (bx, by, bz, bw) = (-bx, -by, -bz, -bw);
    }
    if cos > 0.9995 {
        let x = a[0] + (bx - a[0]) * weight;
        let y = a[1] + (by - a[1]) * weight;
        let z = a[2] + (bz - a[2]) * weight;
        let w = a[3] + (bw - a[3]) * weight;
        let n = (x * x + y * y + z * z + w * w).sqrt();
        let n = if n == 0.0 { 1.0 } else { n };
        return [x / n, y / n, z / n, w / n];
    }
    let half = clamp(cos, -1.0, 1.0).acos();
    let sin = half.sin();
    let wa = ((1.0 - weight) * half).sin() / sin;
    let wb = (weight * half).sin() / sin;
    [a[0] * wa + bx * wb, a[1] * wa + by * wb, a[2] * wa + bz * wb, a[3] * wa + bw * wb]
}
