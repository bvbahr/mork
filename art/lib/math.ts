// Pure 64-bit vector, quaternion, matrix and core-compatible ground-fit arithmetic shared by figure
// sources and the bake. Uses explicit sqrt sums rather than Math.hypot so outputs depend only on
// IEEE 754 operations and V8's built-in trig implementations across CPUs.

export type Vec3 = readonly [number, number, number];
export type Vec4 = readonly [number, number, number, number];
export type Quat = readonly [number, number, number, number];
export type Mat3 = readonly [
  number, number, number,
  number, number, number,
  number, number, number,
];
export type Xform = { readonly r: Mat3; readonly t: Vec3 };
export type Extent = { readonly bone: number; readonly min: Vec3; readonly max: Vec3 };

export const ID: Quat = [0, 0, 0, 1];
export const IDENTITY: Mat3 = [1, 0, 0, 0, 1, 0, 0, 0, 1];
export const RAD = Math.PI / 180;
export const DEG = 180 / Math.PI;
export const GROUND_SMOOTHING = 0.006;

export function canonNum(x: number): number {
  if (!Number.isFinite(x)) throw new Error(`non-finite number: ${x}`);
  return Object.is(x, -0) ? 0 : x;
}

export function canonF32(x: number): number {
  const y = Math.fround(canonNum(x));
  return Object.is(y, -0) ? 0 : y;
}

export function add(a: Vec3, b: Vec3): Vec3 {
  return [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
}

export function sub(a: Vec3, b: Vec3): Vec3 {
  return [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
}

export function scale(a: Vec3, s: number): Vec3 {
  return [a[0] * s, a[1] * s, a[2] * s];
}

export function dot(a: Vec3, b: Vec3): number {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

export function cross(a: Vec3, b: Vec3): Vec3 {
  return [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ];
}

export function len(a: Vec3): number {
  return Math.sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2]);
}

export function unit(a: Vec3): Vec3 {
  const n = len(a);
  if (!(n > 0)) throw new Error('cannot normalise zero vector');
  return [a[0] / n, a[1] / n, a[2] / n];
}

export function clamp(x: number, lo: number, hi: number): number {
  return x < lo ? lo : x > hi ? hi : x;
}

export function qmul(a: Quat, b: Quat): Quat {
  return [
    a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
    a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
    a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
    a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
  ];
}

export function qinv(q: Quat): Quat {
  return [-q[0], -q[1], -q[2], q[3]];
}

export function qnorm(q: Quat): Quat {
  const n = Math.sqrt(q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]);
  if (!(n > 0)) throw new Error('cannot normalise zero quaternion');
  return [q[0] / n, q[1] / n, q[2] / n, q[3] / n];
}

export function qrot(q: Quat, v: Vec3): Vec3 {
  const p = qmul(qmul(q, [v[0], v[1], v[2], 0]), qinv(q));
  return [p[0], p[1], p[2]];
}

export function ax(axis: 0 | 1 | 2, deg: number): Quat {
  const h = (deg * RAD) / 2;
  const s = Math.sin(h);
  const c = Math.cos(h);
  return axis === 0 ? [s, 0, 0, c] : axis === 1 ? [0, s, 0, c] : [0, 0, s, c];
}

export function slerp(a: Quat, b: Quat, t: number): Quat {
  let cos = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
  let b0 = b[0];
  let b1 = b[1];
  let b2 = b[2];
  let b3 = b[3];
  if (cos < 0) {
    cos = -cos;
    b0 = -b0;
    b1 = -b1;
    b2 = -b2;
    b3 = -b3;
  }
  if (cos > 0.9995) {
    return qnorm([
      a[0] + (b0 - a[0]) * t,
      a[1] + (b1 - a[1]) * t,
      a[2] + (b2 - a[2]) * t,
      a[3] + (b3 - a[3]) * t,
    ]);
  }
  const half = Math.acos(clamp(cos, -1, 1));
  const s = Math.sin(half);
  const wa = Math.sin((1 - t) * half) / s;
  const wb = Math.sin(t * half) / s;
  return [a[0] * wa + b0 * wb, a[1] * wa + b1 * wb, a[2] * wa + b2 * wb, a[3] * wa + b3 * wb];
}

export function quatAngleDeg(a: Quat, b: Quat): number {
  const d = qmul(qinv(a), b);
  const v = Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
  return 2 * Math.atan2(v, Math.abs(d[3])) * DEG;
}

