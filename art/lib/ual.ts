// Generic skeleton and animation sampling over a source GLB, independent of any skeleton's bone names.

import type { GlbChannel, ParsedGlb } from './glb.ts';
import { add, ID, qinv, qmul, qnorm, qrot, slerp, sub } from './math.ts';
import type { Quat, Vec3 } from './math.ts';

export interface NodeWorld {
  readonly r: Quat;
  readonly t: Vec3;
}

export interface SampledPose {
  readonly q: Record<string, Quat>;
  readonly w: Record<string, Quat>;
  readonly p: Record<string, Vec3>;
}

export type NodeOverride = (node: number, path: 'translation' | 'rotation') => readonly number[] | undefined;

export function nodeIndexByName(glb: ParsedGlb): Map<string, number> {
  const map = new Map<string, number>();
  glb.nodes.forEach((node, i) => {
    if (node.name !== undefined) map.set(node.name, i);
  });
  return map;
}

export function worldPoses(glb: ParsedGlb, over: NodeOverride = () => undefined): NodeWorld[] {
  const out = new Array<NodeWorld | undefined>(glb.nodes.length);
  const visit = (i: number): NodeWorld => {
    const cached = out[i];
    if (cached) return cached;
    const node = glb.nodes[i]!;
    const rawT = over(i, 'translation') ?? node.translation ?? [0, 0, 0];
    const rawR = over(i, 'rotation') ?? node.rotation ?? ID;
    const t: Vec3 = [rawT[0]!, rawT[1]!, rawT[2]!];
    const r = qnorm([rawR[0]!, rawR[1]!, rawR[2]!, rawR[3]!]);
    const p = glb.parent.get(i);
    if (p === undefined) {
      const res: NodeWorld = { r, t };
      out[i] = res;
      return res;
    }
    const pw = visit(p);
    const res: NodeWorld = { r: qmul(pw.r, r), t: add(pw.t, qrot(pw.r, t)) };
    out[i] = res;
    return res;
  };
  for (let i = 0; i < glb.nodes.length; i++) visit(i);
  return out as NodeWorld[];
}

export function clipDuration(channels: readonly GlbChannel[]): number {
  let max = 0;
  for (const ch of channels) {
    const times = ch.times();
    const last = times[times.length - 1];
    if (last !== undefined && last > max) max = last;
  }
  return max;
}

export function clipSampler(channels: readonly GlbChannel[]): (seconds: number) => NodeOverride {
  const tracks = new Map<
    string,
    { readonly times: number[]; readonly values: number[][]; readonly interp: string; readonly path: string }
  >();
  for (const ch of channels) {
    tracks.set(`${ch.node}/${ch.path}`, {
      times: ch.times(),
      values: ch.values(),
      interp: ch.interp,
      path: ch.path,
    });
  }
  return (seconds: number): NodeOverride =>
    (node: number, path: 'translation' | 'rotation'): readonly number[] | undefined => {
      const track = tracks.get(`${node}/${path}`);
      if (!track || track.times.length === 0) return undefined;
      let i = -1;
      for (let k = track.times.length - 1; k >= 0; k--) {
        if (track.times[k]! <= seconds + 1e-9) {
          i = k;
          break;
        }
      }
      if (i < 0) i = 0;
      if (i >= track.times.length - 1) return track.values[track.values.length - 1]!;
      const t0 = track.times[i]!;
      const t1 = track.times[i + 1]!;
      const w = track.interp === 'STEP' ? 0 : (seconds - t0) / (t1 - t0);
      const v0 = track.values[i]!;
      const v1 = track.values[i + 1]!;
      if (path === 'rotation') {
        return slerp([v0[0]!, v0[1]!, v0[2]!, v0[3]!], [v1[0]!, v1[1]!, v1[2]!, v1[3]!], w);
      }
      return [v0[0]! + (v1[0]! - v0[0]!) * w, v0[1]! + (v1[1]! - v0[1]!) * w, v0[2]! + (v1[2]! - v0[2]!) * w];
    };
}

