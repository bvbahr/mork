// Generic analytical two-bone leg IK and smooth trapezoid lift envelope.

import { add, clamp, cross, dot, len, qinv, qmul, qnorm, qrot, scale, sub, unit } from './math.ts';
import type { Quat, Vec3 } from './math.ts';
import type { SampledPose } from './ual.ts';

export interface LegChain {
  readonly thigh: string;
  readonly calf: string;
  readonly foot: string;
  readonly ball: string;
}

export function trapezoidRamp(k: number, a: number, r1: number, r2: number, b: number, height: number): number {
  if (k <= a || k >= b) return 0;
  if (k < r1) {
    const s = Math.sin((0.5 * Math.PI * (k - a)) / (r1 - a));
    return height * s * s;
  }
  if (k <= r2) return height;
  const c = Math.cos((0.5 * Math.PI * (k - r2)) / (b - r2));
  return height * c * c;
}

function arcQuat(from: Vec3, to: Vec3): Quat {
  const c = cross(from, to);
  return qnorm([c[0], c[1], c[2], dot(from, to) + len(from) * len(to)]);
}

/**
 * Lifts a leg's ankle by `[0, deltaY, 0]` via two-bone analytical IK while preserving the foot's world
 * orientation and keeping the knee bend on the natural side of the thigh hinge.
 */
export function liftAnkle(
  frame: SampledPose,
  leg: LegChain,
  parentOf: Readonly<Record<string, string | null>>,
  restWorld: Readonly<Record<string, Quat>>,
  hingeRest: Vec3,
  deltaY: number,
  key: number,
): SampledPose {
  if (deltaY === 0) return frame;
  const H = frame.p[leg.thigh]!;
  const K = frame.p[leg.calf]!;
  const A = frame.p[leg.foot]!;
  const B = add(A, [0, deltaY, 0]);
  const a = len(sub(K, H));
  const b = len(sub(A, K));
  const l = len(sub(B, H));
  if (l > (a + b) * 0.999) {
    throw new Error(`leg ${leg.thigh} cannot reach lift ${(deltaY * 1000).toFixed(1)} mm at key ${key}`);
  }
  const u = unit(sub(B, H));
  const proj = sub(sub(K, H), scale(u, dot(sub(K, H), u)));
  const own = unit(cross(u, qrot(qmul(frame.w[leg.thigh]!, qinv(restWorld[leg.thigh]!)), hingeRest)));
  const projLen = len(proj);
  const trust = clamp((projLen - 0.02) / 0.03, 0, 1);
  const v = unit(add(scale(projLen > 0 ? unit(proj) : own, trust), scale(own, 1 - trust)));
  const c = (a * a + l * l - b * b) / (2 * a * l);
  const N = add(H, add(scale(u, a * c), scale(v, a * Math.sqrt(Math.max(0, 1 - c * c)))));

  const q = { ...frame.q };
  const w = { ...frame.w };
  const p = { ...frame.p };
  w[leg.thigh] = qmul(arcQuat(sub(K, H), sub(N, H)), frame.w[leg.thigh]!);
  w[leg.calf] = qmul(arcQuat(sub(A, K), sub(B, N)), frame.w[leg.calf]!);
  p[leg.calf] = N;
  p[leg.foot] = B;
  p[leg.ball] = add(B, sub(frame.p[leg.ball]!, A));
  for (const name of [leg.thigh, leg.calf, leg.foot]) {
    const parent = parentOf[name];
    q[name] = parent ? qnorm(qmul(qinv(w[parent]!), w[name]!)) : qnorm(w[name]!);
  }
  return { q, w, p };
}