export function quatToMat(q: Quat): Mat3 {
  const [x, y, z, w] = q;
  const x2 = x + x;
  const y2 = y + y;
  const z2 = z + z;
  const xx = x * x2;
  const xy = x * y2;
  const xz = x * z2;
  const yy = y * y2;
  const yz = y * z2;
  const zz = z * z2;
  const wx = w * x2;
  const wy = w * y2;
  const wz = w * z2;
  return [
    1 - (yy + zz), xy - wz, xz + wy,
    xy + wz, 1 - (xx + zz), yz - wx,
    xz - wy, yz + wx, 1 - (xx + yy),
  ];
}

export function matToQuat(m: Mat3): Quat {
  const tr = m[0] + m[4] + m[8];
  if (tr > 0) {
    const s = Math.sqrt(tr + 1) * 2;
    return qnorm([(m[7] - m[5]) / s, (m[2] - m[6]) / s, (m[3] - m[1]) / s, 0.25 * s]);
  }
  if (m[0] > m[4] && m[0] > m[8]) {
    const s = Math.sqrt(1 + m[0] - m[4] - m[8]) * 2;
    return qnorm([0.25 * s, (m[1] + m[3]) / s, (m[2] + m[6]) / s, (m[7] - m[5]) / s]);
  }
  if (m[4] > m[8]) {
    const s = Math.sqrt(1 + m[4] - m[0] - m[8]) * 2;
    return qnorm([(m[1] + m[3]) / s, 0.25 * s, (m[5] + m[7]) / s, (m[2] - m[6]) / s]);
  }
  const s = Math.sqrt(1 + m[8] - m[0] - m[4]) * 2;
  return qnorm([(m[2] + m[6]) / s, (m[5] + m[7]) / s, 0.25 * s, (m[3] - m[1]) / s]);
}

export function mulMM(a: Mat3, b: Mat3): Mat3 {
  return [
    a[0] * b[0] + a[1] * b[3] + a[2] * b[6],
    a[0] * b[1] + a[1] * b[4] + a[2] * b[7],
    a[0] * b[2] + a[1] * b[5] + a[2] * b[8],
    a[3] * b[0] + a[4] * b[3] + a[5] * b[6],
    a[3] * b[1] + a[4] * b[4] + a[5] * b[7],
    a[3] * b[2] + a[4] * b[5] + a[5] * b[8],
    a[6] * b[0] + a[7] * b[3] + a[8] * b[6],
    a[6] * b[1] + a[7] * b[4] + a[8] * b[7],
    a[6] * b[2] + a[7] * b[5] + a[8] * b[8],
  ];
}

export function mulMV(m: Mat3, v: Vec3): Vec3 {
  return [
    m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
    m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
    m[6] * v[0] + m[7] * v[1] + m[8] * v[2],
  ];
}

export function applyXform(x: Xform, p: Vec3): Vec3 {
  return add(mulMV(x.r, p), x.t);
}

export function composeXform(a: Xform, b: Xform): Xform {
  return { r: mulMM(a.r, b.r), t: add(mulMV(a.r, b.t), a.t) };
}

export function fk(
  heads: readonly Vec3[],
  parents: readonly number[],
  root: Vec3,
  rots: readonly Mat3[],
): Xform[] {
  const out: Xform[] = [];
  for (let i = 0; i < heads.length; i++) {
    const h = heads[i]!;
    const r = rots[i]!;
    const p = parents[i]!;
    const lt = sub(h, mulMV(r, h));
    if (p < 0) {
      out.push({ r, t: add(lt, root) });
    } else {
      const pw = out[p]!;
      out.push({ r: mulMM(pw.r, r), t: add(mulMV(pw.r, lt), pw.t) });
    }
  }
  return out;
}

export function groundOffset(
  heads: readonly Vec3[],
  parents: readonly number[],
  extents: readonly Extent[],
  rots: readonly Mat3[],
): number {
  const xforms = fk(heads, parents, [0, 0, 0], rots);
  const heights: number[] = [];
  for (const e of extents) {
    const xf = xforms[e.bone]!;
    for (const px of [e.min[0], e.max[0]]) {
      for (const py of [e.min[1], e.max[1]]) {
        for (const pz of [e.min[2], e.max[2]]) {
          heights.push(applyXform(xf, [px, py, pz])[1]);
        }
      }
    }
  }
  let lowest = Infinity;
  for (const h of heights) {
    if (h < lowest) lowest = h;
  }
  let sum = 0;
  for (const h of heights) sum += Math.exp(-(h - lowest) / GROUND_SMOOTHING);
  return -(lowest - GROUND_SMOOTHING * Math.log(sum));
}