export function sampleClipKeys(
  glb: ParsedGlb,
  index: ReadonlyMap<string, number>,
  clipName: string,
  bones: readonly string[],
  hz: number,
): SampledPose[] {
  const channels = glb.clips.get(clipName);
  if (!channels) throw new Error(`source GLB lacks clip ${clipName}`);
  const count = Math.round(clipDuration(channels) * hz);
  const sample = clipSampler(channels);
  const frames: SampledPose[] = [];
  for (let k = 0; k <= count; k++) {
    const over = sample(k / hz);
    const w = worldPoses(glb, over);
    const q: Record<string, Quat> = {};
    const ww: Record<string, Quat> = {};
    const p: Record<string, Vec3> = {};
    for (const b of bones) {
      const idx = index.get(b);
      if (idx === undefined) throw new Error(`source GLB lacks bone ${b}`);
      const rawR = over(idx, 'rotation') ?? glb.nodes[idx]!.rotation ?? ID;
      q[b] = qnorm([rawR[0]!, rawR[1]!, rawR[2]!, rawR[3]!]);
      ww[b] = w[idx]!.r;
      p[b] = w[idx]!.t;
    }
    frames.push({ q, w: ww, p });
  }
  return frames;
}

export function restLocalTransforms(
  bones: readonly string[],
  parents: readonly number[],
  rest: SampledPose,
): { readonly translations: Vec3[]; readonly rotations: Quat[] } {
  const translations: Vec3[] = [];
  const rotations: Quat[] = [];
  for (let b = 0; b < bones.length; b++) {
    const name = bones[b]!;
    const p = parents[b]!;
    if (p < 0) {
      translations.push(rest.p[name]!);
      rotations.push(qnorm(rest.w[name]!));
    } else {
      const pName = bones[p]!;
      translations.push(qrot(qinv(rest.w[pName]!), sub(rest.p[name]!, rest.p[pName]!)));
      rotations.push(qnorm(qmul(qinv(rest.w[pName]!), rest.w[name]!)));
    }
  }
  return { translations, rotations };
}

/**
 * Computes core-space overlay deltas `E(b) = W_rest(b) * q_ref(b)^-1 * q_clip(b) * W_rest(b)^-1`
 * for each upper bone, optionally folding the root delta into a child bone and fading by `fade(k)`.
 */
export function computeOverlayDeltas(
  clip: readonly SampledPose[],
  ref: SampledPose,
  rest: SampledPose,
  bones: readonly string[],
  rootBone: string,
  foldRootInto: string | null,
  fade: (k: number) => number,
): Record<string, Quat>[] {
  return clip.map((frame, k) => {
    const deltaOf = (b: string): Quat => {
      const w = rest.w[b]!;
      return qnorm(qmul(qmul(w, qmul(qinv(ref.q[b]!), frame.q[b]!)), qinv(w)));
    };
    const rootDelta = foldRootInto !== null ? deltaOf(rootBone) : ID;
    const f = fade(k);
    const out: Record<string, Quat> = {};
    for (const b of bones) {
      const raw = b === foldRootInto ? qmul(rootDelta, deltaOf(b)) : deltaOf(b);
      out[b] = qnorm(slerp(ID, raw, f));
    }
    return out;
  });
}

export function sampleOverlayDeltas(
  deltas: readonly Record<string, Quat>[],
  bones: readonly string[],
  u: number,
): Record<string, Quat> {
  const i = Math.min(deltas.length - 2, Math.floor(u));
  const t = u - i;
  const a = deltas[i]!;
  const c = deltas[i + 1]!;
  const out: Record<string, Quat> = {};
  for (const b of bones) out[b] = qnorm(slerp(a[b]!, c[b]!, t));
  return out;
}

/**
 * Converts core-space overlay deltas `E(b, k)` to GLB local joint rotations
 * `q_local(b, k) = W_rest(parent(b))^-1 * E(b, k) * W_rest(b)` so `figure.rs` recovers `E(b, k)`
 * through its single clip rule `W(p) * q_local * W(b)^-1`.
 */
export function overlayDeltasToLocal(
  deltas: readonly Record<string, Quat>[],
  allBones: readonly string[],
  parents: readonly number[],
  rest: SampledPose,
  keyedBones: readonly string[],
): Map<number, Quat[]> {
  const byBone = new Map<number, Quat[]>();
  for (const name of keyedBones) {
    const b = allBones.indexOf(name);
    if (b < 0) throw new Error(`overlay references unknown bone ${name}`);
    const p = parents[b]!;
    const qParentInv = p < 0 ? ID : qinv(rest.w[allBones[p]!]!);
    const qSelf = rest.w[name]!;
    const keys = deltas.map((frame) => qnorm(qmul(qmul(qParentInv, frame[name]!), qSelf)));
    byBone.set(b, keys);
  }
  return byBone;
}
