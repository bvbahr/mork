// Rigid box geometry builder and exact 15-axis SAT OBB overlap test.

import { add, applyXform, cross, dot, len, qinv, qmul, qrot, sub, unit } from './math.ts';
import type { Quat, Vec3, Vec4, Xform } from './math.ts';

export interface Box {
  readonly lo: Vec3;
  readonly hi: Vec3;
}

export function box(lo: Vec3, hi: Vec3): Box {
  return { lo, hi };
}

/** A box spanning segment `p..q` padded by `half` on the two axes shorter than the segment's long axis. */
export function limbBox(p: Vec3, q: Vec3, half: Vec3): Box {
  const lo: [number, number, number] = [Math.min(p[0], q[0]), Math.min(p[1], q[1]), Math.min(p[2], q[2])];
  const hi: [number, number, number] = [Math.max(p[0], q[0]), Math.max(p[1], q[1]), Math.max(p[2], q[2])];
  let longAxis = 0;
  if (hi[1] - lo[1] > hi[longAxis]! - lo[longAxis]!) longAxis = 1;
  if (hi[2] - lo[2] > hi[longAxis]! - lo[longAxis]!) longAxis = 2;
  for (let i = 0; i < 3; i++) {
    if (i !== longAxis) {
      lo[i] = lo[i]! - half[i]!;
      hi[i] = hi[i]! + half[i]!;
    }
  }
  return { lo, hi };
}

export function boxCorners(b: Box): Vec3[] {
  const out: Vec3[] = [];
  for (let i = 0; i < 2; i++) {
    for (let j = 0; j < 2; j++) {
      for (let k = 0; k < 2; k++) {
        out.push([(i === 0 ? b.lo : b.hi)[0], (j === 0 ? b.lo : b.hi)[1], (k === 0 ? b.lo : b.hi)[2]]);
      }
    }
  }
  return out;
}

export function boxBottomCorners(b: Box): Vec3[] {
  return boxCorners(b).filter((c) => c[1] === b.lo[1]);
}

const BOX_FACES: readonly { readonly verts: readonly [number, number, number, number]; readonly normal: Vec3 }[] = [
  { verts: [4, 6, 7, 5], normal: [1, 0, 0] },
  { verts: [0, 1, 3, 2], normal: [-1, 0, 0] },
  { verts: [2, 3, 7, 6], normal: [0, 1, 0] },
  { verts: [0, 4, 5, 1], normal: [0, -1, 0] },
  { verts: [1, 5, 7, 3], normal: [0, 0, 1] },
  { verts: [0, 2, 6, 4], normal: [0, 0, -1] },
];

export interface RigidBoxMesh {
  readonly positions: Vec3[];
  readonly normals: Vec3[];
  readonly colors: Vec4[];
  readonly joints: number[];
  readonly indices: number[];
}

export function buildRigidBoxesMesh(
  bones: readonly string[],
  boxes: Readonly<Record<string, Box>>,
  restPos: Readonly<Record<string, Vec3>>,
  restWorld: Readonly<Record<string, Quat>>,
  tPos: Readonly<Record<string, Vec3>>,
  tWorld: Readonly<Record<string, Quat>>,
  colorOf: (bone: string, faceNormal: Vec3) => Vec4,
): RigidBoxMesh {
  const positions: Vec3[] = [];
  const normals: Vec3[] = [];
  const colors: Vec4[] = [];
  const joints: number[] = [];
  const indices: number[] = [];

  for (let bi = 0; bi < bones.length; bi++) {
    const b = bones[bi]!;
    const corners = boxCorners(boxes[b]!);
    const turn = qmul(restWorld[b]!, qinv(tWorld[b]!));
    const rp = restPos[b]!;
    const tp = tPos[b]!;
    for (const face of BOX_FACES) {
      const at = positions.length;
      const worldNormal = unit(qrot(turn, face.normal));
      const color = colorOf(b, face.normal);
      for (const cornerIdx of face.verts) {
        positions.push(add(rp, qrot(turn, sub(corners[cornerIdx]!, tp))));
        normals.push(worldNormal);
        colors.push(color);
        joints.push(bi);
      }
      indices.push(at, at + 1, at + 2, at, at + 2, at + 3);
    }
  }

  return { positions, normals, colors, joints, indices };
}

/** Exact 15-axis Separating Axis Theorem penetration depth between two oriented bounding boxes. */
export function obbPenetration(boxA: Box, xA: Xform, boxB: Box, xB: Xform): number {
  const cA: Vec3 = [0.5 * (boxA.lo[0] + boxA.hi[0]), 0.5 * (boxA.lo[1] + boxA.hi[1]), 0.5 * (boxA.lo[2] + boxA.hi[2])];
  const hA: Vec3 = [0.5 * (boxA.hi[0] - boxA.lo[0]), 0.5 * (boxA.hi[1] - boxA.lo[1]), 0.5 * (boxA.hi[2] - boxA.lo[2])];
  const cB: Vec3 = [0.5 * (boxB.lo[0] + boxB.hi[0]), 0.5 * (boxB.lo[1] + boxB.hi[1]), 0.5 * (boxB.lo[2] + boxB.hi[2])];
  const hB: Vec3 = [0.5 * (boxB.hi[0] - boxB.lo[0]), 0.5 * (boxB.hi[1] - boxB.lo[1]), 0.5 * (boxB.hi[2] - boxB.lo[2])];
  const posA = applyXform(xA, cA);
  const posB = applyXform(xB, cB);
  const d = sub(posB, posA);
  const axesA: readonly [Vec3, Vec3, Vec3] = [
    [xA.r[0], xA.r[3], xA.r[6]],
    [xA.r[1], xA.r[4], xA.r[7]],
    [xA.r[2], xA.r[5], xA.r[8]],
  ];
  const axesB: readonly [Vec3, Vec3, Vec3] = [
    [xB.r[0], xB.r[3], xB.r[6]],
    [xB.r[1], xB.r[4], xB.r[7]],
    [xB.r[2], xB.r[5], xB.r[8]],
  ];
  const axes: Vec3[] = [...axesA, ...axesB];
  for (const a of axesA) {
    for (const b of axesB) {
      const cr = cross(a, b);
      if (len(cr) > 1e-8) axes.push(unit(cr));
    }
  }
  let minOverlap = Infinity;
  for (const axis of axes) {
    const rA =
      hA[0] * Math.abs(dot(axesA[0], axis)) +
      hA[1] * Math.abs(dot(axesA[1], axis)) +
      hA[2] * Math.abs(dot(axesA[2], axis));
    const rB =
      hB[0] * Math.abs(dot(axesB[0], axis)) +
      hB[1] * Math.abs(dot(axesB[1], axis)) +
      hB[2] * Math.abs(dot(axesB[2], axis));
    const overlap = rA + rB - Math.abs(dot(d, axis));
    if (overlap <= 0) return 0;
    if (overlap < minOverlap) minOverlap = overlap;
  }
  return minOverlap;
}
